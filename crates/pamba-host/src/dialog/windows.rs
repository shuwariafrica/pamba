//! Windows' task dialog.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows shows its task dialog through its C interface alone, and nothing safe beneath this crate offers it"
)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;

use super::{Press, Progress, Told, Tone};
use crate::Refused;
use crate::found::Library;
use crate::refused::windows::{hresult, last, refused};

type Window = *mut c_void;

/// `commctrl/mod.rs:4071`.
const SIZE_TO_CONTENT: u32 = 16_777_216;
/// `commctrl/mod.rs:4059`: Escape and the close box close it.
const ALLOW_CANCELLATION: u32 = 8;
/// `commctrl/mod.rs:4070`.
const SHOW_PROGRESS_BAR: u32 = 512;
/// `commctrl/mod.rs:4060`.
const CALLBACK_TIMER: u32 = 2048;
/// `commctrl/mod.rs:4049`.
const CANCEL_BUTTON: u32 = 8;
/// `commctrl/mod.rs:4050`.
const CLOSE_BUTTON: u32 = 32;
/// `commctrl/mod.rs:4052`.
const OK_BUTTON: u32 = 1;
/// `commctrl/mod.rs:4106`.
const INFORMATION_ICON: usize = 65533;
/// `commctrl/mod.rs:4105`.
const ERROR_ICON: usize = 65534;
/// `commctrl/mod.rs:4095`.
const CREATED: u32 = 0;
/// `commctrl/mod.rs:4103`.
const TIMER: u32 = 4;
/// `commctrl/mod.rs:4094`.
const BUTTON_CLICKED: u32 = 2;
/// `commctrl/mod.rs:4090`.
const SET_RANGE: u32 = 1129;
/// `commctrl/mod.rs:4089`.
const SET_POSITION: u32 = 1130;
/// `commctrl/mod.rs:4082`.
const ENABLE_BUTTON: u32 = 1135;
/// `commctrl/mod.rs:4079`.
const CLICK_BUTTON: u32 = 1126;
/// `winuser/mod.rs:3065`.
const CANCEL: usize = 2;
/// `winerror/mod.rs:6812`, `S_FALSE`: the press is not taken, and the dialog stays.
const KEEP_OPEN: i32 = 1;
/// `winerror/mod.rs:3581`.
const PROC_NOT_FOUND: u32 = 127;

/// `commctrl/mod.rs:3095`.
type Callback = unsafe extern "system" fn(Window, u32, usize, isize, isize) -> i32;

/// `TASKDIALOGCONFIG` (`commctrl/mod.rs:3454`), packed as Windows packs it; its two unions given as the
/// pointer each holds.
#[repr(C, packed(1))]
struct Config {
    size: u32,
    parent: Window,
    instance: *mut c_void,
    flags: u32,
    common_buttons: u32,
    title: *const u16,
    main_icon: *const u16,
    instruction: *const u16,
    content: *const u16,
    button_count: u32,
    buttons: *const c_void,
    default_button: i32,
    radio_count: u32,
    radios: *const c_void,
    default_radio: i32,
    verification: *const u16,
    expanded: *const u16,
    expanded_control: *const u16,
    collapsed_control: *const u16,
    footer_icon: *const u16,
    footer: *const u16,
    callback: Option<Callback>,
    callback_data: isize,
    width: u32,
}

/// `commctrl/mod.rs:139`.
type TaskDialogIndirect =
    unsafe extern "system" fn(*const Config, *mut i32, *mut i32, *mut i32) -> i32;
/// `winuser/mod.rs:1132`.
type SendMessage = unsafe extern "system" fn(Window, u32, usize, isize) -> isize;

/// The task dialog's call, from the Common Controls the program's manifest asks for.
fn shown() -> Result<(Library, TaskDialogIndirect), Refused> {
    let library = Library::as_manifested("comctl32.dll").ok_or_else(last)?;
    let call = library
        .function(c"TaskDialogIndirect")
        // SAFETY: the function's declaration, cited at its type, states this type.
        .map(|function| unsafe {
            std::mem::transmute::<unsafe extern "system" fn(), TaskDialogIndirect>(function)
        })
        .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))?;
    Ok((library, call))
}

fn text(words: &str) -> Vec<u16> {
    words.encode_utf16().chain(std::iter::once(0)).collect()
}

fn config(title: &[u16], instruction: Option<&[u16]>, words: &[u16], told: &Told<'_>) -> Config {
    let icon = match told.tone {
        Tone::Plain => null(),
        Tone::Information => std::ptr::without_provenance(INFORMATION_ICON),
        Tone::Error => std::ptr::without_provenance(ERROR_ICON),
    };
    Config {
        size: u32::try_from(size_of::<Config>()).unwrap_or(0),
        parent: null_mut(),
        instance: null_mut(),
        flags: SIZE_TO_CONTENT | ALLOW_CANCELLATION,
        common_buttons: match told.press {
            Press::Ok => OK_BUTTON,
            Press::Close => CLOSE_BUTTON,
        },
        title: title.as_ptr(),
        main_icon: icon,
        instruction: instruction.map_or(null(), <[u16]>::as_ptr),
        content: words.as_ptr(),
        button_count: 0,
        buttons: null(),
        default_button: 0,
        radio_count: 0,
        radios: null(),
        default_radio: 0,
        verification: null(),
        expanded: null(),
        expanded_control: null(),
        collapsed_control: null(),
        footer_icon: null(),
        footer: null(),
        callback: None,
        callback_data: 0,
        width: 0,
    }
}

pub(super) fn tell(told: &Told<'_>) -> Result<(), Refused> {
    let (_library, call) = shown()?;
    let (title, words) = (text(told.title), text(told.words));
    let instruction = told.instruction.map(text);
    let config = config(&title, instruction.as_deref(), &words, told);
    // SAFETY: the configuration and every text it names live for the call, which returns once she
    // closes the dialog; no out-parameter is asked for.
    let answer = unsafe { call(&raw const config, null_mut(), null_mut(), null_mut()) };
    if answer < 0 {
        return Err(refused(answer));
    }
    Ok(())
}

/// What the progress dialog's callback reads: the work's progress, and how to send to the dialog.
struct Shared<'a> {
    progress: &'a Progress,
    send: SendMessage,
}

/// The progress dialog's callback: its bar kept to the work's progress, her stop taken until the
/// work cannot stop, and the dialog closed once the work has ended.
unsafe extern "system" fn shown_progress(
    window: Window,
    notification: u32,
    button: usize,
    _: isize,
    data: isize,
) -> i32 {
    // SAFETY: the data is the `Shared` the dialog was shown with, which outlives the dialog.
    let Some(shared) =
        (unsafe { std::ptr::with_exposed_provenance::<Shared<'_>>(data.cast_unsigned()).as_ref() })
    else {
        return 0;
    };
    // SAFETY: the window is the dialog's, live for its callback.
    let send = |message, w, l| unsafe { (shared.send)(window, message, w, l) };
    let progress = shared.progress;
    match notification {
        CREATED => {
            send(SET_RANGE, 0, 1000 << 16);
        }
        TIMER => {
            send(
                SET_POSITION,
                usize::try_from(progress.thousandths.load(Ordering::Relaxed)).unwrap_or(0),
                0,
            );
            if progress.ended.load(Ordering::Acquire) {
                send(ENABLE_BUTTON, CANCEL, 1);
                send(CLICK_BUTTON, CANCEL, 0);
            } else {
                let stoppable = progress.stoppable.load(Ordering::Relaxed)
                    && !progress.asked_to_stop.load(Ordering::Relaxed);
                send(ENABLE_BUTTON, CANCEL, isize::from(stoppable));
            }
        }
        BUTTON_CLICKED if !progress.ended.load(Ordering::Acquire) => {
            if button == CANCEL && progress.stoppable.load(Ordering::Relaxed) {
                progress.asked_to_stop.store(true, Ordering::Relaxed);
                send(ENABLE_BUTTON, CANCEL, 0);
            }
            return KEEP_OPEN;
        }
        _ => {}
    }
    0
}

pub(super) fn progress(told: &Told<'_>, progress: &Progress) -> Result<(), Refused> {
    let (_library, call) = shown()?;
    let user32 = Library::system("user32.dll").ok_or_else(last)?;
    let send = user32
        .function(c"SendMessageW")
        // SAFETY: the function's declaration, cited at its type, states this type.
        .map(|function| unsafe { std::mem::transmute::<unsafe extern "system" fn(), SendMessage>(function) })
        .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))?;
    let shared = Shared { progress, send };
    let (title, words) = (text(told.title), text(told.words));
    let instruction = told.instruction.map(text);
    let mut config = config(&title, instruction.as_deref(), &words, told);
    config.flags |= SHOW_PROGRESS_BAR | CALLBACK_TIMER;
    config.common_buttons = CANCEL_BUTTON;
    config.callback = Some(shown_progress);
    config.callback_data = std::ptr::from_ref(&shared)
        .expose_provenance()
        .cast_signed();
    // SAFETY: the configuration, every text it names and the shared state live for the call, which
    // returns once the dialog has closed.
    let answer = unsafe { call(&raw const config, null_mut(), null_mut(), null_mut()) };
    if answer < 0 {
        return Err(refused(answer));
    }
    Ok(())
}
