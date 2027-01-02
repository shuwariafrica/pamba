//! A scene as Windows' compositor draws it: its solids by Windows' own scene renderer, its flat
//! things by XAML, and one camera, held by the compositor, that both are drawn by.
//!
//! The camera is a set of values the compositor holds: how far the scene is turned and tipped,
//! how large it is drawn, and what it looks at. Every solid and every flat thing is drawn by an
//! expression over those values, which the compositor reckons for itself at every frame. So
//! her hand writes one value and the whole scene follows at the speed of the screen, a camera
//! that coasts or is brought somewhere is an animation of those values that no code of this
//! crate attends, and a scene in which nothing moves is not drawn again.
//!
//! What this crate keeps beside that is what only it can know: where the camera stands at this
//! moment, reckoned by the same steps the compositor was given, for what her pointer stands on
//! and for which flat thing is painted over which.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Instant;

use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use super::bindings as b;
use super::solids::{Around, Body, Lamp, Solids};
use crate::logic::scene::{
    Glide, Matrix, STEPS, Seen, above, dragged, drawn_near, held, moved_across, turned_by,
};
use crate::view::{Angle, Camera, Stance};
use crate::windows::drawn::Ui;

/// The side of the square a flat thing of a scene stands in the middle of, which lets it be
/// turned and placed about its own centre before Windows has measured it.
pub(crate) const AROUND: f64 = 4096.0;

/// How far a pointer moves, in effective pixels, before it is taken to drag and not to press.
const SLACK: f64 = 4.0;

fn text(words: &str) -> HSTRING {
    HSTRING::from(words)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows' compositor holds its numbers as floats"
)]
fn float(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}

fn vector(of: (f64, f64, f64)) -> b::Vector3 {
    b::Vector3 {
        X: float(of.0),
        Y: float(of.1),
        Z: float(of.2),
    }
}

fn native(matrix: &Matrix) -> b::Matrix4x4 {
    let at = |row: usize, column: usize| {
        float(
            matrix
                .get(row)
                .and_then(|row| row.get(column))
                .copied()
                .unwrap_or(0.0),
        )
    };
    b::Matrix4x4 {
        M11: at(0, 0),
        M12: at(0, 1),
        M13: at(0, 2),
        M14: at(0, 3),
        M21: at(1, 0),
        M22: at(1, 1),
        M23: at(1, 2),
        M24: at(1, 3),
        M31: at(2, 0),
        M32: at(2, 1),
        M33: at(2, 2),
        M34: at(2, 3),
        M41: at(3, 0),
        M42: at(3, 1),
        M43: at(3, 2),
        M44: at(3, 3),
    }
}

const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Whether the person lets Windows show movement.
fn moves() -> bool {
    crate::windows::motion::shown()
}

thread_local! {
    /// Each flat thing that stands in a scene of this thread, by its element's identity: the
    /// stage it stands on and its number there. Windows itself does not know where the scene
    /// draws such a thing, since the compositor alone reckons that; whoever needs its place
    /// on the window, as what carries it and what would take it, asks here.
    static STANDING: RefCell<HashMap<usize, (Weak<Stage>, u64)>> = RefCell::new(HashMap::new());
}

fn identity(element: &impl windows_core::Interface) -> usize {
    element
        .cast::<windows_core::IUnknown>()
        .map_or(0, |unknown| unknown.as_raw() as usize)
}

/// Where on the window a thing of a scene is drawn now: `element` is the thing, or stands in
/// it, and is `own` effective pixels wide and high before the scene draws it. The upright room
/// it takes on the glass: its left, top, width and height. None where it stands in no scene.
pub(crate) fn on_glass(
    element: &impl windows_core::Interface,
    own: (f64, f64),
) -> Option<(f64, f64, f64, f64)> {
    use crate::windows::drawn::bindings::{DependencyObject, VisualTreeHelper};
    if STANDING.with_borrow(HashMap::is_empty) {
        return None;
    }
    let mut at = element.cast::<DependencyObject>().ok();
    while let Some(here) = at {
        let stood = STANDING.with_borrow(|standing| standing.get(&identity(&here)).cloned());
        if let Some((stage, number)) = stood {
            return stage.upgrade()?.room_on_glass(number, own);
        }
        at = VisualTreeHelper::GetParent(&here).ok();
    }
    None
}

/// What takes the camera she has made of a scene, and how the scene is seen from it.
pub(crate) type Told = Rc<dyn Fn(Camera, crate::view::Framing)>;

/// What is told that a scene's camera has come to rest.
pub(crate) type Arrived = Rc<dyn Fn()>;

/// What a rectangle she pulls out on a scene's ground says while she pulls, what takes it when
/// she lets go, and what it is drawn in.
#[derive(Clone)]
pub(crate) struct Spans {
    pub(crate) says: Rc<dyn Fn(crate::view::Span) -> String>,
    pub(crate) took: Rc<dyn Fn(crate::view::Span)>,
    pub(crate) colour: [f64; 4],
}

/// What takes the room a scene stands in and its measure there.
pub(crate) type Viewed = Rc<dyn Fn(crate::view::SceneView)>;

/// One flat thing as it stands in the scene.
struct Flat {
    element: b::UIElement,
    /// Where it stands, which its matrix follows.
    spot: b::CompositionPropertySet,
    place: (f64, f64, f64),
    stance: Stance,
    size: (f64, f64),
    /// Whether one that faces her is drawn as large as the scene is, and not at its own size.
    scaled: bool,
    /// How far above its page it stands.
    forward: i32,
    rank: i32,
    /// Whether the renderer that draws the solids draws what is seen of it too, into the
    /// same picture: its element is then kept unseen, and is still what is pressed, reached
    /// by keys and read aloud.
    mirrored: bool,
    /// How it gives way where it would lie over another flat thing, where it says; and how
    /// it lies since the camera last came to rest: how far up the glass it moved, and
    /// whether it is seen.
    gives: Option<crate::logic::marks::GivesWay>,
    lies: crate::logic::marks::Lies,
}

/// What her hand is doing with the scene.
#[derive(Clone, Copy)]
enum Hand {
    /// A pointer is down and has not moved far: it may yet be a press.
    Down {
        pointer: u32,
        from: (f64, f64),
        across: bool,
    },
    /// A pointer pulls a rectangle out on the ground, from this place of the ground.
    Pulling { pointer: u32, from: (f64, f64) },
    /// A pointer turns the scene, or moves across it.
    Turning {
        pointer: u32,
        from: (f64, f64),
        began: Camera,
        across: bool,
        /// Where the pointer stood a little while ago, and when: what its speed is taken from.
        before: ((f64, f64), Instant),
        last: ((f64, f64), Instant),
    },
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a standing of the scene by itself, and no two of them make one"
)]
struct State {
    unit: f64,
    /// Where the camera stands, or where it is on its way to.
    rest: Camera,
    /// The way it is on, and when it set out.
    glide: Option<(Glide, Instant)>,
    /// The camera the program last gave.
    given: Camera,
    told: Option<Told>,
    still: bool,
    /// Whether her hand moves across it by a plain drag, though it is seen through a camera.
    crosses: bool,
    /// The room at the scene's sides that other things stand over: left, top, right, bottom.
    clear: (f64, f64, f64, f64),
    solids: Option<Drawer>,
    /// The element the solids are drawn on.
    host: Option<b::UIElement>,
    flats: HashMap<u64, Flat>,
    next: u64,
    hand: Option<Hand>,
    ground: Option<b::UIElement>,
    timer: Option<(b::DispatcherQueueTimer, windows_core::EventRevoker)>,
    /// What gathers in the solids that have come to rest, while any travels.
    settling: Option<(b::DispatcherQueueTimer, windows_core::EventRevoker)>,
    /// Whether she has moved the camera since the program was last told of it.
    hers: bool,
    /// From where her eye sees the scene.
    eye: crate::logic::scene::Eye,
    /// How many equal parts of a turn the scene comes to rest on, where it says.
    rests: Option<u32>,
    /// The sight the scene was first given: what it is fitted to its room by.
    first: Camera,
    /// The corners between which everything stands, where the scene fits its room.
    reach: Option<([f64; 3], [f64; 3])>,
    /// How wide and high the ground is, in effective pixels.
    room: (f64, f64),
    /// How many times its size everything is drawn so that it fits the room.
    fit: f64,
    /// What is told the room and its measure, and what it was last told.
    viewed: Option<Viewed>,
    told_view: Option<crate::view::SceneView>,
    /// What is told that the camera has come to rest, where the program asks.
    arrived: Option<Arrived>,
    /// How the scene is brought to another camera, where the program says.
    brought: Option<super::moving::Travel>,
    /// What the scene is called, which is said as the keyboard comes to its ground.
    name: Option<Rc<str>>,
    /// What the camera holds in sight, where the scene says, and the camera as the program
    /// gave it, which says how it is turned and tipped.
    frames: Option<crate::logic::scene::Framed>,
    raw: Camera,
    /// How far up the glass each unit of height is drawn, where the scene is seen as a plan.
    rise: Option<f64>,
    /// What a rectangle she pulls out on the ground says and sends, where the scene takes one.
    span: Option<Spans>,
    /// Whether the pointer that is down would pull a rectangle out, were it to move.
    pulls: bool,
    /// The words beside her hand while she pulls.
    said: Option<super::held::Said>,
    /// What hears that Windows has drawn the window again: what is seen of the flat things
    /// is then read anew for the renderer that draws them with the solids.
    rendered: Option<windows_core::EventRevoker>,
    /// Where her pointer rests over the scene, right of its centre and down from it: what
    /// stands there is asked again once the scene has travelled under it.
    pointer: Option<(f64, f64)>,
    /// The thing the program was last told her pointer rests on, and what tells it.
    over: Option<Rested>,
    /// The thing her pointer came to and has not rested on yet, and what waits for that.
    awaits: Option<u64>,
    resting: Option<(b::DispatcherQueueTimer, windows_core::EventRevoker)>,
}

/// A thing of the scene that is told of a pointer at rest on it: what tells it from every other,
/// and what is told.
type Rested = (u64, Rc<dyn Fn(bool)>);

/// How long a pointer stands on a thing of a scene before it rests there: one on its way
/// across a room of tables tells the program of none of them.
const RESTS: std::time::Duration = std::time::Duration::from_millis(250);

/// What draws a scene's solids: Windows' own scene renderer, or Pamba's
/// ([`crate::windows::lit`]). Which of the two is never a program's to say.
enum Drawer {
    Composed(Solids),
    Lit(crate::windows::lit::Solids),
}

impl Drawer {
    fn set(
        &mut self,
        given: &[Body],
        lamps: &Rc<[Lamp]>,
        around: Around,
        tilt: f64,
    ) -> Option<std::time::Duration> {
        match self {
            Self::Composed(solids) => solids.set(given, lamps, around, tilt),
            Self::Lit(solids) => solids.set(given, lamps, around),
        }
    }

    fn lined(&mut self, line: f64) {
        // A line drawing is Windows' renderer's alone.
        if let Self::Composed(solids) = self {
            solids.lined(line);
        }
    }

    fn settle(&mut self) -> Option<std::time::Duration> {
        match self {
            Self::Composed(solids) => solids.settle(),
            Self::Lit(solids) => solids.settle(),
        }
    }

    fn under(&mut self, ray: &crate::logic::solid::Ray) -> Option<usize> {
        match self {
            Self::Composed(solids) => solids.under(ray),
            Self::Lit(solids) => solids.under(ray),
        }
    }

    fn point_at(&mut self, number: Option<usize>, seen: &Seen) {
        match self {
            Self::Composed(solids) => solids.point_at(number),
            Self::Lit(solids) => solids.point_at(number, seen),
        }
    }

    /// She pressed the thing her pointer stands on, or let it go again.
    fn pressed(&mut self, down: bool, seen: &Seen) {
        // Windows' renderer marks what her pointer stands on, and shows no more of a press.
        if let Self::Lit(solids) = self {
            solids.pressed(down, seen);
        }
    }

    fn pulled(
        &mut self,
        corners: Option<((f64, f64), (f64, f64))>,
        colour: [f64; 4],
    ) -> Result<()> {
        match self {
            Self::Composed(solids) => solids.pulled(corners, colour),
            Self::Lit(solids) => {
                solids.pulled(corners, colour);
                Ok(())
            }
        }
    }

    fn press_of(&self, number: usize) -> Option<Rc<dyn Fn()>> {
        match self {
            Self::Composed(solids) => solids.press_of(number),
            Self::Lit(solids) => solids.press_of(number),
        }
    }

    fn pointed_of(&self, number: usize) -> Option<Rc<dyn Fn(bool)>> {
        match self {
            Self::Composed(solids) => solids.pointed_of(number),
            Self::Lit(solids) => solids.pointed_of(number),
        }
    }

    fn thing_of(&self, number: usize) -> u64 {
        match self {
            Self::Composed(solids) => solids.thing_of(number),
            Self::Lit(solids) => solids.thing_of(number),
        }
    }

    fn take_down(&mut self) {
        match self {
            Self::Composed(solids) => solids.take_down(),
            Self::Lit(solids) => solids.take_down(),
        }
    }
}

/// A scene's stage: its camera as the compositor holds it, and what stands on it.
pub(crate) struct Stage {
    compositor: b::Compositor,
    camera: b::CompositionPropertySet,
    state: RefCell<State>,
    /// Kept from being entered twice: a handler that Windows calls while another runs.
    busy: Cell<bool>,
}

/// The expression for a number that is written as it is.
/// The room all of a flat thing's marks take about its middle: its left, its top, how wide and
/// how high. None where it has no mark.
fn room_of(marks: &[crate::logic::marks::Mark]) -> Option<(f64, f64, f64, f64)> {
    let mut bounds: Option<(f64, f64, f64, f64)> = None;
    for mark in marks {
        let (left, top, wide, high) = mark.room;
        let (right, foot) = (left + wide, top + high);
        bounds = Some(match bounds {
            Some(held) => (
                held.0.min(left),
                held.1.min(top),
                held.2.max(right),
                held.3.max(foot),
            ),
            None => (left, top, right, foot),
        });
    }
    bounds.map(|(left, top, right, foot)| (left, top, right - left, foot - top))
}

/// `marks` of a flat thing that moved `up` the glass to give way: each that far up, and
/// beneath them a hair from where the thing stood to where it stands, in the colour of its own
/// surface, so that it is seen whose it is.
fn moved_up(marks: &mut Vec<crate::logic::marks::Mark>, up: f64) {
    use crate::logic::marks::{Mark, Plate, Shown};
    if up <= 0.0 {
        return;
    }
    let foot = room_of(marks).map_or(0.0, |(_, top, _, high)| top + high);
    let ink = marks
        .iter()
        .find_map(|mark| match &mark.shown {
            Shown::Plate(plate) if plate.line[3] > 0.05 => Some(plate.line),
            Shown::Plate(plate) if plate.fill[3] > 0.05 => Some(plate.fill),
            _ => None,
        })
        .or_else(|| {
            marks.iter().find_map(|mark| match &mark.shown {
                Shown::Words(words) => Some(words.colour),
                Shown::Plate(_) => None,
            })
        });
    for mark in marks.iter_mut() {
        mark.room.1 -= up;
    }
    if let Some([red, green, blue, solid]) = ink {
        marks.insert(
            0,
            Mark {
                room: (-0.75, foot - up, 1.5, up),
                shown: Shown::Plate(Plate {
                    fill: [red, green, blue, solid * 0.7],
                    line: [0.0; 4],
                    thick: 0.0,
                    round: 0.0,
                }),
            },
        );
    }
}

/// A flat thing whose marks were read: its number, its rank, where it stands, its marks, how
/// it gives way, how it lay, and what holds its place for the compositor.
type Read = (
    u64,
    i32,
    (f64, f64, f64),
    Vec<crate::logic::marks::Mark>,
    Option<crate::logic::marks::GivesWay>,
    crate::logic::marks::Lies,
    b::CompositionPropertySet,
);

/// Lays the flat things `read` against each other as `seen` sees them, where any of them
/// gives way: each is told how it now lies, and so is the compositor, so that a thing is
/// pressed where it is seen. Those that lie otherwise than they did, each by its number.
fn lay_anew(read: &mut [Read], seen: &Seen) -> Vec<(u64, crate::logic::marks::Lies)> {
    use crate::logic::marks::{Lying, laid};
    let mut moved = Vec::new();
    if !read.iter().any(|(.., gives, _, _)| gives.is_some()) {
        return moved;
    }
    let lying: Vec<Lying> = read
        .iter()
        .map(
            |(_, _, place, marks, gives, ..)| match (seen.drawn(*place), room_of(marks)) {
                (Some(at), Some(room)) => Lying {
                    at,
                    room,
                    gives: *gives,
                },
                // What is not in sight, or shows nothing, is in nobody's way.
                _ => Lying {
                    at: (0.0, 0.0),
                    room: (0.0, 0.0, 0.0, 0.0),
                    gives: *gives,
                },
            },
        )
        .collect();
    for ((number, _, _, _, _, lies, spot), now) in read.iter_mut().zip(laid(&lying)) {
        if *lies != now {
            *lies = now;
            moved.push((*number, now));
            if let Err(refused) = spot.InsertVector3(&text("o"), vector((0.0, -now.up, 0.0))) {
                crate::windows::told::refused("a thing of a scene moved aside", &refused);
            }
        }
    }
    moved
}

fn written(value: f64) -> String {
    format!("{value:.9}")
}

impl Stage {
    /// A stage seen from `camera`, `unit` effective pixels to the unit; nothing where Windows
    /// gives no compositor.
    pub(crate) fn new(
        camera: Camera,
        unit: f64,
        eye: crate::logic::scene::Eye,
        rise: Option<f64>,
    ) -> Option<Rc<Self>> {
        match Self::made(camera, unit, eye, rise) {
            Ok(stage) => Some(stage),
            Err(refused) => {
                crate::windows::told::refused("a scene's camera", &refused);
                None
            }
        }
    }

    fn made(
        camera: Camera,
        unit: f64,
        eye: crate::logic::scene::Eye,
        rise: Option<f64>,
    ) -> Result<Rc<Self>> {
        let compositor = b::CompositionTarget::GetCompositorForCurrentThread()?;
        let set = compositor.CreatePropertySet()?;
        let camera = if rise.is_some() {
            above(camera)
        } else {
            held(camera)
        };
        // The room is not known yet: the eye stands where it does until it is.
        let seen = Seen::new(camera, unit)
            .seen_from(Some(eye.pixels(0.0, unit)))
            .oblique(rise);
        let (turn, tilt, zoom, at) = seen.drawn_by();
        let (high, deep) = seen.laid_by();
        set.InsertScalar(&text("high"), float(high))?;
        set.InsertScalar(&text("deep"), float(deep))?;
        set.InsertScalar(&text("lit"), float(seen.lit()))?;
        set.InsertScalar(&text("turn"), float(turn))?;
        set.InsertScalar(&text("tilt"), float(tilt))?;
        set.InsertScalar(&text("zoom"), float(zoom))?;
        set.InsertVector3(&text("at"), vector(at))?;
        for name in ["world", "view", "face", "stand"] {
            set.InsertMatrix4x4(&text(name), native(&IDENTITY))?;
        }
        let half = AROUND / 2.0;
        // How much what is further is drawn the smaller: nought less one over how far her
        // eye stands from the glass, which follows the room the scene is given.
        set.InsertScalar(&text("narrows"), float(seen.narrows()))?;
        // The scene turned about its upright axis, tipped towards her, laid on the glass as a
        // plan is where it is one, drawn as large as her eye is near, narrowed as it recedes,
        // and brought to the middle of the square each flat thing stands in:
        // `logic::scene::Seen::matrix` and `about_middle`, as the compositor reckons them.
        let world = "Matrix4x4(Cos(c.turn),0,Sin(c.turn),0, 0,1,0,0, -Sin(c.turn),0,Cos(c.turn),0, 0,0,0,1) \
             * Matrix4x4(1,0,0,0, 0,Cos(c.tilt),-Sin(c.tilt),0, 0,Sin(c.tilt),Cos(c.tilt),0, 0,0,0,1) \
             * Matrix4x4(1,0,0,0, 0,c.high,0,0, 0,0,c.deep,0, 0,0,0,1) \
             * Matrix4x4(c.zoom,0,0,0, 0,c.zoom,0,0, 0,0,c.zoom,0, 0,0,0,1)";
        let view = format!(
            "c.world * Matrix4x4(1,0,0,0, 0,1,0,0, c.narrows * {half},c.narrows * {half},1,c.narrows, {half},{half},0,1)",
            half = written(half),
        );
        // What turns a thing back by what the camera turns the scene, so that it faces her.
        let face = "Matrix4x4(1,0,0,0, 0,1 / c.high,0,0, 0,0,1 / c.deep,0, 0,0,0,1) \
                    * Matrix4x4(1,0,0,0, 0,Cos(c.tilt),Sin(c.tilt),0, 0,-Sin(c.tilt),Cos(c.tilt),0, 0,0,0,1) \
                    * Matrix4x4(Cos(c.turn),0,-Sin(c.turn),0, 0,1,0,0, Sin(c.turn),0,Cos(c.turn),0, 0,0,0,1)";
        let stand = "Matrix4x4(Cos(c.turn),0,-Sin(c.turn),0, 0,1,0,0, Sin(c.turn),0,Cos(c.turn),0, 0,0,0,1)";
        let object: b::CompositionObject = set.cast()?;
        for (name, expression) in [
            ("world", world),
            ("view", view.as_str()),
            ("face", face),
            ("stand", stand),
        ] {
            let follows = compositor.CreateExpressionAnimationWithExpression(&text(expression))?;
            follows
                .cast::<b::CompositionAnimation>()?
                .SetReferenceParameter(&text("c"), &set)?;
            object.StartAnimation(&text(name), &follows)?;
        }
        Ok(Rc::new(Self {
            compositor,
            camera: set,
            state: RefCell::new(State {
                unit,
                rest: camera,
                glide: None,
                given: camera,
                told: None,
                still: false,
                crosses: false,
                clear: (0.0, 0.0, 0.0, 0.0),
                solids: None,
                host: None,
                flats: HashMap::new(),
                next: 0,
                hand: None,
                ground: None,
                timer: None,
                settling: None,
                hers: false,
                eye,
                rests: None,
                first: camera,
                reach: None,
                room: (0.0, 0.0),
                fit: 1.0,
                viewed: None,
                arrived: None,
                told_view: None,
                brought: None,
                name: None,
                frames: None,
                raw: camera,
                rise,
                span: None,
                pulls: false,
                said: None,
                rendered: None,
                pointer: None,
                over: None,
                awaits: None,
                resting: None,
            }),
            busy: Cell::new(false),
        }))
    }

    /// Where the camera stands at this moment.
    fn now(&self) -> Camera {
        let state = self.state.borrow();
        match &state.glide {
            Some((glide, began)) => glide.at(began.elapsed().as_secs_f64()),
            None => state.rest,
        }
    }

    fn seen(&self) -> Seen {
        self.sight(self.now())
    }

    /// The scene as it is seen from `camera`, in the room it stands in.
    fn sight(&self, camera: Camera) -> Seen {
        let state = self.state.borrow();
        Seen::new(camera, state.unit)
            .seen_from(Some(Self::eye(&state)))
            .fitted(state.fit)
            .oblique(state.rise)
    }

    /// Whether the scene is seen as a plan, and her hand is a plan's.
    fn plan(&self) -> bool {
        self.state.borrow().rise.is_some()
    }

    /// Whether a plain drag moves across the scene: on a plan, and where the scene says so.
    fn crosses(&self) -> bool {
        self.plan() || self.state.borrow().crosses
    }

    /// `camera` as her hand may leave a plan: held to what stands on it, so that she moves
    /// it across and never away. Through a camera that is moved across, what she looks at stays
    /// over what stands there. Any other camera's sight is as she makes it.
    fn kept(&self, camera: Camera) -> Camera {
        let state = self.state.borrow();
        let plan = state.rise.is_some();
        if !plan && !state.crosses {
            return camera;
        }
        // What stands: what the scene frames, or everything, where it fits its room.
        let stands = state
            .frames
            .map(|framed| (framed.least, framed.most))
            .or(state.reach);
        let Some((least, most)) = stands else {
            return camera;
        };
        let (left, top, right, bottom) = state.clear;
        let on_glass = state.unit * state.fit * 12.0 / held(camera).distance;
        if on_glass <= 0.0 {
            return camera;
        }
        let half = if plan {
            (
                (state.room.0 - left - right).max(0.0) / 2.0 / on_glass,
                (state.room.1 - top - bottom).max(0.0) / 2.0 / on_glass,
            )
        } else {
            (0.0, 0.0)
        };
        crate::logic::scene::kept_on(
            camera,
            state.given,
            (least[0], least[2]),
            (most[0], most[2]),
            half,
        )
    }

    /// How far her eye stands from the glass, in effective pixels, in the room the scene has.
    fn eye(state: &State) -> f64 {
        if state.rise.is_some() {
            // A plan narrows nothing.
            return f64::INFINITY;
        }
        let (_, top, _, bottom) = state.clear;
        state.eye.pixels(state.room.1 - top - bottom, state.unit)
    }

    /// Writes how far her eye stands to the compositor: the scene's room, or what the scene
    /// says of its eye, is another.
    fn narrow(&self) {
        let eye = Self::eye(&self.state.borrow());
        let narrows = if eye.is_infinite() { 0.0 } else { -1.0 / eye };
        if let Err(refused) = self.camera.InsertScalar(&text("narrows"), float(narrows)) {
            crate::windows::told::refused("a scene's eye", &refused);
        }
        self.tell_sight();
    }

    /// The ground has another size, or other things stand on it: a scene that fits its room
    /// is drawn as large as has everything in sight, from where its first sight looks.
    fn refit(&self) {
        let (fit, to) = {
            let state = self.state.borrow();
            let (left, top, right, bottom) = state.clear;
            let room = (state.room.0 - left - right, state.room.1 - top - bottom);
            let eye = Some(Self::eye(&state));
            let fit = state.reach.map_or(1.0, |(least, most)| {
                crate::logic::scene::fit(
                    state.first,
                    state.unit,
                    (eye, state.rise),
                    least,
                    most,
                    room,
                )
            });
            if (fit - state.fit).abs() <= 1e-6 * state.fit.max(1.0) {
                return;
            }
            (fit, state.rest)
        };
        self.state.borrow_mut().fit = fit;
        // The camera stands where it stood, or where it was on its way to, drawn by the new
        // measure.
        let timer = self.state.borrow_mut().timer.take();
        if let Some((timer, _)) = &timer {
            let _ = timer.Stop();
        }
        self.stand_at(to);
        self.rank();
        self.reline();
    }

    /// The camera a scene that frames a part of itself is seen from, in the room it has now:
    /// `camera` itself where the scene frames nothing, or has no room yet.
    fn framing(&self, camera: Camera) -> Camera {
        let (framed, room) = {
            let state = self.state.borrow();
            let (left, top, right, bottom) = state.clear;
            (
                state.frames,
                (state.room.0 - left - right, state.room.1 - top - bottom),
            )
        };
        match framed {
            Some(framed) => crate::logic::scene::framed(camera, &framed, room, |by, spot| {
                self.sight(by).drawn(spot)
            }),
            None => camera,
        }
    }

    /// The ground is `wide` and `high`, in effective pixels.
    fn sized(&self, wide: f64, high: f64) {
        {
            let mut state = self.state.borrow_mut();
            state.room = (wide, high);
            if let Some(Drawer::Lit(solids)) = state.solids.as_mut() {
                solids.sized((wide, high));
            }
        }
        self.narrow();
        self.refit();
        // What a scene frames, it frames in the room it now has: at once, with no travel,
        // unless she has taken the camera somewhere herself.
        let raw = self.state.borrow().raw;
        let camera = self.framing(raw);
        let stands = {
            let mut state = self.state.borrow_mut();
            let another = state.frames.is_some() && state.given != camera;
            if another {
                state.given = camera;
            }
            another && !state.hers
        };
        if stands {
            let timer = self.state.borrow_mut().timer.take();
            if let Some((timer, _)) = &timer {
                let _ = timer.Stop();
            }
            self.stand_at(camera);
            self.rank();
            self.reline();
        }
        self.tell_view();
    }

    /// Tells the program the room the scene stands in and its measure there, where either is
    /// another than it was last told.
    fn tell_view(&self) {
        let tell = {
            let mut state = self.state.borrow_mut();
            // A scene that frames a part of itself stands as far off as the frame asks, which
            // the program does not know: its measure is told as seen from as far off as the
            // program's own camera says, so that what the program reckons by that camera is
            // what stands on the glass.
            let framed = if state.frames.is_some() && state.given.distance > 0.0 {
                state.raw.distance / state.given.distance
            } else {
                1.0
            };
            let now = crate::view::SceneView {
                size: state.room,
                unit: state.unit * state.fit * framed,
                letters: crate::windows::text::text_scale(),
            };
            let news = state.room.0 > 0.0 && state.room.1 > 0.0 && state.told_view != Some(now);
            match (&state.viewed, news) {
                (Some(viewed), true) => {
                    let viewed = Rc::clone(viewed);
                    state.told_view = Some(now);
                    Some((viewed, now))
                }
                _ => None,
            }
        };
        if let Some((viewed, now)) = tell {
            viewed(now);
        }
    }

    /// Writes `camera` to the compositor as where the camera stands, in place of any way it
    /// was on.
    fn stand_at(&self, camera: Camera) {
        let camera = held(camera);
        {
            let mut state = self.state.borrow_mut();
            state.rest = camera;
            state.glide = None;
        }
        let sight = self.sight(camera);
        let (turn, tilt, zoom, at) = sight.drawn_by();
        let (high, deep) = sight.laid_by();
        let written = (|| -> Result<()> {
            let object: b::CompositionObject = self.camera.cast()?;
            for name in ["turn", "tilt", "zoom", "at", "lit"] {
                object.StopAnimation(&text(name))?;
            }
            self.camera.InsertScalar(&text("high"), float(high))?;
            self.camera.InsertScalar(&text("deep"), float(deep))?;
            self.camera.InsertScalar(&text("lit"), float(sight.lit()))?;
            self.camera.InsertScalar(&text("turn"), float(turn))?;
            self.camera.InsertScalar(&text("tilt"), float(tilt))?;
            self.camera.InsertScalar(&text("zoom"), float(zoom))?;
            self.camera.InsertVector3(&text("at"), vector(at))
        })();
        if let Err(refused) = written {
            crate::windows::told::refused("a scene's camera", &refused);
        }
        self.tell_sight();
    }

    /// Tells Pamba's own renderer, where it draws this scene, from where the scene is seen
    /// now and the way its camera is on: each step of a glide as the compositor was given
    /// it, so that the solids and the flat things go the same way at the same moment.
    fn tell_sight(&self) {
        let (rest, glide, room) = {
            let state = self.state.borrow();
            if !matches!(state.solids, Some(Drawer::Lit(_))) {
                return;
            }
            (state.rest, state.glide, state.room)
        };
        let glide = glide.map(|(glide, began)| {
            let mut steps = [self.sight(rest); STEPS as usize + 1];
            for (step, held) in (0..=STEPS).zip(&mut steps) {
                *held = self.sight(glide.between(glide.share(step)));
            }
            (steps, began, glide.lasts)
        });
        let sight = crate::windows::lit::Sight {
            rest: self.sight(rest),
            glide,
            room,
        };
        if let Some(Drawer::Lit(solids)) = self.state.borrow().solids.as_ref() {
            solids.seen(&sight);
        }
    }

    /// Sends the camera on `glide`, run by the compositor; where she has turned movement off,
    /// or the glide goes nowhere, the camera stands at its end at once.
    fn send(self: &Rc<Self>, glide: Glide) {
        if !moves() || !glide.moves() {
            self.stand_at(glide.to);
            self.rested();
            return;
        }
        let started = (|| -> Result<()> {
            let linear = self.compositor.CreateLinearEasingFunction()?;
            let easing: b::CompositionEasingFunction = linear.cast()?;
            let object: b::CompositionObject = self.camera.cast()?;
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a glide lasts a second or two"
            )]
            let lasts = b::TimeSpan {
                Duration: (glide.lasts * 10_000_000.0) as i64,
            };
            let scalars = [
                self.compositor.CreateScalarKeyFrameAnimation()?,
                self.compositor.CreateScalarKeyFrameAnimation()?,
                self.compositor.CreateScalarKeyFrameAnimation()?,
                self.compositor.CreateScalarKeyFrameAnimation()?,
            ];
            let place = self.compositor.CreateVector3KeyFrameAnimation()?;
            for step in 0..=STEPS {
                let progress = f32::from(step) / f32::from(STEPS);
                let sight = self.sight(glide.between(glide.share(step)));
                let (turn, tilt, zoom, at) = sight.drawn_by();
                for (frames, value) in scalars.iter().zip([turn, tilt, zoom, sight.lit()]) {
                    frames.InsertKeyFrameWithEasingFunction(progress, float(value), &easing)?;
                }
                place.InsertKeyFrameWithEasingFunction(progress, vector(at), &easing)?;
            }
            for (frames, name) in scalars.iter().zip(["turn", "tilt", "zoom", "lit"]) {
                frames.cast::<b::KeyFrameAnimation>()?.SetDuration(lasts)?;
                object.StartAnimation(&text(name), frames)?;
            }
            place.cast::<b::KeyFrameAnimation>()?.SetDuration(lasts)?;
            object.StartAnimation(&text("at"), &place)
        })();
        match started {
            Ok(()) => {
                {
                    let mut state = self.state.borrow_mut();
                    state.rest = glide.to;
                    state.glide = Some((glide, Instant::now()));
                }
                self.tell_sight();
                self.attend();
            }
            Err(refused) => {
                crate::windows::told::refused("a scene's camera on its way", &refused);
                self.stand_at(glide.to);
                self.rested();
            }
        }
    }

    /// While the camera is on its way: flat things are painted in the order they stand in as
    /// it goes, and once it has come to rest the program is told.
    fn attend(self: &Rc<Self>) {
        if self.state.borrow().timer.is_some() {
            return;
        }
        let started = (|| -> Result<(b::DispatcherQueueTimer, windows_core::EventRevoker)> {
            let timer = b::DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
            timer.SetInterval(b::TimeSpan { Duration: 800_000 })?;
            timer.SetIsRepeating(true)?;
            let stage = Ui::new(Rc::downgrade(self));
            let ticked = timer.Tick(move |_, _| {
                if let Some(stage) = stage.get().and_then(Weak::upgrade) {
                    stage.tick();
                }
            })?;
            timer.Start()?;
            Ok((timer, ticked))
        })();
        match started {
            Ok(timer) => self.state.borrow_mut().timer = Some(timer),
            Err(refused) => {
                crate::windows::told::refused("a scene's watch of its camera", &refused);
                let to = self.state.borrow().rest;
                self.stand_at(to);
                self.rested();
            }
        }
    }

    fn tick(self: &Rc<Self>) {
        let over = {
            let state = self.state.borrow();
            match &state.glide {
                Some((glide, began)) => began.elapsed().as_secs_f64() >= glide.lasts,
                None => true,
            }
        };
        if over {
            let (timer, to) = {
                let mut state = self.state.borrow_mut();
                (state.timer.take(), state.rest)
            };
            if let Some((timer, _)) = &timer {
                let _ = timer.Stop();
            }
            self.stand_at(to);
            self.rested();
        } else {
            self.rank();
        }
    }

    /// The camera has come to rest: flat things are ranked for where it stands, and the
    /// program is told where she left it.
    fn rested(&self) {
        self.rank();
        self.reline();
        // What gives way is laid anew for where the eye now rests.
        self.mirror();
        let tell = {
            let mut state = self.state.borrow_mut();
            let told = state.told.clone().filter(|_| state.hers);
            state.hers = false;
            told.map(|told| (told, state.rest, state.room))
        };
        if let Some((told, camera, room)) = tell {
            told(
                camera,
                crate::view::Framing::seen_as(self.sight(camera), camera, room),
            );
        }
        // The scene has travelled under a pointer that rests: what stands under it now is
        // what answers it.
        let resting = {
            let state = self.state.borrow();
            state.pointer.filter(|_| state.hand.is_none())
        };
        if resting.is_some() {
            self.point_at(resting);
        }
        // And that it has arrived, wherever it was sent from: the program may then add what it
        // held back while the eye travelled.
        let arrived = self.state.borrow().arrived.clone();
        if let Some(arrived) = arrived {
            arrived();
        }
    }

    /// Stops the camera where it stands now: a hand that takes hold of a scene on its way.
    fn catch(&self) {
        let gliding = self.state.borrow().glide.is_some();
        if gliding {
            let now = self.now();
            let timer = self.state.borrow_mut().timer.take();
            if let Some((timer, _)) = &timer {
                let _ = timer.Stop();
            }
            self.stand_at(now);
        }
    }

    /// What the program asks of the scene at a drawing.
    pub(crate) fn asked(self: &Rc<Self>, asked: &Ground) {
        let raw = if asked.rise.is_some() {
            above(asked.camera)
        } else {
            held(asked.camera)
        };
        let relaid = {
            let mut state = self.state.borrow_mut();
            state.frames = asked.frames;
            state.raw = raw;
            state.clear = asked.clear;
            state.eye = asked.eye;
            state.reach = asked.reach;
            let relaid = state.rise != asked.rise;
            state.rise = asked.rise;
            if relaid {
                state.first = raw;
            }
            relaid
        };
        self.narrow();
        self.refit();
        if relaid {
            // A scene that was seen through a camera is now a plan, or the other way about:
            // it stands as the new sight has it at once, where the program's camera says.
            let timer = self.state.borrow_mut().timer.take();
            if let Some((timer, _)) = &timer {
                let _ = timer.Stop();
            }
            self.stand_at(raw);
            self.rank();
            self.reline();
        }
        let camera = self.framing(raw);
        let bring = {
            let mut state = self.state.borrow_mut();
            state.told.clone_from(&asked.told);
            state.span.clone_from(&asked.span);
            state.still = asked.still;
            state.crosses = asked.crosses;
            state.clear = asked.clear;
            state.eye = asked.eye;
            state.rests = asked.rests.filter(|parts| *parts > 0);
            state.reach = asked.reach;
            state.viewed.clone_from(&asked.viewed);
            state.arrived.clone_from(&asked.arrived);
            state.brought = asked.brought;
            let changed = state.given != camera;
            state.given = camera;
            changed
        };
        self.narrow();
        self.refit();
        self.tell_view();
        // Another camera than the drawing before gave: the scene is brought there, as the
        // program says where it says.
        if bring {
            let from = self.now();
            let brought = {
                let mut state = self.state.borrow_mut();
                state.hers = false;
                state.brought
            };
            let glide = Glide::brought(from, camera);
            self.send(match brought {
                Some(how) => Glide {
                    lasts: how.lasts.as_secs_f64(),
                    pace: crate::logic::scene::Pace::By(how.gait),
                    ..glide
                },
                None => glide,
            });
        }
    }

    // ----- Flat things.

    /// The matrix a flat thing of `stance` is drawn by before it is placed, and the
    /// compositor's value that turns it to face her, where its stance asks one.
    fn stood(stance: Stance) -> (Matrix, Option<&'static str>) {
        let half = AROUND / 2.0;
        let mut corner = IDENTITY;
        corner[3] = [-half, -half, 0.0, 1.0];
        match stance {
            Stance::Facing => (corner, Some("c.face")),
            Stance::Standing => (corner, Some("c.stand")),
            Stance::Flat | Stance::Upright(_) => {
                // Its own turn, which the camera does not change.
                let turned = match stance {
                    Stance::Flat => {
                        let (sin, cos) = std::f64::consts::FRAC_PI_2.sin_cos();
                        [
                            [1.0, 0.0, 0.0, 0.0],
                            [0.0, cos, sin, 0.0],
                            [0.0, -sin, cos, 0.0],
                            [0.0, 0.0, 0.0, 1.0],
                        ]
                    }
                    Stance::Upright(by) => {
                        let (sin, cos) = by.as_radians().sin_cos();
                        [
                            [cos, 0.0, -sin, 0.0],
                            [0.0, 1.0, 0.0, 0.0],
                            [sin, 0.0, cos, 0.0],
                            [0.0, 0.0, 0.0, 1.0],
                        ]
                    }
                    Stance::Facing | Stance::Standing => IDENTITY,
                };
                let mut made = [[0.0; 4]; 4];
                for (row, made) in made.iter_mut().enumerate() {
                    for (column, made) in made.iter_mut().enumerate() {
                        *made = (0..4)
                            .map(|at| {
                                let first = corner
                                    .get(row)
                                    .and_then(|row| row.get(at))
                                    .copied()
                                    .unwrap_or(0.0);
                                let then = turned
                                    .get(at)
                                    .and_then(|row| row.get(column))
                                    .copied()
                                    .unwrap_or(0.0);
                                first * then
                            })
                            .sum();
                    }
                }
                (made, None)
            }
        }
    }

    /// Has `element` drawn by the camera at `place` in `stance`. One that faces her is drawn at
    /// its own size over its place unless it is `scaled` with the scene.
    fn follow(
        &self,
        element: &b::UIElement,
        spot: &b::CompositionPropertySet,
        stance: Stance,
        scaled: bool,
    ) -> Result<()> {
        if matches!(stance, Stance::Facing) && !scaled {
            return self.pin(element, spot);
        }
        let (corner, facing) = Self::stood(stance);
        let expression = match facing {
            Some(facing) => {
                format!("m * {facing} * Matrix4x4.CreateTranslation(k.p - c.at) * c.view")
            }
            None => "m * Matrix4x4.CreateTranslation(k.p - c.at) * c.view".to_owned(),
        };
        let follows = self
            .compositor
            .CreateExpressionAnimationWithExpression(&text(&expression))?;
        let animation: b::CompositionAnimation = follows.cast()?;
        animation.SetMatrix4x4Parameter(&text("m"), native(&corner))?;
        animation.SetReferenceParameter(&text("k"), spot)?;
        animation.SetReferenceParameter(&text("c"), &self.camera)?;
        animation.SetTarget(&text("TransformMatrix"))?;
        element.StartAnimation(&follows.cast::<b::ICompositionAnimationBase>()?)
    }

    /// Has `element` drawn at its own size with its centre over where the place `spot` holds
    /// is drawn, on a whole pixel: the compositor reckons where that is at every frame.
    fn pin(&self, element: &b::UIElement, spot: &b::CompositionPropertySet) -> Result<()> {
        // The place as the camera has turned, tipped and sized it, from what it looks at.
        let along = |column: u8| {
            format!(
                "((k.p.X - c.at.X) * c.world._1{column} + (k.p.Y - c.at.Y) * c.world._2{column} \
                 + (k.p.Z - c.at.Z) * c.world._3{column})"
            )
        };
        let turned = self
            .compositor
            .CreateExpressionAnimationWithExpression(&text(&format!(
                "Vector3({}, {}, {})",
                along(1),
                along(2),
                along(3)
            )))?;
        let animation: b::CompositionAnimation = turned.cast()?;
        animation.SetReferenceParameter(&text("k"), spot)?;
        animation.SetReferenceParameter(&text("c"), &self.camera)?;
        spot.cast::<b::CompositionObject>()?
            .StartAnimation(&text("s"), &turned)?;
        // What stands nearer is drawn further from the middle; what stands at her eye or
        // behind it is held far from it.
        // And as far up the glass as it moved to give way (`o`), so that it is pressed
        // where it is seen.
        let drawn = "Matrix4x4.CreateTranslation(Vector3(\
             Round(k.s.X / Max(1 + k.s.Z * c.narrows, 0.05)) + k.o.X, \
             Round(k.s.Y / Max(1 + k.s.Z * c.narrows, 0.05)) + k.o.Y, 0))";
        let follows = self
            .compositor
            .CreateExpressionAnimationWithExpression(&text(drawn))?;
        let animation: b::CompositionAnimation = follows.cast()?;
        animation.SetReferenceParameter(&text("k"), spot)?;
        animation.SetReferenceParameter(&text("c"), &self.camera)?;
        animation.SetTarget(&text("TransformMatrix"))?;
        element.StartAnimation(&follows.cast::<b::ICompositionAnimationBase>()?)
    }

    /// Stands a flat thing in the scene: `element` is drawn at `place` in `stance` from now
    /// on, and is told by the number given back.
    #[allow(
        clippy::too_many_arguments,
        reason = "one flat thing: where and how it stands, how large, and how it gives way"
    )]
    fn stand(
        &self,
        element: &b::UIElement,
        place: (f64, f64, f64),
        stance: Stance,
        size: (f64, f64),
        scaled: bool,
        forward: i32,
        gives: Option<crate::logic::marks::GivesWay>,
    ) -> Result<u64> {
        let spot = self.compositor.CreatePropertySet()?;
        let unit = self.state.borrow().unit;
        spot.InsertVector3(
            &text("p"),
            vector(Seen::new(Camera::FIRST, unit).pixels(place)),
        )?;
        spot.InsertVector3(&text("s"), vector((0.0, 0.0, 0.0)))?;
        spot.InsertVector3(&text("o"), vector((0.0, 0.0, 0.0)))?;
        self.follow(element, &spot, stance, scaled)?;
        let mut state = self.state.borrow_mut();
        state.next += 1;
        let number = state.next;
        state.flats.insert(
            number,
            Flat {
                element: element.clone(),
                spot,
                place,
                stance,
                size,
                scaled,
                forward,
                rank: i32::MIN,
                mirrored: false,
                gives,
                lies: crate::logic::marks::Lies {
                    up: 0.0,
                    seen: true,
                },
            },
        );
        Ok(number)
    }

    /// A flat thing given another place, stance or size at a drawing.
    fn restand(
        &self,
        number: u64,
        place: (f64, f64, f64),
        stance: Stance,
        size: (f64, f64),
        forward: i32,
        gives: Option<crate::logic::marks::GivesWay>,
    ) {
        let (unit, moved, turned) = {
            let mut state = self.state.borrow_mut();
            let unit = state.unit;
            let Some(flat) = state.flats.get_mut(&number) else {
                return;
            };
            let (moved, turned) = (flat.place != place, flat.stance != stance);
            flat.place = place;
            flat.stance = stance;
            flat.size = size;
            flat.forward = forward;
            flat.gives = gives;
            (unit, moved, turned)
        };
        let state = self.state.borrow();
        let Some(flat) = state.flats.get(&number) else {
            return;
        };
        let written = (|| -> Result<()> {
            if turned {
                self.follow(&flat.element, &flat.spot, stance, flat.scaled)?;
            }
            if moved {
                let to = vector(Seen::new(Camera::FIRST, unit).pixels(place));
                if moves() {
                    let travel = self.travel(to)?;
                    flat.spot
                        .cast::<b::CompositionObject>()?
                        .StartAnimation(&text("p"), &travel)?;
                } else {
                    flat.spot.InsertVector3(&text("p"), to)?;
                }
            }
            Ok(())
        })();
        if let Err(refused) = written {
            crate::windows::told::refused("where a thing of a scene stands", &refused);
        }
    }

    /// The way a thing of a scene comes to `to`.
    fn travel(&self, to: b::Vector3) -> Result<b::Vector3KeyFrameAnimation> {
        super::moving::vector3_to(&self.compositor, to, super::moving::Travel::USUAL)
    }

    fn leave(&self, number: u64) {
        // The element may be going with the window: nothing is asked of it.
        self.state.borrow_mut().flats.remove(&number);
    }

    /// Paints flat things in the order they stand in for where the camera is now: what is
    /// further first.
    fn rank(&self) {
        let seen = self.seen();
        let mut state = self.state.borrow_mut();
        // What stands higher above its page is painted over what stands lower, as a card that
        // has opened over the names beside it; of two that stand as high, the nearer.
        let mut order: Vec<(u64, i32, f64)> = state
            .flats
            .iter()
            .map(|(number, flat)| {
                (
                    *number,
                    flat.forward,
                    seen.farthest(flat.place, flat.stance, flat.size),
                )
            })
            .collect();
        order.sort_by(|one, other| {
            one.1
                .cmp(&other.1)
                .then(one.2.total_cmp(&other.2))
                .then(one.0.cmp(&other.0))
        });
        for (rank, (number, ..)) in order.into_iter().enumerate() {
            let rank = i32::try_from(rank).unwrap_or(i32::MAX);
            if let Some(flat) = state.flats.get_mut(&number)
                && flat.rank != rank
            {
                flat.rank = rank;
                let _ = b::Canvas::SetZIndex(&flat.element, rank);
            }
        }
    }

    // ----- Solids.

    /// How thick a line of a line drawing is, in the scene's units, for it to stand a pixel and
    /// a half on the glass where the camera rests.
    fn line(&self) -> f64 {
        let state = self.state.borrow();
        let on_glass = state.unit * state.fit * 12.0 / state.rest.distance.max(0.01);
        1.6 / on_glass.max(0.01)
    }

    /// Has the lines of a line drawing made for where the camera now rests.
    fn reline(&self) {
        let line = self.line();
        if let Some(solids) = self.state.borrow_mut().solids.as_mut() {
            solids.lined(line);
        }
    }

    /// The solids a drawing gives, with what lies about them.
    /// Has what is seen of the scene's flat things read anew each time Windows has drawn
    /// the window: a word, a colour or a size that a drawing changed is then in the picture
    /// the solids are drawn into, at the next one.
    fn watch(self: &Rc<Self>) {
        if self.state.borrow().rendered.is_some() {
            return;
        }
        let stage = Ui::new(Rc::downgrade(self));
        let heard = b::CompositionTarget::Rendered(move |_, _| {
            if let Some(stage) = stage.get().and_then(Weak::upgrade) {
                stage.mirror();
            }
        });
        match heard {
            Ok(heard) => self.state.borrow_mut().rendered = Some(heard),
            Err(refused) => {
                crate::windows::told::refused("a scene's watch of what Windows drew", &refused);
            }
        }
    }

    /// Reads what Windows has laid out of every flat thing that faces her at its own size,
    /// and hands it to the renderer that draws the scene's solids, where that is Pamba's
    /// own and writes words: each such thing is then drawn in the solids' own picture, and
    /// its element kept unseen. A thing that holds more than words and plain surfaces, and
    /// every thing where Windows' renderer draws the scene, is Windows' to show.
    fn mirror(&self) {
        let writes = matches!(self.state.borrow().solids, Some(Drawer::Lit(_)))
            && crate::windows::lit::writes();
        let letters = crate::windows::text_scale();
        // Whether the eye rests: only then are the things that give way laid against each
        // other. While it travels, or her hand turns the scene, each keeps to its thing as
        // it was last laid.
        let (flats, resting): (Vec<_>, bool) = {
            let state = self.state.borrow();
            let flats = state
                .flats
                .iter()
                .map(|(number, flat)| {
                    (
                        *number,
                        flat.rank,
                        flat.element.clone(),
                        flat.place,
                        matches!(flat.stance, Stance::Facing) && !flat.scaled,
                        flat.mirrored,
                        flat.gives,
                        flat.lies,
                        flat.spot.clone(),
                    )
                })
                .collect();
            let resting =
                state.glide.is_none() && !matches!(state.hand, Some(Hand::Turning { .. }));
            (flats, resting)
        };
        let seen = self.seen();
        let mut read: Vec<Read> = Vec::new();
        let mut changed: Vec<(u64, bool)> = Vec::new();
        let began = Instant::now();
        for (number, rank, element, place, facing, mirrored, gives, lies, spot) in flats {
            let marks = (writes && facing)
                .then(|| super::mirror::read(&element, AROUND / 2.0, letters))
                .flatten();
            let drawn = marks.is_some();
            if let Some(marks) = marks {
                read.push((number, rank, place, marks, gives, lies, spot));
            }
            if drawn != mirrored {
                if let Err(refused) = element.SetOpacity(if drawn { 0.0 } else { 1.0 }) {
                    crate::windows::told::refused("a thing of a scene kept unseen", &refused);
                }
                changed.push((number, drawn));
            }
        }
        if writes {
            crate::windows::lit::read_back(began.elapsed());
        }
        // Where anything gives way and the eye rests, all of them are laid against each
        // other; what came of it is kept with each thing.
        let moved = if resting {
            lay_anew(&mut read, &seen)
        } else {
            Vec::new()
        };
        let mut things: Vec<(i32, crate::logic::marks::Thing)> = Vec::new();
        for (number, rank, place, mut marks, _, lies, _) in read {
            if !lies.seen {
                continue;
            }
            moved_up(&mut marks, lies.up);
            things.push((
                rank,
                crate::logic::marks::Thing {
                    key: number,
                    place,
                    marks,
                },
            ));
        }
        // What is painted over what, as Windows' own elements are ranked.
        things.sort_by_key(|(rank, thing)| (*rank, thing.key));
        let mut state = self.state.borrow_mut();
        for (number, drawn) in changed {
            if let Some(flat) = state.flats.get_mut(&number) {
                flat.mirrored = drawn;
            }
        }
        for (number, lies) in moved {
            if let Some(flat) = state.flats.get_mut(&number) {
                flat.lies = lies;
            }
        }
        if let Some(Drawer::Lit(solids)) = state.solids.as_mut() {
            solids.marked(things.into_iter().map(|(_, thing)| thing).collect());
        }
    }

    fn set_bodies(self: &Rc<Self>, given: &[Body], lamps: &Rc<[Lamp]>, mut around: Around) {
        around.line = self.line();
        self.drawn_as(&around);
        self.watch();
        // As the renderer's light has it tipped, which for a plan is not as the camera says.
        let tilt = self.seen().lit();
        let wait = {
            let mut state = self.state.borrow_mut();
            state
                .solids
                .as_mut()
                .and_then(|solids| solids.set(given, lamps, around, tilt))
        };
        self.settle_in(wait);
    }

    /// Has the scene's solids drawn by the renderer that what lies about them asks for: Pamba's
    /// own where the scene has a ground of its own and the computer gives a device, Windows'
    /// otherwise. A scene that gains or loses its ground, and a contrast theme that comes or
    /// goes, has the one let go and the other raised in its place.
    fn drawn_as(&self, around: &Around) {
        let wanted = crate::windows::lit::draws(around);
        let (host, unit, room) = {
            let state = self.state.borrow();
            let lit = matches!(state.solids, Some(Drawer::Lit(_)));
            if state.solids.is_some() && lit == wanted {
                return;
            }
            (state.host.clone(), state.unit, state.room)
        };
        let Some(host) = host else {
            return;
        };
        let before = self.state.borrow_mut().solids.take();
        if let Some(mut before) = before {
            before.take_down();
        }
        let composed =
            || Solids::raise(&self.compositor, &self.camera, &host, unit).map(Drawer::Composed);
        let raised = if wanted {
            crate::windows::lit::Solids::raise(&self.compositor, &host, room)
                .map(Drawer::Lit)
                .or_else(|refused| {
                    crate::windows::told::refused("a scene's own renderer", &refused);
                    composed()
                })
        } else {
            composed()
        };
        match raised {
            Ok(raised) => self.state.borrow_mut().solids = Some(raised),
            Err(refused) => crate::windows::told::refused("a scene's solids", &refused),
        }
        self.tell_sight();
    }

    /// Has what travels gathered in with the rest once it has come to rest, `wait` from now.
    fn settle_in(self: &Rc<Self>, wait: Option<std::time::Duration>) {
        let Some(wait) = wait else {
            return;
        };
        let started = (|| -> Result<(b::DispatcherQueueTimer, windows_core::EventRevoker)> {
            let timer = b::DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
            timer.SetInterval(b::TimeSpan {
                Duration: i64::try_from(wait.as_nanos() / 100)
                    .unwrap_or(i64::MAX)
                    .max(10_000),
            })?;
            timer.SetIsRepeating(false)?;
            let held = Ui::new(Rc::downgrade(self));
            let ticked = timer.Tick(move |_, _| {
                if let Some(stage) = held.get().and_then(Weak::upgrade) {
                    let wait = {
                        let mut standing = stage.state.borrow_mut();
                        standing.settling = None;
                        standing.solids.as_mut().and_then(Drawer::settle)
                    };
                    stage.settle_in(wait);
                }
            })?;
            timer.Start()?;
            Ok((timer, ticked))
        })();
        match started {
            // The one before it, where there was one, is let go with its hearing.
            Ok(timer) => {
                let before = self.state.borrow_mut().settling.replace(timer);
                if let Some((timer, _)) = before {
                    let _ = timer.Stop();
                }
            }
            Err(refused) => {
                crate::windows::told::refused(
                    "a scene's gathering of what has come to rest",
                    &refused,
                );
            }
        }
    }

    /// The solid that takes a press which stands first on the line of sight through the point
    /// `at` effective pixels right of the scene's centre and down from it: its place among
    /// those that stand.
    fn under(&self, at: (f64, f64)) -> Option<usize> {
        let ray = self.seen().ray(at);
        self.state.borrow_mut().solids.as_mut()?.under(&ray)
    }

    /// Marks the solid her pointer stands on, where it takes a press, and unmarks the one it
    /// stood on.
    fn point_at(&self, at: Option<(f64, f64)>) {
        let now = at.and_then(|at| self.under(at));
        let seen = self.seen();
        let mut state = self.state.borrow_mut();
        state.pointer = at;
        if let Some(solids) = state.solids.as_mut() {
            solids.point_at(now, &seen);
        }
    }

    /// The thing that says it is told of her pointer, where one stands under `at`: what tells
    /// it from every other, and what is told.
    fn told_at(&self, at: Option<(f64, f64)>) -> Option<Rested> {
        let number = self.under(at?)?;
        let state = self.state.borrow();
        let solids = state.solids.as_ref()?;
        Some((solids.thing_of(number), solids.pointed_of(number)?))
    }

    /// Her pointer, with no hand of hers on the scene, stands at `at`, or over the scene no
    /// more. What it rested on is told that it left; and what it came to is told once it has
    /// stood there for [`RESTS`].
    fn rest_on(self: &Rc<Self>, at: Option<(f64, f64)>) {
        let thing = self.told_at(at).map(|(thing, _)| thing);
        let (left, before) = {
            let mut state = self.state.borrow_mut();
            let left = if state.over.as_ref().map(|(over, _)| *over) == thing {
                None
            } else {
                state.over.take()
            };
            let waits = thing.filter(|_| state.over.is_none());
            if state.awaits == waits {
                (left, None)
            } else {
                state.awaits = waits;
                (left, state.resting.take())
            }
        };
        if let Some((timer, _)) = before {
            let _ = timer.Stop();
        }
        if let Some((_, tell)) = left {
            tell(false);
        }
        let waits = {
            let state = self.state.borrow();
            state.awaits.is_some() && state.resting.is_none()
        };
        if !waits {
            return;
        }
        let started = (|| -> Result<(b::DispatcherQueueTimer, windows_core::EventRevoker)> {
            let timer = b::DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
            timer.SetInterval(b::TimeSpan {
                Duration: i64::try_from(RESTS.as_nanos() / 100).unwrap_or(i64::MAX),
            })?;
            timer.SetIsRepeating(false)?;
            let held = Ui::new(Rc::downgrade(self));
            let ticked = timer.Tick(move |_, _| {
                if let Some(stage) = held.get().and_then(Weak::upgrade) {
                    stage.rested_on();
                }
            })?;
            timer.Start()?;
            Ok((timer, ticked))
        })();
        match started {
            Ok(timer) => self.state.borrow_mut().resting = Some(timer),
            Err(refused) => {
                crate::windows::told::refused("a scene's wait for a pointer at rest", &refused);
            }
        }
    }

    /// Her pointer has stood on one thing for as long as it takes to rest there: the program
    /// is told, by what the latest drawing says of the thing.
    fn rested_on(&self) {
        let (awaited, pointer, _waited) = {
            let mut state = self.state.borrow_mut();
            let pointer = state.pointer.filter(|_| state.hand.is_none());
            (state.awaits.take(), pointer, state.resting.take())
        };
        let Some((thing, tell)) = self
            .told_at(pointer)
            .filter(|(thing, _)| Some(*thing) == awaited)
        else {
            return;
        };
        self.state.borrow_mut().over = Some((thing, Rc::clone(&tell)));
        tell(true);
    }

    /// The thing her pointer stands on goes down under her press, or comes back as she lets
    /// go: it answers before the program has heard of the press.
    fn press_shown(&self, down: bool) {
        let seen = self.seen();
        if let Some(solids) = self.state.borrow_mut().solids.as_mut() {
            solids.pressed(down, &seen);
        }
    }

    /// The upright room on the window that the flat thing `number` is drawn in now, where it
    /// is `own` effective pixels wide and high before the scene draws it.
    fn room_on_glass(&self, number: u64, own: (f64, f64)) -> Option<(f64, f64, f64, f64)> {
        let seen = self.seen();
        let state = self.state.borrow();
        let flat = state.flats.get(&number)?;
        let ground = state.ground.as_ref()?;
        let corner = ground
            .TransformToVisual(None::<&b::UIElement>)
            .and_then(|to_window| to_window.TransformPoint(b::Point { X: 0.0, Y: 0.0 }))
            .ok()?;
        let size = ground.ActualSize().ok()?;
        let (left, top, right, bottom) = state.clear;
        // Where the scene's centre lies on the window.
        let middle = (
            f64::from(corner.X) + left + (f64::from(size.X) - left - right) / 2.0,
            f64::from(corner.Y) + top + (f64::from(size.Y) - top - bottom) / 2.0,
        );
        let half = (own.0 / 2.0, own.1 / 2.0);
        let (least, most) = if matches!(flat.stance, Stance::Facing) && !flat.scaled {
            // Of the glass: at its own size over where its place is drawn.
            let at = seen.drawn(flat.place)?;
            (
                (at.0 - half.0, at.1 - half.1),
                (at.0 + half.0, at.1 + half.1),
            )
        } else {
            // Of the scene: the room about its four corners as the camera sees them.
            let reach = (half.0 / state.unit, half.1 / state.unit);
            let place = flat.place;
            let lies = matches!(flat.stance, Stance::Flat);
            let mut least = (f64::INFINITY, f64::INFINITY);
            let mut most = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for (across, down) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let spot = if lies {
                    (
                        place.0 + across * reach.0,
                        place.1,
                        place.2 + down * reach.1,
                    )
                } else {
                    (
                        place.0 + across * reach.0,
                        place.1 - down * reach.1,
                        place.2,
                    )
                };
                let at = seen.drawn(spot)?;
                least = (least.0.min(at.0), least.1.min(at.1));
                most = (most.0.max(at.0), most.1.max(at.1));
            }
            (least, most)
        };
        Some((
            middle.0 + least.0,
            middle.1 + least.1,
            most.0 - least.0,
            most.1 - least.1,
        ))
    }

    // ----- Her hand.

    /// Where a pointer stands from the scene's centre, in effective pixels to the right and
    /// down.
    fn centred(&self, at: (f64, f64)) -> (f64, f64) {
        let state = self.state.borrow();
        let size = state
            .ground
            .as_ref()
            .and_then(|ground| ground.ActualSize().ok())
            .map_or((0.0, 0.0), |size| (f64::from(size.X), f64::from(size.Y)));
        let (left, top, right, bottom) = state.clear;
        (
            at.0 - (left + (size.0 - left - right) / 2.0),
            at.1 - (top + (size.1 - top - bottom) / 2.0),
        )
    }

    /// The rectangle she pulls out reaches from `from` of the ground to where her pointer now
    /// stands, at `at` of the scene's own room: it is laid there, and its size said beside
    /// her hand.
    fn pull_to(&self, from: (f64, f64), at: (f64, f64)) -> Option<crate::view::Span> {
        let to = self.seen().ray(self.centred(at)).meets_ground(0.0)?;
        let span = crate::view::Span { from, to };
        let (spans, ground) = {
            let state = self.state.borrow();
            (state.span.clone()?, state.ground.clone()?)
        };
        let words = (spans.says)(span);
        // Where her pointer stands in the window, which the words stand beside.
        let beside = ground
            .TransformToVisual(None::<&b::UIElement>)
            .and_then(|to_window| {
                to_window.TransformPoint(b::Point {
                    X: float(at.0),
                    Y: float(at.1),
                })
            })
            .map_or(at, |point| (f64::from(point.X), f64::from(point.Y)));
        let mut state = self.state.borrow_mut();
        let laid = state.solids.as_mut().map_or(Ok(()), |solids| {
            solids.pulled(Some((from, to)), spans.colour)
        });
        let said = match &state.said {
            Some(said) => said.say(beside, &words),
            None => super::held::Said::beside(&ground, beside, &words).map(|said| {
                state.said = Some(said);
            }),
        };
        if let Err(refused) = laid.and(said) {
            crate::windows::told::refused("a rectangle pulled out on a scene's ground", &refused);
        }
        Some(span)
    }

    /// She has let go of the rectangle she pulled out from `from` of the ground, at `at` of
    /// the scene's room: it is taken from the ground, and the program is sent it where it is
    /// one.
    fn pulled_out(&self, from: (f64, f64), at: (f64, f64)) {
        let span = self.pull_to(from, at);
        self.pulled_away();
        let took = self
            .state
            .borrow()
            .span
            .as_ref()
            .map(|spans| Rc::clone(&spans.took));
        if let (Some(span), Some(took)) = (span, took)
            && span.wide() > 1e-6
            && span.deep() > 1e-6
        {
            took(span);
        }
    }

    /// The rectangle she was pulling out is taken from the ground, with its words.
    fn pulled_away(&self) {
        let mut state = self.state.borrow_mut();
        state.said = None;
        if let Some(solids) = state.solids.as_mut() {
            let _ = solids.pulled(None, [0.0; 4]);
        }
    }

    fn pressed(self: &Rc<Self>, pointer: u32, at: (f64, f64), across: bool) -> bool {
        // A scene that takes a rectangle has a plain drag on its ground pull one out.
        {
            let mut state = self.state.borrow_mut();
            state.pulls = state.span.is_some() && !across;
        }
        if self.state.borrow().still {
            // A scene she cannot turn still takes a press on a solid.
            self.state.borrow_mut().hand = Some(Hand::Down {
                pointer,
                from: at,
                across: false,
            });
            self.point_at(Some(self.centred(at)));
            self.press_shown(true);
            return true;
        }
        self.catch();
        // A plan is moved across by a plain drag, and turned by what moves a camera across.
        let across = across != self.crosses();
        self.state.borrow_mut().hand = Some(Hand::Down {
            pointer,
            from: at,
            across,
        });
        // A finger has not rested over the thing before it presses: the thing is found now,
        // and goes down under it at once.
        self.point_at(Some(self.centred(at)));
        self.press_shown(true);
        true
    }

    fn moved(self: &Rc<Self>, pointer: u32, at: (f64, f64)) {
        let hand = self.state.borrow().hand;
        let now = Instant::now();
        match hand {
            None => {
                let at = Some(self.centred(at));
                self.point_at(at);
                self.rest_on(at);
            }
            Some(Hand::Down {
                pointer: held,
                from,
                across,
            }) if held == pointer => {
                let far = (at.0 - from.0).hypot(at.1 - from.1);
                let (still, pulls) = {
                    let state = self.state.borrow();
                    (state.still, state.pulls)
                };
                if far > SLACK && pulls {
                    self.point_at(None);
                    // From where on the ground her hand went down; off the ground, nothing.
                    let on_ground = self.seen().ray(self.centred(from)).meets_ground(0.0);
                    if let Some(from) = on_ground {
                        self.state.borrow_mut().hand = Some(Hand::Pulling { pointer, from });
                        self.pull_to(from, at);
                    }
                } else if far > SLACK && !still {
                    self.point_at(None);
                    let began = self.now();
                    self.state.borrow_mut().hand = Some(Hand::Turning {
                        pointer,
                        from,
                        began,
                        across,
                        before: (from, now),
                        last: (at, now),
                    });
                    self.turn_to(began, from, at, across);
                }
            }
            Some(Hand::Pulling {
                pointer: held,
                from,
            }) if held == pointer => {
                self.pull_to(from, at);
            }
            Some(Hand::Turning {
                pointer: held,
                from,
                began,
                across,
                before,
                last,
            }) if held == pointer => {
                // Her speed is taken over the last tenth of a second or so.
                let before = if now.duration_since(last.1).as_millis() > 30 {
                    last
                } else {
                    before
                };
                self.state.borrow_mut().hand = Some(Hand::Turning {
                    pointer,
                    from,
                    began,
                    across,
                    before,
                    last: (at, now),
                });
                self.turn_to(began, from, at, across);
            }
            Some(_) => {}
        }
    }

    fn turn_to(&self, began: Camera, from: (f64, f64), at: (f64, f64), across: bool) {
        let by = (at.0 - from.0, at.1 - from.1);
        let unit = {
            let state = self.state.borrow();
            state.unit * state.fit
        };
        let camera = if across {
            self.kept(moved_across(began, by, unit))
        } else if self.plan() {
            // A plan is turned and never tipped.
            turned_by(began, -by.0 * crate::logic::scene::PER_PIXEL, 0.0)
        } else {
            dragged(began, by)
        };
        self.state.borrow_mut().hers = true;
        self.stand_at(camera);
        self.rank();
    }

    /// Her pointer was let go at `at` of the ground, which is `in_window` of the window.
    fn released(self: &Rc<Self>, pointer: u32, at: (f64, f64), in_window: Option<(f64, f64)>) {
        let hand = self.state.borrow_mut().hand.take();
        match hand {
            Some(Hand::Down { pointer: held, .. }) if held == pointer => {
                // It never moved far: a press on what stands there, which comes back up
                // under her hand as the program is told.
                self.press_shown(false);
                let press = self.under(self.centred(at)).and_then(|number| {
                    let state = self.state.borrow();
                    let solids = state.solids.as_ref()?;
                    Some((solids.press_of(number)?, solids.thing_of(number)))
                });
                if let Some((press, thing)) = press {
                    // A solid is a thing she pressed, as a control is: its press is judged
                    // against the one before it, and what it brings where she pressed takes
                    // no press of hers before she can have seen it.
                    match in_window {
                        Some(in_window) => {
                            crate::windows::xaml::pressed_drawn(thing, in_window, || press());
                        }
                        None => press(),
                    }
                }
            }
            Some(Hand::Pulling {
                pointer: held,
                from,
            }) if held == pointer => self.pulled_out(from, at),
            Some(Hand::Turning {
                pointer: held,
                across,
                before,
                last,
                ..
            }) if held == pointer => {
                let over = last.1.duration_since(before.1).as_secs_f64();
                let idle = Instant::now().duration_since(last.1).as_millis();
                let from = self.now();
                if across {
                    // Let go while it moved across the ground, the ground slides on a little
                    // the way it went: it has weight, and a hand that rested first leaves it.
                    let slides = (over > 0.0 && idle <= 90 && moves())
                        .then(|| {
                            (
                                (last.0.0 - before.0.0) / over,
                                (last.0.1 - before.0.1) / over,
                            )
                        })
                        .filter(|speed| speed.0.hypot(speed.1) >= 160.0);
                    match slides {
                        Some(speed) => {
                            /// How long a ground that slides takes to lose most of its speed,
                            /// in seconds, and the fastest it slides, in effective pixels a
                            /// second.
                            const SLOWS: f64 = 0.22;
                            const FASTEST: f64 = 4000.0;
                            let unit = {
                                let state = self.state.borrow();
                                state.unit * state.fit
                            };
                            let by = (
                                speed.0.clamp(-FASTEST, FASTEST) * SLOWS,
                                speed.1.clamp(-FASTEST, FASTEST) * SLOWS,
                            );
                            let to = self.kept(moved_across(from, by, unit));
                            self.send(Glide::sliding(from, to));
                        }
                        None => self.rested(),
                    }
                    return;
                }
                let plan = self.plan();
                // A hand that rested before it let go leaves the scene where it stands.
                let speed = (!(over <= 0.0 || idle > 90))
                    .then(|| {
                        (
                            -(last.0.0 - before.0.0) / over * crate::logic::scene::PER_PIXEL,
                            if plan {
                                0.0
                            } else {
                                (last.0.1 - before.0.1) / over * crate::logic::scene::PER_PIXEL
                            },
                        )
                    })
                    .filter(|speed| speed.0.abs() >= 20.0 || speed.1.abs() >= 20.0);
                let rests = self.state.borrow().rests;
                match (speed, rests) {
                    (None, None) => self.rested(),
                    (Some(speed), None) => self.send(Glide::coasting(from, speed)),
                    // A scene that rests on parts of a turn goes on to the part nearest where
                    // it would have come to rest.
                    (speed, Some(parts)) => {
                        let to = speed.map_or(from, |speed| Glide::coasting(from, speed).to);
                        let part = 360.0 / f64::from(parts);
                        let turn = (to.turn.as_degrees() / part).round() * part;
                        let to = Camera {
                            turn: Angle::degrees(turn),
                            ..to
                        };
                        self.send(Glide {
                            lasts: 0.32,
                            ..Glide::brought(from, to)
                        });
                    }
                }
            }
            other => self.state.borrow_mut().hand = other,
        }
    }

    fn wheel(self: &Rc<Self>, at: (f64, f64), notches: f64) {
        if self.state.borrow().still {
            return;
        }
        let from = self.now();
        // Towards what her pointer stands on, on the ground.
        let towards = self.sight(from).ray(self.centred(at)).meets_ground(0.0);
        // Each notch counts from where the one before it was taking the eye, so that a wheel
        // turned fast draws as near as one turned slowly.
        let rest = {
            let mut state = self.state.borrow_mut();
            state.hers = true;
            state.rest
        };
        let to = self.kept(drawn_near(rest, notches, towards));
        self.send(Glide {
            lasts: 0.16,
            ..Glide::brought(from, to)
        });
    }

    /// The flat thing of this stage that `source` is, or stands in: its number.
    fn holds(self: &Rc<Self>, source: &IInspectable) -> Option<u64> {
        let ground = self.state.borrow().ground.as_ref().map(identity);
        let mut at = source.cast::<b::DependencyObject>().ok();
        while let Some(here) = at {
            let own = identity(&here);
            if Some(own) == ground {
                return None;
            }
            let stood = STANDING.with_borrow(|standing| standing.get(&own).cloned());
            if let Some((stage, number)) = stood {
                return stage
                    .upgrade()
                    .is_some_and(|stage| Rc::ptr_eq(&stage, self))
                    .then_some(number);
            }
            at = b::VisualTreeHelper::GetParent(&here).ok();
        }
        None
    }

    /// An arrow struck while the keyboard stands on the thing `from`: the keyboard goes to the
    /// nearest thing that way on the glass which takes it, and the eye follows where that
    /// thing stands out of sight. Whether there was such a thing.
    fn step(self: &Rc<Self>, from: u64, way: crate::logic::scene::Way) -> bool {
        let seen = self.seen();
        let (here, things, half) = {
            let state = self.state.borrow();
            let drawn = |flat: &Flat| seen.drawn(flat.place);
            let Some(here) = state.flats.get(&from).and_then(drawn) else {
                return false;
            };
            let things: Vec<(u64, (f64, f64))> = state
                .flats
                .iter()
                .filter(|(number, _)| **number != from)
                .filter_map(|(number, flat)| Some((*number, drawn(flat)?)))
                .collect();
            let (left, top, right, bottom) = state.clear;
            let half = (
                (state.room.0 - left - right) / 2.0,
                (state.room.1 - top - bottom) / 2.0,
            );
            (here, things, half)
        };
        for number in crate::logic::scene::towards(here, &things, way) {
            let Some((element, place)) = self
                .state
                .borrow()
                .flats
                .get(&number)
                .map(|flat| (flat.element.clone(), flat.place))
            else {
                continue;
            };
            // Most things of a scene take no keyboard: a name, a figure, a plate.
            let took = b::FocusManager::FindFirstFocusableElement(&element)
                .and_then(|found| found.cast::<b::UIElement>())
                .and_then(|found| found.Focus(b::FocusState::Keyboard))
                .unwrap_or(false);
            if !took {
                continue;
            }
            // Where it stands out of sight, or at the very edge, the eye goes to it.
            let at = things
                .iter()
                .find(|(other, _)| *other == number)
                .map_or((0.0, 0.0), |(_, at)| *at);
            let out = at.0.abs() > half.0 - 24.0 || at.1.abs() > half.1 - 24.0;
            if out && !self.state.borrow().still {
                let now = self.now();
                let to = Camera {
                    looks_at: place,
                    ..self.state.borrow().rest
                };
                self.state.borrow_mut().hers = true;
                self.send(Glide {
                    lasts: 0.24,
                    ..Glide::brought(now, held(to))
                });
            }
            return true;
        }
        false
    }

    /// The keyboard has come to the scene's ground: its name is said, which Windows does not
    /// say by itself of a ground that is no control.
    fn arrived(&self) {
        let name = self.state.borrow().name.clone();
        if let Some(name) = name {
            crate::windows::xaml::announce(&name);
        }
    }

    /// A key struck while the keyboard stands on the scene's ground; whether it was the
    /// scene's.
    fn key(self: &Rc<Self>, key: i32, ctrl: bool) -> bool {
        /// Windows' numbers of the keys a scene answers.
        const LEFT: i32 = 37;
        const UP: i32 = 38;
        const RIGHT: i32 = 39;
        const DOWN: i32 = 40;
        const HOME: i32 = 36;
        const PLUS: i32 = 187;
        const MINUS: i32 = 189;
        const ADD: i32 = 107;
        const SUBTRACT: i32 = 109;
        /// How far one press of an arrow turns a scene, in degrees, and how far it moves
        /// across a plan, in effective pixels.
        const STEP: f64 = 7.5;
        const ACROSS: f64 = 64.0;
        if self.state.borrow().still {
            return false;
        }
        let (from, unit, plan) = {
            let state = self.state.borrow();
            (state.rest, state.unit * state.fit, state.rise.is_some())
        };
        let crosses = self.crosses();
        let to = match key {
            // On a plan's ground, and where her hand moves across, an arrow takes her eye that
            // way across it; Ctrl with an arrow turns it, and nothing tips a plan.
            LEFT if crosses && !ctrl => moved_across(from, (ACROSS, 0.0), unit),
            RIGHT if crosses && !ctrl => moved_across(from, (-ACROSS, 0.0), unit),
            UP if crosses && !ctrl => moved_across(from, (0.0, ACROSS), unit),
            DOWN if crosses && !ctrl => moved_across(from, (0.0, -ACROSS), unit),
            UP | DOWN if plan => return false,
            LEFT => turned_by(from, -STEP, 0.0),
            RIGHT => turned_by(from, STEP, 0.0),
            UP => turned_by(from, 0.0, STEP),
            DOWN => turned_by(from, 0.0, -STEP),
            PLUS | ADD if ctrl => drawn_near(from, 2.0, None),
            MINUS | SUBTRACT if ctrl => drawn_near(from, -2.0, None),
            HOME => self.state.borrow().given,
            _ => return false,
        };
        self.state.borrow_mut().hers = true;
        let now = self.now();
        let to = self.kept(held(to));
        self.send(Glide {
            lasts: 0.18,
            ..Glide::brought(now, to)
        });
        true
    }
}

/// A flat thing of a scene: where it stands and how, which its element is drawn by.
#[derive(Clone)]
pub(crate) struct Stood {
    /// The scene's stage; with none, the thing is drawn once for the camera the drawing gave.
    pub(crate) stage: Option<Rc<Stage>>,
    pub(crate) place: (f64, f64, f64),
    pub(crate) stance: Stance,
    /// How wide and high it is as it says itself, in effective pixels.
    pub(crate) size: (f64, f64),
    /// Whether one that faces her is drawn as large as the scene is, and not at its own size:
    /// what stands for a solid, and is as large as the solid is seen.
    pub(crate) scaled: bool,
    /// How far above its page it stands.
    pub(crate) forward: i32,
    /// How it gives way where it would lie over another flat thing, where it says.
    pub(crate) gives: Option<crate::logic::marks::GivesWay>,
    /// What draws it where there is no stage.
    pub(crate) seen: Seen,
}

impl PartialEq for Stood {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.stage, &other.stage) {
            (Some(one), Some(other)) => Rc::ptr_eq(one, other),
            (None, None) => self.seen == other.seen,
            _ => false,
        };
        same && self.place == other.place
            && self.stance == other.stance
            && self.size == other.size
            && self.scaled == other.scaled
            && self.forward == other.forward
            && self.gives == other.gives
    }
}

/// A flat thing standing in a scene, taken from it when its setting goes.
pub(crate) struct Standing2 {
    stage: Option<(Rc<Stage>, u64)>,
}

impl Drop for Standing2 {
    fn drop(&mut self) {
        if let Some((stage, number)) = &self.stage {
            stage.leave(*number);
            // The thread's own record may be going with the thread.
            let _ = STANDING.try_with(|standing| {
                if let Ok(mut standing) = standing.try_borrow_mut() {
                    standing.retain(|_, (held, stood)| {
                        !(stood == number
                            && held.upgrade().is_some_and(|held| Rc::ptr_eq(&held, stage)))
                    });
                }
            });
        }
    }
}

impl Stood {
    fn still(&self, element: &b::UIElement) {
        let drawn = if matches!(self.stance, Stance::Facing) && !self.scaled {
            self.seen.pinned(self.place)
        } else {
            self.seen.matrix(self.place, self.stance)
        };
        let matrix = crate::logic::scene::about_middle(&drawn, AROUND / 2.0);
        if let Err(refused) = element.SetTransformMatrix(native(&matrix)) {
            crate::windows::told::refused("where a thing of a scene is drawn", &refused);
        }
    }
}

impl Setting for Stood {
    type Held = Standing2;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let Ok(element) = native_element.cast::<b::UIElement>() else {
            return Standing2 { stage: None };
        };
        let Some(stage) = &self.stage else {
            self.still(&element);
            return Standing2 { stage: None };
        };
        let stood = stage.stand(
            &element,
            self.place,
            self.stance,
            self.size,
            self.scaled,
            self.forward,
            self.gives,
        );
        match stood {
            Ok(number) => {
                STANDING.with_borrow_mut(|standing| {
                    standing.insert(identity(&element), (Rc::downgrade(stage), number));
                });
                stage.rank();
                Standing2 {
                    stage: Some((Rc::clone(stage), number)),
                }
            }
            Err(refused) => {
                crate::windows::told::refused("a thing stood in a scene", &refused);
                self.still(&element);
                Standing2 { stage: None }
            }
        }
    }

    fn change(&self, native_element: &IInspectable, held: Self::Held) -> Self::Held {
        match (&held.stage, &self.stage) {
            (Some((stage, number)), Some(asked))
                if Rc::ptr_eq(stage, asked)
                    && stage
                        .state
                        .borrow()
                        .flats
                        .get(number)
                        .is_some_and(|flat| flat.scaled == self.scaled) =>
            {
                stage.restand(
                    *number,
                    self.place,
                    self.stance,
                    self.size,
                    self.forward,
                    self.gives,
                );
                stage.rank();
                held
            }
            _ => {
                drop(held);
                self.apply(native_element)
            }
        }
    }
}

/// The solids of a scene, asked of the element Windows' scene renderer is hung on.
#[derive(Clone)]
pub(crate) struct Bodies {
    pub(crate) stage: Rc<Stage>,
    pub(crate) given: Rc<[Body]>,
    pub(crate) lamps: Rc<[Lamp]>,
    pub(crate) around: Around,
}

impl PartialEq for Bodies {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.stage, &other.stage)
            && self.around == other.around
            && self.lamps == other.lamps
            && self.given.len() == other.given.len()
            && self
                .given
                .iter()
                .zip(other.given.iter())
                .all(|(one, other)| {
                    one.key == other.key
                        && one.thing == other.thing
                        && one.look == other.look
                        && one.lift == other.lift
                        && match (&one.press, &other.press) {
                            (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                            (None, None) => true,
                            _ => false,
                        }
                })
    }
}

/// A scene's solids while their element stands: taken down with it.
pub(crate) struct Raised(Rc<Stage>);

impl Drop for Raised {
    fn drop(&mut self) {
        // Every node is taken out of what holds it before any is let go: see `take_out`.
        let (solids, settling) = {
            let mut state = self.0.state.borrow_mut();
            state.host = None;
            (state.solids.take(), state.settling.take())
        };
        if let Some((timer, _)) = settling {
            let _ = timer.Stop();
        }
        if let Some(mut solids) = solids {
            solids.take_down();
        }
    }
}

impl Setting for Bodies {
    type Held = Option<Raised>;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let host = native_element.cast::<b::UIElement>().ok()?;
        self.stage.state.borrow_mut().host = Some(host);
        self.stage.set_bodies(&self.given, &self.lamps, self.around);
        let raised = self.stage.state.borrow().solids.is_some();
        raised.then(|| Raised(Rc::clone(&self.stage)))
    }

    fn change(&self, native_element: &IInspectable, held: Self::Held) -> Self::Held {
        match held {
            Some(raised) if Rc::ptr_eq(&raised.0, &self.stage) => {
                self.stage.set_bodies(&self.given, &self.lamps, self.around);
                Some(raised)
            }
            other => {
                drop(other);
                self.apply(native_element)
            }
        }
    }
}

/// The things of a scene are one stop of the Tab key: the keyboard comes to the first of them,
/// the arrows go on from thing to thing, and Tab leaves the scene.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct OneStop;

impl Setting for OneStop {
    type Held = ();

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let set = native_element
            .cast::<b::UIElement>()
            .and_then(|things| things.SetTabFocusNavigation(b::KeyboardNavigationMode::Once));
        if let Err(refused) = set {
            crate::windows::told::refused("a scene's one stop of the Tab key", &refused);
        }
    }

    // It stands as it was set: nothing of it changes from one drawing to the next.
    fn change(&self, _native_element: &IInspectable, (): Self::Held) -> Self::Held {}
}

/// What a scene's ground is asked: the camera the program gives, what is told the camera she
/// makes, and whether she may turn it at all.
#[derive(Clone)]
pub(crate) struct Ground {
    pub(crate) stage: Rc<Stage>,
    pub(crate) camera: Camera,
    pub(crate) told: Option<Told>,
    pub(crate) still: bool,
    /// Whether her hand moves across it by a plain drag, though it is seen through a camera.
    pub(crate) crosses: bool,
    pub(crate) clear: (f64, f64, f64, f64),
    /// From where her eye sees the scene.
    pub(crate) eye: crate::logic::scene::Eye,
    /// How many equal parts of a turn the scene comes to rest on, where it says.
    pub(crate) rests: Option<u32>,
    /// The corners between which everything stands, where the scene fits its room.
    pub(crate) reach: Option<([f64; 3], [f64; 3])>,
    /// What is told the room the scene stands in and its measure there.
    pub(crate) viewed: Option<Viewed>,
    /// What is told that the camera has come to rest.
    pub(crate) arrived: Option<Arrived>,
    /// How long the scene takes to be brought to another camera, and how it goes, where the
    /// program says.
    pub(crate) brought: Option<super::moving::Travel>,
    /// What the scene is called.
    pub(crate) name: Option<Rc<str>>,
    /// What the camera holds in sight, where the scene says.
    pub(crate) frames: Option<crate::logic::scene::Framed>,
    /// How far up the glass each unit of height is drawn, where the scene is seen as a plan.
    pub(crate) rise: Option<f64>,
    /// What a rectangle she pulls out on the ground says and sends, where the scene takes one.
    pub(crate) span: Option<Spans>,
}

impl PartialEq for Ground {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.stage, &other.stage)
            && self.camera == other.camera
            && self.still == other.still
            && self.crosses == other.crosses
            && self.clear == other.clear
            && self.eye == other.eye
            && self.rests == other.rests
            && self.reach == other.reach
            && self.brought == other.brought
            && self.frames == other.frames
            && self.rise == other.rise
            && match (&self.span, &other.span) {
                (Some(one), Some(other)) => {
                    Rc::ptr_eq(&one.says, &other.says) && Rc::ptr_eq(&one.took, &other.took)
                }
                (None, None) => true,
                _ => false,
            }
            && self.name == other.name
            && match (&self.viewed, &other.viewed) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
            && match (&self.told, &other.told) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
            && match (&self.arrived, &other.arrived) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
    }
}

/// What a ground keeps while it hears her hand.
pub(crate) struct Heard {
    stage: Rc<Stage>,
    _heard: Vec<windows_core::EventRevoker>,
}

impl Drop for Heard {
    fn drop(&mut self) {
        let mut state = self.stage.state.borrow_mut();
        state.ground = None;
        state.hand = None;
        if let Some((timer, _)) = state.timer.take() {
            let _ = timer.Stop();
        }
    }
}

type Hears = Ui<(b::UIElement, Weak<Stage>)>;

/// Has `does` done with `stage` unless another handler of the stage is at work: what a handler
/// asks of Windows may have Windows call another.
fn alone(stage: &Rc<Stage>, does: impl FnOnce(&Rc<Stage>)) {
    if stage.busy.replace(true) {
        return;
    }
    does(stage);
    stage.busy.set(false);
}

#[allow(
    clippy::too_many_lines,
    reason = "one handler for each thing her hand does on a scene's ground, each a few lines"
)]
fn hear(ground: &b::UIElement, stage: &Rc<Stage>) -> Result<Vec<windows_core::EventRevoker>> {
    let held = || -> Hears { Ui::new((ground.clone(), Rc::downgrade(stage))) };
    let at = |ground: &b::UIElement, args: &b::PointerRoutedEventArgs| {
        let point = args.GetCurrentPoint(ground).ok()?;
        let position = point.Position().ok()?;
        let pointer = args.Pointer().ok()?.PointerId().ok()?;
        Some((
            pointer,
            (f64::from(position.X), f64::from(position.Y)),
            point,
        ))
    };
    let down = held();
    let pressed = ground.PointerPressed(move |_, args| {
        let (Some((ground, stage)), Some(args)) = (down.get(), args.as_ref()) else {
            return;
        };
        let (Some(stage), Some((pointer, from, point))) = (stage.upgrade(), at(ground, args))
        else {
            return;
        };
        let right = point
            .Properties()
            .and_then(|properties| properties.IsRightButtonPressed())
            .unwrap_or(false);
        let shift = args
            .KeyModifiers()
            .is_ok_and(|held| held.0 & b::VirtualKeyModifiers::Shift.0 != 0);
        let captured = args
            .Pointer()
            .and_then(|pointer| ground.CapturePointer(&pointer))
            .unwrap_or(false);
        if captured {
            alone(&stage, |stage| {
                stage.pressed(pointer, from, right || shift);
            });
            // The keyboard comes to what she took hold of, so that the arrows go on from it.
            let _ = ground.Focus(b::FocusState::Pointer);
            let _ = args.SetHandled(true);
        }
    })?;
    let moving = held();
    let moved = ground.PointerMoved(move |_, args| {
        let (Some((ground, stage)), Some(args)) = (moving.get(), args.as_ref()) else {
            return;
        };
        let (Some(stage), Some((pointer, now, _))) = (stage.upgrade(), at(ground, args)) else {
            return;
        };
        alone(&stage, |stage| stage.moved(pointer, now));
    })?;
    let up = held();
    let released = ground.PointerReleased(move |_, args| {
        let (Some((ground, stage)), Some(args)) = (up.get(), args.as_ref()) else {
            return;
        };
        let (Some(stage), Some((pointer, now, _))) = (stage.upgrade(), at(ground, args)) else {
            return;
        };
        let in_window = args
            .GetCurrentPoint(None::<&b::UIElement>)
            .and_then(|point| point.Position())
            .ok()
            .map(|at| (f64::from(at.X), f64::from(at.Y)));
        // What her letting go means is read before the pointer is let go, since letting it go
        // tells the ground that it lost the pointer.
        alone(&stage, |stage| stage.released(pointer, now, in_window));
        if let Ok(pointer) = args.Pointer() {
            let _ = ground.ReleasePointerCapture(&pointer);
        }
    })?;
    let lost = held();
    let let_go = ground.PointerCaptureLost(move |_, _| {
        if let Some(stage) = lost.get().and_then(|(_, stage)| stage.upgrade()) {
            alone(&stage, |stage| {
                let hand = stage.state.borrow_mut().hand.take();
                match hand {
                    Some(Hand::Turning { .. }) => stage.rested(),
                    // A rectangle whose pointer was taken away is no rectangle.
                    Some(Hand::Pulling { .. }) => stage.pulled_away(),
                    // A press whose pointer was taken away is no press.
                    Some(Hand::Down { .. }) => stage.press_shown(false),
                    None => {}
                }
            });
        }
    })?;
    let left = held();
    let exited = ground.PointerExited(move |_, _| {
        if let Some(stage) = left.get().and_then(|(_, stage)| stage.upgrade()) {
            alone(&stage, |stage| {
                // While her hand holds the scene the pointer is the scene's wherever it is.
                if stage.state.borrow().hand.is_none() {
                    stage.point_at(None);
                    stage.rest_on(None);
                }
            });
        }
    })?;
    let turned = held();
    let wheel = ground.PointerWheelChanged(move |_, args| {
        let (Some((ground, stage)), Some(args)) = (turned.get(), args.as_ref()) else {
            return;
        };
        let (Some(stage), Some((_, now, point))) = (stage.upgrade(), at(ground, args)) else {
            return;
        };
        let Ok(properties) = point.Properties() else {
            return;
        };
        if properties.IsHorizontalMouseWheel().unwrap_or(false) {
            return;
        }
        let notches = f64::from(properties.MouseWheelDelta().unwrap_or(0)) / 120.0;
        if notches != 0.0 && !stage.state.borrow().still {
            alone(&stage, |stage| stage.wheel(now, notches));
            let _ = args.SetHandled(true);
        }
    })?;
    let keyed = held();
    let key = ground.KeyDown(move |_, key| {
        let (Some((_, stage)), Some(key)) = (keyed.get(), key.as_ref()) else {
            return;
        };
        let (Some(stage), Ok(struck)) = (stage.upgrade(), key.Key()) else {
            return;
        };
        let ctrl = b::InputKeyboardSource::GetKeyStateForCurrentThread(b::VirtualKey(17))
            .is_ok_and(|state| state.0 & b::CoreVirtualKeyStates::Down.0 != 0);
        // On a thing of the scene the arrows go from thing to thing, the way they point on
        // the glass, and Ctrl with an arrow turns the scene; on its ground the arrows turn it.
        let on = key
            .cast::<b::RoutedEventArgs>()
            .and_then(|args| args.OriginalSource())
            .ok()
            .and_then(|source| stage.holds(&source));
        let way = match struck.0 {
            37 => Some(crate::logic::scene::Way::Left),
            38 => Some(crate::logic::scene::Way::Up),
            39 => Some(crate::logic::scene::Way::Right),
            40 => Some(crate::logic::scene::Way::Down),
            _ => None,
        };
        let mut taken = false;
        match (on, way) {
            (Some(from), Some(way)) if !ctrl => {
                // An arrow on a thing is the scene's whether or not anything lies that way:
                // it never turns the scene under her.
                alone(&stage, |stage| {
                    stage.step(from, way);
                });
                taken = true;
            }
            _ => alone(&stage, |stage| taken = stage.key(struck.0, ctrl)),
        }
        if taken {
            let _ = key.SetHandled(true);
        }
    })?;
    let came = held();
    let focused = ground.GotFocus(move |_, args| {
        let (Some((ground, stage)), Some(args)) = (came.get(), args.as_ref()) else {
            return;
        };
        let on_ground = args
            .OriginalSource()
            .is_ok_and(|source| identity(&source) == identity(ground));
        if let (true, Some(stage)) = (on_ground, stage.upgrade()) {
            stage.arrived();
        }
    })?;
    let sized = cut_at_its_edge(ground, stage)?;
    Ok(vec![
        pressed, moved, released, let_go, exited, wheel, key, focused, sized,
    ])
}

/// Has what is drawn past the ground's own edge cut there, whatever size the ground is given,
/// and the stage told that size.
fn cut_at_its_edge(ground: &b::UIElement, stage: &Rc<Stage>) -> Result<windows_core::EventRevoker> {
    let told = Ui::new(Rc::downgrade(stage));
    ground
        .cast::<b::FrameworkElement>()?
        .SizeChanged(move |sender, changed| {
            let (Some(sender), Some(changed)) = (sender.as_ref(), changed.as_ref()) else {
                return;
            };
            let (Ok(ground), Ok(size)) = (sender.cast::<b::UIElement>(), changed.NewSize()) else {
                return;
            };
            let _ = b::RectangleGeometry::new().and_then(|clip| {
                clip.SetRect(b::Rect {
                    X: 0.0,
                    Y: 0.0,
                    Width: size.Width,
                    Height: size.Height,
                })?;
                ground.SetClip(&clip)
            });
            if let Some(stage) = told.get().and_then(Weak::upgrade) {
                alone(&stage, |stage| {
                    stage.sized(f64::from(size.Width), f64::from(size.Height));
                });
            }
        })
}

impl Setting for Ground {
    type Held = Option<Heard>;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let ground = native_element.cast::<b::UIElement>().ok()?;
        {
            let mut state = self.stage.state.borrow_mut();
            state.ground = Some(ground.clone());
            state.name.clone_from(&self.name);
        }
        self.stage.asked(self);
        let readied = (|| -> Result<Vec<windows_core::EventRevoker>> {
            // A ground with nothing drawn on it takes no pointer.
            let clear = b::SolidColorBrush::new()?;
            clear.SetColor(b::Color {
                A: 0,
                R: 0,
                G: 0,
                B: 0,
            })?;
            native_element.cast::<b::Panel>()?.SetBackground(&clear)?;
            ground.SetIsTabStop(!self.still)?;
            ground.SetUseSystemFocusVisuals(true)?;
            hear(&ground, &self.stage)
        })();
        let heard = match readied {
            Ok(heard) => heard,
            Err(refused) => {
                crate::windows::told::refused("a scene's hearing of her hand", &refused);
                Vec::new()
            }
        };
        Some(Heard {
            stage: Rc::clone(&self.stage),
            _heard: heard,
        })
    }

    // The ground goes on hearing her: only what the program asks is given anew.
    fn change(&self, native_element: &IInspectable, held: Self::Held) -> Self::Held {
        match held {
            Some(heard) if Rc::ptr_eq(&heard.stage, &self.stage) => {
                self.stage.state.borrow_mut().name.clone_from(&self.name);
                self.stage.asked(self);
                if let Ok(ground) = native_element.cast::<b::UIElement>() {
                    let _ = ground.SetIsTabStop(!self.still);
                }
                Some(heard)
            }
            other => {
                drop(other);
                self.apply(native_element)
            }
        }
    }
}
