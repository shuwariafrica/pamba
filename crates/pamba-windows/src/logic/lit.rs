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
}

impl Light {
    /// A clear day: a warm sun high at her left that throws firm shade, under a pale sky.
    pub const DAY: Self = Self {
        towards: [-0.55, 0.78, 0.42],
        key: [1.050, 0.923, 0.752],
        above: [0.298, 0.342, 0.424],
        below: [0.232, 0.187, 0.121],
        lamps: 0.18,
        exposure: 1.0,
    };

    /// A night: a faint cool light from high up, a dark sky, and the lamps.
    pub const NIGHT: Self = Self {
        towards: [-0.38, 0.86, 0.30],
        key: [0.095, 0.124, 0.204],
        above: [0.011, 0.018, 0.044],
        below: [0.001, 0.001, 0.002],
        lamps: 1.0,
        exposure: 1.12,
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
        let mixed = |from: Point, to: Point| {
            let [a, b, c] = from;
            let [d, e, f] = to;
            [mix(a, d), mix(b, e), mix(c, f)]
        };
        Self {
            towards: mixed(self.towards, other.towards),
            key: mixed(self.key, other.key),
            above: mixed(self.above, other.above),
            below: mixed(self.below, other.below),
            lamps: mix(self.lamps, other.lamps),
            exposure: mix(self.exposure, other.exposure),
        }
    }
}

impl Default for Light {
    fn default() -> Self {
        Self::DAY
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

/// How a solid's paint is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    /// The scene's light falls on it.
    Light,
    /// No light falls on it, and it stands in exactly its colour at this exposure.
    Exactly(f64),
    /// No light falls on it, and it gives this many times its colour by itself: more than
    /// once, it is brighter than white.
    Glows(f64),
}

/// Adds one solid to `corners` and `order`: `mesh` scaled by `scale`, turned by `turn` and
/// stood at `place`, in the paint `colour` as a screen holds it, each corner tinted as the
/// mesh says.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a graphics chip holds its numbers as floats"
)]
pub fn stand(
    corners: &mut Vec<f32>,
    order: &mut Vec<u32>,
    mesh: &Mesh,
    scale: Point,
    turn: Turn,
    place: Point,
    colour: [f64; 4],
    takes: Takes,
) {
    let first = u32::try_from(corners.len() / CORNER).unwrap_or(u32::MAX);
    let [red, green, blue, solid] = colour;
    let paint = match takes {
        Takes::Light => [light(red), light(green), light(blue)],
        Takes::Exactly(exposure) => [
            unshown(red, exposure),
            unshown(green, exposure),
            unshown(blue, exposure),
        ],
        Takes::Glows(times) => {
            let times = if times.is_finite() { times.max(0.0) } else { 1.0 };
            [light(red) * times, light(green) * times, light(blue) * times]
        }
    };
    // A face keeps its direction under a scale only if the direction is scaled by the
    // inverse: a flat disc's rim does not look outwards as a ball's does.
    let [wide, high, deep] = scale;
    let inverse = |by: f64| if by.abs() > 1e-9 { 1.0 / by } else { 0.0 };
    for (number, at) in mesh.points.iter().enumerate() {
        let [x, y, z] = *at;
        let stood = turned(turn, [x * wide, y * high, z * deep]);
        let [nx, ny, nz] = mesh.normals.get(number).copied().unwrap_or([0.0, 1.0, 0.0]);
        let looks = super::solid::unit(turned(
            turn,
            [nx * inverse(wide), ny * inverse(high), nz * inverse(deep)],
        ));
        let [tr, tg, tb, ta] = mesh.tints.get(number).copied().unwrap_or([1.0; 4]);
        let [px, py, pz] = place;
        let [sx, sy, sz] = stood;
        let [lx, ly, lz] = looks;
        let [pr, pg, pb] = paint;
        corners.extend(
            [
                px + sx,
                py + sy,
                pz + sz,
                lx,
                ly,
                lz,
                pr * tr,
                pg * tg,
                pb * tb,
                solid * ta,
            ]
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
    let along = |axis: Point, at: Point| {
        let [a, b, c] = axis;
        let [x, y, z] = at;
        a * x + b * y + c * z
    };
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
            [2.0, 1.0, 4.0],
            UNTURNED,
            [10.0, 0.5, -3.0],
            [1.0, 1.0, 1.0, 1.0],
            Takes::Light,
        );
        assert_eq!(corners.len(), 24 * CORNER);
        assert_eq!(order.len(), 36);
        for corner in corners.chunks_exact(CORNER) {
            let [x, y, z, lx, ly, lz, red, _, _, solid] = corner else {
                panic!("a corner is ten numbers");
            };
            assert!((9.0..=11.0).contains(x) && (0.0..=1.0).contains(y) && (-5.0..=-1.0).contains(z));
            assert!(near(f64::from(lx * lx + ly * ly + lz * lz), 1.0, 1e-5));
            assert!(near(f64::from(*red), 1.0, 1e-6) && near(f64::from(*solid), 1.0, 1e-6));
        }
        // A second solid's corners are numbered after the first's.
        stand(
            &mut corners,
            &mut order,
            &solid::block(),
            [1.0; 3],
            UNTURNED,
            [0.0; 3],
            [0.5, 0.5, 0.5, 1.0],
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
        let [_, _, high] = drawn_at(&matrix, [towards[0] * 3.0, towards[1] * 3.0, towards[2] * 3.0]);
        assert!(high < low);
    }

    #[test]
    fn a_light_goes_evenly_from_day_to_night() {
        let half = Light::DAY.toward(&Light::NIGHT, 0.5);
        assert!(near(half.lamps, 0.59, 1e-9));
        assert_eq!(Light::DAY.toward(&Light::NIGHT, 0.0), Light::DAY);
        assert_eq!(Light::DAY.toward(&Light::NIGHT, 7.0), Light::NIGHT);
    }
}
