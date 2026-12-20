//! Windows' task dialog.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows shows its task dialog through its C interface alone, and nothing safe beneath this crate offers it"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;

use super::{Choice, Chosen, Press, Progress, Set, Told, Tone, UNCHANGED, footer_markup, unlinked};
use crate::Refused;
use crate::found::Library;
use crate::refused::windows::{hresult, last, refused};

type Window = *mut c_void;

/// `commctrl/mod.rs:4071`.
const SIZE_TO_CONTENT: u32 = 16_777_216;
/// `commctrl/mod.rs:4059`: Escape, the close box and Alt+F4 close it.
const ALLOW_CANCELLATION: u32 = 8;
/// `commctrl/mod.rs:4062`: links in the dialog's words and its footer.
const ENABLE_HYPERLINKS: u32 = 1;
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
/// `commctrl/mod.rs:4108`.
const WARNING_ICON: usize = 65535;
/// `commctrl/mod.rs:4095`.
const CREATED: u32 = 0;
/// `commctrl/mod.rs:4103`.
const TIMER: u32 = 4;
/// `commctrl/mod.rs:4094`.
const BUTTON_CLICKED: u32 = 2;
/// `commctrl/mod.rs:4100`.
const HYPERLINK_CLICKED: u32 = 3;
/// `commctrl/mod.rs:4086`.
const SET_ELEMENT_TEXT: u32 = 1132;
/// `commctrl/mod.rs:4087`: the bar shown as one moving without a measure, or measured.
const SET_MARQUEE_PROGRESS_BAR: u32 = 1127;
/// `commctrl/mod.rs:4088`: the moving bar set moving.
const SET_PROGRESS_BAR_MARQUEE: u32 = 1131;
/// `commctrl/mod.rs:4055`.
const CONTENT: usize = 0;
/// `commctrl/mod.rs:4058`.
const MAIN_INSTRUCTION: usize = 3;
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

/// `TASKDIALOG_BUTTON` (`commctrl/mod.rs:3514`), packed as Windows packs it.
#[repr(C, packed(1))]
struct Button {
    id: i32,
    text: *const u16,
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

/// The sign Windows shows for `tone`: one of its own, named by a number in place of a text.
fn icon(tone: Tone) -> *const u16 {
    match tone {
        Tone::Plain => null(),
        Tone::Information => std::ptr::without_provenance(INFORMATION_ICON),
        Tone::Error => std::ptr::without_provenance(ERROR_ICON),
        Tone::Warning => std::ptr::without_provenance(WARNING_ICON),
    }
}

/// A text's address as a message's parameter.
fn parameter(text: &[u16]) -> isize {
    text.as_ptr().expose_provenance().cast_signed()
}

fn config(title: &[u16], instruction: Option<&[u16]>, words: &[u16], tone: Tone) -> Config {
    Config {
        size: u32::try_from(size_of::<Config>()).unwrap_or(0),
        parent: null_mut(),
        instance: null_mut(),
        flags: SIZE_TO_CONTENT | ALLOW_CANCELLATION,
        common_buttons: 0,
        title: title.as_ptr(),
        main_icon: icon(tone),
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
    let mut config = config(&title, instruction.as_deref(), &words, told.tone);
    config.common_buttons = match told.press {
        Press::Ok => OK_BUTTON,
        Press::Close => CLOSE_BUTTON,
    };
    // SAFETY: the configuration and every text it names live for the call, which returns once she
    // closes the dialog; no out-parameter is asked for.
    let answer = unsafe { call(&raw const config, null_mut(), null_mut(), null_mut()) };
    if answer < 0 {
        return Err(refused(answer));
    }
    Ok(())
}

/// What a choice's callback reads: the act its footer's link does, and what that act raised where
/// it panicked, carried out of the dialog to be raised again once it has closed.
struct Linked<'a> {
    act: RefCell<&'a mut (dyn FnMut() + 'a)>,
    panicked: Cell<Option<Box<dyn Any + Send>>>,
    send: SendMessage,
}

/// A choice's callback: the footer's link does its act and the dialog stays; an act that panics
/// closes the dialog by the press that changes nothing.
unsafe extern "system" fn shown_choice(
    window: Window,
    notification: u32,
    _: usize,
    _: isize,
    data: isize,
) -> i32 {
    // SAFETY: the data is the `Linked` the dialog was shown with, which outlives the dialog.
    let Some(linked) =
        (unsafe { std::ptr::with_exposed_provenance::<Linked<'_>>(data.cast_unsigned()).as_ref() })
    else {
        return 0;
    };
    if notification == HYPERLINK_CLICKED {
        // A link pressed again while its act still runs, as inside a window the act opened, does
        // nothing more.
        if let Ok(mut act) = linked.act.try_borrow_mut()
            && let Err(panic) = catch_unwind(AssertUnwindSafe(|| (*act)()))
        {
            linked.panicked.set(Some(panic));
            // SAFETY: the window is the dialog's, live for its callback.
            unsafe { (linked.send)(window, CLICK_BUTTON, CANCEL, 0) };
        }
    }
    0
}

/// The press she made in `choice`, by Windows' answer for it.
fn pressed<T>(choice: &mut Choice<'_, T, Set>) -> Result<i32, Refused> {
    let (_library, call) = shown()?;
    let (_user32, send) = sent()?;
    // Where the footer holds a link, Windows reads links in the dialog's words as well.
    let linked = choice.footer.is_some();
    let shown = |words: &str| {
        if linked {
            text(&unlinked(words))
        } else {
            text(words)
        }
    };
    let (title, words) = (text(choice.title), shown(choice.words));
    let instruction = choice.instruction.map(text);
    let presses: Vec<(i32, Vec<u16>)> = choice
        .presses()
        .into_iter()
        .map(|(answer, words)| (answer, text(words)))
        .collect();
    let buttons: Vec<Button> = presses
        .iter()
        .map(|(answer, words)| Button {
            id: *answer,
            text: words.as_ptr(),
        })
        .collect();
    let foremost = choice.foremost_answer();
    let mut config = config(&title, instruction.as_deref(), &words, choice.tone);
    config.button_count = u32::try_from(buttons.len()).unwrap_or(0);
    config.buttons = buttons.as_ptr().cast();
    config.default_button = foremost;
    let footer = choice.footer.as_ref().map(|footer| {
        (
            text(&footer_markup(footer.words, footer.link)),
            icon(footer.tone),
        )
    });
    if let Some((footer, footer_icon)) = &footer {
        config.flags |= ENABLE_HYPERLINKS;
        config.footer = footer.as_ptr();
        config.footer_icon = *footer_icon;
    }
    let linked = choice.footer.as_mut().map(|footer| Linked {
        act: RefCell::new(&mut *footer.act),
        panicked: Cell::new(None),
        send,
    });
    if let Some(linked) = &linked {
        config.callback = Some(shown_choice);
        config.callback_data = std::ptr::from_ref(linked).expose_provenance().cast_signed();
    }
    let mut answer = UNCHANGED;
    // SAFETY: the configuration, every text and press it names and the footer's act live for the
    // call, which returns once she has made a press; the answer is written where asked.
    let result = unsafe { call(&raw const config, &raw mut answer, null_mut(), null_mut()) };
    if let Some(panic) = linked.and_then(|linked| linked.panicked.take()) {
        resume_unwind(panic);
    }
    if result < 0 {
        return Err(refused(result));
    }
    Ok(answer)
}

pub(super) fn choose<T>(mut choice: Choice<'_, T, Set>) -> Chosen<T> {
    match pressed(&mut choice) {
        Ok(answer) => Chosen {
            value: choice.answered(answer),
            unshown: None,
        },
        Err(refused) => Chosen {
            value: choice.answered(UNCHANGED),
            unshown: Some(refused),
        },
    }
}

/// `SendMessageW`, with the system's library that holds it, which is kept while it is called.
fn sent() -> Result<(Library, SendMessage), Refused> {
    let user32 = Library::system("user32.dll").ok_or_else(last)?;
    let send = user32
        .function(c"SendMessageW")
        // SAFETY: the function's declaration, cited at its type, states this type.
        .map(|function| unsafe { std::mem::transmute::<unsafe extern "system" fn(), SendMessage>(function) })
        .ok_or_else(|| refused(hresult(PROC_NOT_FOUND)))?;
    Ok((user32, send))
}

/// What the progress dialog's callback reads: the work's progress, and how to send to the dialog.
struct Shared<'a> {
    progress: &'a Progress,
    send: SendMessage,
    /// Whether the bar is shown moving without a measure.
    moving: Cell<bool>,
}

/// Brings the dialog to what the work last told it: its bar measured or moving, at its measure,
/// and its words.
fn keep(shared: &Shared<'_>, send: impl Fn(u32, usize, isize) -> isize) {
    let progress = shared.progress;
    let measured = progress.measured.load(Ordering::Relaxed);
    if measured == shared.moving.get() {
        if measured {
            send(SET_MARQUEE_PROGRESS_BAR, 0, 0);
            send(SET_RANGE, 0, 1000 << 16);
        } else {
            send(SET_MARQUEE_PROGRESS_BAR, 1, 0);
            send(SET_PROGRESS_BAR_MARQUEE, 1, 0);
        }
        shared.moving.set(!measured);
    }
    if measured {
        send(
            SET_POSITION,
            usize::try_from(progress.thousandths.load(Ordering::Relaxed)).unwrap_or(0),
            0,
        );
    }
    let words = match progress.words.lock() {
        Ok(mut held) => held.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    };
    if let Some((heading, words)) = words {
        let (heading, words) = (text(&heading), text(&words));
        // The texts live for the sends, which return once Windows has taken them.
        send(SET_ELEMENT_TEXT, MAIN_INSTRUCTION, parameter(&heading));
        send(SET_ELEMENT_TEXT, CONTENT, parameter(&words));
    }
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
            keep(shared, send);
        }
        TIMER => {
            keep(shared, send);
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
    let (_user32, send) = sent()?;
    let shared = Shared {
        progress,
        send,
        moving: Cell::new(false),
    };
    let (title, words) = (text(told.title), text(told.words));
    let instruction = told.instruction.map(text);
    let mut config = config(&title, instruction.as_deref(), &words, told.tone);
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
