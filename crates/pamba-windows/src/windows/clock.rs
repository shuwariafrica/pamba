//! The instants a press is judged by, brought to one clock: the computer's performance counter, in
//! microseconds since the computer started, which a pointer point's own time is already on.

#![allow(
    unsafe_code,
    reason = "Windows' clocks and the person's double-press time are read through its C interface, \
              and nothing safe beneath this crate offers them"
)]

use crate::windows::press::At;

/// How far a key's instant may stand from the true one: Windows' tick, which a message's time is
/// counted in, advances in steps of 15.625 ms unless a program asks for finer ones.
pub(crate) const KEY_GRAIN: u64 = 16_000;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
    fn GetTickCount() -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetMessageTime() -> i32;
    fn GetDoubleClickTime() -> u32;
}

/// Now.
pub(crate) fn now() -> At {
    let (mut count, mut frequency) = (0_i64, 0_i64);
    // SAFETY: each call writes one integer through a pointer to a local that outlives it, and on
    // every Windows since XP neither fails.
    unsafe {
        QueryPerformanceCounter(&raw mut count);
        QueryPerformanceFrequency(&raw mut frequency);
    }
    let (count, frequency) = (
        u128::try_from(count).unwrap_or(0),
        u128::try_from(frequency).unwrap_or(1).max(1),
    );
    At(u64::try_from(count * 1_000_000 / frequency).unwrap_or(u64::MAX))
}

/// The instant the key whose message this thread is handling went down.
///
/// The message's time is Windows' tick when the key went down, and a key-down's handler reads its
/// own key's time even behind a stall; it is brought to the counter by how long ago that was.
pub(crate) fn key_made() -> At {
    // SAFETY: both calls take nothing and read a counter of Windows' or of this thread's.
    let (tick, message) = unsafe { (GetTickCount(), GetMessageTime()) };
    // The tick wraps every 49.7 days, and a message's time is its low 32 bits as a signed number.
    let ago = u64::from(tick.wrapping_sub(message.cast_unsigned()));
    At(now().0.saturating_sub(ago * 1_000))
}

/// The person's double-press time as Windows states it now, in microseconds.
pub(crate) fn double_press() -> u64 {
    // SAFETY: the call takes nothing and reads the person's setting.
    u64::from(unsafe { GetDoubleClickTime() }) * 1_000
}
