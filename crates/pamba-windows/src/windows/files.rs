//! Windows' own dialogs in which she chooses a file to save to or to open.
//!
//! [`save_file`] and [`open_file`] show them over the program's window, which takes no input while
//! one stands and goes on drawing: the dialog runs its own loop on a thread of its own, so the
//! window's thread is never held, and what she chose comes back to the window's thread.

#![allow(
    unsafe_code,
    reason = "Windows' common item dialogs are reached through COM, and nothing safe beneath this crate offers them"
)]

use std::cell::RefCell;
use std::ffi::{OsString, c_void};
use std::fs::File;
use std::io::{self, Read as _};
use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::thread::{self, LocalKey};

use crate::logic::{Attachment, FileType, Open, Opened, Save, Unattached, Unchosen, Unopened};
use windows_core::{HRESULT, HSTRING, IUnknown, PCWSTR, PWSTR};

use self::bindings::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COMDLG_FILTERSPEC,
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, FOS_ALLOWMULTISELECT,
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOREADONLYRETURN, FOS_OVERWRITEPROMPT,
    FOS_PATHMUSTEXIST, FOS_STRICTFILETYPES, FileOpenDialog, FileSaveDialog, IFileDialog,
    IFileOpenDialog, IFileSaveDialog, IShellItem, SIGDN_FILESYSPATH,
};
use crate::windows::{WindowThread, beside};

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetFocus() -> *mut c_void;
    fn SetFocus(window: *mut c_void) -> *mut c_void;
    fn IsWindow(window: *mut c_void) -> i32;
}

/// What `Show` answers where she closed the dialog without choosing: `ERROR_CANCELLED` as an
/// `HRESULT`.
const CANCELLED: HRESULT = HRESULT(0x8007_04C7_u32.cast_signed());

/// What an ask is answered with, on the window's thread.
type Done<T> = Box<dyn FnOnce(T)>;
/// Where a dialog's ask is kept while the dialog stands.
type Slot<T> = LocalKey<RefCell<Option<Done<T>>>>;
/// What came of a save dialog.
type Saved = Result<Option<PathBuf>, Unchosen>;
/// What came of an open dialog.
type Read = Result<Option<Opened>, Unopened>;
/// What came of an open dialog choosing files to attach.
type Attached = Result<Vec<Attachment>, Unattached>;

thread_local! {
    /// The ask of the save dialog standing over the window on this thread, where one does.
    static SAVING: RefCell<Option<Done<Saved>>> = const { RefCell::new(None) };
    /// The ask of the open dialog standing over the window on this thread, where one does.
    static OPENING: RefCell<Option<Done<Read>>> = const { RefCell::new(None) };
    /// The ask of the open dialog choosing files to attach, where one stands.
    static ATTACHING: RefCell<Option<Done<Attached>>> = const { RefCell::new(None) };
}

/// Shows Windows' dialog for saving a file over the window, and gives `done` the path she chose,
/// or `None` where she closed it without choosing: what a program's effect comes to where its
/// logic needs a place to write a file to.
///
/// Called while an effect is performed, on the window's thread, which the dialog does not hold.
/// `done` is called once, on that thread, with what came of it; send that on as a message of the
/// program's. Where the window goes before she chooses, `done` is dropped uncalled.
///
/// The path is where the program writes; nothing is written to it here. Where the file is already
/// there, she has confirmed replacing it. A name she gives without an extension takes the first
/// [`FileType`]'s first one, and where any kind is offered she can save only as one of them.
///
/// The dialog is Windows' own, so its words and its folders are hers: the program gives the name
/// and the kinds, and Windows the rest. One dialog for choosing a file stands over a window at a
/// time.
///
/// # Errors
///
/// `done` is given [`Unchosen::NoWindow`] where no window of the program stands on this thread,
/// [`Unchosen::Open`] where a dialog for choosing a file already stands over it, and
/// [`Unchosen::Refused`] with Windows' code where Windows did not show the dialog.
pub fn save_file(save: &Save, done: impl FnOnce(Result<Option<PathBuf>, Unchosen>) + 'static) {
    let name = HSTRING::from(save.name());
    let kinds = Kinds::of(save.types());
    ask(&SAVING, Box::new(done), Err, move |owner| {
        saved(owner, &name, &kinds).map_err(|code| Unchosen::Refused(code.0))
    });
}

/// Shows Windows' dialog for opening a file over the window, reads the file she chose, and gives
/// `done` its path and bytes, or `None` where she closed the dialog without choosing: what a
/// program's effect comes to where its logic takes a file in.
///
/// Called while an effect is performed, on the window's thread, which neither the dialog nor the
/// read holds. `done` is called once, on that thread, with what came of it; send that on as a
/// message of the program's. Where the window goes before she chooses, `done` is dropped
/// uncalled.
///
/// No more than [`Open::most`] bytes and one are read of the file, so a file larger than that is
/// refused without being read whole, as is one that grows past it while it is read. Where any
/// [`FileType`] is offered, she is shown only the files of those kinds; she can still type a name
/// of another. One dialog for choosing a file stands over a window at a time.
///
/// # Errors
///
/// `done` is given [`Unopened::Unchosen`] where the dialog was not shown, as for [`save_file`];
/// [`Unopened::TooLarge`] where the file she chose holds more than the most asked for; and
/// [`Unopened::Unread`] where it could not be read.
pub fn open_file(open: &Open, done: impl FnOnce(Result<Option<Opened>, Unopened>) + 'static) {
    let kinds = Kinds::of(open.types());
    let most = open.most();
    ask(
        &OPENING,
        Box::new(done),
        |unchosen| Err(Unopened::Unchosen(unchosen)),
        move |owner| match chosen_to_open(owner, &kinds) {
            Ok(Some(path)) => read(path, most).map(Some),
            Ok(None) => Ok(None),
            Err(code) => Err(Unopened::Unchosen(Unchosen::Refused(code.0))),
        },
    );
}

/// Shows Windows' open dialog over the program's window, she choosing any number of files of the
/// kinds `open` offers, and hands `done` each she chose as an [`Attachment`], reading nothing of
/// any: a file a sync client keeps as a placeholder is not fetched. An empty list says she closed
/// the dialog on none. [`Open::most`] bounds no attachment: nothing is read until it is sent.
///
/// # Errors
///
/// `done` is given [`Unattached::Unchosen`] where the dialog was not shown, as for [`open_file`],
/// and [`Unattached::Unread`] where how a file she chose stands could not be read.
pub fn attach_files(open: &Open, done: impl FnOnce(Result<Vec<Attachment>, Unattached>) + 'static) {
    let kinds = Kinds::of(open.types());
    ask(
        &ATTACHING,
        Box::new(done),
        |unchosen| Err(Unattached::Unchosen(unchosen)),
        move |owner| match chosen_to_attach(owner, &kinds) {
            Ok(paths) => paths
                .into_iter()
                .map(|path| {
                    Attachment::of_file(path.clone()).map_err(|error| Unattached::Unread {
                        path,
                        kind: error.kind(),
                    })
                })
                .collect(),
            Err(code) => Err(Unattached::Unchosen(Unchosen::Refused(code.0))),
        },
    );
}

/// The program's window, as the dialog's owner, carried to the dialog's thread.
///
/// A window's handle names it to Windows from any thread; the dialog asks nothing of it but to be
/// its owner.
#[derive(Clone, Copy)]
struct Owner(usize);

impl Owner {
    fn handle(self) -> *mut bindings::HWND__ {
        self.0 as *mut bindings::HWND__
    }
}

/// Keeps `done` for the dialog's answer and shows the dialog `chosen` shows on a thread of its
/// own; or answers at once where it cannot be shown.
fn ask<T: Send + 'static>(
    slot: &'static Slot<T>,
    done: Done<T>,
    unchosen: impl FnOnce(Unchosen) -> T,
    chosen: impl FnOnce(Owner) -> T + Send + 'static,
) {
    if SAVING.with_borrow(Option::is_some)
        || OPENING.with_borrow(Option::is_some)
        || ATTACHING.with_borrow(Option::is_some)
    {
        done(unchosen(Unchosen::Open));
        return;
    }
    let Some(window) = beside::window() else {
        done(unchosen(Unchosen::NoWindow));
        return;
    };
    let owner = Owner(window as usize);
    // SAFETY: `GetFocus` takes nothing and keeps nothing; it answers for this thread's queue.
    let focused = Owner(unsafe { GetFocus() } as usize);
    let thread = WindowThread::current();
    slot.set(Some(done));
    let shown = thread::Builder::new()
        .name("pamba file dialog".to_owned())
        .spawn(move || {
            let answer = in_apartment(|| chosen(owner));
            // Where the window has gone, the answer is dropped with its ask.
            let _ = thread.run(move |_| {
                restore(focused);
                if let Some(done) = slot.with_borrow_mut(Option::take) {
                    done(answer);
                }
            });
        });
    if let Err(unmade) = shown
        && let Some(done) = slot.with_borrow_mut(Option::take)
    {
        done(unchosen(Unchosen::Refused(from_win32(&unmade))));
    }
}

/// Runs `work` in a single-threaded apartment, which Windows' dialogs need, on this thread that
/// is the dialog's alone.
fn in_apartment<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: called once on a thread made for the dialog, before any other COM call on it.
    let joined = unsafe {
        CoInitializeEx(
            None,
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned(),
        )
    };
    let answer = work();
    if joined.is_ok() {
        // SAFETY: balances the `CoInitializeEx` that succeeded above, after every interface
        // `work` made has been dropped with it.
        unsafe { CoUninitialize() };
    }
    answer
}

/// Gives the keyboard back to the part of the window that held it when the dialog was asked for:
/// Windows leaves it nowhere once a dialog of another thread closes over the window.
fn restore(focused: Owner) {
    let focused = focused.0 as *mut c_void;
    // SAFETY: `IsWindow` takes any value for a handle; `SetFocus` is called on the thread whose
    // window held the keyboard, as it must be, and only while Windows still knows that window.
    unsafe {
        if !focused.is_null() && IsWindow(focused) != 0 {
            SetFocus(focused);
        }
    }
}

/// The kinds of file offered, held as Windows' dialog takes them: each kind's words, and its
/// extensions as patterns, such as `*.csv;*.txt`.
struct Kinds {
    kinds: Vec<(HSTRING, HSTRING)>,
    /// The first kind's first extension, which a name she gives without one takes.
    first: Option<HSTRING>,
}

impl Kinds {
    fn of(types: &[FileType]) -> Self {
        Self {
            kinds: types
                .iter()
                .map(|kind| (HSTRING::from(kind.label()), HSTRING::from(patterns(kind))))
                .collect(),
            first: types
                .first()
                .and_then(|kind| kind.extensions().first())
                .map(|extension| HSTRING::from(extension.as_str())),
        }
    }

    /// Offers the kinds in `dialog`. The specifications point into `self`, which outlives the
    /// dialog's call.
    fn offer(&self, dialog: &IFileDialog) -> windows_core::Result<()> {
        if self.kinds.is_empty() {
            return Ok(());
        }
        let specs: Vec<COMDLG_FILTERSPEC> = self
            .kinds
            .iter()
            .map(|(label, patterns)| COMDLG_FILTERSPEC {
                pszName: PCWSTR(label.as_ptr()),
                pszSpec: PCWSTR(patterns.as_ptr()),
            })
            .collect();
        let count =
            u32::try_from(specs.len()).map_err(|_| windows_core::Error::from(E_INVALIDARG))?;
        // SAFETY: `specs` holds `count` specifications whose strings `self` keeps alive; the
        // dialog copies them before this returns.
        unsafe { dialog.SetFileTypes(count, specs.as_ptr()) }.ok()?;
        if let Some(first) = &self.first {
            // SAFETY: the dialog copies the extension before this returns.
            unsafe { dialog.SetDefaultExtension(first) }.ok()?;
        }
        Ok(())
    }
}

/// `E_INVALIDARG`, for more kinds of file than Windows' dialog can count.
const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057_u32.cast_signed());

/// A kind's extensions as the dialog's patterns; any file where it names none.
fn patterns(kind: &FileType) -> String {
    if kind.extensions().is_empty() {
        return "*.*".to_owned();
    }
    kind.extensions()
        .iter()
        .map(|extension| format!("*.{extension}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Shows the save dialog over `owner` and answers with the path she chose.
fn saved(owner: Owner, name: &HSTRING, kinds: &Kinds) -> Result<Option<PathBuf>, HRESULT> {
    let saving = || -> windows_core::Result<Option<PathBuf>> {
        // SAFETY: on the dialog's own apartment thread; the class and interface are Windows' own.
        let dialog: IFileSaveDialog = unsafe {
            CoCreateInstance(
                &FileSaveDialog,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER.cast_unsigned(),
            )
        }?;
        let common: &IFileDialog = &dialog;
        with_options(
            common,
            FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST
                | FOS_OVERWRITEPROMPT
                | FOS_NOREADONLYRETURN
                | if kinds.kinds.is_empty() {
                    0
                } else {
                    FOS_STRICTFILETYPES
                },
        )?;
        kinds.offer(common)?;
        // SAFETY: the dialog copies the name before this returns.
        unsafe { common.SetFileName(name) }.ok()?;
        chosen(common, owner)
    };
    saving().map_err(|error| error.code())
}

/// Shows the open dialog over `owner` and answers with the path she chose.
fn chosen_to_open(owner: Owner, kinds: &Kinds) -> Result<Option<PathBuf>, HRESULT> {
    let opening = || -> windows_core::Result<Option<PathBuf>> {
        // SAFETY: on the dialog's own apartment thread; the class and interface are Windows' own.
        let dialog: IFileOpenDialog = unsafe {
            CoCreateInstance(
                &FileOpenDialog,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER.cast_unsigned(),
            )
        }?;
        let common: &IFileDialog = &dialog;
        with_options(
            common,
            FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST,
        )?;
        kinds.offer(common)?;
        chosen(common, owner)
    };
    opening().map_err(|error| error.code())
}

/// Adds `options` to those Windows gives the dialog.
fn with_options(dialog: &IFileDialog, options: i32) -> windows_core::Result<()> {
    let mut given = 0;
    // SAFETY: `given` is written by the call before it returns.
    unsafe { dialog.GetOptions(&raw mut given) }.ok()?;
    // SAFETY: the options are Windows' own flags.
    unsafe { dialog.SetOptions(given | options.cast_unsigned()) }.ok()
}

/// Shows `dialog` over `owner` until she closes it, and answers with the path she chose, or
/// `None` where she chose none.
fn chosen(dialog: &IFileDialog, owner: Owner) -> windows_core::Result<Option<PathBuf>> {
    // SAFETY: `owner` names the program's window, which the dialog only takes as its owner.
    let shown = unsafe { dialog.Show(Some(owner.handle())) };
    if shown == CANCELLED {
        return Ok(None);
    }
    shown.ok()?;
    // SAFETY: the dialog was closed on a choice, so it holds one.
    let item = unsafe { dialog.GetResult() }?;
    path_of(&item).map(Some)
}

/// Shows the open dialog over `owner`, letting her choose any number of files, and answers with
/// the path of each she chose, none where she closed it on none.
fn chosen_to_attach(owner: Owner, kinds: &Kinds) -> Result<Vec<PathBuf>, HRESULT> {
    let attaching = || -> windows_core::Result<Vec<PathBuf>> {
        // SAFETY: on the dialog's own apartment thread; the class and interface are Windows' own.
        let dialog: IFileOpenDialog = unsafe {
            CoCreateInstance(
                &FileOpenDialog,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER.cast_unsigned(),
            )
        }?;
        let common: &IFileDialog = &dialog;
        with_options(
            common,
            FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT,
        )?;
        kinds.offer(common)?;
        // SAFETY: `owner` names the program's window, which the dialog only takes as its owner.
        let shown = unsafe { common.Show(Some(owner.handle())) };
        if shown == CANCELLED {
            return Ok(Vec::new());
        }
        shown.ok()?;
        // SAFETY: the dialog was closed on a choice, so it holds one or more.
        let items = unsafe { dialog.GetResults() }?;
        let mut count = 0;
        // SAFETY: `count` is written by the call before it returns.
        unsafe { items.GetCount(&raw mut count) }.ok()?;
        (0..count)
            // SAFETY: each index is below the count the array gave.
            .map(|index| unsafe { items.GetItemAt(index) }.and_then(|item| path_of(&item)))
            .collect()
    };
    attaching().map_err(|error| error.code())
}

/// The path in the file system of `item`, which the dialog's options keep to files there.
fn path_of(item: &IShellItem) -> windows_core::Result<PathBuf> {
    let mut path = PWSTR::null();
    // SAFETY: `path` is written by the call; Windows allocates it, and it is freed below.
    unsafe { item.GetDisplayName(SIGDN_FILESYSPATH, &raw mut path) }.ok()?;
    // SAFETY: Windows wrote a string ended by a zero, which stands until it is freed below.
    let wide = OsString::from_wide(unsafe { path.as_wide() });
    // SAFETY: `path` was allocated by Windows' task allocator for this call, and is freed once.
    unsafe { CoTaskMemFree(path.as_ptr().cast()) };
    Ok(PathBuf::from(wide))
}

/// Reads the file at `path` where it holds no more than `most` bytes.
fn read(path: PathBuf, most: u64) -> Result<Opened, Unopened> {
    let read = File::open(&path).and_then(|file| {
        let held = file.metadata()?.len();
        Ok(bounded(file, held, most))
    });
    match read {
        Ok(Ok(bytes)) => Ok(Opened { path, bytes }),
        Ok(Err(Bounded::TooLarge)) => Err(Unopened::TooLarge { path, most }),
        Ok(Err(Bounded::Unread(error))) | Err(error) => Err(Unopened::Unread {
            path,
            kind: error.kind(),
        }),
    }
}

/// Why a file was not read whole.
#[derive(Debug)]
enum Bounded {
    /// It holds more than the most asked for.
    TooLarge,
    /// Windows refused a read of it.
    Unread(io::Error),
}

/// What `file` holds, where it said it held `held` bytes and may hold no more than `most`. A file
/// said to hold more is not read; one that holds more than it said is read no further than a byte
/// past the most.
fn bounded(file: impl io::Read, held: u64, most: u64) -> Result<Vec<u8>, Bounded> {
    if held > most {
        return Err(Bounded::TooLarge);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(held).unwrap_or(0));
    file.take(most.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(Bounded::Unread)?;
    if u64::try_from(bytes.len()).map_or(true, |read| read > most) {
        return Err(Bounded::TooLarge);
    }
    Ok(bytes)
}

/// Windows' code for a thread it did not make, as an `HRESULT`.
fn from_win32(unmade: &io::Error) -> i32 {
    // `E_OUTOFMEMORY` where the error carries no code of Windows', as a thread not made is.
    unmade
        .raw_os_error()
        .and_then(|code| u32::try_from(code).ok())
        .filter(|&code| code != 0)
        .map_or(0x8007_000E_u32, |code| (code & 0xFFFF) | 0x8007_0000)
        .cast_signed()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::{self, ErrorKind, Read};
    use std::rc::Rc;

    use crate::logic::{FileType, Open, Save, Unattached, Unchosen, Unopened};

    use super::{
        ATTACHING, Bounded, SAVING, attach_files, bounded, open_file, patterns, save_file,
    };

    #[test]
    fn a_kind_offers_each_of_its_extensions_as_a_pattern() {
        assert_eq!(
            patterns(&FileType::new("Tables", ["csv", ".tsv"])),
            "*.csv;*.tsv"
        );
    }

    #[test]
    fn a_kind_with_no_extension_offers_every_file() {
        assert_eq!(patterns(&FileType::new("Any", Vec::<String>::new())), "*.*");
    }

    #[test]
    fn a_file_of_the_most_bytes_is_read_whole() {
        let bytes = bounded(&[7_u8; 16][..], 16, 16).unwrap();
        assert_eq!(bytes, [7_u8; 16]);
    }

    #[test]
    fn a_file_said_to_hold_more_than_the_most_is_not_read() {
        assert!(matches!(bounded(Refusing, 17, 16), Err(Bounded::TooLarge)));
    }

    #[test]
    fn a_file_that_grew_past_the_most_is_read_to_a_byte_past_it() {
        let mut counted = Counted { given: 0, most: 16 };
        assert!(matches!(
            bounded(&mut counted, 16, 16),
            Err(Bounded::TooLarge)
        ));
        assert_eq!(counted.given, 17);
    }

    #[test]
    fn a_read_refused_is_unread_with_its_kind() {
        assert!(matches!(
            bounded(Refusing, 4, 16),
            Err(Bounded::Unread(error)) if error.kind() == ErrorKind::PermissionDenied
        ));
    }

    /// A file Windows refuses every read of.
    struct Refusing;

    impl Read for Refusing {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(ErrorKind::PermissionDenied.into())
        }
    }

    /// A file without end, counting the bytes it gives, which refuses to give more than `most`
    /// and one, so that a read past the bound fails here rather than running on.
    struct Counted {
        given: usize,
        most: usize,
    }

    impl Read for &mut Counted {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            into.fill(7);
            self.given += into.len();
            assert!(
                self.given <= self.most + 1,
                "{} bytes were asked of a file bounded at {}",
                self.given,
                self.most
            );
            Ok(into.len())
        }
    }

    #[test]
    fn no_dialog_is_shown_where_no_window_stands() {
        let answer = Rc::new(RefCell::new(None));
        let told = Rc::clone(&answer);
        save_file(&Save::new("Journal.csv"), move |saved| {
            *told.borrow_mut() = Some(saved);
        });
        assert_eq!(answer.take(), Some(Err(Unchosen::NoWindow)));
    }

    #[test]
    fn a_second_dialog_is_refused_while_one_stands() {
        SAVING.set(Some(Box::new(|_| {})));
        let answer = Rc::new(RefCell::new(None));
        let told = Rc::clone(&answer);
        open_file(&Open::new(16), move |opened| {
            *told.borrow_mut() = Some(opened);
        });
        SAVING.set(None);
        assert_eq!(answer.take(), Some(Err(Unopened::Unchosen(Unchosen::Open))));
    }

    #[test]
    fn attaching_stands_as_a_dialog_beside_the_others() {
        ATTACHING.set(Some(Box::new(|_| {})));
        let opened = Rc::new(RefCell::new(None));
        let told = Rc::clone(&opened);
        open_file(&Open::new(16), move |answer| {
            *told.borrow_mut() = Some(answer);
        });
        ATTACHING.set(None);
        assert_eq!(opened.take(), Some(Err(Unopened::Unchosen(Unchosen::Open))));

        SAVING.set(Some(Box::new(|_| {})));
        let attached = Rc::new(RefCell::new(None));
        let told = Rc::clone(&attached);
        attach_files(&Open::new(16), move |answer| {
            *told.borrow_mut() = Some(answer);
        });
        SAVING.set(None);
        assert_eq!(
            attached.take(),
            Some(Err(Unattached::Unchosen(Unchosen::Open)))
        );
    }
}
