//! Things placed in depth, under a camera she turns.

use std::rc::Rc;

use super::{Angle, Attrs, Paint, SendsOf, ThemeColor, View, Views, collected, element};

/// From where a scene is seen: how far it is turned about its upright axis, how far it is
/// tipped towards her, and how far her eye stands from its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// How far the scene is turned about its upright axis: at a quarter turn, what stood at her
    /// right stands nearest to her.
    pub turn: Angle,
    /// How far the scene is tipped towards her: at nought she looks along the ground, and at a
    /// quarter turn straight down on it.
    pub tilt: Angle,
    /// How far her eye stands from the scene's centre, in the scene's units: the nearer, the
    /// stronger the depth.
    pub distance: f64,
}

impl Camera {
    /// A calm first sight: turned a twelfth of a turn, tipped a twelfth, from 12 units off.
    pub const FIRST: Self = Self {
        turn: Angle::degrees(30.0),
        tilt: Angle::degrees(30.0),
        distance: 12.0,
    };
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
/// Every child is a view like any other: what it holds is pressed where it is drawn, reached by
/// Tab in the order given, and read by a screen reader by its name. What is nearer is drawn
/// larger and over what is further. Nothing here needs a graphics card: where Windows draws in
/// software the scene is drawn the same.
///
/// ```
/// use pamba_windows::view::{Camera, Element as _, Stance, View, button, card, each, scene, text};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(usize),
///     Turned(Camera),
/// }
///
/// struct Till {
///     name: String,
///     at: (f64, f64),
///     taken: u32,
/// }
///
/// // A shop floor: each till a thing she presses, with what it has taken over it.
/// fn floor(tills: &[Till], camera: Camera) -> View<Message> {
///     scene((
///         card("").width(480.0).height(320.0).stance(Stance::Flat),
///         each(tills.iter().enumerate().map(|(at, till)| {
///             button(till.name.as_str())
///                 .on_press(Message::Open(at))
///                 .name(format!("{}, {} taken", till.name, till.taken))
///                 .place(till.at.0, 0.5, till.at.1)
///         })),
///         each(tills.iter().map(|till| {
///             text(till.taken.to_string()).strong().place(till.at.0, 1.4, till.at.1)
///         })),
///     ))
///     .camera(camera)
///     .on_camera(Message::Turned)
///     .name("The shop floor")
///     .into()
/// }
/// # let _ = floor(&[], Camera::FIRST);
/// ```
///
/// **Her hand.** With [`on_camera`](Scene::on_camera) she turns the scene by dragging its
/// ground with a pointer or a finger, and by the arrow keys while the keyboard stands on it;
/// the program is sent the camera she has made, keeps it, and draws with it.
pub fn scene<M>(children: impl Views<M>) -> Scene<M> {
    Scene {
        attrs: Attrs::default(),
        spec: SceneSpec {
            children: collected(children),
            camera: Camera::FIRST,
            unit: 48.0,
            turned: None,
        },
    }
}

impl<M> Scene<M> {
    /// From where the scene is seen.
    pub fn camera(mut self, camera: Camera) -> Self {
        self.spec.camera = camera;
        self
    }

    /// How many effective pixels one unit is at the scene's centre. It is 48 unless this says
    /// otherwise.
    pub fn unit(mut self, pixels: f64) -> Self {
        self.spec.unit = pixels;
        self
    }

    /// She may turn the scene, and the program is sent what `message` makes of the camera she
    /// has made of it.
    pub fn on_camera(mut self, message: impl Fn(Camera) -> M + 'static) -> Self {
        self.spec.turned = Some(Rc::new(message));
        self
    }
}

/// The form of a [`Solid`], in the scene's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// So wide, so high and so deep.
    Block(f64, f64, f64),
    /// Upright, of this radius and this height.
    Cylinder(f64, f64),
}

/// What a [`Solid`] holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SolidSpec {
    pub(crate) form: Form,
    pub(crate) paint: Paint,
}

element! {
    /// A solid body in a scene, as [`block`] and [`cylinder`] give it.
    Solid<M>(SolidSpec) => Solid
}

/// A block in a [`scene`], so wide, so high and so deep in the scene's units, its centre at the
/// [place](super::Element::place) it is given: a counter, a shelf, a bar of a chart whose height
/// is a figure.
///
/// A solid takes the scene's light: its top is brightest, and each side as bright as it is
/// turned to the light, which stands over her left shoulder at no turn and turns with the
/// scene. So she sees which way a thing faces and how high it stands, which flat things cannot
/// show. It is drawn the same where Windows draws in software. Under a contrast theme it is
/// drawn in its paint alone, with an edge.
///
/// A solid takes no press and is said by no screen reader unless it is given a
/// [name](super::Element::name). What she presses and reads on it is another view placed at
/// its face.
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
    Solid {
        attrs: Attrs::default(),
        spec: SolidSpec {
            form: Form::Block(width, height, depth),
            paint: Paint::Theme(ThemeColor::Card),
        },
    }
}

/// An upright cylinder in a [`scene`], of `radius` and `height` in the scene's units, its
/// centre at the [place](super::Element::place) it is given: a table, a tank, a post. It takes
/// the light as a [`block`] does, and its wall is seen to be round by it.
pub fn cylinder<M>(radius: f64, height: f64) -> Solid<M> {
    Solid {
        attrs: Attrs::default(),
        spec: SolidSpec {
            form: Form::Cylinder(radius, height),
            paint: Paint::Theme(ThemeColor::Card),
        },
    }
}

impl<M> Solid<M> {
    /// What the solid is made of: the colour of its faces in full light.
    pub fn paint(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.paint = paint.into();
        self
    }
}
