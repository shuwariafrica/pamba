//! A press that falls by accident on what has just come under her hand: the rule, with no
//! platform in it.
//!
//! She taps a table, and a dish arrives where the table stood before her second tap, or a
//! finger still coming down, has landed: a dish is ordered that nobody chose. A row is taken
//! away, the next slides up into its place, and the tap meant for the first takes the second.
//! No program should have to be deaf for a moment after each of its own drawings to be safe
//! from that, and none should lose the second of two quick presses on one thing for it either.
//!
//! **The rule.** A thing that has come to stand under a pointer which has not moved [`NEAR`]
//! since takes no press of that pointer until it has stood there for [`guard`] of her
//! double-press time: three tenths of a second where she has not changed it. The time runs
//! from when the thing had come to stand, which for a thing that travels to its place is the
//! end of its travel, and not from the press that brought it. A page cannot know when a thing
//! arrives under her hand; the window can, and judges every press by it.
//!
//! What is hers stays hers: the same thing pressed again, however fast, as a button that
//! counts; a pointer that moved on to the thing, which was aimed at it; whatever has stood its
//! time. A press that is not taken is seen not to be taken, by a ring where it fell, and the
//! program's log is told of it.
//!
//! The rule is for a pointer alone: a mouse, a pen, a finger. A key is never held back. Two
//! taps of a finger on one place are one movement of a hand, made before the eye has seen what
//! the first did; Enter struck twice is two movements she chose, and what she types ahead of a
//! window is kept for where the keyboard is sent, which a fast hand at a till relies on.

/// How far a pointer may stand from where it stood, in effective pixels, and still not have
/// been moved on purpose: a hand at rest trembles, and the second tap of a finger does not
/// land where the first did.
pub const NEAR: f64 = 12.0;

/// How long a thing must have stood under a resting pointer before that pointer's press on it
/// is hers, in microseconds: six tenths of her double-press time as Windows states it, which is
/// 300 milliseconds where she has not changed it and longer for whoever has asked Windows for
/// more time between her presses.
#[must_use]
pub const fn guard(double: u64) -> u64 {
    double / 10 * 6
}

/// Whether two places of a window are within [`NEAR`] of one another.
#[must_use]
pub fn near(one: (f64, f64), other: (f64, f64)) -> bool {
    (one.0 - other.0).hypot(one.1 - other.1) < NEAR
}

/// What stands under a pointer at rest, as the window last read it.
#[derive(Clone, Debug, PartialEq)]
pub struct Under<C> {
    /// The thing that stands there.
    pub thing: C,
    /// When it had come to stand there, in microseconds of one clock: for a thing that travels
    /// to its place, the end of its travel, which may be yet to come.
    pub stood: u64,
    /// Whether her own move brought the pointer to it, and not a drawing the thing to the
    /// pointer.
    pub hers: bool,
    /// Where the pointer stood as the thing came.
    pub rested: (f64, f64),
}

/// Whether a pointer's press made at `made`, at `at`, on the thing `on`, comes too soon to be
/// hers: `on` is the thing that came `under` the pointer by no move of hers, it has not yet
/// stood there [`guard`] of `double`, and the pointer is still within [`NEAR`] of where it
/// rested as the thing came.
#[must_use]
pub fn too_soon<C: PartialEq>(
    under: &Under<C>,
    on: &C,
    made: u64,
    at: (f64, f64),
    double: u64,
) -> bool {
    under.thing == *on
        && !under.hers
        && made <= under.stood.saturating_add(guard(double))
        && near(under.rested, at)
}

/// Whether a pointer's press made at `made` falls too soon on a thing that Windows opened at
/// `opened` in a window of its own, a menu or a flyout, where nothing can be read under the
/// pointer: less than [`guard`] of `double` before, the pointer not having come to rest
/// anywhere new since (`moved` is when it last did).
#[must_use]
pub fn opened_under(opened: u64, made: u64, double: u64, moved: Option<u64>) -> bool {
    made <= opened.saturating_add(guard(double)) && moved.is_none_or(|moved| moved <= opened)
}

/// Whether a press that began on one keyed thing would be given to another: `down` is what
/// told apart the keyed things under her pointer as it went down, and `now` the same as the
/// press is taken, each none where no keyed thing stood there.
///
/// A press belongs to what stood under her finger as it came down. A row she put her finger
/// on is answered elsewhere and leaves, and the row beneath slides up under the finger before
/// it lifts: the press was never meant for that row, and nothing is pressed. So where the
/// thing she pressed has gone, or another stands where it stood, the press is not taken, and
/// that is seen as any press not taken is. What began on no keyed thing is judged by the
/// other rules alone.
///
/// ```
/// use pamba_windows::logic::arrived::another;
///
/// // Her finger came down on the order 41. As it lifts, 41 is still what stands there.
/// assert!(!another(Some(41), Some(41)));
/// // 41 was answered and left, and 42 slid up under her finger: 42 is not pressed.
/// assert!(another(Some(41), Some(42)));
/// // 41 left and nothing keyed stands there now: nothing is pressed.
/// assert!(another(Some(41), None));
/// // A button that no key tells apart is the same button.
/// assert!(!another(None::<u64>, None));
/// ```
#[must_use]
pub fn another<K: PartialEq>(down: Option<K>, now: Option<K>) -> bool {
    match (down, now) {
        (Some(down), Some(now)) => down != now,
        (Some(_), None) => true,
        (None, _) => false,
    }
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
/// turned the thing under her hand into: the second tap of two on "Begin", landing on the
/// "Finished" it became; the second tap on a drawn thing that is no control of Windows', as a
/// solid of a scene, landing on what came where it stood.
///
/// It did where it came less than [`guard`] after `before`, with no key struck `between`,
/// within [`NEAR`] of it and inside the room the first's control stood in, and fell on another
/// thing than `before` did: another control, or the same control sending another kind of
/// message. Everything else is hers: a press on the same thing, as on a button that counts,
/// however fast; a press on a key beside the one before; a hand that moved on; a press after
/// the time has passed. A thing that arrives later than that, at the end of a travel, is held
/// by [`too_soon`].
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
    let in_its_place = before.stood.is_some_and(|(left, top, wide, high)| {
        now.at.0 >= left && now.at.0 < left + wide && now.at.1 >= top && now.at.1 < top + high
    });
    near(before.at, now.at) && in_its_place
}

#[cfg(test)]
mod tests {
    use super::{Fell, Under, arrived_under, guard, opened_under, too_soon};

    /// Her double-press time where she has not changed it, in microseconds.
    const DOUBLE: u64 = 500_000;

    /// The thing `thing`, come to stand at `stood` under a pointer resting at (120, 60).
    fn under(thing: char, stood: u64, hers: bool) -> Under<char> {
        Under {
            thing,
            stood,
            hers,
            rested: (120.0, 60.0),
        }
    }

    #[test]
    fn a_thing_takes_no_press_until_it_has_stood_under_a_resting_pointer() {
        // A dish came where the table stood, at 1.0 s, by the step of her first tap.
        let dish = under('b', 1_000_000, false);
        assert!(too_soon(&dish, &'b', 1_150_000, (121.0, 61.0), DOUBLE));
        assert!(too_soon(&dish, &'b', 1_300_000, (120.0, 60.0), DOUBLE));
        assert!(
            !too_soon(&dish, &'b', 1_300_001, (120.0, 60.0), DOUBLE),
            "a press on a thing that had stood three tenths of a second was not taken"
        );
        // Whoever asked Windows for more time between her presses is given more here too.
        assert!(too_soon(&dish, &'b', 1_500_000, (120.0, 60.0), DOUBLE * 2));
    }

    #[test]
    fn the_time_runs_from_when_the_thing_came_to_stand_and_not_from_the_press_before() {
        // A row slides in for 480 ms after a press at 1.0 s: it has come to stand at 1.48 s.
        let row = under('b', 1_480_000, false);
        assert!(
            too_soon(&row, &'b', 1_400_000, (120.0, 60.0), DOUBLE),
            "a press on a thing still on its way was taken"
        );
        assert!(
            too_soon(&row, &'b', 1_700_000, (120.0, 60.0), DOUBLE),
            "a press 220 ms after a row came to stand was taken, 700 ms after the press before"
        );
        assert!(!too_soon(&row, &'b', 1_780_001, (120.0, 60.0), DOUBLE));
    }

    #[test]
    fn what_is_hers_is_never_held_back() {
        let dish = under('b', 1_000_000, false);
        // A pointer that moved on to the thing was aimed at it.
        assert!(!too_soon(&dish, &'b', 1_100_000, (133.0, 60.0), DOUBLE));
        // A press on another thing than the one that came: the key beside it.
        assert!(!too_soon(&dish, &'c', 1_100_000, (120.0, 60.0), DOUBLE));
        // The thing her own move put under her pointer.
        let moved_to = under('b', 1_000_000, true);
        assert!(!too_soon(&moved_to, &'b', 1_010_000, (120.0, 60.0), DOUBLE));
        // A button that counts is the same thing at every press: it never came anew, so what
        // stands under the pointer is as her own move left it.
        let counts = under('a', 200_000, true);
        for made in [1_000_000, 1_060_000, 1_120_000] {
            assert!(!too_soon(&counts, &'a', made, (120.0, 60.0), DOUBLE));
        }
    }

    #[test]
    fn what_windows_opens_under_a_resting_pointer_takes_no_press_until_it_has_stood() {
        assert!(opened_under(1_000_000, 1_180_000, DOUBLE, None));
        assert!(opened_under(1_000_000, 1_300_000, DOUBLE, None));
        assert!(!opened_under(1_000_000, 1_300_001, DOUBLE, None));
        // Made before the opening and heard after it, behind a stall.
        assert!(opened_under(1_000_000, 900_000, DOUBLE, None));
        // A pointer that came to rest somewhere new after the opening was aimed.
        assert!(!opened_under(1_000_000, 1_200_000, DOUBLE, Some(1_100_000)));
        assert!(opened_under(1_000_000, 1_200_000, DOUBLE, Some(1_000_000)));
    }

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
    fn a_second_press_on_what_the_first_made_of_the_thing_under_it_is_not_hers() {
        let begin = fell(1_000_000, 'a', 1, (120.0, 60.0), (100.0, 50.0));
        // "Begin" became "Finished": the same control, another kind of message.
        let finished = fell(1_150_000, 'a', 2, (120.0, 60.0), (100.0, 50.0));
        assert!(arrived_under(&begin, &finished, false, DOUBLE));
        // Another thing where the first stood, as one drawn thing in the place of another.
        let other = fell(1_150_000, 'b', 2, (121.0, 61.0), (100.0, 50.0));
        assert!(arrived_under(&begin, &other, false, DOUBLE));
        // Once six tenths of her double-press time have passed, it is hers.
        let later = fell(
            1_000_000 + guard(DOUBLE),
            'b',
            2,
            (121.0, 61.0),
            (100.0, 50.0),
        );
        assert!(!arrived_under(&begin, &later, false, DOUBLE));
        assert!(arrived_under(&begin, &later, false, DOUBLE * 2));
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
