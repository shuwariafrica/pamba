//! A bar and a ring that show how much of a whole there is, drawn by Windows' compositor: their
//! end travels to a new share by the compositor alone, and goes on with the time by the
//! window's beat.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use windows_core::{IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use super::bindings as b;
use super::colour::Stated;
use super::moving::{self, Travel, float};
use crate::view::Share;
use crate::view::live::Lies;
use crate::windows::drawn::Ui;
use crate::windows::pulse::{self, Moves};

/// How a level is drawn, its colours resolved for how Windows draws now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub(crate) share: Share,
    pub(crate) lies: Lies,
    pub(crate) paint: Stated,
    pub(crate) full: Option<Stated>,
    pub(crate) track: Stated,
    /// How thick a ring's track is: a ring under a contrast theme has a thin one.
    pub(crate) track_thick: f64,
    pub(crate) thick: f64,
    pub(crate) mark: Option<f64>,
    pub(crate) mark_paint: Stated,
    /// How its end travels; none where it stands at once.
    pub(crate) travel: Option<Travel>,
}

fn colour(of: Stated) -> b::Color {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "held between nought and one before it is made a byte"
    )]
    let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    b::Color {
        A: byte(of[3]),
        R: byte(of[0]),
        G: byte(of[1]),
        B: byte(of[2]),
    }
}

/// What a level is made of beneath its element.
enum Parts {
    Bar {
        fill: b::Visual,
        mark: Option<b::Visual>,
    },
    Ring {
        shapes: b::Visual,
        track: b::CompositionEllipseGeometry,
        fill: b::CompositionEllipseGeometry,
        fill_shape: b::CompositionSpriteShape,
    },
}

/// A level standing on its element.
pub(crate) struct Standing {
    compositor: b::Compositor,
    element: b::UIElement,
    parts: Parts,
    brush: b::CompositionColorBrush,
    drawn: Cell<Drawn>,
    size: Cell<(f64, f64)>,
    /// The share its end was last sent to, and whether it was drawn as full.
    sent: Cell<(f64, bool)>,
    sized: RefCell<Option<windows_core::EventRevoker>>,
}

impl Drop for Standing {
    fn drop(&mut self) {
        let _ =
            b::ElementCompositionPreview::SetElementChildVisual(&self.element, None::<&b::Visual>);
    }
}

impl Standing {
    fn made(native: &IInspectable, drawn: &Drawn) -> Result<Rc<Self>> {
        let element: b::UIElement = native.cast()?;
        let c = b::CompositionTarget::GetCompositorForCurrentThread()?;
        let brush = c.CreateColorBrush()?;
        let track = c.CreateColorBrushWithColor(colour(drawn.track))?;
        let whole = b::Vector2 { X: 1.0, Y: 1.0 };
        let root = c.CreateContainerVisual()?;
        root.cast::<b::Visual>()?.SetRelativeSizeAdjustment(whole)?;
        let children = root.Children()?;
        let sprite = |brush: &b::CompositionColorBrush| -> Result<b::Visual> {
            let sprite = c.CreateSpriteVisual()?;
            sprite.SetBrush(brush)?;
            let visual: b::Visual = sprite.cast()?;
            children.InsertAtTop(&visual)?;
            Ok(visual)
        };
        let parts = if drawn.lies == Lies::Round {
            let shapes = c.CreateShapeVisual()?;
            let ring = |brush: &b::CompositionColorBrush, thick: f64| -> Result<_> {
                let geometry = c.CreateEllipseGeometry()?;
                let shape = c.CreateSpriteShapeWithGeometry(&geometry)?;
                shape.SetStrokeBrush(brush)?;
                shape.SetStrokeThickness(float(thick))?;
                shapes.Shapes()?.Append(&shape)?;
                Ok((geometry, shape))
            };
            let (track, _) = ring(&track, drawn.track_thick)?;
            let (fill, fill_shape) = ring(&brush, drawn.thick)?;
            // Windows draws an ellipse from its top, with the clock: a ring fills as it is.
            let shapes: b::Visual = shapes.cast()?;
            children.InsertAtTop(&shapes)?;
            Parts::Ring {
                shapes,
                track,
                fill,
                fill_shape,
            }
        } else {
            sprite(&track)?.SetRelativeSizeAdjustment(whole)?;
            let fill = sprite(&brush)?;
            fill.SetRelativeSizeAdjustment(whole)?;
            let mark = drawn
                .mark
                .map(|_| sprite(&c.CreateColorBrushWithColor(colour(drawn.mark_paint))?))
                .transpose()?;
            Parts::Bar { fill, mark }
        };
        b::ElementCompositionPreview::SetElementChildVisual(&element, &root)?;
        let size = element
            .ActualSize()
            .map_or((0.0, 0.0), |size| (f64::from(size.X), f64::from(size.Y)));
        let standing = Rc::new(Self {
            compositor: c,
            element,
            parts,
            brush,
            drawn: Cell::new(*drawn),
            size: Cell::new(size),
            sent: Cell::new((f64::NAN, false)),
            sized: RefCell::new(None),
        });
        standing.lay()?;
        standing.show(None)?;
        let heard: Ui<Weak<Self>> = Ui::new(Rc::downgrade(&standing));
        let sized = native
            .cast::<b::FrameworkElement>()?
            .SizeChanged(move |_, changed| {
                let Some(standing) = heard.get().and_then(Weak::upgrade) else {
                    return;
                };
                if let Some(size) = changed.as_ref().and_then(|changed| changed.NewSize().ok()) {
                    standing
                        .size
                        .set((f64::from(size.Width), f64::from(size.Height)));
                    let _ = standing.lay();
                }
            })?;
        *standing.sized.borrow_mut() = Some(sized);
        Ok(standing)
    }

    /// Lays what is measured in pixels for the element's size.
    fn lay(&self) -> Result<()> {
        let (wide, high) = self.size.get();
        let drawn = self.drawn.get();
        match &self.parts {
            Parts::Bar { fill, mark } => {
                // An upright bar grows from its foot, one across from its left.
                fill.SetCenterPoint(b::Vector3 {
                    X: 0.0,
                    Y: if drawn.lies == Lies::Upright {
                        float(high)
                    } else {
                        0.0
                    },
                    Z: 0.0,
                })?;
                if let (Some(mark), Some(at)) = (mark, drawn.mark) {
                    let at = if at.is_finite() {
                        at.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (offset, size) = if drawn.lies == Lies::Upright {
                        ((-2.0, high * (1.0 - at) - 1.0), (wide + 4.0, 2.0))
                    } else {
                        ((wide * at - 1.0, -2.0), (2.0, high + 4.0))
                    };
                    mark.SetOffset(b::Vector3 {
                        X: float(offset.0),
                        Y: float(offset.1),
                        Z: 0.0,
                    })?;
                    mark.SetSize(b::Vector2 {
                        X: float(size.0),
                        Y: float(size.1),
                    })?;
                }
                Ok(())
            }
            Parts::Ring {
                shapes,
                track,
                fill,
                ..
            } => {
                shapes.SetSize(b::Vector2 {
                    X: float(wide),
                    Y: float(high),
                })?;
                let radius = ((wide.min(high) - drawn.thick) / 2.0).max(0.0);
                for geometry in [track, fill] {
                    geometry.SetCenter(b::Vector2 {
                        X: float(wide / 2.0),
                        Y: float(high / 2.0),
                    })?;
                    geometry.SetRadius(b::Vector2 {
                        X: float(radius),
                        Y: float(radius),
                    })?;
                }
                Ok(())
            }
        }
    }

    /// How long what fills is drawn, in effective pixels: what a change is seen by.
    fn long(&self) -> f64 {
        let (wide, high) = self.size.get();
        match self.drawn.get().lies {
            Lies::Across => wide,
            Lies::Upright => high,
            Lies::Round => wide.min(high) * std::f64::consts::PI,
        }
    }

    /// Brings the end to where the share is now, travelling as `how` says.
    fn show(&self, how: Option<Travel>) -> Result<()> {
        let drawn = self.drawn.get();
        let share = drawn.share.now();
        let full = share >= 1.0;
        let (was, was_full) = self.sent.replace((share, full));
        let first = was.is_nan();
        if first || full != was_full {
            let paint = colour(drawn.full.filter(|_| full).unwrap_or(drawn.paint));
            match how.filter(|_| !first) {
                Some(how) => {
                    moving::colour(&self.compositor, &self.brush.cast()?, paint, how)?;
                }
                None => self.brush.SetColor(paint)?,
            }
        }
        if !first && (was - share).abs() < f64::EPSILON {
            return Ok(());
        }
        let to = float(share);
        match &self.parts {
            Parts::Bar { fill, .. } => {
                let scale = if drawn.lies == Lies::Upright {
                    b::Vector3 {
                        X: 1.0,
                        Y: to,
                        Z: 1.0,
                    }
                } else {
                    b::Vector3 {
                        X: to,
                        Y: 1.0,
                        Z: 1.0,
                    }
                };
                match how {
                    Some(how) => {
                        moving::vector3(&self.compositor, &fill.cast()?, "Scale", scale, how)
                    }
                    None => fill.SetScale(scale),
                }
            }
            Parts::Ring {
                fill, fill_shape, ..
            } => {
                // A ring of nothing would leave a dot where it begins.
                fill_shape.SetStrokeThickness(float(if share > 0.0 {
                    drawn.thick
                } else {
                    0.0
                }))?;
                match how {
                    Some(how) => {
                        moving::scalar(&self.compositor, &fill.cast()?, "TrimEnd", to, how)
                    }
                    None => fill.cast::<b::CompositionGeometry>()?.SetTrimEnd(to),
                }
            }
        }
    }
}

impl Moves for Standing {
    /// Goes on with the time: its end is moved once that is seen.
    fn step(&self) -> bool {
        let share = self.drawn.get().share;
        let now = share.now();
        let (sent, full) = self.sent.get();
        if ((now - sent).abs() * self.long() >= 0.5 || full != (now >= 1.0))
            && let Err(refused) = self.show(None)
        {
            crate::windows::told::refused("a level that goes with the time", &refused);
            return false;
        }
        share.runs()
    }
}

impl Setting for Drawn {
    type Held = Option<Rc<Standing>>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        match Standing::made(native, self) {
            Ok(standing) => {
                if self.share.runs() {
                    pulse::beat(&standing);
                }
                Some(standing)
            }
            Err(refused) => {
                crate::windows::told::refused("a level", &refused);
                None
            }
        }
    }

    #[allow(
        clippy::float_cmp,
        reason = "what a drawing gives is held against what the drawing before gave: the same number is the same"
    )]
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(standing) = held else {
            return self.apply(native);
        };
        let was = standing.drawn.replace(*self);
        // Anything but its share, its paint and its way of travelling is another level.
        let same = Self {
            share: self.share,
            paint: self.paint,
            full: self.full,
            travel: self.travel,
            ..was
        } == *self;
        if !same {
            drop(standing);
            return self.apply(native);
        }
        if was.paint != self.paint || was.full != self.full {
            let (sent, _) = standing.sent.get();
            let full = sent >= 1.0;
            let paint = colour(self.full.filter(|_| full).unwrap_or(self.paint));
            let _ = match self.travel {
                Some(how) => standing
                    .brush
                    .cast()
                    .and_then(|brush| moving::colour(&standing.compositor, &brush, paint, how)),
                None => standing.brush.SetColor(paint),
            };
        }
        if let Err(refused) = standing.show(self.travel) {
            crate::windows::told::refused("a level", &refused);
        }
        if self.share.runs() {
            pulse::beat(&standing);
        }
        Some(standing)
    }
}
