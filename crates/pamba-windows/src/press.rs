//! Whether a press the person made is taken, judged from values alone.
//!
//! A press is judged by the instants from which a press counts, one by what her last press came to
//! and one by the last news the program took; by whether the program says its state holds what her
//! last press came to; by whether its callback was drawn before that news; and by the instant her
//! hand made it, whether it is one gesture with the hand's press before it, whether it fell on the
//! control she pressed last, whether a key of hers typed into the control it fell on since the step
//! of an input of hers brought the keyboard there, and whether a hand made it at all. A hand's
//! press is one gesture with the hand's press judged just before it where both fell on one control
//! within her double-press time, by the inputs' own instants, whatever came of that one; so of a
//! quick run on one control the first alone is judged as a press. A press asked through UI
//! Automation has no instant of its own and runs when the window's thread comes to it, in no order
//! the window keeps against its other work, so it is judged as made her double-press time before it
//! ran: the earliest asking one intention allows. Its instants are on one clock, the computer's
//! performance counter, by the time the rule sees them; the input's own clock may be coarser, and
//! its grain comes with it. A click carries no input of its own, so each click is paired with the
//! input heard at the window's root that raised it. A pointer's press is kept from its press until
//! the last mark put on the window's queue when it ended has run, and a click takes the oldest
//! released press not yet taken: clicks run in the order raised and releases are heard in the order
//! made. Where no such press is kept, the click takes the last key heard since the click before
//! where it fell on the control that holds the keyboard, else nothing, which makes it an invoke
//! whose control is not known.
//!
//! Beside that, whether a press lands on what she can have seen is judged from when the control
//! under her hand came there and what put it there: her own move, the step of an input of hers, or
//! news; whether she typed into it since; for a resting pointer, whether it rested there when the
//! control came; and for any pointer, when a drawing made or moved the control it fell on.

/// An instant on the computer's performance counter, in microseconds since the computer started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct At(pub(crate) u64);

/// From when a press counts, by what one thing came to: her last press taken, or the last news.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counts {
    /// There has been no such thing in this window: every press counts.
    Always,
    /// What it came to is not yet on the screen.
    NotYet,
    /// What it came to was on the screen at this instant.
    From(At),
}

/// One frame asked for after a press taken or after news, so that the mark put when it came is told
/// from a mark put for an earlier one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asking(pub(crate) u64);

/// How far what the last press taken came to, or the last news, has been shown, from which
/// [`Counts`] follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// No press has been taken, or no news has come.
    Unwatched,
    /// A press has been taken, and the program is not answered: no frame is asked for.
    Unanswered,
    /// The frame asked for, once the program was answered or once news came, has not come.
    Awaiting(Asking),
    /// That frame came, and since then no frame was drawn and the mark put then has not run.
    Framed(Asking),
    /// What the step left was on the screen at this instant: the first frame drawn after the
    /// frame asked for, or, where the step drew nothing, the mark put when that frame came.
    Showing(At),
}

impl Shown {
    /// A step has left the program answered: where a press taken waits on that, the frame of
    /// `asking` is asked for now. Asked once, it is not asked again.
    #[must_use]
    pub(crate) fn answered(self, asking: Asking) -> Self {
        match self {
            Self::Unanswered => Self::Awaiting(asking),
            other => other,
        }
    }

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
            Self::Unanswered | Self::Awaiting(_) | Self::Framed(_) => Counts::NotYet,
            Self::Showing(at) => Counts::From(at),
        }
    }
}

/// Who made a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// A hand, at an instant of its own.
    Hand,
    /// UI Automation's invoke, as a screen reader or voice control asks it: no input of a hand.
    Automation,
}

/// What the rule judges of one press.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Press<C> {
    /// When her hand made it.
    pub(crate) made: At,
    /// How far, in microseconds, `made` may stand from the true instant.
    pub(crate) grain: u64,
    /// It is one gesture with the hand's press judged before it: [`same_gesture`].
    pub(crate) gesture: bool,
    /// The control it fell on; none for an invoke, whose control is not known.
    pub(crate) control: Option<C>,
    pub(crate) by: By,
    /// Since the click before ran, the root heard a key go down other than the one this press is
    /// paired with: her hand did something between the two presses.
    pub(crate) between: bool,
}

/// What comes of a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Judged {
    /// It is the program's message.
    Taken,
    /// It is the second activation of one gesture, and no press.
    SameGesture,
    /// It was made on the control she pressed last, before she was shown what that press came
    /// to: the program's `again` says what is taken in its place.
    Again,
    /// It is early in any other way: the program's `early` says what is taken in its place.
    Early,
}

/// What a press is judged by beside her last press: the news, and the program's own word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Beside {
    /// From when a press counts by the last news the program took.
    pub(crate) news: Counts,
    /// The press's callback was made by a drawing older than the last news.
    pub(crate) drawn_before_news: bool,
    /// The program says its state holds what her last press came to.
    pub(crate) answered: bool,
    /// The press is a key's on the control that the step of an input of hers brought the keyboard
    /// to, and a key of hers has typed into that control since: the keys before it went, in their
    /// order, to what that step drew, so it is not early by her last press, whatever its instant.
    pub(crate) typed_into: bool,
}

/// What comes of `press`, given from when a press counts by her last press, the control of that
/// press, and what stands beside it.
pub(crate) fn judge<C: PartialEq>(
    counts: Counts,
    last: Option<&C>,
    beside: Beside,
    press: &Press<C>,
) -> Judged {
    if press.gesture {
        return Judged::SameGesture;
    }
    let by_last = !beside.typed_into && early_by(counts, press);
    if !by_last && !early_by(beside.news, press) && !beside.drawn_before_news && beside.answered {
        return Judged::Taken;
    }
    // A press whose control is not known is never made again: it is told, never dropped. One early
    // by the news or by the program's word alone goes to `early` whichever control it fell on:
    // what her last press came to has been shown, so it is no press made again.
    let again = by_last
        && press
            .control
            .as_ref()
            .is_some_and(|control| last == Some(control));
    if again { Judged::Again } else { Judged::Early }
}

/// Whether `press` was made before what `counts` waits on was shown.
fn early_by<C>(counts: Counts, press: &Press<C>) -> bool {
    match counts {
        Counts::Always => false,
        Counts::NotYet => true,
        // Where the grain leaves it in doubt whether her hand moved before the drawing was shown,
        // it did.
        Counts::From(shown) => press.made.0 <= shown.0.saturating_add(press.grain),
    }
}

/// A press asked through UI Automation that ran at `ran`, as made `double` microseconds before
/// it, the person's own double-press time as Windows states it.
pub(crate) fn invoked<C>(ran: At, double: u64) -> Press<C> {
    Press {
        made: At(ran.0.saturating_sub(double)),
        grain: 0,
        gesture: false,
        control: None,
        by: By::Automation,
        between: false,
    }
}

/// The hand's press judged last whose control is known, which the next hand's press is judged
/// against as one gesture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Before<C> {
    made: At,
    grain: u64,
    control: C,
}

/// Whether `press` is one gesture with `before`: a hand's, on the same control, made within
/// `double` microseconds of it, the person's own double-press time as Windows states it. Where the
/// two instants' grains leave it in doubt, it is: the comparison errs to not taking.
pub(crate) fn same_gesture<C: PartialEq>(
    before: Option<&Before<C>>,
    press: &Press<C>,
    double: u64,
) -> bool {
    let (Some(before), Some(control), By::Hand) = (before, press.control.as_ref(), press.by) else {
        return false;
    };
    let within = double
        .saturating_add(before.grain)
        .saturating_add(press.grain);
    !press.between
        && before.control == *control
        && press.made.0.saturating_sub(before.made.0) <= within
}

/// What the next press is judged against once `press` has been: a hand's press whose control is
/// known stands as the press before, one whose control is not known leaves none, and an invoke
/// leaves the hand's press before it.
pub(crate) fn judged<C: Clone>(before: Option<Before<C>>, press: &Press<C>) -> Option<Before<C>> {
    match press.by {
        By::Automation => before,
        By::Hand => press.control.clone().map(|control| Before {
            made: press.made,
            grain: press.grain,
            control,
        }),
    }
}

/// What put a control under her hand: under the keyboard, or at the place where her pointer
/// presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Put {
    /// Her own move: a key of hers that moved the keyboard, or her pointer's press.
    Her,
    /// The step of an input of hers, a press of hers among them.
    Step,
    /// A turn of news: an outcome, an answer from elsewhere, a question a job asks.
    News,
}

/// When a control came under her hand, and what put it there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Came {
    pub(crate) at: At,
    pub(crate) by: Put,
}

/// What a press on a control that came under her hand by the step of a press of hers says of her
/// having seen it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Since {
    /// A key's press on the control that holds the keyboard: whether a key of hers typed into it
    /// since it came there.
    Keys { typed: bool },
    /// A pointer's press: whether the pointer rested where it presses when the control came there,
    /// and has not moved since.
    Pointer { rested: bool },
}

/// Whether a press she made at `made`, within `grain`, falls on a control she cannot have seen: one
/// that `came` under her hand by no input of hers less than `double` microseconds, her
/// double-press time, before. Where her own press's step put it there, a key of hers that typed
/// into it, and her pointer's moving to it, make it hers sooner; where news put it there, nothing
/// but her own move of the keyboard does. Where the grain leaves it in doubt, the press is too
/// soon: the rule errs to not taking.
pub(crate) fn unseen(came: Came, made: At, grain: u64, double: u64, since: Since) -> bool {
    let soon = made.0 <= came.at.0.saturating_add(double).saturating_add(grain);
    soon && match (came.by, since) {
        (Put::Her, _) => false,
        (Put::Step, Since::Keys { typed }) => !typed,
        (Put::Step, Since::Pointer { rested }) => rested,
        (Put::News, _) => true,
    }
}

/// Whether a pointer's press she made at `made` falls on a control that a drawing made, or moved
/// under the press's point, at `drawn`, less than `double` microseconds, her double-press time,
/// before, with the pointer resting where it was when the control came: a press she cannot have
/// aimed at it, by mouse, finger or pen alike. `moved` is when the pointer last came to rest
/// somewhere new; a pointer that did so after the control came was aimed at it.
pub(crate) fn drawn_under(drawn: At, made: At, double: u64, moved: Option<At>) -> bool {
    made.0 <= drawn.0.saturating_add(double) && moved.is_none_or(|moved| moved <= drawn)
}

/// Whether what stands at the pointer's resting place is to be read now as her move left it: she
/// came to rest at `rested`, it has not been read since (`read`), and every drawing that stood
/// unread (`unread`) stood before she came to rest. What such a read finds came there by her move,
/// so a drawing applied after it, or her press, is judged against it.
pub(crate) fn rest_as_left(rested: Option<At>, read: bool, unread: Option<At>) -> bool {
    !read && rested.is_some_and(|rested| unread.is_none_or(|unread| unread <= rested))
}

/// What she reads of a control: what a screen reader calls it, the words and signs drawn in it,
/// whether it takes a press, and the state it shows.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub(crate) name: Option<String>,
    pub(crate) words: Vec<String>,
    pub(crate) signs: Vec<Sign>,
    pub(crate) enabled: bool,
    pub(crate) shows: Option<Shows>,
}

/// A sign drawn in a control: a font's glyph, or one of Windows' symbols by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    Glyph(String),
    Symbol(i32),
}

/// The state a control shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shows {
    /// Ticked or chosen, or neither; none where it shows itself in between.
    Checked(Option<bool>),
    On(bool),
}

impl Look {
    /// Whether she reads `self` and `other` alike: each thing she reads of a control the same.
    fn reads_as(&self, other: &Self) -> bool {
        self.name == other.name
            && self.words == other.words
            && self.signs == other.signs
            && self.enabled == other.enabled
            && self.shows == other.shows
    }
}

/// When the control a read of the resting place `found`, as she reads it, came there: when the
/// control read there before came, where it is that control and she reads it as she read it then;
/// else as the read says, `new`. A drawing that changes what she reads of a control gives her
/// another control, wherever it stands.
pub(crate) fn came_at_read<C: PartialEq>(
    was: Option<(&C, &Look, Came)>,
    found: (&C, &Look),
    new: Came,
) -> Came {
    match was {
        Some((control, read, came)) if control == found.0 && read.reads_as(found.1) => came,
        _ => new,
    }
}

/// The presses stopped before their control heard them, of controls whose press fires a click,
/// each kept by its pointer until it ends: released on its control, it is that control's click.
#[derive(Debug)]
pub(crate) struct Stopped<C> {
    kept: Vec<(u32, C)>,
}

impl<C> Default for Stopped<C> {
    fn default() -> Self {
        Self { kept: Vec::new() }
    }
}

impl<C: PartialEq> Stopped<C> {
    /// `pointer` went down on `control` and its press was stopped. A pointer heard going down
    /// again before it was heard to end is down once, on what it went down on last.
    pub(crate) fn stopped(&mut self, pointer: u32, control: C) {
        self.ended(pointer);
        self.kept.push((pointer, control));
    }

    /// `pointer` was released on `on`: whether that is the click of a press stopped on `on`. The
    /// press ends either way.
    pub(crate) fn released(&mut self, pointer: u32, on: &C) -> bool {
        let clicked = self
            .kept
            .iter()
            .any(|(kept, control)| *kept == pointer && control == on);
        self.ended(pointer);
        clicked
    }

    /// `pointer` ended off any control it was stopped on, or was cancelled: its press is no click.
    pub(crate) fn ended(&mut self, pointer: u32) {
        self.kept.retain(|(kept, _)| *kept != pointer);
    }

    /// The window has gone.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
    }
}

/// A key pressed on the control that held the keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key<C> {
    pub(crate) made: At,
    /// The control that held the keyboard.
    pub(crate) control: C,
    /// The key that went down.
    pub(crate) code: Code,
}

/// Which key went down, as Windows numbers its virtual keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Code(pub(crate) i32);

/// What a click is the press of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Paired<C> {
    /// The oldest pointer press released and not yet taken when it ran. Its control is known only
    /// where every such press fell on one control. `between`: a key went down since the click
    /// before ran. `unseen`: the press went down on what came under the pointer where it rested,
    /// too lately for her to have seen it. `rested`: when its pointer last came to rest somewhere
    /// new before it went down; none where it never had.
    Pointer {
        made: At,
        control: Option<C>,
        between: bool,
        unseen: bool,
        rested: Option<At>,
    },
    /// A key heard since the click before, on the control that holds the keyboard. `between`: two
    /// different keys went down since the click before ran.
    Key { key: Key<C>, between: bool },
    /// No input of a hand: an invoke.
    Invoke,
}

impl<C> Paired<C> {
    /// The press this pairing makes of a click that ran at `ran`, given her double-press time and
    /// the grain of a key's instant.
    pub(crate) fn press(self, ran: At, double: u64, key_grain: u64) -> Press<C> {
        match self {
            Self::Pointer {
                made,
                control,
                between,
                ..
            } => Press {
                made,
                grain: 0,
                gesture: false,
                control,
                by: By::Hand,
                between,
            },
            Self::Key { key, between } => Press {
                made: key.made,
                grain: key_grain,
                gesture: false,
                control: Some(key.control),
                by: By::Hand,
                between,
            },
            Self::Invoke => invoked(ran, double),
        }
    }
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
    /// It went down on what she cannot have seen.
    unseen: bool,
    /// When its pointer last came to rest somewhere new before it went down.
    rested: Option<At>,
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
    /// The first key heard since the click before ran.
    first: Option<Code>,
    /// A key other than `first` was heard since the click before ran.
    mixed: bool,
}

impl<C> Default for Pairing<C> {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            next: 0,
            key: None,
            first: None,
            mixed: false,
        }
    }
}

impl<C: PartialEq + Clone> Pairing<C> {
    /// A pointer went down on `control`, on what she cannot have seen where `unseen` says so, having
    /// last come to rest somewhere new at `rested`.
    pub(crate) fn pressed(
        &mut self,
        pointer: u32,
        made: At,
        control: C,
        unseen: bool,
        rested: Option<At>,
    ) {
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
            unseen,
            rested,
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

    /// A key went down that is no held key's repeat.
    pub(crate) fn keyed(&mut self, key: Key<C>) {
        // Told by which keys went down, never by how many: behind a stall the keys of other
        // waiting presses are heard here too, and two Enters are one key however often it goes
        // down.
        self.mixed |= self.first.is_some_and(|first| first != key.code);
        self.first.get_or_insert(key.code);
        self.key = Some(key);
    }

    /// What a click that runs now is the press of, given the control that holds the keyboard.
    pub(crate) fn click(&mut self, holding: Option<&C>) -> Paired<C> {
        let key = self.key.take();
        let keyed = self.first.take().is_some();
        let mixed = std::mem::take(&mut self.mixed);
        // A press still down is no click's.
        let mut open = self
            .kept
            .iter_mut()
            .filter(|kept| kept.released && !kept.spent);
        let Some(oldest) = open.next() else {
            return match key {
                Some(key) if holding == Some(&key.control) => Paired::Key {
                    key,
                    between: mixed,
                },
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
            between: keyed,
            unseen: oldest.unseen,
            rested: oldest.rested,
        }
    }

    /// Whether a click now running is of a press that went down on what she cannot have seen: a
    /// press released whose last mark has not run.
    pub(crate) fn unseen_click(&self) -> bool {
        self.kept.iter().any(|kept| kept.released && kept.unseen)
    }

    /// The window has gone: everything heard is forgotten.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
        self.key = None;
        self.first = None;
        self.mixed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Asking, At, Before, Beside, By, Came, Code, Counts, Judged, Key, Look, Mark, Paired,
        Pairing, Press, Put, Shown, Shows, Sign, Since, Stopped, came_at_read, drawn_under,
        invoked, judged, rest_as_left, same_gesture, unseen,
    };

    const HERS: Came = Came {
        at: At(1_000),
        by: Put::Her,
    };
    const DRAWN: Came = Came {
        at: At(2_000),
        by: Put::News,
    };

    /// "Ask consent" as she read it under her resting pointer.
    fn asked() -> Look {
        Look {
            name: Some("Ask consent".to_owned()),
            words: vec!["Ask consent".to_owned()],
            signs: vec![Sign::Glyph("\u{E8FB}".to_owned()), Sign::Symbol(57_611)],
            enabled: true,
            shows: Some(Shows::Checked(Some(false))),
        }
    }

    /// Whether `now`, read where `asked` was read on the same control, came by the drawing.
    fn redrawn(now: &Look) -> bool {
        came_at_read(Some((&'a', &asked(), HERS)), (&'a', now), DRAWN) == DRAWN
    }

    #[test]
    fn a_control_read_again_as_she_read_it_keeps_its_coming() {
        assert!(!redrawn(&asked()));
    }

    #[test]
    fn a_control_whose_name_alone_a_drawing_changed_came_by_that_drawing() {
        assert!(redrawn(&Look {
            name: Some("Consent".to_owned()),
            ..asked()
        }));
    }

    #[test]
    fn a_control_whose_words_alone_a_drawing_changed_came_by_that_drawing() {
        assert!(redrawn(&Look {
            words: vec!["I consent".to_owned()],
            ..asked()
        }));
    }

    #[test]
    fn a_control_whose_sign_alone_a_drawing_changed_came_by_that_drawing() {
        assert!(redrawn(&Look {
            signs: vec![Sign::Glyph("\u{E8FB}".to_owned()), Sign::Symbol(57_612)],
            ..asked()
        }));
    }

    #[test]
    fn a_control_a_drawing_alone_made_unable_came_by_that_drawing() {
        assert!(redrawn(&Look {
            enabled: false,
            ..asked()
        }));
    }

    #[test]
    fn a_control_whose_shown_state_alone_a_drawing_changed_came_by_that_drawing() {
        assert!(redrawn(&Look {
            shows: Some(Shows::Checked(Some(true))),
            ..asked()
        }));
        assert!(redrawn(&Look {
            shows: Some(Shows::On(false)),
            ..asked()
        }));
    }

    #[test]
    fn another_control_at_the_rest_came_by_the_read() {
        assert_eq!(
            came_at_read(Some((&'a', &asked(), HERS)), (&'b', &asked()), DRAWN),
            DRAWN
        );
        assert_eq!(came_at_read(None, (&'a', &asked()), DRAWN), DRAWN);
    }

    #[test]
    fn a_rest_unread_with_nothing_drawn_since_is_read_as_her_move_left_it() {
        assert!(rest_as_left(Some(At(1_000)), false, None));
        assert!(
            rest_as_left(Some(At(1_000)), false, Some(At(900))),
            "a drawing that stood before she came to rest put nothing under her since"
        );
        assert!(rest_as_left(Some(At(1_000)), false, Some(At(1_000))));
    }

    #[test]
    fn a_rest_read_since_she_came_to_rest_is_not_read_again() {
        assert!(!rest_as_left(Some(At(1_000)), true, None));
    }

    #[test]
    fn a_rest_a_drawing_stood_on_unread_since_is_left_to_that_drawing() {
        assert!(!rest_as_left(Some(At(1_000)), false, Some(At(1_001))));
    }

    #[test]
    fn no_rest_is_no_read() {
        assert!(!rest_as_left(None, false, None));
    }

    #[test]
    fn a_stopped_press_released_on_its_control_is_its_click_once() {
        let mut stopped = Stopped::default();
        stopped.stopped(1, 'a');
        assert!(stopped.released(1, &'a'));
        assert!(
            !stopped.released(1, &'a'),
            "a release heard twice clicked twice"
        );
    }

    #[test]
    fn a_stopped_press_released_off_its_control_is_no_click() {
        let mut stopped = Stopped::default();
        stopped.stopped(1, 'a');
        assert!(!stopped.released(1, &'b'));
        assert!(
            !stopped.released(1, &'a'),
            "the press outlived its release off the control"
        );
    }

    #[test]
    fn a_stopped_press_ended_or_cancelled_is_no_click() {
        let mut stopped = Stopped::default();
        stopped.stopped(1, 'a');
        stopped.stopped(2, 'a');
        stopped.ended(1);
        assert!(!stopped.released(1, &'a'));
        assert!(
            stopped.released(2, &'a'),
            "another pointer's press was ended with it"
        );
    }

    #[test]
    fn a_pointer_down_again_is_down_on_what_it_went_down_on_last() {
        let mut stopped = Stopped::default();
        stopped.stopped(1, 'a');
        stopped.stopped(1, 'b');
        assert!(!stopped.released(1, &'a'));
        stopped.stopped(1, 'b');
        assert!(stopped.released(1, &'b'));
    }

    /// Nothing beside her last press: no news, and a program answered throughout.
    const QUIET: Beside = Beside {
        news: Counts::Always,
        drawn_before_news: false,
        answered: true,
        typed_into: false,
    };

    /// What comes of `press` by her last press alone, with nothing beside it.
    fn judge(counts: Counts, last: Option<&char>, press: &Press<char>) -> Judged {
        super::judge(counts, last, QUIET, press)
    }

    const SHOWN: At = At(1_000_000);
    const GRAIN: u64 = 16_000;

    fn press(made: u64, control: char) -> Press<char> {
        Press {
            made: At(made),
            grain: GRAIN,
            gesture: false,
            control: Some(control),
            by: By::Hand,
            between: false,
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
            Judged::Again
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
            Judged::Again
        );
        assert_eq!(
            judge(Counts::NotYet, Some(&'a'), &press(made, 'b')),
            Judged::Early
        );
    }

    #[test]
    fn one_gesture_is_no_press_whenever_it_was_made() {
        let again = Press {
            gesture: true,
            ..press(SHOWN.0 + 10 * GRAIN, 'a')
        };
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &again),
            Judged::SameGesture
        );
        assert_eq!(judge(Counts::Always, None, &again), Judged::SameGesture);
    }

    /// The person's double-press time, in microseconds.
    const DOUBLE: u64 = 500_000;

    /// A pointer's press, whose instant is the input's own to the microsecond.
    fn hand(made: u64, control: char) -> Press<char> {
        Press {
            grain: 0,
            ..press(made, control)
        }
    }

    /// What a press is judged against once `presses` were judged in turn.
    fn after(presses: &[Press<char>]) -> Option<Before<char>> {
        presses.iter().fold(None, judged)
    }

    #[test]
    fn a_press_of_one_control_within_the_double_press_time_is_one_gesture_with_the_one_before() {
        let before = after(&[hand(1_000, 'a')]);
        assert!(same_gesture(
            before.as_ref(),
            &hand(1_000 + 100_000, 'a'),
            DOUBLE
        ));
        assert!(same_gesture(
            before.as_ref(),
            &hand(1_000 + DOUBLE, 'a'),
            DOUBLE
        ));
        assert!(!same_gesture(
            before.as_ref(),
            &hand(1_000 + DOUBLE + 1, 'a'),
            DOUBLE
        ));
        assert!(!same_gesture(None, &hand(1_000, 'a'), DOUBLE));
    }

    #[test]
    fn a_press_of_another_control_within_the_time_is_no_gesture_with_the_one_before() {
        let before = after(&[hand(1_000, 'a')]);
        assert!(!same_gesture(
            before.as_ref(),
            &hand(1_000 + 100_000, 'b'),
            DOUBLE
        ));
    }

    #[test]
    fn a_press_of_one_control_within_the_time_after_another_key_is_no_gesture() {
        let before = after(&[hand(1_000, 'a')]);
        let after_key = Press {
            between: true,
            ..key_press(101_000, 'a')
        };
        assert!(!same_gesture(before.as_ref(), &after_key, DOUBLE));
        assert!(same_gesture(
            before.as_ref(),
            &key_press(101_000, 'a'),
            DOUBLE
        ));
    }

    #[test]
    fn of_a_quick_run_on_one_control_each_is_judged_against_the_press_just_before_it() {
        let run = [hand(0, 'a'), hand(300_000, 'a')];
        let third = hand(600_000, 'a');
        assert!(same_gesture(after(&run).as_ref(), &third, DOUBLE));
        assert!(!same_gesture(after(&run[..1]).as_ref(), &third, DOUBLE));
    }

    /// A key's press, whose instant is a message's, coarser by its grain.
    fn key_press(made: u64, control: char) -> Press<char> {
        Press {
            grain: GRAIN,
            ..press(made, control)
        }
    }

    #[test]
    fn a_key_after_a_pointer_on_one_control_within_the_time_is_one_gesture() {
        let before = after(&[hand(1_000, 'a')]);
        assert!(same_gesture(
            before.as_ref(),
            &key_press(201_000, 'a'),
            DOUBLE
        ));
    }

    #[test]
    fn a_key_past_the_time_by_less_than_its_grain_is_one_gesture() {
        let before = after(&[hand(1_000, 'a')]);
        let made = 1_000 + DOUBLE + GRAIN;
        assert!(same_gesture(before.as_ref(), &key_press(made, 'a'), DOUBLE));
        assert!(!same_gesture(
            before.as_ref(),
            &key_press(made + 1, 'a'),
            DOUBLE
        ));
    }

    #[test]
    fn an_invoke_is_never_one_gesture_and_the_hands_press_after_it_is_judged_against_the_one_before()
     {
        let before = after(&[hand(1_000, 'a')]);
        let on = Press {
            control: Some('a'),
            ..invoke(101_000)
        };
        assert!(!same_gesture(before.as_ref(), &on, DOUBLE));
        let before = after(&[hand(1_000, 'a'), on]);
        assert!(same_gesture(before.as_ref(), &hand(201_000, 'a'), DOUBLE));
    }

    #[test]
    fn a_press_whose_control_is_not_known_is_no_gesture_and_none_is_judged_against_it() {
        let unknown = Press {
            control: None,
            ..hand(101_000, 'a')
        };
        let before = after(&[hand(1_000, 'a')]);
        assert!(!same_gesture(before.as_ref(), &unknown, DOUBLE));
        let before = after(&[hand(1_000, 'a'), unknown]);
        assert_eq!(before, None);
        assert!(!same_gesture(before.as_ref(), &hand(201_000, 'a'), DOUBLE));
    }

    const ENTER: Code = Code(13);
    const SPACE: Code = Code(32);
    const DIGIT: Code = Code(52);

    fn key(made: u64, control: char) -> Key<char> {
        typed(made, control, ENTER)
    }

    fn typed(made: u64, control: char, code: Code) -> Key<char> {
        Key {
            made: At(made),
            control,
            code,
        }
    }

    fn pointer(made: u64, control: Option<char>) -> Paired<char> {
        Paired::Pointer {
            made: At(made),
            control,
            between: false,
            unseen: false,
            rested: None,
        }
    }

    /// A press on `control` by `pointer`, released.
    fn released(pairing: &mut Pairing<char>, pointer: u32, made: u64, control: char) -> Mark {
        pairing.pressed(pointer, At(made), control, false, None);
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
        pairing.pressed(1, At(10), 'a', false, None);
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
        pairing.keyed(key(20, 'a'));
        assert_eq!(
            pairing.click(Some(&'a')),
            Paired::Key {
                key: key(20, 'a'),
                between: false
            }
        );
    }

    #[test]
    fn a_press_down_on_what_she_cannot_have_seen_is_said_so_at_its_click_until_its_mark_runs() {
        let mut pairing = Pairing::default();
        pairing.pressed(1, At(10), 'a', true, Some(At(4)));
        assert!(
            !pairing.unseen_click(),
            "a press still down was taken as a click's"
        );
        let mark = pairing.ended(1).expect("the press is kept");
        assert!(
            pairing.unseen_click(),
            "the click of an unseen press was not told so"
        );
        let Paired::Pointer { unseen, rested, .. } = pairing.click(None) else {
            panic!("a pointer's press paired as no pointer's");
        };
        assert!(unseen, "the click lost what its going down judged");
        assert_eq!(
            rested,
            Some(At(4)),
            "the click lost where its pointer rested before it went down"
        );
        pairing.marked(mark);
        assert!(
            !pairing.unseen_click(),
            "a later click was taken as the unseen press's"
        );
    }

    #[test]
    fn a_pointer_heard_going_down_again_is_kept_once() {
        let mut pairing = Pairing::default();
        pairing.pressed(1, At(10), 'a', false, None);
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
        pairing.keyed(key(20, 'a'));
        assert_eq!(pairing.click(Some(&'b')), Paired::Invoke);
    }

    #[test]
    fn a_key_heard_before_the_click_before_is_no_clicks_press() {
        let mut pairing = Pairing::default();
        pairing.keyed(key(20, 'a'));
        let _ = pairing.click(Some(&'a'));
        assert_eq!(pairing.click(Some(&'a')), Paired::Invoke);
    }

    #[test]
    fn a_click_with_no_input_is_an_invoke() {
        assert_eq!(Pairing::<char>::default().click(Some(&'a')), Paired::Invoke);
    }

    /// Whether the click a pairing gives says that her hand did something since the click before.
    fn between(paired: &Paired<char>) -> Option<bool> {
        match paired {
            Paired::Pointer { between, .. } | Paired::Key { between, .. } => Some(*between),
            Paired::Invoke => None,
        }
    }

    #[test]
    fn a_keys_click_after_one_key_or_the_same_key_twice_has_nothing_between() {
        let mut pairing = Pairing::default();
        pairing.keyed(key(10, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
        pairing.keyed(key(20, 'a'));
        pairing.keyed(key(30, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
    }

    #[test]
    fn a_keys_click_after_two_different_keys_has_something_between() {
        let mut pairing = Pairing::default();
        pairing.keyed(typed(10, 'a', DIGIT));
        pairing.keyed(key(20, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(true));
        // The other key may come after the click's own.
        pairing.keyed(key(30, 'a'));
        pairing.keyed(typed(40, 'a', SPACE));
        pairing.keyed(key(50, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(true));
    }

    #[test]
    fn a_pointers_click_after_any_key_has_something_between_and_after_none_has_not() {
        let mut pairing = Pairing::default();
        pairing.keyed(key(10, 'a'));
        released(&mut pairing, 1, 20, 'a');
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(true));
        released(&mut pairing, 1, 30, 'a');
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
    }

    #[test]
    fn a_click_forgets_what_was_heard_before_it_on_every_path() {
        let mut pairing = Pairing::default();
        // A key's click.
        pairing.keyed(typed(10, 'a', DIGIT));
        pairing.keyed(key(20, 'a'));
        let _ = pairing.click(Some(&'a'));
        pairing.keyed(key(30, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
        // A pointer's click.
        pairing.keyed(typed(40, 'a', DIGIT));
        released(&mut pairing, 1, 50, 'a');
        let _ = pairing.click(Some(&'a'));
        released(&mut pairing, 1, 60, 'a');
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
        // An invoke: the keys fell where the keyboard no longer is.
        pairing.keyed(typed(70, 'b', DIGIT));
        pairing.keyed(key(80, 'b'));
        assert_eq!(pairing.click(Some(&'a')), Paired::Invoke);
        pairing.keyed(key(90, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
    }

    #[test]
    fn a_window_gone_forgets_the_keys_heard() {
        let mut pairing = Pairing::default();
        pairing.keyed(typed(10, 'a', DIGIT));
        pairing.forget();
        pairing.keyed(key(20, 'a'));
        assert_eq!(between(&pairing.click(Some(&'a'))), Some(false));
    }

    /// One input of her hand on control `a`, each click run before the next input is heard, as a
    /// desk with nothing busy hears them.
    #[derive(Clone, Copy)]
    enum Input {
        /// A key that raises the field's click.
        Enter,
        /// A key that types into the field and raises no click.
        Digit,
        /// A pointer's press and release, which raises its click.
        Pointer,
    }

    /// Whether each click of `run`, given as the microseconds before each input, is the same
    /// gesture as the press before it, through the pairing, the press it makes and rule 1.
    fn gestures(run: &[(u64, Input)]) -> Vec<bool> {
        let (mut pairing, mut before, mut at, mut clicks) =
            (Pairing::default(), None, 0, Vec::new());
        for (gap, input) in run {
            at += gap;
            let paired = match input {
                Input::Digit => {
                    pairing.keyed(typed(at, 'a', DIGIT));
                    continue;
                }
                Input::Enter => {
                    pairing.keyed(key(at, 'a'));
                    pairing.click(Some(&'a'))
                }
                Input::Pointer => {
                    let mark = released(&mut pairing, 1, at, 'a');
                    let paired = pairing.click(Some(&'a'));
                    pairing.marked(mark);
                    paired
                }
            };
            let press = paired.press(At(at), DOUBLE, GRAIN);
            clicks.push(same_gesture(before.as_ref(), &press, DOUBLE));
            before = judged(before, &press);
        }
        clicks
    }

    /// A code of thirteen digits and Enter, the first digit `after` the input before and each key
    /// `apart`.
    fn code(after: u64, apart: u64) -> Vec<(u64, Input)> {
        let mut run = vec![(after, Input::Digit)];
        run.extend(std::iter::repeat_n((apart, Input::Digit), 12));
        run.push((apart, Input::Enter));
        run
    }

    #[test]
    fn a_second_code_entered_into_one_field_is_a_press_of_its_own_at_every_pace() {
        // The kept script's pace; a scan with nothing busy; a scanner that sends two codes at once.
        for (after, apart) in [(400_000, 5_000), (100_000, 5_000), (1_000, 1_000)] {
            let mut run = vec![(1_000_000, Input::Enter)];
            run.extend(code(after, apart));
            let apart_by: u64 = run.iter().skip(1).map(|(gap, _)| gap).sum();
            assert!(
                apart_by <= DOUBLE + 2 * GRAIN,
                "inside her time: {after} {apart}"
            );
            assert_eq!(gestures(&run), [false, false], "{after} {apart}");
        }
    }

    #[test]
    fn a_quick_run_of_one_controls_presses_with_nothing_between_is_one_press() {
        for input in [Input::Enter, Input::Pointer] {
            let run = [(200_000, input); 5];
            assert_eq!(gestures(&run), [false, true, true, true, true]);
        }
        // A scanner that ends a code with two Enters.
        let mut run = code(1_000_000, 5_000);
        run.push((5_000, Input::Enter));
        assert_eq!(gestures(&run), [false, true]);
    }

    fn invoke(ran: u64) -> Press<char> {
        invoked(At(ran), DOUBLE)
    }

    #[test]
    fn an_invoke_that_ran_within_her_double_press_time_after_the_showing_is_early() {
        let counts = Shown::Awaiting(ASKING).frame().drawn(SHOWN).counts();
        let ran = SHOWN.0 + DOUBLE - 1;
        assert_eq!(judge(counts, Some(&'a'), &invoke(ran)), Judged::Early);
    }

    #[test]
    fn an_invoke_later_than_her_double_press_time_after_the_showing_is_taken_and_at_it_early() {
        let counts = Shown::Awaiting(ASKING).frame().drawn(SHOWN).counts();
        // At the instant itself the comparison errs to early, as a hand's does with no grain.
        let at = SHOWN.0 + DOUBLE;
        assert_eq!(judge(counts, Some(&'a'), &invoke(at)), Judged::Early);
        assert_eq!(judge(counts, Some(&'a'), &invoke(at + 1)), Judged::Taken);
        assert_eq!(
            judge(counts, Some(&'a'), &invoke(at + SECOND)),
            Judged::Taken
        );
    }

    #[test]
    fn an_invoke_while_the_showing_has_not_come_is_early() {
        let counts = Shown::Awaiting(ASKING).frame().counts();
        let ran = SHOWN.0 + DOUBLE + SECOND;
        assert_eq!(judge(counts, Some(&'a'), &invoke(ran)), Judged::Early);
    }

    #[test]
    fn an_invoke_where_no_press_was_taken_is_taken() {
        assert_eq!(judge(Counts::Always, None, &invoke(SHOWN.0)), Judged::Taken);
        assert_eq!(judge(Counts::Always, None, &invoke(1)), Judged::Taken);
    }

    #[test]
    fn an_early_invoke_is_told_and_never_the_same_press() {
        assert_eq!(
            judge(Counts::From(SHOWN), Some(&'a'), &invoke(SHOWN.0 + 1)),
            Judged::Early
        );
        assert_eq!(
            judge(Counts::NotYet, Some(&'a'), &invoke(SHOWN.0)),
            Judged::Early
        );
    }

    #[test]
    fn a_hands_press_past_the_grain_after_the_showing_is_taken_within_her_double_press_time() {
        let counts = Shown::Awaiting(ASKING).frame().drawn(SHOWN).counts();
        let made = SHOWN.0 + GRAIN + 1;
        assert_eq!(judge(counts, Some(&'a'), &press(made, 'a')), Judged::Taken);
        assert_eq!(judge(counts, Some(&'a'), &press(made, 'b')), Judged::Taken);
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
        assert_eq!(judge(counts, Some(&'a'), &second), Judged::Again);
    }

    /// What stands beside her last press while the program says it is not answered.
    const UNANSWERED: Beside = Beside {
        answered: false,
        ..QUIET
    };

    #[test]
    fn a_press_taken_whose_step_leaves_the_program_unanswered_counts_none_after_it() {
        let counts = Shown::Unanswered.counts();
        assert_eq!(counts, Counts::NotYet);
        let made = SHOWN.0 + 10 * SECOND;
        let judging = |control| super::judge(counts, Some(&'a'), UNANSWERED, &press(made, control));
        assert_eq!(judging('b'), Judged::Early);
        assert_eq!(judging('a'), Judged::Again);
    }

    #[test]
    fn the_frame_is_asked_for_at_the_first_step_that_leaves_the_program_answered() {
        let awaiting = Shown::Unanswered.answered(ASKING);
        assert_eq!(awaiting, Shown::Awaiting(ASKING));
        // A later step that leaves it answered asks no other frame.
        assert_eq!(awaiting.answered(Asking(ASKING.0 + 1)), awaiting);
        let framed = awaiting.frame();
        assert_eq!(framed.answered(Asking(ASKING.0 + 1)), framed);
        let showing = framed.drawn(SHOWN);
        assert_eq!(showing.answered(Asking(ASKING.0 + 1)), showing);
        // Where no press was taken, nothing waits on an answer.
        assert_eq!(Shown::Unwatched.answered(ASKING), Shown::Unwatched);
    }

    #[test]
    fn once_answered_a_press_at_the_frames_instant_or_before_is_early_and_one_after_it_is_taken() {
        let counts = Shown::Unanswered
            .answered(ASKING)
            .frame()
            .drawn(SHOWN)
            .counts();
        assert_eq!(counts, Counts::From(SHOWN));
        let at = |made| Press {
            grain: 0,
            ..press(made, 'b')
        };
        assert_eq!(judge(counts, Some(&'a'), &at(SHOWN.0 - 1)), Judged::Early);
        assert_eq!(judge(counts, Some(&'a'), &at(SHOWN.0)), Judged::Early);
        assert_eq!(judge(counts, Some(&'a'), &at(SHOWN.0 + 1)), Judged::Taken);
    }

    #[test]
    fn a_frame_or_a_mark_while_the_program_is_unanswered_changes_nothing() {
        let unanswered = Shown::Unanswered;
        assert_eq!(unanswered.frame(), unanswered);
        assert_eq!(unanswered.drawn(SHOWN), unanswered);
        assert_eq!(unanswered.marked(ASKING, SHOWN), unanswered);
    }

    /// The instant the drawing that followed the last news was shown.
    const NEWS: At = At(SHOWN.0 + 10 * SECOND);

    /// What stands beside her last press once the news's drawing was shown at [`NEWS`].
    const NEWS_SHOWN: Beside = Beside {
        news: Counts::From(NEWS),
        ..QUIET
    };

    #[test]
    fn a_press_made_at_or_before_the_news_was_shown_is_early_on_any_control_and_after_it_taken() {
        let at = |made, control| Press {
            grain: 0,
            ..press(made, control)
        };
        let counts = Counts::From(SHOWN);
        let judging =
            |made, control| super::judge(counts, Some(&'a'), NEWS_SHOWN, &at(made, control));
        assert_eq!(judging(NEWS.0 - 1, 'b'), Judged::Early);
        assert_eq!(judging(NEWS.0, 'b'), Judged::Early);
        assert_eq!(judging(NEWS.0, 'a'), Judged::Early);
        assert_eq!(judging(NEWS.0 + 1, 'b'), Judged::Taken);
        assert_eq!(judging(NEWS.0 + 1, 'a'), Judged::Taken);
    }

    #[test]
    fn while_the_news_is_not_yet_shown_every_press_is_early() {
        let beside = Beside {
            news: Shown::Awaiting(ASKING).frame().counts(),
            ..QUIET
        };
        let made = NEWS.0 + 10 * SECOND;
        for control in ['a', 'b'] {
            assert_eq!(
                super::judge(
                    Counts::From(SHOWN),
                    Some(&'a'),
                    beside,
                    &press(made, control)
                ),
                Judged::Early
            );
        }
    }

    #[test]
    fn a_press_whose_callback_was_drawn_before_the_news_is_early_whatever_its_instant() {
        let beside = Beside {
            drawn_before_news: true,
            ..NEWS_SHOWN
        };
        let made = NEWS.0 + 10 * SECOND;
        for control in ['a', 'b'] {
            assert_eq!(
                super::judge(
                    Counts::From(SHOWN),
                    Some(&'a'),
                    beside,
                    &press(made, control)
                ),
                Judged::Early
            );
        }
    }

    /// What stands beside a key's press on the field her own step brought the keyboard to, once
    /// she has typed into it.
    const TYPED_INTO: Beside = Beside {
        typed_into: true,
        ..QUIET
    };

    #[test]
    fn a_key_after_her_typing_into_the_field_her_step_brought_her_to_is_taken_inside_the_grain() {
        for made in [SHOWN.0 - 1, SHOWN.0, SHOWN.0 + GRAIN] {
            for control in ['a', 'b'] {
                assert_eq!(
                    super::judge(
                        Counts::From(SHOWN),
                        Some(&'a'),
                        TYPED_INTO,
                        &press(made, control)
                    ),
                    Judged::Taken,
                    "made at {made} on {control}"
                );
            }
        }
        assert_eq!(
            super::judge(Counts::NotYet, Some(&'a'), TYPED_INTO, &press(SHOWN.0, 'b')),
            Judged::Taken
        );
    }

    #[test]
    fn her_typing_never_excuses_the_news_the_programs_word_or_a_callback_older_than_the_news() {
        let made = NEWS.0 + GRAIN;
        let counts = Counts::From(SHOWN);
        for beside in [
            Beside {
                typed_into: true,
                ..NEWS_SHOWN
            },
            Beside {
                answered: false,
                ..TYPED_INTO
            },
            Beside {
                drawn_before_news: true,
                ..TYPED_INTO
            },
        ] {
            assert_eq!(
                super::judge(counts, Some(&'a'), beside, &press(made, 'b')),
                Judged::Early,
                "{beside:?}"
            );
        }
    }

    #[test]
    fn a_press_early_by_her_last_press_and_by_the_news_on_the_control_pressed_last_is_made_again() {
        let beside = Beside {
            news: Counts::NotYet,
            ..QUIET
        };
        let made = NEWS.0;
        assert_eq!(
            super::judge(Counts::NotYet, Some(&'a'), beside, &press(made, 'a')),
            Judged::Again
        );
        assert_eq!(
            super::judge(Counts::NotYet, Some(&'a'), beside, &press(made, 'b')),
            Judged::Early
        );
    }

    #[test]
    fn an_invoke_that_ran_within_her_double_press_time_after_the_news_was_shown_is_early() {
        let counts = Counts::From(SHOWN);
        let judging = |ran| super::judge(counts, Some(&'a'), NEWS_SHOWN, &invoke(ran));
        assert_eq!(judging(NEWS.0 + DOUBLE - 1), Judged::Early);
        assert_eq!(judging(NEWS.0 + DOUBLE + 1), Judged::Taken);
    }

    #[test]
    fn a_press_while_the_program_is_unanswered_for_no_press_of_hers_is_early_on_any_control() {
        let made = SHOWN.0 + 10 * SECOND;
        for control in ['a', 'b'] {
            assert_eq!(
                super::judge(
                    Counts::From(SHOWN),
                    Some(&'a'),
                    UNANSWERED,
                    &press(made, control)
                ),
                Judged::Early
            );
        }
    }

    fn came(at: u64, by: Put) -> Came {
        Came { at: At(at), by }
    }

    const KEYS: Since = Since::Keys { typed: false };
    const TYPED: Since = Since::Keys { typed: true };
    const RESTED: Since = Since::Pointer { rested: true };
    const AIMED: Since = Since::Pointer { rested: false };

    #[test]
    fn a_second_enter_on_what_her_press_opened_is_no_press_until_her_time_has_passed() {
        // The form's press came under the keyboard 60 ms after her first Enter.
        let form = came(1_060_000, Put::Step);
        for gap in [180_000, 320_000] {
            assert!(
                unseen(form, At(1_000_000 + gap), GRAIN, DOUBLE, KEYS),
                "Enter {gap} us after the first took the form's act unseen"
            );
        }
        assert!(
            !unseen(form, At(1_600_000 + GRAIN + 1), GRAIN, DOUBLE, KEYS),
            "a press after her double-press time since the form came was refused"
        );
    }

    #[test]
    fn a_slow_opening_is_measured_from_when_the_form_came_and_not_from_her_press() {
        // The keyboard came 650 ms after her press; her Enter 50 ms after it came.
        let form = came(1_650_000, Put::Step);
        assert!(
            unseen(form, At(1_700_000), GRAIN, DOUBLE, KEYS),
            "Enter as the slow form came took its act"
        );
    }

    #[test]
    fn typing_into_what_her_press_opened_makes_it_hers_at_every_pace() {
        let field = came(1_000_000, Put::Step);
        for made in [1_005_000, 1_100_000, 1_400_000] {
            assert!(
                !unseen(field, At(made), GRAIN, DOUBLE, TYPED),
                "a figure typed and entered {made} us in was refused"
            );
        }
    }

    #[test]
    fn typing_does_not_make_what_news_brought_hers() {
        let question = came(1_000_000, Put::News);
        assert!(
            unseen(question, At(1_200_000), GRAIN, DOUBLE, TYPED),
            "the Enter that ended her line answered a question that news brought under her hands"
        );
        assert!(
            unseen(question, At(1_200_000), GRAIN, DOUBLE, AIMED),
            "a pointer's press on what news brought, half a second after it came, was taken"
        );
    }

    #[test]
    fn her_own_move_to_a_control_makes_a_press_on_it_hers_however_soon() {
        let moved_to = came(1_000_000, Put::Her);
        for since in [KEYS, RESTED] {
            assert!(!unseen(moved_to, At(1_000_001), GRAIN, DOUBLE, since));
        }
    }

    #[test]
    fn a_pointer_resting_where_her_press_opened_something_presses_nothing_and_one_aimed_does() {
        let under = came(1_000_000, Put::Step);
        assert!(
            unseen(under, At(1_180_000), 0, DOUBLE, RESTED),
            "the second press of a double click took what came to stand under it"
        );
        assert!(
            !unseen(under, At(1_180_000), 0, DOUBLE, AIMED),
            "a press she aimed at what she opened was refused"
        );
    }

    #[test]
    fn a_pause_of_her_double_press_time_ends_it_for_news_as_well() {
        let question = came(1_000_000, Put::News);
        assert!(!unseen(
            question,
            At(1_500_001 + GRAIN),
            GRAIN,
            DOUBLE,
            KEYS
        ));
        assert!(!unseen(question, At(1_500_001), 0, DOUBLE, RESTED));
    }

    #[test]
    fn a_pointer_s_press_on_what_a_drawing_made_or_moved_under_it_is_unseen_until_her_time_passed()
    {
        let drawn = At(1_000_000);
        assert!(
            drawn_under(drawn, At(1_180_000), DOUBLE, None),
            "a double click's second press took what was drawn under it"
        );
        assert!(drawn_under(drawn, At(1_500_000), DOUBLE, None));
        assert!(
            !drawn_under(drawn, At(1_500_001), DOUBLE, None),
            "a press after her double-press time was refused"
        );
        // Made before the drawing and heard after it, behind a stall: aimed at what stood there
        // before.
        assert!(
            drawn_under(drawn, At(900_000), DOUBLE, None),
            "a press made before the drawing took what it drew"
        );
    }

    #[test]
    fn a_pointer_moved_after_a_drawing_put_a_control_under_it_was_aimed_and_its_press_is_hers() {
        let drawn = At(1_000_000);
        assert!(
            !drawn_under(drawn, At(1_300_000), DOUBLE, Some(At(1_100_000))),
            "a press she aimed after the drawing was handed to unseen"
        );
        assert!(
            drawn_under(drawn, At(1_300_000), DOUBLE, Some(At(1_000_000))),
            "a pointer resting where it rested when the drawing came was taken as aimed"
        );
        assert!(drawn_under(drawn, At(1_300_000), DOUBLE, Some(At(400_000))));
    }

    #[test]
    fn where_the_grain_leaves_it_in_doubt_the_press_is_too_soon() {
        let form = came(1_000_000, Put::Step);
        assert!(unseen(form, At(1_500_000 + GRAIN), GRAIN, DOUBLE, KEYS));
        assert!(!unseen(
            form,
            At(1_500_000 + GRAIN + 1),
            GRAIN,
            DOUBLE,
            KEYS
        ));
    }
}
