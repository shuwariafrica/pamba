//! Things placed in depth, under a camera she turns.

use std::rc::Rc;

pub use crate::logic::lifted::Lift;
pub use crate::logic::lit::Light;

use super::{
    Angle, Attrs, Edges, Paint, Sends, SendsOf, ThemeColor, View, Views, collected, element,
};

fn length(length: f64) -> f64 {
    if length.is_finite() {
        length.max(0.0)
    } else {
        0.0
    }
}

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
    /// How far her eye stands from what it looks at, in the scene's units. From 12 the scene's
    /// first sight holds everything that stands in it, or, in a scene that says its own
    /// [`unit`](Scene::unit), a unit is as many effective pixels as that says. Nearer,
    /// everything is drawn larger: from 6, twice as large.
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

    /// The scene's middle from straight above, not turned, from 12 units off: where a
    /// [plan](Scene::oblique) is first seen from.
    pub const ABOVE: Self = Self {
        turn: Angle::ZERO,
        tilt: Angle::degrees(90.0),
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
    /// Facing her at its own size however the scene is turned and however near she draws:
    /// what is of the glass and only stands at a place of the scene, so that its words are
    /// always read and always sharp. A figure over a thing, a name, a press.
    #[default]
    Facing,
    /// Upright on the ground and turned about the upright axis to face her, however the scene
    /// is turned: what stands on a floor and is read from every side, as a bar, a post, a
    /// person. It is a thing of the scene: it leans back as the scene is tipped, as the ground
    /// does, and is drawn larger as she draws near.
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
    /// From where it is seen, where the scene says: one that says nothing is a plan.
    pub(crate) camera: Option<Camera>,
    /// How many effective pixels a unit is, where the scene says; where it says none, as many
    /// as have everything in sight in the room the scene is given.
    pub(crate) unit: Option<f64>,
    pub(crate) turned: Option<SendsOf<Camera, M>>,
    /// What the program is sent of how the scene is seen where her hand left the camera.
    pub(crate) seen: Option<SendsOf<Framing, M>>,
    pub(crate) still: bool,
    /// Whether her hand moves across it as it does across a plan, though it is seen through a camera.
    pub(crate) crosses: bool,
    /// Whether it stands behind something else as a picture of the place, and takes nothing.
    pub(crate) backdrop: bool,
    pub(crate) clear: Edges,
    /// What the ground beneath the solids is painted in, where the scene has one.
    pub(crate) ground: Option<Paint>,
    /// How far her eye stands from the glass, in effective pixels, where the scene says.
    pub(crate) eye: Option<f64>,
    /// The angle her eye takes the scene's room in from top to bottom, where the scene says.
    pub(crate) lens: Option<Angle>,
    /// How many equal parts of a turn the scene comes to rest on, where it says.
    pub(crate) rests: Option<u32>,
    /// What the program is told of the room the scene stands in.
    pub(crate) viewed: Option<SendsOf<SceneView, M>>,
    /// What the program is sent each time the camera has come to rest.
    pub(crate) rested: Option<Sends<M>>,
    /// What the camera holds in sight, where the scene says.
    pub(crate) frames: Option<Frames>,
    /// How far up the glass each unit of height is drawn, where the scene is seen as a plan.
    pub(crate) rise: Option<f64>,
    /// How far a shadow falls for each unit its thing is high, where the scene says.
    pub(crate) shade: Option<f64>,
    /// The light that falls on the scene, where it says.
    pub(crate) light: Option<Light>,
    /// What a rectangle she pulls out on the ground says while she pulls, and what it sends.
    pub(crate) span: Option<Spanned<M>>,
}

/// What a rectangle pulled out on the ground says of itself, and what it sends.
pub(crate) type Spanned<M> = (Rc<dyn Fn(Span) -> String>, SendsOf<Span, M>);

/// A rectangle on the ground of a scene, by two of its corners: where her hand went down, and
/// where it is now or was let go. Each corner is so far to her right and so far towards her,
/// in the scene's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Where her hand went down.
    pub from: (f64, f64),
    /// Where her hand is, or let go.
    pub to: (f64, f64),
}

impl Span {
    /// How wide it is, to her right at no turn.
    #[must_use]
    pub fn wide(&self) -> f64 {
        (self.to.0 - self.from.0).abs()
    }

    /// How deep it is, towards her at no turn.
    #[must_use]
    pub fn deep(&self) -> f64 {
        (self.to.1 - self.from.1).abs()
    }

    /// Its corner with the least of each measure, and the one with the most.
    #[must_use]
    pub fn corners(&self) -> ((f64, f64), (f64, f64)) {
        (
            (self.from.0.min(self.to.0), self.from.1.min(self.to.1)),
            (self.from.0.max(self.to.0), self.from.1.max(self.to.1)),
        )
    }
}

/// What a scene's camera holds in sight: two corners of the scene, and the room left clear
/// about them.
#[derive(Clone, Copy)]
pub(crate) struct Frames {
    pub(crate) least: (f64, f64, f64),
    pub(crate) most: (f64, f64, f64),
    pub(crate) margins: Edges,
}

/// The room a scene stands in, and its measure there: what a program reckons by how large a
/// thing of the scene stands on the glass, so that the thing says as much as it has room for.
///
/// A thing `wide` units across, seen from a [camera](Camera) `distance` units off, stands
/// `wide * unit * 12.0 / distance` effective pixels wide where the camera looks.
///
/// ```
/// use pamba_windows::view::{Angle, Camera, SceneView};
///
/// // A room four units wide in a scene that fits a large screen, seen from 6 units off.
/// let view = SceneView { size: (2560.0, 1300.0), unit: 96.0, letters: 1.0 };
/// assert_eq!(view.on_glass(4.0, 6.0), 768.0);
///
/// // A table top two units wide and one deep, seen from 12 units off, tipped a third of a
/// // quarter turn: the room its face has on the glass.
/// let eye = Camera::FIRST.turned(Angle::ZERO).tilted(Angle::degrees(30.0));
/// let (wide, high) = view.lying(2.0, 1.0, eye);
/// assert_eq!(wide, 192.0);
/// assert!((high - 48.0).abs() < 1e-9);
///
/// // Its number at 30, or as large as stands in that room where she reads large letters.
/// assert_eq!(view.fitted(30.0, high), 30.0);
/// let large = SceneView { letters: 2.0, ..view };
/// assert!(large.fitted(30.0, high) < 20.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneView {
    /// How wide and how high the scene's room is, in effective pixels.
    pub size: (f64, f64),
    /// How many effective pixels one unit is where the camera looks, from 12 units off: what
    /// the scene's own [`unit`](Scene::unit) says, or what fits the scene to its room. For a
    /// scene that [frames](Scene::frames) a part of itself it is told so that
    /// [`on_glass`](Self::on_glass), asked with the distance of the camera the program gave,
    /// is what stands on the glass, however far off the frame has the eye stand.
    pub unit: f64,
    /// How many times their size Windows draws letters, as she has set the size of its text:
    /// from 1 to 2.25. A thing of a scene has the room the scene gives it, which her setting
    /// does not make larger, so what is written on it is reckoned with this.
    pub letters: f64,
}

impl SceneView {
    /// How many effective pixels a length of `units` takes on the glass where the camera
    /// looks, seen from `distance` units off.
    #[must_use]
    pub fn on_glass(&self, units: f64, distance: f64) -> f64 {
        if distance > 0.0 {
            units * self.unit * 12.0 / distance
        } else {
            0.0
        }
    }

    /// The upright room on the glass, in effective pixels, of a rectangle that lies on the
    /// ground where `camera` looks: `wide` units to her right and `deep` units towards her at
    /// no turn. It is what a face laid over a table top, a rug or a bay is sized by, so that
    /// it stays within the thing however the camera is turned and tipped. How much further
    /// things narrow under a wide [lens](Scene::lens) is left out.
    #[must_use]
    pub fn lying(&self, wide: f64, deep: f64, camera: Camera) -> (f64, f64) {
        let (turn, tilt) = (camera.turn.as_radians(), camera.tilt.as_radians());
        let by = self.on_glass(1.0, camera.distance);
        let across = (wide * turn.cos()).abs() + (deep * turn.sin()).abs();
        let away = (wide * turn.sin()).abs() + (deep * turn.cos()).abs();
        (across * by, away * tilt.sin().abs() * by)
    }

    /// The size to give words that should stand `size` high and must stand within `room`
    /// effective pixels of height: `size`, which Windows draws as large as she has set its
    /// text, or less where that would not stand in the room. So letters grow as she asks as
    /// far as the thing they are written on lets them, and are never cut.
    #[must_use]
    pub fn fitted(&self, size: f64, room: f64) -> f64 {
        // A line of words is a third higher than the size of its letters.
        let letters = if self.letters.is_finite() {
            self.letters.max(1.0)
        } else {
            1.0
        };
        size.min(room / (1.33 * letters)).max(1.0)
    }
}

/// How a scene that [frames](Scene::frames) a part of itself is seen in its room, reckoned
/// before the scene is drawn: where a place of it comes to stand on the glass, and how large
/// a thing stands there.
///
/// Under a [lens](Scene::lens) what is further from her is drawn the smaller, so one measure
/// does not hold all over a scene: a table at the far wall has less room on the glass than
/// the same table at the near one. A program that writes on its things as much as each has
/// room for asks the measure at the place where the thing stands. It gives what it gives the
/// scene (its camera, its lens, the corners it frames and their margins) and the room the
/// scene will have, and is answered as the scene will be drawn in that room.
///
/// ```
/// use pamba_windows::view::{Angle, Camera, Framing};
///
/// // A floor twenty metres by fourteen, tipped towards her, seen through a lens of 30 degrees
/// // in a room 1200 by 800 with 24 clear at each side.
/// let camera = Camera::FIRST.turned(Angle::ZERO).tilted(Angle::degrees(52.0));
/// let framing = Framing::new(
///     camera,
///     Angle::degrees(30.0),
///     (-10.0, 0.0, -7.0),
///     (10.0, 0.0, 7.0),
///     24.0,
///     (1200.0, 800.0),
/// );
/// // A table at the far wall has less room than the same table at the near one.
/// let (far, near) = (framing.unit_at((0.0, 0.0, -7.0)), framing.unit_at((0.0, 0.0, 7.0)));
/// assert!(far < near);
/// // What the frame names stands within the margins.
/// let (left, _) = framing.on_glass((-10.0, 0.0, 7.0)).unwrap();
/// assert!(left >= 23.0);
/// // With no lens nothing narrows, and one measure holds everywhere.
/// let flat = Framing::new(camera, Angle::ZERO, (-10.0, 0.0, -7.0), (10.0, 0.0, 7.0), 24.0, (1200.0, 800.0));
/// assert!((flat.unit_at((0.0, 0.0, -7.0)) - flat.unit_at((0.0, 0.0, 7.0))).abs() < 0.01);
/// // A frame far larger than the camera's own distance is framed like any other: a yard some
/// // four hundred metres across, from a camera twelve units off, on a small screen.
/// let yard = Framing::new(camera, Angle::degrees(30.0), (-210.0, 0.0, -155.0), (210.0, 0.0, 0.0), 16.0, (1366.0, 720.0));
/// let (left, _) = yard.on_glass((-210.0, 0.0, 0.0)).unwrap();
/// let (right, _) = yard.on_glass((210.0, 0.0, 0.0)).unwrap();
/// assert!(left >= 15.0 && right <= 1351.0 && right - left > 600.0);
/// assert!(yard.unit_at((0.0, 0.0, 0.0)) < 4.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    seen: crate::logic::scene::Seen,
    camera: Camera,
    room: (f64, f64),
}

impl Framing {
    /// How a scene is seen that is given `camera` and `lens`, and
    /// [frames](Scene::frames) what stands between `least` and `most` with `margins` clear
    /// about it, in a room `room` effective pixels wide and high.
    #[must_use]
    pub fn new(
        camera: Camera,
        lens: Angle,
        least: (f64, f64, f64),
        most: (f64, f64, f64),
        margins: impl Into<Edges>,
        room: (f64, f64),
    ) -> Self {
        use crate::logic::scene::{Eye, Framed, Seen, fit, framed};
        let margins = margins.into();
        let corner = |a: f64, b: f64| (a.min(b), a.max(b));
        let (right, up, towards) = (
            corner(least.0, most.0),
            corner(least.1, most.1),
            corner(least.2, most.2),
        );
        let frame = Framed {
            least: [right.0, up.0, towards.0],
            most: [right.1, up.1, towards.1],
            margins: (
                margins.left.max(0.0),
                margins.top.max(0.0),
                margins.right.max(0.0),
                margins.bottom.max(0.0),
            ),
        };
        // Any measure will do: the frame says how large the scene is drawn.
        let unit = 48.0;
        let eye = Eye::Lens(lens.as_degrees()).pixels(room.1, unit);
        // But a camera has to see what it frames before its frame can be reckoned, and what
        // lies hundreds of units across stands behind an eye a dozen units off. So the scene
        // is first drawn as large as has everything between the corners in sight, as the
        // stage fits a scene to its room, and is framed from there.
        let middle = Camera {
            looks_at: (
                f64::midpoint(right.0, right.1),
                f64::midpoint(up.0, up.1),
                f64::midpoint(towards.0, towards.1),
            ),
            ..camera
        };
        let free = (
            room.0 - frame.margins.0 - frame.margins.2,
            room.1 - frame.margins.1 - frame.margins.3,
        );
        let fitted = fit(
            middle,
            unit,
            (Some(eye), None),
            frame.least,
            frame.most,
            free,
        );
        let sight = |by: Camera| Seen::new(by, unit).seen_from(Some(eye)).fitted(fitted);
        let camera = framed(camera, &frame, room, |by, spot| sight(by).drawn(spot));
        Self {
            seen: sight(camera),
            camera,
            room,
        }
    }

    /// How the scene is seen from `camera` in a room `room` wide and high, as the stage that
    /// draws it reckons: what a program is sent where her hand has left the camera
    /// ([`Scene::on_seen`]).
    pub(crate) const fn seen_as(
        seen: crate::logic::scene::Seen,
        camera: Camera,
        room: (f64, f64),
    ) -> Self {
        Self { seen, camera, room }
    }

    /// How many effective pixels one unit of the scene is across the glass at `place`, so far
    /// to her right, up and towards her: what a thing that faces her there is sized by.
    /// Nought where the place stands at her eye or behind it.
    #[must_use]
    pub fn unit_at(&self, place: (f64, f64, f64)) -> f64 {
        self.seen
            .scale(place)
            .map_or(0.0, |by| by * self.seen.unit())
    }

    /// Where `place` comes to stand: so many effective pixels from the room's left and from
    /// its top. None where it stands at her eye or behind it.
    #[must_use]
    pub fn on_glass(&self, place: (f64, f64, f64)) -> Option<(f64, f64)> {
        self.seen
            .drawn(place)
            .map(|(right, down)| (right + self.room.0 / 2.0, down + self.room.1 / 2.0))
    }

    /// The upright room on the glass, in effective pixels, of a rectangle that lies level
    /// with its middle at `place`: `wide` units to her right and `deep` units towards her at
    /// no turn. It is what a face laid over a table top, a roof or a bay is sized by, there.
    #[must_use]
    pub fn lying(&self, place: (f64, f64, f64), wide: f64, deep: f64) -> (f64, f64) {
        let (turn, tilt) = (self.camera.turn.as_radians(), self.camera.tilt.as_radians());
        let by = self.unit_at(place);
        let across = (wide * turn.cos()).abs() + (deep * turn.sin()).abs();
        let away = (wide * turn.sin()).abs() + (deep * turn.cos()).abs();
        (across * by, away * tilt.sin().abs() * by)
    }
}

element! {
    /// Things placed in depth, as [`scene`] gives them.
    Scene<M>(SceneSpec<M>) => Scene
}

/// Things placed in depth. Each child says where its centre stands with
/// [`place`](super::Element::place): so far to her right, so far up, and so far towards her, in
/// the scene's own units, from the scene's centre.
///
/// **A scene is a plan unless it says its camera.** With nothing said it is seen from straight
/// above with its height drawn up the glass, as [`oblique`](Scene::oblique) says: each thing
/// where it is and as large as it is wherever it stands, which is how a place is drawn that
/// is pressed all day. A scene that says a [`camera`](Scene::camera) is seen through it,
/// turned and tipped, the far side smaller: a place she walks about in and looks at from
/// every side.
///
/// **Solids and flat things stand together.** A [`block`], a [`cylinder`], a [`ball`], a
/// [`cone`], a [`ring`] and a [`prism`] are bodies: lit, shaded by the way each face looks,
/// the nearer in front of the further, each with the shade it casts on the ground. Every other
/// view stands among them as a flat thing: words over a shelf, a card beside a table, a button.
/// Each is a view like any other. It is pressed where it is drawn, reached by the keyboard,
/// and read by a screen reader by its name; a solid too, where it is given a
/// [press](Solid::on_press) or a [name](super::Element::name).
///
/// **Words on a thing are no wall before it.** A flat thing that answers no pointer (words, a
/// picture, a plain surface, with no press, tip or menu anywhere in it) lets a press through
/// to whatever stands behind it. So a name written on a solid can be pressed as the solid:
/// the name is where a hand lands first.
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
/// **Her hand, through a camera.** She turns the scene by dragging its ground with a mouse, a
/// pen or a finger, and it goes on turning a little after she lets go. She draws near by the
/// wheel or by Ctrl with plus and minus, towards what her pointer stands on, and moves across
/// it with the right button or with Shift. **On a plan** a drag moves the ground instead, no
/// further than what stands on it reaches, and the right button or Shift turns it; so it is
/// through a camera too where the scene says [`drags_across`](Scene::drags_across).
///
/// **By keys alone** a scene is two stops of the Tab key, however many things stand in it. The
/// first is its ground: the arrows turn it, or move across it where it is a plan, and its
/// [name](super::Element::name) is said as the keyboard comes to it. The second is its things: the keyboard comes to the first of
/// them, and an arrow takes it to the nearest thing that way on the glass, as she sees them,
/// whichever way the scene is turned; the eye goes with it where that thing stands out of
/// sight. Enter and the space bar press what it stands on, and Tab leaves the scene. From
/// anywhere in it, Ctrl with an arrow turns it, Ctrl with plus and minus draws near, and Home
/// brings back the sight the program gave. Her hand tips it no flatter than a sixth of a
/// quarter turn above the ground, where a place can still be read. The scene keeps the camera
/// she has made: nothing passes through the program while she turns it, so it turns as fast
/// as the screen is drawn however busy the program is. [`on_camera`](Scene::on_camera) tells
/// the program where she left it.
///
/// **What changes is seen to change.** A solid that is given another place, another size or
/// another paint in a later drawing travels, grows and turns colour to it; one that is new
/// rises where it stands, and one that is gone sinks away. Give each solid a
/// [`key`](super::Element::key) where their number or their order changes: a thing with no
/// key is known by its number among those it was given with, so when one comes or goes every
/// thing after it is taken for another, and each of those sinks and rises. The program's log
/// is told once where that happens. Nothing moves for somebody who has turned Windows'
/// animations off: each change stands at once.
///
/// **Under a contrast theme** the scene is a line drawing in the theme's own colours, since a
/// shade would take from the contrast she asked for. Every solid is drawn by its edges: empty,
/// in the theme's ground, with edges of the colour of its words, or filled the other way
/// about. A solid is filled where its paint is one of the theme's that stands out (the
/// accent, which takes the theme's pair for what is chosen; caution, what is wrong, what is
/// well), where it is [exact](Solid::exact), and where a colour of the program's own stands
/// out from the scene's ground by day, three to one or more: the dark seat on the pale floor
/// is still the filled seat among empty ones. A [lamp](lamp()) is a ring about what calls.
/// Nothing is shaded, nothing casts, and a change stands at once. A theme has two colours
/// and a pair, so what three paints told apart is told in a [name](super::Element::name)
/// and in words beside the thing too.
pub fn scene<M>(children: impl Views<M>) -> Scene<M> {
    Scene {
        attrs: Attrs::default(),
        spec: SceneSpec {
            children: collected(children),
            camera: None,
            unit: None,
            turned: None,
            seen: None,
            still: false,
            crosses: false,
            backdrop: false,
            clear: Edges::NONE,
            ground: None,
            eye: None,
            lens: None,
            rests: None,
            viewed: None,
            rested: None,
            frames: None,
            rise: None,
            shade: None,
            light: None,
            span: None,
        },
    }
}

impl<M> Scene<M> {
    /// From where the scene is seen, which makes it a place seen through a camera and no
    /// plan, unless it also says [`oblique`](Self::oblique). It is first seen from here; where a later drawing gives
    /// another camera than the drawing before it, the scene is brought there, by Windows'
    /// compositor, in some two fifths of a second, or as the scene's
    /// [`motion`](super::Element::motion) says. A camera given while it is on its way turns
    /// it aside from where it is.
    pub fn camera(mut self, camera: Camera) -> Self {
        self.spec.camera = Some(camera);
        self
    }

    /// How many effective pixels one unit is where the camera looks, from 12 units off: a
    /// scene drawn to a measure of the program's own, which stays that large whatever room it
    /// is given.
    ///
    /// A scene that says none fits its room: from 12 units off, the sight it is first given
    /// holds everything that stands in it, with a margin about it, on a small screen and on a
    /// large one, and as its window is made larger and smaller.
    ///
    /// A scene that [frames](Self::frames) a part of itself is drawn as large as the frame
    /// asks, whatever unit it says: how large a thing then stands is what
    /// [`on_view`](Self::on_view) tells, and not what the program reckons from this unit.
    pub fn unit(mut self, pixels: f64) -> Self {
        self.spec.unit = Some(pixels);
        self
    }

    /// The program is sent what `message` makes of the camera she has made of the scene, each
    /// time her hand has left it and it has come to rest.
    pub fn on_camera(mut self, message: impl Fn(Camera) -> M + 'static) -> Self {
        self.spec.turned = Some(Rc::new(message));
        self
    }

    /// The program is sent what `message` makes of how the scene is seen, each time her hand
    /// has left the camera and it has come to rest: a [`Framing`], which answers how large a
    /// thing stands at any place of the scene from there, and where on the glass.
    ///
    /// It is how the things of a scene say more as she draws near to them by herself, with
    /// the wheel, a drag or the keys, and less as she draws away: a map that names its
    /// streets once they are wide enough to hold a name. The program keeps what it is sent
    /// and writes on each thing as much as [`unit_at`](Framing::unit_at) gives it room for,
    /// exactly as it does with the [`Framing`] it reckons itself for a sight it
    /// [frames](Self::frames). Nothing is sent while the camera travels, so what is costly
    /// to make is made once, where the eye rests.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, Framing, View, block, each, scene, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Seen(Framing),
    /// }
    ///
    /// // A yard of forty bays. Each says its number where a bay is forty effective pixels
    /// // wide or more, from wherever she has brought her eye.
    /// fn yard(seen: Option<Framing>) -> View<Message> {
    ///     let at = |bay: u32| (f64::from(bay % 10) * 4.0 - 18.0, f64::from(bay / 10) * 6.0 - 9.0);
    ///     let named = |bay: &u32| {
    ///         let (right, towards) = at(*bay);
    ///         seen.is_some_and(|seen| seen.unit_at((right, 0.2, towards)) * 3.0 >= 40.0)
    ///     };
    ///     scene((
    ///         each((0..40).map(|bay| block(3.0, 0.2, 5.0).place(at(bay).0, 0.1, at(bay).1).key(bay))),
    ///         each((0..40).filter(named).map(|bay| text(bay.to_string()).place(at(bay).0, 0.3, at(bay).1))),
    ///     ))
    ///     .on_seen(Message::Seen)
    ///     .into()
    /// }
    /// # let _ = yard(None);
    /// ```
    pub fn on_seen(mut self, message: impl Fn(Framing) -> M + 'static) -> Self {
        self.spec.seen = Some(Rc::new(message));
        self
    }

    /// The program is sent what `message` makes of the room the scene stands in and its
    /// measure there, as it first stands and whenever its window changes size: see
    /// [`SceneView`]. It is how a thing of a scene says more where it stands larger, on a wide
    /// screen and as the eye draws near, with no press.
    pub fn on_view(mut self, message: impl Fn(SceneView) -> M + 'static) -> Self {
        self.spec.viewed = Some(Rc::new(message));
        self
    }

    /// The program is sent `message` each time the camera has come to rest after going
    /// somewhere: where a drawing sent it (another [`camera`](Self::camera), other corners to
    /// [frame](Self::frames)), and where her hand left it. Where she has turned movement off
    /// it comes at once.
    ///
    /// It is how a scene answers a press before it has made everything the press leads to:
    /// the program draws the new sight with what already stands, so that the eye sets out
    /// in the same moment, and adds what is costly to make (the words of every thing of a
    /// place she has gone into) once the eye is there and nothing moves. A drawing that
    /// gives the scene the sight it already has sends nothing, since nothing went anywhere.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, block, each, scene, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Arrived,
    /// }
    ///
    /// // A yard seen whole, or one bay of it from near. The bays' names are written only
    /// // once her eye has arrived, so that it sets out at her press.
    /// fn yard(near: Option<f64>, arrived: bool) -> View<Message> {
    ///     let bays = [-6.0, -2.0, 2.0, 6.0];
    ///     let place = scene((
    ///         each(bays.iter().map(|right| block(3.0, 0.2, 5.0).place(*right, 0.1, 0.0).key(right.to_bits()))),
    ///         each(bays.iter().filter(|_| near.is_some() && arrived).map(|right| {
    ///             text(format!("Bay at {right}")).place(*right, 0.3, 0.0)
    ///         })),
    ///     ))
    ///     .on_rest(Message::Arrived);
    ///     match near {
    ///         Some(right) => place.frames((right - 2.0, 0.0, -3.0), (right + 2.0, 0.2, 3.0), 24.0),
    ///         None => place.frames((-8.0, 0.0, -3.0), (8.0, 0.2, 3.0), 24.0),
    ///     }
    ///     .into()
    /// }
    /// # let _ = yard(None, true);
    /// ```
    pub fn on_rest(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.spec.rested = Some(Rc::new(move || message.clone()));
        self
    }

    /// She cannot turn the scene, draw near or move across it: it is seen as the program's
    /// [`camera`](Self::camera) says.
    pub fn still(mut self) -> Self {
        self.spec.still = true;
        self
    }

    /// Her hand moves across the scene by a plain drag, as it does across a plan, though the
    /// scene is seen through a camera: for a place she works in, which keeps the way round that
    /// she knows it by. The right button or Shift turns it, and so does Ctrl with an arrow; an
    /// arrow alone moves across it. What she looks at stays over what stands there, so that no
    /// drag takes the place out of sight, and Home brings back the sight the program gave.
    ///
    /// ```
    /// use pamba_windows::view::{Camera, Element as _, View, block, scene};
    ///
    /// // A dining room, moved under her hand and never turned round by a brush of it.
    /// fn room(tables: Vec<View<()>>) -> View<()> {
    ///     scene(tables).camera(Camera::FIRST).drags_across().name("The room").into()
    /// }
    /// # let _ = room(vec![block(0.9, 0.7, 0.9).into()]);
    /// ```
    pub fn drags_across(mut self) -> Self {
        self.spec.crosses = true;
        self
    }

    /// The scene stands behind what she works on, as a picture of the place: its solids, on its
    /// ground, under its light and its lamps, and nothing else.
    ///
    /// A cook's tickets lie over her kitchen, and a form over the room it is about. What lies
    /// behind her work is there to say where she is. It is not there to be worked in, so nothing
    /// of a backdrop takes a press, the pointer or a key, she cannot turn it, it is no stop of
    /// Tab, and a screen reader is told nothing of it. Words and every other view that stand
    /// among its solids are not made at all, since a word is a thing to read: the same scene
    /// that she works in one moment can stand behind her work the next, written once.
    ///
    /// ```
    /// # use pamba_windows::view::{block, layers, scene, text, Element, Scene, View};
    /// # #[derive(Clone)] enum Message { Table(u32) }
    /// fn room() -> Scene<Message> {
    ///     scene((
    ///         block(1.2, 0.75, 0.8).on_press(Message::Table(4)).name("Table 4").place(0.0, 0.0, 0.0),
    ///         text("4").place(0.0, 0.8, 0.0),
    ///     ))
    /// }
    /// // Her tickets over the room they are for: the room says where she is, and only the
    /// // tickets are pressed and read.
    /// fn pass(tickets: View<Message>) -> View<Message> {
    ///     layers((room().backdrop(), tickets)).into()
    /// }
    /// # let _ = pass(text("Table 4: two plates").into());
    /// ```
    pub fn backdrop(mut self) -> Self {
        self.spec.backdrop = true;
        self
    }

    /// The room at the scene's sides that other things stand over, in effective pixels: a bar
    /// of instruments across its top, a panel at its right. What the camera looks at stands in
    /// the middle of what is left.
    pub fn clear(mut self, room: impl Into<Edges>) -> Self {
        self.spec.clear = room.into();
        self
    }

    /// The camera holds in sight what stands between two corners of the scene, each so far to
    /// her right, so far up and so far towards her: turned and tipped as the scene's
    /// [`camera`](Self::camera) says, it stands as far off and looks at such a place that the
    /// room between the corners fills the scene's own room, less `margins` effective pixels
    /// at its sides, and stands in the middle of what the margins leave. What the camera says
    /// of its distance and of what it looks at is then not asked, nor what the scene says of
    /// its [`unit`](Self::unit): the frame says how large the scene is drawn, and
    /// [`on_view`](Self::on_view) tells the program its measure there.
    ///
    /// It holds in every room: on a small screen and on a large one, and as the window is
    /// made larger and smaller, the same corners stand at the same margins. Where a later
    /// drawing names other corners the eye goes there, as a camera given anew does: a floor
    /// whole, then the one table that stands open with what it opened into beside it.
    ///
    /// ```
    /// use pamba_windows::view::{Angle, Camera, Element as _, Scene, block, scene};
    ///
    /// // A floor twenty metres by fourteen, whole; or one table of it, with room at the
    /// // right for the card that stands open beside it.
    /// fn floor(open: Option<(f64, f64)>) -> Scene<()> {
    ///     let place = scene(block(20.0, 0.1, 14.0).floor().place(0.0, 0.0, 0.0))
    ///         .camera(Camera::FIRST.turned(Angle::ZERO).tilted(Angle::degrees(52.0)));
    ///     match open {
    ///         Some((right, towards)) => place.frames(
    ///             (right - 1.5, 0.0, towards - 1.5),
    ///             (right + 1.5, 1.0, towards + 1.5),
    ///             (24.0, 24.0, 360.0, 24.0),
    ///         ),
    ///         None => place.frames((-10.0, 0.0, -7.0), (10.0, 0.0, 7.0), 24.0),
    ///     }
    /// }
    /// # let _ = floor(None);
    /// ```
    pub fn frames(
        mut self,
        least: (f64, f64, f64),
        most: (f64, f64, f64),
        margins: impl Into<Edges>,
    ) -> Self {
        self.spec.frames = Some(Frames {
            least,
            most,
            margins: margins.into(),
        });
        self
    }

    /// The scene is seen as a plan with height: from straight above, as a floor is drawn on
    /// paper, with each unit of a thing's height drawn `rise` units straight up the glass. A
    /// scene that says neither this nor a [`camera`](Self::camera) is a plan at a rise of
    /// 0.62.
    ///
    /// What lies on the ground is then where it is and as large as it is wherever it stands:
    /// a table at the far wall is as large as one at the near wall, a room is a rectangle,
    /// no line leans, and a thing `wide` units across is
    /// [`on_glass(wide, distance)`](SceneView::on_glass) effective pixels wide all over the
    /// scene, and as much for each unit it is deep. A floor that is twice as wide as deep
    /// fills a room that is. It is how a place is drawn that is pressed all day: a floor of
    /// tables, a yard, a counter of goods. A rise of some six tenths shows a body's front
    /// beneath its top, lit as a body; at nought it is a flat plan.
    ///
    /// Of the scene's [`camera`](Self::camera) its turn, its distance and what it looks at
    /// are kept, and how it is tipped is not asked. Her hand is a plan's: a drag moves the
    /// ground with it, the wheel draws near to what her pointer stands on, and the right
    /// button or Shift turns the plan about its upright axis; she cannot tip it. On its
    /// ground the arrow keys move across it, and Ctrl with the left and the right arrow
    /// turns it.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, ThemeColor, View, block, each, scene, text};
    ///
    /// // A floor of tables, each a top on four legs' height, its number on it.
    /// fn floor(tables: &[(u32, f64, f64)]) -> View<()> {
    ///     scene((
    ///         block(20.0, 0.1, 12.0).floor().place(0.0, 0.0, 0.0),
    ///         each(tables.iter().map(|(number, right, towards)| {
    ///             block(1.2, 0.75, 1.2)
    ///                 .paint(ThemeColor::Card)
    ///                 .place(*right, 0.375, *towards)
    ///                 .name(format!("Table {number}"))
    ///                 .key(*number)
    ///         })),
    ///         each(tables.iter().map(|(number, right, towards)| {
    ///             text(number.to_string()).strong().place(*right, 0.76, *towards)
    ///         })),
    ///     ))
    ///     .oblique(0.62)
    ///     .frames((-10.0, 0.0, -6.0), (10.0, 0.75, 6.0), 24.0)
    ///     .name("The floor")
    ///     .into()
    /// }
    /// # let _ = floor(&[(1, 0.0, 0.0)]);
    /// ```
    pub fn oblique(mut self, rise: f64) -> Self {
        self.spec.rise = Some(crate::logic::scene::risen(rise));
        self
    }

    /// She pulls out a rectangle on the ground: a room to be let, a bed to be dug, the part of
    /// a yard a delivery will take. A drag that begins on the ground lays the rectangle there
    /// from where her hand went down to where it is, in the scene's units, and what `says`
    /// makes of it is written beside her hand as she pulls: its size, in the program's own
    /// words and measure. When she lets go, the program is sent what `message` makes of it. A
    /// rectangle with no width or no depth sends nothing.
    ///
    /// A scene that takes such a rectangle no longer turns, or moves as a plan, by a plain
    /// drag on its ground: the right button and Shift still move across it, and the keys
    /// turn it. Nothing is pulled out by keys.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, Scene, Span, block, scene};
    ///
    /// enum Message {
    ///     Marked(Span),
    /// }
    ///
    /// // A yard in metres: she marks out where a delivery will stand.
    /// fn yard() -> Scene<Message> {
    ///     scene(block(30.0, 0.1, 20.0).floor().place(0.0, 0.0, 0.0)).on_span(
    ///         |span| format!("{:.1} m by {:.1} m", span.wide(), span.deep()),
    ///         Message::Marked,
    ///     )
    /// }
    /// # let _ = yard();
    /// ```
    pub fn on_span(
        mut self,
        says: impl Fn(Span) -> String + 'static,
        message: impl Fn(Span) -> M + 'static,
    ) -> Self {
        self.spec.span = Some((Rc::new(says), Rc::new(message)));
        self
    }

    /// How long the scene's shadows are: a thing's shadow lies `reach` units along the ground
    /// for each unit the thing is high, to her right. A scene seen through a camera casts at
    /// 0.55 where it says nothing, as a lamp at her shoulder does. A plan casts at 0.2: its
    /// rise already shows how high a thing stands, and a shadow there only says that the
    /// thing stands on the ground, without reaching what stands beside it. At nought nothing
    /// casts. A thing made taller in a later drawing is seen to cast further.
    pub fn shade(mut self, reach: f64) -> Self {
        self.spec.shade = Some(if reach.is_finite() {
            reach.clamp(0.0, 4.0)
        } else {
            0.0
        });
        self
    }

    /// The light that falls on the scene: one light that has a place in the sky and throws
    /// each solid's shade on the ground and on the others, the sky, and how much of what its
    /// [lamps](lamp) give the scene takes. A scene that says nothing stands in open daylight
    /// ([`Light::OPEN`]), in which a face that looks up is near the colour the program gave
    /// it.
    ///
    /// The paints of a place need not change with its hour: the same floor is pale under
    /// [`Light::DAY`] and dim under [`Light::NIGHT`], where its lamps are the light there is,
    /// and [`Light::toward`] gives every hour between.
    ///
    /// A scene is lit so where it has a [ground](Self::ground) of its own and the computer
    /// draws it by Pamba's own renderer; under a contrast theme, and where Windows' own
    /// scene renderer draws it, a solid is lit as that renderer lights every solid.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, Light, ThemeColor, View, block, lamp, scene};
    ///
    /// // A room as the evening comes: `dusk` runs from 0 by day to 1 by night.
    /// fn room(dusk: f64) -> View<()> {
    ///     scene((
    ///         block(1.2, 0.75, 0.8).place(0.0, 0.375, 0.0),
    ///         lamp(4.0, 4.0).paint(ThemeColor::Caution).place(0.0, 0.0, 0.0),
    ///     ))
    ///     .ground(ThemeColor::GroundSecondary)
    ///     .light(Light::DAY.toward(&Light::NIGHT, dusk))
    ///     .into()
    /// }
    /// # let _ = room(0.5);
    /// ```
    pub fn light(mut self, light: Light) -> Self {
        self.spec.light = Some(light);
        self
    }

    /// A ground beneath the solids, painted in `paint`: it reaches a unit beyond whatever
    /// stands on it, and the solids' shadows fall on it in a darker tone of the same paint. A
    /// scene with no ground casts its shadows on the page, as a darkening of whatever is there.
    pub fn ground(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.ground = Some(paint.into());
        self
    }

    /// The angle her eye takes the scene's room in, from its top to its bottom: how much
    /// what is further from her is drawn the smaller. It is 13 degrees unless this says
    /// otherwise, a narrow lens from far off, as a place is drawn: uprights stay upright, a
    /// room stays a rectangle, and what stands over a thing stays over it. At no angle
    /// nothing narrows at all, and lines that run side by side stay so. A wide lens, as 50
    /// degrees, sees as a camera held near does: what stands at the edge leans, and what is
    /// near is much the larger.
    ///
    /// The lens holds whatever room the scene is given: on a small screen and on a large one
    /// the same place is the same picture.
    pub fn lens(mut self, angle: Angle) -> Self {
        self.spec.lens = Some(angle);
        self
    }

    /// How far her eye stands from the glass, in effective pixels, in place of a
    /// [`lens`](Self::lens): for a scene drawn to a measure of the program's own, whose eye
    /// stands at one distance whatever room it is given. A near eye, as 600, sees as a wide
    /// lens does.
    pub fn eye(mut self, pixels: f64) -> Self {
        self.spec.eye = Some(pixels);
        self
    }

    /// A scene she turns comes to rest on one of `parts` equal parts of a whole turn: with 8,
    /// on a front, a side or a corner, and never between.
    pub fn rests_on(mut self, parts: u32) -> Self {
        self.spec.rests = Some(parts);
        self
    }
}

/// A form of a program's own for a [solid](solid()): corners and the triangles between them,
/// in the scene's units about the solid's own middle, its first axis to her right, its second
/// up and its third towards her. A triangle is seen from the side where its corners run
/// against the clock.
///
/// Make a mesh once and keep it, as in the program's state: a drawing gives the same mesh
/// again and nothing is made anew for it.
///
/// ```
/// use pamba_windows::view::{Element as _, Mesh, ThemeColor, View, scene, solid};
///
/// // A piece on a board: a profile turned about its upright axis, with a round head.
/// fn piece(form: &Mesh) -> View<()> {
///     scene(solid(form).paint(ThemeColor::Accent).place(0.0, 0.0, 0.0).name("Asha"))
///         .ground(ThemeColor::GroundSecondary)
///         .into()
/// }
/// let form = Mesh::turned([(0.3, 0.0), (0.12, 0.5), (0.2, 0.7), (0.0, 0.9)]);
/// # let _ = piece(&form);
/// ```
#[derive(Clone, Debug)]
pub struct Mesh(pub(crate) Rc<crate::logic::solid::Mesh>);

impl PartialEq for Mesh {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl Mesh {
    fn points(points: impl IntoIterator<Item = (f64, f64, f64)>) -> Vec<[f64; 3]> {
        points
            .into_iter()
            .map(|(right, up, towards)| [right, up, towards])
            .collect()
    }

    fn order(triangles: impl IntoIterator<Item = [u32; 3]>) -> Vec<u32> {
        triangles.into_iter().flatten().collect()
    }

    /// A body of flat faces: each triangle is shaded by the way it looks, so every edge is
    /// seen. `triangles` names each triangle's corners by their numbers among `points`.
    #[must_use]
    pub fn faceted(
        points: impl IntoIterator<Item = (f64, f64, f64)>,
        triangles: impl IntoIterator<Item = [u32; 3]>,
    ) -> Self {
        Self(Rc::new(crate::logic::solid::faceted(
            &Self::points(points),
            &Self::order(triangles),
        )))
    }

    /// A rounded body: where triangles share a corner no edge is seen between them.
    #[must_use]
    pub fn smooth(
        points: impl IntoIterator<Item = (f64, f64, f64)>,
        triangles: impl IntoIterator<Item = [u32; 3]>,
    ) -> Self {
        Self(Rc::new(crate::logic::gathered::smooth(
            &Self::points(points),
            &Self::order(triangles),
        )))
    }

    /// A profile turned about the upright axis: `profile` gives each point of it from its
    /// foot to its head, by how far from the axis and how high. A pawn, a vase, a dome.
    #[must_use]
    pub fn turned(profile: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let profile: Vec<(f64, f64)> = profile.into_iter().collect();
        Self(Rc::new(crate::logic::gathered::lathed(&profile, 32)))
    }

    /// The parts of a model written in the Wavefront form, the text of an `.obj` file, each
    /// with its name: what another program modelled is brought as it is. The model is one
    /// rounded body, and parts that meet show no edge between them, so a part can be painted
    /// by itself: the limb that is worked on, the room that is taken. The lines `v`, `f`, `g`
    /// and `o` are read; a face that names a corner the text does not hold is left out, and
    /// everything else is passed over.
    #[must_use]
    pub fn wavefront(text: &str) -> Vec<(String, Self)> {
        crate::logic::gathered::wavefront(text)
            .into_iter()
            .map(|(name, mesh)| (name, Self(Rc::new(mesh))))
            .collect()
    }

    /// The mesh `by` times its size about its own middle: a model made in centimetres for a
    /// scene counted in metres.
    #[must_use]
    pub fn scaled(&self, by: f64) -> Self {
        let mut scaled = (*self.0).clone();
        for point in &mut scaled.points {
            *point = point.map(|part| part * by);
        }
        Self(Rc::new(scaled))
    }

    /// The mesh with a colour of its own at each corner: `colour` is asked for each corner,
    /// by where it stands about the mesh's own middle, so far to her right, up and towards
    /// her. Between corners the colours run into one another. A part of a figure that is
    /// worked on, a band by how high a thing reaches, a heat that falls off from a place.
    ///
    /// The colour multiplies the solid's [paint](Solid::paint), so a solid painted white is
    /// drawn in exactly these colours, lit as any other; how solid a colour is, is not asked.
    /// Make it once and keep it, as any mesh.
    ///
    /// ```
    /// use pamba_windows::view::{Color, Element as _, Mesh, View, scene, solid};
    ///
    /// // A post that is red where it stands in the ground and white above it.
    /// fn post(form: &Mesh) -> View<()> {
    ///     scene(solid(form).paint(Color::hex(0xFF_FF_FF)).place(0.0, 0.0, 0.0)).into()
    /// }
    /// let form = Mesh::turned([(0.1, 0.0), (0.1, 1.2), (0.0, 1.25)]).tinted(|(_, up, _)| {
    ///     if up < 0.3 { Color::hex(0xC0_39_2B) } else { Color::hex(0xFF_FF_FF) }
    /// });
    /// # let _ = post(&form);
    /// ```
    #[must_use]
    pub fn tinted(&self, colour: impl Fn((f64, f64, f64)) -> super::Color) -> Self {
        let mut tinted = (*self.0).clone();
        tinted.tints = tinted
            .points
            .iter()
            .map(|point| {
                let colour = colour((point[0], point[1], point[2]));
                [
                    f64::from(colour.red) / 255.0,
                    f64::from(colour.green) / 255.0,
                    f64::from(colour.blue) / 255.0,
                    1.0,
                ]
            })
            .collect();
        Self(Rc::new(tinted))
    }

    /// How many triangles the mesh holds.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.0.triangles()
    }

    /// The two corners between which the mesh stands, about its own middle: the least and
    /// the most it reaches to her right, up and towards her. It is what a program stands a
    /// brought form on the ground by, and sizes what the form lies on.
    #[must_use]
    pub fn reach(&self) -> ((f64, f64, f64), (f64, f64, f64)) {
        let (least, most) = self.0.reach();
        ((least[0], least[1], least[2]), (most[0], most[1], most[2]))
    }
}

/// The form of a [`Solid`], in the scene's units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Form {
    /// So wide, so high and so deep.
    Block(f64, f64, f64),
    /// So wide, so high and so deep, its top edges cut by this much.
    Eased(f64, f64, f64, f64),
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
    /// A form of the program's own.
    Mesh(Mesh),
}

impl Form {
    /// How wide, how high and how deep the room is that the form stands in.
    pub(crate) fn room(&self) -> (f64, f64, f64) {
        match self {
            Self::Block(wide, high, deep) | Self::Eased(wide, high, deep, _) => {
                (length(*wide), length(*high), length(*deep))
            }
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
            Self::Mesh(mesh) => {
                let (least, most) = mesh.0.reach();
                let reach = |axis: usize| {
                    let (least, most) = (
                        least.get(axis).copied().unwrap_or(0.0),
                        most.get(axis).copied().unwrap_or(0.0),
                    );
                    2.0 * length(least.abs().max(most.abs()))
                };
                (reach(0), reach(1), reach(2))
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
    /// A line through its own middle and how far it is turned about it, after its turn about
    /// the upright axis.
    pub(crate) lean: Option<((f64, f64, f64), Angle)>,
    /// Whether it casts its shade on the ground.
    pub(crate) casts: bool,
    /// Whether it is part of the ground: a floor.
    pub(crate) floor: bool,
    /// The light it stands over, where it calls.
    pub(crate) lamp: Option<Paint>,
    /// Whether it is drawn in its exact colour, with no light on it.
    pub(crate) exact: bool,
    /// How many times its colour it gives as light of its own, where it glows.
    pub(crate) glows: Option<f64>,
    /// By what of it her pointer finds it.
    pub(crate) found: Found,
    pub(crate) press: Option<Sends<M>>,
    /// How it answers her pointer and her press, where the program says.
    pub(crate) lift: Option<Lift>,
}

/// By what of a solid her pointer finds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Found {
    /// Wherever it is drawn.
    #[default]
    Anywhere,
    /// By the faces of it that look up alone.
    Top,
}

element! {
    /// A solid body in a scene, as [`block`], [`cylinder`], [`ball`], [`cone`], [`ring`] and
    /// [`prism`] give it.
    Solid<M>(SolidSpec<M>) => Solid
}

fn of_form<M>(form: Form) -> Solid<M> {
    Solid {
        attrs: Attrs::default(),
        spec: SolidSpec {
            form,
            paint: Paint::Theme(ThemeColor::Card),
            polish: 0.0,
            solid: 1.0,
            turn: Angle::ZERO,
            lean: None,
            casts: true,
            floor: false,
            lamp: None,
            exact: false,
            glows: None,
            found: Found::Anywhere,
            press: None,
            lift: None,
        },
    }
}

/// A solid of a form of the program's own in a [`scene`], the form's own middle at the
/// [place](super::Element::place) it is given: anything she can make or bring. See [`Mesh`].
pub fn solid<M>(form: &Mesh) -> Solid<M> {
    of_form(Form::Mesh(form.clone()))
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
    of_form(Form::Block(width, height, depth))
}

/// An upright cylinder in a [`scene`], of `radius` and `height` in the scene's units, its
/// centre at the [place](super::Element::place) it is given: a table, a tank, a post. Its wall
/// is round to the eye.
pub fn cylinder<M>(radius: f64, height: f64) -> Solid<M> {
    of_form(Form::Cylinder(radius, height))
}

/// A ball in a [`scene`], of `radius` in the scene's units, its centre at the
/// [place](super::Element::place) it is given: a mark over a thing, a lamp, a head.
pub fn ball<M>(radius: f64) -> Solid<M> {
    of_form(Form::Ball(radius))
}

/// An upright cone in a [`scene`], its foot of `radius` and its point `height` above it, its
/// centre at the [place](super::Element::place) it is given: a pin that points at a thing, a
/// roof.
pub fn cone<M>(radius: f64, height: f64) -> Solid<M> {
    of_form(Form::Cone(radius, height))
}

/// An upright ring in a [`scene`], of the radius `outer`, hollow within `inner`, and `height`
/// high, its centre at the [place](super::Element::place) it is given: a rim, a plate's edge,
/// a mark laid round a thing.
pub fn ring<M>(outer: f64, inner: f64, height: f64) -> Solid<M> {
    of_form(Form::Ring(outer, inner, height))
}

/// A part of an upright ring in a [`scene`]: of the radius `outer`, hollow within `inner` and
/// `height` high, from `from` round to `sweep` further, its ring's middle at the
/// [place](super::Element::place) it is given. A turn is measured from the far side of the
/// middle and runs with the clock as seen from above, so a quarter turn lies to her right. It
/// is how much of something has run: the hour a visit has used, laid round its couch; how full
/// a tank is, round its foot; the part of a wait that is over. A sweep of a whole turn is a
/// ring with one fine cut in it; with nothing hollow it is a sector.
///
/// Laid flat and thin, in [exactly its paint](Solid::exact) and [casting nothing](Solid::no_shade),
/// it is a mark on the ground about a thing. A later drawing that gives another sweep draws
/// the part anew where it stands.
///
/// ```
/// use pamba_windows::view::{Angle, Element as _, ThemeColor, View, arc, cylinder, ring, scene};
///
/// // A table with the time its guests have sat laid round it: a fine ring for the two
/// // hours a sitting usually takes, and over it the part that has run.
/// fn table(sat_minutes: f64) -> View<()> {
///     scene((
///         cylinder(0.6, 0.75).place(0.0, 0.375, 0.0).name("Table 4"),
///         ring(1.1, 1.06, 0.02).paint(ThemeColor::Neutral).exact().no_shade().place(0.0, 0.01, 0.0),
///         arc(1.12, 1.02, 0.03, Angle::ZERO, Angle::turns(sat_minutes / 120.0))
///             .paint(ThemeColor::Caution)
///             .exact()
///             .no_shade()
///             .place(0.0, 0.015, 0.0),
///     ))
///     .into()
/// }
/// # let _ = table(45.0);
/// ```
pub fn arc<M>(outer: f64, inner: f64, height: f64, from: Angle, sweep: Angle) -> Solid<M> {
    of_form(Form::Prism(
        crate::logic::solid::arc(outer, inner, from.as_turns(), sweep.as_turns(), 64).into(),
        height,
    ))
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
    of_form(Form::Prism(outline.into_iter().collect(), height))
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
    /// through, as through glass or through a thing that is not there yet. At 0 nothing of it
    /// is drawn and it casts nothing, and it still takes her press where it stands: the room
    /// of a thing, which is pressed where the thing itself is thin or absent.
    pub fn seen_through(mut self, solid: f64) -> Self {
        self.spec.solid = solid;
        self
    }

    /// A [`block`] with its four top edges eased: each cut by `by`, in the scene's units, so
    /// that its top is that much smaller all round and a narrow face slopes from it to each
    /// side. A counter, a roof, a case, the cab of a lorry: nothing made is as sharp as a
    /// block.
    ///
    /// A hard edge shows as a line only where the two faces it parts are lit differently. An
    /// eased edge is a face of its own that looks half up, and takes a light neither of its
    /// neighbours takes: under a low light it is most of what makes a block read as a body
    /// and not as a patch of colour. Ease by a few hundredths of the block's size; more than
    /// half its width, half its depth or its height is taken for the most it allows.
    ///
    /// It says something of a block alone: every other form is left as it is. Under a
    /// contrast theme the block is drawn by its edges, as any block is.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, ThemeColor, View, block, scene};
    ///
    /// // A counter with a top that catches the light along its edges.
    /// fn counter() -> View<()> {
    ///     scene((
    ///         block(4.2, 1.05, 1.2).eased(0.03).place(0.0, 0.525, 0.0),
    ///         block(4.3, 0.07, 1.34)
    ///             .eased(0.03)
    ///             .paint(ThemeColor::Accent)
    ///             .place(0.0, 1.085, 0.0),
    ///     ))
    ///     .into()
    /// }
    /// # let _ = counter();
    /// ```
    pub fn eased(mut self, by: f64) -> Self {
        if let Form::Block(wide, high, deep) | Form::Eased(wide, high, deep, _) = self.spec.form {
            self.spec.form = if by.is_finite() && by > 0.0 {
                Form::Eased(wide, high, deep, by)
            } else {
                Form::Block(wide, high, deep)
            };
        }
        self
    }

    /// The solid turned by `turn` about its own upright axis.
    pub fn turned(mut self, turn: Angle) -> Self {
        self.spec.turn = turn;
        self
    }

    /// The solid turned by `turn` about the line through its own middle that runs so far to
    /// her right, up and towards her, after its turn about the upright axis: a thing laid
    /// down, a body rolled over, a lid lifted. A later drawing that gives another turn has
    /// the solid travel there.
    pub fn turned_about(mut self, line: (f64, f64, f64), turn: Angle) -> Self {
        self.spec.lean = Some((line, turn));
        self
    }

    /// The solid is drawn in exactly its paint on every face, with no light on it and no side
    /// darker than another: a colour that is itself the fact. A plate that is up is the
    /// theme's caution yellow from every side, a drink that is poured is its own colour, and
    /// neither goes dull where the light does not reach. What should read as a body, with a
    /// top and sides, is left lit.
    pub fn exact(mut self) -> Self {
        self.spec.exact = true;
        self
    }

    /// The solid gives light of its own: its paint, `times` over, on every face, with no
    /// light falling on it. At more than once it is brighter than white, which a screen shows
    /// as the colour at its fullest with a glow about it: a lit window by night, a plate
    /// that waits, the part of a ring that says how long something has waited. It lights
    /// nothing else; what should light the floor about it is a [`lamp`].
    ///
    /// Where the scene is not drawn by Pamba's own renderer (see [`Scene::light`]) it stands
    /// in [exactly its paint](Self::exact).
    pub fn glows(mut self, times: f64) -> Self {
        self.spec.exact = true;
        self.spec.glows = Some(if times.is_finite() {
            times.clamp(0.0, 16.0)
        } else {
            1.0
        });
        self
    }

    /// The solid casts no shade on the ground: a thing that hangs, a mark, a light.
    pub fn no_shade(mut self) -> Self {
        self.spec.casts = false;
        self
    }

    /// The solid is part of the ground: the floor of a room, a rug, a road, a slab a house
    /// stands on. It is laid flat in its paint beneath everything that stands, it casts
    /// nothing, and what stands over it casts its shadow on it. How high it is is not seen;
    /// of two floors one over the other, the one placed higher lies on top. It is still
    /// pressed where it lies; and where it takes no press of its own, her press on it is a
    /// press on the floor beneath it, so that a rug or a slab laid on a floor she presses
    /// takes nothing away from that floor. (A solid that stands and takes no press hides what
    /// stands behind it.)
    ///
    /// Shadows fall on the ground and on floors alone: a thing that should carry another's
    /// shadow is made a floor.
    pub fn floor(mut self) -> Self {
        self.spec.floor = true;
        self.spec.casts = false;
        self
    }

    /// A soft light of `paint` on the ground about the solid: what waits on somebody, what
    /// is sought. It comes up as a drawing gives it and goes out as one takes it away. Under
    /// a contrast theme it is a ring about the solid; say what calls in the solid's
    /// [name](super::Element::name) too, for whoever hears the window.
    pub fn lamp(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.lamp = Some(paint.into());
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

    /// The solid is pressed by its top alone: a pointer on one of its sides presses whatever
    /// stands behind that side, as if the side were not there. On a plan a tall thing's front
    /// is drawn over the ground behind it and over what stands there; pressed by its top
    /// alone, it takes no press meant for the thing behind, and each thing is pressed where
    /// its top is seen. Her pointer marks it on its top alone too.
    pub fn pressed_by_top(mut self) -> Self {
        self.spec.found = Found::Top;
        self
    }

    /// How the solid answers her pointer before she has pressed, and her press before the
    /// program has heard of it: see [`Lift`]. A solid that takes a press answers as
    /// [`Lift::USUAL`] says unless this says otherwise; one that takes none stands still
    /// whatever this says, since a thing that rises under her hand promises a press.
    pub const fn lifts(mut self, lift: Lift) -> Self {
        self.spec.lift = Some(lift);
        self
    }
}

/// What a [`Lamp`] holds.
pub(crate) struct LampSpec {
    /// How far it reaches from its middle to her right and towards her, in the scene's units.
    pub(crate) reach: (f64, f64),
    pub(crate) paint: Paint,
    /// How strong it is, from 0 to 1.
    pub(crate) strength: f64,
}

element! {
    /// A pool of light on the ground of a scene, as [`lamp`] gives it.
    Lamp<M>(LampSpec) => Lamp
}

/// A pool of light on the ground of a [`scene`], `across` units wide and `deep` units from back
/// to front, its middle at the [place](super::Element::place) it is given: what waits on
/// somebody stands in one, a door has one, a free table that would take the party she is
/// seating lies in one. A long table's pool is as long as the table.
///
/// It is as strong at its middle as its [`strength`](Lamp::strength) says and fades to nothing
/// at its rim. It is laid over the ground and the floors, beneath whatever stands: on a dark
/// floor it reads as light, on a pale one as a warm stain. Where a later drawing gives it
/// another place, size, paint or strength it travels there, as its
/// [`motion`](super::Element::motion) says where it gives one; a new one comes up and one that
/// is gone goes out. Under a contrast theme it is a ring of its own size, in one flat colour
/// of the theme; what it says is also said in a [name](super::Element::name) or in words, for
/// whoever hears the window.
///
/// ```
/// use pamba_windows::view::{Element as _, ThemeColor, View, cylinder, lamp, scene};
///
/// // A table that has waited longest stands in a pool, the stronger the longer it has waited.
/// fn table(waited: f64) -> View<()> {
///     scene((
///         lamp(2.4, 2.4)
///             .paint(ThemeColor::Caution)
///             .strength((waited / 10.0).min(1.0))
///             .place(0.0, 0.0, 0.0),
///         cylinder(0.6, 0.75).place(0.0, 0.375, 0.0).name("Table 4"),
///     ))
///     .ground(ThemeColor::GroundSecondary)
///     .into()
/// }
/// # let _ = table(4.0);
/// ```
pub fn lamp<M>(across: f64, deep: f64) -> Lamp<M> {
    Lamp {
        attrs: Attrs::default(),
        spec: LampSpec {
            reach: (length(across) / 2.0, length(deep) / 2.0),
            paint: Paint::Theme(ThemeColor::Accent),
            strength: 1.0,
        },
    }
}

impl<M> Lamp<M> {
    /// What the light is drawn in: the accent unless this says otherwise.
    pub fn paint(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.paint = paint.into();
        self
    }

    /// How strong the light is, from 0, which is none: at 1 it gives its paint's own light
    /// at its middle, and up to 4 that many times as much, as a lamp hung low over what
    /// matters most. Light is reckoned as light, so a strong lamp on a pale floor bends over
    /// towards white and never goes flat. Where the scene is not drawn by Pamba's own
    /// renderer (see [`Scene::light`]) a lamp is as solid as its strength says, and at 1
    /// and above it is whole.
    pub fn strength(mut self, strength: f64) -> Self {
        self.spec.strength = if strength.is_finite() {
            strength.clamp(0.0, 4.0)
        } else {
            1.0
        };
        self
    }
}

/// What a [`Group`] holds.
pub(crate) struct GroupSpec<M> {
    pub(crate) children: Vec<View<M>>,
    /// How far it is turned about its own upright axis.
    pub(crate) turn: Angle,
    /// A line through its own place and how far it is turned about it, after its turn about
    /// the upright axis.
    pub(crate) lean: Option<((f64, f64, f64), Angle)>,
    /// How many times its own size it is drawn.
    pub(crate) size: f64,
    /// The light it stands over, where it calls.
    pub(crate) lamp: Option<Paint>,
    pub(crate) press: Option<Sends<M>>,
    /// How it answers her pointer and her press, where the program says.
    pub(crate) lift: Option<Lift>,
}

element! {
    /// Several things of a scene as one thing, as [`group`] gives it.
    Group<M>(GroupSpec<M>) => Group
}

/// Several things of a [`scene`] as one thing: a rack of shelves, a table with its chairs, a
/// person of many parts. Each child says its [place](super::Element::place) from the group's
/// own, and the group is placed, turned, pressed, named and lit as one. A group stands in a
/// group.
///
/// A group given a [press](Group::on_press) is pressed on any solid of it, reached by the
/// keyboard once and read by a screen reader by its one [name](super::Element::name). A solid
/// in it that has a press of its own keeps it. A place of the group that should take the press
/// where nothing is drawn, as an empty shelf, is given a solid that is
/// [not seen](Solid::seen_through).
///
/// ```
/// use pamba_windows::view::{Element as _, Group, ThemeColor, View, block, each, group, scene};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(usize),
/// }
///
/// // One bay of a rack: what stands on each of its shelves, as long as the shelf is full.
/// fn bay(number: usize, shelves: &[f64]) -> Group<Message> {
///     group((
///         // The bay's own room takes her press where a shelf is empty.
///         block(0.5, 2.0, 1.0).seen_through(0.0).place(0.0, 1.0, 0.0),
///         each(shelves.iter().enumerate().map(|(shelf, full)| {
///             block(0.4, 0.3, 0.9 * full)
///                 .paint(ThemeColor::Accent)
///                 .place(0.0, 0.25 + 0.5 * shelf as f64, 0.0)
///         })),
///     ))
///     .on_press(Message::Open(number))
///     .name(format!("Bay {number}"))
/// }
///
/// fn rack(bays: &[Vec<f64>]) -> View<Message> {
///     scene(each(bays.iter().enumerate().map(|(number, shelves)| {
///         bay(number, shelves).place(0.0, 0.0, number as f64).key(number)
///     })))
///     .into()
/// }
/// # let _ = rack(&[vec![0.5, 1.0]]);
/// ```
pub fn group<M>(children: impl Views<M>) -> Group<M> {
    Group {
        attrs: Attrs::default(),
        spec: GroupSpec {
            children: collected(children),
            turn: Angle::ZERO,
            lean: None,
            size: 1.0,
            lamp: None,
            press: None,
            lift: None,
        },
    }
}

impl<M> Group<M> {
    /// The group drawn `by` times its own size, everything in it with it: each solid that
    /// many times as large, each thing that many times as far from the group's own place,
    /// each light reaching that many times as far. What the group holds is written at one
    /// size and shown at any: a house as a model on a map of a town and the same house at
    /// its own size where she walks into it, a part beside the machine it belongs to.
    ///
    /// A flat thing in the group (words, a card, a button) stands where the size puts it
    /// and keeps its own size, since letters are read at the size they were written in;
    /// what a program sizes by how large a thing stands on the glass
    /// ([`SceneView::on_glass`]) it reckons with this size too. A group in a group is drawn
    /// at both sizes, one times the other. A size of nought or less, or one that is no
    /// number, is taken for one.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, Group, View, block, each, group, scene};
    ///
    /// // A house, written in metres about the middle of its foot.
    /// fn house<M>() -> Group<M> {
    ///     group((
    ///         block(8.0, 3.0, 6.0).place(0.0, 1.5, 0.0),
    ///         block(8.4, 0.3, 6.4).place(0.0, 3.15, 0.0),
    ///     ))
    /// }
    ///
    /// // A street of them as models on a table, each a twentieth of its size.
    /// fn street(houses: usize) -> View<()> {
    ///     scene(each((0..houses).map(|number| {
    ///         house().scaled(0.05).place(0.6 * number as f64, 0.0, 0.0).key(number)
    ///     })))
    ///     .into()
    /// }
    /// # let _ = street(3);
    /// ```
    pub const fn scaled(mut self, by: f64) -> Self {
        self.spec.size = by;
        self
    }

    /// The group turned by `turn` about the upright axis through its own place, everything in
    /// it with it.
    pub fn turned(mut self, turn: Angle) -> Self {
        self.spec.turn = turn;
        self
    }

    /// The group turned by `turn` about the line through its own place that runs so far to
    /// her right, up and towards her, after its turn about the upright axis: a body rolled
    /// over, a thing laid down.
    pub fn turned_about(mut self, line: (f64, f64, f64), turn: Angle) -> Self {
        self.spec.lean = Some((line, turn));
        self
    }

    /// A soft light of `paint` on the ground about the whole group: see [`Solid::lamp`].
    pub fn lamp(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.lamp = Some(paint.into());
        self
    }

    /// What the program is sent when she presses the group: by a pointer or a finger on any
    /// solid of it, and by Enter or the space bar while the keyboard stands on it.
    pub fn on_press(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.spec.press = Some(Rc::new(move || message.clone()));
        self
    }

    /// How the group answers her pointer and her press, every solid of it as one thing: see
    /// [`Lift`]. A group that takes a press answers as [`Lift::USUAL`] says unless this says
    /// otherwise.
    pub const fn lifts(mut self, lift: Lift) -> Self {
        self.spec.lift = Some(lift);
        self
    }
}
