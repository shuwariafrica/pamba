//! What the person types ahead of the keyboard, judged from values alone.
//!
//! A press whose step asks the keyboard to a place has a window: from the instant her hand made it
//! until its ask has ended, when the keyboard comes to the place, when the ask is given up, or when
//! the step turns out to ask the keyboard nowhere. A key heard before the press was and made after
//! it is in the window. What she types in it that no field took is kept, in order, and given to the
//! place when the keyboard comes there, all of it or none. None is given where a field other than
//! the place took a character of hers, where a key that edits stands among what she typed, where
//! the place takes no typing, or where what was given does not read back; the program is then told
//! how many keys of hers did not arrive. Her Enter is held to the ask's end and handed on only
//! where everything she typed before it stands in the place. What she types after it is typed
//! ahead of whatever her Enter's own press asks, and goes on to that press's window, with the
//! instant of her Enter as the instant of its press.

use pamba::Lost;

use crate::press::At;

/// What a key she struck is, as the window keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Struck {
    /// It typed this character, and no field took it.
    Typed(char),
    /// A field other than the place took the character it typed.
    TakenElsewhere,
    /// Enter, the key that takes.
    Takes,
    /// It edits rather than types: Backspace, Delete, a caret key, Escape, or a character no field
    /// can stand, as a control character.
    Edits,
}

/// What a press's window has kept, until its ask ends.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Window {
    made: At,
    /// What she typed before her Enter, in order.
    typed: String,
    /// Keys before her Enter that did not type a kept character: they leave nothing to give.
    spoilt: usize,
    /// When she made her Enter.
    taking: Option<At>,
    /// The keys made after her Enter, each with when it was made.
    after: Vec<(At, Struck)>,
}

/// Her Enter, to be handed to the program's door for it with what she typed before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Taking {
    /// How many characters she typed before it, all of which now stand in the place.
    pub(crate) typed: usize,
    /// When she made it: the instant of the press it is, whose window takes what she typed after
    /// it.
    pub(crate) made: At,
}

/// What comes of a window whose ask has ended: her Enter to hand on with the keys she struck after
/// it, and keys to tell of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ended {
    pub(crate) taking: Option<Taking>,
    /// What she struck after her Enter, for the window of the press her Enter is.
    pub(crate) after: Vec<(At, Struck)>,
    pub(crate) lost: Option<Lost>,
}

/// What the keyboard's coming to the place asks of the layer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// Give what she typed at the field's selection, as typing would, and say with
    /// [`Giving::given`] whether it read back.
    Give(Giving),
    /// Nothing is to be given.
    Ended(Ended),
}

/// A window whose text is being given at the place.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Giving(Window);

impl Giving {
    /// What is to be given.
    pub(crate) fn text(&self) -> &str {
        &self.0.typed
    }

    /// What was given read back as given, or did not.
    pub(crate) fn given(self, read_back: bool) -> Ended {
        if read_back {
            self.0.stood()
        } else {
            self.0.given_up()
        }
    }
}

impl Window {
    /// The window of a press her hand made at `made`, with the keys heard before the press was,
    /// each with the instant it was made: those made after the press are its own.
    pub(crate) fn opened(made: At, heard: impl IntoIterator<Item = (At, Struck)>) -> Self {
        let mut window = Self {
            made,
            typed: String::new(),
            spoilt: 0,
            taking: None,
            after: Vec::new(),
        };
        for (at, struck) in heard {
            if at >= made {
                window.struck(at, struck);
            }
        }
        window
    }

    /// When the press was made.
    pub(crate) fn made(&self) -> At {
        self.made
    }

    /// She struck a key in the window, made at `at`.
    pub(crate) fn struck(&mut self, at: At, struck: Struck) {
        if self.taking.is_some() {
            self.after.push((at, struck));
            return;
        }
        match struck {
            Struck::Typed(character) => self.typed.push(character),
            Struck::TakenElsewhere | Struck::Edits => self.spoilt = self.spoilt.saturating_add(1),
            Struck::Takes => self.taking = Some(at),
        }
    }

    /// The keyboard has come to the place: `typing` says whether the place takes her typing.
    pub(crate) fn arrived(self, typing: bool) -> Arrival {
        if self.spoilt > 0 || (!self.typed.is_empty() && !typing) {
            return Arrival::Ended(self.given_up());
        }
        if self.typed.is_empty() {
            return Arrival::Ended(self.stood());
        }
        Arrival::Give(Giving(self))
    }

    /// Everything she typed before her Enter stands in the place: the Enter is handed on with what
    /// came after it.
    fn stood(self) -> Ended {
        let typed = self.typed.chars().count();
        Ended {
            taking: self.taking.map(|made| Taking { typed, made }),
            after: self.after,
            lost: None,
        }
    }

    /// The ask was given up, or nothing could be given: every key of hers in the window is told,
    /// and her Enter is handed to no door.
    pub(crate) fn given_up(self) -> Ended {
        let keys = self
            .typed
            .chars()
            .count()
            .saturating_add(self.spoilt)
            .saturating_add(usize::from(self.taking.is_some()))
            .saturating_add(self.after.len());
        Ended {
            taking: None,
            after: Vec::new(),
            lost: (keys > 0).then_some(Lost {
                keys,
                taking: self.taking.is_some(),
            }),
        }
    }
}

/// The keys heard at the root that no press's window has taken yet, each with the instant it was
/// made, so that a press heard after them can take those made after it. A key that takes is never
/// kept: heard before its press was, it has acted already.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    keys: Vec<(At, Struck)>,
}

/// How many keys are kept for a press not yet heard: more than a hand makes in the longest stall a
/// press can wait behind, and few enough to keep the walk at a press short.
const HEARD: usize = 64;

impl Heard {
    /// A key was heard with no window open.
    pub(crate) fn heard(&mut self, at: At, struck: Struck) {
        if struck == Struck::Takes {
            return;
        }
        if self.keys.len() == HEARD {
            self.keys.remove(0);
        }
        self.keys.push((at, struck));
    }

    /// What she struck after an Enter that takes, or while its press waits to be judged, kept for
    /// the window of that press. Her Enter among them is kept too: it was held, and has not acted.
    pub(crate) fn carried(&mut self, keys: impl IntoIterator<Item = (At, Struck)>) {
        for key in keys {
            if self.keys.len() == HEARD {
                self.keys.remove(0);
            }
            self.keys.push(key);
        }
    }

    /// A press is heard: every key kept is handed to its window, which takes those made after it.
    pub(crate) fn take(&mut self) -> Vec<(At, Struck)> {
        std::mem::take(&mut self.keys)
    }
}

#[cfg(test)]
mod tests {
    use pamba::Lost;

    use super::{Arrival, Ended, Giving, Heard, Struck, Taking, Window};
    use crate::press::At;

    fn typing(window: &mut Window, text: &str) {
        for character in text.chars() {
            window.struck(At(20), Struck::Typed(character));
        }
    }

    fn lost(keys: usize, taking: bool) -> Lost {
        Lost { keys, taking }
    }

    /// The window come to a field that takes typing, with something to give.
    fn giving(window: Window) -> Giving {
        match window.arrived(true) {
            Arrival::Give(giving) => giving,
            Arrival::Ended(ended) => panic!("nothing was given of what she typed: {ended:?}"),
        }
    }

    #[test]
    fn what_she_typed_ahead_is_given_whole_at_a_field_and_nothing_is_told() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "4006");

        assert_eq!(giving(window).text(), "4006");
    }

    #[test]
    fn what_reads_back_hands_her_enter_on_with_the_count_typed_before_it() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "5000");
        window.struck(At(20), Struck::Takes);

        assert_eq!(
            giving(window).given(true),
            Ended {
                taking: Some(Taking {
                    typed: 4,
                    made: At(20)
                }),
                after: Vec::new(),
                lost: None
            }
        );
    }

    #[test]
    fn her_enter_struck_alone_is_handed_on_with_nothing_typed_before_it() {
        let mut window = Window::opened(At(10), []);
        window.struck(At(20), Struck::Takes);

        assert_eq!(
            window.arrived(true),
            Arrival::Ended(Ended {
                taking: Some(Taking {
                    typed: 0,
                    made: At(20)
                }),
                after: Vec::new(),
                lost: None
            })
        );
    }

    #[test]
    fn what_does_not_read_back_is_told_whole_and_her_enter_reaches_no_door() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "12");
        window.struck(At(20), Struck::Takes);
        window.struck(At(20), Struck::Typed('9'));

        assert_eq!(
            giving(window).given(false),
            Ended {
                taking: None,
                after: Vec::new(),
                lost: Some(lost(4, true))
            },
            "a part of what she typed, or her Enter, was taken"
        );
    }

    #[test]
    fn a_character_another_field_took_leaves_nothing_given_and_everything_told() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "40");
        window.struck(At(20), Struck::TakenElsewhere);
        typing(&mut window, "06");

        assert_eq!(
            window.arrived(true),
            Arrival::Ended(Ended {
                taking: None,
                after: Vec::new(),
                lost: Some(lost(5, false))
            }),
            "a part of what she typed was given"
        );
    }

    #[test]
    fn a_key_that_edits_among_what_she_typed_leaves_nothing_given() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "12");
        window.struck(At(20), Struck::Edits);
        typing(&mut window, "3");
        window.struck(At(20), Struck::Takes);

        assert_eq!(
            window.arrived(true),
            Arrival::Ended(Ended {
                taking: None,
                after: Vec::new(),
                lost: Some(lost(5, true))
            })
        );
    }

    #[test]
    fn a_place_that_takes_no_typing_is_given_nothing_and_what_she_typed_is_told() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "7");
        window.struck(At(20), Struck::Takes);

        assert_eq!(
            window.arrived(false),
            Arrival::Ended(Ended {
                taking: None,
                after: Vec::new(),
                lost: Some(lost(2, true))
            })
        );
    }

    #[test]
    fn her_enter_at_a_place_that_takes_no_typing_is_handed_on_where_she_typed_nothing() {
        let mut window = Window::opened(At(10), []);
        window.struck(At(20), Struck::Takes);

        assert_eq!(
            window.arrived(false),
            Arrival::Ended(Ended {
                taking: Some(Taking {
                    typed: 0,
                    made: At(20)
                }),
                after: Vec::new(),
                lost: None
            })
        );
    }

    #[test]
    fn what_she_types_after_her_enter_goes_on_with_it_and_her_entry_stands() {
        let mut window = Window::opened(At(10), []);
        window.struck(At(11), Struck::Typed('1'));
        window.struck(At(12), Struck::Typed('2'));
        window.struck(At(13), Struck::Takes);
        window.struck(At(14), Struck::Typed('3'));
        window.struck(At(15), Struck::Takes);

        assert_eq!(
            giving(window).given(true),
            Ended {
                taking: Some(Taking {
                    typed: 2,
                    made: At(13)
                }),
                after: vec![(At(14), Struck::Typed('3')), (At(15), Struck::Takes)],
                lost: None,
            }
        );
    }

    #[test]
    fn what_she_struck_after_her_enter_is_typed_ahead_of_the_press_her_enter_is() {
        let mut heard = Heard::default();
        heard.carried([(At(14), Struck::Typed('3')), (At(15), Struck::Takes)]);

        let window = Window::opened(At(13), heard.take());

        assert_eq!(
            giving(window).given(true),
            Ended {
                taking: Some(Taking {
                    typed: 1,
                    made: At(15)
                }),
                after: Vec::new(),
                lost: None,
            }
        );
    }

    #[test]
    fn an_ask_given_up_tells_every_key_of_hers_and_one_with_no_key_tells_nothing() {
        let mut window = Window::opened(At(10), []);
        typing(&mut window, "1");
        window.struck(At(20), Struck::Takes);
        assert_eq!(window.given_up().lost, Some(lost(2, true)));

        let quiet = Window::opened(At(10), []);
        assert_eq!(quiet.given_up(), Ended::default());
    }

    #[test]
    fn a_key_heard_before_the_press_and_made_after_it_is_in_the_window() {
        let mut heard = Heard::default();
        heard.heard(At(8), Struck::Typed('a'));
        heard.heard(At(12), Struck::Typed('b'));
        heard.heard(At(13), Struck::Takes);

        let window = Window::opened(At(10), heard.take());

        assert_eq!(giving(window).text(), "b");
        assert_eq!(heard.take(), [], "a key heard was kept for a second press");
    }

    #[test]
    fn the_keys_kept_for_a_press_not_yet_heard_are_bounded_and_keep_the_newest() {
        let mut heard = Heard::default();
        for at in 0..100 {
            heard.heard(At(at), Struck::Typed('x'));
            assert!(
                heard.keys.len() <= super::HEARD,
                "the keys kept grew past their bound"
            );
        }
        assert_eq!(heard.take().first(), Some(&(At(36), Struck::Typed('x'))));
    }
}
