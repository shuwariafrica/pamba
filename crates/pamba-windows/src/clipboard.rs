//! The clipboard, through Windows itself.

#![allow(
    unsafe_code,
    reason = "the clipboard is reached through Windows' C interface, and nothing safe beneath this crate offers it"
)]

use std::error::Error;
use std::ffi::c_void;
use std::fmt;
use std::iter::once;
use std::thread::sleep;
use std::time::Duration;

use crate::beside;

/// Text in UTF-16, as the clipboard names it.
const UNICODE_TEXT: u32 = 13;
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

/// What a copy puts on the clipboard: her text, and whether Windows may keep it beyond the clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Copied {
    text: Box<str>,
    kept: Kept,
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
            text: text.into(),
            kept: Kept::AsAny,
        }
    }

    /// `text`, which Windows keeps out of clipboard history (Win+V) and does not send to the
    /// person's other devices: whatever names or reaches a person, so that it is not shown to the
    /// next person at a shared desk. It stays on the clipboard until something else is copied.
    pub fn protected(text: impl Into<Box<str>>) -> Self {
        Self {
            text: text.into(),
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

/// Why text was not put on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncopied {
    /// No window of the program stands on the thread that asked.
    NoWindow,
    /// Another program held the clipboard open for as long as it was asked for.
    Held,
    /// Windows refused, with its own code for why.
    Refused(u32),
}

impl fmt::Display for Uncopied {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindow => formatter.write_str("no window of the program stands on this thread"),
            Self::Held => formatter.write_str("another program holds the clipboard open"),
            Self::Refused(code) => {
                write!(formatter, "Windows refused the clipboard (error {code})")
            }
        }
    }
}

impl Error for Uncopied {}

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

/// Makes `copied` the whole content of the clipboard, which this thread holds open: first each
/// protection it carries, then its text, so that where Windows refuses a protection no text is left
/// on the clipboard unprotected.
fn put(copied: &Copied) -> Result<(), Uncopied> {
    // SAFETY: the call takes no argument, and this thread holds the clipboard open.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(refused());
    }
    for name in copied.protections() {
        let name: Vec<u16> = name.encode_utf16().chain(once(0)).collect();
        // SAFETY: `name` is a UTF-16 string ended by a zero unit, and lives across the call.
        let format = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
        if format == 0 {
            return Err(refused());
        }
        set(format, &0_u32.to_ne_bytes())?;
    }
    let wide: Vec<u16> = copied.text.encode_utf16().chain(once(0)).collect();
    let bytes: Vec<u8> = wide.iter().flat_map(|unit| unit.to_ne_bytes()).collect();
    set(UNICODE_TEXT, &bytes)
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

/// Puts `copied` on the clipboard as its whole content, for the program's window: what a menu's
/// Copy does, as Ctrl+C does on a place that [`copies`](crate::copies) gives.
///
/// It is called where a program's effects are performed: on the window's thread, while the
/// window stands. Where another program holds the clipboard open it asks again for at most
/// forty milliseconds.
///
/// ```no_run
/// # use pamba_windows::Copied;
/// # enum Effect { CopyNumber(String) }
/// # enum Message { Copied(Result<(), pamba_windows::Uncopied>) }
/// # fn perform(effect: Effect) -> Message {
/// match effect {
///     // A client's number names a person: kept out of clipboard history.
///     Effect::CopyNumber(number) => Message::Copied(pamba_windows::copy(&Copied::protected(number))),
/// }
/// # }
/// ```
///
/// # Errors
///
/// [`Uncopied::NoWindow`] where no window of the program stands on this thread;
/// [`Uncopied::Held`] where another program kept the clipboard open throughout; and
/// [`Uncopied::Refused`] with Windows' code where it refused a step.
pub fn copy(copied: &Copied) -> Result<(), Uncopied> {
    let window = beside::window().ok_or(Uncopied::NoWindow)?;
    open(window)?;
    let put = put(copied);
    // SAFETY: this thread opened the clipboard just above and closes it once.
    unsafe {
        CloseClipboard();
    }
    put
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn a_plain_copy_carries_no_format_beside_its_text() {
        let none: [&str; 0] = [];
        assert_eq!(Copied::plain("3,500.00").protections(), none);
    }
}
