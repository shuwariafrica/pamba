//! The program's own colours for the theme's keys: taken into the application's resources as it
//! starts, where XAML and Windows' controls read them, and asked here by what the crate
//! resolves for itself.

use std::cell::{Cell, RefCell};

use windows_reactor::Color as EngineColor;

use crate::Theme;
use crate::windows::appearance::Appearance;

thread_local! {
    static OWN: RefCell<Theme> = const { RefCell::new(Theme::new()) };
    /// Whether the theme has been taken into the application's resources.
    static TAKEN: Cell<bool> = const { Cell::new(false) };
}

/// From now the program's theme on this thread is `theme`.
pub(crate) fn state(theme: Theme) {
    OWN.set(theme);
    TAKEN.set(false);
}

/// Takes the program's theme into the application's resources, once: called as the first
/// drawing is made, when the application has launched and nothing is drawn yet.
pub(crate) fn take_in() {
    if TAKEN.replace(true) {
        return;
    }
    let markup = OWN.with_borrow(|own| (!own.is_empty()).then(|| own.markup()));
    if let Some(markup) = markup
        && let Err(refused) = windows_reactor::merge_resources(&markup)
    {
        crate::windows::told::refused("the program's theme", &refused);
    }
}

/// The program's own colour for the resource `key` as Windows draws now; none where it states
/// none, and none under a contrast theme, whose colours are hers.
pub(crate) fn colour(key: &str, appearance: Appearance) -> Option<EngineColor> {
    let dark = match appearance {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::Contrast(_) => return None,
    };
    OWN.with_borrow(|own| own.own(key, dark))
        .map(|color| EngineColor::argb(color.alpha, color.red, color.green, color.blue))
}
