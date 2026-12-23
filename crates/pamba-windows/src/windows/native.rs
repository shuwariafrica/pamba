//! What a view asks of its native element that the engine's own declarations do not name, each
//! written to the element itself by a setting: whether it is drawn, and the room inside a grid's
//! edge.

use windows_core::{IInspectable, Interface as _};
use windows_reactor::Setting;

use crate::view::Edges;
use crate::windows::drawn::{bindings, element};

/// The element is not drawn and takes no room, and keeps what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hidden;

/// An element hidden, shown again when the setting goes.
pub(crate) struct Shown(bindings::UIElement);

impl Drop for Shown {
    fn drop(&mut self) {
        let _ = self.0.SetVisibility(bindings::Visibility(0));
    }
}

impl Setting for Hidden {
    type Held = Option<Shown>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        if let Err(refused) = element.SetVisibility(bindings::Visibility(1)) {
            crate::windows::told::refused("whether an element is shown", &refused);
        }
        Some(Shown(element))
    }
}

/// The room between a grid's edge and what it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Padded(pub(crate) Edges);

impl Setting for Padded {
    type Held = ();

    fn apply(&self, native: &IInspectable) {
        let Edges {
            left,
            top,
            right,
            bottom,
        } = self.0;
        let written = native.cast::<bindings::Grid>().and_then(|grid| {
            grid.SetPadding(bindings::Thickness {
                Left: left,
                Top: top,
                Right: right,
                Bottom: bottom,
            })
        });
        if let Err(refused) = written {
            crate::windows::told::refused("the room inside a grid", &refused);
        }
    }
}
