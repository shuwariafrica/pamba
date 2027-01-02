//! Which keyed thing of the program's stood under her finger as it came down, so that a press
//! is never given to another thing that came to stand in its place before she let go, by the
//! rule of [`another`](crate::logic::arrived::another).
//!
//! A drawing tells some things apart by a key: the rows of a list, the orders on a rail. The
//! element that draws such a thing is marked with what tells its key from another. Most
//! elements follow their keys, so that a thing which leaves takes its element with it and
//! nothing can be pressed on it. A row that Windows builds only where it is in sight is known
//! by its place instead: when the row above it leaves, the same element is given the next
//! row to draw, under a finger that is already down on it. So as a pointer goes down, the keys
//! of every keyed thing it went down in are read, and as its press is taken they are read
//! again from the same element: where they are others, she pressed something that is no
//! longer there, and nothing is pressed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use windows_core::{IInspectable, IUnknown, Interface as _};
use windows_reactor::Setting;

use super::bindings::{DependencyObject, VisualTreeHelper};
use crate::windows::press::At;

thread_local! {
    /// Each element that draws a keyed thing, by its identity, with what tells its key from
    /// another.
    static THINGS: RefCell<HashMap<usize, u64>> = RefCell::new(HashMap::new());
    /// The last few presses of a pointer: when each went down, what it went down on, and the
    /// keyed things that stood about that then.
    static DOWNS: RefCell<Vec<(At, IInspectable, Option<u64>)>> = const { RefCell::new(Vec::new()) };
}

fn identity(element: &impl windows_core::Interface) -> Option<usize> {
    element
        .cast::<IUnknown>()
        .ok()
        .map(|unknown| unknown.as_raw() as usize)
}

/// The mark on the element of a view that a drawing told apart by a key: what tells that key
/// from another.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Thing(pub(crate) u64);

impl Thing {
    /// The mark of the thing `key` tells apart.
    pub(crate) fn of(key: &crate::view::Key) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        Self(hasher.finish())
    }

    /// The mark of the row of a table that the engine's own `key` tells apart.
    pub(crate) fn of_row(key: &windows_reactor::Key) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        Self(hasher.finish())
    }
}

/// An element's mark while its setting stands: taken away with it.
pub(crate) struct Marked(usize);

impl Drop for Marked {
    fn drop(&mut self) {
        // The thread's own record may be going with the thread.
        let _ = THINGS.try_with(|things| {
            if let Ok(mut things) = things.try_borrow_mut() {
                things.remove(&self.0);
            }
        });
    }
}

impl Setting for Thing {
    type Held = Option<Marked>;

    fn apply(&self, element: &IInspectable) -> Self::Held {
        let identity = identity(element)?;
        THINGS.with_borrow_mut(|things| things.insert(identity, self.0));
        Some(Marked(identity))
    }

    // The same element draws another thing from now on: its mark is the new thing's.
    fn change(&self, element: &IInspectable, held: Self::Held) -> Self::Held {
        match held {
            Some(marked) => {
                THINGS.with_borrow_mut(|things| things.insert(marked.0, self.0));
                Some(marked)
            }
            None => self.apply(element),
        }
    }
}

/// What tells the keyed things `element` stands in from any others, itself among them, from
/// the nearest outwards; none where it stands in none.
fn about(element: &IInspectable) -> Option<u64> {
    THINGS.with_borrow(|things| {
        if things.is_empty() {
            return None;
        }
        let mut hasher = DefaultHasher::new();
        let mut any = false;
        let mut at = element.cast::<DependencyObject>().ok();
        while let Some(here) = at {
            if let Some(thing) = identity(&here).and_then(|identity| things.get(&identity)) {
                thing.hash(&mut hasher);
                any = true;
            }
            at = VisualTreeHelper::GetParent(&here).ok();
        }
        any.then(|| hasher.finish())
    })
}

/// A pointer went down at `made` on `source`: the keyed things it went down in are kept for
/// the press it may make.
pub(crate) fn went_down(made: At, source: Option<IInspectable>) {
    let Some(source) = source else {
        return;
    };
    let stood = about(&source);
    DOWNS.with_borrow_mut(|downs| {
        // A handful is kept: a press is taken soon after its pointer went down.
        if downs.len() >= 8 {
            downs.remove(0);
        }
        downs.push((made, source, stood));
    });
}

/// Whether what the pointer that went down at `made` went down on has become another keyed
/// thing since, or stands in none any more: its press is then no press of what she sees.
pub(crate) fn became_another(made: At) -> bool {
    let down = DOWNS.with_borrow(|downs| {
        downs
            .iter()
            .rev()
            .find(|(at, ..)| *at == made)
            .map(|(_, source, stood)| (source.clone(), *stood))
    });
    down.is_some_and(|(source, stood)| crate::logic::arrived::another(stood, about(&source)))
}
