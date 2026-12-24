//! An element drawn moved, scaled and turned from where layout put it, a perspective over what
//! stands inside an element, and movement between two drawings.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use super::{Ui, bindings, element, span};
use crate::view::{Axis, Motion, Passage, Transform};
use crate::windows::composed::bindings as b;
use crate::windows::composed::moving::{self, Travel};
use crate::windows::pulse::Way;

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

/// What a moved view keeps with its element: the origin it turns about, which follows the
/// element's size, and the hearing of that size; how it stands, and the way it is on. Dropped,
/// the element stands as layout put it.
pub(crate) struct Stood {
    element: bindings::UIElement,
    origin: Rc<Cell<(f64, f64)>>,
    _sized: Option<windows_core::EventRevoker>,
    asked: Moved,
    /// How it stood when it set out, and the way it is on from there.
    way: Option<(Transform, Way)>,
}

impl Drop for Stood {
    fn drop(&mut self) {
        let _ = write(&Transform::new(), &self.element);
        if self.asked.motion.is_some() {
            let _ = travel(&Motion::still(), &self.element, false);
        }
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

/// Writes `transform` to `element` as it stands, in place of any way it was on.
fn write(transform: &Transform, element: &bindings::UIElement) -> Result<()> {
    element.SetTranslation(bindings::Vector3 {
        X: float(transform.shift.0, 0.0),
        Y: float(transform.shift.1, 0.0),
        Z: float(transform.shift.2, 0.0),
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
    centre(element, transform.origin)
}

/// The transform `share` of the way from `from` to `to`, turned about the axis of `to`.
fn on_the_way(from: &Transform, to: &Transform, share: f64) -> Transform {
    let mix = |from: f64, to: f64| (to - from).mul_add(share, from);
    let turn = if from.about == to.about {
        from.turn + (to.turn - from.turn) * share
    } else {
        to.turn * share
    };
    Transform {
        shift: (
            mix(from.shift.0, to.shift.0),
            mix(from.shift.1, to.shift.1),
            mix(from.shift.2, to.shift.2),
        ),
        scale: (mix(from.scale.0, to.scale.0), mix(from.scale.1, to.scale.1)),
        turn,
        ..*to
    }
}

/// Has `element`, which stands as `to` says already, be seen on its way there from `from`: the
/// compositor moves it.
fn send(
    from: &Transform,
    to: &Transform,
    how: Travel,
    element: &bindings::UIElement,
) -> Result<()> {
    let c = b::CompositionTarget::GetCompositorForCurrentThread()?;
    let element: b::UIElement = element.cast()?;
    let place = |of: &Transform| b::Vector3 {
        X: float(of.shift.0, 0.0),
        Y: float(of.shift.1, 0.0),
        Z: float(of.shift.2, 0.0),
    };
    let size = |of: &Transform| b::Vector3 {
        X: float(of.scale.0, 1.0),
        Y: float(of.scale.1, 1.0),
        Z: 1.0,
    };
    if from.shift != to.shift {
        let way = moving::vector3_between(&c, place(from), place(to), how)?;
        moving::on_element(&element, "Translation", &way.cast()?)?;
    }
    if from.scale != to.scale {
        let way = moving::vector3_between(&c, size(from), size(to), how)?;
        moving::on_element(&element, "Scale", &way.cast()?)?;
    }
    if from.turn != to.turn || from.about != to.about {
        let set_out = if from.about == to.about {
            float(from.turn.as_degrees(), 0.0)
        } else {
            0.0
        };
        let way = moving::scalar_between(&c, set_out, float(to.turn.as_degrees(), 0.0), how)?;
        moving::on_element(&element, "Rotation", &way.cast()?)?;
    }
    Ok(())
}

/// Where a view is drawn from where layout put it, and how it moves between two drawings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) transform: Transform,
    pub(crate) motion: Option<Motion>,
}

impl Moved {
    /// How the view travels, where the person lets Windows show movement.
    fn how(&self) -> Option<Travel> {
        let motion = self.motion?;
        let lasts = motion.travel?;
        crate::windows::motion::shown().then_some(Travel {
            lasts,
            gait: motion.ease.0,
        })
    }
}

impl Setting for Moved {
    type Held = Option<Stood>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        let origin = Rc::new(Cell::new(self.transform.origin));
        // The origin is a share of the element's size, which layout gives later and may change.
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
        if let Err(refused) = write(&self.transform, &element) {
            crate::windows::told::refused("a transform", &refused);
        }
        if let Some(motion) = &self.motion
            && let Err(refused) = travel(motion, &element, crate::windows::motion::shown())
        {
            crate::windows::told::refused("an element's movement", &refused);
        }
        Some(Stood {
            element,
            origin,
            _sized: sized,
            asked: *self,
            way: None,
        })
    }

    // From where the view is seen now, which may itself be on its way.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(mut stood) = held else {
            return self.apply(native);
        };
        stood.origin.set(self.transform.origin);
        let was = std::mem::replace(&mut stood.asked, *self);
        let shown = crate::windows::motion::shown();
        if was.motion != self.motion
            && let Err(refused) = travel(
                &self.motion.unwrap_or(Motion::still()),
                &stood.element,
                shown,
            )
        {
            crate::windows::told::refused("an element's movement", &refused);
        }
        if was.transform == self.transform {
            return Some(stood);
        }
        let seen = match &stood.way {
            Some((from, way)) => on_the_way(from, &was.transform, way.share().0),
            None => was.transform,
        };
        stood.way = None;
        let moved = write(&self.transform, &stood.element).and_then(|()| match self.how() {
            Some(how) => {
                stood.way = Some((seen, Way::begins(how.lasts, how.gait)));
                send(&seen, &self.transform, how, &stood.element)
            }
            None => Ok(()),
        });
        if let Err(refused) = moved {
            crate::windows::told::refused("a transform", &refused);
        }
        Some(stood)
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

/// Writes `motion` to `element`. `shown` says whether the person lets Windows show movement:
/// where she does not, nothing is travelled to and nothing is seen to come or go.
fn travel(motion: &Motion, element: &bindings::UIElement, shown: bool) -> Result<()> {
    {
        let travel = motion.travel.filter(|_| shown);
        let scalar = travel
            .map(|time| {
                let transition = bindings::ScalarTransition::new()?;
                transition.SetDuration(span(time))?;
                Ok::<_, windows_core::Error>(transition)
            })
            .transpose()?;
        element.SetOpacityTransition(scalar.as_ref())?;
        let visual = bindings::ElementCompositionPreview::GetElementVisual(element)?;
        let compositor = visual.cast::<bindings::CompositionObject>()?.Compositor()?;
        // Where layout moves the element, it travels there from where it stood.
        let moved = travel
            .map(|lasts| {
                let how = Travel {
                    lasts,
                    gait: motion.ease.0,
                };
                let offset = moving::wherever(&compositor.cast::<b::Compositor>()?, how)?;
                offset
                    .cast::<bindings::CompositionAnimation>()?
                    .SetTarget(&HSTRING::from("Offset"))?;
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
