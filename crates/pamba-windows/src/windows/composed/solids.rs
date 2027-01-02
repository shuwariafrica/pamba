//! The solids of a scene as Windows' scene renderer draws them, in as few things as it can.
//!
//! The renderer keeps some 90 KB for each thing it draws, whatever the thing, and nothing more
//! for a longer mesh. So the solids that stand still are gathered into one mesh for each paint,
//! each solid's corners written where it stands, and a store of a thousand blocks in four paints
//! is four things to draw. A solid that a drawing changes is taken out into a thing of its own,
//! which the compositor brings to its new place, size, turn and paint by itself, and is gathered
//! in again once it has come to rest.
//!
//! **Light.** The renderer lights every body by a light of its own that stands with her, above
//! and at her left, and nothing changes it. A face that looks up takes more of it the flatter
//! she looks along the ground, so each paint is given to the renderer divided by what such a
//! face takes at the camera's tilt, by an expression the compositor reckons: a face that looks
//! up is drawn in the colour the program gave, from every height.
//!
//! **Ground, shadows and lamps** are Pamba's own, drawn unlit in exact colours. A solid's
//! shadow is its own mesh drawn a second time under three nodes that lay it flat along the
//! light's way; the way follows the camera's turn by an expression, since the light stands with
//! her. A lamp is a disc on the ground that fades to its rim.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows_core::{HSTRING, Interface as _, Result};
use windows_reactor::Key;

use super::bindings as b;
use super::colour::light;
use super::moving::{self, Travel, float};
use crate::logic::gathered::{self, Stood, Turn, about};
use crate::logic::lined::{self, Line, Lined};
use crate::logic::solid::{self, Mesh, Ray};
use crate::view::scene::Form;

/// How round a round solid is drawn: how many flat parts its wall is made of.
const ROUND: u32 = 40;

/// How many times the light an unlit colour is given the renderer draws it, measured: between
/// 3.19 and 3.27 from a twentieth of full light to three tenths.
const GLOWS: f64 = 3.2;

/// How far the ground lies beneath where solids stand, in effective pixels, so that a shadow
/// laid on it is drawn over it and not through it.
const BENEATH: f64 = 1.5;

/// How far one floor lies beneath the next, and the highest beneath where solids stand, in
/// effective pixels.
const BETWEEN: f64 = 0.75;

/// How high a thing's shadow is for each unit the thing is high: as good as nothing, and not
/// nothing.
const FLAT: f64 = 1.0 / 1024.0;

/// How far a shadow falls from a thing for each unit the thing is high, where a scene seen
/// through a camera says nothing, and where a plan says nothing: a plan already shows how
/// high a thing stands, and a long shadow there lies under whatever stands beside it.
pub(crate) const REACH: f64 = 0.55;
pub(crate) const REACH_ON_PLAN: f64 = 0.2;

/// The way a shadow falls as she sees it, in radians from her right towards her: to her right
/// and a little away.
const FALLS: f64 = -0.5;

/// How far a skin of a line drawing stands proud of the face it lies on, in effective pixels.
const PROUD: f64 = 0.6;

/// How far a floor's skin lies over the floor's own lines, in effective pixels: less than one
/// floor lies over the next.
const OVER: f64 = 0.3;

/// How a solid is drawn as a line drawing, under a contrast theme.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Lines {
    /// In the page's own colour, its edges in what stands out from the page.
    Empty,
    /// In what stands out from the page, its edges in the page's colour: a thing too thin
    /// for a skin within its lines is covered whole.
    Filled,
    /// Its outline alone, with what stands inside it seen whole: what is seen through.
    Hollow,
}

/// How one solid is drawn, in the scene's units, its colours resolved for how Windows draws
/// now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) form: Form,
    /// How many times its form's own size it is drawn: what the groups it stands in say
    /// ([`crate::view::Group::scaled`]), one where none does.
    pub(crate) size: f64,
    /// Where its centre stands: to her right, up, and towards her.
    pub(crate) place: (f64, f64, f64),
    /// How it is turned about its own middle.
    pub(crate) turn: Turn,
    /// Its colour as a screen holds it, and how solid it is. At a solidity of nought nothing
    /// of it is drawn, and it still takes a press.
    pub(crate) colour: [f64; 4],
    pub(crate) polish: f64,
    /// Whether it is drawn in its exact colour, with no light on it.
    pub(crate) exact: bool,
    /// How many times its colour it gives as light of its own, where Pamba's own renderer
    /// draws it and it glows.
    pub(crate) glows: Option<f64>,
    /// What its edges are drawn in, and how, where it is drawn as a line drawing: under a
    /// contrast theme.
    pub(crate) edge: Option<([f64; 4], Lines)>,
    pub(crate) casts: bool,
    /// Whether it is part of the ground: laid flat beneath what stands, under the shadows.
    pub(crate) floor: bool,
    /// How it gets to what a later drawing gives; none where it stands there at once.
    pub(crate) travel: Option<Travel>,
}

impl Look {
    /// Whether anything of it is drawn.
    fn seen(&self) -> bool {
        self.colour[3] > 0.0
    }

    /// How its form's mesh, made at a size of one, is scaled to the size it is drawn at, in
    /// units.
    pub(crate) fn scale(&self) -> [f64; 3] {
        scale(&self.form).map(|part| part * self.size)
    }

    /// The room it takes about its own place, before it is turned: where the room's middle
    /// lies, and half its width, height and depth, at the size it is drawn. A form of the
    /// program's own need not stand about its own middle: each part of a model keeps the
    /// model's.
    fn own_room(&self) -> ([f64; 3], [f64; 3]) {
        let (middle, half) = self.form_room();
        (
            middle.map(|part| part * self.size),
            half.map(|part| part * self.size),
        )
    }

    /// The room its form takes at its own size.
    fn form_room(&self) -> ([f64; 3], [f64; 3]) {
        if let Form::Mesh(mesh) = &self.form {
            let (least, most) = mesh.0.reach();
            let part = |axis: usize| {
                (
                    least.get(axis).copied().unwrap_or(0.0),
                    most.get(axis).copied().unwrap_or(0.0),
                )
            };
            let (x, y, z) = (part(0), part(1), part(2));
            (
                [
                    f64::midpoint(x.0, x.1),
                    f64::midpoint(y.0, y.1),
                    f64::midpoint(z.0, z.1),
                ],
                [(x.1 - x.0) / 2.0, (y.1 - y.0) / 2.0, (z.1 - z.0) / 2.0],
            )
        } else {
            let (wide, high, deep) = self.form.room();
            ([0.0; 3], [wide / 2.0, high / 2.0, deep / 2.0])
        }
    }

    /// Where the middle of the room it takes stands, turned as it stands.
    pub(crate) fn middle(&self) -> (f64, f64, f64) {
        let (middle, _) = self.own_room();
        let turned = gathered::turned(self.turn, middle);
        (
            self.place.0 + turned[0],
            self.place.1 + turned[1],
            self.place.2 + turned[2],
        )
    }

    /// How far it reaches from that middle to her right, up and towards her, turned as it
    /// stands.
    pub(crate) fn reach(&self) -> (f64, f64, f64) {
        let (_, half) = self.own_room();
        let sides = [
            gathered::turned(self.turn, [half[0], 0.0, 0.0]),
            gathered::turned(self.turn, [0.0, half[1], 0.0]),
            gathered::turned(self.turn, [0.0, 0.0, half[2]]),
        ];
        let along = |axis: usize| -> f64 {
            sides
                .iter()
                .map(|side| side.get(axis).copied().unwrap_or(0.0).abs())
                .sum()
        };
        (along(0), along(1), along(2))
    }
}

/// A light on the ground about a thing that calls.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lamp {
    /// The thing it is lit for.
    pub(crate) key: Key,
    /// Where on the ground its middle lies: to her right, and towards her.
    pub(crate) at: (f64, f64),
    /// How high the floor it lies on stands.
    pub(crate) high: f64,
    /// How far it reaches from its middle to her right and towards her, in units.
    pub(crate) reach: (f64, f64),
    /// Its colour, as solid as it is strong at its middle.
    pub(crate) colour: [f64; 4],
    /// How it gets to what a later drawing gives; none where it stands there at once.
    pub(crate) travel: Option<Travel>,
}

/// A light as it is drawn.
struct Lit {
    node: b::SceneNode,
    material: b::SceneMetallicRoughnessMaterial,
    /// Where it lies, how far it reaches and what it is drawn in.
    made_of: [u64; 9],
}

/// One solid as a drawing gives it.
#[derive(Clone)]
pub(crate) struct Body {
    pub(crate) key: Key,
    pub(crate) look: Look,
    /// What her press on it does.
    pub(crate) press: Option<Rc<dyn Fn()>>,
    /// What is told that her pointer has come to rest on the thing it is, or is a part of, and
    /// that it no longer does.
    pub(crate) pointed: Option<Rc<dyn Fn(bool)>>,
    /// The thing her press on it is a press of: itself, or the group it is a part of. Her
    /// pointer on it marks every solid of that thing.
    pub(crate) thing: Option<Key>,
    /// Whether her pointer finds it by its top alone, and passes through its sides.
    pub(crate) by_top: bool,
    /// How the thing it is, or is a part of, answers her pointer and her press.
    pub(crate) lift: crate::logic::lifted::Lift,
}

/// What a drawing says of everything beneath and about the solids.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Around {
    /// The ground's colour, where the scene has a ground.
    pub(crate) ground: Option<[f64; 4]>,
    /// What a shadow is drawn in: a colour that covers, on a ground, and a darkening that
    /// lets the page through, on none.
    pub(crate) shade: [f64; 4],
    /// Whether a contrast theme is on: no shadow, nothing shaded and nothing that travels;
    /// each solid a line drawing in its two colours, and each lamp a ring.
    pub(crate) contrast: bool,
    /// How thick a line of a line drawing is, in the scene's units.
    pub(crate) line: f64,
    /// What is laid over the thing her pointer stands on.
    pub(crate) mark: [f64; 4],
    /// How far a shadow falls from a thing for each unit the thing is high.
    pub(crate) reach: f64,
    /// The light that falls on the scene, where Pamba's own renderer draws it.
    pub(crate) light: crate::logic::lit::Light,
    /// Whether the scene said that light itself. Windows' renderer cannot light a scene; where
    /// a scene says its light, each paint is drawn as it would show under that light, so that
    /// a place said in the day's paints is still dim by night.
    pub(crate) lit: bool,
}

/// The forms a scene has met, each made once at a size of one.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Shape {
    Block,
    /// A block with eased top edges, by the bits of its size and of its ease: it is made at
    /// its own size, since an edge cut by so much does not grow with the block.
    Eased([u64; 4]),
    Cylinder,
    Ball,
    Cone,
    /// By how many thousandths of its radius it is hollow.
    Ring(u16),
    /// By the bits of its outline's numbers.
    Prism(Vec<(u64, u64)>),
    /// A form of the program's own, by where it is kept.
    Mesh(usize),
}

impl Shape {
    pub(crate) fn of(form: &Form) -> Self {
        match form {
            Form::Block(..) => Self::Block,
            Form::Eased(wide, high, deep, ease) => {
                Self::Eased([wide, high, deep, ease].map(|part| part.to_bits()))
            }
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
            Form::Prism(outline, _) => Self::Prism(
                outline
                    .iter()
                    .map(|(x, z)| (x.to_bits(), z.to_bits()))
                    .collect(),
            ),
            Form::Mesh(mesh) => Self::Mesh(Rc::as_ptr(&mesh.0) as usize),
        }
    }

    pub(crate) fn mesh(&self, form: &Form) -> Rc<Mesh> {
        match (self, form) {
            (_, Form::Mesh(mesh)) => Rc::clone(&mesh.0),
            (_, Form::Prism(outline, _)) => Rc::new(solid::prism(outline)),
            (_, Form::Eased(wide, high, deep, ease)) => {
                Rc::new(solid::eased([*wide, *high, *deep], *ease))
            }
            (Self::Cylinder, _) => Rc::new(solid::cylinder(ROUND)),
            (Self::Ball, _) => Rc::new(solid::ball(ROUND)),
            (Self::Cone, _) => Rc::new(solid::cone(ROUND)),
            (Self::Ring(share), _) => Rc::new(solid::ring(f64::from(*share) / 1000.0, ROUND)),
            _ => Rc::new(solid::block()),
        }
    }
}

/// How a form's mesh, made at a size of one, is scaled to the form's own, in units.
pub(crate) fn scale(form: &Form) -> [f64; 3] {
    let (wide, high, deep) = form.room();
    match form {
        Form::Block(..) => [wide, high, deep],
        Form::Cylinder(..) | Form::Cone(..) | Form::Ring(..) => [wide / 2.0, high, deep / 2.0],
        Form::Ball(_) => [wide / 2.0, high / 2.0, deep / 2.0],
        Form::Prism(..) => [1.0, high, 1.0],
        Form::Eased(..) | Form::Mesh(_) => [1.0, 1.0, 1.0],
    }
}

/// `how`, as it says where the thing goes to another place (`moved`), and by a straight way
/// where it does not: a way that rises is a way between two places.
fn straight_unless(moved: bool, how: Option<Travel>) -> Option<Travel> {
    how.map(|how| Travel {
        over: if moved { how.over } else { 0.0 },
        ..how
    })
}

/// How a look is turned about its own middle.
const fn turn_of(look: &Look) -> Turn {
    look.turn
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

fn floats(of: &[[f64; 3]], by: f64) -> Vec<u8> {
    of.iter()
        .flat_map(|point| {
            point
                .iter()
                .flat_map(move |part| float(*part * by).to_le_bytes())
        })
        .collect()
}

/// `mesh` as the renderer holds one, its corners `by` times as far from its middle.
fn scene_mesh(compositor: &b::Compositor, mesh: &Mesh, by: f64) -> Result<b::SceneMesh> {
    let made = b::SceneMesh::Create(compositor)?;
    made.SetPrimitiveTopology(b::DirectXPrimitiveTopology::TriangleList)?;
    made.FillMeshAttribute(
        b::SceneAttributeSemantic::Vertex,
        b::DirectXPixelFormat::R32G32B32Float,
        &buffer(&floats(&mesh.points, by))?,
    )?;
    made.FillMeshAttribute(
        b::SceneAttributeSemantic::Normal,
        b::DirectXPixelFormat::R32G32B32Float,
        &buffer(&floats(&mesh.normals, 1.0))?,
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
            .flat_map(|tint| {
                // The renderer takes a corner's colour as light, not as a screen holds it;
                // how solid it is, it takes as it is.
                let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
                [
                    byte(light(tint[0])),
                    byte(light(tint[1])),
                    byte(light(tint[2])),
                    byte(tint[3]),
                ]
            })
            .collect();
        made.FillMeshAttribute(
            b::SceneAttributeSemantic::Color,
            b::DirectXPixelFormat::R32UInt,
            &buffer(&packed)?,
        )?;
    }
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
    Ok(made)
}

/// A disc of radius one on the ground whose corners fade from its middle to nothing at its
/// rim: a light. It holds its strength over its middle and still has three fifths of it half
/// way out, so that a thing which stands in it is seen to stand in a pool and not on a spot.
fn glow() -> Mesh {
    let (rings, sides) = (8_u32, 36_u32);
    // How much of the light is left so far out: all of it near the middle, then falling away
    // evenly to nothing, with no edge anywhere.
    let left = |share: f64| {
        let out = ((share - 0.15) / 0.85).clamp(0.0, 1.0);
        (1.0 - out) * (1.0 - out) * (1.0 + 2.0 * out)
    };
    let mut mesh = Mesh::default();
    mesh.points.push([0.0, 0.0, 0.0]);
    mesh.normals.push([0.0, 1.0, 0.0]);
    mesh.tints.push([1.0, 1.0, 1.0, 1.0]);
    for ring in 1..=rings {
        let share = f64::from(ring) / f64::from(rings);
        for side in 0..sides {
            let round = std::f64::consts::TAU * f64::from(side) / f64::from(sides);
            mesh.points
                .push([share * round.cos(), 0.0, share * round.sin()]);
            mesh.normals.push([0.0, 1.0, 0.0]);
            mesh.tints.push([1.0, 1.0, 1.0, left(share)]);
        }
    }
    for side in 0..sides {
        mesh.order.extend([0, 1 + (side + 1) % sides, 1 + side]);
    }
    for ring in 0..rings - 1 {
        for side in 0..sides {
            let (here, next) = (
                1 + ring * sides + side,
                1 + ring * sides + (side + 1) % sides,
            );
            let (out, out_next) = (here + sides, next + sides);
            mesh.order
                .extend([here, next, out_next, here, out_next, out]);
        }
    }
    mesh
}

/// A ring of radius one on the ground, a fourteenth of its radius broad: what a light is where
/// nothing is shaded, so that what calls is still seen to call.
fn rim() -> Mesh {
    let sides = 48_u32;
    let mut mesh = Mesh::default();
    for side in 0..=sides {
        let round = std::f64::consts::TAU * f64::from(side) / f64::from(sides);
        let (x, z) = (round.cos(), round.sin());
        mesh.points.push([x, 0.0, z]);
        mesh.points.push([x * 0.93, 0.0, z * 0.93]);
        mesh.normals.extend([[0.0, 1.0, 0.0]; 2]);
    }
    for side in 0..sides {
        let (out_here, in_here) = (2 * side, 2 * side + 1);
        let (out_next, in_next) = (out_here + 2, in_here + 2);
        mesh.order
            .extend([out_here, in_here, in_next, out_here, in_next, out_next]);
    }
    mesh
}

/// A flat sheet on the ground from `least` to `most`, looking up.
fn sheet(least: (f64, f64), most: (f64, f64)) -> Mesh {
    let mut mesh = Mesh::default();
    let up = [0.0, 1.0, 0.0];
    mesh.points = vec![
        [least.0, 0.0, most.1],
        [most.0, 0.0, most.1],
        [most.0, 0.0, least.1],
        [least.0, 0.0, least.1],
    ];
    mesh.normals = vec![up; 4];
    mesh.order = vec![0, 1, 2, 0, 2, 3];
    mesh
}

fn text(words: &str) -> HSTRING {
    HSTRING::from(words)
}

fn vector(of: [f64; 3]) -> b::Vector3 {
    b::Vector3 {
        X: float(of[0]),
        Y: float(of[1]),
        Z: float(of[2]),
    }
}

fn quaternion(of: Turn) -> b::Quaternion {
    b::Quaternion {
        X: float(of[0]),
        Y: float(of[1]),
        Z: float(of[2]),
        W: float(of[3]),
    }
}

/// What a face that looks up takes of the renderer's light at a tilt of `tilt` radians, as
/// times the light it is given: measured at nine tilts and fitted to within some eight in a
/// hundred.
fn up_takes(tilt: f64) -> f64 {
    0.95 + 1.22 * tilt.cos().max(0.0).powi(5)
}

/// The same as the compositor reckons it from the camera's tilt.
const UP_TAKES: &str = "(0.95 + 1.22 * Pow(Max(Cos(c.lit), 0), 5))";

/// What a paint is, to the renderer.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Stuff {
    colour: [u64; 4],
    polish: u64,
    /// Drawn in its exact colour with no light on it.
    unlit: bool,
    /// For a floor, which of the floors' heights it lies at, the lowest first.
    level: Option<usize>,
    /// What its edges are drawn in, and how, where it is a line drawing.
    edge: Option<([u64; 4], Lines)>,
}

impl Stuff {
    fn of(look: &Look, contrast: bool, levels: &[f64]) -> Self {
        Self {
            colour: look.colour.map(f64::to_bits),
            polish: look.polish.to_bits(),
            edge: look
                .edge
                .filter(|_| contrast)
                .map(|(edge, lines)| (edge.map(f64::to_bits), lines)),
            unlit: contrast || look.exact,
            level: look
                .floor
                .then(|| levels.iter().position(|level| *level >= look.place.1))
                .flatten(),
        }
    }
}

/// What a drawing gives, as Windows' renderer is handed it where the scene says its light:
/// each paint that light would fall on as it would show under it, and the ground likewise. A
/// line drawing is in the theme's own colours whatever the hour, and a scene that says no
/// light stands as it is given.
fn under_its_light(given: &[Body], around: Around) -> (Option<Vec<Body>>, Around) {
    if !around.lit || around.contrast {
        return (None, around);
    }
    let shown = |colour: [f64; 4]| crate::logic::lit::stood_in(colour, &around.light);
    let held = given
        .iter()
        .map(|body| {
            let mut body = body.clone();
            if !body.look.exact {
                body.look.colour = shown(body.look.colour);
            }
            body
        })
        .collect();
    (
        Some(held),
        Around {
            ground: around.ground.map(shown),
            ..around
        },
    )
}

/// One thing the renderer draws.
struct Drawn {
    node: b::SceneNode,
    part: b::SceneMeshRendererComponent,
    /// What the mesh was made of, so that the same again is not made again.
    made_of: u64,
}

/// A solid drawn by itself: while it travels, and for as long as it is seen through.
struct Apart {
    node: b::SceneNode,
    material: b::SceneMetallicRoughnessMaterial,
    /// The same mesh under the nodes that lay it flat, where it casts.
    shadow: Option<b::SceneNode>,
    /// When it has come to rest and is gathered in; none where it stays apart.
    until: Option<Instant>,
    /// Whether it is going from the scene, and is taken away when it has gone.
    going: bool,
    look: Look,
}

/// What Windows' scene renderer holds of a scene.
pub(crate) struct Solids {
    compositor: b::Compositor,
    camera: b::CompositionPropertySet,
    unit: f64,
    /// Kept so that the scene stands while the stage does.
    _visual: b::SceneVisual,
    grounds: b::SceneNode,
    /// The innermost of the nodes that lay what stands in them flat along the light's way,
    /// and the two about it.
    flat: b::SceneNode,
    laid: (b::SceneNode, b::SceneNode),
    lamps_node: b::SceneNode,
    bodies: b::SceneNode,
    ground: Option<Drawn>,
    shadow: Option<Drawn>,
    gathered: HashMap<Stuff, Drawn>,
    /// The lines of each gathering, where the solids are drawn as line drawings.
    edges: HashMap<Stuff, Drawn>,
    apart: HashMap<Key, Apart>,
    lit: HashMap<Key, Lit>,
    lamps: Rc<[Lamp]>,
    mark: Option<(Key, Vec<b::SceneNode>)>,
    forms: HashMap<Shape, Rc<Mesh>>,
    meshes: HashMap<Shape, b::SceneMesh>,
    light: Option<b::SceneMesh>,
    /// The ring a light is under a contrast theme.
    ring: Option<b::SceneMesh>,
    shade: Option<(b::SceneMetallicRoughnessMaterial, [u64; 4])>,
    standing: Vec<Body>,
    around: Around,
    /// How many heights the floors lie at.
    levels: usize,
    /// The rectangle she is pulling out on the ground, while she pulls.
    pulled: Option<b::SceneNode>,
    /// Whether a drawing has stood here before: the first stands at once.
    stood: bool,
    /// How far the camera was tipped at the last drawing, in radians.
    tilt: f64,
}

impl Solids {
    /// Hangs Windows' scene renderer on `host`, drawn by the camera's values in `camera`, with
    /// nothing standing in it yet.
    pub(crate) fn raise(
        compositor: &b::Compositor,
        camera: &b::CompositionPropertySet,
        host: &b::UIElement,
        unit: f64,
    ) -> Result<Self> {
        let c = compositor;
        let visual = b::SceneVisual::Create(c)?;
        let as_visual: b::Visual = visual.cast()?;
        as_visual.SetSize(b::Vector2 { X: 1.0, Y: 1.0 })?;
        as_visual.SetRelativeOffsetAdjustment(b::Vector3 {
            X: 0.5,
            Y: 0.5,
            Z: 0.0,
        })?;
        // What is further from her eye is drawn the smaller, by as much as the camera says:
        // how far her eye stands follows the room the scene is given.
        let narrowed = c.CreateExpressionAnimationWithExpression(&text(
            "Matrix4x4(1,0,0,0, 0,1,0,0, 0,0,1,c.narrows, 0,0,0,1)",
        ))?;
        narrowed
            .cast::<b::CompositionAnimation>()?
            .SetReferenceParameter(&text("c"), camera)?;
        as_visual
            .cast::<b::CompositionObject>()?
            .StartAnimation(&text("TransformMatrix"), &narrowed)?;
        let (sized, moved) = Self::seen_by(c, camera)?;
        let (outer, middle, inner) = Self::lays_flat(c, camera)?;
        let [grounds, lamps, bodies] = [
            b::SceneNode::Create(c)?,
            b::SceneNode::Create(c)?,
            b::SceneNode::Create(c)?,
        ];
        visual.SetRoot(&sized)?;
        for held in [&grounds, &outer, &lamps, &bodies] {
            moved.Children()?.Append(held)?;
        }
        b::ElementCompositionPreview::SetElementChildVisual(host, &as_visual)?;
        Ok(Self {
            compositor: c.clone(),
            camera: camera.clone(),
            unit,
            _visual: visual,
            grounds,
            flat: inner,
            laid: (outer, middle),
            lamps_node: lamps,
            bodies,
            ground: None,
            shadow: None,
            gathered: HashMap::new(),
            edges: HashMap::new(),
            apart: HashMap::new(),
            lit: HashMap::new(),
            lamps: Rc::from([]),
            mark: None,
            forms: HashMap::new(),
            meshes: HashMap::new(),
            light: None,
            ring: None,
            shade: None,
            standing: Vec::new(),
            around: Around {
                ground: None,
                shade: [0.0, 0.0, 0.0, 0.16],
                contrast: false,
                line: 0.0,
                mark: [1.0, 1.0, 1.0, 0.2],
                reach: REACH,
                light: crate::logic::lit::Light::default(),
                lit: false,
            },
            levels: 0,
            pulled: None,
            stood: false,
            tilt: 0.5,
        })
    }

    /// The nodes the camera draws the scene by, one in the other: the outermost, which is the
    /// scene's root, and the innermost, which holds whatever stands in the scene.
    fn seen_by(
        c: &b::Compositor,
        camera: &b::CompositionPropertySet,
    ) -> Result<(b::SceneNode, b::SceneNode)> {
        // Sized and laid out, then tipped, then turned, then moved from what the camera looks
        // at: each a node of its own, drawn by the camera's values. A plan is laid out by the
        // outermost: the renderer takes no slant through the matrix of what it is drawn on
        // (tried three ways on 24 December 2026), and it takes a node's own size on each axis.
        let follows = |transform: &b::SceneModelTransform, what: &str, expression: &str| {
            let follows = c.CreateExpressionAnimationWithExpression(&text(expression))?;
            follows
                .cast::<b::CompositionAnimation>()?
                .SetReferenceParameter(&text("c"), camera)?;
            transform
                .cast::<b::CompositionObject>()?
                .StartAnimation(&text(what), &follows)
        };
        let upright = b::Vector3 {
            X: 0.0,
            Y: 1.0,
            Z: 0.0,
        };
        let sized = b::SceneNode::Create(c)?;
        follows(
            &sized.Transform()?,
            "Scale",
            "Vector3(c.zoom, c.zoom * c.high, c.zoom * c.deep)",
        )?;
        let tipped = b::SceneNode::Create(c)?;
        let transform = tipped.Transform()?;
        transform.SetRotationAxis(b::Vector3 {
            X: 1.0,
            Y: 0.0,
            Z: 0.0,
        })?;
        follows(&transform, "RotationAngle", "c.tilt")?;
        let turned = b::SceneNode::Create(c)?;
        let transform = turned.Transform()?;
        transform.SetRotationAxis(upright)?;
        follows(&transform, "RotationAngle", "-c.turn")?;
        let moved = b::SceneNode::Create(c)?;
        follows(
            &moved.Transform()?,
            "Translation",
            "Vector3(-c.at.X, c.at.Y, -c.at.Z)",
        )?;
        sized.Children()?.Append(&tipped)?;
        tipped.Children()?.Append(&turned)?;
        turned.Children()?.Append(&moved)?;
        Ok((sized, moved))
    }

    /// The three nodes, one in the other, that lay what stands in the innermost flat along the
    /// light's way: turned so that the way runs to the first axis, leaned by the light's
    /// slope, pressed flat and stretched, and turned back. The light stands with her, so the
    /// way is turned as the camera is.
    fn lays_flat(
        c: &b::Compositor,
        camera: &b::CompositionPropertySet,
    ) -> Result<(b::SceneNode, b::SceneNode, b::SceneNode)> {
        let follows = |transform: &b::SceneModelTransform, expression: &str| {
            let follows = c.CreateExpressionAnimationWithExpression(&text(expression))?;
            follows
                .cast::<b::CompositionAnimation>()?
                .SetReferenceParameter(&text("c"), camera)?;
            transform
                .cast::<b::CompositionObject>()?
                .StartAnimation(&text("RotationAngle"), &follows)
        };
        let upright = b::Vector3 {
            X: 0.0,
            Y: 1.0,
            Z: 0.0,
        };
        let [outer, middle, inner] = [
            b::SceneNode::Create(c)?,
            b::SceneNode::Create(c)?,
            b::SceneNode::Create(c)?,
        ];
        let transform = inner.Transform()?;
        transform.SetRotationAxis(upright)?;
        follows(&transform, &format!("({FALLS}) - c.turn"))?;
        let transform = outer.Transform()?;
        transform.SetRotationAxis(upright)?;
        follows(&transform, &format!("c.turn - ({FALLS})"))?;
        middle.Children()?.Append(&inner)?;
        outer.Children()?.Append(&middle)?;
        Self::reaching(&outer, &middle, REACH)?;
        Ok((outer, middle, inner))
    }

    /// Has the nodes that lay a shadow flat lay it `reach` units along the ground for each
    /// unit its thing is high: leaned by that slope, and stretched back to its length.
    fn reaching(outer: &b::SceneNode, middle: &b::SceneNode, reach: f64) -> Result<()> {
        let reach = if reach.is_finite() {
            reach.clamp(0.0, 4.0)
        } else {
            REACH
        };
        middle
            .Transform()?
            .SetOrientation(quaternion(about([0.0, 0.0, 1.0], -reach.atan())))?;
        // Pressed all but flat. Pressed wholly flat, a face that stands upright is left with
        // no way to look, the renderer reckons no colour for it, and it is drawn black
        // wherever it comes out in front of the faces that lie over it at the same depth:
        // which it does or does not by how the camera is tipped.
        outer
            .Transform()?
            .SetScale(vector([reach.hypot(1.0), FLAT, 1.0]))
    }

    // ----- What each thing is made of.

    /// A material the renderer lights, in `colour`, which a face that looks up is drawn in
    /// whatever the camera's tilt.
    fn lit_stuff(&self, look: &Look) -> Result<b::SceneMetallicRoughnessMaterial> {
        let material = b::SceneMetallicRoughnessMaterial::Create(&self.compositor)?;
        // A rough metal takes no gleam and is drawn in its own colour.
        material.SetMetallicFactor(1.0)?;
        let polish = if look.polish.is_finite() {
            look.polish.clamp(0.0, 1.0)
        } else {
            0.0
        };
        material.SetRoughnessFactor(float(1.0 - 0.85 * polish))?;
        let solid = look.colour[3].clamp(0.0, 1.0);
        if solid < 1.0 {
            material
                .cast::<b::ScenePbrMaterial>()?
                .SetAlphaMode(b::SceneAlphaMode::Blend)?;
        }
        // What is seen through is given its colour times its solidity: the renderer lays it
        // over what stands behind as it is.
        let part = |part: f64| light(part) * solid;
        // The colour stands from the first frame on, as it is at the tilt the camera had at
        // this drawing: until the compositor has reckoned the expression, a material is white.
        let takes = up_takes(self.tilt);
        material.SetBaseColorFactor(b::Vector4 {
            X: float(part(look.colour[0]) / takes),
            Y: float(part(look.colour[1]) / takes),
            Z: float(part(look.colour[2]) / takes),
            W: float(solid),
        })?;
        let follows = self
            .compositor
            .CreateExpressionAnimationWithExpression(&text(&format!(
                "Vector4({:.6} / {UP_TAKES}, {:.6} / {UP_TAKES}, {:.6} / {UP_TAKES}, {solid:.6})",
                part(look.colour[0]),
                part(look.colour[1]),
                part(look.colour[2]),
            )))?;
        follows
            .cast::<b::CompositionAnimation>()?
            .SetReferenceParameter(&text("c"), &self.camera)?;
        material
            .cast::<b::CompositionObject>()?
            .StartAnimation(&text("BaseColorFactor"), &follows)?;
        Ok(material)
    }

    /// A material drawn in exactly `colour`, with no light on it.
    fn unlit_stuff(&self, colour: [f64; 4]) -> Result<b::SceneMetallicRoughnessMaterial> {
        let material = b::SceneMetallicRoughnessMaterial::Create(&self.compositor)?;
        let solid = colour[3].clamp(0.0, 1.0);
        material.SetBaseColorFactor(b::Vector4 {
            X: 0.0,
            Y: 0.0,
            Z: 0.0,
            W: float(solid),
        })?;
        material.SetMetallicFactor(1.0)?;
        material.SetRoughnessFactor(1.0)?;
        let pbr: b::ScenePbrMaterial = material.cast()?;
        let part = |part: f64| float(light(part) * solid / GLOWS);
        pbr.SetEmissiveFactor(b::Vector3 {
            X: part(colour[0]),
            Y: part(colour[1]),
            Z: part(colour[2]),
        })?;
        if solid < 1.0 {
            pbr.SetAlphaMode(b::SceneAlphaMode::Blend)?;
        }
        Ok(material)
    }

    fn stuff_of(&self, look: &Look) -> Result<b::SceneMetallicRoughnessMaterial> {
        if self.around.contrast || look.exact {
            self.unlit_stuff(look.colour)
        } else {
            self.lit_stuff(look)
        }
    }

    /// What a shadow is drawn in, made once for each colour a drawing gives.
    fn shade_stuff(&mut self) -> Result<b::SceneMetallicRoughnessMaterial> {
        let wanted = self.around.shade.map(f64::to_bits);
        if let Some((material, made)) = &self.shade
            && *made == wanted
        {
            return Ok(material.clone());
        }
        let material = self.unlit_stuff(self.around.shade)?;
        self.shade = Some((material.clone(), wanted));
        Ok(material)
    }

    /// A node that draws `mesh` in `material`, under `holds`.
    fn drawn(
        &self,
        holds: &b::SceneNode,
        mesh: &b::SceneMesh,
        material: &b::SceneMetallicRoughnessMaterial,
        made_of: u64,
    ) -> Result<Drawn> {
        let part = b::SceneMeshRendererComponent::Create(&self.compositor)?;
        part.SetMesh(mesh)?;
        part.SetMaterial(material)?;
        let node = b::SceneNode::Create(&self.compositor)?;
        node.Components()?.Append(&part)?;
        holds.Children()?.Append(&node)?;
        Ok(Drawn {
            node,
            part,
            made_of,
        })
    }

    /// The form of `look` at a size of one, made once.
    fn form(&mut self, look: &Look) -> (Shape, Rc<Mesh>) {
        let shape = Shape::of(&look.form);
        let mesh = self
            .forms
            .entry(shape.clone())
            .or_insert_with(|| shape.mesh(&look.form));
        (shape, Rc::clone(mesh))
    }

    /// The form of `look` as the renderer holds it, in effective pixels, made once.
    fn form_mesh(&mut self, look: &Look) -> Result<b::SceneMesh> {
        let (shape, mesh) = self.form(look);
        if let Some(made) = self.meshes.get(&shape) {
            return Ok(made.clone());
        }
        // A form of the program's own is in units; the others are scaled by their node.
        let by = if matches!(look.form, Form::Mesh(_)) {
            self.unit
        } else {
            1.0
        };
        let made = scene_mesh(&self.compositor, &mesh, by)?;
        self.meshes.insert(shape, made.clone());
        Ok(made)
    }

    /// How a node that draws the form of `look` at a size of one is scaled, in effective
    /// pixels: a form of the program's own is made in pixels already.
    fn node_scale(&self, look: &Look) -> [f64; 3] {
        if matches!(look.form, Form::Mesh(_)) {
            [look.size; 3]
        } else {
            look.scale().map(|part| part * self.unit)
        }
    }

    fn node_place(&self, look: &Look) -> [f64; 3] {
        [
            look.place.0 * self.unit,
            look.place.1 * self.unit,
            look.place.2 * self.unit,
        ]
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

    // ----- What a drawing gives.

    /// The solids a drawing gives, with what lies about them. Gives how long it is until
    /// something that travels has come to rest and [`settle`](Self::settle) is to be called.
    pub(crate) fn set(
        &mut self,
        given: &[Body],
        lamps: &Rc<[Lamp]>,
        around: Around,
        tilt: f64,
    ) -> Option<Duration> {
        let (held, around) = under_its_light(given, around);
        let given = held.as_deref().unwrap_or(given);
        // A line drawing stands at once: its lines are made for where each solid stands.
        let moves = crate::windows::motion::shown() && self.stood && !around.contrast;
        self.lamps = Rc::clone(lamps);
        self.tilt = tilt;
        // A line keeps its thickness until it is a seventh off what it should be: a drawing does
        // not make every line again for a hair.
        let mut around = around;
        if around.contrast && self.around.contrast && self.around.line > 0.0 && around.line > 0.0 {
            let (was, now) = (self.around.line, around.line);
            if (now / was).max(was / now) < 1.15 {
                around.line = was;
            }
        }
        if self.around.contrast != around.contrast {
            // Every paint is another material: everything is made again.
            self.forget_gathered();
            for (_, apart) in std::mem::take(&mut self.apart) {
                self.let_go(&apart);
            }
            for (_, Lit { node, .. }) in std::mem::take(&mut self.lit) {
                Self::take_out(&self.lamps_node, &node);
            }
        }
        self.cast_by(around.reach);
        self.around = around;
        let before: HashMap<Key, Look> = std::mem::take(&mut self.standing)
            .into_iter()
            .map(|body| (body.key, body.look))
            .collect();
        let now = Instant::now();
        // When a thing that travels as `how` says has come to rest.
        let rest = |how: Option<Travel>| {
            now + how.map_or(Duration::ZERO, Travel::whole) + Duration::from_millis(40)
        };
        for body in given {
            if !body.look.seen() || body.look.floor {
                // Nothing of it is drawn, and it only takes a press; or it is part of the
                // ground, which is laid anew where it changes.
                if let Some(apart) = self.apart.remove(&body.key) {
                    self.let_go(&apart);
                }
                continue;
            }
            let was = before.get(&body.key).filter(|was| was.seen());
            let pale = body.look.colour[3] < 1.0 && !self.around.contrast;
            let apart = self.apart.get(&body.key).map(|apart| apart.going);
            // How it would travel is no part of how it stands: a thing on its way goes on
            // where a later drawing says only that the next change would stand at once.
            let changed = was.is_some_and(|was| {
                Look {
                    travel: body.look.travel,
                    ..was.clone()
                } != body.look
            });
            let new = was.is_none();
            let same_form =
                was.is_none_or(|was| Shape::of(&was.form) == Shape::of(&body.look.form));
            let travels =
                moves && same_form && body.look.travel.is_some() && (changed || (new && !pale));
            // What is seen through stays apart for as long as it is; what is solid is gathered
            // in once it has come to rest.
            let until = if pale {
                if apart == Some(false) && !changed {
                    continue;
                }
                None
            } else if travels || apart == Some(true) {
                Some(rest(body.look.travel))
            } else if apart == Some(false) && !changed {
                // On its way already, to where it is still sent.
                continue;
            } else {
                // It stands gathered with the others of its paint.
                if let Some(apart) = self.apart.remove(&body.key) {
                    self.let_go(&apart);
                }
                continue;
            };
            let from = was.filter(|_| travels);
            if let Err(refused) = self.stand_apart(body, from, until, tilt, new && travels) {
                crate::windows::told::refused("a solid of a scene", &refused);
            }
        }
        // What is no longer given sinks away, or is gone at once.
        let given_keys: std::collections::HashSet<&Key> =
            given.iter().map(|body| &body.key).collect();
        let gone: Vec<(Key, Look)> = before
            .into_iter()
            .filter(|(key, _)| !given_keys.contains(key))
            .collect();
        for (key, look) in gone {
            if !look.seen() || look.floor {
                continue;
            }
            let sinks = moves && look.colour[3] >= 1.0 && look.travel.is_some();
            if sinks {
                if let Err(refused) = self.sink(&key, &look, rest(look.travel), tilt) {
                    crate::windows::told::refused("a solid that goes from a scene", &refused);
                }
            } else if let Some(apart) = self.apart.remove(&key) {
                self.let_go(&apart);
            }
        }
        self.standing = given.to_vec();
        self.stood = true;
        self.gather();
        self.next_rest()
    }

    /// Shadows fall `reach` along the ground for each unit of height from now on, where that
    /// is another than before.
    #[allow(
        clippy::float_cmp,
        reason = "what a drawing gives is held against what the drawing before gave"
    )]
    fn cast_by(&self, reach: f64) {
        if self.around.reach != reach
            && let Err(refused) = Self::reaching(&self.laid.0, &self.laid.1, reach)
        {
            crate::windows::told::refused("how far a scene's shadows fall", &refused);
        }
    }

    /// Lays the rectangle she pulls out on the ground between two corners, each so far to her
    /// right and towards her in the scene's units, in `colour`; or takes it away, with none.
    pub(crate) fn pulled(
        &mut self,
        corners: Option<((f64, f64), (f64, f64))>,
        colour: [f64; 4],
    ) -> Result<()> {
        let Some((one, other)) = corners else {
            if let Some(node) = self.pulled.take() {
                Self::take_out(&self.lamps_node, &node);
            }
            return Ok(());
        };
        if self.pulled.is_none() {
            let mesh = scene_mesh(&self.compositor, &sheet((-0.5, -0.5), (0.5, 0.5)), 1.0)?;
            let material = self.unlit_stuff(colour)?;
            self.pulled = Some(self.drawn(&self.lamps_node, &mesh, &material, 0)?.node);
        }
        let Some(node) = &self.pulled else {
            return Ok(());
        };
        let transform = node.Transform()?;
        // No side of it is ever nothing: a sheet of no width is no sheet to the renderer.
        transform.SetScale(vector([
            (other.0 - one.0).abs().max(0.001) * self.unit,
            1.0,
            (other.1 - one.1).abs().max(0.001) * self.unit,
        ]))?;
        transform.SetTranslation(vector([
            f64::midpoint(one.0, other.0) * self.unit,
            0.0,
            f64::midpoint(one.1, other.1) * self.unit,
        ]))
    }

    /// The lines of a line drawing are to be `line` of the scene's units thick: where they are
    /// more than a seventh off it, each is made again. Called as the camera comes to rest
    /// nearer or further, so that a line is a line from every distance.
    pub(crate) fn lined(&mut self, line: f64) {
        let was = self.around.line;
        if !self.around.contrast || !line.is_finite() || line <= 0.0 {
            return;
        }
        if was > 0.0 && (line / was).max(was / line) < 1.15 {
            return;
        }
        self.around.line = line;
        self.gather();
    }

    /// How long it is until the next thing that travels has come to rest.
    fn next_rest(&self) -> Option<Duration> {
        let now = Instant::now();
        self.apart
            .values()
            .filter_map(|apart| apart.until)
            .min()
            .map(|until| until.saturating_duration_since(now))
    }

    /// What has come to rest is gathered in with the others of its paint, and what has gone is
    /// taken away. Gives how long it is until the next comes to rest.
    pub(crate) fn settle(&mut self) -> Option<Duration> {
        let now = Instant::now();
        let rested: Vec<Key> = self
            .apart
            .iter()
            .filter(|(_, apart)| apart.until.is_some_and(|until| until <= now))
            .map(|(key, _)| key.clone())
            .collect();
        if !rested.is_empty() {
            // Gathered first, and only then taken away: no frame is drawn without it.
            let apart: Vec<Apart> = rested
                .iter()
                .filter_map(|key| self.apart.remove(key))
                .collect();
            self.gather();
            for apart in &apart {
                self.let_go(apart);
            }
        }
        self.next_rest()
    }

    fn let_go(&self, apart: &Apart) {
        Self::take_out(&self.bodies, &apart.node);
        if let Some(shadow) = &apart.shadow {
            Self::take_out(&self.flat, shadow);
        }
    }

    /// Stands `body` in a node of its own. Where `from` is how it stood, it travels from that
    /// to how it now stands; where it is new and `rises`, it rises where it stands.
    #[allow(
        clippy::float_cmp,
        reason = "what a drawing gives is held against what the drawing before gave: the same number is the same"
    )]
    fn stand_apart(
        &mut self,
        body: &Body,
        from: Option<&Look>,
        until: Option<Instant>,
        tilt: f64,
        rises: bool,
    ) -> Result<()> {
        let look = &body.look;
        let (place, size, turn) = (
            vector(self.node_place(look)),
            vector(self.node_scale(look)),
            quaternion(turn_of(look)),
        );
        if let Some(apart) = self.apart.get_mut(&body.key) {
            // It is on its way already: it goes on from where it is to where it is now sent.
            let was = std::mem::replace(&mut apart.look, look.clone());
            apart.until = until;
            apart.going = false;
            let (node, shadow, material) = (
                apart.node.clone(),
                apart.shadow.clone(),
                apart.material.clone(),
            );
            // A way rises where it leads to another place, and not for a thing that grows
            // or turns where it stands.
            let how = straight_unless(was.place != look.place, look.travel);
            for node in std::iter::once(&node).chain(shadow.as_ref()) {
                self.send(node, place, size, turn, how)?;
            }
            if was.colour != look.colour {
                self.paint(&material, look, tilt)?;
            }
            return Ok(());
        }
        let stands = from.unwrap_or(look);
        let mesh = self.form_mesh(look)?;
        let material = self.stuff_of(stands)?;
        // What is seen through at either end of its way is laid over what stands behind it
        // all the way.
        if look.colour[3] < 1.0 || stands.colour[3] < 1.0 {
            material
                .cast::<b::ScenePbrMaterial>()?
                .SetAlphaMode(b::SceneAlphaMode::Blend)?;
        }
        let made = self.drawn(&self.bodies, &mesh, &material, 0)?;
        let casts = look.casts && look.colour[3] >= 1.0 && !self.around.contrast;
        let shadow = if casts {
            let shade = self.shade_stuff()?;
            Some(self.drawn(&self.flat, &mesh, &shade, 0)?.node)
        } else {
            None
        };
        // It begins as it stood, or flat at its foot where it is new, and travels from there.
        let (begins_at, begins_size) = if rises {
            let high = look.scale()[1] * self.unit;
            let mut at = self.node_place(look);
            at[1] -= high / 2.0;
            let mut size = self.node_scale(look);
            size[1] *= 0.001;
            (vector(at), vector(size))
        } else {
            (
                vector(self.node_place(stands)),
                vector(self.node_scale(stands)),
            )
        };
        for node in std::iter::once(&made.node).chain(shadow.as_ref()) {
            let transform = node.Transform()?;
            transform.SetTranslation(begins_at)?;
            transform.SetScale(begins_size)?;
            transform.SetOrientation(quaternion(turn_of(stands)))?;
        }
        // Where it stood otherwise, or rises, it travels from there to how it now stands.
        if from.is_some() || rises {
            // What rises where it is new goes straight up: only a way to another place rises.
            let how = straight_unless(!rises && stands.place != look.place, look.travel);
            for node in std::iter::once(&made.node).chain(shadow.as_ref()) {
                self.send(node, place, size, turn, how)?;
            }
            if stands.colour != look.colour {
                self.paint(&material, look, tilt)?;
            }
        }
        self.apart.insert(
            body.key.clone(),
            Apart {
                node: made.node,
                material,
                shadow,
                until,
                going: false,
                look: look.clone(),
            },
        );
        Ok(())
    }

    /// Has a solid that is no longer given sink away where it stood.
    fn sink(&mut self, key: &Key, look: &Look, until: Instant, tilt: f64) -> Result<()> {
        if !self.apart.contains_key(key) {
            let body = Body {
                key: key.clone(),
                look: look.clone(),
                press: None,
                pointed: None,
                thing: None,
                by_top: false,
                lift: crate::logic::lifted::Lift::STILL,
            };
            self.stand_apart(&body, None, Some(until), tilt, false)?;
        }
        let high = look.scale()[1] * self.unit;
        let mut at = self.node_place(look);
        at[1] -= high / 2.0;
        let mut size = self.node_scale(look);
        size[1] *= 0.001;
        let Some(apart) = self.apart.get_mut(key) else {
            return Ok(());
        };
        apart.until = Some(until);
        apart.going = true;
        let (node, shadow) = (apart.node.clone(), apart.shadow.clone());
        for node in std::iter::once(&node).chain(shadow.as_ref()) {
            // What sinks away goes straight down.
            self.send(
                node,
                vector(at),
                vector(size),
                quaternion(turn_of(look)),
                straight_unless(false, look.travel),
            )?;
        }
        Ok(())
    }

    /// Sends a node to a place, a size and a turn, by the compositor, as `how` says; at once
    /// where it says nothing or she has turned movement off.
    fn send(
        &self,
        node: &b::SceneNode,
        place: b::Vector3,
        size: b::Vector3,
        turn: b::Quaternion,
        how: Option<Travel>,
    ) -> Result<()> {
        let Some(how) = how.filter(|_| crate::windows::motion::shown()) else {
            let transform = node.Transform()?;
            transform.SetTranslation(place)?;
            transform.SetScale(size)?;
            return transform.SetOrientation(turn);
        };
        let transform: b::CompositionObject = node.Transform()?.cast()?;
        let c = &self.compositor;
        // A way that rises lifts the solid by so many units at its middle, and its shadow
        // with it, which is then seen to fall further from it.
        let up = b::Vector3 {
            X: 0.0,
            Y: float(self.unit),
            Z: 0.0,
        };
        moving::vector3_over(c, &transform, "Translation", place, how, up)?;
        moving::vector3(c, &transform, "Scale", size, how)?;
        moving::quaternion(c, &transform, "Orientation", turn, how)
    }

    /// Has a material's colour, and how much of it is seen, travel to that of `look`.
    fn paint(
        &self,
        material: &b::SceneMetallicRoughnessMaterial,
        look: &Look,
        tilt: f64,
    ) -> Result<()> {
        let object: b::CompositionObject = material.cast()?;
        let solid = look.colour[3].clamp(0.0, 1.0);
        if solid < 1.0 {
            material
                .cast::<b::ScenePbrMaterial>()?
                .SetAlphaMode(b::SceneAlphaMode::Blend)?;
        }
        let how = look.travel.filter(|_| crate::windows::motion::shown());
        if self.around.contrast || look.exact {
            let part = |part: f64| float(light(part) * solid / GLOWS);
            let to = b::Vector3 {
                X: part(look.colour[0]),
                Y: part(look.colour[1]),
                Z: part(look.colour[2]),
            };
            return match how {
                Some(how) => moving::vector3(&self.compositor, &object, "EmissiveFactor", to, how),
                None => material
                    .cast::<b::ScenePbrMaterial>()?
                    .SetEmissiveFactor(to),
            };
        }
        // While it travels the colour is reckoned for the tilt the camera has now; gathered in
        // at rest, it follows the tilt again.
        let part = |part: f64| float(light(part) * solid / up_takes(tilt));
        let to = b::Vector4 {
            X: part(look.colour[0]),
            Y: part(look.colour[1]),
            Z: part(look.colour[2]),
            W: float(solid),
        };
        if let Some(how) = how {
            return moving::vector4(&self.compositor, &object, "BaseColorFactor", to, how);
        }
        object.StopAnimation(&text("BaseColorFactor"))?;
        material.SetBaseColorFactor(to)
    }

    /// One solid where it stands, in effective pixels.
    fn stood_in<'a>(&self, look: &Look, mesh: &'a Mesh) -> Stood<'a> {
        Stood {
            mesh,
            scale: look.scale().map(|part| part * self.unit),
            turn: turn_of(look),
            place: self.node_place(look),
        }
    }

    fn forget_gathered(&mut self) {
        let gathered: Vec<(Stuff, Drawn)> =
            self.gathered.drain().chain(self.edges.drain()).collect();
        for (stuff, drawn) in gathered {
            Self::take_out(self.holds(stuff), &drawn.node);
        }
        if let Some(drawn) = self.shadow.take() {
            Self::take_out(&self.flat, &drawn.node);
        }
        self.shade = None;
    }

    /// Gathers the solids that stand still into one mesh for each paint, their shadows into
    /// one, and lays the ground and the lamps: each made again only where it differs.
    fn gather(&mut self) {
        let resting: Vec<Look> = self
            .standing
            .iter()
            .filter(|body| body.look.seen() && !self.apart.contains_key(&body.key))
            .map(|body| body.look.clone())
            .collect();
        let contrast = self.around.contrast;
        // The heights the floors lie at, the lowest first: each is laid a step above the one
        // beneath it, and the highest a step beneath where solids stand.
        let mut levels: Vec<f64> = resting
            .iter()
            .filter(|look| look.floor)
            .map(|look| look.place.1)
            .collect();
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        self.levels = levels.len();
        let mut by_stuff: HashMap<Stuff, Vec<&Look>> = HashMap::new();
        for look in &resting {
            by_stuff
                .entry(Stuff::of(look, contrast, &levels))
                .or_default()
                .push(look);
        }
        let gone: Vec<Stuff> = self
            .gathered
            .keys()
            .filter(|stuff| !by_stuff.contains_key(stuff))
            .copied()
            .collect();
        for stuff in gone {
            for drawn in [self.gathered.remove(&stuff), self.edges.remove(&stuff)]
                .into_iter()
                .flatten()
            {
                Self::take_out(self.holds(stuff), &drawn.node);
            }
        }
        for (stuff, looks) in &by_stuff {
            let gathered = if contrast {
                self.gather_lined(*stuff, looks)
            } else {
                self.gather_one(*stuff, looks)
            };
            if let Err(refused) = gathered {
                crate::windows::told::refused("the solids of a scene", &refused);
            }
        }
        let casters: Vec<&Look> = resting
            .iter()
            .filter(|look| look.casts && !look.floor && !contrast)
            .collect();
        if let Err(refused) = self.gather_shadow(&casters) {
            crate::windows::told::refused("the shadows of a scene", &refused);
        }
        if let Err(refused) = self.lay_ground() {
            crate::windows::told::refused("the ground of a scene", &refused);
        }
        if let Err(refused) = self.light_lamps() {
            crate::windows::told::refused("the lamps of a scene", &refused);
        }
    }

    /// What a gathering is made of, as one number: where it is the same again, nothing is
    /// made again.
    fn made_of(looks: &[&Look]) -> u64 {
        let mut hasher = DefaultHasher::new();
        for look in looks {
            Shape::of(&look.form).hash(&mut hasher);
            let (wide, high, deep) = look.form.room();
            for part in [
                wide,
                high,
                deep,
                look.size,
                look.place.0,
                look.place.1,
                look.place.2,
            ] {
                part.to_bits().hash(&mut hasher);
            }
            for part in look.turn {
                part.to_bits().hash(&mut hasher);
            }
        }
        // Never nought, which is what nothing was made of.
        hasher.finish() | 1
    }

    /// The solids of `looks` as one mesh. Where `flat` gives a height, in effective pixels,
    /// each is laid flat at it: a floor.
    fn gathering(&mut self, looks: &[&Look], flat: Option<f64>) -> Mesh {
        let forms: Vec<Rc<Mesh>> = looks.iter().map(|look| self.form(look).1).collect();
        let stood: Vec<Stood<'_>> = looks
            .iter()
            .zip(&forms)
            .map(|(look, mesh)| {
                let mut stood = self.stood_in(look, mesh);
                if let Some(height) = flat {
                    stood.scale[1] = 0.0;
                    stood.place[1] = height;
                }
                stood
            })
            .collect();
        gathered::gathered(&stood)
    }

    /// What holds the things of `stuff`: the ground's node for a floor, the bodies' for what
    /// stands.
    const fn holds(&self, stuff: Stuff) -> &b::SceneNode {
        if stuff.level.is_some() {
            &self.grounds
        } else {
            &self.bodies
        }
    }

    /// How far beneath where solids stand the floors of the level `level` lie, in effective
    /// pixels.
    #[allow(
        clippy::cast_precision_loss,
        reason = "a scene has a handful of floors one over the other"
    )]
    fn floor_at(&self, level: usize) -> f64 {
        -BETWEEN * self.levels.saturating_sub(level) as f64
    }

    fn gather_one(&mut self, stuff: Stuff, looks: &[&Look]) -> Result<()> {
        // A floor is made again where the height it is laid at is another.
        let laid = stuff
            .level
            .map_or(0, |level| self.floor_at(level).to_bits());
        let made_of = Self::made_of(looks) ^ laid;
        if self
            .gathered
            .get(&stuff)
            .is_some_and(|drawn| drawn.made_of == made_of)
        {
            return Ok(());
        }
        let whole = self.gathering(looks, stuff.level.map(|level| self.floor_at(level)));
        let mesh = scene_mesh(&self.compositor, &whole, 1.0)?;
        if let Some(drawn) = self.gathered.get_mut(&stuff) {
            // A mesh filled a second time draws nothing: a new one takes its place.
            drawn.part.SetMesh(&mesh)?;
            drawn.made_of = made_of;
            return Ok(());
        }
        let Some(first) = looks.first() else {
            return Ok(());
        };
        let material = self.stuff_of(first)?;
        let drawn = self.drawn(self.holds(stuff), &mesh, &material, made_of)?;
        self.gathered.insert(stuff, drawn);
        Ok(())
    }

    /// One solid as a line drawing, in the scene's units about its own place.
    fn lined_of(&mut self, look: &Look) -> Lined {
        let line = Line {
            thick: self.around.line,
            proud: PROUD / self.unit,
            filled: look.edge.is_some_and(|(_, lines)| lines == Lines::Filled),
        };
        if look.edge.is_some_and(|(_, lines)| lines == Lines::Hollow) {
            // The form at its own size, about its own place.
            let (_, mesh) = self.form(look);
            return lined::hollow(&lined::sized(&mesh, look.scale()), line);
        }
        let (wide, high, deep) = look.form.room();
        let (wide, high, deep) = (wide * look.size, high * look.size, deep * look.size);
        let mut lined = match &look.form {
            Form::Block(..) | Form::Eased(..) => lined::block([wide, high, deep], line),
            Form::Cylinder(..) => lined::cylinder(wide / 2.0, high, ROUND, line),
            Form::Ring(outer, inner, _) => {
                let (outer, inner) = (wide / 2.0, if *outer > 0.0 { inner / outer } else { 0.0 });
                let inner = if inner.is_finite() {
                    inner.clamp(0.0, 0.999)
                } else {
                    0.0
                };
                lined::ring(outer, outer * inner, high, ROUND, line)
            }
            Form::Prism(outline, _) => {
                let sized: Vec<(f64, f64)> = outline
                    .iter()
                    .map(|(right, towards)| (right * look.size, towards * look.size))
                    .collect();
                lined::prism(&sized, high, line)
            }
            Form::Ball(_) => lined::rounded(
                lined::sized(&solid::ball(ROUND), [wide / 2.0, high / 2.0, deep / 2.0]),
                line,
            ),
            Form::Cone(..) => lined::rounded(
                lined::sized(&solid::cone(ROUND), [wide / 2.0, high, deep / 2.0]),
                line,
            ),
            Form::Mesh(mesh) => lined::rounded(lined::sized(&mesh.0, [look.size; 3]), line),
        };
        // Laid flat, the outline about a round body lies on the body: such a floor is its
        // fill alone.
        if look.floor && matches!(look.form, Form::Ball(_) | Form::Cone(..) | Form::Mesh(_)) {
            lined.lines = Mesh::default();
        }
        lined
    }

    /// The solids of one paint as a line drawing: what is of the fill's colour as one mesh,
    /// and what is of the line's as another.
    fn gather_lined(&mut self, stuff: Stuff, looks: &[&Look]) -> Result<()> {
        let flat = stuff.level.map(|level| self.floor_at(level));
        let laid = flat.map_or(0, f64::to_bits);
        let made_of = Self::made_of(looks) ^ laid ^ self.around.line.to_bits().rotate_left(17);
        if self
            .gathered
            .get(&stuff)
            .or_else(|| self.edges.get(&stuff))
            .is_some_and(|drawn| drawn.made_of == made_of)
        {
            return Ok(());
        }
        let Some(first) = looks.first() else {
            return Ok(());
        };
        let drawings: Vec<Lined> = looks.iter().map(|look| self.lined_of(look)).collect();
        let stood = |pick: fn(&Lined) -> &Mesh, over: f64| {
            let stood: Vec<Stood<'_>> = looks
                .iter()
                .zip(&drawings)
                .map(|(look, drawing)| {
                    let mut stood = Stood {
                        mesh: pick(drawing),
                        scale: [self.unit; 3],
                        turn: turn_of(look),
                        place: self.node_place(look),
                    };
                    if let Some(height) = flat {
                        stood.scale[1] = 0.0;
                        stood.place[1] = height + over;
                    }
                    stood
                })
                .collect();
            gathered::gathered(&stood)
        };
        let line_colour = first.edge.map_or(first.colour, |(edge, _)| edge);
        let parts = [
            (stood(|drawing| &drawing.fill, OVER), first.colour, false),
            (stood(|drawing| &drawing.lines, 0.0), line_colour, true),
        ];
        for (whole, colour, edge) in parts {
            let held = if edge {
                self.edges.remove(&stuff)
            } else {
                self.gathered.remove(&stuff)
            };
            if whole.order.is_empty() {
                // Nothing of this colour: a thing too thin for a skin is a line whole.
                if let Some(drawn) = held {
                    Self::take_out(self.holds(stuff), &drawn.node);
                }
                continue;
            }
            let mesh = scene_mesh(&self.compositor, &whole, 1.0)?;
            let drawn = if let Some(mut drawn) = held {
                // A mesh filled a second time draws nothing: a new one takes its place.
                drawn.part.SetMesh(&mesh)?;
                drawn.made_of = made_of;
                drawn
            } else {
                let material = self.unlit_stuff([colour[0], colour[1], colour[2], 1.0])?;
                self.drawn(self.holds(stuff), &mesh, &material, made_of)?
            };
            if edge {
                self.edges.insert(stuff, drawn);
            } else {
                self.gathered.insert(stuff, drawn);
            }
        }
        Ok(())
    }

    fn gather_shadow(&mut self, casters: &[&Look]) -> Result<()> {
        if casters.is_empty() {
            if let Some(drawn) = self.shadow.take() {
                Self::take_out(&self.flat, &drawn.node);
            }
            return Ok(());
        }
        let shade = self.shade_stuff()?;
        let made_of = Self::made_of(casters);
        if let Some(drawn) = &self.shadow {
            drawn.part.SetMaterial(&shade)?;
            if drawn.made_of == made_of {
                return Ok(());
            }
        }
        let whole = self.gathering(casters, None);
        let mesh = scene_mesh(&self.compositor, &whole, 1.0)?;
        if let Some(drawn) = self.shadow.as_mut() {
            drawn.part.SetMesh(&mesh)?;
            drawn.made_of = made_of;
        } else {
            self.shadow = Some(self.drawn(&self.flat, &mesh, &shade, made_of)?);
        }
        Ok(())
    }

    /// The ground: a sheet that reaches a unit beyond whatever stands on it.
    fn lay_ground(&mut self) -> Result<()> {
        let Some(colour) = self.around.ground.filter(|_| !self.standing.is_empty()) else {
            if let Some(drawn) = self.ground.take() {
                Self::take_out(&self.grounds, &drawn.node);
            }
            return Ok(());
        };
        let (mut least, mut most) = (
            (f64::INFINITY, f64::INFINITY),
            (f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for body in &self.standing {
            let (right, _, towards) = body.look.reach();
            let middle = body.look.middle();
            least = (
                least.0.min(middle.0 - right - 1.0),
                least.1.min(middle.2 - towards - 1.0),
            );
            most = (
                most.0.max(middle.0 + right + 1.0),
                most.1.max(middle.2 + towards + 1.0),
            );
        }
        // Beneath the lowest floor.
        let beneath = BENEATH - self.floor_at(0);
        let mut hasher = DefaultHasher::new();
        for part in [
            least.0, least.1, most.0, most.1, colour[0], colour[1], colour[2], beneath,
        ] {
            part.to_bits().hash(&mut hasher);
        }
        let made_of = hasher.finish() | 1;
        if self
            .ground
            .as_ref()
            .is_some_and(|drawn| drawn.made_of == made_of)
        {
            return Ok(());
        }
        if let Some(drawn) = self.ground.take() {
            Self::take_out(&self.grounds, &drawn.node);
        }
        let mesh = scene_mesh(&self.compositor, &sheet(least, most), self.unit)?;
        let material = self.unlit_stuff([colour[0], colour[1], colour[2], 1.0])?;
        let drawn = self.drawn(&self.grounds, &mesh, &material, made_of)?;
        drawn.node.Transform()?.SetTranslation(b::Vector3 {
            X: 0.0,
            Y: float(-beneath),
            Z: 0.0,
        })?;
        self.ground = Some(drawn);
        Ok(())
    }

    /// The form of a light, made once: a disc that fades to its rim, and under a contrast
    /// theme a ring about what calls, in one flat colour.
    fn light_mesh(&mut self) -> Result<b::SceneMesh> {
        let contrast = self.around.contrast;
        let held = if contrast { &self.ring } else { &self.light };
        if let Some(mesh) = held {
            return Ok(mesh.clone());
        }
        let form = if contrast { rim() } else { glow() };
        let mesh = scene_mesh(&self.compositor, &form, 1.0)?;
        if contrast {
            self.ring = Some(mesh.clone());
        } else {
            self.light = Some(mesh.clone());
        }
        Ok(mesh)
    }

    /// A light on the ground for each lamp a drawing gives. One that was lit already goes to
    /// where it now lies and to what it is now drawn in; a new one comes up from nothing, and
    /// one that is gone goes out.
    fn light_lamps(&mut self) -> Result<()> {
        let lamps = Rc::clone(&self.lamps);
        let contrast = self.around.contrast;
        let wanted: HashMap<&Key, &Lamp> = lamps.iter().map(|lamp| (&lamp.key, lamp)).collect();
        let out: Vec<Key> = self
            .lit
            .keys()
            .filter(|key| !wanted.contains_key(*key))
            .cloned()
            .collect();
        for key in out {
            if let Some(lit) = self.lit.remove(&key) {
                Self::take_out(&self.lamps_node, &lit.node);
            }
        }
        let moves = crate::windows::motion::shown() && self.stood && !contrast;
        for lamp in wanted.values() {
            // A light fades to nothing at its rim and is seen as far as some three fifths of
            // the way out. The ring it is under a contrast theme stands there, so that it goes
            // round what calls and not round its neighbours.
            let seen = if contrast { 0.62 } else { 1.0 };
            let reach = (
                lamp.reach.0 * self.unit * seen,
                lamp.reach.1 * self.unit * seen,
            );
            let at = [lamp.at.0 * self.unit, 0.4, lamp.at.1 * self.unit];
            let colour = lamp.colour;
            let made_of = [
                colour[0], colour[1], colour[2], colour[3], reach.0, reach.1, at[0], at[2], 0.0,
            ]
            .map(f64::to_bits);
            let full = vector([reach.0, 1.0, reach.1]);
            let how = lamp.travel.filter(|_| moves);
            if let Some(lit) = self.lit.get_mut(&lamp.key) {
                if lit.made_of == made_of {
                    continue;
                }
                lit.made_of = made_of;
                // It goes to where it now lies, and to what it is now drawn in.
                let solid = colour[3].clamp(0.0, 1.0);
                let part = |part: f64| float(light(part) * solid / GLOWS);
                let glows = b::Vector3 {
                    X: part(colour[0]),
                    Y: part(colour[1]),
                    Z: part(colour[2]),
                };
                let covers = b::Vector4 {
                    X: 0.0,
                    Y: 0.0,
                    Z: 0.0,
                    W: float(solid),
                };
                let transform = lit.node.Transform()?;
                let stuff: b::CompositionObject = lit.material.cast()?;
                if let Some(how) = how {
                    let c = &self.compositor;
                    let placed: b::CompositionObject = transform.cast()?;
                    moving::vector3(c, &placed, "Translation", vector(at), how)?;
                    moving::vector3(c, &placed, "Scale", full, how)?;
                    moving::vector3(c, &stuff, "EmissiveFactor", glows, how)?;
                    moving::vector4(c, &stuff, "BaseColorFactor", covers, how)?;
                } else {
                    transform.SetTranslation(vector(at))?;
                    transform.SetScale(full)?;
                    stuff.StopAnimation(&text("EmissiveFactor"))?;
                    stuff.StopAnimation(&text("BaseColorFactor"))?;
                    lit.material
                        .cast::<b::ScenePbrMaterial>()?
                        .SetEmissiveFactor(glows)?;
                    lit.material.SetBaseColorFactor(covers)?;
                }
                continue;
            }
            let mesh = self.light_mesh()?;
            let material = self.unlit_stuff(colour)?;
            if !contrast {
                // A light is as solid as its colour says at its middle and fades to its rim
                // by its corners, which are laid over what is beneath.
                material
                    .cast::<b::ScenePbrMaterial>()?
                    .SetAlphaMode(b::SceneAlphaMode::Blend)?;
            }
            let drawn = self.drawn(&self.lamps_node, &mesh, &material, 0)?;
            let transform = drawn.node.Transform()?;
            transform.SetTranslation(vector(at))?;
            // A new one comes up from nothing.
            if let Some(how) = how {
                transform.SetScale(vector([0.0, 1.0, 0.0]))?;
                moving::vector3(&self.compositor, &transform.cast()?, "Scale", full, how)?;
            } else {
                transform.SetScale(full)?;
            }
            self.lit.insert(
                lamp.key.clone(),
                Lit {
                    node: drawn.node,
                    material,
                    made_of,
                },
            );
        }
        Ok(())
    }

    // ----- Her pointer.

    /// The solid her press on `ray` falls on, in the scene's units: its place among those
    /// that stand. A solid that takes no press still hides what stands behind it; a part of
    /// the ground that takes none lies on the ground beneath it, and her press is that
    /// ground's ([`pressed`](crate::logic::solid::pressed)).
    pub(crate) fn under(&mut self, ray: &Ray) -> Option<usize> {
        let looks: Vec<(Look, bool, bool)> = self
            .standing
            .iter()
            .map(|body| (body.look.clone(), body.by_top, body.press.is_some()))
            .collect();
        let mut met: Vec<(f64, bool, bool)> = Vec::with_capacity(looks.len());
        for (look, by_top, takes) in &looks {
            let (_, mesh) = self.form(look);
            let stood = Stood {
                mesh: &mesh,
                scale: look.scale(),
                turn: turn_of(look),
                place: [look.place.0, look.place.1, look.place.2],
            };
            let far = if *by_top {
                stood.met_on_top_by(ray)
            } else {
                stood.met_by(ray)
            };
            met.push((far.unwrap_or(f64::INFINITY), look.floor, *takes));
        }
        crate::logic::solid::pressed(met)
    }

    /// What tells the thing the solid at `number` is, or is a part of, from every other thing
    /// of the scene.
    pub(crate) fn thing_of(&self, number: usize) -> u64 {
        let mut hasher = DefaultHasher::new();
        if let Some(body) = self.standing.get(number) {
            body.thing.as_ref().unwrap_or(&body.key).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// What her press on the solid at `number` does.
    pub(crate) fn press_of(&self, number: usize) -> Option<Rc<dyn Fn()>> {
        self.standing
            .get(number)
            .and_then(|body| body.press.clone())
    }

    /// What is told that her pointer rests on the thing the solid at `number` is, or is a part
    /// of.
    pub(crate) fn pointed_of(&self, number: usize) -> Option<Rc<dyn Fn(bool)>> {
        self.standing
            .get(number)
            .and_then(|body| body.pointed.clone())
    }

    /// Marks the thing the solid at `number` is, or is a part of, as the one her pointer
    /// stands on, and unmarks the one it stood on: a light sheet over each solid of it, a hair
    /// larger than the solid is.
    pub(crate) fn point_at(&mut self, number: Option<usize>) {
        let thing = number
            .and_then(|number| self.standing.get(number))
            .map(|body| body.thing.clone().unwrap_or_else(|| body.key.clone()));
        if thing.as_ref() == self.mark.as_ref().map(|(key, _)| key) {
            return;
        }
        if let Some((_, nodes)) = self.mark.take() {
            for node in &nodes {
                Self::take_out(&self.bodies, node);
            }
        }
        let Some(thing) = thing else {
            return;
        };
        let looks: Vec<Look> = self
            .standing
            .iter()
            .filter(|body| body.thing.as_ref().unwrap_or(&body.key) == &thing && body.look.seen())
            .map(|body| body.look.clone())
            .collect();
        let mut nodes = Vec::new();
        for look in looks {
            let marked = (|| -> Result<b::SceneNode> {
                let mesh = self.form_mesh(&look)?;
                let material = self.unlit_stuff(self.around.mark)?;
                let drawn = self.drawn(&self.bodies, &mesh, &material, 0)?;
                let transform = drawn.node.Transform()?;
                transform.SetTranslation(vector(self.node_place(&look)))?;
                transform.SetScale(vector(self.node_scale(&look).map(|part| part * 1.012)))?;
                transform.SetOrientation(quaternion(turn_of(&look)))?;
                Ok(drawn.node)
            })();
            match marked {
                Ok(node) => nodes.push(node),
                Err(refused) => {
                    crate::windows::told::refused("a solid under her pointer", &refused);
                }
            }
        }
        self.mark = Some((thing, nodes));
    }

    /// Takes every node out of what holds it: called before the scene is let go.
    pub(crate) fn take_down(&mut self) {
        self.forget_gathered();
        for (_, apart) in std::mem::take(&mut self.apart) {
            self.let_go(&apart);
        }
        for (_, Lit { node, .. }) in std::mem::take(&mut self.lit) {
            Self::take_out(&self.lamps_node, &node);
        }
        if let Some(node) = self.pulled.take() {
            Self::take_out(&self.lamps_node, &node);
        }
        if let Some((_, nodes)) = self.mark.take() {
            for node in &nodes {
                Self::take_out(&self.bodies, node);
            }
        }
        if let Some(drawn) = self.ground.take() {
            Self::take_out(&self.grounds, &drawn.node);
        }
        let (outer, middle) = &self.laid;
        Self::take_out(middle, &self.flat);
        Self::take_out(outer, middle);
    }
}
