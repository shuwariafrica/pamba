//! A view that Tab comes to once and the arrows walk.
//!
//! Windows moves the keyboard among what an element holds by two of its own properties: how
//! Tab passes through it, and whether an arrow goes to the nearest thing that way. Set to
//! "once" and to "enabled", the element is one stop of Tab that remembers which of its things
//! last had the keyboard, and its things are walked by the arrows as they lie on the screen.
//! Nothing is reckoned here: Windows finds the nearest thing by itself, in the direction of
//! the arrow, among what the element holds.

use windows_core::IInspectable;
use windows_reactor::Setting;

use crate::windows::drawn::{bindings, element};

/// What a view that is walked by the arrows asks of its element.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Walked;

/// What a walked view keeps: its element, to be given back to Tab's usual way once a drawing
/// no longer asks for it.
pub(crate) struct Kept(Option<bindings::UIElement>);

/// Sets how Tab passes through `view` and whether the arrows walk it, and tells of whatever
/// Windows refuses.
fn set(view: &bindings::UIElement, walked: bool) {
    let (tab, arrows) = if walked {
        (
            bindings::KeyboardNavigationMode::Once,
            bindings::XYFocusKeyboardNavigationMode::Enabled,
        )
    } else {
        (
            bindings::KeyboardNavigationMode::Local,
            bindings::XYFocusKeyboardNavigationMode::Auto,
        )
    };
    if let Err(refused) = view.SetTabFocusNavigation(tab) {
        crate::windows::told::refused("a view's one stop of Tab", &refused);
    }
    if let Err(refused) = view.SetXYFocusKeyboardNavigation(arrows) {
        crate::windows::told::refused("a view's walking by the arrows", &refused);
    }
}

impl Setting for Walked {
    type Held = Kept;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let view = element(native);
        if let Some(view) = &view {
            set(view, true);
        }
        Kept(view)
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // An element that goes is left as it stands: nothing of it is undone before her eyes.
        if windows_reactor::going() {
            return;
        }
        if let Some(view) = &self.0 {
            set(view, false);
        }
    }
}
