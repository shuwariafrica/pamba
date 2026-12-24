//! A press that falls by accident on what the press before it brought under her hand: the rule,
//! with no platform in it.
//!
//! She taps a table, and a dish arrives where the table stood before her second tap, or a
//! finger still coming down, has landed: a dish is ordered that nobody chose. A press that
//! turns into another, as "Begin" into "Finished", takes the second tap of two the same way.
//! No program should have to be deaf for a moment after each of its own drawings to be safe
//! from that, and none should lose the second of two quick presses on one thing for it either.
//!
//! The rule is for a pointer alone: a mouse, a pen, a finger. A key is never held back. Two
//! taps of a finger on one place are one movement of a hand, made before the eye has seen what
//! the first did; Enter struck twice is two movements she chose, and what she types ahead of a
//! window is kept for where the keyboard is sent, which a fast hand at a till relies on.

/// How near a press's place is to the press before it, in effective pixels, for it to be at the
/// place her hand already was: nearer than this she has not moved it on purpose.
pub const NEAR: f64 = 12.0;

/// How long after a press, in microseconds, another press at the same place falls on what the
/// first brought there sooner than she can have seen it: seven tenths of her double-press time
/// as Windows states it, which is 350 milliseconds where she has not changed it and longer for
/// whoever has asked Windows for more time between her presses.
#[must_use]
pub const fn guard(double: u64) -> u64 {
    double / 10 * 7
}

/// A pointer's press as the one after it is judged against it: when her hand made it, the
/// control it fell on, the kind of message it sent, where in the window it went down, and the
/// room its control stood in then.
#[derive(Clone, Debug, PartialEq)]
pub struct Fell<C> {
    /// When her hand made it, in microseconds of one clock.
    pub made: u64,
    /// The control it fell on, where that is known.
    pub control: Option<C>,
    /// What tells one kind of message of the program's from another.
    pub kind: u64,
    /// Where it went down, to the right and down in the window.
    pub at: (f64, f64),
    /// The room the control stood in as the pointer went down: left, top, width, height.
    pub stood: Option<(f64, f64, f64, f64)>,
}

/// Whether the pointer's press `now` fell by accident on a thing that the press `before`
/// brought under her hand: the second tap of a double tap on a table, landing on the dish that
/// came where the table stood; the second tap of two on "Begin", landing on the "Finished" it
/// became.
///
/// It did where it came less than [`guard`] after `before`, with no key struck `between`,
/// within [`NEAR`] of it and inside the room the first's control stood in, and fell on another
/// thing than `before` did: another control, or the same control sending another kind of
/// message. Everything else is hers: a press on the same thing, as on a button that counts,
/// however fast; a press on a key beside the one before; a hand that moved on; a press after
/// the time has passed.
#[must_use]
pub fn arrived_under<C: PartialEq>(
    before: &Fell<C>,
    now: &Fell<C>,
    between: bool,
    double: u64,
) -> bool {
    let soon = now.made >= before.made && now.made - before.made < guard(double);
    if !soon || between {
        return false;
    }
    let same_thing =
        before.control.is_some() && before.control == now.control && before.kind == now.kind;
    if same_thing {
        return false;
    }
    let near = (before.at.0 - now.at.0).hypot(before.at.1 - now.at.1) < NEAR;
    let in_its_place = before.stood.is_some_and(|(left, top, wide, high)| {
        now.at.0 >= left && now.at.0 < left + wide && now.at.1 >= top && now.at.1 < top + high
    });
    near && in_its_place
}

#[cfg(test)]
mod tests {
    use super::{Fell, arrived_under, guard};

    /// Her double-press time where she has not changed it, in microseconds.
    const DOUBLE: u64 = 500_000;

    /// A pointer's press on `control`, sending `kind`, at `at`, where its control stands in a
    /// room 80 wide and 32 high whose corner is at `corner`.
    fn fell(made: u64, control: char, kind: u64, at: (f64, f64), corner: (f64, f64)) -> Fell<char> {
        Fell {
            made,
            control: Some(control),
            kind,
            at,
            stood: Some((corner.0, corner.1, 80.0, 32.0)),
        }
    }

    #[test]
    fn a_second_press_on_what_the_first_brought_where_its_control_stood_is_not_hers() {
        let table = fell(1_000_000, 'a', 1, (120.0, 60.0), (100.0, 50.0));
        // 150 ms on, at the same place, a dish stands where the table stood.
        let dish = fell(1_150_000, 'b', 2, (121.0, 61.0), (100.0, 50.0));
        assert!(arrived_under(&table, &dish, false, DOUBLE));
        // "Begin" became "Finished": the same control, another kind of message.
        let finished = fell(1_150_000, 'a', 2, (120.0, 60.0), (100.0, 50.0));
        assert!(arrived_under(&table, &finished, false, DOUBLE));
        // Once seven tenths of her double-press time have passed, it is hers.
        let later = fell(
            1_000_000 + guard(DOUBLE),
            'b',
            2,
            (121.0, 61.0),
            (100.0, 50.0),
        );
        assert!(!arrived_under(&table, &later, false, DOUBLE));
        // Whoever asked Windows for more time between her presses is given more here too.
        assert!(arrived_under(&table, &later, false, DOUBLE * 2));
    }

    #[test]
    fn a_fast_hand_on_one_thing_or_on_what_stands_beside_it_is_never_slowed() {
        let add = fell(1_000_000, 'a', 1, (120.0, 60.0), (100.0, 50.0));
        // A button that counts, pressed again 80 ms on: the same control, the same message.
        let again = fell(1_080_000, 'a', 1, (120.0, 60.0), (100.0, 50.0));
        assert!(!arrived_under(&add, &again, false, DOUBLE));
        // The key beside it on a keypad, 8 pixels from the first press and outside its room.
        let beside = fell(1_080_000, 'b', 2, (182.0, 60.0), (180.0, 50.0));
        let first = fell(1_000_000, 'a', 1, (176.0, 60.0), (100.0, 50.0));
        assert!(!arrived_under(&first, &beside, false, DOUBLE));
        // A hand that moved on, to something else that came.
        let moved = fell(1_080_000, 'b', 2, (150.0, 60.0), (100.0, 50.0));
        assert!(!arrived_under(&add, &moved, false, DOUBLE));
        // A key struck between the two.
        let dish = fell(1_080_000, 'b', 2, (120.0, 60.0), (100.0, 50.0));
        assert!(!arrived_under(&add, &dish, true, DOUBLE));
        // A press that came before the one it is held against is judged by nothing.
        assert!(!arrived_under(&dish, &add, false, DOUBLE));
    }
}
