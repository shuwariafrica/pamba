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
}

impl Travel {
    /// How what changes gets there where a program says nothing: quick to begin, gentle to
    /// rest, over before she has looked away.
    pub(crate) const USUAL: Self = Self {
        lasts: Duration::from_millis(280),
        gait: Gait::SETTLES,
    };
    /// How a level, a ring and a figure get there: a little longer, so that the way is read.
    pub(crate) const READ: Self = Self {
        lasts: Duration::from_millis(480),
        gait: Gait::SETTLES,
    };

    fn span(self) -> b::TimeSpan {
        b::TimeSpan {
            // The compositor refuses a movement that takes no time.
            Duration: i64::try_from(self.lasts.as_nanos() / 100)
                .unwrap_or(i64::MAX)
                .max(10_000),
        }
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
    frames.SetDuration(how.span())?;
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
    frames.SetDuration(how.span())?;
    Ok(travel)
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
    frames.SetDuration(how.span())?;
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
    travel
        .cast::<b::KeyFrameAnimation>()?
        .SetDuration(settles.span())?;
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
    travel
        .cast::<b::KeyFrameAnimation>()?
        .SetDuration(settles.span())?;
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
    travel
        .cast::<b::KeyFrameAnimation>()?
        .SetDuration(how.span())?;
    object.StartAnimation(&HSTRING::from("Color"), &travel)
}

/// The way of a place or a size from `from` to `to`, both stated: for a value of an element's
/// own, which holds `to` already and is only seen on its way there.
pub(crate) fn vector3_between(
    c: &b::Compositor,
    from: b::Vector3,
    to: b::Vector3,
    how: Travel,
) -> Result<b::Vector3KeyFrameAnimation> {
    let travel = c.CreateVector3KeyFrameAnimation()?;
    travel.InsertKeyFrame(0.0, from)?;
    if let Some(ease) = how.curve(c)? {
        travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
    } else {
        let even: b::CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
        for step in 1..=STEPS {
            let through = f64::from(step) / f64::from(STEPS);
            let share = float(how.gait.share(through));
            let mix = |from: f32, to: f32| from + (to - from) * share;
            let at = b::Vector3 {
                X: mix(from.X, to.X),
                Y: mix(from.Y, to.Y),
                Z: mix(from.Z, to.Z),
            };
            travel.InsertKeyFrameWithEasingFunction(float(through), at, &even)?;
        }
    }
    travel
        .cast::<b::KeyFrameAnimation>()?
        .SetDuration(how.span())?;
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
    travel.InsertKeyFrame(0.0, from)?;
    if let Some(ease) = how.curve(c)? {
        travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
    } else {
        let even: b::CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
        for step in 1..=STEPS {
            let through = f64::from(step) / f64::from(STEPS);
            let at = from + (to - from) * float(how.gait.share(through));
            travel.InsertKeyFrameWithEasingFunction(float(through), at, &even)?;
        }
    }
    travel
        .cast::<b::KeyFrameAnimation>()?
        .SetDuration(how.span())?;
    Ok(travel)
}

/// The way a visual takes to wherever layout puts it, begun by layout's putting it there.
pub(crate) fn wherever(c: &b::Compositor, how: Travel) -> Result<b::Vector3KeyFrameAnimation> {
    let travel = c.CreateVector3KeyFrameAnimation()?;
    let frames: b::KeyFrameAnimation = travel.cast()?;
    let there = HSTRING::from("this.FinalValue");
    match how.curve(c)? {
        Some(ease) => frames.InsertExpressionKeyFrameWithEasingFunction(1.0, &there, &ease)?,
        None => spring(c, &frames, "this.FinalValue", how)?,
    }
    frames.SetDuration(how.span())?;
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
