//! A size in bytes in the words File Explorer shows for it.

#![allow(
    unsafe_code,
    reason = "Windows' words for a size are reached through its C interface, and nothing safe beneath this crate offers them"
)]

use std::error::Error;
use std::fmt;

use windows_core::{HRESULT, PWSTR};

use self::bindings::{
    SFBS_FLAGS, SFBS_FLAGS_TRUNCATE_UNDISPLAYED_DECIMAL_DIGITS, StrFormatByteSizeEx,
};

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

/// Room for the longest English words, "1023 bytes", and their end.
const FIRST_ROOM: usize = 32;

/// The most room asked for: no language's words for a size come near it.
const MOST_ROOM: usize = 4096;

/// Windows' answer where the room is too short for the words (`ERROR_INSUFFICIENT_BUFFER`). It
/// then writes nothing, so the words are asked for again with more room.
const TOO_SHORT: HRESULT = HRESULT(0x8007_007A_u32.cast_signed());

/// `bytes` in Windows' words, as File Explorer shows a file's size: in the language Windows
/// shows her, in units of 1024, with the digits past the third cut off rather than rounded (in
/// English, 1048575 bytes read "0.99 MB", where rounding gives "1.00 MB").
///
/// # Errors
///
/// [`Unworded`] where Windows gives no words for the size, with its code.
pub fn size_words(bytes: u64) -> Result<String, Unworded> {
    worded(
        FIRST_ROOM,
        asked(bytes, SFBS_FLAGS_TRUNCATE_UNDISPLAYED_DECIMAL_DIGITS),
    )
}

/// Windows' call for `bytes` with `flags`, writing into the room it is given.
fn asked(bytes: u64, flags: SFBS_FLAGS) -> impl FnMut(&mut [u16]) -> HRESULT {
    move |room| {
        // A room past `u32` is told to Windows as none, which it refuses without writing.
        let length = u32::try_from(room.len()).unwrap_or(0);
        // SAFETY: `room` holds `length` characters or more, and Windows writes only within the
        // length it is given; the room outlives the call.
        unsafe { StrFormatByteSizeEx(bytes, flags, PWSTR(room.as_mut_ptr()), length) }
    }
}

/// The words `call` writes, given `first` characters of room and twice as much each time it
/// answers that the room is too short, up to [`MOST_ROOM`].
fn worded(first: usize, mut call: impl FnMut(&mut [u16]) -> HRESULT) -> Result<String, Unworded> {
    let mut room = first.max(1);
    loop {
        let mut words = vec![0_u16; room];
        let answer = call(&mut words);
        if answer.is_ok() {
            let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
            words.truncate(end);
            return Ok(String::from_utf16_lossy(&words));
        }
        if answer != TOO_SHORT || room >= MOST_ROOM {
            return Err(Unworded {
                code: answer.0,
                words: answer.message(),
            });
        }
        room = (room * 2).min(MOST_ROOM);
    }
}

/// Windows gave no words for a size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unworded {
    code: i32,
    words: String,
}

impl Unworded {
    /// Windows' code.
    #[must_use]
    pub fn code(&self) -> i32 {
        self.code
    }

    /// Windows' words for its code.
    #[must_use]
    pub fn words(&self) -> &str {
        &self.words
    }
}

impl fmt::Display for Unworded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Windows gave no words for the size (0x{:08X}): {}",
            self.code, self.words
        )
    }
}

impl Error for Unworded {}

#[cfg(test)]
mod tests {
    use super::bindings::{SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT, StrFormatByteSizeW};
    use super::*;

    /// Explorer's own words for `bytes`, as its Size column shows them.
    fn explorers(bytes: i64) -> String {
        let mut room = [0_u16; 64];
        // SAFETY: the room holds 64 characters, the length Windows is given.
        let written = unsafe { StrFormatByteSizeW(bytes, PWSTR(room.as_mut_ptr()), 64) };
        assert!(!written.is_null(), "Windows gave no words for {bytes}");
        let end = room.iter().position(|&c| c == 0).unwrap();
        String::from_utf16(&room[..end]).unwrap()
    }

    #[test]
    fn a_size_reads_as_explorer_shows_it_where_rounding_would_differ() {
        for bytes in [
            0_i64,
            1023,
            1536,
            1_048_575,
            10_485_759,
            1_073_741_823,
            i64::MAX,
        ] {
            let unsigned = u64::try_from(bytes).unwrap();
            assert_eq!(
                size_words(unsigned).unwrap(),
                explorers(bytes),
                "at {bytes} bytes"
            );
        }
        // The sizes tell cutting from rounding apart, so the case holds the flag.
        let rounded = worded(
            FIRST_ROOM,
            asked(1_048_575, SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT),
        );
        assert_ne!(rounded.unwrap(), explorers(1_048_575));
    }

    #[test]
    fn a_room_too_short_for_the_words_still_gives_them() {
        let words = worded(
            1,
            asked(1_048_575, SFBS_FLAGS_TRUNCATE_UNDISPLAYED_DECIMAL_DIGITS),
        );
        assert_eq!(words.unwrap(), explorers(1_048_575));
    }

    #[test]
    fn a_size_windows_refuses_is_unworded_with_its_code() {
        // Windows refuses a call with no flag.
        let refused = worded(FIRST_ROOM, asked(1_048_575, 0)).unwrap_err();
        assert_eq!(refused.code(), 0x8007_0057_u32.cast_signed());
        assert_ne!(refused.words(), "");
    }

    #[test]
    fn the_room_grows_no_further_than_its_most() {
        let mut calls = 0;
        let refused = worded(FIRST_ROOM, |room: &mut [u16]| {
            calls += 1;
            assert!(
                calls <= 8,
                "asked {calls} times, with {} characters of room",
                room.len()
            );
            TOO_SHORT
        })
        .unwrap_err();
        assert_eq!(refused.code(), TOO_SHORT.0);
        assert_eq!(calls, 8);
    }
}
