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
use windows_reactor::{Key, Setting};

use super::bindings as b;
use super::colour::light;
use crate::logic::scene::{
    FOCAL, Glide, Matrix, STEPS, Seen, dragged, drawn_near, held, moved_across,
};
use crate::logic::solid::{self, Mesh};
use crate::view::scene::Form;
use crate::view::{Angle, Camera, Stance};
use crate::windows::drawn::Ui;

/// The side of the square a flat thing of a scene stands in the middle of, which lets it be
/// turned and placed about its own centre before Windows has measured it.
pub(crate) const AROUND: f64 = 4096.0;

/// How long a thing of a scene takes to come to a place, a size or a colour a drawing gives it.
const TRAVELS: i64 = 2_800_000;

/// How far a pointer moves, in effective pixels, before it is taken to drag and not to press.
const SLACK: f64 = 4.0;

/// How much lighter the face of a rough metal that looks up is drawn than its colour says,
/// measured on Windows' scene renderer: a solid's colour is divided by it, so that the face
/// that looks up is the colour the program gave.
const UP_TAKES: f64 = 1.7;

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

/// What takes the camera she has made of a scene.
pub(crate) type Told = Rc<dyn Fn(Camera)>;

/// How one solid is drawn, in the scene's units, its colour resolved for how Windows draws
/// now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) form: Form,
    /// Where its centre stands: to her right, up, and towards her.
    pub(crate) place: (f64, f64, f64),
    /// How far it is turned about its own upright axis, in radians.
    pub(crate) turn: f64,
    /// Its colour as a screen holds it, and how solid it is.
    pub(crate) colour: [f64; 4],
    pub(crate) polish: f64,
    pub(crate) casts: bool,
}

/// One solid as a drawing gives it.
#[derive(Clone)]
pub(crate) struct Body {
    pub(crate) key: Key,
    pub(crate) look: Look,
    /// What her press on it does.
    pub(crate) press: Option<Rc<dyn Fn()>>,
}

/// The meshes a scene has made, each once.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum Shape {
    Block,
    Cylinder,
    Ball,
    Cone,
    /// By how many thousandths of its radius it is hollow.
    Ring(u16),
    /// By the bits of its outline's numbers.
    Prism(Vec<(u64, u64)>),
    /// A shade, by the bits of its outline's numbers and of how soft its rim is.
    Shade(Vec<(u64, u64)>, u64),
}

/// How round a round solid is drawn: how many flat parts its wall is made of.
const ROUND: u32 = 40;

impl Shape {
    fn of(form: &Form) -> Self {
        match form {
            Form::Block(..) => Self::Block,
            Form::Cylinder(..) => Self::Cylinder,
            Form::Ball(_) => Self::Ball,
            Form::Cone(..) => Self::Cone,
            Form::Ring(outer, inner, _) => {
                let share = if *outer > 0.0 { inner / outer } else { 0.0 };
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "held between nought and a thousand"
                )]
                Self::Ring((share.clamp(0.0, 0.999) * 1000.0) as u16)
            }
            Form::Prism(outline, _) => Self::Prism(bits(outline)),
        }
    }

    fn mesh(&self, outline: &[(f64, f64)], soft: f64) -> Mesh {
        match self {
            Self::Block => solid::block(),
            Self::Cylinder => solid::cylinder(ROUND),
            Self::Ball => solid::ball(ROUND),
            Self::Cone => solid::cone(ROUND),
            Self::Ring(share) => solid::ring(f64::from(*share) / 1000.0, ROUND),
            Self::Prism(_) => solid::prism(outline),
            Self::Shade(..) => solid::shade(outline, soft),
        }
    }
}

fn bits(outline: &[(f64, f64)]) -> Vec<(u64, u64)> {
    outline
        .iter()
        .map(|(x, z)| (x.to_bits(), z.to_bits()))
        .collect()
}

/// The numbers of `mesh` as Windows' scene renderer takes them.
#[allow(
    unsafe_code,
    reason = "a buffer of Windows' is filled through the pointer it gives, within the length it gives"
)]
fn buffer(bytes: &[u8]) -> Result<b::MemoryBuffer> {
    let held = b::MemoryBuffer::Create(u32::try_from(bytes.len()).unwrap_or(u32::MAX))?;
    let access: b::IMemoryBufferByteAccess = held.CreateReference()?.cast()?;
    let (mut at, mut room) = (std::ptr::null_mut(), 0);
    // SAFETY: `GetBuffer` gives the buffer's start and its length, which stand while `held`
    // does; no more than that length is written, from a slice that does not overlap it.
    unsafe {
        access.GetBuffer(&raw mut at, &raw mut room).ok()?;
        if !at.is_null() {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len().min(room as usize));
        }
    }
    Ok(held)
}

fn floats(of: &[[f64; 3]]) -> Vec<u8> {
    of.iter()
        .flat_map(|point| point.iter().flat_map(|part| float(*part).to_le_bytes()))
        .collect()
}

fn scene_mesh(compositor: &b::Compositor, mesh: &Mesh) -> Result<b::SceneMesh> {
    let made = b::SceneMesh::Create(compositor)?;
    made.SetPrimitiveTopology(b::DirectXPrimitiveTopology::TriangleList)?;
    made.FillMeshAttribute(
        b::SceneAttributeSemantic::Vertex,
        b::DirectXPixelFormat::R32G32B32Float,
        &buffer(&floats(&mesh.points))?,
    )?;
    made.FillMeshAttribute(
        b::SceneAttributeSemantic::Normal,
        b::DirectXPixelFormat::R32G32B32Float,
        &buffer(&floats(&mesh.normals))?,
    )?;
    if !mesh.tints.is_empty() {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "each part is held between nought and one before it is made a byte"
        )]
        let packed: Vec<u8> = mesh
            .tints
            .iter()
            .flat_map(|tint| tint.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8))
            .collect();
        made.FillMeshAttribute(
            b::SceneAttributeSemantic::Color,
            b::DirectXPixelFormat::R32UInt,
            &buffer(&packed)?,
        )?;
    }
    if u16::try_from(mesh.points.len()).is_ok() {
        let order: Vec<u8> = mesh
            .order
            .iter()
            .flat_map(|corner| u16::try_from(*corner).unwrap_or(0).to_le_bytes())
            .collect();
        made.FillMeshAttribute(
            b::SceneAttributeSemantic::Index,
            b::DirectXPixelFormat::R16UInt,
            &buffer(&order)?,
        )?;
    } else {
        let order: Vec<u8> = mesh
            .order
            .iter()
            .flat_map(|corner| corner.to_le_bytes())
            .collect();
        made.FillMeshAttribute(
            b::SceneAttributeSemantic::Index,
            b::DirectXPixelFormat::R32UInt,
            &buffer(&order)?,
        )?;
    }
    Ok(made)
}

/// The outline of a shade about its own middle, how soft its rim is, and how dark it is at its
/// darkest.
type Cast = (Vec<(f64, f64)>, f64, f64);

/// One solid as it stands in the scene.
struct Standing {
    body: Body,
    node: b::SceneNode,
    material: b::SceneMetallicRoughnessMaterial,
    shade: Option<(b::SceneNode, b::SceneMetallicRoughnessMaterial)>,
}

/// What Windows' scene renderer holds of a scene.
struct Solids {
    /// Kept so that the scene stands while the stage does.
    _visual: b::SceneVisual,
    bodies: b::SceneNode,
    shades: b::SceneNode,
    meshes: HashMap<Shape, b::SceneMesh>,
    standing: Vec<Standing>,
    /// The solid her pointer stands on, where it takes a press.
    under: Option<Key>,
}

/// One flat thing as it stands in the scene.
struct Flat {
    element: b::UIElement,
    /// Where it stands, which its matrix follows.
    spot: b::CompositionPropertySet,
    place: (f64, f64, f64),
    stance: Stance,
    size: (f64, f64),
    rank: i32,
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
    /// The room at the scene's sides that other things stand over: left, top, right, bottom.
    clear: (f64, f64, f64, f64),
    solids: Option<Solids>,
    flats: HashMap<u64, Flat>,
    next: u64,
    hand: Option<Hand>,
    ground: Option<b::UIElement>,
    timer: Option<(b::DispatcherQueueTimer, windows_core::EventRevoker)>,
    /// Whether she has moved the camera since the program was last told of it.
    hers: bool,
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
fn written(value: f64) -> String {
    format!("{value:.9}")
}

impl Stage {
    /// A stage seen from `camera`, `unit` effective pixels to the unit; nothing where Windows
    /// gives no compositor.
    pub(crate) fn new(camera: Camera, unit: f64) -> Option<Rc<Self>> {
        match Self::made(camera, unit) {
            Ok(stage) => Some(stage),
            Err(refused) => {
                crate::windows::told::refused("a scene's camera", &refused);
                None
            }
        }
    }

    fn made(camera: Camera, unit: f64) -> Result<Rc<Self>> {
        let compositor = b::CompositionTarget::GetCompositorForCurrentThread()?;
        let set = compositor.CreatePropertySet()?;
        let camera = held(camera);
        let seen = Seen::new(camera, unit);
        let (turn, tilt, zoom, at) = seen.drawn_by();
        set.InsertScalar(&text("turn"), float(turn))?;
        set.InsertScalar(&text("tilt"), float(tilt))?;
        set.InsertScalar(&text("zoom"), float(zoom))?;
        set.InsertVector3(&text("at"), vector(at))?;
        for name in ["view", "face", "stand"] {
            set.InsertMatrix4x4(&text(name), native(&IDENTITY))?;
        }
        let half = AROUND / 2.0;
        let narrows = -1.0 / seen.eye();
        // The scene turned about its upright axis, tipped towards her, drawn as large as her
        // eye is near, narrowed as it recedes, and brought to the middle of the square each
        // flat thing stands in: `logic::scene::Seen::matrix` and `about_middle`, as the
        // compositor reckons them.
        let view = format!(
            "Matrix4x4(Cos(c.turn),0,Sin(c.turn),0, 0,1,0,0, -Sin(c.turn),0,Cos(c.turn),0, 0,0,0,1) \
             * Matrix4x4(1,0,0,0, 0,Cos(c.tilt),-Sin(c.tilt),0, 0,Sin(c.tilt),Cos(c.tilt),0, 0,0,0,1) \
             * Matrix4x4(c.zoom,0,0,0, 0,c.zoom,0,0, 0,0,c.zoom,0, 0,0,0,1) \
             * Matrix4x4(1,0,0,0, 0,1,0,0, {lean},{lean},1,{narrows}, {half},{half},0,1)",
            lean = written(narrows * half),
            narrows = written(narrows),
            half = written(half),
        );
        // What turns a thing back by what the camera turns the scene, so that it faces her.
        let face = "Matrix4x4(1,0,0,0, 0,Cos(c.tilt),Sin(c.tilt),0, 0,-Sin(c.tilt),Cos(c.tilt),0, 0,0,0,1) \
                    * Matrix4x4(Cos(c.turn),0,-Sin(c.turn),0, 0,1,0,0, Sin(c.turn),0,Cos(c.turn),0, 0,0,0,1)";
        let stand = "Matrix4x4(Cos(c.turn),0,-Sin(c.turn),0, 0,1,0,0, Sin(c.turn),0,Cos(c.turn),0, 0,0,0,1)";
        let object: b::CompositionObject = set.cast()?;
        for (name, expression) in [("view", view.as_str()), ("face", face), ("stand", stand)] {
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
                clear: (0.0, 0.0, 0.0, 0.0),
                solids: None,
                flats: HashMap::new(),
                next: 0,
                hand: None,
                ground: None,
                timer: None,
                hers: false,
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
        Seen::new(self.now(), self.state.borrow().unit)
    }

    /// Writes `camera` to the compositor as where the camera stands, in place of any way it
    /// was on.
    fn stand_at(&self, camera: Camera) {
        let camera = held(camera);
        let unit = {
            let mut state = self.state.borrow_mut();
            state.rest = camera;
            state.glide = None;
            state.unit
        };
        let (turn, tilt, zoom, at) = Seen::new(camera, unit).drawn_by();
        let written = (|| -> Result<()> {
            let object: b::CompositionObject = self.camera.cast()?;
            for name in ["turn", "tilt", "zoom", "at"] {
                object.StopAnimation(&text(name))?;
            }
            self.camera.InsertScalar(&text("turn"), float(turn))?;
            self.camera.InsertScalar(&text("tilt"), float(tilt))?;
            self.camera.InsertScalar(&text("zoom"), float(zoom))?;
            self.camera.InsertVector3(&text("at"), vector(at))
        })();
        if let Err(refused) = written {
            crate::windows::told::refused("a scene's camera", &refused);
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
        let unit = self.state.borrow().unit;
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
            ];
            let place = self.compositor.CreateVector3KeyFrameAnimation()?;
            for step in 0..=STEPS {
                let progress = f32::from(step) / f32::from(STEPS);
                let (turn, tilt, zoom, at) =
                    Seen::new(glide.between(glide.share(step)), unit).drawn_by();
                for (frames, value) in scalars.iter().zip([turn, tilt, zoom]) {
                    frames.InsertKeyFrameWithEasingFunction(progress, float(value), &easing)?;
                }
                place.InsertKeyFrameWithEasingFunction(progress, vector(at), &easing)?;
            }
            for (frames, name) in scalars.iter().zip(["turn", "tilt", "zoom"]) {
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
        let tell = {
            let mut state = self.state.borrow_mut();
            let told = state.told.clone().filter(|_| state.hers);
            state.hers = false;
            told.map(|told| (told, state.rest))
        };
        if let Some((told, camera)) = tell {
            told(camera);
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
    pub(crate) fn asked(
        self: &Rc<Self>,
        camera: Camera,
        told: Option<Told>,
        still: bool,
        clear: (f64, f64, f64, f64),
    ) {
        let camera = held(camera);
        let bring = {
            let mut state = self.state.borrow_mut();
            state.told = told;
            state.still = still;
            state.clear = clear;
            let changed = state.given != camera;
            state.given = camera;
            changed
        };
        // Another camera than the drawing before gave: the scene is brought there.
        if bring {
            let from = self.now();
            self.state.borrow_mut().hers = false;
            self.send(Glide::brought(from, camera));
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

    /// Has `element` drawn by the camera at `place` in `stance`.
    fn follow(
        &self,
        element: &b::UIElement,
        spot: &b::CompositionPropertySet,
        stance: Stance,
    ) -> Result<()> {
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

    /// Stands a flat thing in the scene: `element` is drawn at `place` in `stance` from now
    /// on, and is told by the number given back.
    fn stand(
        &self,
        element: &b::UIElement,
        place: (f64, f64, f64),
        stance: Stance,
        size: (f64, f64),
    ) -> Result<u64> {
        let spot = self.compositor.CreatePropertySet()?;
        let unit = self.state.borrow().unit;
        spot.InsertVector3(
            &text("p"),
            vector(Seen::new(Camera::FIRST, unit).pixels(place)),
        )?;
        self.follow(element, &spot, stance)?;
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
                rank: i32::MIN,
            },
        );
        Ok(number)
    }

    /// A flat thing given another place, stance or size at a drawing.
    fn restand(&self, number: u64, place: (f64, f64, f64), stance: Stance, size: (f64, f64)) {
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
            (unit, moved, turned)
        };
        let state = self.state.borrow();
        let Some(flat) = state.flats.get(&number) else {
            return;
        };
        let written = (|| -> Result<()> {
            if turned {
                self.follow(&flat.element, &flat.spot, stance)?;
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

    /// The way a thing of a scene comes to `to`: gently away, gently to rest.
    fn travel(&self, to: b::Vector3) -> Result<b::Vector3KeyFrameAnimation> {
        let ease = self.compositor.CreateCubicBezierEasingFunction(
            b::Vector2 { X: 0.2, Y: 0.0 },
            b::Vector2 { X: 0.0, Y: 1.0 },
        )?;
        let travel = self.compositor.CreateVector3KeyFrameAnimation()?;
        travel.InsertKeyFrameWithEasingFunction(
            1.0,
            to,
            &ease.cast::<b::CompositionEasingFunction>()?,
        )?;
        travel
            .cast::<b::KeyFrameAnimation>()?
            .SetDuration(b::TimeSpan { Duration: TRAVELS })?;
        Ok(travel)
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
        let mut order: Vec<(u64, f64)> = state
            .flats
            .iter()
            .map(|(number, flat)| (*number, seen.farthest(flat.place, flat.stance, flat.size)))
            .collect();
        order.sort_by(|one, other| one.1.total_cmp(&other.1).then(one.0.cmp(&other.0)));
        for (rank, (number, _)) in order.into_iter().enumerate() {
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

    /// Hangs Windows' scene renderer on `host`, with nothing standing in it yet.
    fn raise(&self, host: &b::UIElement) -> Result<Solids> {
        let c = &self.compositor;
        let visual = b::SceneVisual::Create(c)?;
        let as_visual: b::Visual = visual.cast()?;
        as_visual.SetSize(b::Vector2 { X: 1.0, Y: 1.0 })?;
        as_visual.SetRelativeOffsetAdjustment(b::Vector3 {
            X: 0.5,
            Y: 0.5,
            Z: 0.0,
        })?;
        let unit = self.state.borrow().unit;
        let mut narrowing = IDENTITY;
        narrowing[2][3] = -1.0 / (FOCAL * unit);
        as_visual.SetTransformMatrix(native(&narrowing))?;
        // Tipped and sized, then turned, then moved from what the camera looks at: each a node
        // of its own, drawn by the camera's values.
        let follows = |transform: &b::SceneModelTransform, what: &str, expression: &str| {
            let follows = c.CreateExpressionAnimationWithExpression(&text(expression))?;
            follows
                .cast::<b::CompositionAnimation>()?
                .SetReferenceParameter(&text("c"), &self.camera)?;
            transform
                .cast::<b::CompositionObject>()?
                .StartAnimation(&text(what), &follows)
        };
        let tipped = b::SceneNode::Create(c)?;
        let transform = tipped.Transform()?;
        transform.SetRotationAxis(b::Vector3 {
            X: 1.0,
            Y: 0.0,
            Z: 0.0,
        })?;
        follows(&transform, "RotationAngle", "c.tilt")?;
        follows(&transform, "Scale", "Vector3(c.zoom, c.zoom, c.zoom)")?;
        let turned = b::SceneNode::Create(c)?;
        let transform = turned.Transform()?;
        transform.SetRotationAxis(b::Vector3 {
            X: 0.0,
            Y: 1.0,
            Z: 0.0,
        })?;
        follows(&transform, "RotationAngle", "-c.turn")?;
        let moved = b::SceneNode::Create(c)?;
        follows(
            &moved.Transform()?,
            "Translation",
            "Vector3(-c.at.X, c.at.Y, -c.at.Z)",
        )?;
        let (shades, bodies) = (b::SceneNode::Create(c)?, b::SceneNode::Create(c)?);
        visual.SetRoot(&tipped)?;
        tipped.Children()?.Append(&turned)?;
        turned.Children()?.Append(&moved)?;
        // Shades first: what is seen through is drawn over what stands behind it.
        moved.Children()?.Append(&bodies)?;
        moved.Children()?.Append(&shades)?;
        b::ElementCompositionPreview::SetElementChildVisual(host, &as_visual)?;
        Ok(Solids {
            _visual: visual,
            bodies,
            shades,
            meshes: HashMap::new(),
            standing: Vec::new(),
            under: None,
        })
    }

    fn mesh(
        &self,
        meshes: &mut HashMap<Shape, b::SceneMesh>,
        shape: Shape,
        outline: &[(f64, f64)],
        soft: f64,
    ) -> Result<b::SceneMesh> {
        if let Some(mesh) = meshes.get(&shape) {
            return Ok(mesh.clone());
        }
        let made = scene_mesh(&self.compositor, &shape.mesh(outline, soft))?;
        meshes.insert(shape, made.clone());
        Ok(made)
    }

    /// How a body's mesh, made at a size of one, is scaled to the body's own.
    fn scale(form: &Form, unit: f64) -> (f64, f64, f64) {
        let (wide, high, deep) = form.room();
        match form {
            Form::Block(..) => (wide * unit, high * unit, deep * unit),
            Form::Cylinder(..) | Form::Cone(..) | Form::Ring(..) | Form::Ball(_) => (
                wide / 2.0 * unit,
                if matches!(form, Form::Ball(_)) {
                    high / 2.0
                } else {
                    high
                } * unit,
                deep / 2.0 * unit,
            ),
            Form::Prism(..) => (unit, high * unit, unit),
        }
    }

    /// The colour a material is given so that the face that looks up is drawn in `colour`.
    fn base(colour: [f64; 4], lighter: f64) -> b::Vector4 {
        let part = |part: f64| float((light(part) * lighter / UP_TAKES).clamp(0.0, 1.0));
        b::Vector4 {
            X: part(colour[0]),
            Y: part(colour[1]),
            Z: part(colour[2]),
            W: float(colour[3].clamp(0.0, 1.0)),
        }
    }

    fn material(&self, body: &Body) -> Result<b::SceneMetallicRoughnessMaterial> {
        let material = b::SceneMetallicRoughnessMaterial::Create(&self.compositor)?;
        Self::paint(&material, body, 1.0)?;
        Ok(material)
    }

    fn paint(
        material: &b::SceneMetallicRoughnessMaterial,
        body: &Body,
        lighter: f64,
    ) -> Result<()> {
        let polish = if body.look.polish.is_finite() {
            body.look.polish.clamp(0.0, 1.0)
        } else {
            0.0
        };
        material.SetBaseColorFactor(Self::base(body.look.colour, lighter))?;
        // A rough metal takes no gleam and is drawn in its own colour: see `UP_TAKES`.
        material.SetMetallicFactor(1.0)?;
        material.SetRoughnessFactor(float(1.0 - 0.85 * polish))?;
        let seen_through = body.look.colour[3] < 1.0;
        material
            .cast::<b::ScenePbrMaterial>()?
            .SetAlphaMode(if seen_through {
                b::SceneAlphaMode::Blend
            } else {
                b::SceneAlphaMode::Opaque
            })
    }

    /// The outline of what a body covers of the ground, about its own middle and in effective
    /// pixels, how soft the rim of its shade is, and how dark the shade is at its darkest.
    fn cast(body: &Body, unit: f64) -> Option<Cast> {
        if !body.look.casts {
            return None;
        }
        let (wide, high, deep) = body.look.form.room();
        // How far its foot stands above the ground.
        let rise = (body.look.place.1 - high / 2.0).max(0.0);
        let stands = high + rise;
        if stands < 0.01 || wide <= 0.0 || deep <= 0.0 {
            return None;
        }
        let soft = (0.08 + 0.2 * high.min(3.0) + 0.8 * rise).min(1.8) * unit;
        // Darkest where it stands on the ground, fainter the higher it hangs, and none for
        // what lies flush.
        let dark = 0.34 / (1.0 + 1.6 * rise) * (stands / 0.2).min(1.0);
        let outline: Vec<(f64, f64)> = match &body.look.form {
            Form::Block(..) => {
                let (x, z) = (wide / 2.0 * unit, deep / 2.0 * unit);
                vec![(-x, -z), (x, -z), (x, z), (-x, z)]
            }
            Form::Prism(outline, _) => {
                let bulges =
                    solid::filled(outline).len() + 2 == outline.len() && bulges_everywhere(outline);
                if bulges {
                    outline.iter().map(|(x, z)| (x * unit, z * unit)).collect()
                } else {
                    let (x, z) = (wide / 2.0 * unit, deep / 2.0 * unit);
                    vec![(-x, -z), (x, -z), (x, z), (-x, z)]
                }
            }
            Form::Cylinder(..) | Form::Ball(_) | Form::Cone(..) | Form::Ring(..) => {
                let radius = wide / 2.0 * unit;
                (0..28)
                    .map(|side| {
                        let turn = std::f64::consts::TAU * f64::from(side) / 28.0;
                        (radius * turn.cos(), radius * turn.sin())
                    })
                    .collect()
            }
        };
        Some((outline, soft, dark))
    }

    fn stand_body(&self, solids: &mut Solids, body: Body, unit: f64) -> Result<Standing> {
        let c = &self.compositor;
        let outline: Vec<(f64, f64)> = match &body.look.form {
            Form::Prism(outline, _) => outline.to_vec(),
            _ => Vec::new(),
        };
        let mesh = self.mesh(
            &mut solids.meshes,
            Shape::of(&body.look.form),
            &outline,
            0.0,
        )?;
        let material = self.material(&body)?;
        let drawn = b::SceneMeshRendererComponent::Create(c)?;
        drawn.SetMesh(&mesh)?;
        drawn.SetMaterial(&material)?;
        let node = b::SceneNode::Create(c)?;
        node.Components()?.Append(&drawn)?;
        let transform = node.Transform()?;
        transform.SetRotationAxis(b::Vector3 {
            X: 0.0,
            Y: 1.0,
            Z: 0.0,
        })?;
        transform.SetRotationAngle(float(body.look.turn))?;
        transform.SetTranslation(vector((
            body.look.place.0 * unit,
            body.look.place.1 * unit,
            body.look.place.2 * unit,
        )))?;
        transform.SetScale(vector(Self::scale(&body.look.form, unit)))?;
        solids.bodies.Children()?.Append(&node)?;
        let shade = self.shade(solids, &body, unit)?;
        Ok(Standing {
            body,
            node,
            material,
            shade,
        })
    }

    /// The shade `body` casts on the ground, standing beneath it.
    fn shade(
        &self,
        solids: &mut Solids,
        body: &Body,
        unit: f64,
    ) -> Result<Option<(b::SceneNode, b::SceneMetallicRoughnessMaterial)>> {
        let Some((outline, soft, dark)) = Self::cast(body, unit) else {
            return Ok(None);
        };
        let c = &self.compositor;
        let shape = Shape::Shade(bits(&outline), soft.to_bits());
        let mesh = self.mesh(&mut solids.meshes, shape, &outline, soft)?;
        let material = b::SceneMetallicRoughnessMaterial::Create(c)?;
        material.SetBaseColorFactor(b::Vector4 {
            X: 0.0,
            Y: 0.0,
            Z: 0.0,
            W: float(dark),
        })?;
        material.SetMetallicFactor(1.0)?;
        material.SetRoughnessFactor(1.0)?;
        material
            .cast::<b::ScenePbrMaterial>()?
            .SetAlphaMode(b::SceneAlphaMode::Blend)?;
        let drawn = b::SceneMeshRendererComponent::Create(c)?;
        drawn.SetMesh(&mesh)?;
        drawn.SetMaterial(&material)?;
        let node = b::SceneNode::Create(c)?;
        node.Components()?.Append(&drawn)?;
        let transform = node.Transform()?;
        transform.SetRotationAxis(b::Vector3 {
            X: 0.0,
            Y: 1.0,
            Z: 0.0,
        })?;
        transform.SetRotationAngle(float(body.look.turn))?;
        transform.SetTranslation(vector(Self::shade_at(body, unit)))?;
        solids.shades.Children()?.Append(&node)?;
        Ok(Some((node, material)))
    }

    /// Where a body's shade lies: beneath it, a little above the ground so that it lies over a
    /// floor that stands there, and a little away from the light the higher the body hangs.
    fn shade_at(body: &Body, unit: f64) -> (f64, f64, f64) {
        let (_, high, _) = body.look.form.room();
        let rise = (body.look.place.1 - high / 2.0).max(0.0);
        let away = 0.12 * rise * unit;
        (
            body.look.place.0 * unit + away,
            0.004 * unit,
            body.look.place.2 * unit + away,
        )
    }

    /// Takes a node out of what holds it: before it is let go, since a node let go while it
    /// still stands under another ends the program (`WindowsAppSDK`, issue 13440).
    fn take_out(from: &b::SceneNode, node: &b::SceneNode) {
        let taken = (|| -> Result<()> {
            let children = from.Children()?;
            let mut at = 0;
            if children.IndexOf(node, &mut at)? {
                children.RemoveAt(at)?;
            }
            Ok(())
        })();
        if let Err(refused) = taken {
            crate::windows::told::refused("a solid taken from a scene", &refused);
        }
    }

    /// The solids a drawing gives: those that stood and are given again are moved, sized and
    /// painted to what the drawing says, those not given are taken away, and new ones stand.
    fn set_bodies(&self, given: &[Body]) {
        let unit = self.state.borrow().unit;
        let mut state = self.state.borrow_mut();
        let Some(solids) = state.solids.as_mut() else {
            return;
        };
        let mut before: HashMap<Key, Standing> = std::mem::take(&mut solids.standing)
            .into_iter()
            .map(|standing| (standing.body.key.clone(), standing))
            .collect();
        let mut standing = Vec::with_capacity(given.len());
        for body in given {
            match before.remove(&body.key) {
                Some(mut stood) => {
                    if stood.body.look != body.look
                        && let Err(refused) = self.change_body(solids, &mut stood, body, unit)
                    {
                        crate::windows::told::refused("a solid of a scene", &refused);
                    }
                    stood.body.press.clone_from(&body.press);
                    standing.push(stood);
                }
                None => match self.stand_body(solids, body.clone(), unit) {
                    Ok(stood) => standing.push(stood),
                    Err(refused) => {
                        crate::windows::told::refused("a solid of a scene", &refused);
                    }
                },
            }
        }
        for (_, gone) in before {
            Self::take_out(&solids.bodies, &gone.node);
            if let Some((shade, _)) = &gone.shade {
                Self::take_out(&solids.shades, shade);
            }
        }
        solids.standing = standing;
    }

    #[allow(
        clippy::float_cmp,
        reason = "what a drawing gives is held against what the drawing before gave: the same number is the same"
    )]
    fn change_body(
        &self,
        solids: &mut Solids,
        stood: &mut Standing,
        body: &Body,
        unit: f64,
    ) -> Result<()> {
        let was = std::mem::replace(&mut stood.body, body.clone());
        let transform = stood.node.Transform()?;
        // Another form, or another outline of one, is another mesh: the solid is made again.
        if Shape::of(&was.look.form) != Shape::of(&body.look.form) {
            Self::take_out(&solids.bodies, &stood.node);
            if let Some((shade, _)) = &stood.shade {
                Self::take_out(&solids.shades, shade);
            }
            *stood = self.stand_body(solids, body.clone(), unit)?;
            return Ok(());
        }
        let place = vector((
            body.look.place.0 * unit,
            body.look.place.1 * unit,
            body.look.place.2 * unit,
        ));
        let scale = vector(Self::scale(&body.look.form, unit));
        let object: b::CompositionObject = transform.cast()?;
        if moves() {
            if was.look.place != body.look.place {
                object.StartAnimation(&text("Translation"), &self.travel(place)?)?;
            }
            if was.look.form != body.look.form {
                object.StartAnimation(&text("Scale"), &self.travel(scale)?)?;
            }
        } else {
            transform.SetTranslation(place)?;
            transform.SetScale(scale)?;
        }
        if (was.look.turn - body.look.turn).abs() > f64::EPSILON {
            transform.SetRotationAngle(float(body.look.turn))?;
        }
        if was.look.colour != body.look.colour
            || (was.look.polish - body.look.polish).abs() > f64::EPSILON
        {
            Self::paint(&stood.material, body, 1.0)?;
        }
        // Its shade is made for where it stands and how high: made again where either changed.
        let shaded =
            Self::cast(&was, unit) != Self::cast(body, unit) || was.look.turn != body.look.turn;
        if shaded {
            if let Some((shade, _)) = stood.shade.take() {
                Self::take_out(&solids.shades, &shade);
            }
            stood.shade = self.shade(solids, body, unit)?;
        } else if was.look.place != body.look.place
            && let Some((shade, _)) = &stood.shade
        {
            let to = vector(Self::shade_at(body, unit));
            let shade_transform = shade.Transform()?;
            if moves() {
                shade_transform
                    .cast::<b::CompositionObject>()?
                    .StartAnimation(&text("Translation"), &self.travel(to)?)?;
            } else {
                shade_transform.SetTranslation(to)?;
            }
        }
        Ok(())
    }

    /// The solid that takes a press which stands first on the line of sight through the point
    /// `at` effective pixels right of the scene's centre and down from it: its place among
    /// those that stand. A solid that takes none still hides what stands behind it.
    fn under(&self, at: (f64, f64)) -> Option<usize> {
        let ray = self.seen().ray(at);
        let state = self.state.borrow();
        let solids = state.solids.as_ref()?;
        let mut nearest: Option<(usize, f64)> = None;
        for (number, standing) in solids.standing.iter().enumerate() {
            let body = &standing.body;
            let place = [body.look.place.0, body.look.place.1, body.look.place.2];
            let (wide, high, deep) = body.look.form.room();
            let met = match &body.look.form {
                Form::Cylinder(..) => ray.meets_cylinder(place, wide / 2.0, high),
                Form::Ball(_) => ray.meets_ball(place, wide / 2.0),
                Form::Block(..) | Form::Cone(..) | Form::Ring(..) | Form::Prism(..) => {
                    ray.meets_block(place, [wide, high, deep], body.look.turn)
                }
            };
            if let Some(far) = met
                && nearest.is_none_or(|(_, held)| far < held)
            {
                nearest = Some((number, far));
            }
        }
        let (number, _) = nearest?;
        solids
            .standing
            .get(number)
            .is_some_and(|standing| standing.body.press.is_some())
            .then_some(number)
    }

    /// Marks the solid her pointer stands on, where it takes a press, and unmarks the one it
    /// stood on.
    fn point_at(&self, at: Option<(f64, f64)>) {
        let now = at.and_then(|at| self.under(at));
        let mut state = self.state.borrow_mut();
        let Some(solids) = state.solids.as_mut() else {
            return;
        };
        let key = now
            .and_then(|number| solids.standing.get(number))
            .map(|standing| standing.body.key.clone());
        if key == solids.under {
            return;
        }
        let was = std::mem::replace(&mut solids.under, key.clone());
        for standing in &solids.standing {
            let lighter = if Some(&standing.body.key) == key.as_ref() {
                1.18
            } else if Some(&standing.body.key) == was.as_ref() {
                1.0
            } else {
                continue;
            };
            if let Err(refused) = Self::paint(&standing.material, &standing.body, lighter) {
                crate::windows::told::refused("a solid under her pointer", &refused);
            }
        }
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

    fn pressed(self: &Rc<Self>, pointer: u32, at: (f64, f64), across: bool) -> bool {
        if self.state.borrow().still {
            // A scene she cannot turn still takes a press on a solid.
            self.state.borrow_mut().hand = Some(Hand::Down {
                pointer,
                from: at,
                across: false,
            });
            return true;
        }
        self.catch();
        self.state.borrow_mut().hand = Some(Hand::Down {
            pointer,
            from: at,
            across,
        });
        true
    }

    fn moved(self: &Rc<Self>, pointer: u32, at: (f64, f64)) {
        let hand = self.state.borrow().hand;
        let now = Instant::now();
        match hand {
            None => self.point_at(Some(self.centred(at))),
            Some(Hand::Down {
                pointer: held,
                from,
                across,
            }) if held == pointer => {
                let far = (at.0 - from.0).hypot(at.1 - from.1);
                let still = self.state.borrow().still;
                if far > SLACK && !still {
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
        let unit = self.state.borrow().unit;
        let camera = if across {
            moved_across(began, by, unit)
        } else {
            dragged(began, by)
        };
        self.state.borrow_mut().hers = true;
        self.stand_at(camera);
        self.rank();
    }

    fn released(self: &Rc<Self>, pointer: u32, at: (f64, f64)) {
        let hand = self.state.borrow_mut().hand.take();
        match hand {
            Some(Hand::Down { pointer: held, .. }) if held == pointer => {
                // It never moved far: a press on what stands there.
                let press = self.under(self.centred(at)).and_then(|number| {
                    let state = self.state.borrow();
                    state
                        .solids
                        .as_ref()
                        .and_then(|solids| solids.standing.get(number))
                        .and_then(|standing| standing.body.press.clone())
                });
                if let Some(press) = press {
                    press();
                }
            }
            Some(Hand::Turning {
                pointer: held,
                across,
                before,
                last,
                ..
            }) if held == pointer => {
                let over = last.1.duration_since(before.1).as_secs_f64();
                let idle = Instant::now().duration_since(last.1).as_millis();
                // A hand that rested before it let go leaves the scene where it stands.
                if across || over <= 0.0 || idle > 90 {
                    self.rested();
                    return;
                }
                let speed = (
                    -(last.0.0 - before.0.0) / over * crate::logic::scene::PER_PIXEL,
                    (last.0.1 - before.0.1) / over * crate::logic::scene::PER_PIXEL,
                );
                if speed.0.abs() < 20.0 && speed.1.abs() < 20.0 {
                    self.rested();
                } else {
                    let from = self.now();
                    self.send(Glide::coasting(from, speed));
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
        let unit = self.state.borrow().unit;
        // Towards what her pointer stands on, on the ground.
        let towards = Seen::new(from, unit)
            .ray(self.centred(at))
            .meets_ground(0.0);
        self.state.borrow_mut().hers = true;
        let to = drawn_near(from, notches, towards);
        self.send(Glide {
            lasts: 0.16,
            ..Glide::brought(from, to)
        });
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
        /// How far one press of an arrow turns a scene, in degrees.
        const STEP: f64 = 7.5;
        if self.state.borrow().still {
            return false;
        }
        let from = self.state.borrow().rest;
        let to = match key {
            LEFT => Camera {
                turn: Angle::degrees(from.turn.as_degrees() - STEP),
                ..from
            },
            RIGHT => Camera {
                turn: Angle::degrees(from.turn.as_degrees() + STEP),
                ..from
            },
            UP => Camera {
                tilt: Angle::degrees(from.tilt.as_degrees() + STEP),
                ..from
            },
            DOWN => Camera {
                tilt: Angle::degrees(from.tilt.as_degrees() - STEP),
                ..from
            },
            PLUS | ADD if ctrl => drawn_near(from, 2.0, None),
            MINUS | SUBTRACT if ctrl => drawn_near(from, -2.0, None),
            HOME => self.state.borrow().given,
            _ => return false,
        };
        self.state.borrow_mut().hers = true;
        let now = self.now();
        self.send(Glide {
            lasts: 0.18,
            ..Glide::brought(now, held(to))
        });
        true
    }
}

fn bulges_everywhere(outline: &[(f64, f64)]) -> bool {
    let many = outline.len();
    let mut sign = 0.0_f64;
    for at in 0..many {
        let (Some(a), Some(b), Some(c)) = (
            outline.get(at),
            outline.get((at + 1) % many),
            outline.get((at + 2) % many),
        ) else {
            return false;
        };
        let turn = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if turn.abs() < f64::EPSILON {
            continue;
        }
        if sign == 0.0 {
            sign = turn.signum();
        } else if (sign > 0.0) != (turn > 0.0) {
            return false;
        }
    }
    true
}

// ----- What a drawing asks of each element of a scene.

/// A flat thing of a scene: where it stands and how, which its element is drawn by.
#[derive(Clone)]
pub(crate) struct Stood {
    /// The scene's stage; with none, the thing is drawn once for the camera the drawing gave.
    pub(crate) stage: Option<Rc<Stage>>,
    pub(crate) place: (f64, f64, f64),
    pub(crate) stance: Stance,
    /// How wide and high it is as it says itself, in effective pixels.
    pub(crate) size: (f64, f64),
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
        same && self.place == other.place && self.stance == other.stance && self.size == other.size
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
        }
    }
}

impl Stood {
    fn still(&self, element: &b::UIElement) {
        let matrix = crate::logic::scene::about_middle(
            &self.seen.matrix(self.place, self.stance),
            AROUND / 2.0,
        );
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
        match stage.stand(&element, self.place, self.stance, self.size) {
            Ok(number) => {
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
            (Some((stage, number)), Some(asked)) if Rc::ptr_eq(stage, asked) => {
                stage.restand(*number, self.place, self.stance, self.size);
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
    pub(crate) bodies: Rc<[Body]>,
}

impl PartialEq for Bodies {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.stage, &other.stage)
            && self.bodies.len() == other.bodies.len()
            && self
                .bodies
                .iter()
                .zip(other.bodies.iter())
                .all(|(one, other)| {
                    one.key == other.key
                        && one.look == other.look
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
        let solids = self.0.state.borrow_mut().solids.take();
        if let Some(solids) = solids {
            for standing in &solids.standing {
                Stage::take_out(&solids.bodies, &standing.node);
                if let Some((shade, _)) = &standing.shade {
                    Stage::take_out(&solids.shades, shade);
                }
            }
        }
    }
}

impl Setting for Bodies {
    type Held = Option<Raised>;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let host = native_element.cast::<b::UIElement>().ok()?;
        match self.stage.raise(&host) {
            Ok(solids) => {
                self.stage.state.borrow_mut().solids = Some(solids);
                self.stage.set_bodies(&self.bodies);
                Some(Raised(Rc::clone(&self.stage)))
            }
            Err(refused) => {
                crate::windows::told::refused("a scene's solids", &refused);
                None
            }
        }
    }

    fn change(&self, native_element: &IInspectable, held: Self::Held) -> Self::Held {
        match held {
            Some(raised) if Rc::ptr_eq(&raised.0, &self.stage) => {
                self.stage.set_bodies(&self.bodies);
                Some(raised)
            }
            other => {
                drop(other);
                self.apply(native_element)
            }
        }
    }
}

/// What a scene's ground is asked: the camera the program gives, what is told the camera she
/// makes, and whether she may turn it at all.
#[derive(Clone)]
pub(crate) struct Ground {
    pub(crate) stage: Rc<Stage>,
    pub(crate) camera: Camera,
    pub(crate) told: Option<Told>,
    pub(crate) still: bool,
    pub(crate) clear: (f64, f64, f64, f64),
}

impl PartialEq for Ground {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.stage, &other.stage)
            && self.camera == other.camera
            && self.still == other.still
            && self.clear == other.clear
            && match (&self.told, &other.told) {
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
        // What her letting go means is read before the pointer is let go, since letting it go
        // tells the ground that it lost the pointer.
        alone(&stage, |stage| stage.released(pointer, now));
        if let Ok(pointer) = args.Pointer() {
            let _ = ground.ReleasePointerCapture(&pointer);
        }
    })?;
    let lost = held();
    let let_go = ground.PointerCaptureLost(move |_, _| {
        if let Some(stage) = lost.get().and_then(|(_, stage)| stage.upgrade()) {
            alone(&stage, |stage| {
                let turned = matches!(
                    stage.state.borrow_mut().hand.take(),
                    Some(Hand::Turning { .. })
                );
                if turned {
                    stage.rested();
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
        let mut taken = false;
        alone(&stage, |stage| taken = stage.key(struck.0, ctrl));
        if taken {
            let _ = key.SetHandled(true);
        }
    })?;
    let sized = cut_at_its_edge(ground)?;
    Ok(vec![pressed, moved, released, let_go, wheel, key, sized])
}

/// Has what is drawn past the ground's own edge cut there, whatever size the ground is given.
fn cut_at_its_edge(ground: &b::UIElement) -> Result<windows_core::EventRevoker> {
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
        })
}

impl Setting for Ground {
    type Held = Option<Heard>;

    fn apply(&self, native_element: &IInspectable) -> Self::Held {
        let ground = native_element.cast::<b::UIElement>().ok()?;
        self.stage.state.borrow_mut().ground = Some(ground.clone());
        self.stage
            .asked(self.camera, self.told.clone(), self.still, self.clear);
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
                self.stage
                    .asked(self.camera, self.told.clone(), self.still, self.clear);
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
