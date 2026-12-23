//! What a view asks of its native element that the engine's own declarations do not name, each
//! written to the element itself by a setting: whether it is drawn, the room inside a grid's
//! edge, how far it stands above what is beneath it.

use windows_core::{IInspectable, Interface as _};
use windows_reactor::Setting;

use crate::view::Edges;
use crate::windows::drawn::{bindings, element};

#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows holds a height above the ground as a float"
)]
fn float(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}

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

/// How far the element stands above what is beneath it, in effective pixels: Windows draws its
/// own shadow for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Raised(pub(crate) f64);

/// An element raised, put down when the setting goes.
pub(crate) struct Lifted(bindings::UIElement);

impl Drop for Lifted {
    fn drop(&mut self) {
        let _ = self.0.SetTranslation(bindings::Vector3::default());
        let _ = self.0.SetShadow(None::<&bindings::Shadow>);
    }
}

impl Setting for Raised {
    type Held = Option<Lifted>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        let written = element
            .SetTranslation(bindings::Vector3 {
                X: 0.0,
                Y: 0.0,
                Z: float(self.0),
            })
            .and_then(|()| bindings::ThemeShadow::new())
            .and_then(|shadow| element.SetShadow(&shadow));
        if let Err(refused) = written {
            crate::windows::told::refused("an element's height above the ground", &refused);
        }
        Some(Lifted(element))
    }
}
