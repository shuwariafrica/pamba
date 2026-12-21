//! A contrast theme that is on, read through Windows itself.

#![allow(
    unsafe_code,
    reason = "a contrast theme is read through Windows' C interface, and nothing safe beneath this crate tells of one"
)]

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{from_mut, null_mut};

use windows_reactor::Color;

/// A contrast theme that is on, by its colours, as the theme pairs them. A ground is drawn with
/// the words of its own pair alone: one pair's ground beneath another's words can be illegible
/// under a theme a person has edited.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Contrast {
    /// The page: a window's ground, the words, marks and edges on it, and a link and what is not
    /// active, which stand on that ground alone.
    pub page: Page,
    /// What she can act on: a control's face, and its words and edges.
    pub control: Pair,
    /// What stands out as chosen or in action: what is selected, found, pressed, under the
    /// pointer or in progress.
    pub highlight: Pair,
}

/// A contrast theme's page: its ground and what stands on that ground.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Page {
    /// A window's ground (`COLOR_WINDOW`).
    pub ground: Color,
    /// Words, marks and edges on that ground (`COLOR_WINDOWTEXT`).
    pub words: Color,
    /// A link, and nothing else (`COLOR_HOTLIGHT`).
    pub link: Color,
    /// Words that are not active (`COLOR_GRAYTEXT`).
    pub inactive: Color,
}

/// A ground of a contrast theme's and the words, marks and edges drawn on it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pair {
    /// The ground.
    pub ground: Color,
    /// What is drawn on that ground.
    pub words: Color,
}

/// Windows' question for how the contrast theme stands (`SPI_GETHIGHCONTRAST`).
const HOW_CONTRAST_STANDS: u32 = 66;
/// The flag that says a contrast theme is on (`HCF_HIGHCONTRASTON`).
const ON: u32 = 1;
/// Windows' index for a window's ground (`COLOR_WINDOW`).
const GROUND: i32 = 5;
/// Windows' index for words on a window's ground (`COLOR_WINDOWTEXT`).
const WORDS: i32 = 8;
/// Windows' index for a link (`COLOR_HOTLIGHT`).
const LINK: i32 = 26;
/// Windows' index for words that are not active (`COLOR_GRAYTEXT`).
const INACTIVE_WORDS: i32 = 17;
/// Windows' index for a control's face (`COLOR_BTNFACE`).
const CONTROL: i32 = 15;
/// Windows' index for a control's words (`COLOR_BTNTEXT`).
const CONTROL_WORDS: i32 = 18;
/// Windows' index for the ground of what stands out (`COLOR_HIGHLIGHT`).
const HIGHLIGHT: i32 = 13;
/// Windows' index for the words of what stands out (`COLOR_HIGHLIGHTTEXT`).
const HIGHLIGHT_WORDS: i32 = 14;

/// What Windows fills in when asked how the contrast theme stands (`HIGHCONTRASTW`).
#[repr(C)]
struct Standing {
    size: u32,
    flags: u32,
    scheme: *mut u16,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, parameter: u32, data: *mut c_void, update: u32) -> i32;
    fn GetSysColor(index: i32) -> u32;
}

/// The contrast theme that is on, where one is. Where Windows does not answer, none is taken to
/// be on.
pub(crate) fn read() -> Option<Contrast> {
    let size = u32::try_from(size_of::<Standing>()).ok()?;
    let mut standing = Standing {
        size,
        flags: 0,
        scheme: null_mut(),
    };
    // SAFETY: `standing` is a `HIGHCONTRASTW` that states its own size and lives through the
    // call; Windows writes within it alone. The name it points `scheme` at is Windows' own and
    // is never read here.
    let answered = unsafe {
        SystemParametersInfoW(HOW_CONTRAST_STANDS, size, from_mut(&mut standing).cast(), 0)
    };
    if answered == 0 || standing.flags & ON == 0 {
        return None;
    }
    Some(Contrast {
        page: Page {
            ground: colour(GROUND),
            words: colour(WORDS),
            link: colour(LINK),
            inactive: colour(INACTIVE_WORDS),
        },
        control: Pair {
            ground: colour(CONTROL),
            words: colour(CONTROL_WORDS),
        },
        highlight: Pair {
            ground: colour(HIGHLIGHT),
            words: colour(HIGHLIGHT_WORDS),
        },
    })
}

/// The colour Windows holds at `index` of its own colours.
fn colour(index: i32) -> Color {
    // SAFETY: `GetSysColor` takes an index and returns a colour; it reads and writes no memory
    // of this program's.
    let stated = unsafe { GetSysColor(index) };
    // Windows states a colour as red in its lowest byte, then green, then blue.
    let [red, green, blue, _] = stated.to_le_bytes();
    Color::rgb(red, green, blue)
}
