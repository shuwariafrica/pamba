//! Whether a press waits for what the person entered before it, judged from counts alone.
//!
//! Windows tells the program a field's text from its queue, after the change, so behind a stall a
//! press can reach the program before the text she typed ahead of it. For each field that has held
//! the keyboard the rule counts the changes of its text begun and the changes its tellings have
//! covered. A press is held while a field has begun more than it has covered, until that field's
//! tellings cover every change begun at the press, or the field leaves the window. No text is
//! compared: a field can read as it last told and still hold a change untold, as when a step
//! emptied it and the same code is scanned again. Presses keep the order made: one made while an
//! earlier one is held waits behind it, whatever is untold at its own instant.
//!
//! No bound in time ends a hold: a press stepped at a bound would take less than she typed. A press
//! held for [`LONG`] is told once, so that a hold which outlives its cause is found.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

/// How long a press is held before the program is told of it: ten times the longest wait measured
/// on a Windows desktop (200.4 ms).
pub(crate) const LONG: Duration = Duration::from_secs(2);

/// What the layer tells a program, through [`Told::Held`](crate::windows::Told::Held), once for each press
/// it has held for two seconds: the press waits for a field to tell the program the text the
/// person entered before it. The press stays held, and is stepped when that field tells.
///
/// No state a person reaches is known to make a field's telling wait this long, so a program
/// writes it where whoever looks after the computer reads: a hold that outlives its cause is
/// found there, not met as a window that takes no presses.
///
/// `Display` gives the line for a log: one sentence, which names nothing of this crate's, starts
/// in lower case and ends with no full stop, so that a program can set its own words before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    waited: Duration,
}

impl Held {
    /// How long the press had been held when the program was told, counted from the instant the
    /// layer took it.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use pamba_windows::old::ui::{Callback, TextBlock};
    /// use pamba_windows::old::{Told, Window};
    ///
    /// // The longest hold the program was told of.
    /// let longest = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
    /// let kept = std::rc::Rc::clone(&longest);
    /// let window = Window::new(TextBlock::new().text("Ready")).on_told(Callback::new(
    ///     move |told: Told| {
    ///         if let Told::Held(held) = told {
    ///             kept.set(kept.get().max(held.waited()));
    ///         }
    ///     },
    /// ));
    /// # drop(window);
    /// ```
    #[must_use]
    pub fn waited(&self) -> Duration {
        self.waited
    }
}

impl fmt::Display for Held {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a press has waited {:.1} s for a text field to tell the program what was entered \
             before it, and waits still",
            self.waited.as_secs_f64()
        )
    }
}

/// The changes of one field's text begun, and the changes its tellings have covered.
#[derive(Clone, Copy, Default)]
struct Counts {
    begun: u64,
    covered: u64,
}

/// The fields that have held the keyboard, each with its counts, and the presses held, in the
/// order made.
pub(crate) struct Hold<F, P> {
    fields: Vec<(F, Counts)>,
    held: VecDeque<Waiting<F, P>>,
}

/// A press held, with the count of changes begun at the press for each field it waits for, the
/// instant it was first held, and whether the program has been told it waits long.
struct Waiting<F, P> {
    press: P,
    needs: Vec<(F, u64)>,
    since: Duration,
    said: bool,
}

impl<F, P> Default for Hold<F, P> {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            held: VecDeque::new(),
        }
    }
}

impl<F: PartialEq + Clone, P> Hold<F, P> {
    /// `field` holds the keyboard. The first time, nothing of it is untold, since the program drew
    /// it; a field heard before keeps its counts.
    pub(crate) fn heard(&mut self, field: F) {
        if !self.fields.iter().any(|(heard, _)| *heard == field) {
            self.fields.push((field, Counts::default()));
        }
    }

    /// A change of `field`'s text has begun, by her hand or by the program's drawing alike. A field
    /// not heard counts nothing.
    pub(crate) fn changed(&mut self, field: &F) {
        if let Some((_, counts)) = self.fields.iter_mut().find(|(heard, _)| heard == field) {
            counts.begun += 1;
        }
    }

    /// How many changes of `field`'s text have begun: what a telling that reads the field now
    /// covers.
    pub(crate) fn changes(&self, field: &F) -> u64 {
        self.fields
            .iter()
            .find(|(heard, _)| heard == field)
            .map_or(0, |(_, counts)| counts.begun)
    }

    /// How many changes of `field`'s text have begun, where its tellings have not covered them all.
    pub(crate) fn untold(&self, field: &F) -> Option<u64> {
        self.fields
            .iter()
            .find(|(heard, counts)| heard == field && counts.begun > counts.covered)
            .map(|(_, counts)| counts.begun)
    }

    /// A press is taken at `at`. Gives the press back where it is sent now: no field has a change
    /// begun that its tellings have not covered, and no earlier press is held.
    #[must_use = "a press given back is sent now, and is lost where it is dropped"]
    pub(crate) fn pressed(&mut self, press: P, at: Duration) -> Option<P> {
        let needs: Vec<(F, u64)> = self
            .fields
            .iter()
            .filter(|(_, counts)| counts.begun > counts.covered)
            .map(|(field, counts)| (field.clone(), counts.begun))
            .collect();
        if needs.is_empty() && self.held.is_empty() {
            return Some(press);
        }
        self.held.push_back(Waiting {
            press,
            needs,
            since: at,
            said: false,
        });
        None
    }

    /// The instant at which the next held press not yet told of will have waited [`LONG`], if
    /// one is held.
    pub(crate) fn long_at(&self) -> Option<Duration> {
        self.held
            .iter()
            .find(|held| !held.said)
            .map(|held| held.since + LONG)
    }

    /// At `now`: each press held for [`LONG`] or more, once for each press. The presses stay held.
    #[must_use = "each press given is told to the program once, and is lost where it is not walked"]
    pub(crate) fn waited(&mut self, now: Duration) -> impl Iterator<Item = Held> + use<'_, F, P> {
        self.held
            .iter_mut()
            .filter(move |held| !held.said && now.saturating_sub(held.since) >= LONG)
            .map(move |held| {
                held.said = true;
                Held {
                    waited: now.saturating_sub(held.since),
                }
            })
    }

    /// `field` has told the program its text as it stood after `covers` changes begun: a press
    /// that waits for no more of `field` than that waits for it no longer. Gives the presses now
    /// sent, in the order made.
    #[must_use = "the presses given are sent now, and are lost where they are not walked"]
    pub(crate) fn told<'h>(
        &'h mut self,
        field: &F,
        covers: u64,
    ) -> impl Iterator<Item = P> + use<'h, F, P> {
        if let Some((_, counts)) = self.fields.iter_mut().find(|(heard, _)| heard == field) {
            counts.covered = counts.covered.max(covers);
            let covered = counts.covered;
            for held in &mut self.held {
                held.needs
                    .retain(|(waits, need)| waits != field || *need > covered);
            }
        }
        self.free()
    }

    /// `field` has left the window: nothing waits for it, and it is heard no more. Gives the
    /// presses now sent, in the order made.
    #[must_use = "the presses given are sent now, and are lost where they are not walked"]
    pub(crate) fn left<'h>(&'h mut self, field: &F) -> impl Iterator<Item = P> + use<'h, F, P> {
        self.fields.retain(|(heard, _)| heard != field);
        for held in &mut self.held {
            held.needs.retain(|(waits, _)| waits != field);
        }
        self.free()
    }

    /// The presses at the front that wait for nothing.
    fn free(&mut self) -> impl Iterator<Item = P> + use<'_, F, P> {
        let ready = self
            .held
            .iter()
            .take_while(|held| held.needs.is_empty())
            .count();
        self.held.drain(..ready).map(|held| held.press)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::time::Duration;

    use super::{Held, Hold, LONG};

    /// Any instant on the layer's clock: the rule reads only how far two stand apart.
    const START: Duration = Duration::from_secs(7);

    fn after(millis: u64) -> Duration {
        START + Duration::from_millis(millis)
    }

    /// Two fields that have held the keyboard.
    fn hold() -> Hold<&'static str, &'static str> {
        let mut hold = Hold::default();
        hold.heard("code");
        hold.heard("amount");
        hold
    }

    /// She types `keys` characters into `field`.
    fn typed(hold: &mut Hold<&'static str, &'static str>, field: &'static str, keys: u64) {
        for _ in 0..keys {
            hold.changed(&field);
        }
    }

    fn told(
        hold: &mut Hold<&'static str, &'static str>,
        field: &'static str,
        covers: u64,
    ) -> Vec<&'static str> {
        hold.told(&field, covers).collect()
    }

    #[test]
    fn a_press_with_nothing_untold_is_sent_at_once() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(told(&mut hold, "code", 13), Vec::<&str>::new());
        assert_eq!(hold.pressed("enter", START), Some("enter"));
    }

    #[test]
    fn a_press_with_one_field_changed_is_held_and_sent_when_that_field_tells() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(hold.pressed("enter", START), None);
        assert_eq!(
            told(&mut hold, "amount", 0),
            Vec::<&str>::new(),
            "another field's telling sent the press"
        );
        assert_eq!(told(&mut hold, "code", 13), ["enter"]);
    }

    #[test]
    fn a_press_with_two_fields_untold_is_sent_only_when_both_have_told_in_either_order() {
        for [first, second] in [["code", "amount"], ["amount", "code"]] {
            let mut hold = hold();
            typed(&mut hold, "code", 4);
            typed(&mut hold, "amount", 4);
            assert_eq!(hold.pressed("take", START), None);
            assert_eq!(
                told(&mut hold, first, 4),
                Vec::<&str>::new(),
                "sent when {first} alone had told"
            );
            assert_eq!(
                told(&mut hold, second, 4),
                ["take"],
                "{first}, then {second}"
            );
        }
    }

    #[test]
    fn two_presses_held_are_sent_in_the_order_made_and_one_with_nothing_untold_goes_behind_a_held_one()
     {
        let mut hold = hold();
        typed(&mut hold, "code", 4);
        assert_eq!(hold.pressed("first", START), None);
        typed(&mut hold, "amount", 1);
        assert_eq!(hold.pressed("second", START), None);
        assert_eq!(
            hold.pressed("third", START),
            None,
            "a press passed one held before it"
        );
        assert_eq!(
            told(&mut hold, "amount", 1),
            Vec::<&str>::new(),
            "a later press was sent while the first still waited for the code"
        );
        assert_eq!(told(&mut hold, "code", 4), ["first", "second", "third"]);
    }

    #[test]
    fn a_press_whose_own_field_has_told_waits_its_turn_behind_one_still_held() {
        let mut hold = hold();
        typed(&mut hold, "code", 4);
        assert_eq!(hold.pressed("first", START), None);
        typed(&mut hold, "amount", 3);
        assert_eq!(hold.pressed("second", START), None);
        assert_eq!(
            told(&mut hold, "amount", 3),
            Vec::<&str>::new(),
            "the second was sent while the first still waited for the code"
        );
        assert_eq!(told(&mut hold, "code", 4), ["first", "second"]);
    }

    #[test]
    fn a_field_that_leaves_the_window_ends_the_wait_for_it() {
        let mut hold = hold();
        typed(&mut hold, "code", 4);
        assert_eq!(hold.pressed("enter", START), None);
        assert_eq!(hold.left(&"code").collect::<Vec<_>>(), ["enter"]);
        hold.changed(&"code");
        assert_eq!(
            hold.pressed("again", START),
            Some("again"),
            "a field that left the window held a press"
        );
    }

    #[test]
    fn a_telling_that_covers_less_than_she_had_entered_at_the_press_ends_nothing() {
        let mut hold = hold();
        // Windows raised a telling that read the field after four characters, and its mark has
        // not run when she types the rest and presses.
        typed(&mut hold, "code", 13);
        assert_eq!(hold.pressed("enter", START), None);
        assert_eq!(
            told(&mut hold, "code", 4),
            Vec::<&str>::new(),
            "sent with the program told four characters of thirteen"
        );
        assert_eq!(told(&mut hold, "code", 13), ["enter"]);
    }

    /// What the hold does not give: two codes scanned behind one stall reach the program as one
    /// entry, since the telling that ends the hold carries both.
    #[test]
    fn a_telling_that_covers_later_changes_than_the_press_saw_still_ends_the_hold() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(hold.pressed("enter", START), None);
        typed(&mut hold, "code", 13);
        assert_eq!(told(&mut hold, "code", 26), ["enter"]);
    }

    #[test]
    fn what_she_enters_after_the_press_does_not_lengthen_its_wait() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(hold.pressed("enter", START), None);
        typed(&mut hold, "code", 1);
        assert_eq!(
            told(&mut hold, "code", 13),
            ["enter"],
            "a character typed after the press held it"
        );
        assert_eq!(
            hold.pressed("next", START),
            None,
            "the character typed after the first press was taken as told"
        );
    }

    #[test]
    fn a_text_typed_again_after_the_program_emptied_the_field_is_untold() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(told(&mut hold, "code", 13), Vec::<&str>::new());
        // The step empties the field, one change, and she scans the same code again: the field
        // reads as it last told, with fourteen changes untold.
        hold.changed(&"code");
        typed(&mut hold, "code", 13);
        assert_eq!(
            hold.pressed("enter", START),
            None,
            "sent with the second scan untold"
        );
        assert_eq!(told(&mut hold, "code", 27), ["enter"]);
    }

    #[test]
    fn a_press_held_for_two_seconds_is_told_once_and_stays_held() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(hold.pressed("enter", START), None);
        assert_eq!(hold.long_at(), Some(START + LONG));
        assert_eq!(
            hold.waited(after(1_999)).count(),
            0,
            "told before two seconds"
        );
        assert_eq!(
            hold.waited(after(2_250))
                .map(|held| held.waited())
                .collect::<Vec<_>>(),
            [Duration::from_millis(2_250)]
        );
        assert_eq!(
            hold.waited(after(9_000)).count(),
            0,
            "a press was told of twice"
        );
        assert_eq!(hold.long_at(), None);
        assert_eq!(
            told(&mut hold, "amount", 0),
            Vec::<&str>::new(),
            "a press told of waited no more for the code"
        );
        assert_eq!(told(&mut hold, "code", 13), ["enter"]);
    }

    #[test]
    fn a_hold_that_ends_sooner_than_two_seconds_is_told_nothing() {
        let mut hold = hold();
        typed(&mut hold, "code", 13);
        assert_eq!(hold.pressed("enter", START), None);
        assert_eq!(
            hold.waited(after(1_900)).count(),
            0,
            "a press was told of before it had waited two seconds"
        );
        assert_eq!(told(&mut hold, "code", 13), ["enter"]);
        assert_eq!(hold.long_at(), None);
        assert_eq!(
            hold.waited(after(9_000)).count(),
            0,
            "a hold that had ended was told of"
        );
    }

    #[test]
    fn a_press_held_is_told_in_one_sentence_with_how_long_it_has_waited() {
        let held = Held {
            waited: Duration::from_millis(2_049),
        };
        assert_eq!(
            held.to_string(),
            "a press has waited 2.0 s for a text field to tell the program what was entered before \
             it, and waits still"
        );
    }

    #[test]
    fn over_every_order_of_three_events_no_press_is_dropped_sent_twice_or_sent_out_of_order() {
        #[derive(Clone, Copy, Debug)]
        enum Event {
            PressUntold,
            PressTold,
            TellCode,
            TellAmount,
            LeaveCode,
        }
        let events = [
            Event::PressUntold,
            Event::PressTold,
            Event::TellCode,
            Event::TellAmount,
            Event::LeaveCode,
        ];
        let mut walked = 0;
        for a in events {
            for b in events {
                for c in events {
                    let mut hold = hold();
                    let (mut made, mut sent) = (Vec::new(), Vec::new());
                    for (event, name) in [a, b, c].into_iter().zip(["one", "two", "three"]) {
                        match event {
                            Event::PressUntold => {
                                made.push(name);
                                hold.changed(&"code");
                                hold.changed(&"amount");
                                sent.extend(hold.pressed(name, START));
                            }
                            Event::PressTold => {
                                made.push(name);
                                sent.extend(hold.pressed(name, START));
                            }
                            Event::TellCode => {
                                let covers = hold.changes(&"code");
                                sent.extend(hold.told(&"code", covers));
                            }
                            Event::TellAmount => {
                                let covers = hold.changes(&"amount");
                                sent.extend(hold.told(&"amount", covers));
                            }
                            Event::LeaveCode => sent.extend(hold.left(&"code")),
                        }
                    }
                    // Whatever is still held is sent once every field has told.
                    for field in ["code", "amount"] {
                        let covers = hold.changes(&field);
                        sent.extend(hold.told(&field, covers));
                    }
                    assert_eq!(sent, made, "{a:?}, {b:?}, {c:?}");
                    walked += 1;
                }
            }
        }
        assert_eq!(walked, 125);
    }

    // The walk: every order of up to six events over a model of one field of each kind Windows
    // gives, with the rule as the layer holds it. Each rule the counting replaced falls on an order
    // of five or six.

    /// The two kinds of field.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Kind {
        /// A text box or a password box: its telling reads its own text as it stands when the
        /// telling is raised.
        Plain,
        /// A suggest box: its own text follows the box inside it when Windows raises that box's
        /// change, and its telling comes from a timer that each such raising starts again.
        Suggest,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Event {
        /// She types a character.
        Type,
        /// She deletes one.
        Back,
        /// A step of the program empties the field, and its drawing writes that.
        Clear,
        /// Windows raises one queued change of the box she types in.
        Raise,
        /// A suggest box's timer ends, and it tells.
        Tick,
        /// The layer's mark behind a telling runs, the reactor's message for it having run before.
        Mark,
        /// She presses.
        Press,
    }

    const EVENTS: [Event; 7] = [
        Event::Type,
        Event::Back,
        Event::Clear,
        Event::Raise,
        Event::Tick,
        Event::Mark,
        Event::Press,
    ];

    /// A text with the count of the change that made it: two texts can read alike and stand apart
    /// in time.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Text {
        reads: String,
        change: u64,
    }

    #[derive(Default)]
    struct World {
        changes: u64,
        /// What the box she types in holds.
        entered: Text,
        /// A suggest box's own text.
        own: Text,
        /// Changes of the box she types in that Windows has not raised yet.
        queued: u32,
        /// A suggest box's timer runs.
        timer: bool,
        /// Tellings raised whose mark has not run: what the reactor read, and the count the layer
        /// took there, where the telling covers one.
        marks: VecDeque<(Text, Option<u64>)>,
        /// What the program holds of the field: the later of what it was told and what it set.
        program: Text,
        hold: Hold<u8, usize>,
        /// What the field held at each press.
        made: Vec<Text>,
        sent: usize,
    }

    impl World {
        fn new() -> Self {
            let mut world = Self::default();
            world.hold.heard(0);
            world
        }

        fn change(&mut self, edit: impl FnOnce(&mut String)) {
            self.changes += 1;
            edit(&mut self.entered.reads);
            self.entered.change = self.changes;
            self.queued += 1;
            self.hold.changed(&0);
        }

        /// A telling is raised that reads `read`. A suggest box's covers its changes only where it
        /// has told all the box inside it holds.
        fn tell(&mut self, kind: Kind, read: Text) {
            let whole = kind == Kind::Plain || read.reads == self.entered.reads;
            let covers = whole.then(|| self.hold.changes(&0));
            self.marks.push_back((read, covers));
        }

        /// Each press sent is the next one made, and the program holds what she had entered at it
        /// or a later text: a text told at a change not before it, or the text the field holds
        /// now.
        fn send(&mut self, sent: impl IntoIterator<Item = usize>) -> Result<(), String> {
            for press in sent {
                if press != self.sent {
                    return Err(format!(
                        "press {press} is sent where press {} is due",
                        self.sent
                    ));
                }
                self.sent += 1;
                let seen = &self.made[press];
                let later =
                    self.program.change >= seen.change || self.program.reads == self.entered.reads;
                if self.program.reads != seen.reads && !later {
                    return Err(format!(
                        "press {press} is stepped with the program holding {:?}, where she had \
                         entered {:?}",
                        self.program.reads, seen.reads
                    ));
                }
            }
            Ok(())
        }

        /// Runs one event. Says whether the event can happen here.
        fn step(&mut self, kind: Kind, event: Event) -> Result<bool, String> {
            match event {
                Event::Type => self.change(|reads| reads.push('a')),
                Event::Back => {
                    if self.entered.reads.is_empty() {
                        return Ok(false);
                    }
                    self.change(|reads| {
                        reads.pop();
                    });
                }
                Event::Clear => {
                    if self.entered.reads.is_empty() && self.own.reads.is_empty() {
                        return Ok(false);
                    }
                    if !self.entered.reads.is_empty() {
                        self.change(String::clear);
                    }
                    self.own = self.entered.clone();
                    self.program = self.entered.clone();
                }
                Event::Raise => {
                    if self.queued == 0 {
                        return Ok(false);
                    }
                    self.queued -= 1;
                    match kind {
                        Kind::Plain => self.tell(kind, self.entered.clone()),
                        Kind::Suggest => {
                            self.own = self.entered.clone();
                            self.timer = true;
                        }
                    }
                }
                Event::Tick => {
                    if kind == Kind::Plain || !self.timer {
                        return Ok(false);
                    }
                    self.timer = false;
                    // A text that reads as the field does now is knowledge of the field as it
                    // stands now.
                    let read = if self.own.reads == self.entered.reads {
                        self.entered.clone()
                    } else {
                        self.own.clone()
                    };
                    self.tell(kind, read);
                }
                Event::Mark => {
                    let Some((read, covers)) = self.marks.pop_front() else {
                        return Ok(false);
                    };
                    if read.change >= self.program.change {
                        self.program = read;
                    }
                    let sent: Vec<usize> =
                        covers.map_or_else(Vec::new, |covers| self.hold.told(&0, covers).collect());
                    self.send(sent)?;
                }
                Event::Press => {
                    let quiet = self.queued == 0 && !self.timer && self.marks.is_empty();
                    let press = self.made.len();
                    self.made.push(self.entered.clone());
                    let sent = self.hold.pressed(press, START);
                    let at_once = sent.is_some();
                    self.send(sent)?;
                    if quiet && !at_once {
                        return Err(format!("press {press} waits where nothing is untold"));
                    }
                }
            }
            Ok(true)
        }

        /// Everything Windows has queued runs, and then no press may still be held.
        fn settle(&mut self, kind: Kind) -> Result<(), String> {
            loop {
                let event = if self.queued > 0 {
                    Event::Raise
                } else if self.timer {
                    Event::Tick
                } else if !self.marks.is_empty() {
                    Event::Mark
                } else {
                    break;
                };
                self.step(kind, event)?;
            }
            if self.sent == self.made.len() {
                Ok(())
            } else {
                Err(format!(
                    "press {} is held with nothing left to tell",
                    self.sent
                ))
            }
        }
    }

    /// The count of orders walked, or the first order on which the rule falls, with what fell.
    fn walk(kind: Kind, longest: usize) -> Result<u64, (Vec<Event>, String)> {
        let mut walked = 0;
        for length in 1..=longest {
            walk_from(kind, length, &mut Vec::with_capacity(length), &mut walked)?;
        }
        Ok(walked)
    }

    fn walk_from(
        kind: Kind,
        length: usize,
        order: &mut Vec<Event>,
        walked: &mut u64,
    ) -> Result<(), (Vec<Event>, String)> {
        if order.len() == length {
            // Each order is run from the start: an order is short.
            let mut world = World::new();
            for event in order.iter() {
                match world.step(kind, *event) {
                    Ok(true) => {}
                    Ok(false) => return Ok(()),
                    Err(fell) => return Err((order.clone(), fell)),
                }
            }
            *walked += 1;
            return world.settle(kind).map_err(|fell| (order.clone(), fell));
        }
        for event in EVENTS {
            order.push(event);
            let walked_on = walk_from(kind, length, order, walked);
            order.pop();
            walked_on?;
        }
        Ok(())
    }

    #[test]
    fn over_every_order_of_six_events_each_press_is_sent_in_order_with_what_she_entered_for_both_kinds_of_field()
     {
        for (kind, orders) in [(Kind::Plain, 3_072), (Kind::Suggest, 3_329)] {
            assert_eq!(walk(kind, 6), Ok(orders), "{kind:?}");
        }
    }
}
