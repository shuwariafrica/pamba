//! The prints asked of one document, in their turn.
//!
//! A document does not stand the moment it is drawn: its engine starts, then its bytes load. The
//! engine prints one thing at a time and refuses a second. So what is asked of a document waits
//! until it stands, is carried out one print after another, and is answered once whatever becomes
//! of the document. This is that rule alone, with nothing of Windows in it: `D` is whatever
//! answers the asker.

use std::collections::VecDeque;

use super::{Printer, Unprinted, Unshown};

/// How a document stands.
enum Standing {
    /// Its engine is starting or its bytes are loading.
    Coming,
    Stands,
    /// It cannot be shown, and why.
    Cannot(Unshown),
}

/// The prints asked of one document.
pub(super) struct Prints<D> {
    standing: Standing,
    waiting: VecDeque<(Printer, D)>,
    /// The print the engine has in hand.
    printing: Option<D>,
}

impl<D> Prints<D> {
    /// A document just drawn: nothing asked, and not yet standing.
    pub(super) fn new() -> Self {
        Self {
            standing: Standing::Coming,
            waiting: VecDeque::new(),
            printing: None,
        }
    }

    /// A print is asked. Gives the printer to start a print on now, where the document stands and
    /// prints nothing; the asker to answer at once, where the document cannot be shown; and
    /// neither where the print waits its turn.
    pub(super) fn ask(
        &mut self,
        to: Printer,
        done: D,
    ) -> (Option<Printer>, Option<(D, Unprinted)>) {
        if let Standing::Cannot(why) = self.standing {
            return (None, Some((done, Unprinted::Unshown(why))));
        }
        self.waiting.push_back((to, done));
        (self.next(), None)
    }

    /// The document stands. Gives the printer to start a print on now, where one waits.
    pub(super) fn stands(&mut self) -> Option<Printer> {
        self.standing = Standing::Stands;
        self.next()
    }

    /// The document is given other bytes, which load: what is asked from here waits for them.
    pub(super) fn coming(&mut self) {
        self.standing = Standing::Coming;
    }

    /// The document cannot be shown, and its engine is let go. Gives every asker still owed an
    /// answer: the one whose print the engine had in hand, which may yet print and is never heard
    /// of, and each that waited, to be told why.
    pub(super) fn cannot(&mut self, why: Unshown) -> Vec<(D, Unprinted)> {
        self.standing = Standing::Cannot(why);
        let unheard = self.printing.take().map(|done| (done, Unprinted::Unheard));
        let waited = self
            .waiting
            .drain(..)
            .map(|(_, done)| (done, Unprinted::Unshown(why)));
        unheard.into_iter().chain(waited).collect()
    }

    /// The print in hand is over: the engine has said what came of it, or it could not be started.
    /// Gives its asker, and the printer to start the next print on, where one waits and the
    /// document stands. Gives no asker where none is in hand: the engine's word on a print whose
    /// asker was already told.
    pub(super) fn printed(&mut self) -> (Option<D>, Option<Printer>) {
        let done = self.printing.take();
        (done, self.next())
    }

    /// The document has left the drawing. Gives every asker still owed an answer: the one whose
    /// print the engine has in hand, which may yet print and is never heard of, and each that
    /// waited, whose print was never started.
    pub(super) fn gone(&mut self) -> Vec<(D, Unprinted)> {
        let unheard = self.printing.take().map(|done| (done, Unprinted::Unheard));
        let waited = self
            .waiting
            .drain(..)
            .map(|(_, done)| (done, Unprinted::NoDocument));
        unheard.into_iter().chain(waited).collect()
    }

    /// Takes the print whose turn it is, where the document stands and the engine has none in
    /// hand.
    fn next(&mut self) -> Option<Printer> {
        if self.printing.is_some() || !matches!(self.standing, Standing::Stands) {
            return None;
        }
        let (to, done) = self.waiting.pop_front()?;
        self.printing = Some(done);
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::Prints;
    use crate::document::{Printer, Unprinted, Unshown};

    fn named(name: &str) -> Printer {
        Printer::Named(name.to_owned())
    }

    #[test]
    fn a_print_asked_before_the_document_stands_is_started_when_it_does() {
        let mut prints = Prints::new();

        let asked = prints.ask(Printer::Default, 1);
        assert_eq!(
            asked,
            (None, None),
            "a print is started on a document not yet standing"
        );

        assert_eq!(prints.stands(), Some(Printer::Default));
        assert_eq!(prints.stands(), None, "one print is started twice");
    }

    #[test]
    fn a_print_asked_of_a_standing_document_is_started_at_once() {
        let mut prints = Prints::new();
        assert_eq!(prints.stands(), None);

        assert_eq!(
            prints.ask(named("Counter"), 1),
            (Some(named("Counter")), None)
        );
    }

    #[test]
    fn prints_are_started_one_at_a_time_in_the_order_asked_and_each_asker_is_given_once() {
        let mut prints = Prints::new();
        prints.stands();

        assert_eq!(prints.ask(named("first"), 1).0, Some(named("first")));
        assert_eq!(
            prints.ask(named("second"), 2).0,
            None,
            "a second print is started beside the first"
        );
        assert_eq!(prints.ask(named("third"), 3).0, None);

        assert_eq!(prints.printed(), (Some(1), Some(named("second"))));
        assert_eq!(prints.printed(), (Some(2), Some(named("third"))));
        assert_eq!(prints.printed(), (Some(3), None));
        assert_eq!(prints.printed(), (None, None), "an asker is given twice");
    }

    #[test]
    fn a_document_that_cannot_be_shown_tells_every_waiting_asker_why_and_each_later_one_at_once() {
        let mut prints = Prints::new();
        prints.ask(Printer::Default, 1);
        prints.ask(Printer::Chosen, 2);

        let why = Unshown::NoEngine(Some(-2_147_024_894));
        let told = prints.cannot(why);
        assert_eq!(
            told,
            [(1, Unprinted::Unshown(why)), (2, Unprinted::Unshown(why))]
        );

        assert_eq!(
            prints.ask(Printer::Default, 3),
            (None, Some((3, Unprinted::Unshown(why))))
        );
        assert_eq!(
            prints.stands(),
            None,
            "a print told it cannot be made is started later"
        );
    }

    #[test]
    fn a_standing_document_that_stops_tells_the_print_in_hand_unheard_and_the_waiting_why() {
        let mut prints = Prints::new();
        prints.stands();
        prints.ask(Printer::Default, 1);
        prints.ask(Printer::Default, 2);

        let told = prints.cannot(Unshown::Stopped);
        assert_eq!(
            told,
            [
                (1, Unprinted::Unheard),
                (2, Unprinted::Unshown(Unshown::Stopped))
            ]
        );
        assert_eq!(
            prints.printed(),
            (None, None),
            "the engine's late word finds an asker to tell again"
        );
    }

    #[test]
    fn a_print_asked_while_other_bytes_load_waits_for_them() {
        let mut prints = Prints::new();
        prints.stands();
        prints.coming();

        assert_eq!(
            prints.ask(Printer::Default, 1),
            (None, None),
            "a print is started while the bytes load"
        );
        assert_eq!(prints.stands(), Some(Printer::Default));
    }

    #[test]
    fn a_print_that_ends_while_other_bytes_load_starts_no_other_until_they_stand() {
        let mut prints = Prints::new();
        prints.stands();
        prints.ask(Printer::Default, 1);
        prints.ask(Printer::Default, 2);
        prints.coming();

        assert_eq!(
            prints.printed(),
            (Some(1), None),
            "the next print is started while the bytes load"
        );
        assert_eq!(prints.stands(), Some(Printer::Default));
    }

    #[test]
    fn a_document_that_leaves_tells_the_print_in_hand_unheard_and_each_waiting_that_it_has_gone() {
        let mut prints = Prints::new();
        prints.stands();
        prints.ask(Printer::Default, 1);
        prints.ask(Printer::Default, 2);
        prints.ask(Printer::Chosen, 3);

        let told = prints.gone();
        assert_eq!(
            told,
            [
                (1, Unprinted::Unheard),
                (2, Unprinted::NoDocument),
                (3, Unprinted::NoDocument)
            ]
        );
        assert_eq!(prints.gone(), [], "an asker is told twice");
    }
}
