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

/// What a view that accepts answers of a thing carried over it at a place of it.
pub(crate) struct Offered {
    /// What is done where she lets go there; none where the thing cannot stand there.
    pub(crate) does: Option<Box<dyn FnOnce()>>,
    /// Where in the view the thing would stand, in the view's own measure.
    pub(crate) stands: Option<(f64, f64, f64, f64)>,
    /// What is said beside her hand.
    pub(crate) says: Option<Box<str>>,
    /// Whether the view says that the thing cannot stand there.
    pub(crate) refused: bool,
}

/// What a view that accepts makes of a thing carried over it or dropped on it at a place of
/// it; nothing where the thing is none of its business.
pub(crate) type Takes = Rc<dyn Fn(&dyn Any, crate::view::Landed) -> Option<Offered>>;

/// A room of the window: its left, top, width and height, in effective pixels.
type Room = (f64, f64, f64, f64);

/// What the place under her hand answers of what she carries.
pub(crate) struct Over {
    /// The room the thing would stand in, in the window: its left, top, width and height.
    pub(crate) room: (f64, f64, f64, f64),
    /// What is said beside her hand.
    pub(crate) says: Option<Box<str>>,
    /// Whether the place says that the thing cannot stand there.
    pub(crate) refused: bool,
    /// Whether the place said where in it the thing would stand, and the room is that.
    pub(crate) placed: bool,
    /// What is done where she lets go there.
    does: Option<Box<dyn FnOnce()>>,
}

impl Over {
    /// She has let go there: what the place makes of the thing is done. Says whether the
    /// place took it.
    pub(crate) fn taken(self) -> bool {
        match self.does {
            Some(does) => {
                does();
                true
            }
            None => false,
        }
    }
}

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
        let size = self.element.ActualSize().ok()?;
        // A thing of a scene stands where the scene draws it, which Windows does not know.
        let own = (f64::from(size.X), f64::from(size.Y));
        if let Some(room) = crate::windows::composed::stage::on_glass(&self.element, own) {
            return Some(room);
        }
        let corner = self
            .element
            .TransformToVisual(None)
            .and_then(|to_window| to_window.TransformPoint(bindings::Point { X: 0.0, Y: 0.0 }))
            .ok()?;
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

impl Target {
    /// The room `stands` of the view, given in the view's own measure, as it lies in the
    /// window, where the view's own corner stands at `corner` and it is `size` large: no
    /// further than the view itself reaches.
    fn room(
        &self,
        corner: (f64, f64),
        size: (f64, f64),
        stands: (f64, f64, f64, f64),
    ) -> (f64, f64, f64, f64) {
        let within = if self.plan {
            windows_core::Interface::cast::<IInspectable>(&self.element)
                .ok()
                .and_then(|panel| crate::windows::plan::room_of(&panel, stands))
                .unwrap_or(stands)
        } else {
            stands
        };
        let left = within.0.clamp(0.0, size.0);
        let top = within.1.clamp(0.0, size.1);
        let right = (within.0 + within.2).clamp(left, size.0);
        let bottom = (within.1 + within.3).clamp(top, size.1);
        (corner.0 + left, corner.1 + top, right - left, bottom - top)
    }
}

/// She carries `carried` with her pointer at `at` in the window and the carried view's own top
/// left corner at `corner`: what the smallest accepting view under the pointer answers that
/// has an answer. A view for which the thing is none of its business leaves it to the next
/// larger one.
pub(crate) fn over(carried: &dyn Any, at: (f64, f64), corner: (f64, f64)) -> Option<Over> {
    let targets: Vec<Rc<Target>> = TARGETS.with_borrow_mut(|targets| {
        targets.retain(|target| target.strong_count() > 0);
        targets.iter().filter_map(Weak::upgrade).collect()
    });
    let mut under: Vec<(Room, &Rc<Target>)> = targets
        .iter()
        .filter_map(|target| {
            let stands = target.stands()?;
            let (left, top, width, height) = stands;
            let inside = at.0 >= left && at.0 < left + width && at.1 >= top && at.1 < top + height;
            inside.then_some((stands, target))
        })
        .collect();
    // A view inside another is the smaller, and is what she aimed at.
    under.sort_by(|(one, _), (other, _)| (one.2 * one.3).total_cmp(&(other.2 * other.3)));
    under.into_iter().find_map(|(stands, target)| {
        let (left, top, width, height) = stands;
        let takes = Rc::clone(&target.takes.borrow());
        let landed = crate::view::Landed {
            corner: target.measure((left, top), corner),
            pointer: target.measure((left, top), at),
        };
        let offered = takes(carried, landed)?;
        let room = match offered.stands {
            Some(room) => target.room((left, top), (width, height), room),
            None => stands,
        };
        Some(Over {
            room,
            says: offered.says,
            refused: offered.refused,
            placed: offered.stands.is_some(),
            does: offered.does,
        })
    })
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
