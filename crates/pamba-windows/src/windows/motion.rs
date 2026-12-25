//! Whether the person lets Windows show moving content, read through Windows itself.

#![allow(
    unsafe_code,
    reason = "the setting is read through Windows' C interface, and nothing safe beneath this crate tells of it"
)]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::from_mut;
use std::time::Instant;

use crate::logic::calm::Calm;

/// Windows' question for whether animations are on (`SPI_GETCLIENTAREAANIMATION`).
const ANIMATIONS: u32 = 0x1042;

#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, parameter: u32, data: *mut c_void, update: u32) -> i32;
}

/// Whether Windows' animation effects are on. Where Windows does not answer they are taken to be
/// off, so that nothing moves for a person who asked for stillness.
pub(crate) fn shown() -> bool {
    let mut on: i32 = 0;
    // SAFETY: `on` is the BOOL this question writes, and lives through the call; Windows writes
    // within it alone.
    let answered = unsafe { SystemParametersInfoW(ANIMATIONS, 0, from_mut(&mut on).cast(), 0) };
    answered != 0 && on != 0
}

thread_local! {
    /// The drawings of this thread's window in the time just past, counted from when the
    /// first of them began.
    static DRAWINGS: RefCell<(Option<Instant>, Calm)> = RefCell::new((None, Calm::default()));
    /// Whether what the window moves by itself moves at the drawing being made.
    static FOLLOWED: Cell<bool> = const { Cell::new(true) };
}

/// A drawing begins: whether what the window moves by itself moves at it is settled for the
/// whole of it, by how many drawings came just before.
pub(crate) fn drawing() {
    let followed = DRAWINGS.with_borrow_mut(|(first, calm)| {
        let now = Instant::now();
        let since = now.saturating_duration_since(*first.get_or_insert(now));
        calm.drawing(since)
    });
    FOLLOWED.set(followed);
}

/// Whether what the window moves by itself, with nothing said of how, moves at the drawing
/// being made: where she lets Windows show movement, and the drawings come at a rate an eye
/// follows. What a program says of a view's movement asks [`shown`] alone.
pub(crate) fn by_itself() -> bool {
    FOLLOWED.get() && shown()
}
