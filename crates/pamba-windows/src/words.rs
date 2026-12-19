//! Two words compared as her language orders them, for a table's rows ordered by a column of words.

#![allow(
    unsafe_code,
    reason = "Windows' comparison of words in her language is reached through its C interface, and nothing safe beneath this crate offers it"
)]

use std::cmp::Ordering;

use windows_core::PCWSTR;

use self::bindings::{
    CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringEx, LINGUISTIC_IGNORECASE, SORT_DIGITSASNUMBERS,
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

/// `one` against `other` in the order her language puts words in, with case set aside as her
/// language sets it aside and digits taken as numbers, so "2" stands before "10". A pair Windows
/// cannot compare stands as equal, so the rows keep the program's order.
pub(crate) fn compared(one: &str, other: &str) -> Ordering {
    let one: Vec<u16> = one.encode_utf16().collect();
    let other: Vec<u16> = other.encode_utf16().collect();
    let (Ok(one_length), Ok(other_length)) = (i32::try_from(one.len()), i32::try_from(other.len()))
    else {
        return Ordering::Equal;
    };
    // SAFETY: each pointer is to a buffer of the length given beside it, alive across the call; a
    // null locale is her own; the version, reserved and parameter arguments are unused and null.
    let compared = unsafe {
        CompareStringEx(
            PCWSTR::null(),
            (LINGUISTIC_IGNORECASE | SORT_DIGITSASNUMBERS).cast_unsigned(),
            one.as_ptr(),
            one_length,
            other.as_ptr(),
            other_length,
            None,
            None,
            None,
        )
    };
    match compared {
        CSTR_LESS_THAN => Ordering::Less,
        CSTR_GREATER_THAN => Ordering::Greater,
        // Equal, or 0 where Windows could not compare them.
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::compared;

    #[test]
    fn digits_order_as_numbers() {
        assert_eq!(compared("Room 2", "Room 10"), Ordering::Less);
        assert_eq!(compared("Room 10", "Room 2"), Ordering::Greater);
    }

    #[test]
    fn case_is_set_aside() {
        assert_eq!(compared("cash", "Cash"), Ordering::Equal);
    }

    #[test]
    fn words_order_as_her_language_orders_them() {
        assert_eq!(compared("Card", "Cash"), Ordering::Less);
        assert_eq!(compared("Mobile money", "Cash"), Ordering::Greater);
    }
}
