//! Values of a drawing the reactor does not write, which lie outside the range their property
//! takes or which WinUI refuses: told to the program as they are met, and read by [`slips`].
//!
//! [`slips`]: crate::slips

use std::cell::RefCell;

use pamba::{Refused, Slip};

use windows_reactor::View;

use crate::told::{self, Told};
use crate::window::Window;

thread_local! {
    /// What the reactor told while it wrote a drawing, not yet told to the program.
    static HEARD: RefCell<Vec<Slip>> = const { RefCell::new(Vec::new()) };
    /// Where a drawing is read: each view drawn inside one of the layer's components, by what
    /// stands for it in a slip, and whether it is in sight.
    static INSIDE: RefCell<Option<Vec<(String, View, bool)>>> = const { RefCell::new(None) };
}

fn slip(refused: windows_reactor::Refused, inside: &str) -> Slip {
    let at = match (inside.is_empty(), refused.at.is_empty()) {
        (true, _) => refused.at,
        (false, true) => inside.to_owned(),
        (false, false) => format!("{inside} / {}", refused.at),
    };
    Slip::Refused(Refused {
        element: refused.element,
        property: refused.property,
        value: refused.value,
        why: refused.reason.to_string(),
        at,
    })
}

/// What the reactor tells of a value it did not write. The program is told from the window's
/// queue once the write has returned: the reactor is inside the drawing's call when it tells, and
/// the program's callback may send.
pub(crate) fn heard(refused: windows_reactor::Refused) {
    let first = HEARD.with_borrow_mut(|heard| {
        heard.push(slip(refused, ""));
        heard.len() == 1
    });
    if first {
        crate::xaml::put(tell);
    }
}

fn tell() {
    for slip in HEARD.take() {
        told::now(Told::Slip(slip));
    }
}

/// A view the layer draws inside one of its components, standing for `what`: read with the
/// drawing where the drawing is read, since a component's own view is drawn only once it is
/// applied. One out of sight, such as a deck's part not in front, is read for its values alone.
pub(crate) fn inside(what: impl FnOnce() -> String, view: &View, in_sight: bool) {
    INSIDE.with_borrow_mut(|inside| {
        if let Some(inside) = inside {
            inside.push((what(), view.clone(), in_sight));
        }
    });
}

/// Whether a drawing is being read: a component that draws its view only once applied makes
/// one to read only then.
pub(crate) fn reading() -> bool {
    INSIDE.with_borrow(Option::is_some)
}

/// Puts back what the thread held for reading, also where the drawing unwinds.
struct Reading(Option<Vec<(String, View, bool)>>);

impl Drop for Reading {
    fn drop(&mut self) {
        INSIDE.set(self.0.take());
    }
}

/// The slips of the values `draw`'s window declares outside their range, in its content, its
/// visuals and the views it drew inside the layer's components, and of the controls in sight in
/// them that a person reaches with no name a screen reader can say, after the slips `draw` gives.
pub(crate) fn read(draw: impl FnOnce() -> (Window, Vec<Slip>)) -> Vec<Slip> {
    let reading = Reading(INSIDE.replace(Some(Vec::new())));
    let (window, mut slips) = draw();
    let inside = INSIDE.take().unwrap_or_default();
    drop(reading);
    slips.extend(
        windows_reactor::refused(&window.content)
            .into_iter()
            .map(|refused| slip(refused, "")),
    );
    slips.extend(crate::nameless::read(&window.content, ""));
    for (what, view, in_sight) in inside {
        slips.extend(
            windows_reactor::refused(&view)
                .into_iter()
                .map(|refused| slip(refused, &what)),
        );
        if in_sight {
            slips.extend(crate::nameless::read(&view, &what));
        }
    }
    if let Some(visuals) = &window.visuals {
        slips.extend(
            windows_reactor::refused_visuals(visuals)
                .into_iter()
                .map(|refused| slip(refused, "")),
        );
    }
    slips
}
