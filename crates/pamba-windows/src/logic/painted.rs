//! When news may be drawn: as often as the window can paint what is drawn.

use std::time::{Duration, Instant};

/// How long news is drawn as it comes while nothing drawn has been painted: several short steps
/// one after another, each waiting on the one before, are shown by one frame.
const AT_ONCE: Duration = Duration::from_millis(50);

/// How long news waits for a frame once the window has nothing left to do before it: a window that
/// is not on the screen may paint none.
const AT_REST: Duration = Duration::from_millis(50);

/// How long news waits for a frame whatever else the window has to do.
const LONGEST: Duration = Duration::from_secs(2);

/// What news has drawn and the window has not painted.
///
/// Drawings made one after another leave the window no turn to paint any of them. It then shows
/// nothing new, however long that goes on, and holds everything each of them took out until it
/// paints: on a computer slower than the news, it stands still and grows until it ends.
#[derive(Debug, Default)]
pub struct Unpainted(Option<Since>);

#[derive(Clone, Copy, Debug)]
struct Since {
    /// When the first of it was drawn.
    drawn: Instant,
    /// When its frame is waited for no longer.
    until: Instant,
}

impl Unpainted {
    /// News is drawn at `now`. Gives whether it is the first since the window last painted, whose
    /// frame is to be listened for.
    pub fn drawn(&mut self, now: Instant) -> bool {
        let first = self.0.is_none();
        self.0.get_or_insert(Since {
            drawn: now,
            until: now + LONGEST,
        });
        first
    }

    /// At `now` the window has done all it had to do since the drawing, and waits for its frame.
    pub fn rests(&mut self, now: Instant) {
        if let Some(since) = &mut self.0 {
            since.until = since.until.min(now + AT_REST);
        }
    }

    /// The window has painted what was drawn.
    pub fn painted(&mut self) {
        self.0 = None;
    }

    /// How long news that has come waits at `now` before it is drawn, unless the window paints
    /// first: none where it is drawn now.
    pub fn wait(&mut self, now: Instant) -> Option<Duration> {
        let since = self.0?;
        if now.saturating_duration_since(since.drawn) < AT_ONCE {
            return None;
        }
        let left = since.until.saturating_duration_since(now);
        if left.is_zero() {
            // No frame came: the next drawing's is listened for anew.
            self.0 = None;
            return None;
        }
        Some(left)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{AT_ONCE, AT_REST, LONGEST, Unpainted};

    const SOON: Duration = Duration::from_millis(1);

    #[test]
    fn short_steps_are_drawn_as_they_come_and_one_frame_is_listened_for() {
        let (mut unpainted, now) = (Unpainted::default(), Instant::now());
        assert!(unpainted.drawn(now));
        assert_eq!(unpainted.wait(now + SOON), None);
        assert!(!unpainted.drawn(now + SOON));
        assert_eq!(unpainted.wait(now + AT_ONCE / 2), None);
    }

    #[test]
    fn news_waits_for_the_frame_of_a_drawing_the_window_is_long_about() {
        let (mut unpainted, now) = (Unpainted::default(), Instant::now());
        unpainted.drawn(now);
        assert_eq!(
            unpainted.wait(now + AT_ONCE),
            Some(LONGEST.saturating_sub(AT_ONCE))
        );
        unpainted.painted();
        assert_eq!(unpainted.wait(now + AT_ONCE), None);
        assert!(unpainted.drawn(now + AT_ONCE), "the next frame is another");
    }

    #[test]
    fn a_window_that_paints_nothing_holds_no_news_for_long() {
        let (mut unpainted, now) = (Unpainted::default(), Instant::now());
        unpainted.drawn(now);
        unpainted.rests(now + AT_ONCE);
        assert_eq!(unpainted.wait(now + AT_ONCE), Some(AT_REST));
        assert_eq!(unpainted.wait(now + AT_ONCE + AT_REST), None);
        assert!(unpainted.drawn(now + AT_ONCE + AT_REST));

        // One that never comes to rest holds it no longer than the longest.
        assert_eq!(unpainted.wait(now + AT_ONCE + AT_REST + LONGEST), None);
    }
}
