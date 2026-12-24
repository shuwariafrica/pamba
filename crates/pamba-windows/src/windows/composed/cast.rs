//! What a surface casts on what is beneath it: a shadow, and a soft light of a colour.
//!
//! Both are drop shadows of Windows' compositor, cast by a shape that stands behind the surface
//! and is not drawn itself. A rectangle casts for all but very round corners: once its rim is
//! soft its shadow is the same to the eye, and Windows draws it for next to nothing, where a
//! shadow by any other outline is dear (Microsoft's own table, "Composition shadows",
//! "Performance"). The compositor moves them: where a drawing gives another shadow than the one
//! before, each of its numbers travels there by an animation of the compositor's, and where she
//! has turned movement off it stands there at once.

use std::cell::Cell;
use std::rc::Rc;

use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use super::bindings as b;
use crate::windows::drawn::Ui;

/// How long a shadow takes to come to what a drawing gives it, in hundreds of nanoseconds.
const TRAVELS: i64 = 2_400_000;

/// Corners rounder than this are cast by a shape of their own roundness.
const ROUND: f64 = 10.0;

/// One thing cast: where it falls, how soft its rim is, and its colour as a screen holds it
/// with how solid it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fall {
    pub(crate) offset: (f64, f64),
    pub(crate) soft: f64,
    /// How far beyond the surface's edge the shape reaches that casts it.
    pub(crate) beyond: f64,
    pub(crate) colour: [f64; 4],
}

impl Fall {
    /// The same fall, not seen: what a fall comes up from and goes out to.
    const fn out(mut self) -> Self {
        self.colour[3] = 0.0;
        self
    }
}

/// What a surface casts beneath itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cast {
    pub(crate) shadow: Option<Fall>,
    pub(crate) lamp: Option<Fall>,
    /// What a round shape that casts is filled with, since it casts by what it draws: the
    /// surface's own ground.
    pub(crate) ground: [f64; 4],
    /// How round the surface's corners are.
    pub(crate) corners: f64,
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows' compositor holds its numbers as floats"
)]
fn float(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "held between nought and one before it is made a byte"
)]
fn byte(part: f64) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn colour(of: [f64; 4]) -> b::Color {
    b::Color {
        A: 255,
        R: byte(of[0]),
        G: byte(of[1]),
        B: byte(of[2]),
    }
}

fn text(words: &str) -> HSTRING {
    HSTRING::from(words)
}

/// One caster with the shadow it casts.
struct Caster {
    visual: b::Visual,
    shadow: b::DropShadow,
    /// The outline it casts by, where that is round.
    outline: Option<(b::Visual, b::CompositionRoundedRectangleGeometry)>,
    stands: Fall,
}

impl Caster {
    fn made(
        compositor: &b::Compositor,
        fall: Fall,
        ground: [f64; 4],
        corners: f64,
    ) -> Result<Self> {
        let shadow = compositor.CreateDropShadow()?;
        let (visual, outline) = if corners > ROUND {
            // A layer casts by what is drawn in it: a shape as round as the surface.
            let geometry = compositor.CreateRoundedRectangleGeometry()?;
            geometry.SetCornerRadius(b::Vector2 {
                X: float(corners),
                Y: float(corners),
            })?;
            let shape = compositor.CreateSpriteShapeWithGeometry(&geometry)?;
            shape.SetFillBrush(&compositor.CreateColorBrushWithColor(colour(ground))?)?;
            let drawn = compositor.CreateShapeVisual()?;
            drawn.Shapes()?.Append(&shape)?;
            let layer = compositor.CreateLayerVisual()?;
            shadow
                .SetSourcePolicy(b::CompositionDropShadowSourcePolicy::InheritFromVisualContent)?;
            layer.SetShadow(&shadow)?;
            let drawn: b::Visual = drawn.cast()?;
            layer
                .cast::<b::ContainerVisual>()?
                .Children()?
                .InsertAtTop(&drawn)?;
            (layer.cast::<b::Visual>()?, Some((drawn, geometry)))
        } else {
            let sprite = compositor.CreateSpriteVisual()?;
            sprite.SetShadow(&shadow)?;
            (sprite.cast::<b::Visual>()?, None)
        };
        let caster = Self {
            visual,
            shadow,
            outline,
            stands: fall,
        };
        caster.write(fall)?;
        Ok(caster)
    }

    fn sized(&self, size: b::Vector2) -> Result<()> {
        let beyond = if self.outline.is_some() {
            0.0
        } else {
            float(self.stands.beyond.max(0.0))
        };
        self.visual.SetOffset(b::Vector3 {
            X: -beyond,
            Y: -beyond,
            Z: 0.0,
        })?;
        let size = b::Vector2 {
            X: size.X + 2.0 * beyond,
            Y: size.Y + 2.0 * beyond,
        };
        self.visual.SetSize(size)?;
        if let Some((drawn, geometry)) = &self.outline {
            drawn.SetSize(size)?;
            geometry.SetSize(size)?;
        }
        Ok(())
    }

    /// The colour the shadow is given for `fall`. A shadow cast by what a layer draws takes no
    /// heed of its own opacity, and is as solid as its colour says.
    fn hue(&self, fall: Fall) -> b::Color {
        let mut hue = colour(fall.colour);
        if self.outline.is_some() {
            hue.A = byte(fall.colour[3]);
        }
        hue
    }

    /// Writes `fall` to the shadow as it stands.
    fn write(&self, fall: Fall) -> Result<()> {
        self.shadow.SetBlurRadius(float(fall.soft.max(0.0)))?;
        self.shadow.SetOffset(b::Vector3 {
            X: float(fall.offset.0),
            Y: float(fall.offset.1),
            Z: 0.0,
        })?;
        self.shadow.SetColor(self.hue(fall))?;
        self.shadow
            .SetOpacity(float(fall.colour[3].clamp(0.0, 1.0)))
    }

    /// Brings the shadow to `fall`: travelled to where she lets Windows show movement.
    fn bring(&mut self, compositor: &b::Compositor, fall: Fall) -> Result<()> {
        if self.stands == fall {
            return Ok(());
        }
        self.stands = fall;
        if !crate::windows::motion::shown() {
            return self.write(fall);
        }
        let ease = compositor.CreateCubicBezierEasingFunction(
            b::Vector2 { X: 0.2, Y: 0.0 },
            b::Vector2 { X: 0.0, Y: 1.0 },
        )?;
        let ease: b::CompositionEasingFunction = ease.cast()?;
        let lasts = b::TimeSpan { Duration: TRAVELS };
        let object: b::CompositionObject = self.shadow.cast()?;
        let scalar = |to: f32| -> Result<b::ScalarKeyFrameAnimation> {
            let travel = compositor.CreateScalarKeyFrameAnimation()?;
            travel.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
            travel.cast::<b::KeyFrameAnimation>()?.SetDuration(lasts)?;
            Ok(travel)
        };
        object.StartAnimation(&text("BlurRadius"), &scalar(float(fall.soft.max(0.0)))?)?;
        object.StartAnimation(
            &text("Opacity"),
            &scalar(float(fall.colour[3].clamp(0.0, 1.0)))?,
        )?;
        let offset = compositor.CreateVector3KeyFrameAnimation()?;
        offset.InsertKeyFrameWithEasingFunction(
            1.0,
            b::Vector3 {
                X: float(fall.offset.0),
                Y: float(fall.offset.1),
                Z: 0.0,
            },
            &ease,
        )?;
        offset.cast::<b::KeyFrameAnimation>()?.SetDuration(lasts)?;
        object.StartAnimation(&text("Offset"), &offset)?;
        let hue = compositor.CreateColorKeyFrameAnimation()?;
        hue.InsertKeyFrameWithEasingFunction(1.0, self.hue(fall), &ease)?;
        hue.cast::<b::KeyFrameAnimation>()?.SetDuration(lasts)?;
        object.StartAnimation(&text("Color"), &hue)
    }
}

/// What an element keeps of what it casts.
pub(crate) struct Fallen {
    compositor: b::Compositor,
    holds: b::ContainerVisual,
    size: Rc<Cell<(f32, f32)>>,
    lamp: Option<Caster>,
    shadow: Option<Caster>,
    asked: Cast,
    /// Hears the element's size, which each caster is given: kept for that alone.
    sized: Option<windows_core::EventRevoker>,
    element: b::UIElement,
}

impl Drop for Fallen {
    fn drop(&mut self) {
        self.sized = None;
        let _ =
            b::ElementCompositionPreview::SetElementChildVisual(&self.element, None::<&b::Visual>);
    }
}

fn size_all(holds: &b::ContainerVisual, size: (f32, f32)) {
    let _ = holds.cast::<b::Visual>().and_then(|visual| {
        visual.SetSize(b::Vector2 {
            X: size.0,
            Y: size.1,
        })
    });
}

impl Fallen {
    fn made(native: &IInspectable, cast: &Cast) -> Result<Self> {
        let element: b::UIElement = native.cast()?;
        let compositor = b::CompositionTarget::GetCompositorForCurrentThread()?;
        let holds = compositor.CreateContainerVisual()?;
        let size = Rc::new(Cell::new(
            element
                .ActualSize()
                .map_or((0.0, 0.0), |size| (size.X, size.Y)),
        ));
        b::ElementCompositionPreview::SetElementChildVisual(&element, &holds)?;
        let mut fallen = Self {
            compositor,
            holds,
            size,
            lamp: None,
            shadow: None,
            asked: *cast,
            sized: None,
            element,
        };
        fallen.lamp = fallen.caster(cast.lamp, cast)?;
        fallen.shadow = fallen.caster(cast.shadow, cast)?;
        fallen.resize();
        Ok(fallen)
    }

    fn caster(&self, fall: Option<Fall>, cast: &Cast) -> Result<Option<Caster>> {
        let Some(fall) = fall else {
            return Ok(None);
        };
        let caster = Caster::made(&self.compositor, fall, cast.ground, cast.corners)?;
        self.holds.Children()?.InsertAtTop(&caster.visual)?;
        Ok(Some(caster))
    }

    fn resize(&self) {
        let (wide, high) = self.size.get();
        let size = b::Vector2 { X: wide, Y: high };
        size_all(&self.holds, (wide, high));
        for caster in [&self.lamp, &self.shadow].into_iter().flatten() {
            let _ = caster.sized(size);
        }
    }

    /// Brings what is cast to what `cast` says.
    #[allow(
        clippy::float_cmp,
        reason = "what a drawing gives is held against what the drawing before gave"
    )]
    fn bring(&mut self, cast: &Cast) -> Result<()> {
        // Another roundness, or a round shape on another ground, is another shape that casts:
        // made again.
        let round = (self.asked.corners > ROUND, cast.corners > ROUND);
        let reshaped = round.0 != round.1
            || (round.1
                && ((self.asked.corners - cast.corners).abs() > f64::EPSILON
                    || self.asked.ground != cast.ground));
        self.asked = *cast;
        if reshaped {
            self.holds.Children()?.RemoveAll()?;
            self.lamp = self.caster(cast.lamp, cast)?;
            self.shadow = self.caster(cast.shadow, cast)?;
            self.resize();
            return Ok(());
        }
        for (held, asked) in [(true, cast.lamp), (false, cast.shadow)] {
            let slot = if held {
                &mut self.lamp
            } else {
                &mut self.shadow
            };
            match (slot.as_mut(), asked) {
                (Some(caster), Some(fall)) => caster.bring(&self.compositor, fall)?,
                // What is no longer cast goes out, and its caster stays for when it is again.
                (Some(caster), None) => {
                    let out = caster.stands.out();
                    caster.bring(&self.compositor, out)?;
                }
                (None, Some(fall)) => {
                    // It comes up from nothing.
                    let mut caster =
                        Caster::made(&self.compositor, fall.out(), cast.ground, cast.corners)?;
                    if held {
                        self.holds.Children()?.InsertAtBottom(&caster.visual)?;
                    } else {
                        self.holds.Children()?.InsertAtTop(&caster.visual)?;
                    }
                    let (wide, high) = self.size.get();
                    caster.sized(b::Vector2 { X: wide, Y: high })?;
                    caster.bring(&self.compositor, fall)?;
                    *slot = Some(caster);
                }
                (None, None) => {}
            }
        }
        Ok(())
    }
}

impl Setting for Cast {
    type Held = Option<Rc<std::cell::RefCell<Fallen>>>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        // A surface that casts nothing holds nothing of the compositor's.
        if self.shadow.is_none() && self.lamp.is_none() {
            return None;
        }
        let fallen = match Fallen::made(native, self) {
            Ok(fallen) => Rc::new(std::cell::RefCell::new(fallen)),
            Err(refused) => {
                crate::windows::told::refused("what a surface casts", &refused);
                return None;
            }
        };
        // The casters are as large as the element, which layout sizes later and may size again.
        let heard: Ui<std::rc::Weak<std::cell::RefCell<Fallen>>> = Ui::new(Rc::downgrade(&fallen));
        let sized = native
            .cast::<b::FrameworkElement>()
            .and_then(|framework| {
                framework.SizeChanged(move |_, changed| {
                    let Some(fallen) = heard.get().and_then(std::rc::Weak::upgrade) else {
                        return;
                    };
                    let Some(size) = changed.as_ref().and_then(|changed| changed.NewSize().ok())
                    else {
                        return;
                    };
                    if let Ok(fallen) = fallen.try_borrow() {
                        fallen.size.set((size.Width, size.Height));
                        fallen.resize();
                    }
                })
            })
            .ok();
        fallen.borrow_mut().sized = sized;
        Some(fallen)
    }

    // What is cast travels to what the drawing gives: nothing is made again.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(fallen) = held else {
            // It casts for the first time: it comes up from nothing.
            let out = Self {
                shadow: self.shadow.map(Fall::out),
                lamp: self.lamp.map(Fall::out),
                ..*self
            };
            let held = out.apply(native);
            return if held.is_some() {
                self.change(native, held)
            } else {
                None
            };
        };
        let brought = fallen.borrow_mut().bring(self);
        if let Err(refused) = brought {
            crate::windows::told::refused("what a surface casts", &refused);
        }
        Some(fallen)
    }
}

/// The shadow a surface casts for how far it stands above its page, where the program gives
/// none of its own: straight down, further and softer the higher it stands, as Windows draws
/// its own.
pub(crate) fn of_depth(above: f64, dark: bool) -> Option<Fall> {
    if !above.is_finite() || above <= 0.0 {
        return None;
    }
    let above = above.min(128.0);
    Some(Fall {
        offset: (0.0, 0.5 + 0.4 * above),
        soft: 1.5 + 0.9 * above,
        beyond: 0.0,
        colour: [
            0.0,
            0.0,
            0.0,
            // Deeper in the dark mode, where a shadow is seen against less light.
            (0.14 + 0.1 * (above / 32.0).min(1.0)) * if dark { 1.9 } else { 1.0 },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::of_depth;

    #[test]
    fn what_lies_flush_casts_nothing_and_what_stands_higher_casts_further_and_softer() {
        assert_eq!(of_depth(0.0, false), None);
        assert_eq!(of_depth(-4.0, false), None);
        assert_eq!(of_depth(f64::NAN, false), None);
        let (low, high) = (
            of_depth(2.0, false).unwrap(),
            of_depth(32.0, false).unwrap(),
        );
        assert!(high.offset.1 > low.offset.1 && high.soft > low.soft);
        assert!(high.colour[3] > low.colour[3] && high.colour[3] < 0.3);
        assert!(of_depth(8.0, true).unwrap().colour[3] > of_depth(8.0, false).unwrap().colour[3]);
    }
}
