//! A scene's solids as a renderer of Pamba's own draws them: the light that falls on a scene,
//! each solid as corners that carry their own paint, how a point of the scene comes to stand
//! on the glass, and the curve by which light becomes what a screen shows. The rules, with no
//! platform in them.
//!
//! **Light is reckoned as light.** A paint is turned from what a screen holds into how much
//! light it gives back, everything that falls on it is added there, and one curve turns the
//! sum back into what a screen shows. So two lamps on one cloth are brighter than one and a
//! cloth under a lamp never goes flat white; and a thing may be brighter than white, which a
//! screen shows as a glow about it.
//!
//! A scene's own measure has its first axis to her right, its second up and its third towards
//! her. A matrix is written as [`scene`](super::scene) writes one: row by row, applied to a
//! point written as a row.

use super::gathered::{Turn, turned};
use super::scene::{Matrix, Seen};
use super::solid::{Mesh, Point};

/// How many numbers a corner is: where it stands (three), the way its surface looks there
/// (three), and the light it gives back with how solid it is (four).
pub const CORNER: usize = 10;

/// The light that falls on a scene: one light that has a place in the sky and throws shade,
/// the sky itself, and how the sum is shown.
///
/// Every colour here is light, not what a screen holds: red, green and blue from nought, with
/// one as much as a white paint gives back in full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The way to the light that throws shade, from anywhere in the scene: to her right, up,
    /// and towards her. Its length is not asked.
    pub towards: Point,
    /// What that light gives a face that looks straight at it.
    pub key: Point,
    /// What the sky gives a face that looks up, and one that looks down: a face between the
    /// two takes of each by how far it looks up.
    pub above: Point,
    pub below: Point,
    /// How much of what its lamps give a scene takes: by day a lamp is nearly lost in the
    /// sun, by night it is the light there is.
    pub lamps: f64,
    /// How many times the sum is taken before the curve: a dim scene is opened up, as an eye
    /// does by night.
    pub exposure: f64,
    /// How much of the way from light to what a screen shows is a film's curve, which rises
    /// steeply from the dark and bends over towards white: all of it at one, where a lamp
    /// on a cloth never goes flat white and nothing dim is lost. At nought the sum is shown
    /// as it is reckoned, so that a paint in a white light of one stands in exactly the
    /// colour the program gave it: for a place drawn in paints that were chosen as they are
    /// to be seen.
    pub film: f64,
}

impl Light {
    /// Open daylight, as a scene has it that says nothing: the day's own light, opened up so
    /// far that a face which looks up stands near the colour the program gave it.
    pub const OPEN: Self = Self {
        exposure: 1.25,
        ..Self::DAY
    };

    /// A clear day: a warm sun high at her left that throws firm shade, under a pale sky.
    pub const DAY: Self = Self {
        towards: [-0.55, 0.78, 0.42],
        key: [1.050, 0.923, 0.752],
        above: [0.298, 0.342, 0.424],
        below: [0.232, 0.187, 0.121],
        lamps: 0.18,
        exposure: 1.0,
        film: 1.0,
    };

    /// A night: a faint cool light from high up, a dark sky, and the lamps.
    pub const NIGHT: Self = Self {
        towards: [-0.38, 0.86, 0.30],
        key: [0.095, 0.124, 0.204],
        above: [0.011, 0.018, 0.044],
        below: [0.001, 0.001, 0.002],
        lamps: 1.0,
        exposure: 1.12,
        film: 1.0,
    };

    /// The light `share` of the way from this one to `other`: every part of it goes evenly,
    /// so an hour can be pulled from day to night.
    #[must_use]
    pub fn toward(&self, other: &Self, share: f64) -> Self {
        if share.is_nan() || share <= 0.0 {
            return *self;
        }
        if share >= 1.0 {
            return *other;
        }
        let mix = |from: f64, to: f64| from + (to - from) * share;
        let mixed = |from: Point, to: Point| between(from, to, share);
        Self {
            towards: mixed(self.towards, other.towards),
            key: mixed(self.key, other.key),
            above: mixed(self.above, other.above),
            below: mixed(self.below, other.below),
            lamps: mix(self.lamps, other.lamps),
            exposure: mix(self.exposure, other.exposure),
            film: mix(self.film, other.film),
        }
    }
}

impl Default for Light {
    fn default() -> Self {
        Self::OPEN
    }
}

/// How much light a part of a colour gives back, from what a screen holds of it.
#[must_use]
pub fn light(held: f64) -> f64 {
    let held = if held.is_finite() {
        held.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if held <= 0.040_45 {
        held / 12.92
    } else {
        ((held + 0.055) / 1.055).powf(2.4)
    }
}

/// The point `share` of the way from `from` to `to`.
fn between(from: Point, to: Point, share: f64) -> Point {
    let mut made = from;
    for (made, to) in made.iter_mut().zip(to) {
        *made += (to - *made) * share;
    }
    made
}

/// How much of the sum goes into the curve at an exposure of one.
const TAKEN: f64 = 0.6;

/// What a screen shows of light `of`, at `exposure`: the curve every corner of a scene goes
/// through. It rises steeply from the dark, so that a dim room is read, and bends over
/// towards white, which it nears and never reaches.
#[must_use]
pub fn shown(of: f64, exposure: f64) -> f64 {
    let x = (of * exposure * TAKEN).max(0.0);
    let bent = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    bent.clamp(0.0, 1.0).powf(1.0 / 2.2)
}

/// The light that a screen shows as `held`, at `exposure`: what [`shown`] turns back into
/// `held`. A thing that is to stand in exactly its colour is given this much light.
#[must_use]
pub fn unshown(held: f64, exposure: f64) -> f64 {
    let held = if held.is_finite() {
        held.clamp(0.0, 0.999)
    } else {
        0.0
    };
    let bent = held.powf(2.2);
    // The curve solved for what goes into it: the greater root of a square.
    let (a, b, c) = (2.51 - 2.43 * bent, 0.03 - 0.59 * bent, -0.14 * bent);
    let x = (-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a);
    x / (exposure.max(1e-6) * TAKEN)
}

/// What a screen holds of light `of` shown as it is reckoned, at `exposure`: what [`light`]
/// turns back into the same light, and never more than white.
#[must_use]
pub fn plain(of: f64, exposure: f64) -> f64 {
    let x = if of.is_finite() {
        (of * exposure).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// What a screen shows of light `of`, at `exposure`, where `film` of the way from light to
/// what a screen shows is a film's curve ([`Light::film`]).
#[must_use]
pub fn shown_by(of: f64, exposure: f64, film: f64) -> f64 {
    let film = if film.is_finite() {
        film.clamp(0.0, 1.0)
    } else {
        1.0
    };
    plain(of, exposure) * (1.0 - film) + shown(of, exposure) * film
}

/// The light that a screen shows as `held`, at `exposure`, under a light whose curve is `film`
/// a film's: what [`shown_by`] turns back into `held`, exactly where the curve is all a
/// film's or none of it, and by the nearer of the two between them (a light is between
/// them only while one becomes another).
#[must_use]
pub fn unshown_by(held: f64, exposure: f64, film: f64) -> f64 {
    if film >= 0.5 {
        unshown(held, exposure)
    } else {
        light(held) / exposure.max(1e-6)
    }
}

/// The colour a face that looks up shows in open ground under `light`, where its paint is
/// `colour` as a screen holds it: what a renderer that cannot light a scene paints a thing
/// in, so that a place said in the day's paints is still dim by night. How solid the paint
/// is stays as it was.
#[must_use]
pub fn stood_in(colour: [f64; 4], of: &Light) -> [f64; 4] {
    let [_, up, _] = super::solid::unit(of.towards);
    let mut shown_as = colour;
    for (held, (key, above)) in shown_as.iter_mut().zip(of.key.into_iter().zip(of.above)) {
        *held = shown_by(
            light(*held) * (key * up.max(0.0) + above),
            of.exposure,
            of.film,
        );
    }
    let [red, green, blue, _] = shown_as;
    let [.., solid] = colour;
    [red, green, blue, solid]
}

/// How a solid's paint is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    /// The scene's light falls on it.
    Light,
    /// No light falls on it, and it stands in exactly its colour, under a light whose curve
    /// is this much a film's ([`Light::film`]).
    Exactly(f64),
    /// No light falls on it, and it gives this many times the light that shows exactly its
    /// colour: at once it stands in exactly its colour, and at more it is brighter than
    /// white. Under a light whose curve is the second number a film's.
    Glows(f64, f64),
}

/// How a solid stands at one moment: how large, how turned, where, and in what paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub scale: Point,
    pub turn: Turn,
    pub place: Point,
    /// Its paint as a screen holds it, and how solid it is.
    pub colour: [f64; 4],
}

impl Stands {
    /// How it stands `share` of the way to standing as `other` does: its size, its place and
    /// its paint go evenly, its turn the shorter way round, and the way of its place rises
    /// `over` at its middle, as a thing lifted over others is carried.
    #[must_use]
    pub fn toward(&self, other: &Self, share: f64, over: f64) -> Self {
        if share.is_nan() || share <= 0.0 {
            return *self;
        }
        if share >= 1.0 {
            return *other;
        }
        let [right, up, towards] = between(self.place, other.place, share);
        // The shorter way round: a turn and its opposite number are the same turn.
        let along: f64 = self
            .turn
            .iter()
            .zip(other.turn)
            .map(|(one, other)| one * other)
            .sum();
        let way = if along < 0.0 { -1.0 } else { 1.0 };
        let mut turn = self.turn;
        for (turn, to) in turn.iter_mut().zip(other.turn) {
            *turn += (to * way - *turn) * share;
        }
        let long = turn.iter().map(|part| part * part).sum::<f64>().sqrt();
        let turn = if long > 1e-9 {
            turn.map(|part| part / long)
        } else {
            other.turn
        };
        let mut colour = self.colour;
        for (colour, to) in colour.iter_mut().zip(other.colour) {
            *colour += (to - *colour) * share;
        }
        Self {
            scale: between(self.scale, other.scale, share),
            turn,
            place: [right, up + over * 4.0 * share * (1.0 - share), towards],
            colour,
        }
    }
}

/// What a corner painted in `colour` carries to the chip, as `takes` says the paint is taken:
/// the light the paint gives back where light falls on it, or the light that shows exactly
/// the colour, so many times over where it glows.
#[must_use]
pub fn given(colour: [f64; 4], takes: Takes) -> Point {
    let [red, green, blue, _] = colour;
    match takes {
        Takes::Light => [light(red), light(green), light(blue)],
        Takes::Exactly(film) => [
            unshown_by(red, 1.0, film),
            unshown_by(green, 1.0, film),
            unshown_by(blue, 1.0, film),
        ],
        Takes::Glows(times, film) => {
            let times = if times.is_finite() {
                times.max(0.0)
            } else {
                1.0
            };
            [
                unshown_by(red, 1.0, film) * times,
                unshown_by(green, 1.0, film) * times,
                unshown_by(blue, 1.0, film) * times,
            ]
        }
    }
}

/// Adds one solid to `corners` and `order`: `mesh` as large, turned, placed and painted as
/// `stands` says, each corner tinted as the mesh says.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a graphics chip holds its numbers as floats"
)]
pub fn stand(
    corners: &mut Vec<f32>,
    order: &mut Vec<u32>,
    mesh: &Mesh,
    stands: &Stands,
    takes: Takes,
) {
    let Stands {
        scale,
        turn,
        place,
        colour,
    } = *stands;
    let first = u32::try_from(corners.len() / CORNER).unwrap_or(u32::MAX);
    let [.., solid] = colour;
    let paint = given(colour, takes);
    // A face keeps its direction under a scale only if the direction is scaled by the
    // inverse: a flat disc's rim does not look outwards as a ball's does.
    let inverse = scale.map(|by| if by.abs() > 1e-9 { 1.0 / by } else { 0.0 });
    let scaled = |of: Point, by: Point| {
        let mut made = of;
        for (made, by) in made.iter_mut().zip(by) {
            *made *= by;
        }
        made
    };
    // What takes no light looks nowhere: a renderer gives such a corner exactly the light it
    // carries, and lights only a corner that looks some way. (Until this was so, a solid said
    // to stand in exactly its paint was lit like any other, and stood near its paint only
    // while the scene's light was near white: under a night it went as dim as its floor.)
    let lit = matches!(takes, Takes::Light);
    for (number, at) in mesh.points.iter().enumerate() {
        let stood = turned(turn, scaled(*at, scale));
        let looks = if lit {
            let looks = mesh.normals.get(number).copied().unwrap_or([0.0, 1.0, 0.0]);
            super::solid::unit(turned(turn, scaled(looks, inverse)))
        } else {
            [0.0; 3]
        };
        let tint = mesh.tints.get(number).copied().unwrap_or([1.0; 4]);
        let [tinted_red, tinted_green, tinted_blue, tinted_solid] = tint;
        let [lit_red, lit_green, lit_blue] = paint;
        corners.extend(
            place
                .into_iter()
                .zip(stood)
                .map(|(place, stood)| place + stood)
                .chain(looks)
                .chain([
                    lit_red * tinted_red,
                    lit_green * tinted_green,
                    lit_blue * tinted_blue,
                    solid * tinted_solid,
                ])
                .map(|part| part as f32),
        );
    }
    order.extend(mesh.order.iter().map(|corner| corner.saturating_add(first)));
}

/// The matrix by which a renderer draws a point of the scene, in the scene's own units, into
/// the room a scene stands in, `room` effective pixels wide and high: across from minus one at
/// the room's left to one at its right, up from minus one at its foot to one at its head, and
/// in depth from nought at what stands nearest to her to one at what stands furthest, between
/// the two corners `least` and `most` that hold everything the scene has.
///
/// It is [`Seen::glass`] carried on, so a solid is drawn where a flat thing of the same scene
/// is placed, and where a press is reckoned to fall.
#[must_use]
pub fn drawn_by(seen: &Seen, room: (f64, f64), least: Point, most: Point) -> Matrix {
    let glass = seen.glass();
    // How near and how far the scene's own room stands, as the camera has turned it.
    let mut near = f64::NEG_INFINITY;
    let mut far = f64::INFINITY;
    let [lx, ly, lz] = least;
    let [mx, my, mz] = most;
    for x in [lx, mx] {
        for y in [ly, my] {
            for z in [lz, mz] {
                let towards = cell(&glass, 0, 2) * x
                    + cell(&glass, 1, 2) * y
                    + cell(&glass, 2, 2) * z
                    + cell(&glass, 3, 2);
                if towards.is_finite() {
                    near = near.max(towards);
                    far = far.min(towards);
                }
            }
        }
    }
    if !near.is_finite() || !far.is_finite() {
        (near, far) = (1.0, -1.0);
    }
    // A little room about both, and never nearer than her eye.
    let deep = (near - far).max(1.0);
    let narrows = seen.narrows();
    let (mut near, far) = (near + deep * 0.02 + 1.0, far - deep * 0.02 - 1.0);
    if narrows < 0.0 {
        near = near.min(-0.92 / narrows);
    }
    let across = 2.0 / room.0.max(1.0);
    let down = 2.0 / room.1.max(1.0);
    // Depth is nought at `near` and one at `far` once divided by how the far narrows.
    let by = (1.0 + narrows * far) / (far - near);
    let depth = [
        [across, 0.0, 0.0, 0.0],
        [0.0, -down, 0.0, 0.0],
        [0.0, 0.0, by, narrows],
        [0.0, 0.0, -by * near, 1.0],
    ];
    and(&glass, &depth)
}

/// The matrix by which the light that throws shade sees the scene: everything between the
/// corners `least` and `most` from where the light stands, with nothing narrowing, across and
/// up from minus one to one and in depth from nought, nearest the light, to one.
#[must_use]
pub fn seen_by_light(towards: Point, least: Point, most: Point) -> Matrix {
    let forward = super::solid::unit(towards);
    // Two ways across the light's own sight: one level, one up it.
    let [fx, fy, fz] = forward;
    let level = if fx.abs() < 1e-6 && fz.abs() < 1e-6 {
        [1.0, 0.0, 0.0]
    } else {
        super::solid::unit([fz, 0.0, -fx])
    };
    let [sx, sy, sz] = level;
    let up = [fy * sz - fz * sy, fz * sx - fx * sz, fx * sy - fy * sx];
    let along =
        |axis: Point, at: Point| -> f64 { axis.iter().zip(at).map(|(axis, at)| axis * at).sum() };
    let mut reach = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    let [lx, ly, lz] = least;
    let [mx, my, mz] = most;
    for x in [lx, mx] {
        for y in [ly, my] {
            for z in [lz, mz] {
                for (axis, held) in [level, up, forward].into_iter().zip(&mut reach) {
                    let at = along(axis, [x, y, z]);
                    *held = (held.0.min(at), held.1.max(at));
                }
            }
        }
    }
    let [(left, right), (foot, head), (back, front)] = reach;
    let span = |least: f64, most: f64| (most - least).max(1e-6);
    let [ux, uy, uz] = up;
    // Across and up to between minus one and one; towards the light to nought, away to one.
    let (ax, ay, az) = (
        2.0 / span(left, right),
        2.0 / span(foot, head),
        -1.0 / span(back, front),
    );
    [
        [sx * ax, ux * ay, fx * az, 0.0],
        [sy * ax, uy * ay, fy * az, 0.0],
        [sz * ax, uz * ay, fz * az, 0.0],
        [
            -(left + right) / span(left, right),
            -(foot + head) / span(foot, head),
            front / span(back, front),
            1.0,
        ],
    ]
}

/// The picture of the ground, seen from straight above, that lamps are laid into and every lit
/// surface reads: the part of the ground it covers, and from what height a surface reads the
/// floor above the ground's.
///
/// A lamp is no light that every point of the scene asks after. It is one soft round patch
/// added into this picture, and a surface reads the picture once: a hundred lamps cost what
/// one does. The picture has two halves, one for the ground's own floor and one for a floor
/// above it, so that a lamp on a roof does not light the room beneath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// The corner of the ground it covers that lies furthest from her at her left: to her
    /// right, and towards her.
    pub corner: (f64, f64),
    /// How far it reaches to her right and towards her.
    pub size: (f64, f64),
    /// How high the floor above the ground's lies, where a lamp stands on one: what stands
    /// from a little beneath it reads that floor's half.
    pub upper: Option<f64>,
}

/// How far beneath an upper floor a thing still reads that floor's lamps.
pub const BENEATH_UPPER: f64 = 0.4;

/// From what height a lamp is taken to stand on a floor above the ground's.
pub const UPPER_FROM: f64 = 2.0;

impl Plan {
    /// The part of the ground a picture should cover so that everything `seen` holds in
    /// sight in a room `room` effective pixels wide and high reads it, and no more: the
    /// ground under the room's four corners with a little about it, held within the corners
    /// `least` and `most` between which everything stands.
    #[must_use]
    pub fn under(
        sights: &[Seen],
        room: (f64, f64),
        least: Point,
        most: Point,
        upper: Option<f64>,
    ) -> Self {
        let [lx, _, lz] = least;
        let [mx, _, mz] = most;
        // Everything that stands, with room about it for a pool that lies at its edge.
        let about = 4.0;
        let whole = ((lx - about, lz - about), (mx + about, mz + about));
        let (half_wide, half_high) = (room.0 / 2.0, room.1 / 2.0);
        let mut held = (
            (f64::INFINITY, f64::INFINITY),
            (f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        let mut all = !sights.is_empty();
        for seen in sights {
            for corner in [
                (-half_wide, -half_high),
                (half_wide, -half_high),
                (-half_wide, half_high),
                (half_wide, half_high),
            ] {
                match seen.ray(corner).meets_ground(0.0) {
                    Some((x, z)) if x.is_finite() && z.is_finite() => {
                        held.0 = (held.0.0.min(x), held.0.1.min(z));
                        held.1 = (held.1.0.max(x), held.1.1.max(z));
                    }
                    // A corner of the room that looks over the ground's edge: all of it.
                    _ => all = false,
                }
            }
        }
        let ((left, far), (right, near)) = if all {
            let (wide, deep) = (held.1.0 - held.0.0, held.1.1 - held.0.1);
            (
                (
                    (held.0.0 - wide * 0.1).max(whole.0.0),
                    (held.0.1 - deep * 0.1).max(whole.0.1),
                ),
                (
                    (held.1.0 + wide * 0.1).min(whole.1.0),
                    (held.1.1 + deep * 0.1).min(whole.1.1),
                ),
            )
        } else {
            whole
        };
        Self {
            corner: (left, far),
            size: ((right - left).max(1.0), (near - far).max(1.0)),
            upper,
        }
    }

    /// Whether `other` covers so nearly the same ground that the picture need not be made
    /// again.
    #[must_use]
    pub fn near(&self, other: &Self) -> bool {
        let close = |one: f64, other: f64, of: f64| (one - other).abs() <= of * 0.04;
        self.upper == other.upper
            && close(self.corner.0, other.corner.0, self.size.0)
            && close(self.corner.1, other.corner.1, self.size.1)
            && close(self.size.0, other.size.0, self.size.0)
            && close(self.size.1, other.size.1, self.size.1)
    }
}

/// How much of a lamp's light falls `out` of the way from its middle to its rim: a bright
/// heart, a long soft skirt, and nothing at the rim, with no edge anywhere.
#[must_use]
pub fn falls(out: f64) -> f64 {
    let out = if out.is_finite() {
        out.clamp(0.0, 1.0)
    } else {
        1.0
    };
    // Smooth from one at the middle to nought at the rim.
    let back = 1.0 - out;
    let soft = back * back * (3.0 - 2.0 * back);
    soft * soft * (0.4 + 0.6 / (0.25 + 3.0 * out * out)) * 0.62
}

/// What a patch laid into the [plan](Plan) is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Patch {
    /// A lamp: light of this colour, as a screen holds it, as strong as it is solid.
    Lamp([f64; 4]),
    /// Shade where a thing meets its floor: this dark at its middle, round or square, soft
    /// from so much of the way out.
    Shade { dark: f64, round: bool, soft: f64 },
}

/// Adds one patch to `corners` and `order`: about the point of the ground `at`, so far to
/// her right and towards her, reaching `reach` each way. A patch is four corners of the same
/// ten numbers as a solid's: where it lies and how soft it is; where in the patch the corner
/// is, and its kind; its light, or how dark it is.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a graphics chip holds its numbers as floats"
)]
pub fn lay(
    corners: &mut Vec<f32>,
    order: &mut Vec<u32>,
    at: (f64, f64),
    reach: (f64, f64),
    patch: Patch,
) {
    let first = u32::try_from(corners.len() / CORNER).unwrap_or(u32::MAX);
    let (kind, soft, paint) = match patch {
        Patch::Lamp([red, green, blue, strong]) => (
            0.0,
            0.0,
            [
                light(red) * strong,
                light(green) * strong,
                light(blue) * strong,
                0.0,
            ],
        ),
        Patch::Shade { dark, round, soft } => (
            if round { 1.0 } else { 2.0 },
            soft.clamp(0.0, 1.0),
            [0.0, 0.0, 0.0, dark.clamp(0.0, 1.0)],
        ),
    };
    for (across, down) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let [red, green, blue, dark] = paint;
        corners.extend(
            [
                at.0 + across * reach.0,
                at.1 + down * reach.1,
                soft,
                across,
                down,
                kind,
                red,
                green,
                blue,
                dark,
            ]
            .map(|part| part as f32),
        );
    }
    order.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
}

/// How dark the shade is where a thing whose underside stands `above` its floor meets that
/// floor: a thing that stands on the floor sits in its own shade, and one held well above
/// it throws none there.
#[must_use]
pub fn shade_under(above: f64) -> f64 {
    let above = if above.is_finite() {
        above.max(0.0)
    } else {
        0.0
    };
    let gone = (above / 1.4).clamp(0.0, 1.0);
    0.45 * (1.0 - gone * gone * (3.0 - 2.0 * gone))
}

/// `matrix` as the sixteen numbers a graphics chip takes, row by row.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "a graphics chip holds its numbers as floats"
)]
pub fn numbers(matrix: &Matrix) -> [f32; 16] {
    let mut made = [0.0_f32; 16];
    for (held, part) in made.iter_mut().zip(matrix.iter().flatten()) {
        *held = *part as f32;
    }
    made
}

fn cell(matrix: &Matrix, row: usize, column: usize) -> f64 {
    matrix
        .get(row)
        .and_then(|row| row.get(column))
        .copied()
        .unwrap_or(0.0)
}

/// `first` and then `then`.
fn and(first: &Matrix, then: &Matrix) -> Matrix {
    let mut made = [[0.0; 4]; 4];
    for (row, made) in made.iter_mut().enumerate() {
        for (column, made) in made.iter_mut().enumerate() {
            *made = (0..4)
                .map(|at| cell(first, row, at) * cell(then, at, column))
                .sum();
        }
    }
    made
}

/// Where `matrix` draws the point `at`, once what is further is narrowed: across, up and in
/// depth.
#[must_use]
pub fn drawn_at(matrix: &Matrix, at: Point) -> Point {
    let [x, y, z] = at;
    let part = |column: usize| {
        x * cell(matrix, 0, column)
            + y * cell(matrix, 1, column)
            + z * cell(matrix, 2, column)
            + cell(matrix, 3, column)
    };
    let narrowed = part(3);
    [part(0) / narrowed, part(1) / narrowed, part(2) / narrowed]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::gathered::UNTURNED;
    use crate::logic::solid;
    use crate::view::{Angle, Camera};

    fn near(one: f64, other: f64, within: f64) -> bool {
        (one - other).abs() <= within
    }

    #[test]
    fn what_a_screen_holds_becomes_light_and_the_curve_brings_exact_colours_back() {
        assert!(near(light(0.0), 0.0, 1e-12));
        assert!(near(light(1.0), 1.0, 1e-12));
        assert!(near(light(0.5), 0.214, 1e-3));
        for exposure in [1.0, 1.12, 1.75] {
            for held in [0.02, 0.2, 0.5, 0.8, 0.97] {
                assert!(
                    near(shown(unshown(held, exposure), exposure), held, 1e-6),
                    "{held} at {exposure}"
                );
            }
        }
        // More light is always shown as more, and never as more than white.
        let mut before = 0.0;
        for step in 1..200 {
            let now = shown(f64::from(step) * 0.1, 1.0);
            assert!(now >= before && now <= 1.0);
            before = now;
        }
    }

    #[test]
    fn a_block_is_stood_where_it_is_placed_with_its_faces_looking_outwards() {
        let (mut corners, mut order) = (Vec::new(), Vec::new());
        stand(
            &mut corners,
            &mut order,
            &solid::block(),
            &Stands {
                scale: [2.0, 1.0, 4.0],
                turn: UNTURNED,
                place: [10.0, 0.5, -3.0],
                colour: [1.0, 1.0, 1.0, 1.0],
            },
            Takes::Light,
        );
        assert_eq!(corners.len(), 24 * CORNER);
        assert_eq!(order.len(), 36);
        for corner in corners.as_chunks::<CORNER>().0 {
            let [x, y, z, lx, ly, lz, red, _, _, solid] = corner;
            assert!(
                (9.0..=11.0).contains(x) && (0.0..=1.0).contains(y) && (-5.0..=-1.0).contains(z)
            );
            assert!(near(f64::from(lx * lx + ly * ly + lz * lz), 1.0, 1e-5));
            assert!(near(f64::from(*red), 1.0, 1e-6) && near(f64::from(*solid), 1.0, 1e-6));
        }
        // A second solid's corners are numbered after the first's.
        stand(
            &mut corners,
            &mut order,
            &solid::block(),
            &Stands {
                scale: [1.0; 3],
                turn: UNTURNED,
                place: [0.0; 3],
                colour: [0.5, 0.5, 0.5, 1.0],
            },
            Takes::Exactly(1.0),
        );
        assert_eq!(order.iter().skip(36).min().copied(), Some(24));
    }

    #[test]
    fn a_solid_is_drawn_where_a_flat_thing_of_the_scene_is_placed() {
        let cameras = [
            Camera::FIRST,
            Camera::FIRST
                .turned(Angle::degrees(-40.0))
                .tilted(Angle::degrees(52.0))
                .from(30.0)
                .looking_at(3.0, 0.0, -2.0),
            Camera::ABOVE,
        ];
        let room = (1200.0, 800.0);
        for camera in cameras {
            for rise in [None, Some(0.6)] {
                let seen = Seen::new(camera, 40.0)
                    .seen_from(Some(4000.0))
                    .oblique(rise);
                let matrix = drawn_by(&seen, room, [-20.0, 0.0, -20.0], [20.0, 6.0, 20.0]);
                for spot in [(0.0, 0.0, 0.0), (5.0, 1.5, -7.0), (-12.0, 3.0, 9.0)] {
                    let Some((right, down)) = seen.drawn(spot) else {
                        continue;
                    };
                    let [across, up, depth] = drawn_at(&matrix, [spot.0, spot.1, spot.2]);
                    assert!(
                        near(across * room.0 / 2.0, right, 1e-6),
                        "{camera:?} {rise:?} {spot:?}"
                    );
                    assert!(near(-up * room.1 / 2.0, down, 1e-6));
                    assert!((0.0..=1.0).contains(&depth), "depth {depth}");
                }
                // What stands nearer to her is drawn at a lesser depth.
                let apart = seen.nearness((0.0, 0.0, 5.0)) - seen.nearness((0.0, 0.0, -5.0));
                let [_, _, one] = drawn_at(&matrix, [0.0, 0.0, 5.0]);
                let [_, _, other] = drawn_at(&matrix, [0.0, 0.0, -5.0]);
                // Seen from straight above, the two stand as near as each other.
                if apart.abs() > 1e-6 {
                    assert_eq!(apart > 0.0, one < other, "{camera:?} {rise:?}");
                }
                // And what stands higher stands nearer to an eye above it.
                let [_, _, low] = drawn_at(&matrix, [0.0, 0.0, 0.0]);
                let [_, _, high] = drawn_at(&matrix, [0.0, 4.0, 0.0]);
                assert!(high < low, "{camera:?} {rise:?}");
            }
        }
    }

    #[test]
    fn the_light_sees_everything_between_the_corners_and_the_nearest_first() {
        let (least, most) = ([-10.0, 0.0, -6.0], [14.0, 5.0, 8.0]);
        let matrix = seen_by_light(Light::DAY.towards, least, most);
        for x in [least[0], most[0]] {
            for y in [least[1], most[1]] {
                for z in [least[2], most[2]] {
                    let [across, up, depth] = drawn_at(&matrix, [x, y, z]);
                    assert!((-1.000_001..=1.000_001).contains(&across));
                    assert!((-1.000_001..=1.000_001).contains(&up));
                    assert!((-0.000_001..=1.000_001).contains(&depth));
                }
            }
        }
        // A point further along the way to the light stands nearer to it.
        let towards = solid::unit(Light::DAY.towards);
        let [_, _, low] = drawn_at(&matrix, [0.0, 0.0, 0.0]);
        let [_, _, high] = drawn_at(
            &matrix,
            [towards[0] * 3.0, towards[1] * 3.0, towards[2] * 3.0],
        );
        assert!(high < low);
    }

    #[test]
    fn a_lamp_is_brightest_at_its_middle_and_gone_at_its_rim() {
        assert!(near(falls(0.0), 1.736, 1e-3));
        assert!(near(falls(1.0), 0.0, 1e-12));
        let mut before = falls(0.0);
        for step in 1..=50 {
            let now = falls(f64::from(step) / 50.0);
            assert!(now <= before);
            before = now;
        }
    }

    #[test]
    fn the_plan_covers_what_is_in_sight_and_never_more_than_stands() {
        let (least, most) = ([-60.0, 0.0, -40.0], [60.0, 8.0, 40.0]);
        let room = (1600.0, 900.0);
        // From far, tipped well over: the whole ground.
        let far = Seen::new(Camera::FIRST.tilted(Angle::degrees(50.0)).from(400.0), 40.0)
            .seen_from(Some(4000.0));
        let whole = Plan::under(&[far], room, least, most, None);
        assert!(near(whole.size.0, 128.0, 1e-9) && near(whole.size.1, 88.0, 1e-9));
        // Near one place: that place, and so a finer picture of it.
        let close = Seen::new(Camera::ABOVE.from(12.0).looking_at(20.0, 0.0, 10.0), 40.0)
            .seen_from(Some(4000.0));
        let part = Plan::under(&[close], room, least, most, None);
        assert!(part.size.0 < 60.0 && part.size.1 < 40.0, "{part:?}");
        assert!(part.corner.0 < 20.0 && part.corner.0 + part.size.0 > 20.0);
        assert!(part.near(&part) && !part.near(&whole));
    }

    #[test]
    fn a_patch_is_four_corners_about_its_place() {
        let (mut corners, mut order) = (Vec::new(), Vec::new());
        lay(
            &mut corners,
            &mut order,
            (3.0, -2.0),
            (1.5, 1.5),
            Patch::Lamp([1.0, 1.0, 1.0, 0.5]),
        );
        lay(
            &mut corners,
            &mut order,
            (0.0, 0.0),
            (1.0, 2.0),
            Patch::Shade {
                dark: 0.4,
                round: false,
                soft: 0.6,
            },
        );
        assert_eq!(corners.len(), 8 * CORNER);
        assert_eq!(order, [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        let first: Vec<f32> = corners.iter().take(CORNER).copied().collect();
        assert_eq!(first, [1.5, -3.5, 0.0, -1.0, -1.0, 0.0, 0.5, 0.5, 0.5, 0.0]);
        assert!(shade_under(0.0) > shade_under(0.7) && near(shade_under(2.0), 0.0, 1e-12));
    }

    #[test]
    fn a_thing_on_its_way_stands_between_and_rises_over_at_the_middle() {
        let from = Stands {
            scale: [1.0, 1.0, 1.0],
            turn: UNTURNED,
            place: [0.0, 0.5, 0.0],
            colour: [1.0, 0.0, 0.0, 1.0],
        };
        let to = Stands {
            scale: [1.0, 2.0, 1.0],
            turn: crate::logic::gathered::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2),
            place: [4.0, 0.5, 0.0],
            colour: [0.0, 0.0, 1.0, 1.0],
        };
        assert_eq!(from.toward(&to, 0.0, 1.0), from);
        assert_eq!(from.toward(&to, 1.0, 1.0), to);
        let half = from.toward(&to, 0.5, 1.0);
        assert!(near(half.place[0], 2.0, 1e-12) && near(half.place[1], 1.5, 1e-12));
        assert!(near(half.scale[1], 1.5, 1e-12) && near(half.colour[0], 0.5, 1e-12));
        let long: f64 = half.turn.iter().map(|part| part * part).sum();
        assert!(near(long, 1.0, 1e-9));
        // What glows once stands in exactly its colour.
        let (mut corners, mut order) = (Vec::new(), Vec::new());
        stand(
            &mut corners,
            &mut order,
            &solid::block(),
            &Stands {
                scale: [1.0; 3],
                turn: UNTURNED,
                place: [0.0; 3],
                colour: [1.0, 0.69, 0.13, 1.0],
            },
            Takes::Glows(1.0, 1.0),
        );
        let green = f64::from(corners[7]);
        assert!(near(shown(green, 1.0), 0.69, 1e-4));
    }

    #[test]
    fn what_takes_no_light_looks_nowhere_and_what_is_lit_looks_some_way() {
        let stands = Stands {
            scale: [1.0; 3],
            turn: UNTURNED,
            place: [0.0; 3],
            colour: [1.0, 0.69, 0.13, 1.0],
        };
        let ways = |takes: Takes| -> Vec<f64> {
            let (mut corners, mut order) = (Vec::new(), Vec::new());
            stand(&mut corners, &mut order, &solid::block(), &stands, takes);
            corners
                .as_chunks::<CORNER>()
                .0
                .iter()
                .map(|corner| {
                    let [_, _, _, lx, ly, lz, ..] = corner;
                    f64::from(lx * lx + ly * ly + lz * lz)
                })
                .collect()
        };
        // A renderer lights a corner by the way it looks, and gives one that looks nowhere
        // exactly what it carries: so a paint said to stand as it is stands so under any light.
        assert!(ways(Takes::Light).iter().all(|long| near(*long, 1.0, 1e-5)));
        assert!(ways(Takes::Exactly(0.0)).iter().all(|long| *long == 0.0));
        assert!(ways(Takes::Exactly(1.0)).iter().all(|long| *long == 0.0));
        assert!(ways(Takes::Glows(1.3, 0.0)).iter().all(|long| *long == 0.0));
    }

    #[test]
    fn shown_as_it_is_reckoned_a_paint_in_white_light_of_one_is_itself() {
        for held in [0.0, 0.002, 0.1, 0.42, 0.87, 1.0] {
            // Light, and back: the same colour, at any share of the film's curve that is none.
            assert!(near(plain(light(held), 1.0), held, 1e-9), "{held}");
            assert!(near(shown_by(light(held), 1.0, 0.0), held, 1e-9));
            assert!(near(
                shown_by(unshown_by(held, 1.0, 0.0), 1.0, 0.0),
                held,
                1e-9
            ));
        }
        // More than white is white, and half the light is not half the colour.
        assert!(near(plain(3.0, 1.0), 1.0, 1e-12));
        assert!(plain(0.5, 1.0) > 0.7);
        // Between the two curves the picture is between the two.
        let (film, as_it_is) = (shown(0.3, 1.0), plain(0.3, 1.0));
        let between = shown_by(0.3, 1.0, 0.5);
        assert!(between > film.min(as_it_is) && between < film.max(as_it_is));
        // A light on its way from one curve to the other has a curve between them.
        let plainly = Light {
            film: 0.0,
            ..Light::DAY
        };
        assert!(near(Light::DAY.toward(&plainly, 0.25).film, 0.75, 1e-12));
    }

    #[test]
    fn a_paint_under_open_daylight_is_near_itself_and_dim_by_night() {
        let paint = [0.58, 0.55, 0.50, 1.0];
        let day = stood_in(paint, &Light::OPEN);
        let night = stood_in(paint, &Light::NIGHT);
        for ((day, night), paint) in day.iter().zip(night).zip(paint).take(3) {
            assert!((day - paint).abs() < 0.08, "{day} is not near {paint}");
            assert!(night < paint * 0.5);
        }
        assert!(near(day[3], 1.0, 1e-12));
    }

    #[test]
    fn a_light_goes_evenly_from_day_to_night() {
        let half = Light::DAY.toward(&Light::NIGHT, 0.5);
        assert!(near(half.lamps, 0.59, 1e-9));
        assert_eq!(Light::DAY.toward(&Light::NIGHT, 0.0), Light::DAY);
        assert_eq!(Light::DAY.toward(&Light::NIGHT, 7.0), Light::NIGHT);
    }
}
