//! What a program asks of its window as it performs an effect: where the keyboard goes, what is
//! brought into sight, what a screen reader is told.
//!
//! A program's rules name no window. They return an effect of their own, such as
//! `Effect::Focus(Field::Amount)`, which a case compares as any other, and the program's
//! performer carries it out by calling one of these.

use std::cell::RefCell;
use std::fmt::Debug;
use std::hash::Hash;

use crate::view::Id;

/// One thing asked of the window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    Focus(Id),
    ScrollTo(Id),
    Announce(String),
}

thread_local! {
    /// What is asked while a tester steps a program on this thread, in place of a window.
    static HEARD: RefCell<Option<Vec<Ask>>> = const { RefCell::new(None) };
}

/// Runs `step` with what it asks of the window kept and returned, and no window asked.
pub(crate) fn hearing<T>(step: impl FnOnce() -> T) -> (T, Vec<Ask>) {
    let before = HEARD.replace(Some(Vec::new()));
    let made = step();
    let heard = HEARD.replace(before).unwrap_or_default();
    (made, heard)
}

fn ask(asked: Ask) {
    let asked = HEARD.with_borrow_mut(|heard| match heard {
        Some(heard) => {
            heard.push(asked);
            None
        }
        None => Some(asked),
    });
    #[cfg(windows)]
    match asked {
        Some(Ask::Focus(id)) => crate::windows::named::focus(id),
        Some(Ask::ScrollTo(id)) => crate::windows::arrive::bring_into_view(id),
        Some(Ask::Announce(words)) => crate::windows::arrive::announce(&words),
        None => {}
    }
    #[cfg(not(windows))]
    drop(asked);
}

/// Asks the keyboard to the view the drawing calls `id`, with [`id`](crate::view::Element::id).
///
/// It is carried out once the drawing that follows the step stands, so the view may be one that
/// only that drawing shows: the field of a form her press has just opened. The keyboard goes to
/// the view itself where it takes the keyboard, and else to the first thing inside it that does.
/// A field of one line then holds its text selected, so that what she types replaces it. What
/// she types between her press and the keyboard's coming is kept and given to the field.
///
/// Where the drawing gives the id to nothing, the keyboard stays where it is.
///
/// ```
/// use pamba_windows::{Performer, Program, Running, Sender, focus};
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// enum Field {
///     Amount,
/// }
///
/// #[derive(Debug, PartialEq)]
/// enum Effect {
///     Focus(Field),
/// }
///
/// struct Till;
///
/// impl Program for Till {
///     type Message = ();
///     type Effect = Effect;
///     type Subscription = !;
///
///     // "Pay" opens the payment and sends the keyboard to its amount.
///     fn update(&mut self, (): ()) -> Vec<Effect> {
///         vec![Effect::Focus(Field::Amount)]
///     }
/// }
///
/// struct Windows;
///
/// impl Performer<Till> for Windows {
///     fn perform(&mut self, effect: Effect, _messages: &Sender<()>) {
///         match effect {
///             Effect::Focus(field) => focus(field),
///         }
///     }
///
///     fn subscribe(&mut self, never: &!, _messages: Sender<()>) -> Running {
///         *never
///     }
/// }
///
/// assert_eq!(Till.update(()), [Effect::Focus(Field::Amount)]);
/// ```
pub fn focus(id: impl Hash + Eq + Debug + 'static) {
    ask(Ask::Focus(Id::new(id)));
}

/// Asks that the view the drawing calls `id` be brought into sight, by scrolling what holds it:
/// what the program answered with, such as a refusal, where she may not be looking.
pub fn scroll_to(id: impl Hash + Eq + Debug + 'static) {
    ask(Ask::ScrollTo(Id::new(id)));
}

/// Has a screen reader say `words` now: what happened that she cannot see happen. A person who
/// uses no screen reader is told nothing by this, so what it says also stands in the window.
pub fn announce(words: impl Into<String>) {
    ask(Ask::Announce(words.into()));
}
