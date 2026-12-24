//! Movement given to Windows' compositor: a value of its own that travels to another in a time
//! and by a gait, whatever the window's thread is doing.

use std::time::Duration;

use windows_core::{HSTRING, Interface as _, Result};

use super::bindings as b;
use crate::logic::moment::Gait;

/// How long a movement takes and how it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Travel {
    pub(crate) lasts: Duration,
    pub(crate) gait: Gait,
    /// How long after it is asked the movement begins.
    pub(crate) after: Duration,
    /// How high the way of a place rises at its middle, in the measure of whoever sends it.
    pub(crate) over: f64,
}

impl Travel {
    /// How what changes gets there where a program says nothing: quick to begin, gentle to
    /// rest, over before she has looked away.
    pub(crate) const USUAL: Self = Self::of(Duration::from_millis(280), Gait::SETTLES);
    /// How a level, a ring and a figure get there: a little longer, so that the way is read.
    pub(crate) const READ: Self = Self::of(Duration::from_millis(480), Gait::SETTLES);

    /// A movement that takes `lasts` and goes as `gait` says, begun at once, straight there.
    pub(crate) const fn of(lasts: Duration, gait: Gait) -> Self {
        Self {
            lasts,
            gait,
            after: Duration::ZERO,
            over: 0.0,
        }
    }

    /// How long it is from when the movement is asked until it has come to rest.
    pub(crate) fn whole(self) -> Duration {
        self.lasts.saturating_add(self.after)
    }

    fn span(self) -> b::TimeSpan {
        b::TimeSpan {
            // The compositor refuses a movement that takes no time.
            Duration: i64::try_from(self.lasts.as_nanos() / 100)
                .unwrap_or(i64::MAX)
                .max(10_000),
        }
    }

    /// Gives `frames` how long the movement takes and how long it waits before it begins.
    /// Until it begins the value stands as it stood, which is the compositor's own way.
    fn timed(self, frames: &b::KeyFrameAnimation) -> Result<()> {
        frames.SetDuration(self.span())?;
        if self.after.is_zero() {
            return Ok(());
        }
        frames.SetDelayTime(b::TimeSpan {
            Duration: i64::try_from(self.after.as_nanos() / 100).unwrap_or(i64::MAX),
        })
    }

    /// For a way whose first frame is stated: how long the whole takes with its wait, and at
    /// which share of that the movement begins. The compositor shows a stated first frame
    /// only once its own wait is over, and what the value holds until then, which is where
    /// the way ends; so the wait is made part of the way, as a first frame held.
    fn held(self) -> (b::TimeSpan, f32) {
        let whole = self.whole();
        let begins = if whole.is_zero() {
            0.0
        } else {
            float(self.after.as_secs_f64() / whole.as_secs_f64())
        };
        (
            b::TimeSpan {
                Duration: i64::try_from(whole.as_nanos() / 100)
                    .unwrap_or(i64::MAX)
                    .max(10_000),
            },
            begins.clamp(0.0, 0.999),
        )
    }

    /// The gait as the compositor's own curve, where it is one.
    fn curve(self, c: &b::Compositor) -> Result<Option<b::CompositionEasingFunction>> {
        let Gait::Curve(x1, y1, x2, y2) = self.gait else {
            return Ok(None);
        };
        c.CreateCubicBezierEasingFunction(
            b::Vector2 {
                X: float(x1.clamp(0.0, 1.0)),
                Y: float(y1),
            },
            b::Vector2 {
                X: float(x2.clamp(0.0, 1.0)),
                Y: float(y2),
            },
        )?
        .cast()
        .map(Some)
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows' compositor holds its numbers as floats"
)]
pub(crate) fn float(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}

/// How many straight steps a spring is given to the compositor as.
const STEPS: u8 = 30;

/// `frames` given the way `how` goes, from where the value stands to `to` as an expression.
fn spring(c: &b::Compositor, frames: &b::KeyFrameAnimation, to: &str, how: Travel) -> Result<()> {
    let even: b::CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
    for step in 1..=STEPS {
        let through = f64::from(step) / f64::from(STEPS);
        let share = how.gait.share(through);
        frames.InsertExpressionKeyFrameWithEasingFunction(
            float(through),
            &HSTRING::from(format!(
                "this.StartingValue + ({to} - this.StartingValue) * {share:.5}"
            )),
            &even,
        )?;
    }
    Ok(())
}

/// Has the number `what` of `object` travel to `to`.
pub(crate) fn scalar(
    c: &b::Compositor,
    object: &b::CompositionObject,
    what: &str,
    to: f32,
    how: Travel,
) -> Result<()> {
    let travel = c.CreateScalarKeyFrameAnimation()?;
    let frames: b::KeyFrameAnimation = travel.cast()?;
    match how.curve(c)? {
        Some(ease) => travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?,
        None => spring(c, &frames, &format!("{to:.6}"), how)?,
    }
    how.timed(&frames)?;
    object.StartAnimation(&HSTRING::from(what), &travel)
}

/// Has the place or the size `what` of `object` travel to `to`.
pub(crate) fn vector3(
    c: &b::Compositor,
    object: &b::CompositionObject,
    what: &str,
    to: b::Vector3,
    how: Travel,
) -> Result<()> {
    object.StartAnimation(&HSTRING::from(what), &vector3_to(c, to, how)?)
}

/// The way of a place or a size to `to`.
pub(crate) fn vector3_to(
    c: &b::Compositor,
    to: b::Vector3,
    how: Travel,
) -> Result<b::Vector3KeyFrameAnimation> {
    let travel = c.CreateVector3KeyFrameAnimation()?;
    let frames: b::KeyFrameAnimation = travel.cast()?;
    match how.curve(c)? {
        Some(ease) => travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?,
        None => spring(
            c,
            &frames,
            &format!("Vector3({:.4}, {:.4}, {:.4})", to.X, to.Y, to.Z),
            how,
        )?,
    }
    how.timed(&frames)?;
    Ok(travel)
}

/// Has the place `what` of `object` travel to `to` by a way that rises: `up` is how far a
/// rise of one lifts it, in the place's own measure, and the way is as high at its middle as
/// `how` says. Where it says no height, the way is straight.
pub(crate) fn vector3_over(
    c: &b::Compositor,
    object: &b::CompositionObject,
    what: &str,
    to: b::Vector3,
    how: Travel,
    up: b::Vector3,
) -> Result<()> {
    if how.over == 0.0 || !how.over.is_finite() {
        return vector3(c, object, what, to, how);
    }
    let travel = c.CreateVector3KeyFrameAnimation()?;
    let frames: b::KeyFrameAnimation = travel.cast()?;
    let even: b::CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
    for step in 1..=STEPS {
        let through = f64::from(step) / f64::from(STEPS);
        let share = how.gait.share(through);
        let lift = how.over * crate::logic::moment::risen(share);
        frames.InsertExpressionKeyFrameWithEasingFunction(
            float(through),
            &HSTRING::from(format!(
                "this.StartingValue + (Vector3({:.4}, {:.4}, {:.4}) - this.StartingValue) * {share:.5} \
                 + Vector3({:.4}, {:.4}, {:.4})",
                to.X,
                to.Y,
                to.Z,
                f64::from(up.X) * lift,
                f64::from(up.Y) * lift,
                f64::from(up.Z) * lift,
            )),
            &even,
        )?;
    }
    how.timed(&frames)?;
    object.StartAnimation(&HSTRING::from(what), &travel)
}

/// Has the size `what` of `object` travel to `to`.
pub(crate) fn vector2(
    c: &b::Compositor,
    object: &b::CompositionObject,
    what: &str,
    to: b::Vector2,
    how: Travel,
) -> Result<()> {
    let travel = c.CreateVector2KeyFrameAnimation()?;
    let frames: b::KeyFrameAnimation = travel.cast()?;
    match how.curve(c)? {
        Some(ease) => travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?,
        None => spring(
            c,
            &frames,
            &format!("Vector2({:.4}, {:.4})", to.X, to.Y),
            how,
        )?,
    }
    how.timed(&frames)?;
    object.StartAnimation(&HSTRING::from(what), &travel)
}

/// Has the turn `what` of `object` travel to `to`, the short way round. A turn does not go past
/// itself: a spring is drawn as a curve that settles.
pub(crate) fn quaternion(
    c: &b::Compositor,
    object: &b::CompositionObject,
    what: &str,
    to: b::Quaternion,
    how: Travel,
) -> Result<()> {
    let travel = c.CreateQuaternionKeyFrameAnimation()?;
    let settles = Travel {
        gait: match how.gait {
            Gait::Spring(_) => Gait::SETTLES,
            gait @ Gait::Curve(..) => gait,
        },
        ..how
    };
    if let Some(ease) = settles.curve(c)? {
        travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
    }
    settles.timed(&travel.cast::<b::KeyFrameAnimation>()?)?;
    object.StartAnimation(&HSTRING::from(what), &travel)
}

/// Has the four numbers `what` of `object`, as a colour with how solid it is, travel to `to`.
pub(crate) fn vector4(
    c: &b::Compositor,
    object: &b::CompositionObject,
    what: &str,
    to: b::Vector4,
    how: Travel,
) -> Result<()> {
    let travel = c.CreateVector4KeyFrameAnimation()?;
    let settles = Travel {
        gait: match how.gait {
            Gait::Spring(_) => Gait::SETTLES,
            gait @ Gait::Curve(..) => gait,
        },
        ..how
    };
    if let Some(ease) = settles.curve(c)? {
        travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
    }
    settles.timed(&travel.cast::<b::KeyFrameAnimation>()?)?;
    object.StartAnimation(&HSTRING::from(what), &travel)
}

/// Has the colour of `object` travel to `to`.
pub(crate) fn colour(
    c: &b::Compositor,
    object: &b::CompositionObject,
    to: b::Color,
    how: Travel,
) -> Result<()> {
    let travel = c.CreateColorKeyFrameAnimation()?;
    let gait = match how.gait {
        // A colour does not go past itself.
        Gait::Spring(_) => Gait::SETTLES,
        gait @ Gait::Curve(..) => gait,
    };
    let how = Travel { gait, ..how };
    if let Some(ease) = how.curve(c)? {
        travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
    }
    how.timed(&travel.cast::<b::KeyFrameAnimation>()?)?;
    object.StartAnimation(&HSTRING::from("Color"), &travel)
}

/// The way of a place or a size from `from` to `to`, both stated: for a value of an element's
/// own, which holds `to` already and is only seen on its way there. `up` is how far a rise of
/// one lifts it, where the way is a place's and may rise as `how` says; none for a size.
pub(crate) fn vector3_between(
    c: &b::Compositor,
    from: b::Vector3,
    to: b::Vector3,
    how: Travel,
    up: Option<b::Vector3>,
) -> Result<b::Vector3KeyFrameAnimation> {
    let travel = c.CreateVector3KeyFrameAnimation()?;
    let (span, begins) = how.held();
    travel.InsertKeyFrame(0.0, from)?;
    if begins > 0.0 {
        travel.InsertKeyFrame(begins, from)?;
    }
    let rises = up.filter(|_| how.over != 0.0 && how.over.is_finite());
    match (how.curve(c)?, rises) {
        (Some(ease), None) => travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?,
        (_, rises) => {
            let even: b::CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
            for step in 1..=STEPS {
                let through = f64::from(step) / f64::from(STEPS);
                let made = how.gait.share(through);
                let share = float(made);
                let lift = float(how.over * crate::logic::moment::risen(made));
                let up = rises.unwrap_or(b::Vector3 {
                    X: 0.0,
                    Y: 0.0,
                    Z: 0.0,
                });
                let mix = |from: f32, to: f32, up: f32| from + (to - from) * share + up * lift;
                let at = b::Vector3 {
                    X: mix(from.X, to.X, up.X),
                    Y: mix(from.Y, to.Y, up.Y),
                    Z: mix(from.Z, to.Z, up.Z),
                };
                let when = begins + (1.0 - begins) * float(through);
                travel.InsertKeyFrameWithEasingFunction(when, at, &even)?;
            }
        }
    }
    travel.cast::<b::KeyFrameAnimation>()?.SetDuration(span)?;
    Ok(travel)
}

/// The way of a number from `from` to `to`, both stated.
pub(crate) fn scalar_between(
    c: &b::Compositor,
    from: f32,
    to: f32,
    how: Travel,
) -> Result<b::ScalarKeyFrameAnimation> {
    let travel = c.CreateScalarKeyFrameAnimation()?;
    let (span, begins) = how.held();
    travel.InsertKeyFrame(0.0, from)?;
    if begins > 0.0 {
        travel.InsertKeyFrame(begins, from)?;
    }
    if let Some(ease) = how.curve(c)? {
        travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
    } else {
        let even: b::CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
        for step in 1..=STEPS {
            let through = f64::from(step) / f64::from(STEPS);
            let at = from + (to - from) * float(how.gait.share(through));
            let when = begins + (1.0 - begins) * float(through);
            travel.InsertKeyFrameWithEasingFunction(when, at, &even)?;
        }
    }
    travel.cast::<b::KeyFrameAnimation>()?.SetDuration(span)?;
    Ok(travel)
}

/// Starts `animation` on the property `what` of an element.
pub(crate) fn on_element(
    element: &b::UIElement,
    what: &str,
    animation: &b::CompositionAnimation,
) -> Result<()> {
    animation.SetTarget(&HSTRING::from(what))?;
    element.StartAnimation(&animation.cast::<b::ICompositionAnimationBase>()?)
}

/// Has an element that comes to stand higher above its page rise once where it stands: it is
/// seen a little larger, and comes to rest at its own size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rises(pub(crate) f64);

impl Rises {
    fn rise(native: &windows_core::IInspectable) -> Result<()> {
        let element: b::UIElement = native.cast()?;
        let c = b::CompositionTarget::GetCompositorForCurrentThread()?;
        let size = element.ActualSize()?;
        element.SetCenterPoint(b::Vector3 {
            X: size.X / 2.0,
            Y: size.Y / 2.0,
            Z: 0.0,
        })?;
        let rise = c.CreateVector3KeyFrameAnimation()?;
        let at = |by: f32| b::Vector3 {
            X: by,
            Y: by,
            Z: 1.0,
        };
        // As much for a wide thing as for a narrow one: some six pixels at its widest side.
        let most = 1.0 + (6.0 / size.X.max(size.Y).max(1.0)).min(0.06);
        rise.InsertKeyFrame(0.0, at(1.0))?;
        rise.InsertKeyFrame(0.35, at(most))?;
        rise.InsertKeyFrame(1.0, at(1.0))?;
        rise.cast::<b::KeyFrameAnimation>()?
            .SetDuration(b::TimeSpan {
                Duration: 4_200_000,
            })?;
        on_element(&element, "Scale", &rise.cast()?)
    }
}

impl windows_reactor::Setting for Rises {
    type Held = f64;

    fn apply(&self, _native: &windows_core::IInspectable) -> f64 {
        self.0
    }

    fn change(&self, native: &windows_core::IInspectable, held: f64) -> f64 {
        if self.0 > held
            && crate::windows::motion::shown()
            && let Err(refused) = Self::rise(native)
        {
            crate::windows::told::refused("a surface that rises", &refused);
        }
        self.0
    }
}
