//! What a document view tells of how Windows hosts it, step by step from asking for its engine to
//! its close, with the windows the engine's browser process owns at the steps where it shows, so
//! that a view that shows nothing leaves in the program's log where its hosting went another way.

#![allow(
    unsafe_code,
    reason = "the engine's windows are read through Windows' C interface, which nothing safe beneath this crate offers"
)]

use std::ffi::c_void;
use std::fmt;
use std::path::PathBuf;

/// One step of hosting a document view, told through [`Told::Hosting`](crate::windows::Told::Hosting).
/// `Display` gives the line for a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hosting {
    /// The view, numbered from 1 in the order this launch made its document views.
    pub view: u64,
    /// The step.
    pub step: HostingStep,
}

impl fmt::Display for Hosting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "document view {}: {}", self.view, self.step)
    }
}

/// A step of hosting a document view. WinUI's web view makes the engine's environment and its
/// controller itself and makes the controller visible inside the view, so a view is told asked
/// for and then given or refused, and where it stands and what windows its engine owns are read
/// at the steps that follow.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostingStep {
    /// The view's engine was asked for, by the program window whose handle is `window`.
    Asked {
        /// The folder the engine keeps its data in; none where it keeps Windows' own.
        folder: Option<PathBuf>,
        /// The program window's handle, 0 where none was found.
        window: usize,
    },
    /// The engine was given.
    Given {
        /// The engine's browser process, where the engine told it.
        process: Option<u32>,
    },
    /// The engine was refused.
    Refused {
        /// Windows' code, where it gave one.
        code: Option<i32>,
    },
    /// The document was sent to the engine.
    Sent,
    /// The engine's journey to the document ended.
    Arrived {
        /// Whether the document loaded.
        loaded: bool,
        /// The engine's web error status: 0 where none.
        status: i32,
    },
    /// Where the view stands in the window, in effective pixels.
    Laid {
        /// The step it was read at.
        at: Stage,
        /// The left edge, from the window's content's.
        left: i32,
        /// The top edge, from the window's content's.
        top: i32,
        /// The width.
        width: i32,
        /// The height.
        height: i32,
    },
    /// The windows the engine's browser process owns.
    Windows {
        /// The step they were read at.
        at: Stage,
        /// Each window, the program window's children first.
        windows: Vec<EngineWindow>,
    },
    /// One of the engine's processes failed.
    Failed {
        /// The engine's kind of failure, `CoreWebView2ProcessFailedKind`'s value.
        kind: i32,
    },
    /// The view left the drawing and closed its engine.
    Closed,
    /// The view left the drawing before its engine was given.
    Dropped,
    /// The view left the drawing with its engine given but its web view, through which the
    /// engine is closed, not found: Pamba did not close the engine.
    Unclosed,
    /// The answer to the view's ask for its engine came after the view had left the drawing,
    /// with nothing left to close an engine it gives.
    Late {
        /// Whether the answer gave an engine.
        given: bool,
    },
}

/// The step at which a view's place and its engine's windows were read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The engine was given.
    Given,
    /// The engine's journey to the document ended.
    Arrived,
}

impl fmt::Display for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Given => "when the engine was given",
            Self::Arrived => "when the journey ended",
        })
    }
}

/// A window the engine's browser process owns, as Windows reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineWindow {
    /// Its handle.
    pub handle: usize,
    /// Its class's name.
    pub class: String,
    /// The window that owns it, 0 where none.
    pub owner: usize,
    /// Its parent, the desktop's handle for a top-level window.
    pub parent: usize,
    /// Whether it is a child of the program window.
    pub child: bool,
    /// Whether Windows shows it.
    pub visible: bool,
    /// Whether it is a tool window, which the taskbar does not list.
    pub tool: bool,
    /// Its left edge on the screen, in the screen's pixels.
    pub left: i32,
    /// Its top edge on the screen.
    pub top: i32,
    /// Its right edge on the screen.
    pub right: i32,
    /// Its bottom edge on the screen.
    pub bottom: i32,
}

impl fmt::Display for EngineWindow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:#x} {:?} {} of {:#x}, owner {:#x}, {}{}, at {},{} to {},{}",
            self.handle,
            self.class,
            if self.child { "child" } else { "top-level" },
            self.parent,
            self.owner,
            if self.visible { "shown" } else { "hidden" },
            if self.tool { ", tool window" } else { "" },
            self.left,
            self.top,
            self.right,
            self.bottom
        )
    }
}

impl fmt::Display for HostingStep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asked { folder, window } => {
                write!(
                    formatter,
                    "engine asked for by window {window:#x}, its data in "
                )?;
                match folder {
                    Some(folder) => write!(formatter, "{}", folder.display()),
                    None => formatter.write_str("Windows' own folder"),
                }
            }
            Self::Given {
                process: Some(process),
            } => {
                write!(formatter, "engine given, browser process {process}")
            }
            Self::Given { process: None } => {
                formatter.write_str("engine given, its browser process not told")
            }
            Self::Refused { code: Some(code) } => {
                write!(formatter, "engine refused, code {code:#010x}")
            }
            Self::Refused { code: None } => formatter.write_str("engine refused with no code"),
            Self::Sent => formatter.write_str("document sent to the engine"),
            Self::Arrived { loaded: true, .. } => formatter.write_str("journey ended, loaded"),
            Self::Arrived {
                loaded: false,
                status,
            } => {
                write!(
                    formatter,
                    "journey ended, not loaded, web error status {status}"
                )
            }
            Self::Laid {
                at,
                left,
                top,
                width,
                height,
            } => write!(
                formatter,
                "{at} the view stood at {left},{top}, {width} by {height}"
            ),
            Self::Windows { at, windows } if windows.is_empty() => {
                write!(formatter, "{at} the engine's process owned no window")
            }
            Self::Windows { at, windows } => {
                write!(formatter, "{at} the engine's process owned")?;
                for (index, window) in windows.iter().enumerate() {
                    let joined = if index == 0 { " " } else { "; " };
                    write!(formatter, "{joined}{window}")?;
                }
                Ok(())
            }
            Self::Failed { kind } => write!(formatter, "an engine process failed, kind {kind}"),
            Self::Closed => formatter.write_str("closed"),
            Self::Dropped => formatter.write_str("left the drawing before its engine was given"),
            Self::Unclosed => formatter.write_str(
                "left the drawing with its engine given and its web view not found, so the engine \
                 was not closed",
            ),
            Self::Late { given: true } => formatter.write_str(
                "engine given after the view left the drawing, with no view to close it",
            ),
            Self::Late { given: false } => {
                formatter.write_str("engine not given, answered after the view left the drawing")
            }
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

type Listed = unsafe extern "system" fn(*mut c_void, isize) -> i32;

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(listed: Listed, held: isize) -> i32;
    fn EnumChildWindows(parent: *mut c_void, listed: Listed, held: isize) -> i32;
    fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
    fn GetClassNameW(window: *mut c_void, name: *mut u16, room: i32) -> i32;
    fn GetWindow(window: *mut c_void, relation: u32) -> *mut c_void;
    fn GetAncestor(window: *mut c_void, relation: u32) -> *mut c_void;
    fn IsWindowVisible(window: *mut c_void) -> i32;
    fn GetWindowLongPtrW(window: *mut c_void, index: i32) -> isize;
    fn GetWindowRect(window: *mut c_void, rect: *mut Rect) -> i32;
}

/// `GetWindow`'s relation that gives a window's owner.
const OWNER: u32 = 4;
/// `GetAncestor`'s relation that gives a window's parent.
const PARENT: u32 = 1;
/// `GetWindowLongPtrW`'s index of a window's extended style.
const EXTENDED_STYLE: i32 = -20;
/// The extended style of a tool window.
const TOOL_WINDOW: isize = 0x80;

/// What a listing of windows keeps, lent to Windows for its length.
struct Listing {
    process: u32,
    child: bool,
    found: Vec<EngineWindow>,
}

/// The windows the process `process` owns: the children of the program window `program` first,
/// then the top-level ones.
pub(crate) fn engine_windows(process: u32, program: Option<*mut c_void>) -> Vec<EngineWindow> {
    let mut listing = Listing {
        process,
        child: true,
        found: Vec::new(),
    };
    if let Some(program) = program {
        // SAFETY: `listing` outlives the listing, which reaches it only through `listed` on this
        // thread; a handle that is no longer a window's lists nothing.
        unsafe { EnumChildWindows(program, listed, (&raw mut listing) as isize) };
    }
    listing.child = false;
    // SAFETY: as above.
    unsafe { EnumWindows(listed, (&raw mut listing) as isize) };
    listing.found
}

/// Keeps each window Windows lists that the listing's process owns, and goes on listing.
unsafe extern "system" fn listed(window: *mut c_void, held: isize) -> i32 {
    // SAFETY: `held` is the address `engine_windows` lends for the length of the listing, on this
    // thread, and nothing else reaches it meanwhile.
    let listing = unsafe { &mut *(held as *mut Listing) };
    let mut process = 0_u32;
    // SAFETY: `process` is written by the call alone; `window` is a handle Windows is listing.
    unsafe { GetWindowThreadProcessId(window, &raw mut process) };
    if process == listing.process {
        listing.found.push(described(window, listing.child));
    }
    1
}

/// What Windows reads of `window`.
fn described(window: *mut c_void, child: bool) -> EngineWindow {
    let mut name = [0_u16; 128];
    // SAFETY: the buffer holds the 128 units the call is told it may write.
    let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), 128) };
    let class = usize::try_from(length)
        .ok()
        .and_then(|length| name.get(..length))
        .map_or_default(String::from_utf16_lossy);
    let mut rect = Rect::default();
    // SAFETY: each call reads the window's state alone, and `rect` is written by its call alone; a
    // handle that is no longer a window's reads as nothing.
    let (owner, parent, visible, style) = unsafe {
        GetWindowRect(window, &raw mut rect);
        (
            GetWindow(window, OWNER),
            GetAncestor(window, PARENT),
            IsWindowVisible(window) != 0,
            GetWindowLongPtrW(window, EXTENDED_STYLE),
        )
    };
    EngineWindow {
        handle: window as usize,
        class,
        owner: owner as usize,
        parent: parent as usize,
        child,
        visible,
        tool: style & TOOL_WINDOW != 0,
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

#[cfg(test)]
mod tests {
    use super::{EngineWindow, Hosting, HostingStep, Stage};

    fn window(handle: usize, tool: bool) -> EngineWindow {
        EngineWindow {
            handle,
            class: "Chrome_WidgetWin_1".to_owned(),
            owner: 0,
            parent: 0x10010,
            child: false,
            visible: true,
            tool,
            left: 10,
            top: 20,
            right: 410,
            bottom: 620,
        }
    }

    #[test]
    fn a_step_is_one_line_naming_its_view() {
        let told = Hosting {
            view: 3,
            step: HostingStep::Refused {
                code: Some(0x8007_0005_u32.cast_signed()),
            },
        };
        assert_eq!(
            told.to_string(),
            "document view 3: engine refused, code 0x80070005"
        );
    }

    #[test]
    fn the_engine_windows_are_told_each_with_its_place_and_kind() {
        let step = HostingStep::Windows {
            at: Stage::Arrived,
            windows: vec![window(0x0828_0080, true), window(0x0020_0100, false)],
        };
        assert_eq!(
            step.to_string(),
            "when the journey ended the engine's process owned \
             0x8280080 \"Chrome_WidgetWin_1\" top-level of 0x10010, owner 0x0, shown, tool window, \
             at 10,20 to 410,620; \
             0x200100 \"Chrome_WidgetWin_1\" top-level of 0x10010, owner 0x0, shown, at 10,20 to \
             410,620"
        );
        let none = HostingStep::Windows {
            at: Stage::Given,
            windows: Vec::new(),
        };
        assert_eq!(
            none.to_string(),
            "when the engine was given the engine's process owned no window"
        );
    }

    #[test]
    fn a_view_that_leaves_unclosed_says_where_its_engine_stood() {
        let lines = [
            HostingStep::Dropped,
            HostingStep::Unclosed,
            HostingStep::Late { given: true },
            HostingStep::Late { given: false },
        ]
        .map(|step| Hosting { view: 1, step }.to_string());
        assert_eq!(
            lines,
            [
                "document view 1: left the drawing before its engine was given",
                "document view 1: left the drawing with its engine given and its web view not \
                 found, so the engine was not closed",
                "document view 1: engine given after the view left the drawing, with no view to \
                 close it",
                "document view 1: engine not given, answered after the view left the drawing",
            ]
        );
    }

    #[test]
    fn a_journey_that_did_not_load_says_its_status() {
        let failed = HostingStep::Arrived {
            loaded: false,
            status: 7,
        };
        assert_eq!(
            failed.to_string(),
            "journey ended, not loaded, web error status 7"
        );
    }
}
