//! Whether a press the person made is taken, judged from values alone.
//!
//! A press is judged by four things: the instant from which a press counts, the instant her hand
//! made it, whether Windows called it the second of a double press, and whether it fell on the
//! control she pressed last. Its instants are on one clock, the computer's performance counter, by
//! the time the rule sees them; the input's own clock may be coarser, and its grain comes with it.
//! A click carries no input of its own, so each click is paired with the input heard at the
//! window's root that raised it. A pointer's press is kept from its press until the last mark put
//! on the window's queue when it ended has run, and a click takes the oldest released press not
//! yet taken: clicks run in the order raised and releases are heard in the order made. Where no
//! such press is kept, the click takes the last key heard since the click before where it fell on
//! the control that holds the keyboard, else nothing, which makes it an invoke whose control is
//! not known.

/// An instant on the computer's performance counter, in microseconds since the computer started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct At(pub(crate) u64);

/// From when a press counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counts {
    /// No press has been taken in this window: every press counts.
    Always,
    /// A press has been taken, and the drawing that followed it is not yet on the screen.
    NotYet,
    /// The drawing that followed the last press taken was on the screen at this instant.
    From(At),
}

/// One frame asked for after a press taken, so that the mark put when it came is told from a mark
/// put for an earlier one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asking(pub(crate) u64);

/// How far what the last press taken did has been shown, from which [`Counts`] follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// No press has been taken.
    Unwatched,
    /// A press has been taken, and the frame asked for after its step has not come.
    Awaiting(Asking),
    /// That frame came, and since then no frame was drawn and the mark put then has not run.
    Framed(Asking),
    /// What the step left was on the screen at this instant: the first frame drawn after the
    /// frame asked for, or, where the step drew nothing, the mark put when that frame came.
    Showing(At),
}

impl Shown {
    /// The frame asked for came.
    #[must_use]
    pub(crate) fn frame(self) -> Self {
        match self {
            Self::Awaiting(asking) => Self::Framed(asking),
            other => other,
        }
    }

    /// A frame was drawn: where it is the first after the frame asked for, the next press counts
    /// from now.
    #[must_use]
    pub(crate) fn drawn(self, at: At) -> Self {
        match self {
            Self::Framed(_) => Self::Showing(at),
            other => other,
        }
    }

    /// The mark put when the frame of `asking` came has run: where no frame was drawn since,
    /// the next press counts from now.
    #[must_use]
    pub(crate) fn marked(self, asking: Asking, at: At) -> Self {
        match self {
            Self::Framed(framed) if framed == asking => Self::Showing(at),
            other => other,
        }
    }

    /// From when a press counts.
    pub(crate) fn counts(self) -> Counts {
        match self {
            Self::Unwatched => Counts::Always,
            Self::Awaiting(_) | Self::Framed(_) => Counts::NotYet,
            Self::Showing(at) => Counts::From(at),
        }
    }
}

/// What the rule judges of one press.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Press<C> {
    /// When her hand made it.
    pub(crate) made: At,
    /// How far, in microseconds, `made` may stand from the true instant.
    pub(crate) grain: u64,
    /// Windows called it the second of a double press.
    pub(crate) second: bool,
    /// The control it fell on; none for an invoke, whose control is not known.
    pub(crate) control: Option<C>,
}

/// What comes of a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Judged {
    /// It is the program's message.
    Taken,
    /// It is the second activation of one gesture, and no press.
    SameGesture,
    /// It was made before she was shown what her last press did, on the same control: nothing
    /// comes of it.
    SamePress,
    /// It was made before she was shown what her last press did, on another control: the program
    /// says what is taken in its place.
    Early,
}

/// What comes of `press`, given from when a press counts and the control of the last press taken.
pub(crate) fn judge<C: PartialEq>(counts: Counts, last: Option<&C>, press: &Press<C>) -> Judged {
    if press.second {
        return Judged::SameGesture;
    }
    // Where the grain leaves it in doubt whether her hand moved before the drawing was shown, it
    // did.
    let early = match counts {
        Counts::Always => false,
        Counts::NotYet => true,
        Counts::From(shown) => press.made.0 <= shown.0.saturating_add(press.grain),
    };
    // A press whose control is not known is never the same press: it is told, never dropped.
    let same = press
        .control
        .as_ref()
        .is_some_and(|control| last == Some(control));
    match (early, same) {
        (false, _) => Judged::Taken,
        (true, true) => Judged::SamePress,
        (true, false) => Judged::Early,
    }
}

/// A key pressed, as the double press of a key is judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key<C> {
    /// Windows' code for the key.
    pub(crate) code: i32,
    pub(crate) made: At,
    /// The control that held the keyboard.
    pub(crate) control: C,
}

/// Whether `key` is the second of a double press after `previous`: the same key on the same
/// control, inside `double` microseconds, the person's own double-press time as Windows states it.
pub(crate) fn second_key<C: PartialEq>(
    previous: Option<&Key<C>>,
    key: &Key<C>,
    double: u64,
) -> bool {
    previous.is_some_and(|previous| {
        previous.code == key.code
            && previous.control == key.control
            && key.made.0.saturating_sub(previous.made.0) <= double
    })
}

/// What a click is the press of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Paired<C> {
    /// The oldest pointer press released and not yet taken when it ran. Its control is known only
    /// where every such press fell on one control; `second` where Windows called it the second of
    /// a double tap.
    Pointer {
        made: At,
        control: Option<C>,
        second: bool,
    },
    /// A key heard since the click before, on the control that holds the keyboard.
    Key(Key<C>),
    /// No input of a hand: an invoke.
    Invoke,
}

/// A press's mark, put on the window's dispatcher queue when its pointer ended, and handed to
/// [`Pairing::marked`] when it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mark(u64);

/// A pointer press the root heard.
#[derive(Debug)]
struct Kept<C> {
    mark: Mark,
    pointer: u32,
    made: At,
    control: C,
    second: bool,
    /// Its pointer was released, cancelled or lost its capture.
    released: bool,
    /// A click has taken it.
    spent: bool,
    /// The marks put for it that have not run.
    marks: u32,
}

/// What the root has heard that a click may be the press of.
#[derive(Debug)]
pub(crate) struct Pairing<C> {
    /// In the order pressed.
    kept: Vec<Kept<C>>,
    /// The next press's mark. It is never given twice on a thread, so that a mark left on the
    /// queue by a window gone finds nothing of the next.
    next: u64,
    key: Option<Key<C>>,
}

impl<C> Default for Pairing<C> {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            next: 0,
            key: None,
        }
    }
}

impl<C: PartialEq + Clone> Pairing<C> {
    /// A pointer went down on `control`.
    pub(crate) fn pressed(&mut self, pointer: u32, made: At, control: C) {
        // A pointer heard going down again before it was heard to end is down once.
        self.kept
            .retain(|kept| kept.released || kept.pointer != pointer);
        let mark = Mark(self.next);
        self.next = self.next.wrapping_add(1);
        self.kept.push(Kept {
            mark,
            pointer,
            made,
            control,
            second: false,
            released: false,
            spent: false,
            marks: 0,
        });
    }

    /// A pointer was released, cancelled or lost its capture: its last press is released, and the
    /// mark returned is to be put on the window's dispatcher queue. None where no press of that
    /// pointer is kept.
    pub(crate) fn ended(&mut self, pointer: u32) -> Option<Mark> {
        // The press still down where there is one, since it went down last; else a released one
        // whose capture is lost after its release.
        let kept = self
            .kept
            .iter_mut()
            .rev()
            .find(|kept| kept.pointer == pointer)?;
        kept.released = true;
        kept.marks = kept.marks.saturating_add(1);
        Some(kept.mark)
    }

    /// `mark` has run: its press is forgotten once the last mark put for it has run, whether or
    /// not a click took it.
    pub(crate) fn marked(&mut self, mark: Mark) {
        if let Some(kept) = self.kept.iter_mut().find(|kept| kept.mark == mark) {
            kept.marks = kept.marks.saturating_sub(1);
        }
        self.kept.retain(|kept| !kept.released || kept.marks > 0);
    }

    /// Windows calls the pointer that went down last the second of a double tap.
    pub(crate) fn double(&mut self) {
        if let Some(kept) = self.kept.last_mut() {
            kept.second = true;
        }
    }

    /// A key went down that is no held key's repeat.
    pub(crate) fn keyed(&mut self, key: Key<C>) {
        self.key = Some(key);
    }

    /// What a click that runs now is the press of, given the control that holds the keyboard.
    pub(crate) fn click(&mut self, holding: Option<&C>) -> Paired<C> {
        let key = self.key.take();
        // A press still down is no click's.
        let mut open = self
            .kept
            .iter_mut()
            .filter(|kept| kept.released && !kept.spent);
        let Some(oldest) = open.next() else {
            return match key {
                Some(key) if holding == Some(&key.control) => Paired::Key(key),
                _ => Paired::Invoke,
            };
        };
        // A press released off its control raised no click, so where the presses fell on more
        // than one control, which this click is of is not known.
        let one = open.all(|kept| kept.control == oldest.control);
        oldest.spent = true;
        Paired::Pointer {
            made: oldest.made,
            control: one.then(|| oldest.control.clone()),
            second: oldest.second,
        }
    }

    /// The window has gone: everything heard is forgotten.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
        self.key = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Asking, At, Counts, Judged, Key, Mark, Paired, Pairing, Press, Shown, judge, second_key,
    };

    const SHOWN: At = At(1_000_000);
    const GRAIN: u64 = 16_000;

    fn press(made: u64, control: char) -> Press<char> {
        Press {
            made: At(made),
            grain: GRAIN,
            second: false,
            control: Some(control),
        }
    }

    #[test]
    fn a_press_in_a_window_where_none_was_taken_is_taken() {
        assert_eq!(judge(Counts::Always, None, &press(5, 'a')), Judged::Taken);
    }

    #[test]
    fn a_press_made_after_the_drawing_was_shown_and_past_the_grain_is_taken() {
        let made = SHOWN.0 + GRAIN + 1;
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &press(made, 'a')),
            Judged::Taken
        );
    }

    #[test]
    fn a_press_made_inside_the_grain_after_the_drawing_was_shown_is_early() {
        let made = SHOWN.0 + GRAIN;
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &press(made, 'b')),
            Judged::Early
        );
    }

    #[test]
    fn a_press_made_before_the_drawing_was_shown_on_the_control_pressed_last_is_the_same_press() {
        let made = SHOWN.0 - 1;
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &press(made, 'a')),
            Judged::SamePress
        );
    }

    #[test]
    fn a_press_made_before_the_drawing_was_shown_on_another_control_is_early() {
        let made = SHOWN.0 - 1;
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &press(made, 'b')),
            Judged::Early
        );
    }

    #[test]
    fn a_press_while_the_last_ones_drawing_is_not_yet_shown_is_early() {
        let made = SHOWN.0 + 10 * GRAIN;
        assert_eq!(
            judge(Counts::NotYet, Some(&'a'), &press(made, 'a')),
            Judged::SamePress
        );
        assert_eq!(
            judge(Counts::NotYet, Some(&'a'), &press(made, 'b')),
            Judged::Early
        );
    }

    #[test]
    fn the_second_of_a_double_press_is_the_same_gesture_whenever_it_was_made() {
        let second = Press {
            second: true,
            ..press(SHOWN.0 + 10 * GRAIN, 'a')
        };
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &second),
            Judged::SameGesture
        );
        assert_eq!(judge(Counts::Always, None, &second), Judged::SameGesture);
    }

    fn key(code: i32, made: u64, control: char) -> Key<char> {
        Key {
            code,
            made: At(made),
            control,
        }
    }

    #[test]
    fn the_same_key_on_the_same_control_inside_the_double_press_time_is_a_double_press() {
        let first = key(13, 1_000, 'a');
        assert!(second_key(Some(&first), &key(13, 501_000, 'a'), 500_000));
    }

    #[test]
    fn a_key_is_no_double_press_past_the_time_on_another_key_or_control_or_alone() {
        let first = key(13, 1_000, 'a');
        assert!(!second_key(Some(&first), &key(13, 501_001, 'a'), 500_000));
        assert!(!second_key(Some(&first), &key(32, 2_000, 'a'), 500_000));
        assert!(!second_key(Some(&first), &key(13, 2_000, 'b'), 500_000));
        assert!(!second_key(None, &key(13, 2_000, 'a'), 500_000));
    }

    fn pointer(made: u64, control: Option<char>) -> Paired<char> {
        Paired::Pointer {
            made: At(made),
            control,
            second: false,
        }
    }

    /// A press on `control` by `pointer`, released.
    fn released(pairing: &mut Pairing<char>, pointer: u32, made: u64, control: char) -> Mark {
        pairing.pressed(pointer, At(made), control);
        pairing.ended(pointer).expect("the press is kept")
    }

    #[test]
    fn a_click_takes_its_released_press_on_its_control_whichever_holds_the_keyboard() {
        let mut pairing = Pairing::default();
        released(&mut pairing, 1, 10, 'a');
        assert_eq!(pairing.click(Some(&'b')), pointer(10, Some('a')));
    }

    #[test]
    fn two_released_presses_on_one_control_and_two_clicks_take_one_each_oldest_first() {
        let mut pairing = Pairing::default();
        released(&mut pairing, 1, 10, 'a');
        released(&mut pairing, 1, 20, 'a');
        assert_eq!(pairing.click(None), pointer(10, Some('a')));
        assert_eq!(pairing.click(None), pointer(20, Some('a')));
    }

    #[test]
    fn three_presses_on_one_control_whose_middle_raised_no_click_keep_the_control_at_both_clicks() {
        let mut pairing = Pairing::default();
        released(&mut pairing, 1, 10, 'a');
        released(&mut pairing, 1, 20, 'a');
        released(&mut pairing, 1, 30, 'a');
        assert_eq!(pairing.click(None), pointer(10, Some('a')));
        assert_eq!(pairing.click(None), pointer(20, Some('a')));
    }

    #[test]
    fn released_presses_on_two_controls_give_a_click_the_oldests_instant_and_no_control() {
        let mut pairing = Pairing::default();
        released(&mut pairing, 1, 10, 'a');
        released(&mut pairing, 1, 20, 'b');
        assert_eq!(pairing.click(Some(&'a')), pointer(10, None));
    }

    #[test]
    fn a_press_still_down_is_no_clicks_and_the_click_takes_the_released_one() {
        let mut pairing = Pairing::default();
        pairing.pressed(1, At(10), 'a');
        released(&mut pairing, 2, 20, 'b');
        assert_eq!(pairing.click(None), pointer(20, Some('b')));
    }

    #[test]
    fn a_released_press_is_kept_until_the_last_mark_put_for_it_has_run() {
        let mut pairing = Pairing::default();
        let release = released(&mut pairing, 1, 10, 'a');
        // Its capture is lost after its release.
        let lost = pairing.ended(1).expect("the press is kept");
        pairing.marked(release);
        assert_eq!(pairing.click(None), pointer(10, Some('a')));
        pairing.marked(lost);
        assert!(pairing.kept.is_empty());
    }

    #[test]
    fn a_press_dragged_off_is_forgotten_when_its_mark_runs_and_a_key_then_makes_the_click() {
        let mut pairing = Pairing::default();
        let mark = released(&mut pairing, 1, 10, 'a');
        pairing.marked(mark);
        pairing.keyed(key(13, 20, 'a'));
        assert_eq!(pairing.click(Some(&'a')), Paired::Key(key(13, 20, 'a')));
    }

    #[test]
    fn a_pointer_heard_going_down_again_is_kept_once() {
        let mut pairing = Pairing::default();
        pairing.pressed(1, At(10), 'a');
        released(&mut pairing, 1, 20, 'a');
        assert_eq!(pairing.kept.len(), 1);
        assert_eq!(pairing.click(None), pointer(20, Some('a')));
    }

    #[test]
    fn a_mark_left_by_a_window_gone_finds_nothing_of_the_next() {
        let mut pairing = Pairing::default();
        let left = released(&mut pairing, 1, 10, 'a');
        pairing.forget();
        released(&mut pairing, 1, 20, 'b');
        pairing.marked(left);
        assert_eq!(pairing.click(None), pointer(20, Some('b')));
    }

    #[test]
    fn a_key_makes_the_click_only_on_the_control_that_holds_the_keyboard() {
        let mut pairing = Pairing::default();
        pairing.keyed(key(13, 20, 'a'));
        assert_eq!(pairing.click(Some(&'b')), Paired::Invoke);
    }

    #[test]
    fn a_key_heard_before_the_click_before_is_no_clicks_press() {
        let mut pairing = Pairing::default();
        pairing.keyed(key(13, 20, 'a'));
        let _ = pairing.click(Some(&'a'));
        assert_eq!(pairing.click(Some(&'a')), Paired::Invoke);
    }

    #[test]
    fn a_click_with_no_input_is_an_invoke() {
        assert_eq!(Pairing::<char>::default().click(Some(&'a')), Paired::Invoke);
    }

    #[test]
    fn windows_double_tap_marks_the_press_that_went_down_last() {
        let mut pairing = Pairing::default();
        released(&mut pairing, 1, 10, 'a');
        released(&mut pairing, 1, 20, 'a');
        pairing.double();
        assert_eq!(pairing.click(None), pointer(10, Some('a')));
        assert_eq!(
            pairing.click(None),
            Paired::Pointer {
                made: At(20),
                control: Some('a'),
                second: true
            }
        );
    }

    #[test]
    fn an_early_invoke_is_told_and_never_the_same_press() {
        let invoke = Press {
            made: At(SHOWN.0 - 1),
            grain: 0,
            second: false,
            control: None,
        };
        assert_eq!(judge(Counts::From(SHOWN), None, &invoke), Judged::Early);
        assert_eq!(judge(Counts::NotYet, Some(&'a'), &invoke), Judged::Early);
    }

    const SECOND: u64 = 1_000_000;
    const ASKING: Asking = Asking(7);

    #[test]
    fn a_press_waits_from_its_taking_until_the_frame_asked_for_shows_something() {
        assert_eq!(Shown::Unwatched.counts(), Counts::Always);
        assert_eq!(Shown::Awaiting(ASKING).counts(), Counts::NotYet);
        assert_eq!(Shown::Awaiting(ASKING).frame().counts(), Counts::NotYet);
    }

    #[test]
    fn a_press_counts_from_the_first_frame_drawn_after_the_frame_asked_for() {
        let drawn = At(SHOWN.0 + 900);
        let shown = Shown::Awaiting(ASKING).frame().drawn(drawn);
        assert_eq!(shown.counts(), Counts::From(drawn));
        assert_eq!(shown.drawn(At(drawn.0 + SECOND)), shown);
        assert_eq!(shown.marked(ASKING, At(drawn.0 + SECOND)), shown);
    }

    #[test]
    fn a_press_counts_from_the_frames_mark_where_nothing_was_drawn_before_it_ran() {
        let shown = Shown::Awaiting(ASKING).frame().marked(ASKING, SHOWN);
        assert_eq!(shown.counts(), Counts::From(SHOWN));
    }

    #[test]
    fn a_frame_drawn_or_a_mark_run_before_the_frame_asked_for_does_not_end_the_wait() {
        let awaiting = Shown::Awaiting(ASKING);
        assert_eq!(awaiting.drawn(SHOWN), awaiting);
        assert_eq!(awaiting.marked(ASKING, SHOWN), awaiting);
        assert_eq!(Shown::Unwatched.frame(), Shown::Unwatched);
    }

    #[test]
    fn a_mark_put_for_an_earlier_frame_does_not_end_the_wait() {
        let framed = Shown::Awaiting(ASKING).frame();
        assert_eq!(framed.marked(Asking(ASKING.0 - 1), SHOWN), framed);
    }

    #[test]
    fn two_presses_a_second_apart_whose_step_draws_nothing_are_both_taken() {
        // The first press was taken, its step drew nothing, and the frame's mark ran.
        let counts = Shown::Awaiting(ASKING)
            .frame()
            .marked(ASKING, SHOWN)
            .counts();
        let second = Press {
            grain: 0,
            ..press(SHOWN.0 + SECOND, 'a')
        };
        assert_eq!(judge(counts, Some(&'a'), &second), Judged::Taken);
    }

    #[test]
    fn two_presses_inside_one_frame_whose_step_draws_nothing_are_one() {
        let counts = Shown::Awaiting(ASKING)
            .frame()
            .marked(ASKING, SHOWN)
            .counts();
        let second = Press {
            grain: 0,
            ..press(SHOWN.0 - 1, 'a')
        };
        assert_eq!(judge(counts, Some(&'a'), &second), Judged::SamePress);
    }
}
