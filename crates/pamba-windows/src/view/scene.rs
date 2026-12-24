//! Things placed in depth, under a camera she turns.

use std::rc::Rc;

use super::{
    Angle, Attrs, Edges, Paint, Sends, SendsOf, ThemeColor, View, Views, collected, element,
};

/// From where a scene is seen: what it looks at, how far it is turned about its upright axis,
/// how far it is tipped towards her, and how far her eye stands from what it looks at.
///
/// A scene keeps the camera her hand has made of it, as a list keeps how far she has scrolled
/// it: a program gives a camera to say where the scene is first seen from, and gives another
/// to bring the scene there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// How far the scene is turned about its upright axis: at a quarter turn, what stood at her
    /// right stands nearest to her.
    pub turn: Angle,
    /// How far the scene is tipped towards her: at nought she looks along the ground, and at a
    /// quarter turn straight down on it.
    pub tilt: Angle,
    /// How far her eye stands from what it looks at, in the scene's units. At 12 a unit of the
    /// scene is as many effective pixels as the scene's [`unit`](Scene::unit) says; nearer,
    /// everything is drawn larger.
    pub distance: f64,
    /// The place in the scene that stands in the middle of what she sees: so far to her right,
    /// so far up and so far towards her, at no turn.
    pub looks_at: (f64, f64, f64),
}

impl Camera {
    /// A calm first sight of the scene's middle: turned a twelfth of a turn, tipped a twelfth,
    /// from 12 units off.
    pub const FIRST: Self = Self {
        turn: Angle::degrees(30.0),
        tilt: Angle::degrees(30.0),
        distance: 12.0,
        looks_at: (0.0, 0.0, 0.0),
    };

    /// This camera, turned so far about the scene's upright axis.
    #[must_use]
    pub const fn turned(mut self, turn: Angle) -> Self {
        self.turn = turn;
        self
    }

    /// This camera, tipped so far towards her.
    #[must_use]
    pub const fn tilted(mut self, tilt: Angle) -> Self {
        self.tilt = tilt;
        self
    }

    /// This camera, from so many of the scene's units off.
    #[must_use]
    pub const fn from(mut self, distance: f64) -> Self {
        self.distance = distance;
        self
    }

    /// This camera, looking at the place so far to her right, so far up and so far towards
    /// her.
    #[must_use]
    pub const fn looking_at(mut self, right: f64, up: f64, towards: f64) -> Self {
        self.looks_at = (right, up, towards);
        self
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::FIRST
    }
}

/// How a thing stands at its place in a scene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stance {
    /// Upright and facing her however the scene is turned, so that its words are always read:
    /// a figure over a thing, a name, a press.
    #[default]
    Facing,
    /// Upright on the ground and turned about the upright axis to face her, however the scene
    /// is turned: what stands on a floor and is read from every side, as a bar, a post, a
    /// person. It leans back as the scene is tipped, as the ground does.
    Standing,
    /// Lying on the ground, its top away from her at no turn: a floor, a table seen from above.
    Flat,
    /// Upright and turned with the scene, its face turned by this much about the upright axis:
    /// a wall, a screen.
    Upright(Angle),
}

/// What a [`Scene`] holds.
pub(crate) struct SceneSpec<M> {
    pub(crate) children: Vec<View<M>>,
    pub(crate) camera: Camera,
    pub(crate) unit: f64,
    pub(crate) turned: Option<SendsOf<Camera, M>>,
    pub(crate) still: bool,
    pub(crate) clear: Edges,
}

element! {
    /// Things placed in depth, as [`scene`] gives them.
    Scene<M>(SceneSpec<M>) => Scene
}

/// Things placed in depth. Each child says where its centre stands with
/// [`place`](super::Element::place): so far to her right, so far up, and so far towards her, in
/// the scene's own units, from the scene's centre. The scene is seen from its
/// [`camera`](Scene::camera).
///
/// **Solids and flat things stand together.** A [`block`], a [`cylinder`], a [`ball`], a
/// [`cone`], a [`ring`] and a [`prism`] are bodies: lit, shaded by the way each face looks,
/// the nearer in front of the further, each with the shade it casts on the ground. Every other
/// view stands among them as a flat thing: words over a shelf, a card beside a table, a button.
/// Each is a view like any other. It is pressed where it is drawn, reached by the keyboard,
/// and read by a screen reader by its name; a solid too, where it is given a
/// [press](Solid::on_press) or a [name](super::Element::name).
///
/// ```
/// use pamba_windows::view::{Camera, Element as _, ThemeColor, View, block, each, scene, text};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(usize),
/// }
///
/// struct Bay {
///     name: String,
///     at: (f64, f64),
///     /// How full it is, from 0 to 1.
///     full: f64,
/// }
///
/// // A store: each bay a body as high as it is full, pressed where it stands, the one she
/// // looks for in her accent.
/// fn store(bays: &[Bay], sought: Option<usize>) -> View<Message> {
///     scene((
///         each(bays.iter().enumerate().map(|(at, bay)| {
///             let high = 0.2 + 1.8 * bay.full;
///             block(0.9, high, 0.5)
///                 .paint(if sought == Some(at) { ThemeColor::Accent } else { ThemeColor::Neutral })
///                 .on_press(Message::Open(at))
///                 .name(format!("{}, {:.0} per cent full", bay.name, bay.full * 100.0))
///                 .place(bay.at.0, high / 2.0, bay.at.1)
///                 .key(at)
///         })),
///         sought.and_then(|at| bays.get(at)).map(|bay| {
///             text(&bay.name).strong().place(bay.at.0, 2.6, bay.at.1)
///         }),
///     ))
///     .camera(Camera::FIRST)
///     .name("The store")
///     .into()
/// }
/// # let _ = store(&[], None);
/// ```
///
/// **Her hand.** She turns the scene by dragging its ground with a mouse, a pen or a finger,
/// and it goes on turning a little after she lets go. She draws near by the wheel, by a pinch
/// or by Ctrl with plus and minus, towards what her pointer stands on, and moves across it with
/// the right button or with Shift. While the keyboard stands on the ground the arrows turn it,
/// and Home brings back the sight the program gave. The scene keeps the camera she has made:
/// nothing passes through the program while she turns it, so it turns as fast as the screen is
/// drawn however busy the program is. [`on_camera`](Scene::on_camera) tells the program where
/// she left it.
///
/// **What changes is seen to change.** A solid that is given another place, another size or
/// another paint in a later drawing travels, grows and turns colour to it; one that is new
/// rises where it stands, and one that is gone sinks away. Give each solid a
/// [`key`](super::Element::key) where their number or their order changes. Nothing moves for
/// somebody who has turned Windows' animations off.
///
/// **Under a contrast theme** a solid is drawn in the theme's own colours with a line about
/// its outline, since a shade would take from the contrast she asked for.
pub fn scene<M>(children: impl Views<M>) -> Scene<M> {
    Scene {
        attrs: Attrs::default(),
        spec: SceneSpec {
            children: collected(children),
            camera: Camera::FIRST,
            unit: 48.0,
            turned: None,
            still: false,
            clear: Edges::NONE,
        },
    }
}

impl<M> Scene<M> {
    /// From where the scene is seen. It is first seen from here; where a later drawing gives
    /// another camera than the drawing before it, the scene is brought there.
    pub fn camera(mut self, camera: Camera) -> Self {
        self.spec.camera = camera;
        self
    }

    /// How many effective pixels one unit is where the camera looks, from 12 units off. It is
    /// 48 unless this says otherwise.
    pub fn unit(mut self, pixels: f64) -> Self {
        self.spec.unit = pixels;
        self
    }

    /// The program is sent what `message` makes of the camera she has made of the scene, each
    /// time her hand has left it and it has come to rest.
    pub fn on_camera(mut self, message: impl Fn(Camera) -> M + 'static) -> Self {
        self.spec.turned = Some(Rc::new(message));
        self
    }

    /// She cannot turn the scene, draw near or move across it: it is seen as the program's
    /// [`camera`](Self::camera) says.
    pub fn still(mut self) -> Self {
        self.spec.still = true;
        self
    }

    /// The room at the scene's sides that other things stand over, in effective pixels: a bar
    /// of instruments across its top, a panel at its right. What the camera looks at stands in
    /// the middle of what is left.
    pub fn clear(mut self, room: impl Into<Edges>) -> Self {
        self.spec.clear = room.into();
        self
    }
}

/// The form of a [`Solid`], in the scene's units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Form {
    /// So wide, so high and so deep.
    Block(f64, f64, f64),
    /// Upright, of this radius and this height.
    Cylinder(f64, f64),
    /// Of this radius.
    Ball(f64),
    /// Upright, its foot of this radius and its point this high above it.
    Cone(f64, f64),
    /// Upright, of this outer radius, hollow within this inner radius, and this high.
    Ring(f64, f64, f64),
    /// An outline on the ground, each corner so far to her right and so far towards her of the
    /// solid's place, raised this high.
    Prism(Rc<[(f64, f64)]>, f64),
}

impl Form {
    /// How wide, how high and how deep the room is that the form stands in.
    pub(crate) fn room(&self) -> (f64, f64, f64) {
        let length = |length: f64| {
            if length.is_finite() {
                length.max(0.0)
            } else {
                0.0
            }
        };
        match self {
            Self::Block(wide, high, deep) => (length(*wide), length(*high), length(*deep)),
            Self::Cylinder(radius, high) | Self::Cone(radius, high) => {
                (2.0 * length(*radius), length(*high), 2.0 * length(*radius))
            }
            Self::Ball(radius) => {
                let across = 2.0 * length(*radius);
                (across, across, across)
            }
            Self::Ring(outer, _, high) => {
                (2.0 * length(*outer), length(*high), 2.0 * length(*outer))
            }
            Self::Prism(outline, high) => {
                let reach = |of: fn(&(f64, f64)) -> f64| {
                    outline
                        .iter()
                        .map(of)
                        .filter(|at| at.is_finite())
                        .fold(0.0_f64, |most, at| most.max(at.abs()))
                };
                (
                    2.0 * reach(|at| at.0),
                    length(*high),
                    2.0 * reach(|at| at.1),
                )
            }
        }
    }
}

/// What a [`Solid`] holds.
pub(crate) struct SolidSpec<M> {
    pub(crate) form: Form,
    pub(crate) paint: Paint,
    /// How much of a metal's polish it has, from 0 to 1.
    pub(crate) polish: f64,
    /// How much of it is seen, from 0 to 1.
    pub(crate) solid: f64,
    /// How far it is turned about its own upright axis.
    pub(crate) turn: Angle,
    /// Whether it casts its shade on the ground.
    pub(crate) casts: bool,
    pub(crate) press: Option<Sends<M>>,
}

element! {
    /// A solid body in a scene, as [`block`], [`cylinder`], [`ball`], [`cone`], [`ring`] and
    /// [`prism`] give it.
    Solid<M>(SolidSpec<M>) => Solid
}

fn solid<M>(form: Form) -> Solid<M> {
    Solid {
        attrs: Attrs::default(),
        spec: SolidSpec {
            form,
            paint: Paint::Theme(ThemeColor::Card),
            polish: 0.0,
            solid: 1.0,
            turn: Angle::ZERO,
            casts: true,
            press: None,
        },
    }
}

/// A block in a [`scene`], so wide, so high and so deep in the scene's units, its centre at the
/// [place](super::Element::place) it is given: a counter, a shelf, a bar of a chart whose height
/// is a figure.
///
/// A solid is a real body. Windows lights it from above: the face that looks up is drawn in
/// the colour of its [paint](Solid::paint), and each side a little darker by the way it
/// looks, so she sees which way a thing faces and how high it stands. What is nearer covers
/// what is further, and the solid casts its shade on the ground beneath it. It is drawn the
/// same where Windows draws with no graphics card.
///
/// A solid given a [press](Solid::on_press) is pressed where it stands, reached by the
/// keyboard and read by a screen reader by its [name](super::Element::name). One given neither
/// press nor name is scenery.
///
/// ```
/// use pamba_windows::view::{Element as _, ThemeColor, View, block, each, scene, text};
///
/// // What each month took, as a bar as high as its figure, with the figure over it.
/// fn takings(months: &[(&str, f64)]) -> View<()> {
///     scene((
///         each(months.iter().enumerate().map(|(at, (_, taken))| {
///             block(0.6, *taken, 0.6)
///                 .paint(ThemeColor::Accent)
///                 .place(at as f64, taken / 2.0, 0.0)
///         })),
///         each(months.iter().enumerate().map(|(at, (month, taken))| {
///             text(format!("{month}: {taken:.1}")).place(at as f64, taken + 0.4, 0.0)
///         })),
///     ))
///     .name("Takings by month")
///     .into()
/// }
/// # let _ = takings(&[("May", 2.5)]);
/// ```
pub fn block<M>(width: f64, height: f64, depth: f64) -> Solid<M> {
    solid(Form::Block(width, height, depth))
}

/// An upright cylinder in a [`scene`], of `radius` and `height` in the scene's units, its
/// centre at the [place](super::Element::place) it is given: a table, a tank, a post. Its wall
/// is round to the eye.
pub fn cylinder<M>(radius: f64, height: f64) -> Solid<M> {
    solid(Form::Cylinder(radius, height))
}

/// A ball in a [`scene`], of `radius` in the scene's units, its centre at the
/// [place](super::Element::place) it is given: a mark over a thing, a lamp, a head.
pub fn ball<M>(radius: f64) -> Solid<M> {
    solid(Form::Ball(radius))
}

/// An upright cone in a [`scene`], its foot of `radius` and its point `height` above it, its
/// centre at the [place](super::Element::place) it is given: a pin that points at a thing, a
/// roof.
pub fn cone<M>(radius: f64, height: f64) -> Solid<M> {
    solid(Form::Cone(radius, height))
}

/// An upright ring in a [`scene`], of the radius `outer`, hollow within `inner`, and `height`
/// high, its centre at the [place](super::Element::place) it is given: a rim, a plate's edge,
/// a mark laid round a thing.
pub fn ring<M>(outer: f64, inner: f64, height: f64) -> Solid<M> {
    solid(Form::Ring(outer, inner, height))
}

/// An outline on the ground raised `height` high: any shape she can draw from above, as a
/// body. `outline` gives each corner in turn, so far to her right and so far towards her of
/// the [place](super::Element::place) the solid is given; it does not cross itself.
///
/// ```
/// use pamba_windows::view::{Element as _, ThemeColor, View, prism, scene};
///
/// // A counter that turns a corner.
/// fn counter() -> View<()> {
///     scene(
///         prism(
///             [(-2.0, -1.0), (2.0, -1.0), (2.0, 1.0), (1.2, 1.0), (1.2, -0.2), (-2.0, -0.2)],
///             0.9,
///         )
///         .paint(ThemeColor::Card)
///         .place(0.0, 0.45, 0.0)
///         .name("The counter"),
///     )
///     .into()
/// }
/// # let _ = counter();
/// ```
pub fn prism<M>(outline: impl IntoIterator<Item = (f64, f64)>, height: f64) -> Solid<M> {
    solid(Form::Prism(outline.into_iter().collect(), height))
}

impl<M> Solid<M> {
    /// What the solid is made of: the colour of the face that looks up.
    pub fn paint(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.paint = paint.into();
        self
    }

    /// How much of a metal's polish the solid has, from 0, which is matt and takes no gleam,
    /// to 1, which mirrors the sky. It is matt unless this says otherwise.
    pub fn polish(mut self, polish: f64) -> Self {
        self.spec.polish = polish;
        self
    }

    /// How much of the solid is seen, from 0 to 1: at less than 1 what stands behind it shows
    /// through, as through glass or through a thing that is not there yet.
    pub fn seen_through(mut self, solid: f64) -> Self {
        self.spec.solid = solid;
        self
    }

    /// The solid turned by `turn` about its own upright axis.
    pub fn turned(mut self, turn: Angle) -> Self {
        self.spec.turn = turn;
        self
    }

    /// The solid casts no shade on the ground: a thing that hangs, a mark, a light.
    pub fn no_shade(mut self) -> Self {
        self.spec.casts = false;
        self
    }

    /// What the program is sent when she presses the solid: by a pointer or a finger on the
    /// solid itself where it is drawn, and by Enter or the space bar while the keyboard stands
    /// on it.
    pub fn on_press(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.spec.press = Some(Rc::new(move || message.clone()));
        self
    }
}
