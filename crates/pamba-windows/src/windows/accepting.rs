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

/// What a view that accepts makes of a thing dropped on it: what is done where it takes it.
pub(crate) type Takes = Rc<dyn Fn(&dyn Any) -> Option<Box<dyn FnOnce()>>>;

/// What a view she may drop a thing on asks of its element.
#[derive(Clone)]
pub(crate) struct Accepting(pub(crate) Takes);

impl PartialEq for Accepting {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A view that accepts, while it is drawn.
pub(crate) struct Target {
    element: bindings::UIElement,
    takes: RefCell<Takes>,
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

/// She let go of `carried` at `at` in the window: the smallest accepting view there that takes
/// it does what it makes of it. Says whether any took it.
pub(crate) fn dropped(carried: &dyn Any, at: (f64, f64)) -> bool {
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
            takes(carried).map(|taken| (width * height, taken))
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
            takes: RefCell::new(Rc::clone(&self.0)),
        });
        TARGETS.with_borrow_mut(|targets| targets.push(Rc::downgrade(&target)));
        Some(target)
    }

    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(target) = held else {
            return self.apply(native);
        };
        target.takes.replace(Rc::clone(&self.0));
        Some(target)
    }
}
