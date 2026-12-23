//! When a pointer held down on a view has become a drag, and what the program is told of it.
//!
//! A press and a drag begin alike. The pointer is a drag's once it has moved further from where it
//! went down than Windows' own slack for a press, and until then nothing is told: let go inside
//! the slack, it was a press, and whatever the view does with a press is done.

use crate::view::{Drag, DragPhase};

/// How far a pointer moves from where it went down, in effective pixels, before its press is a
/// drag: Windows' own slack for a mouse.
pub const SLACK: f64 = 4.0;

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
    use super::{Hold, SLACK};
    use crate::view::DragPhase;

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
