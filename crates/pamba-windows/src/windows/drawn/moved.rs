//! An element drawn moved, scaled and turned from where layout put it, a perspective over what
//! stands inside an element, and movement between two drawings.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use super::{Ui, bindings, element, span};
use crate::view::{Axis, Motion, Passage, Transform};
use crate::windows::composed::bindings as b;
use crate::windows::composed::moving::{self, Travel};
use crate::windows::pulse::Way;

/// An element that travels to where a drawing puts it.
struct Travels {
    element: windows_core::Weak<bindings::UIElement>,
    /// How it travels from where layout had it to where layout moves it; none where only its
    /// transform is travelled to.
    how: Option<Travel>,
    /// Whether the program said how it travels: what the window moves by itself stands at
    /// once while the program draws oftener than an eye follows.
    said: bool,
    /// How far its transform draws it from where layout has it.
    shift: (f64, f64, f64),
    /// Where layout last had it in what holds it; none until a drawing has stood since it came.
    laid: Option<(f32, f32)>,
    /// The way layout last set it on: how far from its place it was seen as it set out.
    way: Option<((f32, f32), Way)>,
    /// Until when it is on its way, in microseconds of the window's clock.
    until: u64,
}

thread_local! {
    /// Each element that travels, by its identity. Layout tells nobody that it has moved a
    /// thing, so where each stood is kept here and read again once a drawing is laid out: one
    /// that layout has moved is then seen on its way from where it stood. It is also what a
    /// press is judged by, since a thing on its way to a place has not yet come to stand there.
    static TRAVELS: RefCell<HashMap<usize, Travels>> = RefCell::new(HashMap::new());
    /// A drawing stands that has not been laid out and read here yet: what layout moves until
    /// then, the drawing moved.
    static DRAWN: Cell<bool> = const { Cell::new(false) };
}

fn identity(element: &bindings::UIElement) -> usize {
    element
        .cast::<windows_core::IUnknown>()
        .map_or(0, |unknown| unknown.as_raw() as usize)
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// `element` travels as `how` says to where layout moves it from now on, or no longer does;
/// its transform draws it `shift` from there.
fn travels(element: &bindings::UIElement, how: Option<Travel>, shift: (f64, f64, f64), said: bool) {
    let known = identity(element);
    TRAVELS.with_borrow_mut(|travels| match travels.get_mut(&known) {
        Some(standing) => {
            standing.how = how;
            standing.shift = shift;
            standing.said = said;
        }
        None => {
            if let (Some(_), Ok(weak)) = (how, element.downgrade()) {
                travels.insert(
                    known,
                    Travels {
                        element: weak,
                        how,
                        said,
                        shift,
                        laid: None,
                        way: None,
                        until: 0,
                    },
                );
            }
        }
    });
}

/// `element` has set out, now, on a way of `lasts` to where its transform puts it.
fn set_out(element: &bindings::UIElement, lasts: Duration, shift: (f64, f64, f64)) {
    let known = identity(element);
    let until = crate::windows::clock::now().0.saturating_add(micros(lasts));
    TRAVELS.with_borrow_mut(|travels| match travels.get_mut(&known) {
        Some(standing) => {
            standing.until = standing.until.max(until);
            standing.shift = shift;
            // Its transform's way stands in place of the one layout set it on.
            standing.way = None;
        }
        None => {
            if let Ok(weak) = element.downgrade() {
                travels.insert(
                    known,
                    Travels {
                        element: weak,
                        how: None,
                        said: true,
                        shift,
                        laid: None,
                        way: None,
                        until,
                    },
                );
            }
        }
    });
}

/// A drawing stands: what layout moves until it has been read here, the drawing moved.
pub(crate) fn drawn() {
    DRAWN.set(true);
}

/// A rise of one, for a thing of the page: an effective pixel up the glass.
const UP: b::Vector3 = b::Vector3 {
    X: 0.0,
    Y: -1.0,
    Z: 0.0,
};

/// Has `element`, which layout has just moved by `by`, be seen on its way there from where it
/// was seen: the compositor moves it.
fn from_where_it_stood(
    element: &bindings::UIElement,
    from: (f32, f32),
    shift: (f64, f64, f64),
    how: Travel,
) -> Result<()> {
    let c = b::CompositionTarget::GetCompositorForCurrentThread()?;
    let element: b::UIElement = element.cast()?;
    let rest = b::Vector3 {
        X: float(shift.0, 0.0),
        Y: float(shift.1, 0.0),
        Z: float(shift.2, 0.0),
    };
    let set_out = b::Vector3 {
        X: rest.X + from.0,
        Y: rest.Y + from.1,
        Z: rest.Z,
    };
    let way = moving::vector3_between(&c, set_out, rest, how, Some(UP))?;
    moving::on_element(&element, "Translation", &way.cast()?)
}

/// Has `element`, which layout has just moved across more than its own width and more than its
/// own height at once, as to another line of a row that wraps, come into sight where it now
/// stands: a thing that flies slantwise across everything between is followed by no eye, and
/// thirty of them at once are a storm.
fn comes_where_it_stands(element: &bindings::UIElement, how: Travel) -> Result<()> {
    let c = b::CompositionTarget::GetCompositorForCurrentThread()?;
    let element: b::UIElement = element.cast()?;
    let comes = c.CreateScalarKeyFrameAnimation()?;
    comes.InsertKeyFrame(0.0, 0.0)?;
    let frames: b::KeyFrameAnimation = comes.cast()?;
    // As much of it is seen at the end as the drawing says.
    frames.InsertExpressionKeyFrame(1.0, &HSTRING::from("this.StartingValue"))?;
    frames.SetDuration(b::TimeSpan {
        Duration: i64::try_from(how.lasts.as_nanos() / 100)
            .unwrap_or(i64::MAX)
            .max(10_000),
    })?;
    moving::on_element(&element, "Opacity", &comes.cast()?)
}

/// A drawing has been laid out, at `now`: each element that travels to where layout moves it,
/// and that layout has moved since it was last read, is seen on its way there from where it
/// stood, and is on its way from now for as long as that takes. An element gone from the
/// window is forgotten.
pub(crate) fn laid(now: u64) {
    read(Some(now));
}

/// A layout pass has ended that no drawing waits on, as where the window changes size: where
/// each element that travels stands now is kept, and nothing travels for it.
pub(crate) fn laid_out() {
    if !DRAWN.get() {
        read(None);
    }
}

/// Reads where layout has each element that travels; with `now`, as a drawing is laid out.
fn read(now: Option<u64>) {
    if now.is_some() {
        DRAWN.set(false);
    }
    // Nothing travels for whoever has turned Windows' animations off.
    let now = now.filter(|_| crate::windows::motion::shown());
    let by_itself = crate::windows::motion::by_itself();
    TRAVELS.with_borrow_mut(|travels| {
        travels.retain(|_, standing| {
            let Some(element) = standing.element.upgrade() else {
                return false;
            };
            let Some(how) = standing.how else {
                // Kept while it is on a way its transform set it on.
                return now.is_none_or(|now| standing.until > now);
            };
            let Ok(at) = element.ActualOffset() else {
                return true;
            };
            let at = (at.X, at.Y);
            let moved = standing
                .laid
                .filter(|was| (was.0 - at.0).abs() >= 1.0 || (was.1 - at.1).abs() >= 1.0);
            standing.laid = Some(at);
            let (Some(was), Some(now)) = (moved, now) else {
                return true;
            };
            if !standing.said && !by_itself {
                // It stands where layout put it, at once.
                standing.way = None;
                return true;
            }
            // From where it is seen now, which may itself be on a way layout set it on before.
            let seen = standing.way.map_or((0.0, 0.0), |(from, way)| {
                let (share, ended) = way.share();
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "a share of a way, between nought and one"
                )]
                let left = if ended { 0.0 } else { 1.0 - share as f32 };
                (from.0 * left, from.1 * left)
            });
            let from = (was.0 - at.0 + seen.0, was.1 - at.1 + seen.1);
            let slantwise = element.ActualSize().is_ok_and(|size| {
                size.X > 0.0 && size.Y > 0.0 && from.0.abs() > size.X && from.1.abs() > size.Y
            });
            if slantwise {
                standing.way = None;
                standing.until = now.saturating_add(micros(how.whole()));
                if let Err(refused) = comes_where_it_stands(&element, how) {
                    crate::windows::told::refused("an element's coming", &refused);
                }
                return true;
            }
            match from_where_it_stood(&element, from, standing.shift, how) {
                Ok(()) => {
                    standing.way = Some((from, Way::begins(how.lasts, how.gait)));
                    standing.until = now.saturating_add(micros(how.whole()));
                }
                Err(refused) => crate::windows::told::refused("an element's travel", &refused),
            }
            true
        });
    });
}

/// A view that travels to where layout moves it and is otherwise drawn as layout puts it:
/// what a view with a [key](crate::view::Key) is given where it says nothing of how it moves.
/// It is told from its neighbours between two drawings, so where a drawing gives it another
/// place the window knows that it moved and from where, and she is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Travelling;

/// What a travelling view keeps with its element: let go, it is no longer read.
pub(crate) struct Read(usize);

impl Drop for Read {
    fn drop(&mut self) {
        // Not while the record is read: an element that goes may let go of another.
        let _ = TRAVELS.try_with(|travels| {
            if let Ok(mut travels) = travels.try_borrow_mut() {
                travels.remove(&self.0);
            }
        });
    }
}

impl Setting for Travelling {
    type Held = Option<Read>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        travels(&element, Some(Travel::USUAL), (0.0, 0.0, 0.0), false);
        Some(Read(identity(&element)))
    }

    fn change(&self, _native: &IInspectable, held: Self::Held) -> Self::Held {
        held
    }
}

/// How much longer, from `now`, the element of the identity `known` is on its way to where it
/// will stand, in microseconds: nought where it stands there.
pub(crate) fn on_its_way(known: usize, now: u64) -> u64 {
    TRAVELS.with_borrow(|travels| {
        travels
            .get(&known)
            .map_or(0, |standing| standing.until.saturating_sub(now))
    })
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

/// What a moved view keeps with its element: the origin it turns about, which follows the
/// element's size, and the hearing of that size; how it stands, and the way it is on. Dropped,
/// the element stands as layout put it.
pub(crate) struct Stood {
    element: bindings::UIElement,
    origin: Rc<Cell<Centre>>,
    _sized: Option<windows_core::EventRevoker>,
    asked: Moved,
    /// How it stood when it set out, and the way it is on from there.
    way: Option<(Transform, Way)>,
}

impl Drop for Stood {
    fn drop(&mut self) {
        let known = identity(&self.element);
        // Not while the record is read: an element that goes may let go of another.
        let _ = TRAVELS.try_with(|travels| {
            if let Ok(mut travels) = travels.try_borrow_mut() {
                travels.remove(&known);
            }
        });
        // An element that goes is left as it stands. Windows draws it until it has been seen
        // to go, and taking its going off it here ended that at once: until this was so, no
        // element of any program was ever seen to leave.
        // One that goes within another has no going of its own: what holds it goes as one thing.
        if windows_reactor::going() {
            if windows_reactor::goes_within() && self.asked.motion.is_some() {
                let _ = travel(&Motion::still(), &self.element, false);
            }
            return;
        }
        let _ = write(&Transform::new(), Centre::Share(0.5, 0.5), &self.element);
        if self.asked.motion.is_some() {
            let _ = travel(&Motion::still(), &self.element, false);
        }
    }
}

/// The point an element is scaled and turned about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Centre {
    /// So much of its own width and height from its top left corner.
    Share(f64, f64),
    /// So many effective pixels right and down of its top left corner: the place of the thing
    /// it comes out of and goes back into ([`Passage::Out`]).
    Point(f64, f64),
}

fn centre(element: &bindings::UIElement, about: Centre) -> Result<()> {
    let at = match about {
        Centre::Share(across, down) => {
            let size = element.ActualSize()?;
            (size.X * float(across, 0.5), size.Y * float(down, 0.5))
        }
        Centre::Point(right, down) => (float(right, 0.0), float(down, 0.0)),
    };
    element.SetCenterPoint(bindings::Vector3 {
        X: at.0,
        Y: at.1,
        Z: 0.0,
    })
}

/// Writes `transform` to `element` as it stands, in place of any way it was on, turned and
/// scaled about `about`.
fn write(transform: &Transform, about: Centre, element: &bindings::UIElement) -> Result<()> {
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
    centre(element, about)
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
        let way = moving::vector3_between(&c, place(from), place(to), how, Some(UP))?;
        moving::on_element(&element, "Translation", &way.cast()?)?;
    }
    if from.scale != to.scale {
        let way = moving::vector3_between(&c, size(from), size(to), how, None)?;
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
    /// The point the view is scaled about: the thing it comes out of, where its coming or its
    /// going says one; else the origin of its transform.
    fn centre(&self) -> Centre {
        let out = self.motion.and_then(|motion| {
            [motion.enter, motion.leave]
                .into_iter()
                .flatten()
                .find_map(|by| match by {
                    Passage::Out { of, .. } => Some(Centre::Point(of.0, of.1)),
                    Passage::Fade | Passage::Slide(..) | Passage::Scale(_) => None,
                })
        });
        out.unwrap_or(Centre::Share(
            self.transform.origin.0,
            self.transform.origin.1,
        ))
    }

    /// How the view travels, where the person lets Windows show movement.
    fn how(&self) -> Option<Travel> {
        let motion = self.motion?;
        let lasts = motion.travel?;
        crate::windows::motion::shown().then_some(Travel {
            lasts,
            gait: motion.ease.0,
            after: motion.after,
            over: motion.over,
        })
    }
}

impl Setting for Moved {
    type Held = Option<Stood>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        let origin = Rc::new(Cell::new(self.centre()));
        // The thing a view comes out of is a point that no layout moves: it is written now,
        // so that it stands before the view is first seen to come.
        if let Centre::Point(..) = origin.get() {
            let _ = centre(&element, origin.get());
        }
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
        if let Err(refused) = write(&self.transform, self.centre(), &element) {
            crate::windows::told::refused("a transform", &refused);
        }
        if let Some(motion) = &self.motion
            && let Err(refused) = travel(motion, &element, crate::windows::motion::shown())
        {
            crate::windows::told::refused("an element's movement", &refused);
        }
        travels(&element, self.how(), self.transform.shift, true);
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
        if stood.origin.replace(self.centre()) != self.centre() {
            let _ = centre(&stood.element, self.centre());
        }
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
        travels(&stood.element, self.how(), self.transform.shift, true);
        if was.transform == self.transform {
            return Some(stood);
        }
        let seen = match &stood.way {
            Some((from, way)) => on_the_way(from, &was.transform, way.share().0),
            None => was.transform,
        };
        stood.way = None;
        let moved =
            write(&self.transform, self.centre(), &stood.element).and_then(|()| match self.how() {
                Some(how) => {
                    stood.way = Some((seen, Way::begins(how.lasts, how.gait)));
                    set_out(&stood.element, how.lasts, self.transform.shift);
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
///
/// Windows moves an element in one of two ways and never both. One that has a transition of its
/// opacity in use is refused everything asked through `ElementCompositionPreview` (of
/// `GetElementVisual` and of `SetIsTranslationEnabled` alike Windows says that the call "is not
/// allowed on this object at this time, as this object currently has the `OpacityTransition`
/// property in use"), and it holds that property to be in use from the first time
/// anything is written to it, none included. So an element that comes or goes is given its
/// coming and going and no transition; one that does neither is given the transition, by which a
/// change of its opacity travels. (Until this was so the transition was written first on every
/// element with a travel time: the visual was then refused, and nothing after it was ever
/// written, so no element came or went by any movement. Going on past the refusal is worse:
/// Windows then starts an animation of a translation the element was never given, and the
/// program ends.)
fn travel(motion: &Motion, element: &bindings::UIElement, shown: bool) -> Result<()> {
    let passes = motion.enter.is_some() || motion.leave.is_some();
    if !passes {
        // What an earlier motion wrote of a coming and a going is taken off, where Windows lets
        // it: an element that has a transition is refused that too, and never had any.
        let _ = bindings::ElementCompositionPreview::SetImplicitShowAnimation(
            element,
            None::<&bindings::ICompositionAnimationBase>,
        );
        let _ = bindings::ElementCompositionPreview::SetImplicitHideAnimation(
            element,
            None::<&bindings::ICompositionAnimationBase>,
        );
        let Some(time) = motion.travel.filter(|_| shown) else {
            return Ok(());
        };
        let transition = bindings::ScalarTransition::new()?;
        transition.SetDuration(span(time))?;
        return element.SetOpacityTransition(&transition);
    }
    {
        // Where layout moves the element, it travels there from where it stood: see `laid`.
        // Windows runs no movement of its own for it, since an element that is given a
        // transform no longer has its place written where a movement could be hung on it.
        let visual = bindings::ElementCompositionPreview::GetElementVisual(element)?;
        let compositor = visual.cast::<bindings::CompositionObject>()?.Compositor()?;
        let passing = |by: Option<Passage>, coming: bool| {
            let time = match (motion.passing, coming) {
                (Some((coming, _)), true) => coming,
                (Some((_, going)), false) => going,
                (None, _) => PASSAGE,
            };
            by.filter(|_| shown)
                .map(|by| passage(&compositor, by, coming, time, motion.ease.0))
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

/// How many steps a coming or a going is written to Windows in: between two of them Windows
/// goes evenly, so a curve or a spring is followed as closely as an eye can tell.
const STEPS: u8 = 12;

/// The animation of an element's coming, or of its going, by `by`, over `time`. A coming
/// follows `gait`; a going follows it backwards, so that what comes to rest gently sets out
/// gently.
fn passage(
    compositor: &bindings::Compositor,
    by: Passage,
    coming: bool,
    time: Duration,
    gait: crate::logic::moment::Gait,
) -> Result<bindings::ICompositionAnimationBase> {
    let time = span(time);
    let group = compositor.CreateAnimationGroup()?;
    // How far it has come toward standing whole, at each share of the time.
    let here = |through: f64| -> f32 {
        let share = if coming {
            gait.share(through)
        } else {
            gait.share(1.0 - through)
        };
        float(share, 1.0)
    };
    let steps = || (0..=STEPS).map(|step| f64::from(step) / f64::from(STEPS));
    let seen = compositor.CreateScalarKeyFrameAnimation()?;
    seen.cast::<bindings::CompositionAnimation>()?
        .SetTarget(&HSTRING::from("Opacity"))?;
    for through in steps() {
        seen.InsertKeyFrame(float(through, 0.0), here(through).clamp(0.0, 1.0))?;
    }
    seen.cast::<bindings::KeyFrameAnimation>()?
        .SetDuration(time)?;
    group.Add(&seen.cast::<bindings::CompositionAnimation>()?)?;
    let between = |target: &str, far: bindings::Vector3, rest: bindings::Vector3| {
        let moved = compositor.CreateVector3KeyFrameAnimation()?;
        moved
            .cast::<bindings::CompositionAnimation>()?
            .SetTarget(&HSTRING::from(target))?;
        for through in steps() {
            let here = here(through);
            moved.InsertKeyFrame(
                float(through, 0.0),
                bindings::Vector3 {
                    X: far.X + (rest.X - far.X) * here,
                    Y: far.Y + (rest.Y - far.Y) * here,
                    Z: far.Z + (rest.Z - far.Z) * here,
                },
            )?;
        }
        moved
            .cast::<bindings::KeyFrameAnimation>()?
            .SetDuration(time)?;
        group.Add(&moved.cast::<bindings::CompositionAnimation>()?)
    };
    let whole = bindings::Vector3 {
        X: 1.0,
        Y: 1.0,
        Z: 1.0,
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
        // About the element's own centre point, which for a view that comes out of a thing
        // is the place of that thing ([`Centre::Point`]).
        Passage::Scale(by) | Passage::Out { from: by, .. } => {
            let by = float(by, 1.0);
            between(
                "Scale",
                bindings::Vector3 {
                    X: by,
                    Y: by,
                    Z: 1.0,
                },
                whole,
            )?;
        }
    }
    group.cast()
}
