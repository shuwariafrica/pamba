//! An element drawn moved, scaled and turned from where layout put it, a perspective over what
//! stands inside an element, and movement between two drawings.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::logic::path::Angle;
use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::{Setting, SettingExt as _, View};

use super::{Ui, bindings, element, span};

/// A line an element is turned about, through its [`origin`](Transform::origin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    /// The line out of the screen towards her: a turn in the screen's own plane.
    #[default]
    Out,
    /// The line across the element: a turn tips its top away or towards her.
    Across,
    /// The line down the element: a turn swings its side away or towards her.
    Down,
}

/// An element drawn moved, scaled and turned from where layout put it.
///
/// Layout is not told: the element keeps the room it had, and what stands beside it does not move.
/// A turn about [`Axis::Across`] or [`Axis::Down`] is seen in depth where the element stands
/// inside a [`perspective`](Transformed::perspective).
///
/// ```no_run
/// use pamba_windows::logic::path::Angle;
/// use pamba_windows::old::ui::{Border, Transform, Transformed as _, View};
///
/// // A card of her hand, a little larger and leaning.
/// fn held(card: Border) -> View {
///     card.transform(Transform::new().scale(1.04).turn(Angle::degrees(-3.0)))
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    shift: (f64, f64, f64),
    scale: (f64, f64),
    turn: Angle,
    about: Axis,
    origin: (f64, f64),
}

impl Default for Transform {
    fn default() -> Self {
        Self::new()
    }
}

impl Transform {
    /// The element as layout put it.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            shift: (0.0, 0.0, 0.0),
            scale: (1.0, 1.0),
            turn: Angle::ZERO,
            about: Axis::Out,
            origin: (0.5, 0.5),
        }
    }

    /// Moved `x` effective pixels to the right and `y` down.
    #[must_use]
    pub const fn shift(mut self, x: f64, y: f64) -> Self {
        self.shift.0 = x;
        self.shift.1 = y;
        self
    }

    /// Moved `z` effective pixels out of the screen towards her, which is seen inside a
    /// [`perspective`](Transformed::perspective).
    #[must_use]
    pub const fn nearer(mut self, z: f64) -> Self {
        self.shift.2 = z;
        self
    }

    /// Drawn `by` times its size, about its origin.
    #[must_use]
    pub const fn scale(mut self, by: f64) -> Self {
        self.scale = (by, by);
        self
    }

    /// Drawn `across` times its width and `down` times its height, about its origin.
    #[must_use]
    pub const fn stretch(mut self, across: f64, down: f64) -> Self {
        self.scale = (across, down);
        self
    }

    /// Turned by `angle` in the screen's plane, clockwise, about its origin.
    #[must_use]
    pub const fn turn(self, angle: Angle) -> Self {
        self.turn_about(Axis::Out, angle)
    }

    /// Turned by `angle` about `axis`. An element is turned about one axis.
    #[must_use]
    pub const fn turn_about(mut self, axis: Axis, angle: Angle) -> Self {
        self.about = axis;
        self.turn = angle;
        self
    }

    /// The point the element is scaled and turned about, as shares of its own width and height
    /// from its top left corner. It is the centre, `(0.5, 0.5)`, unless this says otherwise.
    #[must_use]
    pub const fn origin(mut self, across: f64, down: f64) -> Self {
        self.origin = (across, down);
        self
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows holds a transform's lengths as floats; what is not finite is drawn as given"
)]
fn float(value: f64, otherwise: f32) -> f32 {
    if value.is_finite() {
        value as f32
    } else {
        otherwise
    }
}

/// What a transform keeps with its element: the origin it turns about, which follows the
/// element's size, and the hearing of that size. Dropped, the element stands as layout put it.
struct Stood {
    element: bindings::UIElement,
    origin: Rc<Cell<(f64, f64)>>,
    _sized: Option<windows_core::EventRevoker>,
}

impl Drop for Stood {
    fn drop(&mut self) {
        let _ = Transform::new().write(&self.element);
    }
}

fn centre(element: &bindings::UIElement, origin: (f64, f64)) -> Result<()> {
    let size = element.ActualSize()?;
    element.SetCenterPoint(bindings::Vector3 {
        X: size.X * float(origin.0, 0.5),
        Y: size.Y * float(origin.1, 0.5),
        Z: 0.0,
    })
}

impl Transform {
    fn write(&self, element: &bindings::UIElement) -> Result<()> {
        element.SetTranslation(bindings::Vector3 {
            X: float(self.shift.0, 0.0),
            Y: float(self.shift.1, 0.0),
            Z: float(self.shift.2, 0.0),
        })?;
        element.SetScale(bindings::Vector3 {
            X: float(self.scale.0, 1.0),
            Y: float(self.scale.1, 1.0),
            Z: 1.0,
        })?;
        let (x, y, z) = match self.about {
            Axis::Out => (0.0, 0.0, 1.0),
            Axis::Across => (1.0, 0.0, 0.0),
            Axis::Down => (0.0, 1.0, 0.0),
        };
        element.SetRotationAxis(bindings::Vector3 { X: x, Y: y, Z: z })?;
        element.SetRotation(float(self.turn.as_degrees(), 0.0))?;
        centre(element, self.origin)
    }
}

/// A transform as a view carries it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Posed(Transform);

impl Posed {
    /// Writes the transform to `native`, keeping `stood` where the element already hears its own
    /// size for the origin.
    fn stand(&self, native: &IInspectable, stood: Option<Stood>) -> Option<Stood> {
        let element = element(native)?;
        let stood = if let Some(stood) = stood {
            stood.origin.set(self.0.origin);
            stood
        } else {
            let origin = Rc::new(Cell::new(self.0.origin));
            // The origin is a share of the element's size, which layout gives later and may
            // change.
            let heard = Ui::new((element.clone(), Rc::clone(&origin)));
            let sized = native
                .cast::<bindings::FrameworkElement>()
                .and_then(|framework| {
                    framework.SizeChanged(move |_, _| {
                        if let Some((element, origin)) = heard.get() {
                            let _ = centre(element, origin.get());
                        }
                    })
                })
                .ok();
            Stood {
                element: element.clone(),
                origin,
                _sized: sized,
            }
        };
        if let Err(refused) = self.0.write(&element) {
            crate::windows::told::refused("a transform", &refused);
        }
        Some(stood)
    }
}

impl Setting for Posed {
    type Held = Option<Stood>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        self.stand(native, None)
    }

    // What hears the element's size is kept: the origin it reads is the new one.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        self.stand(native, held)
    }
}

/// One perspective over everything inside an element: what is nearer is drawn larger, and what is
/// turned away from her narrows as it recedes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Perspective {
    /// How far her eye stands from the screen, in effective pixels.
    eye: f64,
}

/// The perspective an element held, taken off when it goes.
struct Seen(bindings::UIElement);

impl Drop for Seen {
    fn drop(&mut self) {
        let _ = self.0.SetTransform3D(None::<&bindings::Transform3D>);
    }
}

impl Setting for Perspective {
    type Held = Option<Seen>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        let written = bindings::PerspectiveTransform3D::new().and_then(|perspective| {
            perspective.SetDepth(if self.eye.is_finite() {
                self.eye.max(1.0)
            } else {
                1000.0
            })?;
            element.SetTransform3D(&perspective)
        });
        if let Err(refused) = written {
            crate::windows::told::refused("a perspective", &refused);
        }
        Some(Seen(element))
    }
}

/// How an element comes into a drawing or goes from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Passage {
    /// It fades.
    Fade,
    /// It fades while it slides from, or to, this far right and down of its place.
    Slide(f64, f64),
    /// It fades while it grows from, or shrinks to, this many times its size.
    Scale(f64),
}

/// Movement between two drawings: what a drawing changes of an element is travelled to, and the
/// element is seen to come and to go.
///
/// Nothing moves for a person who has turned Windows' animation effects off: each change then
/// stands at once.
///
/// ```no_run
/// use std::time::Duration;
///
/// use pamba_windows::old::ui::{Border, Motion, Passage, Transformed as _, View};
///
/// // A visit that travels to the hour it was moved to, and fades in where it is new.
/// fn visit(block: Border) -> View {
///     block.motion(
///         Motion::travel(Duration::from_millis(180)).enter(Passage::Fade),
///     )
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    travel: Option<Duration>,
    enter: Option<Passage>,
    leave: Option<Passage>,
}

/// How long an element takes to come or to go.
const PASSAGE: Duration = Duration::from_millis(180);

impl Motion {
    /// A change to the element's place, its [`Transform`] or its opacity is travelled to over
    /// `time`.
    #[must_use]
    pub const fn travel(time: Duration) -> Self {
        Self {
            travel: Some(time),
            enter: None,
            leave: None,
        }
    }

    /// No change is travelled to: only the element's coming and going are shown, where they are
    /// given.
    #[must_use]
    pub const fn still() -> Self {
        Self {
            travel: None,
            enter: None,
            leave: None,
        }
    }

    /// How the element comes into a drawing.
    #[must_use]
    pub const fn enter(mut self, by: Passage) -> Self {
        self.enter = Some(by);
        self
    }

    /// How the element goes from a drawing. It is seen to go where it is a keyed child of its
    /// panel, or stands in a place whose content a drawing takes out.
    #[must_use]
    pub const fn leave(mut self, by: Passage) -> Self {
        self.leave = Some(by);
        self
    }
}

/// The movement an element held, taken off when it goes from the drawing's asking.
struct Moving(bindings::UIElement);

impl Drop for Moving {
    fn drop(&mut self) {
        let _ = Motion::still().write(&self.0, false);
    }
}

impl Motion {
    fn write(&self, element: &bindings::UIElement, shown: bool) -> Result<()> {
        let travel = self.travel.filter(|_| shown);
        let vector = travel
            .map(|time| {
                let transition = bindings::Vector3Transition::new()?;
                transition.SetDuration(span(time))?;
                Ok::<_, windows_core::Error>(transition)
            })
            .transpose()?;
        let scalar = travel
            .map(|time| {
                let transition = bindings::ScalarTransition::new()?;
                transition.SetDuration(span(time))?;
                Ok::<_, windows_core::Error>(transition)
            })
            .transpose()?;
        element.SetTranslationTransition(vector.as_ref())?;
        element.SetScaleTransition(vector.as_ref())?;
        element.SetRotationTransition(scalar.as_ref())?;
        element.SetOpacityTransition(scalar.as_ref())?;
        let visual = bindings::ElementCompositionPreview::GetElementVisual(element)?;
        let compositor = visual.cast::<bindings::CompositionObject>()?.Compositor()?;
        // Where layout moves the element, it travels there from where it stood.
        let moved = travel
            .map(|time| {
                let offset = compositor.CreateVector3KeyFrameAnimation()?;
                offset
                    .cast::<bindings::CompositionAnimation>()?
                    .SetTarget(&HSTRING::from("Offset"))?;
                let frames: bindings::KeyFrameAnimation = offset.cast()?;
                frames.InsertExpressionKeyFrame(1.0, &HSTRING::from("this.FinalValue"))?;
                frames.SetDuration(span(time))?;
                let moved = compositor.CreateImplicitAnimationCollection()?;
                moved.Insert(
                    &HSTRING::from("Offset"),
                    &offset.cast::<bindings::ICompositionAnimationBase>()?,
                )?;
                Ok::<_, windows_core::Error>(moved)
            })
            .transpose()?;
        visual.SetImplicitAnimations(moved.as_ref())?;
        let passing = |by: Option<Passage>, coming: bool| {
            by.filter(|_| shown)
                .map(|by| passage(&compositor, by, coming))
                .transpose()
        };
        // A slide is of the element's translation, which composition animates once it is told
        // that XAML moves the element by one.
        if matches!(self.enter, Some(Passage::Slide(..)))
            || matches!(self.leave, Some(Passage::Slide(..)))
        {
            bindings::ElementCompositionPreview::SetIsTranslationEnabled(element, true)?;
        }
        bindings::ElementCompositionPreview::SetImplicitShowAnimation(
            element,
            passing(self.enter, true)?.as_ref(),
        )?;
        bindings::ElementCompositionPreview::SetImplicitHideAnimation(
            element,
            passing(self.leave, false)?.as_ref(),
        )
    }
}

/// The animation of an element's coming, or of its going, by `by`.
fn passage(
    compositor: &bindings::Compositor,
    by: Passage,
    coming: bool,
) -> Result<bindings::ICompositionAnimationBase> {
    let time = span(PASSAGE);
    let group = compositor.CreateAnimationGroup()?;
    let (away, here) = (0.0_f32, 1.0_f32);
    let seen = compositor.CreateScalarKeyFrameAnimation()?;
    seen.cast::<bindings::CompositionAnimation>()?
        .SetTarget(&HSTRING::from("Opacity"))?;
    seen.InsertKeyFrame(0.0, if coming { away } else { here })?;
    seen.InsertKeyFrame(1.0, if coming { here } else { away })?;
    seen.cast::<bindings::KeyFrameAnimation>()?
        .SetDuration(time)?;
    group.Add(&seen.cast::<bindings::CompositionAnimation>()?)?;
    let between = |target: &str, far: bindings::Vector3, rest: bindings::Vector3| {
        let moved = compositor.CreateVector3KeyFrameAnimation()?;
        moved
            .cast::<bindings::CompositionAnimation>()?
            .SetTarget(&HSTRING::from(target))?;
        moved.InsertKeyFrame(0.0, if coming { far } else { rest })?;
        moved.InsertKeyFrame(1.0, if coming { rest } else { far })?;
        moved
            .cast::<bindings::KeyFrameAnimation>()?
            .SetDuration(time)?;
        group.Add(&moved.cast::<bindings::CompositionAnimation>()?)
    };
    match by {
        Passage::Fade => {}
        Passage::Slide(x, y) => between(
            "Translation",
            bindings::Vector3 {
                X: float(x, 0.0),
                Y: float(y, 0.0),
                Z: 0.0,
            },
            bindings::Vector3 {
                X: 0.0,
                Y: 0.0,
                Z: 0.0,
            },
        )?,
        Passage::Scale(by) => {
            let by = float(by, 1.0);
            between(
                "Scale",
                bindings::Vector3 {
                    X: by,
                    Y: by,
                    Z: 1.0,
                },
                bindings::Vector3 {
                    X: 1.0,
                    Y: 1.0,
                    Z: 1.0,
                },
            )?;
        }
    }
    group.cast()
}

/// Movement as a view carries it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Travelling(Motion);

impl Setting for Travelling {
    type Held = Option<Moving>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        if let Err(refused) = self.0.write(&element, crate::windows::motion::shown()) {
            crate::windows::told::refused("an element's movement", &refused);
        }
        Some(Moving(element))
    }
}

/// A transform, a perspective and movement, given to any view.
pub trait Transformed: Into<View> + Sized {
    /// The view drawn moved, scaled and turned as `transform` says.
    #[must_use]
    fn transform(self, transform: Transform) -> View {
        self.setting(Posed(transform))
    }

    /// The view with one perspective over everything inside it, as seen by an eye `eye` effective
    /// pixels from the screen: the nearer the eye, the stronger the depth. Windows' own surfaces
    /// are drawn as from about a thousand.
    #[must_use]
    fn perspective(self, eye: f64) -> View {
        self.setting(Perspective { eye })
    }

    /// The view moving between drawings as `motion` says.
    #[must_use]
    fn motion(self, motion: Motion) -> View {
        self.setting(Travelling(motion))
    }
}

impl<T> Transformed for T where T: Into<View> {}
