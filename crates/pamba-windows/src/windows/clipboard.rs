//! The clipboard, through Windows itself.

#![allow(
    unsafe_code,
    reason = "the clipboard is reached through Windows' C interface, and nothing safe beneath this crate offers it"
)]

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::ffi::{OsString, c_void};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::iter::once;
use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, sleep};
use std::time::Duration;

use crate::logic::table::{Kind, html, tab_separated};
use crate::logic::{Fit, Picture, Unattached, Undecoded};
use pamba_host::processes::{StartStep, Stop, Unanswered};

use crate::windows::{WindowThread, beside};

/// Text in UTF-16, as the clipboard names it.
const UNICODE_TEXT: u32 = 13;
/// The files a copy in Explorer leaves, as a list of their paths.
const HDROP: u32 = 15;
/// A picture as a device-independent bitmap with its header's first form.
const DIB: u32 = 8;
/// What every PNG begins with.
const PNG_START: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// A picture as a device-independent bitmap with its header's fifth form, which carries alpha.
const DIBV5: u32 = 17;
/// The registered format programs read a PNG picture from.
const PNG: &str = "PNG";
/// The registered format a mail, a document and a spreadsheet read a table from.
const HTML: &str = "HTML Format";
/// A block Windows may move, the kind the clipboard takes.
const MOVEABLE: u32 = 0x0002;
/// Windows' code for a clipboard another program holds open.
const ACCESS_DENIED: u32 = 5;
/// The formats Windows' clipboard history and cloud clipboard honour, each written with a DWORD of zero
/// beside a protected copy: the first keeps every format of the copy out of both, and the others say
/// the same to a monitor that reads only them.
const PROTECTIONS: [&str; 3] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
];
/// How often the clipboard is asked for while another program holds it, and the wait between:
/// forty milliseconds at the longest, on the window's thread.
const TRIES: u32 = 5;
const BETWEEN: Duration = Duration::from_millis(10);

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(owner: *mut c_void) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: *mut c_void) -> *mut c_void;
    fn CloseClipboard() -> i32;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
    fn IsClipboardFormatAvailable(format: u32) -> i32;
    fn GetClipboardData(format: u32) -> *mut c_void;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalLock(block: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(block: *mut c_void) -> i32;
    fn GlobalFree(block: *mut c_void) -> *mut c_void;
    fn GetLastError() -> u32;
    fn GlobalSize(block: *mut c_void) -> usize;
}

/// What a copy puts on the clipboard: words, a picture with its words, or rows as words and as a
/// table, and whether Windows may keep it beyond the clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Copied {
    words: Box<str>,
    /// The table the words write as rows, in HTML.
    table: Option<Box<str>>,
    picture: Option<Bytes>,
    kept: Kept,
}

/// A picture's bytes, one copy told from another by the bytes it holds, not by what they say:
/// a drawing compares its copies each time it is drawn, and a picture's bytes are many.
#[derive(Clone)]
struct Bytes(Arc<[u8]>);

impl PartialEq for Bytes {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Bytes {}

impl Hash for Bytes {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).cast::<u8>().hash(state);
    }
}

impl fmt::Debug for Bytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.0.len())
    }
}

/// Whether Windows may keep a copy beyond the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kept {
    /// In clipboard history and on the account's other devices, as Windows keeps any copy.
    AsAny,
    /// On the clipboard alone.
    Here,
}

impl Copied {
    /// `text`, which Windows keeps in clipboard history and sends to the person's other devices
    /// where she has turned either on, as it does any copy: a figure, a time, a document's number.
    pub fn plain(text: impl Into<Box<str>>) -> Self {
        Self {
            words: text.into(),
            table: None,
            picture: None,
            kept: Kept::AsAny,
        }
    }

    /// `text`, which Windows keeps out of clipboard history (Win+V) and does not send to the
    /// person's other devices: whatever names or reaches a person, so that it is not shown to the
    /// next person at a shared desk. It stays on the clipboard until something else is copied.
    pub fn protected(text: impl Into<Box<str>>) -> Self {
        Self {
            words: text.into(),
            table: None,
            picture: None,
            kept: Kept::Here,
        }
    }

    /// The picture `bytes` hold and its `words`, kept as any copy is, as [`plain`](Self::plain)
    /// text is: the picture put on the clipboard as a bitmap with alpha and as PNG, at its own
    /// size, turned as its writer asked, with `words` as text beside it, or alone where the picture
    /// is not read.
    pub fn plain_picture(bytes: Arc<[u8]>, words: impl Into<Box<str>>) -> Self {
        Self {
            words: words.into(),
            table: None,
            picture: Some(Bytes(bytes)),
            kept: Kept::AsAny,
        }
    }

    /// The picture `bytes` hold and its `words`, kept on the clipboard alone, as
    /// [`protected`](Self::protected) text is: a picture a client sent, which shows her or what is
    /// hers.
    pub fn protected_picture(bytes: Arc<[u8]>, words: impl Into<Box<str>>) -> Self {
        Self {
            words: words.into(),
            table: None,
            picture: Some(Bytes(bytes)),
            kept: Kept::Here,
        }
    }

    /// The rows of a list or a table under `heads`, each head with what its column holds, kept as
    /// any copy is, as [`plain`](Self::plain) text is. Each of `rows` holds its cells' words in the
    /// order of the heads. They are put on the clipboard as text, a line for the heads and one for
    /// each row with a tab between cells, and as a table, whose columns of
    /// [`Figures`](Kind::Figures) are aligned to the right: a spreadsheet takes each cell into a
    /// cell of its own, and a mail or a document takes the table.
    ///
    /// ```no_run
    /// use pamba_windows::logic::table::Kind;
    /// use pamba_windows::old::Copied;
    ///
    /// let takings = Copied::plain_rows(
    ///     [("Means", Kind::Words), ("Taken", Kind::Figures)],
    ///     [["Cash", "5,000.00"], ["Card", "1,250.50"]],
    /// );
    /// ```
    pub fn plain_rows(
        heads: impl IntoIterator<Item = (impl AsRef<str>, Kind)>,
        rows: impl IntoIterator<Item = impl IntoIterator<Item = impl AsRef<str>>>,
    ) -> Self {
        Self::rows(heads, rows, Kept::AsAny)
    }

    /// The rows of a list or a table under `heads`, as [`plain_rows`](Self::plain_rows) puts them,
    /// kept on the clipboard alone, as [`protected`](Self::protected) text is: rows that name or
    /// reach a person.
    pub fn protected_rows(
        heads: impl IntoIterator<Item = (impl AsRef<str>, Kind)>,
        rows: impl IntoIterator<Item = impl IntoIterator<Item = impl AsRef<str>>>,
    ) -> Self {
        Self::rows(heads, rows, Kept::Here)
    }

    pub(crate) fn rows(
        heads: impl IntoIterator<Item = (impl AsRef<str>, Kind)>,
        rows: impl IntoIterator<Item = impl IntoIterator<Item = impl AsRef<str>>>,
        kept: Kept,
    ) -> Self {
        let (heads, figures): (Vec<_>, Vec<bool>) = heads
            .into_iter()
            .map(|(head, kind)| (head, kind == Kind::Figures))
            .unzip();
        let heads: Vec<&str> = heads.iter().map(AsRef::as_ref).collect();
        let rows: Vec<Vec<_>> = rows
            .into_iter()
            .map(|row| row.into_iter().collect())
            .collect();
        let cells = || rows.iter().map(|row| row.iter().map(AsRef::as_ref));
        Self {
            words: tab_separated(&heads, cells()).into(),
            table: Some(html(&heads, &figures, cells()).into()),
            picture: None,
            kept,
        }
    }

    /// Its text.
    pub(crate) fn words(&self) -> &str {
        &self.words
    }

    /// Its rows as a table, in HTML, where it holds rows.
    pub(crate) fn table(&self) -> Option<&str> {
        self.table.as_deref()
    }

    /// Whether Windows is to keep it on the clipboard alone.
    pub(crate) fn is_protected(&self) -> bool {
        self.kept == Kept::Here
    }

    /// The formats written beside the text.
    fn protections(&self) -> &'static [&'static str] {
        match self.kept {
            Kept::AsAny => &[],
            Kept::Here => &PROTECTIONS,
        }
    }
}

/// Why a copy was not put on the clipboard whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uncopied {
    /// No window of the program stands on the thread that asked.
    NoWindow,
    /// Another program held the clipboard open for as long as it was asked for.
    Held,
    /// Windows refused, with its own code for why.
    Refused(u32),
    /// The picture's bytes were not read, for the reason given: its words were put on the clipboard
    /// alone, and where it had none, the clipboard was left as it was.
    Picture(Undecoded),
}

impl fmt::Display for Uncopied {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindow => formatter.write_str("no window of the program stands on this thread"),
            Self::Held => formatter.write_str("another program holds the clipboard open"),
            Self::Refused(code) => {
                write!(formatter, "Windows refused the clipboard (error {code})")
            }
            Self::Picture(undecoded) => {
                write!(
                    formatter,
                    "the picture was left out of the copy: {undecoded}"
                )
            }
        }
    }
}

impl Error for Uncopied {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Picture(undecoded) => Some(undecoded),
            Self::NoWindow | Self::Held | Self::Refused(_) => None,
        }
    }
}

fn refused() -> Uncopied {
    // SAFETY: the call reads this thread's last error and takes no argument.
    Uncopied::Refused(unsafe { GetLastError() })
}

/// Opens the clipboard for `window`, asking again for a moment while another program holds it.
fn open(window: *mut c_void) -> Result<(), Uncopied> {
    for attempt in 1..=TRIES {
        // SAFETY: `window` is a handle Windows gave for the window on this thread; one that is
        // no longer a window's is refused by the call, which keeps nothing of it.
        if unsafe { OpenClipboard(window) } != 0 {
            return Ok(());
        }
        let why = refused();
        if why != Uncopied::Refused(ACCESS_DENIED) {
            return Err(why);
        }
        if attempt < TRIES {
            sleep(BETWEEN);
        }
    }
    Err(Uncopied::Held)
}

/// A format the clipboard is given: one of Windows' own by its number, or one registered by name.
enum Format {
    Standard(u32),
    Named(&'static str),
}

/// What `copied` puts on the clipboard, each in its format, all made before the clipboard is
/// opened: its words, where it has any or no picture, then its table where it holds rows, then its
/// picture's formats as `pictured` gives them; and the reason the picture was left out, where it
/// was.
fn formats(
    copied: &Copied,
    pictured: Result<Vec<(Format, Vec<u8>)>, Undecoded>,
) -> (Vec<(Format, Vec<u8>)>, Option<Undecoded>) {
    let mut formats = Vec::new();
    if !copied.words.is_empty() || copied.picture.is_none() {
        let wide: Vec<u16> = copied.words.encode_utf16().chain(once(0)).collect();
        formats.push((
            Format::Standard(UNICODE_TEXT),
            wide.iter().flat_map(|unit| unit.to_ne_bytes()).collect(),
        ));
    }
    if let Some(table) = &copied.table {
        formats.push((Format::Named(HTML), html_format(table)));
    }
    match pictured {
        Ok(picture) => {
            formats.extend(picture);
            (formats, None)
        }
        Err(undecoded) => (formats, Some(undecoded)),
    }
}

/// `fragment` in the clipboard's HTML format: a header of the places, in bytes from the format's
/// start, at which the document and the fragment in it begin and end, then the document in UTF-8,
/// then the zero that ends a text format.
fn html_format(fragment: &str) -> Vec<u8> {
    const BEFORE: &str = "<html><body>\r\n<!--StartFragment-->";
    const AFTER: &str = "<!--EndFragment-->\r\n</body></html>";
    // Each place is written ten digits wide, so the header's length does not turn on them.
    let header = |[document, document_end, from, to]: [usize; 4]| {
        format!(
            "Version:0.9\r\nStartHTML:{document:010}\r\nEndHTML:{document_end:010}\r\n\
             StartFragment:{from:010}\r\nEndFragment:{to:010}\r\n"
        )
    };
    let document = header([0; 4]).len();
    let from = document + BEFORE.len();
    let to = from + fragment.len();
    let header = header([document, to + AFTER.len(), from, to]);
    [&header, BEFORE, fragment, AFTER, "\0"]
        .concat()
        .into_bytes()
}

/// `picture` in the formats the clipboard is given: a bitmap with alpha, then PNG.
fn pictured(picture: &Picture) -> Result<Vec<(Format, Vec<u8>)>, Undecoded> {
    Ok(vec![
        (Format::Standard(DIBV5), bitmap(picture)),
        (Format::Named(PNG), png(picture)?),
    ])
}

/// A colour as written beside its alpha, from one multiplied by it.
fn straight(colour: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        return 0;
    }
    u8::try_from((u32::from(colour) * 255 + u32::from(alpha) / 2) / u32::from(alpha))
        .unwrap_or(u8::MAX)
}

/// `picture` as a bitmap of the header's fifth form: 32 bits a pixel, blue, green, red and alpha,
/// rows from the bottom, colours not multiplied by alpha, in sRGB.
fn bitmap(picture: &Picture) -> Vec<u8> {
    let (width, height) = (picture.width(), picture.height());
    let size = width.saturating_mul(height).saturating_mul(4);
    let mut out = Vec::with_capacity(124 + picture.pixels().len());
    out.extend_from_slice(&124_u32.to_le_bytes());
    out.extend_from_slice(&i32::try_from(width).unwrap_or(i32::MAX).to_le_bytes());
    out.extend_from_slice(&i32::try_from(height).unwrap_or(i32::MAX).to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&32_u16.to_le_bytes());
    // BI_BITFIELDS, and the size of the pixels.
    out.extend_from_slice(&3_u32.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    // No resolution, and no palette.
    out.extend_from_slice(&[0; 16]);
    // Red, green, blue and alpha's masks.
    for mask in [0x00FF_0000_u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] {
        out.extend_from_slice(&mask.to_le_bytes());
    }
    // 'sRGB', its endpoints and gammas unused, LCS_GM_IMAGES, and no profile.
    out.extend_from_slice(&0x7352_4742_u32.to_le_bytes());
    out.extend_from_slice(&[0; 48]);
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&[0; 12]);
    let row = usize::try_from(width).unwrap_or(0).saturating_mul(4);
    for line in picture.pixels().chunks_exact(row.max(1)).rev() {
        for &[blue, green, red, alpha] in line.as_chunks::<4>().0 {
            out.extend_from_slice(&[
                straight(blue, alpha),
                straight(green, alpha),
                straight(red, alpha),
                alpha,
            ]);
        }
    }
    out
}

/// `picture` written as PNG: red, green, blue and alpha, colours not multiplied by alpha.
fn png(picture: &Picture) -> Result<Vec<u8>, Undecoded> {
    let mut rgba = Vec::with_capacity(picture.pixels().len());
    for &[blue, green, red, alpha] in picture.pixels().as_chunks::<4>().0 {
        rgba.extend_from_slice(&[
            straight(red, alpha),
            straight(green, alpha),
            straight(blue, alpha),
            alpha,
        ]);
    }
    let unwritten = |error: png::EncodingError| Undecoded::Malformed {
        format: crate::logic::Format::Png,
        reason: error.to_string(),
    };
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, picture.width(), picture.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(unwritten)?;
    writer.write_image_data(&rgba).map_err(unwritten)?;
    writer.finish().map_err(unwritten)?;
    Ok(out)
}

/// Makes `copied` the whole content of the clipboard, which this thread holds open: first each
/// protection it carries, then each of its `formats`, so that where Windows refuses a protection
/// nothing is left on the clipboard unprotected.
fn put(copied: &Copied, formats: &[(Format, Vec<u8>)]) -> Result<(), Uncopied> {
    // SAFETY: the call takes no argument, and this thread holds the clipboard open.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(refused());
    }
    for name in copied.protections() {
        set(registered(name)?, &0_u32.to_ne_bytes())?;
    }
    for (format, bytes) in formats {
        let format = match format {
            Format::Standard(format) => *format,
            Format::Named(name) => registered(name)?,
        };
        set(format, bytes)?;
    }
    Ok(())
}

/// The number Windows gives the format `name`.
fn registered(name: &str) -> Result<u32, Uncopied> {
    let name: Vec<u16> = name.encode_utf16().chain(once(0)).collect();
    // SAFETY: `name` is a UTF-16 string ended by a zero unit, and lives across the call.
    let format = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
    if format == 0 {
        return Err(refused());
    }
    Ok(format)
}

/// Sets the clipboard's `format` to `bytes`, the clipboard being held open by this thread.
fn set(format: u32, bytes: &[u8]) -> Result<(), Uncopied> {
    // SAFETY: the block is allocated for exactly the bytes copied into it and is unlocked before
    // it is handed over; the clipboard owns it from `SetClipboardData` on, and it is freed here
    // only on the paths where Windows did not take it.
    unsafe {
        let block = GlobalAlloc(MOVEABLE, bytes.len());
        if block.is_null() {
            return Err(refused());
        }
        let to = GlobalLock(block).cast::<u8>();
        if to.is_null() {
            let why = refused();
            GlobalFree(block);
            return Err(why);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len());
        GlobalUnlock(block);
        if SetClipboardData(format, block).is_null() {
            let why = refused();
            GlobalFree(block);
            return Err(why);
        }
    }
    Ok(())
}

/// A copy whose picture is read off the window's thread, and what it does once the picture is.
struct Pending {
    /// Told from any other copy's answer.
    number: u64,
    copied: Copied,
    /// Ends the child reading the picture.
    stop: Stop,
    done: Box<dyn FnOnce(Result<(), Uncopied>)>,
}

thread_local! {
    /// The copy of the window on this thread still reading its picture, where one is.
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    /// How many copies with a picture the window on this thread has made.
    static PICTURED: Cell<u64> = const { Cell::new(0) };
}

/// Lets the copy still reading its picture go, where one is: its child is ended, and nothing of it
/// is written nor its `done` called.
fn let_go() {
    if let Some(pending) = PENDING.with_borrow_mut(Option::take) {
        pending.stop.stop();
    }
}

/// The window has gone: a copy still reading its picture is let go with it.
pub(crate) fn gone() {
    let_go();
}

/// The copy numbered `number`, taken where it is still the one reading its picture.
fn answering(number: u64) -> Option<Pending> {
    PENDING.with_borrow_mut(|pending| {
        if pending
            .as_ref()
            .is_some_and(|pending| pending.number == number)
        {
            pending.take()
        } else {
            None
        }
    })
}

/// Writes `copied`, with its picture as `pictured` gives it, as the clipboard's whole content for
/// `window`, in one write; where there is nothing to write, the clipboard is left as it was.
fn written(
    window: *mut c_void,
    copied: &Copied,
    pictured: Result<Vec<(Format, Vec<u8>)>, Undecoded>,
) -> Result<(), Uncopied> {
    let (formats, left_out) = formats(copied, pictured);
    if !formats.is_empty() {
        open(window)?;
        let put = put(copied, &formats);
        // SAFETY: this thread opened the clipboard just above and closes it once.
        unsafe {
            CloseClipboard();
        }
        put?;
    }
    left_out.map_or(Ok(()), |undecoded| Err(Uncopied::Picture(undecoded)))
}

/// Puts `copied` on the clipboard as its whole content, for the program's window, and gives `done`
/// what came of it: what a menu's Copy does, as Ctrl+C does on a place that
/// `copies` gives.
///
/// Called while an effect is performed, on the window's thread. A copy of words alone is written
/// before this returns, and `done` called then. A copy with a picture reads the picture in a
/// confined child off the window's thread, then writes its words and its picture together and
/// calls `done` on the window's thread; until then the clipboard holds what it held. Each copy
/// lets an earlier one still reading its picture go: that child is ended, nothing of it is written
/// and its `done` is dropped uncalled, as it is where the window goes first. Where another program
/// holds the clipboard open, the write asks again for at most forty milliseconds. Send what `done`
/// is given on as a message of the program's.
///
/// ```no_run
/// # use pamba_windows::logic::Sender;
/// # use pamba_windows::old::{Copied, Uncopied};
/// # enum Effect { CopyNumber(String) }
/// # enum Message { Copied(Result<(), Uncopied>) }
/// # fn perform(effect: Effect, messages: &Sender<Message>) {
/// match effect {
///     // A client's number names a person: kept out of clipboard history.
///     Effect::CopyNumber(number) => {
///         let messages = messages.clone();
///         pamba_windows::old::copy(&Copied::protected(number), move |copied| {
///             let _ = messages.send(Message::Copied(copied));
///         });
///     }
/// }
/// # }
/// ```
///
/// # Errors
///
/// `done` is given [`Uncopied::NoWindow`] where no window of the program stands on this thread;
/// [`Uncopied::Held`] where another program kept the clipboard open throughout;
/// [`Uncopied::Refused`] with Windows' code where it refused a step; and [`Uncopied::Picture`]
/// where the picture was not read and its words were written alone.
pub fn copy(copied: &Copied, done: impl FnOnce(Result<(), Uncopied>) + 'static) {
    let_go();
    let Some(window) = beside::window() else {
        done(Err(Uncopied::NoWindow));
        return;
    };
    let Some(bytes) = copied.picture.clone() else {
        done(written(window, copied, Ok(Vec::new())));
        return;
    };
    let number = PICTURED.get().wrapping_add(1);
    PICTURED.set(number);
    let stop = Stop::new();
    let reading = stop.clone();
    let thread = WindowThread::current();
    let read = thread::Builder::new()
        .name("pamba picture copy".to_owned())
        .spawn(move || {
            let pictured = Picture::decode_confined_until(&bytes.0, Fit::OWN, &reading)
                .and_then(|picture| pictured(&picture));
            // Where the window has gone, the picture is dropped with its copy.
            let _ = thread.run(move |_| {
                if let (Some(pending), Some(window)) = (answering(number), beside::window()) {
                    (pending.done)(written(window, &pending.copied, pictured));
                }
            });
        });
    match read {
        Ok(_) => PENDING.set(Some(Pending {
            number,
            copied: copied.clone(),
            stop,
            done: Box::new(done),
        })),
        Err(error) => done(written(
            window,
            copied,
            Err(Undecoded::Unanswered(Unanswered::Unstarted {
                step: StartStep::Started,
                code: error.raw_os_error().unwrap_or(-1),
            })),
        )),
    }
}

/// What the clipboard holds that a box which attaches takes in place of words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pastable {
    /// Files, as a copy in Explorer leaves them.
    Files,
    /// A picture, as PNG or as a bitmap.
    Picture,
}

/// What the clipboard holds that is attached rather than pasted as words: files before a picture,
/// since Explorer's copy of a picture file is the file. Asks nothing of the program holding it.
pub(crate) fn pastable() -> Option<Pastable> {
    if holds(HDROP) {
        Some(Pastable::Files)
    } else if registered(PNG).is_ok_and(holds) || holds(DIBV5) || holds(DIB) {
        Some(Pastable::Picture)
    } else {
        None
    }
}

fn holds(format: u32) -> bool {
    // SAFETY: the call takes a format's number and reads only whether the clipboard holds it.
    unsafe { IsClipboardFormatAvailable(format) != 0 }
}

/// What was read of the clipboard to be attached.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    /// The paths of the files it holds.
    Files(Vec<PathBuf>),
    /// A picture as PNG, as its writer put it.
    Png(Vec<u8>),
    /// A picture as a device-independent bitmap, its header first.
    Bitmap(Vec<u8>),
}

/// Copies out what the clipboard holds of `pastable`, opened for `window` for the copy alone: a
/// picture's PNG where it holds one that begins as PNG does, else its bitmap with alpha, else its
/// bitmap.
pub(crate) fn take(window: *mut c_void, pastable: Pastable) -> Result<Taken, Unattached> {
    open(window).map_err(|uncopied| match uncopied {
        Uncopied::Held => Unattached::ClipboardHeld,
        Uncopied::Refused(code) => Unattached::ClipboardRefused(code),
        Uncopied::NoWindow | Uncopied::Picture(_) => {
            unreachable!("the clipboard is refused as held or with a code alone")
        }
    })?;
    let taken = match pastable {
        Pastable::Files => bytes(HDROP).map(|list| Taken::Files(dropped_paths(&list))),
        Pastable::Picture => registered(PNG)
            .ok()
            .filter(|&png| holds(png))
            .and_then(|png| bytes(png).ok())
            .filter(|png| png.starts_with(&PNG_START))
            .map_or_else(
                || {
                    let bitmap = if holds(DIBV5) { DIBV5 } else { DIB };
                    bytes(bitmap).map(Taken::Bitmap)
                },
                |png| Ok(Taken::Png(png)),
            ),
    };
    // SAFETY: this thread opened the clipboard just above and closes it once.
    unsafe {
        CloseClipboard();
    }
    taken
}

/// The words the clipboard holds, where it holds any: read for the window, the clipboard opened
/// for the copy alone.
pub(crate) fn words() -> Option<String> {
    if !holds(UNICODE_TEXT) {
        return None;
    }
    let window = crate::windows::beside::window().unwrap_or(std::ptr::null_mut());
    open(window).ok()?;
    let held = bytes(UNICODE_TEXT);
    // SAFETY: this thread opened the clipboard just above and closes it once.
    unsafe {
        CloseClipboard();
    }
    let units: Vec<u16> = held
        .ok()?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// A copy of the clipboard's `format`, the clipboard being held open by this thread.
fn bytes(format: u32) -> Result<Vec<u8>, Unattached> {
    let refused = || {
        // SAFETY: the call reads this thread's last error and takes no argument.
        Unattached::ClipboardRefused(unsafe { GetLastError() })
    };
    // SAFETY: the clipboard keeps the block it gives until it is next emptied or closed, and this
    // thread holds it open across the copy; the block is read within the size Windows gives for
    // it, between its lock and its unlock.
    unsafe {
        let block = GetClipboardData(format);
        if block.is_null() {
            return Err(refused());
        }
        let size = GlobalSize(block);
        let from = GlobalLock(block).cast::<u8>();
        if from.is_null() {
            return Err(refused());
        }
        let copy = std::slice::from_raw_parts(from, size).to_vec();
        GlobalUnlock(block);
        Ok(copy)
    }
}

/// The paths a drop-file list names: its header's offset to the list and whether the list is in
/// UTF-16, then each path ended by a zero, and the list by another. Every program that copies
/// files writes the list in UTF-16, so one in the system's code page is taken as naming none.
fn dropped_paths(list: &[u8]) -> Vec<PathBuf> {
    let word = |at: usize| {
        list.get(at..at + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let (Some(start), Some(wide)) = (word(0), word(16)) else {
        return Vec::new();
    };
    let Some(names) = usize::try_from(start)
        .ok()
        .and_then(|start| list.get(start..))
    else {
        return Vec::new();
    };
    if wide == 0 {
        return Vec::new();
    }
    let units: Vec<u16> = names
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .collect();
    units
        .split(|&unit| unit == 0)
        .take_while(|name| !name.is_empty())
        .map(|name| PathBuf::from(OsString::from_wide(name)))
        .collect()
}

/// The device-independent bitmap `dib` holds, written as PNG: one of 24 or 32 bits a pixel, its
/// colours in place or under masks of eight bits each, within [`Picture::MOST_EDGE`] and
/// [`Picture::MOST_PIXELS`]; none for any other. A bitmap whose colours stand in place, or whose
/// every alpha is nought, is opaque: a screen's picture leaves its fourth byte at nought.
fn png_of_bitmap(dib: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| {
        dib.get(at..at + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let half = |at: usize| {
        dib.get(at..at + 2)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u16::from_le_bytes)
    };
    let header = word(0)?;
    if ![40, 52, 56, 108, 124].contains(&header) || half(12)? != 1 {
        return None;
    }
    let (width, height) = (word(4)?.cast_signed(), word(8)?.cast_signed());
    if width <= 0 || height == 0 {
        return None;
    }
    let (wide, high) = (width.unsigned_abs(), height.unsigned_abs());
    if wide > Picture::MOST_EDGE
        || high > Picture::MOST_EDGE
        || u64::from(wide) * u64::from(high) > Picture::MOST_PIXELS
    {
        return None;
    }
    let bits = half(14)?;
    let header = usize::try_from(header).ok()?;
    // The masks of a header's first form follow it; later forms hold them.
    let (masks, after) = match (word(16)?, bits) {
        (0, 24 | 32) => ([0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0], header),
        (3, 32) if header == 40 => ([word(40)?, word(44)?, word(48)?, 0], 52),
        (3, 32) => {
            let alpha = if header >= 56 { word(52)? } else { 0 };
            ([word(40)?, word(44)?, word(48)?, alpha], header)
        }
        _ => return None,
    };
    let shifts = masks.map(|mask| {
        let shift = mask.trailing_zeros();
        (mask == 0 || mask >> shift == 0xFF).then_some(shift)
    });
    let [Some(red), Some(green), Some(blue), Some(alpha)] = shifts else {
        return None;
    };
    let colours = usize::try_from(word(32)?).ok()?;
    let start = after.checked_add(colours.checked_mul(4)?)?;
    let (wide, high) = (usize::try_from(wide).ok()?, usize::try_from(high).ok()?);
    let step = usize::from(bits / 8);
    let stride = (wide * usize::from(bits)).div_ceil(32) * 4;
    let pixels = dib.get(start..start.checked_add(stride.checked_mul(high)?)?)?;
    let mut rgba = Vec::with_capacity(wide * high * 4);
    for row in 0..high {
        let from = if height > 0 { high - 1 - row } else { row };
        let line = pixels.get(from * stride..from * stride + wide * step)?;
        for pixel in line.chunks_exact(step) {
            let mut value = [0; 4];
            value.get_mut(..step)?.copy_from_slice(pixel);
            let value = u32::from_le_bytes(value);
            let channel =
                |mask: u32, shift: u32| u8::try_from((value & mask) >> shift).unwrap_or(u8::MAX);
            rgba.extend_from_slice(&[
                channel(masks[0], red),
                channel(masks[1], green),
                channel(masks[2], blue),
                if masks[3] == 0 {
                    u8::MAX
                } else {
                    channel(masks[3], alpha)
                },
            ]);
        }
    }
    if masks[3] != 0 && rgba.iter().skip(3).step_by(4).all(|&alpha| alpha == 0) {
        rgba.iter_mut()
            .skip(3)
            .step_by(4)
            .for_each(|alpha| *alpha = u8::MAX);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut out,
        u32::try_from(wide).ok()?,
        u32::try_from(high).ok()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

/// The clipboard's picture, read as [`take`] read it, written as PNG: a PNG as it stands, a
/// bitmap as [`png_of_bitmap`] writes it.
pub(crate) fn png_of(taken: Taken) -> Option<Vec<u8>> {
    match taken {
        Taken::Png(png) => Some(png),
        Taken::Bitmap(dib) => png_of_bitmap(&dib),
        Taken::Files(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    #[test]
    fn a_protected_copy_carries_each_format_that_keeps_it_from_history_and_other_devices() {
        assert_eq!(
            Copied::protected("0712 345 678").protections(),
            [
                "ExcludeClipboardContentFromMonitorProcessing",
                "CanIncludeInClipboardHistory",
                "CanUploadToCloudClipboard",
            ],
            "a protected copy was left for Win+V or the person's other devices"
        );
    }

    /// A PNG of one row: an opaque red pixel, then a blue one a fifth opaque, whose colour multiplied by
    /// its alpha and back is whole at each step (200 x 51 / 255 = 40), so the colour as written is
    /// known exactly.
    fn two_pixels() -> Arc<[u8]> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 255, 0, 0, 200, 51])
            .unwrap();
        writer.finish().unwrap();
        bytes.into()
    }

    fn decoded(bytes: &[u8]) -> Result<Vec<(Format, Vec<u8>)>, Undecoded> {
        pictured(&Picture::decode(bytes, Fit::OWN)?)
    }

    fn text(words: &str) -> Vec<u8> {
        words
            .encode_utf16()
            .chain(once(0))
            .flat_map(u16::to_ne_bytes)
            .collect()
    }

    #[test]
    fn a_picture_is_copied_as_a_bitmap_with_alpha_and_as_png() {
        let formats = decoded(&two_pixels()).unwrap();
        assert_eq!(formats.len(), 2);
        let (Format::Standard(DIBV5), bitmap) = &formats[0] else {
            panic!("the first format is not the bitmap");
        };
        // The header's fifth form, 2 by 1, 32 bits, bit fields; then blue, green, red, alpha with
        // colours as written, not multiplied by alpha.
        assert_eq!(&bitmap[..4], 124_u32.to_le_bytes());
        assert_eq!(&bitmap[4..12], [2, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(&bitmap[14..20], [32, 0, 3, 0, 0, 0]);
        assert_eq!(&bitmap[124..], [0, 0, 255, 255, 200, 0, 0, 51]);
        let (Format::Named(PNG), png) = &formats[1] else {
            panic!("the second format is not PNG");
        };
        let again = Picture::decode(png, Fit::OWN).unwrap();
        assert_eq!(
            again.pixels(),
            Picture::decode(&two_pixels(), Fit::OWN).unwrap().pixels()
        );
    }

    #[test]
    fn a_rows_pixels_go_in_from_the_bottom_row() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 1, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 255, 0, 255, 0, 255])
            .unwrap();
        writer.finish().unwrap();
        let picture = Picture::decode(&bytes, Fit::OWN).unwrap();
        // Red above green: green is written first.
        assert_eq!(&bitmap(&picture)[124..], [0, 255, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn a_picture_and_its_words_are_written_together_in_one_write() {
        let copied = Copied::protected_picture(two_pixels(), "Amina's receipt");
        let (formats, left_out) = formats(&copied, decoded(&two_pixels()));
        assert_eq!(left_out, None);
        let kinds: Vec<_> = formats.iter().map(|(format, _)| format).collect();
        assert!(
            matches!(
                kinds[..],
                [
                    Format::Standard(UNICODE_TEXT),
                    Format::Standard(DIBV5),
                    Format::Named(PNG)
                ]
            ),
            "{} formats",
            kinds.len()
        );
        assert_eq!(formats[0].1, text("Amina's receipt"));
    }

    #[test]
    fn a_picture_not_read_leaves_its_words_to_be_written_alone_and_says_why() {
        let copied = Copied::protected_picture(Arc::from(&b"not a picture"[..]), "a receipt");
        let (formats, left_out) = formats(&copied, decoded(b"not a picture"));
        assert_eq!(left_out, Some(Undecoded::Unknown));
        assert_eq!(formats.len(), 1, "formats beside the words");
        assert_eq!(formats[0].1, text("a receipt"));
        let wordless = Copied::plain_picture(Arc::from(&b"not a picture"[..]), "");
        let (formats, left_out) = formats_of(&wordless);
        assert_eq!(left_out, Some(Undecoded::Unknown));
        assert!(
            formats.is_empty(),
            "a picture with no words wrote something"
        );
    }

    fn formats_of(copied: &Copied) -> (Vec<(Format, Vec<u8>)>, Option<Undecoded>) {
        formats(copied, decoded(b"not a picture"))
    }

    #[test]
    fn words_alone_are_written_whatever_they_hold() {
        for words in ["0712 345 678", ""] {
            let (formats, left_out) = formats(&Copied::plain(words), Ok(Vec::new()));
            assert_eq!(left_out, None);
            assert_eq!(formats.len(), 1);
            assert_eq!(formats[0].1, text(words));
        }
    }

    /// A copy still reading its picture, whose `done` says whether it was called.
    fn pending(number: u64, called: &Rc<Cell<bool>>) -> (Pending, Stop) {
        let stop = Stop::new();
        let called = Rc::clone(called);
        let pending = Pending {
            number,
            copied: Copied::plain_picture(two_pixels(), "a receipt"),
            stop: stop.clone(),
            done: Box::new(move |_| called.set(true)),
        };
        (pending, stop)
    }

    #[test]
    fn a_later_copy_lets_the_earlier_go_unwritten_and_ends_its_child() {
        let called = Rc::new(Cell::new(false));
        let (earlier, stop) = pending(1, &called);
        PENDING.set(Some(earlier));
        let_go();
        assert!(
            stop.is_stopped(),
            "the earlier copy's child was left running"
        );
        assert!(
            answering(1).is_none(),
            "the earlier copy's picture would be written"
        );
        assert!(!called.get(), "the earlier copy was told");
        let (later, _) = pending(2, &called);
        PENDING.set(Some(later));
        assert!(
            answering(1).is_none(),
            "an earlier copy's answer took the later's place"
        );
        assert!(answering(2).is_some());
    }

    #[test]
    fn the_window_s_end_ends_a_copy_s_child_and_writes_nothing() {
        let called = Rc::new(Cell::new(false));
        let (copy, stop) = pending(7, &called);
        PENDING.set(Some(copy));
        gone();
        assert!(stop.is_stopped(), "the child was left running");
        assert!(answering(7).is_none(), "the picture would be written");
        assert!(!called.get());
    }

    #[test]
    fn two_copies_of_one_picture_are_one_copy_and_of_equal_bytes_two() {
        let bytes = two_pixels();
        assert_eq!(
            Copied::plain_picture(Arc::clone(&bytes), "a"),
            Copied::plain_picture(Arc::clone(&bytes), "a")
        );
        assert_ne!(
            Copied::plain_picture(bytes.clone(), "a"),
            Copied::plain_picture(Arc::from(&*bytes), "a")
        );
        assert_ne!(
            Copied::plain_picture(Arc::clone(&bytes), "a"),
            Copied::protected_picture(bytes, "a")
        );
    }

    #[test]
    fn rows_are_copied_as_lines_of_cells_and_as_the_table_the_header_s_places_bound() {
        let rows = Copied::plain_rows(
            [("Client", Kind::Words), ("Owed", Kind::Figures)],
            [["Zo\u{eb} & Said", "3,500.00"]],
        );
        let (formats, left_out) = formats(&rows, Ok(Vec::new()));
        assert_eq!(left_out, None);
        let [
            (Format::Standard(UNICODE_TEXT), words),
            (Format::Named(HTML), table),
        ] = &formats[..]
        else {
            panic!("{} formats, not text and then HTML", formats.len());
        };
        assert_eq!(
            *words,
            text("Client\tOwed\r\nZo\u{eb} & Said\t3,500.00\r\n")
        );
        let place = |name: &str| -> usize {
            let header = String::from_utf8_lossy(table);
            let line = header.lines().find_map(|line| line.strip_prefix(name));
            line.unwrap().parse().unwrap()
        };
        assert_eq!(
            std::str::from_utf8(&table[place("StartFragment:")..place("EndFragment:")]).unwrap(),
            "<table><thead><tr><th>Client</th><th style=\"text-align:right\">Owed</th></tr></thead>\
             <tbody><tr><td>Zo\u{eb} &amp; Said</td><td style=\"text-align:right\">3,500.00</td></tr>\
             </tbody></table>",
            "the fragment's places do not bound the table"
        );
        let document = &table[place("StartHTML:")..place("EndHTML:")];
        assert!(document.starts_with(b"<html>") && document.ends_with(b"</html>"));
        assert_eq!(table.last(), Some(&0));
    }

    #[test]
    fn rows_that_name_a_person_are_kept_out_of_history_as_her_words_are() {
        let rows = Copied::protected_rows([("Client", Kind::Words)], [["Amina Said"]]);
        assert_eq!(
            rows.protections(),
            Copied::protected("Amina Said").protections(),
            "protected rows were left for Win+V or the person's other devices"
        );
    }

    #[test]
    fn a_plain_copy_carries_no_format_beside_its_text() {
        let none: [&str; 0] = [];
        assert_eq!(Copied::plain("3,500.00").protections(), none);
    }

    /// A bitmap's header of `size` bytes for a picture `width` by `height`, of `bits` a pixel and
    /// `compression`, with `masks` after it where the header is the first form and they are given.
    fn header(size: u32, width: i32, height: i32, bits: u16, compression: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(&compression.to_le_bytes());
        out.resize(usize::try_from(size).unwrap(), 0);
        out
    }

    /// The picture a PNG holds, as its width, height and red, green, blue and alpha.
    fn read_png(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        pixels.truncate(info.buffer_size());
        (info.width, info.height, pixels)
    }

    #[test]
    fn a_bitmap_from_the_bottom_is_written_top_row_first_and_opaque() {
        // Two by two, 24 bits a pixel: rows of six bytes padded to eight, the bottom row first.
        let mut dib = header(40, 2, 2, 24, 0);
        dib.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]); // bottom: red, green
        dib.extend_from_slice(&[255, 0, 0, 255, 255, 255, 0, 0]); // top: blue, white
        let (width, height, rgba) = read_png(&png_of_bitmap(&dib).unwrap());
        assert_eq!((width, height), (2, 2));
        assert_eq!(
            rgba,
            [
                0, 0, 255, 255, 255, 255, 255, 255, // top: blue, white
                255, 0, 0, 255, 0, 255, 0, 255, // bottom: red, green
            ]
        );
    }

    #[test]
    fn a_bitmap_from_the_top_keeps_its_order() {
        let mut dib = header(40, 1, -2, 32, 0);
        dib.extend_from_slice(&[0, 0, 255, 0]); // top: red, its fourth byte nought
        dib.extend_from_slice(&[255, 0, 0, 0]); // bottom: blue
        let (_, _, rgba) = read_png(&png_of_bitmap(&dib).unwrap());
        assert_eq!(rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn a_bitmap_with_an_alpha_mask_keeps_its_alpha() {
        let mut dib = header(124, 1, 1, 32, 3);
        for (at, mask) in [40, 44, 48, 52].into_iter().zip([
            0x00FF_0000_u32,
            0x0000_FF00,
            0x0000_00FF,
            0xFF00_0000,
        ]) {
            dib[at..at + 4].copy_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(&[10, 20, 30, 128]);
        let (_, _, rgba) = read_png(&png_of_bitmap(&dib).unwrap());
        assert_eq!(rgba, [30, 20, 10, 128]);
    }

    #[test]
    fn a_bitmap_whose_every_alpha_is_nought_is_opaque() {
        let mut dib = header(124, 1, 1, 32, 3);
        for (at, mask) in [40, 44, 48, 52].into_iter().zip([
            0x00FF_0000_u32,
            0x0000_FF00,
            0x0000_00FF,
            0xFF00_0000,
        ]) {
            dib[at..at + 4].copy_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(&[10, 20, 30, 0]);
        let (_, _, rgba) = read_png(&png_of_bitmap(&dib).unwrap());
        assert_eq!(rgba, [30, 20, 10, 255]);
    }

    #[test]
    fn a_first_form_header_takes_its_masks_after_it() {
        let mut dib = header(40, 1, 1, 32, 3);
        for mask in [0x0000_00FF_u32, 0x0000_FF00, 0x00FF_0000] {
            dib.extend_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(&[10, 20, 30, 0]);
        let (_, _, rgba) = read_png(&png_of_bitmap(&dib).unwrap());
        assert_eq!(rgba, [10, 20, 30, 255]);
    }

    #[test]
    fn a_bitmap_in_a_form_not_read_is_refused() {
        let pixel = [0_u8; 4];
        let with = |mut dib: Vec<u8>| {
            dib.extend_from_slice(&pixel);
            dib
        };
        // A palette's eight bits, a run-length coding, a header of no known size, too few bytes,
        // a mask of other than eight bits, and a side past the most.
        assert_eq!(png_of_bitmap(&with(header(40, 1, 1, 8, 0))), None);
        assert_eq!(png_of_bitmap(&with(header(40, 1, 1, 32, 1))), None);
        assert_eq!(png_of_bitmap(&with(header(64, 1, 1, 32, 0))), None);
        assert_eq!(png_of_bitmap(&header(40, 2, 2, 32, 0)), None);
        let mut five = header(40, 1, 1, 32, 3);
        for mask in [0x0000_001F_u32, 0x0000_FF00, 0x00FF_0000] {
            five.extend_from_slice(&mask.to_le_bytes());
        }
        assert_eq!(png_of_bitmap(&with(five)), None);
        let edge = i32::try_from(Picture::MOST_EDGE).unwrap() + 1;
        assert_eq!(png_of_bitmap(&with(header(40, edge, 1, 32, 0))), None);
    }

    #[test]
    fn a_drop_list_names_each_path_it_holds() {
        let mut list = Vec::new();
        list.extend_from_slice(&20_u32.to_le_bytes());
        list.extend_from_slice(&[0; 12]);
        list.extend_from_slice(&1_u32.to_le_bytes());
        for unit in "C:\\a.pdf\0D:\\b c.png\0\0".encode_utf16() {
            list.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(
            dropped_paths(&list),
            [PathBuf::from("C:\\a.pdf"), PathBuf::from("D:\\b c.png")]
        );
        // A list in the system's code page names none.
        list[16] = 0;
        assert_eq!(dropped_paths(&list), Vec::<PathBuf>::new());
    }
}
