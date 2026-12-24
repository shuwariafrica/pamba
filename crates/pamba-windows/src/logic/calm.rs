//! Whether what the window moves by itself moves at a drawing: the rule, with no platform in
//! it.
//!
//! A change that is seen to travel is noticed where a change of colour at the edge of sight is
//! missed. That holds while there is one change to follow. Where a program draws many times a
//! second, as a board of live figures does, every travel is begun before the last has ended:
//! nothing is noticed for the movement, the window is restless for whoever works before it all
//! day, and each travel costs a processor that draws in software more than the drawing itself.
//! So what the window moves by itself, it moves only while the drawings come at a rate an eye
//! follows. What a program says of a view's movement is done whatever the rate.

use std::collections::VecDeque;
use std::time::Duration;

/// How many drawings within [`OVER`] an eye follows the movements of.
pub const FOLLOWED: usize = 3;

/// The time over which drawings are counted.
pub const OVER: Duration = Duration::from_secs(1);

/// The drawings of a window in the time just past.
#[derive(Clone, Debug, Default)]
pub struct Calm {
    /// When each drawing of the last [`OVER`] began, the oldest first.
    drawn: VecDeque<Duration>,
}

impl Calm {
    /// A drawing begins at `at`, counted from any moment that stands: whether what the window
    /// moves by itself moves at this drawing. It does while no more than [`FOLLOWED`]
    /// drawings, this one among them, have begun within [`OVER`].
    pub fn drawing(&mut self, at: Duration) -> bool {
        while self
            .drawn
            .front()
            .is_some_and(|first| at.saturating_sub(*first) >= OVER)
        {
            self.drawn.pop_front();
        }
        self.drawn.push_back(at);
        // No more is kept than tells calm from busy.
        while self.drawn.len() > FOLLOWED + 1 {
            self.drawn.pop_front();
        }
        self.drawn.len() <= FOLLOWED
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Calm;

    const fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn what_changes_now_and_then_moves() {
        let mut calm = Calm::default();
        // An order every two seconds, for a minute.
        assert!((0..30).all(|turn| calm.drawing(at(2000 * turn))));
        // A press, what it brings, and what that brings, one after another.
        let mut calm = Calm::default();
        assert!(calm.drawing(at(0)));
        assert!(calm.drawing(at(16)));
        assert!(calm.drawing(at(40)));
    }

    #[test]
    fn what_changes_ten_times_a_second_stands_at_once_until_it_is_calmer() {
        let mut calm = Calm::default();
        let moved: Vec<bool> = (0..30).map(|turn| calm.drawing(at(100 * turn))).collect();
        // The first three move, and nothing after them while the readings keep coming.
        assert_eq!(moved.iter().filter(|moved| **moved).count(), 3);
        assert!(moved[..3].iter().all(|moved| *moved));
        // A second after the last of them, what changes moves again.
        assert!(!calm.drawing(at(3000)));
        assert!(!calm.drawing(at(3100)));
        assert!(calm.drawing(at(4100)));
    }

    #[test]
    fn a_drawing_just_a_second_after_another_is_not_counted_with_it() {
        let mut calm = Calm::default();
        for turn in 0..3 {
            assert!(calm.drawing(at(turn)));
        }
        assert!(!calm.drawing(at(999)));
        assert!(calm.drawing(at(1999)));
    }
}
