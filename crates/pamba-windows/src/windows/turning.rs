//! A place whose control turns into the next one drawn there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_reactor::{Component, ComponentContext, Grid, View, ViewContext, keyed};

use crate::windows::xaml::turning::{Leaving, arrived, leaving};

/// What a drawing gives a place that turns.
#[derive(Clone, PartialEq)]
struct Given<K> {
    standing: K,
    content: View,
}

/// `content`, as the thing `standing` names, in a place where a later drawing with another
/// `standing` turns it into its own `content`, as Windows turns one element into another: a press
/// that signs her in into her picture. A drawing with the same `standing` changes `content` where
/// it stands. Where she has turned Windows' animation effects off, the next stands there at once.
///
/// The first `content` stands at once. A turn moves nothing else and takes no keyboard: where the
/// control that leaves held it, the program says where it goes with [`focus`](crate::windows::focus).
///
/// ```no_run
/// use pamba_windows::old::ui::{Button, PersonPicture, View, turning};
///
/// // In the drawing: the press to sign in, then the picture of whoever did.
/// fn who(name: Option<&str>) -> View {
///     match name {
///         Some(name) => turning(true, PersonPicture::new().display_name(name)),
///         None => turning(false, Button::new().content("Sign in")),
///     }
/// }
/// ```
#[must_use]
pub fn turning<K: Clone + PartialEq + 'static>(standing: K, content: impl Into<View>) -> View {
    let content = content.into();
    crate::windows::refusal::inside(|| "a turning place".to_owned(), &content, true);
    View::component::<Place<K>>(Given { standing, content })
}

thread_local! {
    static PLACES: Cell<u64> = const { Cell::new(0) };
}

struct Place<K> {
    /// The tag the layer finds the place by, its own for its life.
    tag: Rc<str>,
    stood: RefCell<Stood<K>>,
}

/// What the last drawing stood in the place.
struct Stood<K> {
    standing: Option<K>,
    /// How many things have stood there, which keys each apart from the last.
    nth: u64,
}

impl<K: PartialEq> Stood<K> {
    fn new() -> Self {
        Self {
            standing: None,
            nth: 0,
        }
    }

    /// `standing` is drawn there: gives whether it takes the place of another.
    fn takes_anothers_place(&mut self, standing: K) -> bool {
        let another = self
            .standing
            .as_ref()
            .is_some_and(|before| *before != standing);
        self.nth += u64::from(another);
        self.standing = Some(standing);
        another
    }
}

impl<K: Clone + PartialEq + 'static> Component for Place<K> {
    type Input = Given<K>;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let place = PLACES.get();
        PLACES.set(place.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-turning-{place}")),
            stood: RefCell::new(Stood::new()),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let mut stood = self.stood.borrow_mut();
        let turns = stood.takes_anothers_place(input.standing.clone());
        // Before the drawing is applied, while what leaves still stands in the window.
        let left: Option<Leaving> = if turns && crate::windows::motion::shown() {
            leaving(&self.tag)
        } else {
            None
        };
        let tag = Rc::clone(&self.tag);
        // Once the drawing stands.
        context.use_effect("pamba-windows: a place turned", stood.nth, move || {
            if let Some(left) = &left {
                arrived(&tag, left);
            }
            None
        });
        let now = keyed(stood.nth, input.content.clone());
        Grid::new()
            .automation_id(&*self.tag)
            .keyed_children([now])
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_turns_where_another_thing_stands_there_and_not_at_first_nor_as_one_changes() {
        let mut stood = Stood::new();
        assert!(!stood.takes_anothers_place("sign in"), "the first turned");
        assert!(
            !stood.takes_anothers_place("sign in"),
            "a press that shows its progress turned"
        );
        assert!(stood.takes_anothers_place("Amina"));
        assert_eq!(stood.nth, 1);
        assert!(stood.takes_anothers_place("sign in"), "her signing out");
        assert_eq!(stood.nth, 2);
    }
}
