//! What time it is for what a window shows of time, and how a movement goes from one place to
//! another: the rules, with no platform in them.

use std::cell::Cell;
use std::time::{Duration, Instant, SystemTime};

thread_local! {
    /// The time a test has set, in place of the computer's.
    static SET: Cell<Option<SystemTime>> = const { Cell::new(None) };
    /// The time the program said it was, and the instant of the computer's steady clock at
    /// which it said so.
    static SAID: Cell<Option<(SystemTime, Instant)>> = const { Cell::new(None) };
    /// How far a moment shown as passed has been found to lie after the time it is.
    static BEHIND: Cell<Behind> = const { Cell::new(Behind::Unseen) };
}

/// What is known of the time it is against the moments the window is given.
#[derive(Clone, Copy)]
enum Behind {
    /// Nothing says that the clocks stand apart.
    Unseen,
    /// A moment shown as passed lay this far after now, at the furthest.
    Found(Duration),
    /// It was found and has been told: it is not told again until the time is said.
    Told,
}

/// A moment shown as passed lay `by` after the time it is.
fn found(by: Duration) {
    if by <= APART {
        return;
    }
    match BEHIND.get() {
        Behind::Unseen => BEHIND.set(Behind::Found(by)),
        Behind::Found(kept) if kept < by => BEHIND.set(Behind::Found(by)),
        Behind::Found(_) | Behind::Told => {}
    }
}

/// The time it is: what a test has set; else the time the program said it was, gone on by the
/// computer's steady clock since, which neither a change of the computer's date nor its sleep
/// disturbs; else the computer's own.
#[must_use]
pub fn now() -> SystemTime {
    if let Some(set) = SET.get() {
        return set;
    }
    match SAID.get() {
        Some((said, at)) => said + at.elapsed(),
        None => SystemTime::now(),
    }
}

/// From now it is `time` on this thread, until it is set again; with none, the computer's.
pub fn set(time: Option<SystemTime>) {
    SET.set(time);
}

/// The program says that it is `time` now: what shows time on this thread runs from there.
pub fn say(time: SystemTime) {
    SAID.set(Some((time, Instant::now())));
    BEHIND.set(Behind::Unseen);
}

/// How long it is from `one` to `other`; nought where `other` is not after `one`.
#[must_use]
pub fn between(one: SystemTime, other: SystemTime) -> Duration {
    other.duration_since(one).unwrap_or(Duration::ZERO)
}

/// How far two clocks may stand apart before a moment that lies after now is taken for a sign
/// that they do: computers that keep their time from a network stand within a second or two.
pub const APART: Duration = Duration::from_secs(5);

/// How long it is since `began`, by the time it is. A moment that has passed cannot lie after
/// now: where `began` does, by more than [`APART`], the clock the program's times come from
/// and the clock that says what time it is here stand apart, and how far is kept for
/// [`behind`].
#[must_use]
pub fn since(began: SystemTime) -> Duration {
    match now().duration_since(began) {
        Ok(passed) => passed,
        Err(after) => {
            found(after.duration());
            Duration::ZERO
        }
    }
}

/// How long it is until `ends`, of a stretch that lasts `lasts`. More cannot be left of a
/// stretch than the whole of it: where more is, by more than [`APART`], the clocks stand
/// apart, as for [`since`].
#[must_use]
pub fn until(ends: SystemTime, lasts: Duration) -> Duration {
    let left = between(now(), ends);
    if let Some(by) = left.checked_sub(lasts) {
        found(by);
    }
    left
}

/// The furthest the time it is has been found behind the program's own moments, the first
/// time this is asked after it was found: it is told once, until the program says the time.
#[must_use]
pub fn behind() -> Option<Duration> {
    match BEHIND.get() {
        Behind::Found(by) => {
            BEHIND.set(Behind::Told);
            Some(by)
        }
        Behind::Unseen | Behind::Told => None,
    }
}

/// How a movement gets from where it begins to where it ends, as shares of the way by shares of
/// the time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gait {
    /// By a curve whose two handles are at `(x1, y1)` and `(x2, y2)`, as a designer writes one.
    Curve(f64, f64, f64, f64),
    /// As a spring: at a damping of 1 it comes straight to rest, and the less, the further it
    /// goes past and comes back.
    Spring(f64),
}

impl Gait {
    /// Quick to begin and gentle to rest: how things move here unless a program says otherwise.
    pub const SETTLES: Self = Self::Curve(0.2, 0.0, 0.0, 1.0);

    /// How much of the way has been made at `through` of the time, each from 0 to 1. A spring
    /// goes past the whole and comes back to it.
    #[must_use]
    pub fn share(self, through: f64) -> f64 {
        if through.is_nan() || through <= 0.0 {
            return 0.0;
        }
        if through >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Curve(x1, y1, x2, y2) => {
                let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
                let along = |t: f64, one: f64, two: f64| {
                    let back = 1.0 - t;
                    3.0 * back * back * t * one + 3.0 * back * t * t * two + t * t * t
                };
                // The curve's own measure at which it stands `through` across: found by halves,
                // since across it never turns back.
                let (mut low, mut high) = (0.0_f64, 1.0_f64);
                for _ in 0..24 {
                    let middle = f64::midpoint(low, high);
                    if along(middle, x1, x2) < through {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                along(f64::midpoint(low, high), y1, y2)
            }
            Self::Spring(damping) => {
                let damping = if damping.is_finite() {
                    damping.clamp(0.1, 1.0)
                } else {
                    1.0
                };
                // Sized so that what is left of the way at the end is less than a hundredth.
                let straight = damping > 0.999;
                let decay = if straight { 8.0 } else { 5.0 } * through;
                if straight {
                    1.0 - (1.0 + decay) * (-decay).exp()
                } else {
                    let swing = decay / damping * (1.0 - damping * damping).sqrt();
                    1.0 - (-decay).exp()
                        * (swing.cos() + damping / (1.0 - damping * damping).sqrt() * swing.sin())
                }
            }
        }
    }
}

/// How far along its way a thing that rises is highest: two fifths. A hand lifts a thing quickly
/// and sets it down slowly, and a thing still rising as it passes over what stands between
/// reads as thrown.
pub const CREST: f64 = 0.4;

/// How much of its rise a way that rises has at `share` of the way: none where it sets out and
/// none where it lands, all of it at [`CREST`], with a longer coming down than going up. It
/// is reckoned by how far along the way the thing is, and not by the time, so that a thing
/// which goes quickly at first is also quickly up, and one that comes gently to rest is set
/// down gently.
///
/// ```
/// use pamba_windows::logic::moment::{CREST, risen};
///
/// assert_eq!(risen(0.0), 0.0);
/// assert_eq!(risen(CREST), 1.0);
/// assert_eq!(risen(1.0), 0.0);
/// // Up sooner than down: higher a fifth of the way along than a fifth from its end.
/// assert!(risen(0.2) > risen(0.8) && risen(0.8) > 0.5);
/// // A spring that goes past its place does not dip beneath the ground it lands on.
/// assert_eq!(risen(1.1), 0.0);
/// ```
#[must_use]
pub fn risen(share: f64) -> f64 {
    if share.is_nan() {
        return 0.0;
    }
    let share = share.clamp(0.0, 1.0);
    // From the crest, how far towards the end it is on, of that side's whole.
    let off = if share <= CREST {
        (CREST - share) / CREST
    } else {
        (share - CREST) / (1.0 - CREST)
    };
    1.0 - off * off
}

#[cfg(test)]
mod tests {
    use super::{Gait, behind, between, now, say, set, since, until};
    use std::time::{Duration, SystemTime};

    #[test]
    fn it_is_the_time_the_program_said_and_goes_on_from_there() {
        // The office's clock stands thirteen days ahead of this computer's.
        let office = SystemTime::now() + Duration::from_hours(13 * 24);
        say(office);
        let told = now();
        assert!(told >= office && told < office + Duration::from_secs(5));
        // An order sent a minute ago by the office's clock has waited a minute.
        let waited = since(office - Duration::from_mins(1));
        assert!(waited >= Duration::from_mins(1) && waited < Duration::from_secs(65));
        assert_eq!(behind(), None);
        // What a test sets stands over what the program said.
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        set(Some(noon));
        assert_eq!(now(), noon);
        set(None);
    }

    #[test]
    fn a_moment_shown_as_passed_that_lies_after_now_says_the_clocks_stand_apart() {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        set(Some(noon));
        say(noon);
        // An order "sent" twenty minutes from now: this computer's clock is behind.
        assert_eq!(since(noon + Duration::from_mins(20)), Duration::ZERO);
        assert_eq!(behind(), Some(Duration::from_mins(20)));
        // Told once, however often it is found again, until the program says the time.
        assert_eq!(since(noon + Duration::from_mins(20)), Duration::ZERO);
        assert_eq!(behind(), None);
        say(noon);
        // A second or two is how far honest clocks stand apart.
        assert_eq!(since(noon + Duration::from_secs(2)), Duration::ZERO);
        assert_eq!(behind(), None);
        // A quarter of an hour of which twenty-five minutes are left.
        let quarter = Duration::from_mins(15);
        assert_eq!(
            until(noon + Duration::from_mins(25), quarter),
            Duration::from_mins(25)
        );
        assert_eq!(behind(), Some(Duration::from_mins(10)));
        say(noon);
        // What ends tomorrow of a stretch as long is as it should be.
        let day = Duration::from_hours(24);
        assert_eq!(until(noon + day, day), day);
        assert_eq!(behind(), None);
        set(None);
    }

    #[test]
    fn a_movement_begins_at_nought_and_ends_at_the_whole() {
        for gait in [
            Gait::SETTLES,
            Gait::Curve(0.0, 0.0, 1.0, 1.0),
            Gait::Spring(1.0),
            Gait::Spring(0.5),
        ] {
            assert!(gait.share(0.0).abs() < 1e-9, "{gait:?}");
            assert!((gait.share(1.0) - 1.0).abs() < 1e-9, "{gait:?}");
            assert!((gait.share(0.999) - 1.0).abs() < 0.01, "{gait:?}");
        }
    }

    #[test]
    fn a_straight_curve_runs_evenly_and_a_loose_spring_goes_past_and_comes_back() {
        let even = Gait::Curve(0.0, 0.0, 1.0, 1.0);
        assert!((even.share(0.3) - 0.3).abs() < 1e-3);
        let past = |gait: Gait| {
            (0..100)
                .map(|at| gait.share(f64::from(at) / 100.0))
                .fold(0.0_f64, f64::max)
        };
        assert!(past(Gait::Spring(0.4)) > 1.05);
        assert!(past(Gait::Spring(1.0)) <= 1.0);
        assert!(past(Gait::SETTLES) <= 1.0 + 1e-9);
    }

    #[test]
    fn it_is_the_time_a_test_has_set() {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        set(Some(noon));
        assert_eq!(now(), noon);
        assert_eq!(
            between(noon, noon + Duration::from_secs(5)),
            Duration::from_secs(5)
        );
        assert_eq!(between(noon + Duration::from_secs(5), noon), Duration::ZERO);
        set(None);
        assert!(now() > noon);
    }
}
