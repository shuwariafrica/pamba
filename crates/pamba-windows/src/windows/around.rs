//! What stands around a program's window: its closing asked of the program, the window hidden
//! and shown again, an icon beside the clock with a menu of its own, and a notice Windows shows
//! by that icon while she works elsewhere.
//!
//! The window's own messages are heard before the engine's. Her asking to close the window is
//! handed to the program where the program takes it, and the window stays. The icon tells the
//! window of her press, of her asking for its menu, and of her press on a notice.

#![allow(
    unsafe_code,
    reason = "the icon beside the clock, the window's showing and its closing are reached through Windows' C interface, and nothing safe beneath this crate offers them"
)]

use std::cell::RefCell;
use std::iter::once;
use std::rc::Rc;

use windows_core::PCWSTR;

use crate::windows::beside;
use crate::windows::taskbar::bindings::{
    AppendMenuW, CreatePopupMenu, DWORD_PTR, DefSubclassProc, DestroyMenu, GCLP_HICONSM,
    GetClassLongPtrW, GetCursorPos, HICON, HWND, IsIconic, LPARAM, LRESULT, LoadIconW, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO,
    NIIF_RESPECT_QUIET_TIME, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, POINT, PostMessageW, RegisterWindowMessageW, RemoveWindowSubclass, SW_HIDE,
    SW_RESTORE, SW_SHOW, SetForegroundWindow, SetWindowSubclass, Shell_NotifyIconW, ShowWindow,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, UINT, UINT_PTR, WM_APP, WM_CLOSE,
    WPARAM,
};

/// The number the window's subclass of this module goes by.
const SUBCLASS: UINT_PTR = 0x7061_6d63;
/// The message the icon tells the window by.
const TOLD: u32 = WM_APP as u32 + 1;
/// The number of the program's one icon.
const ICON: UINT = 1;
/// What the icon tells of, in the low word of what comes with its message: her press by a
/// pointer, by a key, her asking for its menu, and her press on a notice.
const PRESSED: usize = 0x0400;
const PRESSED_BY_KEY: usize = 0x0401;
const MENU_ASKED: usize = 0x007B;
const NOTICE_PRESSED: usize = 0x0405;
/// Windows' own icon for a program that has none.
const PLAIN_ICON: usize = 32512;

/// One line of the icon's menu.
pub(crate) enum Line {
    /// An act by its words, with what taking it does, where it can be taken now.
    Act(String, Option<Rc<dyn Fn()>>),
    /// A line between two groups of acts.
    Separator,
}

/// The icon beside the clock, as a drawing gives it.
pub(crate) struct Tray {
    pub(crate) tooltip: String,
    pub(crate) press: Option<Rc<dyn Fn()>>,
    pub(crate) menu: Vec<Line>,
}

/// What a drawing says of what stands around the window.
#[derive(Default)]
pub(crate) struct Declared {
    /// What is done when she asks the window to close, where the program takes that.
    pub(crate) close: Option<Rc<dyn Fn()>>,
    /// What is done when she presses a notification, with the words it carried.
    pub(crate) notification: Option<Rc<dyn Fn(String)>>,
    /// What is done when she takes a task at the taskbar, with the words it carries.
    pub(crate) task: Option<Rc<dyn Fn(String)>>,
    /// The tasks at the taskbar: what each carries, and its words.
    pub(crate) tasks: Vec<(String, String)>,
    /// What is done when the program is started again, with the words of that start.
    pub(crate) launch: Option<Rc<dyn Fn(Vec<String>)>>,
    pub(crate) tray: Option<Tray>,
}

struct State {
    window: HWND,
    declared: Declared,
    /// The words the icon stands with beside the clock, while it stands there.
    shown: Option<String>,
    /// The program has asked to end: her next asking to close, which is its own, closes.
    ending: bool,
    /// The message Explorer sends every window when its taskbar is made again.
    taskbar_made: u32,
    /// What the notification last shown by the icon carries: the icon tells of a press and
    /// not of which.
    carried: String,
    /// The tasks last written to the taskbar.
    tasks: Vec<(String, String)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn wide(words: &str) -> Vec<u16> {
    words.encode_utf16().chain(once(0)).collect()
}

/// `words` written into `room`, cut to what it holds and ended by a zero.
fn written<const N: usize>(words: &str, room: &mut [u16; N]) {
    let most = N.saturating_sub(1);
    for (at, unit) in words.encode_utf16().take(most).enumerate() {
        if let Some(place) = room.get_mut(at) {
            *place = unit;
        }
    }
}

/// The icon the program's window carries, or Windows' plain one.
fn icon_of(window: HWND) -> HICON {
    // SAFETY: `window` is this thread's window; the class's small icon is read, not owned.
    let own = unsafe { GetClassLongPtrW(window, GCLP_HICONSM) } as HICON;
    if own.is_null() {
        // SAFETY: a number in place of a name asks for one of Windows' own icons.
        unsafe { LoadIconW(None, PCWSTR(PLAIN_ICON as *const u16)) }
    } else {
        own
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: window,
        uID: ICON,
        ..NOTIFYICONDATAW::default()
    }
}

/// Puts the icon beside the clock with `tooltip`, or changes its words where it stands there.
fn show_icon(state: &mut State, tooltip: &str) {
    if state.shown.as_deref() == Some(tooltip) {
        return;
    }
    let mut icon = data(state.window);
    icon.uFlags = (NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP) as u32;
    icon.uCallbackMessage = TOLD;
    icon.hIcon = icon_of(state.window);
    written(tooltip, &mut icon.szTip);
    let how = if state.shown.is_some() {
        NIM_MODIFY
    } else {
        NIM_ADD
    };
    // SAFETY: `icon` is whole and lives across both calls.
    let stands = unsafe {
        let stands = Shell_NotifyIconW(how.cast_unsigned(), &raw mut icon).as_bool();
        if stands && how == NIM_ADD {
            icon.Anonymous.uVersion = NOTIFYICON_VERSION_4 as u32;
            let _ = Shell_NotifyIconW(NIM_SETVERSION as u32, &raw mut icon);
        }
        stands
    };
    if stands {
        state.shown = Some(tooltip.to_owned());
    }
}

fn take_icon(state: &mut State) {
    if state.shown.take().is_some() {
        let mut icon = data(state.window);
        // SAFETY: `icon` names the icon this module put there.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE as u32, &raw mut icon);
        }
    }
}

/// A drawing says what stands around the window. Until the window stands, nothing is done: the
/// drawing that follows its standing says it again.
pub(crate) fn declare(declared: Declared) {
    let Some(window) = beside::window() else {
        return;
    };
    STATE.with_borrow_mut(|state| {
        let state = state.get_or_insert_with(|| {
            let name = wide("TaskbarCreated");
            // SAFETY: `name` is ended by a zero and lives across the call; the subclass is
            // this module's function, which lives as long as the program, and is removed when
            // the window goes.
            let taskbar_made = unsafe {
                let made = RegisterWindowMessageW(PCWSTR(name.as_ptr()));
                let _ = SetWindowSubclass(window.cast(), Some(heard), SUBCLASS, 0);
                made
            };
            State {
                window: window.cast(),
                declared: Declared::default(),
                shown: None,
                ending: false,
                taskbar_made,
                carried: String::new(),
                tasks: Vec::new(),
            }
        });
        state.declared = declared;
        // From its first drawing the window is told of each start that arrives for it.
        crate::windows::known::stands(state.window as isize);
        if state.tasks != state.declared.tasks {
            state.tasks.clone_from(&state.declared.tasks);
            crate::windows::known::tasks(&state.tasks);
        }
        match state
            .declared
            .tray
            .as_ref()
            .map(|tray| tray.tooltip.clone())
        {
            Some(tooltip) => show_icon(state, &tooltip),
            None => take_icon(state),
        }
    });
}

/// Takes the window from the screen and from the taskbar. The program goes on.
pub(crate) fn hide() {
    if let Some(window) = beside::window() {
        // SAFETY: `window` is this thread's window.
        unsafe {
            let _ = ShowWindow(window.cast(), SW_HIDE);
        }
    }
}

/// Shows the window again, as it stood, in front of the others where Windows allows.
pub(crate) fn show() {
    if let Some(window) = beside::window() {
        // SAFETY: `window` is this thread's window.
        unsafe {
            let minimised = IsIconic(window.cast()).as_bool();
            let _ = ShowWindow(window.cast(), if minimised { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(window.cast());
        }
    }
}

/// Ends the program: its window is closed, whatever the program takes of her closing it.
pub(crate) fn quit() {
    let window = STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            state.ending = true;
        }
        beside::window()
    });
    if let Some(window) = window {
        // SAFETY: `window` is this thread's window.
        unsafe {
            let _ = PostMessageW(Some(window.cast()), WM_CLOSE as u32, 0, 0);
        }
    }
}

/// What Windows refused of a notification, told to the window's log.
fn refused(what: &'static str, done: windows_core::Result<()>) {
    if let Err(error) = done {
        crate::windows::told::now(crate::windows::Told::Unwritten(
            crate::windows::told::Unwritten {
                what,
                code: error.code().0,
                message: error.message(),
            },
        ));
    }
}

/// Plays one of Windows' own sounds, as she has set it.
pub(crate) fn sound(sound: crate::Sound) {
    // Windows' numbers for the three: its sound for a stop, for an exclamation, for an asterisk.
    let which: u32 = match sound {
        crate::Sound::Error => 0x10,
        crate::Sound::Warning => 0x30,
        crate::Sound::Information => 0x40,
    };
    // SAFETY: the call takes a number and plays a sound of Windows' own, or none.
    let _ = unsafe { crate::windows::taskbar::bindings::MessageBeep(which) };
}

/// Takes back the notifications shown under `tag`, where the program has an identity.
pub(crate) fn withdraw(tag: &str) {
    refused(
        "a notification taken back",
        crate::windows::known::withdraw(tag),
    );
}

/// Has Windows show a notification: under the program's identity where it has one, and else by
/// its icon beside the clock, with no buttons. Where the drawing gives no icon, one is put
/// there for the notification and stays while the window does.
pub(crate) fn notify(notification: &crate::Notification) {
    if crate::windows::known::known() {
        refused(
            "a notification",
            crate::windows::known::notify(notification),
        );
        return;
    }
    let (title, words) = (notification.title(), notification.words());
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        if state.shown.is_none() {
            show_icon(state, title);
        }
        state.carried.clone_from(&notification.carried);
        let mut icon = data(state.window);
        icon.uFlags = NIF_INFO as u32;
        written(words, &mut icon.szInfo);
        written(title, &mut icon.szInfoTitle);
        icon.dwInfoFlags = (NIIF_INFO | NIIF_RESPECT_QUIET_TIME) as u32;
        // SAFETY: `icon` is whole and lives across the call.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY as u32, &raw mut icon);
        }
    });
}

/// A line of the icon's menu as it is shown: its words, whether it is a line between two groups,
/// and what taking it does.
type Shown = (String, bool, Option<Rc<dyn Fn()>>);

/// Opens the icon's menu where the pointer stands, and does what she takes from it.
fn menu(window: HWND) {
    let lines: Vec<Shown> = STATE.with_borrow(|state| {
        state
            .as_ref()
            .and_then(|state| state.declared.tray.as_ref())
            .map_or_default(|tray| {
                tray.menu
                    .iter()
                    .map(|line| match line {
                        Line::Act(words, does) => (words.clone(), false, does.clone()),
                        Line::Separator => (String::new(), true, None),
                    })
                    .collect()
            })
    });
    if lines.is_empty() {
        return;
    }
    // SAFETY: the menu is made, shown and destroyed here; each line's words live across the
    // call that reads them; `window` is this thread's window.
    let taken = unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return;
        }
        for (at, (words, separator, does)) in lines.iter().enumerate() {
            let words = wide(words);
            let flags = if *separator {
                MF_SEPARATOR
            } else if does.is_some() {
                MF_STRING
            } else {
                MF_STRING | MF_GRAYED
            };
            let _ = AppendMenuW(popup, flags.cast_unsigned(), at + 1, PCWSTR(words.as_ptr()));
        }
        let mut at = POINT::default();
        let _ = GetCursorPos(&raw mut at);
        // A menu of a window that is not in front does not shut at a press elsewhere.
        let _ = SetForegroundWindow(window);
        let taken = TrackPopupMenu(
            popup,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY) as u32,
            at.x,
            at.y,
            None,
            window,
            None,
        );
        let _ = DestroyMenu(popup);
        taken.0
    };
    let does = usize::try_from(taken)
        .ok()
        .and_then(|taken| taken.checked_sub(1))
        .and_then(|at| lines.into_iter().nth(at))
        .and_then(|(_, _, does)| does);
    if let Some(does) = does {
        does();
    }
}

/// What the icon told the window of.
fn told(window: HWND, of: usize) {
    let does = STATE.with_borrow(|state| {
        let state = state.as_ref()?;
        let declared = &state.declared;
        match of {
            PRESSED | PRESSED_BY_KEY => declared.tray.as_ref().and_then(|tray| tray.press.clone()),
            NOTICE_PRESSED => {
                let (pressed, carried) = (declared.notification.clone()?, state.carried.clone());
                let does: Rc<dyn Fn()> = Rc::new(move || pressed(carried.clone()));
                Some(does)
            }
            _ => None,
        }
    });
    match (of, does) {
        (MENU_ASKED, _) => menu(window),
        (_, Some(does)) => does(),
        // An icon or a notification with nothing said of its press shows the window.
        (PRESSED | PRESSED_BY_KEY | NOTICE_PRESSED, None) => show(),
        _ => {}
    }
}

/// Each start of the program that has arrived is told as the latest drawing says: a press on
/// a notification, a task taken, a later start. One nothing is said of shows the window.
fn arrivals() {
    use crate::logic::known::Start;
    for start in crate::windows::known::taken() {
        let does: Option<Box<dyn FnOnce()>> = STATE.with_borrow(|state| {
            let declared = &state.as_ref()?.declared;
            let does: Box<dyn FnOnce()> = match start {
                Start::Notification(carried) => {
                    let told = declared.notification.clone()?;
                    Box::new(move || told(carried))
                }
                Start::Task(carried) => {
                    let told = declared.task.clone()?;
                    Box::new(move || told(carried))
                }
                Start::Launch(given) => {
                    let told = declared.launch.clone()?;
                    Box::new(move || told(given))
                }
            };
            Some(does)
        });
        match does {
            Some(does) => does(),
            None => show(),
        }
    }
}

/// The window's messages, heard before the engine's.
unsafe extern "system" fn heard(
    window: HWND,
    message: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: UINT_PTR,
    _data: DWORD_PTR,
) -> LRESULT {
    if message == WM_CLOSE as u32 {
        let asked = STATE.with_borrow(|state| {
            state
                .as_ref()
                .filter(|state| !state.ending)
                .and_then(|state| state.declared.close.clone())
        });
        if let Some(asked) = asked {
            // The program is asked, and the window stays until the program says.
            asked();
            return 0;
        }
    }
    if message == TOLD {
        told(window, lparam.cast_unsigned() & 0xFFFF);
        return 0;
    }
    if message == crate::windows::known::ARRIVED {
        arrivals();
        return 0;
    }
    // Explorer started again: the icon is put back.
    let again = STATE.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        (message == state.taskbar_made).then(|| state.shown.take())?
    });
    if let Some(tooltip) = again {
        STATE.with_borrow_mut(|state| {
            if let Some(state) = state {
                show_icon(state, &tooltip);
            }
        });
    }
    // SAFETY: the arguments are the ones Windows handed this subclass.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// The window has gone: its icon is taken away and its subclass removed.
pub(crate) fn gone() {
    let gone = STATE.with_borrow_mut(Option::take);
    crate::windows::known::gone();
    crate::windows::outside::gone();
    if let Some(mut gone) = gone {
        take_icon(&mut gone);
        // SAFETY: the subclass was set on this window by this module.
        unsafe {
            let _ = RemoveWindowSubclass(gone.window, Some(heard), SUBCLASS);
        }
    }
}
