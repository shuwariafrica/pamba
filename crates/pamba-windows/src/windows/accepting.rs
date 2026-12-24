//! The views a thing she carries can be dropped on, each known by where it stands in the window.
//!
//! A view that accepts registers its element while it is drawn. When she lets go of what she
//! carries, the smallest accepting view under the pointer is asked whether it takes it.

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use windows_core::IInspectable;
use windows_reactor::Setting;

use crate::windows::drawn::{bindings, element};

/// What a view that accepts makes of a thing dropped on it at a place of it: what is done
/// where it takes it.
pub(crate) type Takes = Rc<dyn Fn(&dyn Any, crate::view::Landed) -> Option<Box<dyn FnOnce()>>>;

/// What a view she may drop a thing on asks of its element.
#[derive(Clone)]
pub(crate) struct Accepting {
    pub(crate) takes: Takes,
    /// Whether the view is a plan, which is told a place in its own units.
    pub(crate) plan: bool,
}

impl PartialEq for Accepting {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.takes, &other.takes) && self.plan == other.plan
    }
}

/// A view that accepts, while it is drawn.
pub(crate) struct Target {
    element: bindings::UIElement,
    takes: RefCell<Takes>,
    plan: bool,
}

thread_local! {
    /// The views of this thread's window that accept, the latest drawn last.
    static TARGETS: RefCell<Vec<Weak<Target>>> = const { RefCell::new(Vec::new()) };
}

impl Target {
    /// Where the view stands in the window: its left, top, width and height.
    fn stands(&self) -> Option<(f64, f64, f64, f64)> {
        let corner = self
            .element
            .TransformToVisual(None)
            .and_then(|to_window| to_window.TransformPoint(bindings::Point { X: 0.0, Y: 0.0 }))
            .ok()?;
        let size = self.element.ActualSize().ok()?;
        Some((
            f64::from(corner.X),
            f64::from(corner.Y),
            f64::from(size.X),
            f64::from(size.Y),
        ))
    }
}

impl Target {
    /// A place of the window in the view's own measure: effective pixels from its corner, and
    /// for a plan its units as it stands in view now.
    fn measure(&self, corner: (f64, f64), at: (f64, f64)) -> (f64, f64) {
        let within = (at.0 - corner.0, at.1 - corner.1);
        if !self.plan {
            return within;
        }
        windows_core::Interface::cast::<IInspectable>(&self.element)
            .ok()
            .and_then(|panel| crate::windows::plan::unit_at(&panel, within))
            .unwrap_or(within)
    }
}

/// She let go of `carried` with her pointer at `at` in the window and the carried view's own
/// top left corner at `corner`: the smallest accepting view under the pointer that takes it
/// does what it makes of it. Says whether any took it.
pub(crate) fn dropped(carried: &dyn Any, at: (f64, f64), corner: (f64, f64)) -> bool {
    let targets: Vec<Rc<Target>> = TARGETS.with_borrow_mut(|targets| {
        targets.retain(|target| target.strong_count() > 0);
        targets.iter().filter_map(Weak::upgrade).collect()
    });
    let mut under: Vec<(f64, Box<dyn FnOnce()>)> = targets
        .iter()
        .filter_map(|target| {
            let (left, top, width, height) = target.stands()?;
            let inside = at.0 >= left && at.0 < left + width && at.1 >= top && at.1 < top + height;
            if !inside {
                return None;
            }
            let takes = Rc::clone(&target.takes.borrow());
            let landed = crate::view::Landed {
                corner: target.measure((left, top), corner),
                pointer: target.measure((left, top), at),
            };
            takes(carried, landed).map(|taken| (width * height, taken))
        })
        .collect();
    // A view inside another is the smaller, and is what she aimed at.
    under.sort_by(|one, other| one.0.total_cmp(&other.0));
    match under.into_iter().next() {
        Some((_, taken)) => {
            taken();
            true
        }
        None => false,
    }
}

impl Setting for Accepting {
    type Held = Option<Rc<Target>>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let target = Rc::new(Target {
            element: element(native)?,
            takes: RefCell::new(Rc::clone(&self.takes)),
            plan: self.plan,
        });
        TARGETS.with_borrow_mut(|targets| targets.push(Rc::downgrade(&target)));
        Some(target)
    }

    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        match held {
            Some(target) if target.plan == self.plan => {
                target.takes.replace(Rc::clone(&self.takes));
                Some(target)
            }
            _ => self.apply(native),
        }
    }
}
