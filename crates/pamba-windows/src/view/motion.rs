//! A view drawn moved, scaled and turned from where layout put it, and movement between two
//! drawings.

use std::time::Duration;

use super::Angle;
use crate::logic::moment::Gait;

/// A line a view is turned about, through its [`origin`](Transform::origin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    /// The line out of the screen towards her: a turn in the screen's own plane.
    #[default]
    Out,
    /// The line across the view: a turn tips its top away or towards her.
    Across,
    /// The line down the view: a turn swings its side away or towards her.
    Down,
}

/// A view drawn moved, scaled and turned from where layout put it.
///
/// Layout is not told: the view keeps the room it had, and what stands beside it does not move.
/// A press lands on the view where it is drawn. A turn about [`Axis::Across`] or [`Axis::Down`]
/// is seen in depth where the view stands inside a
/// [`perspective`](super::Element::perspective).
///
/// ```
/// use pamba_windows::view::{Angle, Element as _, Transform, View, card};
///
/// // A card in her hand, a little larger and leaning.
/// fn held(words: &str) -> View<()> {
///     card(words)
///         .transform(Transform::new().scale(1.04).turn(Angle::degrees(-3.0)))
///         .into()
/// }
/// # let _ = held("Visit");
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub(crate) shift: (f64, f64, f64),
    pub(crate) scale: (f64, f64),
    pub(crate) turn: Angle,
    pub(crate) about: Axis,
    pub(crate) origin: (f64, f64),
}

impl Default for Transform {
    fn default() -> Self {
        Self::new()
    }
}

impl Transform {
    /// The view as layout put it.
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
    /// [`perspective`](super::Element::perspective).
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

    /// Turned by `angle` about `axis`. A view is turned about one axis.
    #[must_use]
    pub const fn turn_about(mut self, axis: Axis, angle: Angle) -> Self {
        self.about = axis;
        self.turn = angle;
        self
    }

    /// The point the view is scaled and turned about, as shares of its own width and height from
    /// its top left corner. It is the centre, `(0.5, 0.5)`, unless this says otherwise.
    #[must_use]
    pub const fn origin(mut self, across: f64, down: f64) -> Self {
        self.origin = (across, down);
        self
    }
}

/// How a view comes into a drawing or goes from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Passage {
    /// It fades.
    Fade,
    /// It fades while it slides from, or to, this far right and down of its place.
    Slide(f64, f64),
    /// It fades while it grows from, or shrinks to, this many times its size.
    Scale(f64),
    /// It fades while it comes out of, or goes back into, the thing it belongs to: it grows
    /// out of the point `of`, so far right and so far down of its own top left corner in
    /// effective pixels, from `from` times its size, and shrinks into that point as it goes.
    /// The point is where the thing stands on the glass, which need not lie inside the view:
    /// a sheet of paper taken up from a table comes up out of the table, and is put back into
    /// it. Where a view's coming and its going name two points, both are of its coming.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use pamba_windows::view::{Ease, Element as _, Motion, Passage, View, card};
    ///
    /// // The sheet of what she took in hand, 420 effective pixels left of its thing and 80
    /// // above it: it comes up out of the thing in a quarter of a second, quick at first, and
    /// // goes back a little faster.
    /// fn sheet(of: &str) -> View<()> {
    ///     let thing = Passage::Out { of: (420.0, 80.0), from: 0.06 };
    ///     card(of)
    ///         .motion(
    ///             Motion::still()
    ///                 .enter(thing)
    ///                 .leave(thing)
    ///                 .passing(Duration::from_millis(260), Duration::from_millis(200))
    ///                 .ease(Ease::curve(0.2, 0.8, 0.2, 1.0)),
    ///         )
    ///         .into()
    /// }
    /// # let _ = sheet("Table 4");
    /// ```
    Out {
        /// Where the thing stands: so far right and so far down of the view's top left corner.
        of: (f64, f64),
        /// How many times its size the view has as it sets out from there.
        from: f64,
    },
}

/// How a movement goes from where it begins to where it ends.
///
/// ```
/// use std::time::Duration;
///
/// use pamba_windows::view::{Ease, Motion};
///
/// // Set down with a little weight: it goes past its place and comes back.
/// let set_down = Motion::travel(Duration::from_millis(420)).ease(Ease::spring(0.6));
/// // A designer's own curve, by its two handles.
/// let hers = Motion::travel(Duration::from_millis(300)).ease(Ease::curve(0.3, 0.0, 0.1, 1.0));
/// # let _ = (set_down, hers);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ease(pub(crate) Gait);

impl Ease {
    /// Quick to begin and gentle to rest: how what changes moves unless a program says
    /// otherwise.
    pub const SETTLES: Self = Self(Gait::SETTLES);
    /// Evenly from beginning to end, as a clock's hand goes.
    pub const EVEN: Self = Self(Gait::Curve(0.0, 0.0, 1.0, 1.0));

    /// By a curve from `(0, 0)` to `(1, 1)` whose handles stand at `(x1, y1)` and `(x2, y2)`:
    /// the four numbers of a designer's `cubic-bezier`.
    #[must_use]
    pub const fn curve(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self(Gait::Curve(x1, y1, x2, y2))
    }

    /// As a spring comes to rest: at a `damping` of 1 straight, and the less, the further it
    /// goes past its place and the more it swings, down to 0.1.
    #[must_use]
    pub const fn spring(damping: f64) -> Self {
        Self(Gait::Spring(damping))
    }
}

/// Movement between two drawings: what a drawing changes of a view is travelled to, and the view
/// is seen to come and to go.
///
/// What Pamba draws to show something live moves with nothing said of it: a [`level`](super::level)
/// and a [`dial`](super::dial), a [`figure`](super::figure()), a [`shape`](super::shape()), the
/// shadow of a [`surface`](super::surface) and the solids of a [`scene`](super::scene()). So
/// does every view with a [key](super::Element::key) that a drawing stands in another place:
/// the window knows it for the same thing, and it is seen to go there. A `Motion` given to
/// one of them says how, and [`Motion::still`] that it stands there at once.
///
/// Nothing moves for a person who has turned Windows' animation effects off: each change then
/// stands at once, with nothing for the program to ask or do. So what a program shows by moving,
/// it also shows standing still.
///
/// **What the window moves by itself, it moves while an eye could follow.** One thing that is
/// seen to travel is noticed; twenty that travel every second are noise, restless to work
/// before all day and dear on a computer with small graphics. So where a program draws more
/// than three times within a second, as a board of live figures does, what changes with
/// nothing said of how stands at once, and moves again a second after the drawings have
/// thinned out. A `Motion` given to a view is done whatever the rate: say one on the one thing
/// whose movement is the point.
///
/// ```
/// use std::time::Duration;
///
/// use pamba_windows::view::{Element as _, Motion, Passage, View, card};
///
/// // A visit that travels to the hour it was moved to, and fades in where it is new.
/// fn visit(who: &str) -> View<()> {
///     card(who)
///         .motion(Motion::travel(Duration::from_millis(180)).enter(Passage::Fade))
///         .into()
/// }
/// # let _ = visit("Goma Dirisha");
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub(crate) travel: Option<Duration>,
    pub(crate) ease: Ease,
    pub(crate) enter: Option<Passage>,
    pub(crate) leave: Option<Passage>,
    /// How long after the drawing that asks it the movement begins.
    pub(crate) after: Duration,
    /// How high the way rises at its middle.
    pub(crate) over: f64,
    /// How long its coming takes, and its going, where the program says.
    pub(crate) passing: Option<(Duration, Duration)>,
}

impl Motion {
    /// A change to the view's place or its [`Transform`] is travelled to over `time`; and a
    /// change of its opacity too, where the view is given no [`enter`](Self::enter) and no
    /// [`leave`](Self::leave): Windows lets an element have its comings and goings or a
    /// transition of its opacity, and never both.
    #[must_use]
    pub const fn travel(time: Duration) -> Self {
        Self {
            travel: Some(time),
            ease: Ease::SETTLES,
            enter: None,
            leave: None,
            after: Duration::ZERO,
            over: 0.0,
            passing: None,
        }
    }

    /// No change is travelled to: only the view's coming and going are shown, where they are
    /// given.
    #[must_use]
    pub const fn still() -> Self {
        Self {
            travel: None,
            ease: Ease::SETTLES,
            enter: None,
            leave: None,
            after: Duration::ZERO,
            over: 0.0,
            passing: None,
        }
    }

    /// How a change that is travelled to gets there: [`Ease::SETTLES`] unless this says
    /// otherwise.
    #[must_use]
    pub const fn ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }

    /// The movement begins `delay` after the drawing that asks it, and the thing stands as it
    /// stood until then: one thing starts after another. Six plates that leave the pass in
    /// one drawing, each 70 milliseconds after the one before, are seen to go one by one, and
    /// an eye follows the first.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use pamba_windows::view::{Element as _, Motion, ThemeColor, View, cylinder, each, scene};
    ///
    /// // Each plate travels from the pass to its seat over the guests' heads, half a unit
    /// // up at its highest, one after another.
    /// fn plates(seats: &[(f64, f64)]) -> View<()> {
    ///     scene(each(seats.iter().enumerate().map(|(at, (right, towards))| {
    ///         cylinder(0.14, 0.03)
    ///             .paint(ThemeColor::Caution)
    ///             .motion(
    ///                 Motion::travel(Duration::from_millis(520))
    ///                     .over(0.5)
    ///                     .after(Duration::from_millis(70) * at as u32),
    ///             )
    ///             .place(*right, 0.78, *towards)
    ///             .key(at)
    ///     })))
    ///     .into()
    /// }
    /// # let _ = plates(&[(0.0, 0.0)]);
    /// ```
    #[must_use]
    pub const fn after(mut self, delay: Duration) -> Self {
        self.after = delay;
        self
    }

    /// The way rises: a thing that travels to another place goes up as it sets out and comes
    /// down where it lands, `height` above the straight way at its highest, which is two
    /// fifths of the way along: lifted quickly and set down slowly, as a hand does it. A plate that
    /// travels from the pass to a seat goes over the guests and not through them; a card
    /// that is dealt to another pile is seen to be lifted and set down. For a solid of a
    /// [`scene`](super::scene()) `height` is in the scene's units, upwards; for any other
    /// view it is in effective pixels, up the glass. Its shadow in a scene falls further
    /// from it while it is up.
    #[must_use]
    pub const fn over(mut self, height: f64) -> Self {
        self.over = height;
        self
    }

    /// How long the view takes to come, and how long to go: 180 milliseconds each unless this
    /// says otherwise. A coming follows the motion's [`ease`](Self::ease) and a going follows
    /// it backwards, so that what comes to rest gently sets out gently.
    #[must_use]
    pub const fn passing(mut self, coming: Duration, going: Duration) -> Self {
        self.passing = Some((coming, going));
        self
    }

    /// How the view comes into a drawing.
    #[must_use]
    pub const fn enter(mut self, by: Passage) -> Self {
        self.enter = Some(by);
        self
    }

    /// How the view goes from a drawing. It is seen to go where it has a [key](super::Key)
    /// among its neighbours.
    #[must_use]
    pub const fn leave(mut self, by: Passage) -> Self {
        self.leave = Some(by);
        self
    }
}
