//! Whether the person lets Windows show moving content, read through Windows itself.

#![allow(
    unsafe_code,
    reason = "the setting is read through Windows' C interface, and nothing safe beneath this crate tells of it"
)]

use std::ffi::c_void;
use std::ptr::from_mut;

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
