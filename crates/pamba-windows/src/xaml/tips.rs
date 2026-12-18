//! A teaching tip as wide as its content, up to its window's room. Windows' template caps the width
//! and height of two grids, `TailOcclusionGrid` and the grid round it, by its theme's
//! `TeachingTipMaxWidth` and `TeachingTipMaxHeight` (`TeachingTip.xaml` 282 and 297 at
//! `microsoft-ui-xaml` 7cc6dcc). The tip takes its template's root out of its own tree as the
//! template is applied, and puts it in its popup only while it is open (`TeachingTip.cpp` 60, 76
//! and 934): the grids are reached there, in the open popup that shows the tip's own content, and
//! the room is set on them as the tip opens, after the frame that opens it, and whenever its window
//! changes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_core::{EventRevoker, Interface as _, Weak};

use super::bindings::{
    Border, ContentControl, ContentPresenter, DependencyObject, FrameworkElement, Size,
    TeachingTip, UIElement, VisualTreeHelper,
};
use super::{after_frame, open_popups, root, tagged, walk_from, when_reached};

/// The name Windows' template gives the presenter of the tip's content.
const PRESENTER: &str = "MainContentPresenter";

/// The name Windows' template gives the inner of the two grids it caps.
const CAPPED: &str = "TailOcclusionGrid";

/// How far an untargeted tip stands from each edge of its window (`TeachingTip.h` 310 at
/// `microsoft-ui-xaml` 7cc6dcc), in effective pixels.
const EDGE: f64 = 24.0;

/// A tip heard: the tip, and the hearing of its window's changes, which stops as the entry goes.
struct Heard {
    tip: Weak<TeachingTip>,
    _changed: EventRevoker,
}

thread_local! {
    /// Each tip heard, by the tag of the border it is drawn in.
    static TIPS: RefCell<HashMap<Rc<str>, Heard>> = RefCell::new(HashMap::new());
}

/// Writes its window's room into the tip drawn in the border tagged `tag`, and hears its window's
/// changes from then on: once the window's root is known, since the border is found from it. Does
/// nothing where the tip is not in the window's content by then.
pub(crate) fn widen(tag: Rc<str>) {
    if root().is_none() {
        when_reached(move || widen(tag));
        return;
    }
    if TIPS.with_borrow(|tips| !tips.contains_key(&tag)) {
        let Some(tip) = tagged(&tag)
            .and_then(|border| border.cast::<Border>().ok())
            .and_then(|border| border.Child().ok())
            .and_then(|child| child.cast::<TeachingTip>().ok())
        else {
            return;
        };
        let Some(window) = tip
            .cast::<UIElement>()
            .ok()
            .and_then(|tip| tip.XamlRoot().ok())
        else {
            return;
        };
        // XAML raises the change on the window's thread; its handler must still be sendable.
        let heard = tag.to_string();
        let Ok(changed) = window.Changed(move |_, _| write(&heard)) else {
            return;
        };
        let Ok(weak) = tip.downgrade() else {
            return;
        };
        TIPS.with_borrow_mut(|tips| {
            tips.insert(
                Rc::clone(&tag),
                Heard {
                    tip: weak,
                    _changed: changed,
                },
            );
        });
    }
    write(&tag);
    // A drawing that opens the tip has its popup show the tip's content by the next frame.
    after_frame(move || write(&tag));
}

/// The tip drawn in the border tagged `tag` is gone: its window is heard no more.
pub(crate) fn gone(tag: &str) {
    // The thread's state can be gone as the window's thread ends.
    let _ = TIPS.try_with(|tips| tips.borrow_mut().remove(tag));
}

/// Sets its window's room as the widest and tallest of the tip's two capped grids, where the tip is
/// heard and open and its window has a room.
fn write(tag: &str) {
    let Some(tip) = TIPS.with_borrow(|tips| tips.get(tag).and_then(|heard| heard.tip.upgrade()))
    else {
        return;
    };
    let Some(window) = tip
        .cast::<UIElement>()
        .ok()
        .and_then(|tip| tip.XamlRoot().ok())
    else {
        return;
    };
    let Some((across, down)) = window.Size().ok().and_then(room) else {
        return;
    };
    let Ok(content) = tip.cast::<ContentControl>().and_then(|tip| tip.Content()) else {
        return;
    };
    // The open popup whose presenter shows this tip's content is this tip's.
    let shows_this = |element: &DependencyObject| {
        element
            .cast::<ContentPresenter>()
            .ok()
            .filter(|presenter| {
                presenter
                    .cast::<FrameworkElement>()
                    .and_then(|named| named.Name())
                    .is_ok_and(|name| name == PRESENTER)
            })
            .and_then(|presenter| presenter.Content().ok())
            .filter(|shown| *shown == content)
    };
    let Some(shown) = open_popups(&window)
        .into_iter()
        .map(|(shown, _)| shown)
        .find(|shown| walk_from(shown.clone(), &shows_this).is_some())
    else {
        return;
    };
    let inner = walk_from(shown, |element| {
        element
            .cast::<FrameworkElement>()
            .ok()
            .filter(|grid| grid.Name().is_ok_and(|name| name == CAPPED))
    });
    let Some(inner) = inner else {
        return;
    };
    let outer = inner
        .cast::<DependencyObject>()
        .ok()
        .and_then(|inner| VisualTreeHelper::GetParent(&inner).ok())
        .and_then(|outer| outer.cast::<FrameworkElement>().ok());
    for grid in std::iter::once(inner).chain(outer) {
        // A grid that refuses keeps the theme's cap, which still shows the tip.
        let _ = grid.SetMaxWidth(across);
        let _ = grid.SetMaxHeight(down);
    }
}

/// The room a tip has in a window of `size`: across and down, less the tip's distance from each
/// edge. None where the window has no room yet, as before it is laid out: a cap of nothing would
/// show the tip empty.
fn room(size: Size) -> Option<(f64, f64)> {
    let across = f64::from(size.Width) - 2.0 * EDGE;
    let down = f64::from(size.Height) - 2.0 * EDGE;
    (across.is_finite() && down.is_finite() && across > 0.0 && down > 0.0).then_some((across, down))
}

#[cfg(test)]
mod tests {
    use super::{Size, room};

    #[test]
    fn a_window_gives_its_size_less_the_tip_distance_from_each_edge() {
        let size = Size {
            Width: 1366.0,
            Height: 768.0,
        };
        assert_eq!(room(size), Some((1318.0, 720.0)));
    }

    #[test]
    fn a_window_with_no_room_across_or_down_gives_none() {
        for (width, height) in [
            (0.0, 768.0),
            (1366.0, 48.0),
            (48.0, 48.0),
            (f32::NAN, 768.0),
        ] {
            let size = Size {
                Width: width,
                Height: height,
            };
            assert_eq!(room(size), None, "{width} x {height}");
        }
    }
}
