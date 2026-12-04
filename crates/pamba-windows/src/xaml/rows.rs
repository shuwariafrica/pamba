//! What the layer writes on a row of acts once its drawing stands: what the reactor does not carry.
//! The row is found again by its tag at each write, so that no native object outlives the drawing
//! that found it.

use std::collections::HashMap;
use std::rc::Rc;

use windows_core::Interface as _;

use super::bindings::{AppBarButton, CommandBar, CommandBarDefaultLabelPosition};
use super::tagged;

/// Writes on the row tagged `tag` each act's words beside its sign and the order `orders` gives it
/// by its words, Windows' 0 for an act it does not name, and with `refold` has Windows fold the
/// row again from all its acts: once the window's root is known, since the row is found from it.
/// Does nothing where the row is not in the window's content.
pub(crate) fn fold(tag: &str, orders: &HashMap<Rc<str>, u16>, refold: bool) {
    if super::root().is_none() {
        let (tag, orders) = (tag.to_owned(), orders.clone());
        super::when_reached(move || fold(&tag, &orders, refold));
        return;
    }
    let Some(row) = tagged(tag).and_then(|row| row.cast::<CommandBar>().ok()) else {
        return;
    };
    // Where XAML refuses a write, the row keeps Windows' own for it: its words beneath its signs,
    // an act's fold by its place.
    let _ = row.SetDefaultLabelPosition(CommandBarDefaultLabelPosition::Right);
    if let Ok(acts) = row.PrimaryCommands() {
        for act in acts
            .into_iter()
            .filter_map(|act| act.cast::<AppBarButton>().ok())
        {
            let order = act
                .Label()
                .ok()
                .and_then(|words| orders.get(&*words.to_string_lossy()).copied())
                .unwrap_or(0);
            let _ = act.SetDynamicOverflowOrder(i32::from(order));
        }
    }
    if refold {
        // Turning the fold off and on has Windows put every act back and fold again
        // (`CommandBar_Partial.cpp` 214-221 at `microsoft-ui-xaml` 7cc6dcc).
        let _ = row.SetIsDynamicOverflowEnabled(false);
        let _ = row.SetIsDynamicOverflowEnabled(true);
    }
}
