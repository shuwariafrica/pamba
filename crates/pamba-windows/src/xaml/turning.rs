//! What stands in a place turned into what a drawing puts there next, by Windows' connected
//! animation: the element leaving kept as it looks before the drawing is applied, while it still
//! stands laid out in the window, and the one arriving started from it once it is laid out.

use windows_core::{HSTRING, Interface as _};

use super::bindings::{
    ConnectedAnimation, ConnectedAnimationService, DependencyObject,
    DirectConnectedAnimationConfiguration, UIElement, VisualTreeHelper,
};
use super::{lay_out, tagged};

/// What the place tagged `tag` shows, its one child.
fn standing(tag: &str) -> Option<UIElement> {
    let place = tagged(tag)?.cast::<DependencyObject>().ok()?;
    VisualTreeHelper::GetChild(&place, 0).ok()?.cast().ok()
}

/// How what left the place looked, for what arrives there to turn from.
pub(crate) struct Leaving(ConnectedAnimation);

/// Keeps how what stands in the place tagged `tag` looks, which the drawing being made replaces.
/// None where nothing stands there, or where Windows keeps none.
pub(crate) fn leaving(tag: &str) -> Option<Leaving> {
    let standing = standing(tag)?;
    let turn = ConnectedAnimationService::GetForCurrentView()
        .and_then(|service| service.PrepareToAnimate(&HSTRING::from(tag), &standing))
        .ok()?;
    // Windows' quick turn, for what changes in its place rather than travels.
    if let Ok(quick) = DirectConnectedAnimationConfiguration::new() {
        let _ = turn.SetConfiguration(&quick);
    }
    Some(Leaving(turn))
}

/// Turns `leaving` into what now stands in the place tagged `tag`. Where Windows does not start
/// the turn, what stands there is shown at once.
pub(crate) fn arrived(tag: &str, leaving: &Leaving) {
    lay_out();
    let started =
        standing(tag).is_some_and(|standing| leaving.0.TryStart(&standing).unwrap_or(false));
    if !started {
        let _ = leaving.0.Cancel();
    }
}
