//! When a pointer held down on a view has become a drag, and what the program is told of it.
//!
//! A press and a drag begin alike. The pointer is a drag's once it has moved further from where it
//! went down than Windows' own slack for a press, and until then nothing is told: let go inside
//! the slack, it was a press, and whatever the view does with a press is done.

use crate::view::{Drag, DragPhase};

/// How far a pointer moves from where it went down, in effective pixels, before its press is a
/// drag: Windows' own slack for a mouse.
pub const SLACK: f64 = 4.0;

/// How long a finger rests on a view before its moving takes the view: Windows' own measure
/// for a finger that takes hold of a thing.
pub const REST: std::time::Duration = std::time::Duration::from_millis(300);

/// What a pointer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pointer {
    /// A mouse or a touchpad.
    Mouse,
    /// A pen.
    Pen,
    /// A finger on the screen.
    Finger,
}

/// Whether a pointer that went down on a view and moved past the slack after `rested` takes the
/// view, or moves what the view stands in. A mouse and a pen take it at once. A finger takes it
/// only once it has rested there, as on every screen she touches: a finger that moves at once
/// is moving through what she sees, and a view she can move must not catch it.
#[must_use]
pub fn takes(by: Pointer, rested: std::time::Duration) -> bool {
    match by {
        Pointer::Mouse | Pointer::Pen => true,
        Pointer::Finger => rested >= REST,
    }
}

/// A pointer held down on a view she may move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// Where in the view she took hold, from its top left corner.
    from: (f64, f64),
    /// Where the pointer stood in the window as she took hold.
    down: (f64, f64),
    began: bool,
}

impl Hold {
    /// A pointer gone down at `from` in the view, which is `down` in the window.
    #[must_use]
    pub const fn new(from: (f64, f64), down: (f64, f64)) -> Self {
        Self {
            from,
            down,
            began: false,
        }
    }

    /// Whether the hold has become a drag.
    #[must_use]
    pub const fn began(&self) -> bool {
        self.began
    }

    fn at(&self, phase: DragPhase, now: (f64, f64)) -> Drag {
        Drag {
            phase,
            from: self.from,
            by: (now.0 - self.down.0, now.1 - self.down.1),
        }
    }

    /// The pointer has moved to `now` in the window: what the program is told, in order. The
    /// move that takes it past the slack tells that the drag began where she took hold, and then
    /// where it has come to.
    pub fn moved(&mut self, now: (f64, f64)) -> [Option<Drag>; 2] {
        if !(now.0.is_finite() && now.1.is_finite()) {
            return [None, None];
        }
        if self.began {
            return [Some(self.at(DragPhase::Moved, now)), None];
        }
        let far = (now.0 - self.down.0).hypot(now.1 - self.down.1) > SLACK;
        if !far {
            return [None, None];
        }
        self.began = true;
        [
            Some(self.at(DragPhase::Began, self.down)),
            Some(self.at(DragPhase::Moved, now)),
        ]
    }

    /// She let go at `now` in the window, or, with `let_go` false, Windows took the pointer away:
    /// what the program is told, which is nothing where the hold never became a drag.
    #[must_use]
    pub fn ended(self, now: Option<(f64, f64)>, let_go: bool) -> Option<Drag> {
        if !self.began {
            return None;
        }
        let now = now
            .filter(|now| now.0.is_finite() && now.1.is_finite())
            .unwrap_or(self.down);
        Some(if let_go {
            self.at(DragPhase::Ended, now)
        } else {
            // What she moved goes back where it stood.
            self.at(DragPhase::Cancelled, self.down)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Hold, Pointer, REST, SLACK, takes};
    use crate::view::DragPhase;

    #[test]
    fn a_finger_takes_a_view_only_after_resting_on_it_and_a_mouse_and_a_pen_at_once() {
        assert!(takes(Pointer::Mouse, Duration::ZERO));
        assert!(takes(Pointer::Pen, Duration::ZERO));
        assert!(!takes(Pointer::Finger, Duration::ZERO));
        assert!(!takes(Pointer::Finger, Duration::from_millis(299)));
        assert!(takes(Pointer::Finger, REST));
    }

    #[test]
    fn a_pointer_let_go_inside_the_slack_was_a_press_and_tells_nothing() {
        let mut hold = Hold::new((5.0, 5.0), (100.0, 100.0));
        assert_eq!(hold.moved((100.0 + SLACK, 100.0)), [None, None]);
        assert!(!hold.began());
        assert_eq!(hold.ended(Some((101.0, 100.0)), true), None);
    }

    #[test]
    fn the_move_past_the_slack_begins_where_she_took_hold_and_then_tells_how_far() {
        let mut hold = Hold::new((5.0, 7.0), (100.0, 100.0));
        let [began, moved] = hold.moved((110.0, 103.0));
        let (began, moved) = (began.map(|drag| (drag.phase, drag.from, drag.by)), moved);
        assert_eq!(began, Some((DragPhase::Began, (5.0, 7.0), (0.0, 0.0))));
        assert_eq!(
            moved.map(|drag| (drag.phase, drag.by)),
            Some((DragPhase::Moved, (10.0, 3.0)))
        );
        // Once begun, every move is told, a move back inside the slack among them.
        let [again, none] = hold.moved((101.0, 100.0));
        assert_eq!(
            again.map(|drag| (drag.phase, drag.by)),
            Some((DragPhase::Moved, (1.0, 0.0)))
        );
        assert_eq!(none, None);
    }

    #[test]
    fn a_drag_ends_where_she_let_go_and_goes_back_where_windows_took_it_away() {
        let mut hold = Hold::new((0.0, 0.0), (10.0, 10.0));
        let _ = hold.moved((30.0, 10.0));
        assert_eq!(
            hold.ended(Some((40.0, 12.0)), true)
                .map(|drag| (drag.phase, drag.by)),
            Some((DragPhase::Ended, (30.0, 2.0)))
        );
        assert_eq!(
            hold.ended(Some((40.0, 12.0)), false)
                .map(|drag| (drag.phase, drag.by)),
            Some((DragPhase::Cancelled, (0.0, 0.0)))
        );
    }

    #[test]
    fn a_place_that_is_no_number_moves_nothing() {
        let mut hold = Hold::new((0.0, 0.0), (10.0, 10.0));
        assert_eq!(hold.moved((f64::NAN, 10.0)), [None, None]);
        let _ = hold.moved((30.0, 10.0));
        assert_eq!(
            hold.ended(Some((f64::INFINITY, 0.0)), true)
                .map(|drag| drag.by),
            Some((0.0, 0.0))
        );
    }
}
