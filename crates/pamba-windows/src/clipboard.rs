//! The clipboard, through Windows itself.

#![allow(
    unsafe_code,
    reason = "the clipboard is reached through Windows' C interface, and nothing safe beneath this crate offers it"
)]

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::ffi::c_void;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::iter::once;
use std::sync::Arc;
use std::thread::{self, sleep};
use std::time::Duration;

use pamba::{Fit, Picture, Undecoded};
use pamba_host::processes::{StartStep, Stop, Unanswered};

use crate::{WindowThread, beside};

/// Text in UTF-16, as the clipboard names it.
const UNICODE_TEXT: u32 = 13;
/// A picture as a device-independent bitmap with its header's fifth form, which carries alpha.
const DIBV5: u32 = 17;
/// The registered format programs read a PNG picture from.
const PNG: &str = "PNG";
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
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalLock(block: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(block: *mut c_void) -> i32;
    fn GlobalFree(block: *mut c_void) -> *mut c_void;
    fn GetLastError() -> u32;
}

/// What a copy puts on the clipboard: words, a picture with its words, and whether Windows may keep
/// it beyond the clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Copied {
    words: Box<str>,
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
enum Kept {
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
            picture: Some(Bytes(bytes)),
            kept: Kept::Here,
        }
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
/// opened: its words, where it has any or no picture, then its picture's formats as `pictured`
/// gives them; and the reason the picture was left out, where it was.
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
    match pictured {
        Ok(picture) => {
            formats.extend(picture);
            (formats, None)
        }
        Err(undecoded) => (formats, Some(undecoded)),
    }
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
        format: pamba::Format::Png,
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
/// [`copies`](crate::copies) gives.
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
/// # use pamba::Sender;
/// # use pamba_windows::{Copied, Uncopied};
/// # enum Effect { CopyNumber(String) }
/// # enum Message { Copied(Result<(), Uncopied>) }
/// # fn perform(effect: Effect, messages: &Sender<Message>) {
/// match effect {
///     // A client's number names a person: kept out of clipboard history.
///     Effect::CopyNumber(number) => {
///         let messages = messages.clone();
///         pamba_windows::copy(&Copied::protected(number), move |copied| {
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
    fn a_plain_copy_carries_no_format_beside_its_text() {
        let none: [&str; 0] = [];
        assert_eq!(Copied::plain("3,500.00").protections(), none);
    }
}
