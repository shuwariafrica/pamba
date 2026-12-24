//! What time it is for what a window shows of time, and how a movement goes from one place to
//! another: the rules, with no platform in them.

use std::cell::Cell;
use std::time::{Duration, SystemTime};

thread_local! {
    /// The time a test has set, in place of the computer's.
    static SET: Cell<Option<SystemTime>> = const { Cell::new(None) };
}

/// The time it is: the computer's, unless a test has set another.
#[must_use]
pub fn now() -> SystemTime {
    SET.get().unwrap_or_else(SystemTime::now)
}

/// From now it is `time` on this thread, until it is set again; with none, the computer's.
pub fn set(time: Option<SystemTime>) {
    SET.set(time);
}

/// How long it is from `one` to `other`; nought where `other` is not after `one`.
#[must_use]
pub fn between(one: SystemTime, other: SystemTime) -> Duration {
    other.duration_since(one).unwrap_or(Duration::ZERO)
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

#[cfg(test)]
mod tests {
    use super::{Gait, between, now, set};
    use std::time::{Duration, SystemTime};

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
