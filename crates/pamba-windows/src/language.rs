//! What a program that speaks several languages asks of her computer.

use std::cmp::Ordering;

/// The languages she has set Windows to, as tags such as `sw-TZ` and `en-GB`, the one she most
/// wants first. A program that speaks several chooses the first of these it speaks, most often
/// once in `main`, keeps its choice in its state, and says it of its window with
/// [`Window::language`](crate::Window::language). Empty where nothing says.
///
/// ```
/// // English unless she asked for Kiswahili before any other language this program speaks.
/// let kiswahili = pamba_windows::languages()
///     .iter()
///     .find_map(|tag| match tag.split('-').next() {
///         Some("sw") => Some(true),
///         Some("en") => Some(false),
///         _ => None,
///     })
///     .unwrap_or(false);
/// # let _ = kiswahili;
/// ```
#[must_use]
pub fn languages() -> Vec<String> {
    pamba_host::language::preferred()
}

/// `one` against `other` in the order her language puts words in, with case set aside as her
/// language sets it aside and a run of digits taken as the number it writes, so that "Room 2"
/// stands before "Room 10": what a program orders names by, in place of comparing their bytes.
/// Off Windows, where this crate asks no system, letters are compared without their case alone.
///
/// ```
/// let mut rooms = vec!["Room 10", "room 2", "Room 1"];
/// rooms.sort_by(|one, other| pamba_windows::collate(one, other));
/// assert_eq!(rooms, ["Room 1", "room 2", "Room 10"]);
/// ```
#[must_use]
pub fn collate(one: &str, other: &str) -> Ordering {
    #[cfg(windows)]
    {
        crate::windows::words::compared(one, other)
    }
    #[cfg(not(windows))]
    {
        crate::logic::language::plainly(one, other)
    }
}
