//! An element drawn moved, scaled and turned from where layout put it, a perspective over what
//! stands inside an element, and movement between two drawings.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use super::{Ui, bindings, element, span};
use crate::view::{Axis, Motion, Passage, Transform};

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
pub(crate) struct Stood {
    element: bindings::UIElement,
    origin: Rc<Cell<(f64, f64)>>,
    _sized: Option<windows_core::EventRevoker>,
}

impl Drop for Stood {
    fn drop(&mut self) {
        let _ = write(&Transform::new(), 0.0, &self.element);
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

/// Writes `transform` to `element`, stood `lift` effective pixels above what is beneath it: with
/// Windows' own shadow where it stands above at all.
fn write(transform: &Transform, lift: f64, element: &bindings::UIElement) -> Result<()> {
    element.SetTranslation(bindings::Vector3 {
        X: float(transform.shift.0, 0.0),
        Y: float(transform.shift.1, 0.0),
        Z: float(transform.shift.2, 0.0) + float(lift, 0.0),
    })?;
    element.SetScale(bindings::Vector3 {
        X: float(transform.scale.0, 1.0),
        Y: float(transform.scale.1, 1.0),
        Z: 1.0,
    })?;
    let (x, y, z) = match transform.about {
        Axis::Out => (0.0, 0.0, 1.0),
        Axis::Across => (1.0, 0.0, 0.0),
        Axis::Down => (0.0, 1.0, 0.0),
    };
    element.SetRotationAxis(bindings::Vector3 { X: x, Y: y, Z: z })?;
    element.SetRotation(float(transform.turn.as_degrees(), 0.0))?;
    if lift > 0.0 {
        element.SetShadow(&bindings::ThemeShadow::new()?)?;
    } else {
        element.SetShadow(None::<&bindings::Shadow>)?;
    }
    centre(element, transform.origin)
}

/// Where a view is drawn from where layout put it, and how far above what is beneath it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Posed {
    pub(crate) transform: Transform,
    /// How far it stands above what is beneath it, in effective pixels.
    pub(crate) lift: f64,
}

impl Posed {
    /// Writes the transform to `native`, keeping `stood` where the element already hears its own
    /// size for the origin.
    fn stand(&self, native: &IInspectable, stood: Option<Stood>) -> Option<Stood> {
        let element = element(native)?;
        let stood = if let Some(stood) = stood {
            stood.origin.set(self.transform.origin);
            stood
        } else {
            let origin = Rc::new(Cell::new(self.transform.origin));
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
        if let Err(refused) = write(&self.transform, self.lift, &element) {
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
pub(crate) struct Perspective {
    /// How far her eye stands from the screen, in effective pixels.
    pub(crate) eye: f64,
}

/// The perspective an element held, taken off when it goes.
pub(crate) struct Seen(bindings::UIElement);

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

/// How long an element takes to come or to go.
const PASSAGE: Duration = Duration::from_millis(180);

/// The movement an element held, taken off when it goes from the drawing's asking.
pub(crate) struct Moving(bindings::UIElement);

impl Drop for Moving {
    fn drop(&mut self) {
        let _ = travel(&Motion::still(), &self.0, false);
    }
}

/// Writes `motion` to `element`. `shown` says whether the person lets Windows show movement:
/// where she does not, nothing is travelled to and nothing is seen to come or go.
fn travel(motion: &Motion, element: &bindings::UIElement, shown: bool) -> Result<()> {
    {
        let travel = motion.travel.filter(|_| shown);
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
        if matches!(motion.enter, Some(Passage::Slide(..)))
            || matches!(motion.leave, Some(Passage::Slide(..)))
        {
            bindings::ElementCompositionPreview::SetIsTranslationEnabled(element, true)?;
        }
        bindings::ElementCompositionPreview::SetImplicitShowAnimation(
            element,
            passing(motion.enter, true)?.as_ref(),
        )?;
        bindings::ElementCompositionPreview::SetImplicitHideAnimation(
            element,
            passing(motion.leave, false)?.as_ref(),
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
pub(crate) struct Travelling(pub(crate) Motion);

impl Setting for Travelling {
    type Held = Option<Moving>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        if let Err(refused) = travel(&self.0, &element, crate::windows::motion::shown()) {
            crate::windows::told::refused("an element's movement", &refused);
        }
        Some(Moving(element))
    }
}
