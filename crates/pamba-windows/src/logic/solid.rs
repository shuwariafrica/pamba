//! A solid as corners, the way each face looks, and triangles: the rules, with no platform in
//! them.
//!
//! A mesh's own measure has its first axis to her right, its second up and its third towards
//! her. A triangle is seen from the side where its corners run against the clock. Each form is
//! made once at a size of one and drawn at its own size by a scale, so that every block of a
//! scene is one mesh, and a block that grows is a scale that changes.

use std::f64::consts::TAU;

/// A point or a direction: to her right, up, and towards her.
pub type Point = [f64; 3];

/// Corners, the way the surface looks at each, and the corners of each triangle in turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Where each corner stands.
    pub points: Vec<Point>,
    /// The way the surface looks at each corner, of length one.
    pub normals: Vec<Point>,
    /// How much of the mesh's colour each corner takes, and how solid it is there, each from 0
    /// to 1: empty where every corner takes all of it.
    pub tints: Vec<[f64; 4]>,
    /// Three corners to a triangle, by their numbers.
    pub order: Vec<u32>,
}

impl Mesh {
    pub(super) fn corner(&mut self, point: Point, normal: Point) -> u32 {
        self.points.push(point);
        self.normals.push(normal);
        u32::try_from(self.points.len() - 1).unwrap_or(u32::MAX)
    }

    pub(super) fn triangle(&mut self, one: u32, two: u32, three: u32) {
        self.order.extend([one, two, three]);
    }

    /// A flat face of four corners given against the clock as seen from outside.
    pub(super) fn quad(&mut self, corners: [Point; 4], normal: Point) {
        let [one, two, three, four] = corners.map(|corner| self.corner(corner, normal));
        self.triangle(one, two, three);
        self.triangle(one, three, four);
    }

    /// How many triangles the mesh holds.
    #[must_use]
    pub const fn triangles(&self) -> usize {
        self.order.len() / 3
    }

    /// The least and the greatest of the mesh's corners along each axis; nought where it has no
    /// corner.
    #[must_use]
    pub fn reach(&self) -> (Point, Point) {
        let mut least = [f64::INFINITY; 3];
        let mut most = [f64::NEG_INFINITY; 3];
        for point in &self.points {
            for axis in 0..3 {
                if let (Some(least), Some(most), Some(at)) =
                    (least.get_mut(axis), most.get_mut(axis), point.get(axis))
                {
                    *least = least.min(*at);
                    *most = most.max(*at);
                }
            }
        }
        if self.points.is_empty() {
            ([0.0; 3], [0.0; 3])
        } else {
            (least, most)
        }
    }
}

pub(super) fn length(of: Point) -> f64 {
    (of[0] * of[0] + of[1] * of[1] + of[2] * of[2]).sqrt()
}

/// `of` at a length of one; straight up where it has no length.
#[must_use]
pub fn unit(of: Point) -> Point {
    let long = length(of);
    if long > 0.0 {
        [of[0] / long, of[1] / long, of[2] / long]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// A block one wide, one high and one deep about its middle.
#[must_use]
pub fn block() -> Mesh {
    let mut mesh = Mesh::default();
    let h = 0.5;
    // Each face against the clock as seen from outside.
    mesh.quad(
        [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
        [0.0, 1.0, 0.0],
    );
    mesh.quad(
        [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]],
        [0.0, -1.0, 0.0],
    );
    mesh.quad(
        [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
        [0.0, 0.0, 1.0],
    );
    mesh.quad(
        [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
        [0.0, 0.0, -1.0],
    );
    mesh.quad(
        [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]],
        [1.0, 0.0, 0.0],
    );
    mesh.quad(
        [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
        [-1.0, 0.0, 0.0],
    );
    mesh
}

/// A block so wide, so high and so deep about its middle, at its own size, whose four top
/// edges are eased: each cut by `ease`, so that its top is that much smaller all round and a
/// narrow face slopes from it to each side. An ease greater than the block allows is the
/// greatest it allows: half its width, half its depth, or its height.
///
/// A hard edge shows as a line only where the two faces it parts are lit differently. An
/// eased one is a face of its own that looks half up, and takes a light neither neighbour
/// takes: under a low light it is most of what makes a block read as a body.
#[must_use]
pub fn eased(size: Point, ease: f64) -> Mesh {
    let [wide, high, deep] = size.map(|side| if side.is_finite() { side.max(0.0) } else { 0.0 });
    let ease = if ease.is_finite() {
        ease.clamp(0.0, (wide / 2.0).min(deep / 2.0).min(high))
    } else {
        0.0
    };
    let (x, y, z) = (wide / 2.0, high / 2.0, deep / 2.0);
    // The shoulder its sides rise to, and its top, smaller all round by the ease.
    let (s, tx, tz) = (y - ease, x - ease, z - ease);
    let slope = std::f64::consts::FRAC_1_SQRT_2;
    let mut mesh = Mesh::default();
    // Each face against the clock as seen from outside.
    mesh.quad(
        [[-tx, y, tz], [tx, y, tz], [tx, y, -tz], [-tx, y, -tz]],
        [0.0, 1.0, 0.0],
    );
    mesh.quad(
        [[-x, -y, -z], [x, -y, -z], [x, -y, z], [-x, -y, z]],
        [0.0, -1.0, 0.0],
    );
    // Towards her: the side, and the eased face over it.
    mesh.quad(
        [[-x, -y, z], [x, -y, z], [x, s, z], [-x, s, z]],
        [0.0, 0.0, 1.0],
    );
    mesh.quad(
        [[-x, s, z], [x, s, z], [tx, y, tz], [-tx, y, tz]],
        [0.0, slope, slope],
    );
    // Away from her.
    mesh.quad(
        [[x, -y, -z], [-x, -y, -z], [-x, s, -z], [x, s, -z]],
        [0.0, 0.0, -1.0],
    );
    mesh.quad(
        [[x, s, -z], [-x, s, -z], [-tx, y, -tz], [tx, y, -tz]],
        [0.0, slope, -slope],
    );
    // To her right.
    mesh.quad(
        [[x, -y, z], [x, -y, -z], [x, s, -z], [x, s, z]],
        [1.0, 0.0, 0.0],
    );
    mesh.quad(
        [[x, s, z], [x, s, -z], [tx, y, -tz], [tx, y, tz]],
        [slope, slope, 0.0],
    );
    // To her left.
    mesh.quad(
        [[-x, -y, -z], [-x, -y, z], [-x, s, z], [-x, s, -z]],
        [-1.0, 0.0, 0.0],
    );
    mesh.quad(
        [[-x, s, -z], [-x, s, z], [-tx, y, tz], [-tx, y, -tz]],
        [-slope, slope, 0.0],
    );
    mesh
}

/// The point of a circle of radius one on the ground, `at` of `of` of the way round from her
/// right, by towards her.
pub(super) fn round(at: u32, of: u32) -> (f64, f64) {
    let turn = TAU * f64::from(at) / f64::from(of.max(1));
    (turn.cos(), turn.sin())
}

/// A disc of `sides` at the height `y`, looking up where `up` and down where not, of the radius
/// `radius`.
pub(super) fn disc(mesh: &mut Mesh, sides: u32, y: f64, radius: f64, up: bool) {
    let normal = [0.0, if up { 1.0 } else { -1.0 }, 0.0];
    let middle = mesh.corner([0.0, y, 0.0], normal);
    let rim: Vec<u32> = (0..sides)
        .map(|side| {
            let (x, z) = round(side, sides);
            mesh.corner([x * radius, y, z * radius], normal)
        })
        .collect();
    for side in 0..rim.len() {
        let (Some(&here), Some(&next)) = (rim.get(side), rim.get((side + 1) % rim.len())) else {
            continue;
        };
        // Round from her right by towards her runs with the clock as seen from above.
        if up {
            mesh.triangle(middle, next, here);
        } else {
            mesh.triangle(middle, here, next);
        }
    }
}

/// An upright cylinder of radius one and height one about its middle, its wall of `sides`
/// flat parts that are shaded as one round wall.
#[must_use]
pub fn cylinder(sides: u32) -> Mesh {
    let sides = sides.max(3);
    let mut mesh = Mesh::default();
    wall(&mut mesh, sides, 1.0, 1.0, -0.5, 0.5, true);
    disc(&mut mesh, sides, 0.5, 1.0, true);
    disc(&mut mesh, sides, -0.5, 1.0, false);
    mesh
}

/// A wall round the upright axis from the radius `foot` at the height `low` to the radius
/// `head` at `high`, seen from outside where `outward` and from inside where not.
pub(super) fn wall(
    mesh: &mut Mesh,
    sides: u32,
    foot: f64,
    head: f64,
    low: f64,
    high: f64,
    outward: bool,
) {
    // How far the wall leans in as it rises tips the way it looks up or down.
    let lean = (foot - head) / (high - low).abs().max(f64::EPSILON);
    let facing = if outward { 1.0 } else { -1.0 };
    let corners: Vec<(u32, u32)> = (0..=sides)
        .map(|side| {
            let (x, z) = round(side, sides);
            let normal = unit([x * facing, lean * facing, z * facing]);
            (
                mesh.corner([x * foot, low, z * foot], normal),
                mesh.corner([x * head, high, z * head], normal),
            )
        })
        .collect();
    for pair in corners.windows(2) {
        let [(low_here, high_here), (low_next, high_next)] = pair else {
            continue;
        };
        if outward {
            mesh.triangle(*low_here, *high_here, *high_next);
            mesh.triangle(*low_here, *high_next, *low_next);
        } else {
            mesh.triangle(*low_here, *high_next, *high_here);
            mesh.triangle(*low_here, *low_next, *high_next);
        }
    }
}

/// An upright cone, its foot of radius one half a unit below its middle and its point half a
/// unit above.
#[must_use]
pub fn cone(sides: u32) -> Mesh {
    let sides = sides.max(3);
    let mut mesh = Mesh::default();
    wall(&mut mesh, sides, 1.0, 0.0, -0.5, 0.5, true);
    disc(&mut mesh, sides, -0.5, 1.0, false);
    mesh
}

/// A ball of radius one about its middle, of `sides` parts round and half as many from foot to
/// head.
#[must_use]
pub fn ball(sides: u32) -> Mesh {
    let sides = sides.max(6);
    let bands = (sides / 2).max(3);
    let mut mesh = Mesh::default();
    let rows: Vec<Vec<u32>> = (0..=bands)
        .map(|band| {
            let rise = TAU / 2.0 * f64::from(band) / f64::from(bands) - TAU / 4.0;
            let (y, across) = (rise.sin(), rise.cos());
            (0..=sides)
                .map(|side| {
                    let (x, z) = round(side, sides);
                    let point = [x * across, y, z * across];
                    mesh.corner(point, unit(point))
                })
                .collect()
        })
        .collect();
    for band in rows.windows(2) {
        let [low, high] = band else { continue };
        for side in 0..sides as usize {
            let (Some(&a), Some(&b), Some(&c), Some(&d)) = (
                low.get(side),
                high.get(side),
                high.get(side + 1),
                low.get(side + 1),
            ) else {
                continue;
            };
            mesh.triangle(a, b, c);
            mesh.triangle(a, c, d);
        }
    }
    mesh
}

/// An upright ring of outer radius one and height one about its middle, hollow within `inner`
/// of its radius.
#[must_use]
pub fn ring(inner: f64, sides: u32) -> Mesh {
    let sides = sides.max(3);
    let inner = if inner.is_finite() {
        inner.clamp(0.0, 0.999)
    } else {
        0.0
    };
    let mut mesh = Mesh::default();
    wall(&mut mesh, sides, 1.0, 1.0, -0.5, 0.5, true);
    wall(&mut mesh, sides, inner, inner, -0.5, 0.5, false);
    for (y, up) in [(0.5, true), (-0.5, false)] {
        let normal = [0.0, if up { 1.0 } else { -1.0 }, 0.0];
        let corners: Vec<(u32, u32)> = (0..=sides)
            .map(|side| {
                let (x, z) = round(side, sides);
                (
                    mesh.corner([x, y, z], normal),
                    mesh.corner([x * inner, y, z * inner], normal),
                )
            })
            .collect();
        for pair in corners.windows(2) {
            let [(out_here, in_here), (out_next, in_next)] = pair else {
                continue;
            };
            if up {
                mesh.triangle(*out_here, *in_here, *in_next);
                mesh.triangle(*out_here, *in_next, *out_next);
            } else {
                mesh.triangle(*out_here, *in_next, *in_here);
                mesh.triangle(*out_here, *out_next, *in_next);
            }
        }
    }
    mesh
}

/// The outline of a part of a ring on the ground, about the ring's middle: between the radii
/// `outer` and `inner`, from `from` turns round to `sweep` turns further. A turn is measured
/// from the far side of the middle and runs with the clock as seen from above, so a quarter
/// turn lies to her right. A sweep of a whole turn or more is cut just short of one, so that
/// the outline never meets itself; one of nothing, or radii that leave no band, give no
/// outline.
#[must_use]
pub fn arc(outer: f64, inner: f64, from: f64, sweep: f64, sides: u32) -> Vec<(f64, f64)> {
    let whole = |length: f64| {
        if length.is_finite() {
            length.max(0.0)
        } else {
            0.0
        }
    };
    let (outer, inner) = (whole(outer), whole(inner).min(whole(outer)));
    let sweep = if sweep.is_finite() {
        sweep.clamp(0.0, 0.999)
    } else {
        0.0
    };
    let from = if from.is_finite() { from } else { 0.0 };
    if sweep <= 0.0 || outer - inner <= 0.0 {
        return Vec::new();
    }
    // As many sides as its share of a whole ring of `sides`, and never fewer than two.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of some tens of sides"
    )]
    let steps = ((f64::from(sides.max(3)) * sweep).ceil() as u32).max(2);
    let at = |step: u32, radius: f64| {
        let turn = (from + sweep * f64::from(step) / f64::from(steps)) * std::f64::consts::TAU;
        (radius * turn.sin(), -radius * turn.cos())
    };
    let mut outline: Vec<(f64, f64)> = (0..=steps).map(|step| at(step, outer)).collect();
    // A band that reaches the middle is a sector: one point there, and not as many as it has
    // sides.
    if inner > 0.0 {
        outline.extend((0..=steps).rev().map(|step| at(step, inner)));
    } else {
        outline.push((0.0, 0.0));
    }
    outline
}

/// Twice the area an outline on the ground bounds: above nought where it runs with the clock
/// as seen from above, with her right as the first axis and towards her as the second.
pub(super) fn area(outline: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for at in 0..outline.len() {
        let (Some(here), Some(next)) = (outline.get(at), outline.get((at + 1) % outline.len()))
        else {
            continue;
        };
        sum += here.0 * next.1 - next.0 * here.1;
    }
    sum
}

fn turns_in(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn holds(a: (f64, f64), b: (f64, f64), c: (f64, f64), point: (f64, f64)) -> bool {
    let (one, two, three) = (
        turns_in(a, b, point),
        turns_in(b, c, point),
        turns_in(c, a, point),
    );
    (one >= 0.0 && two >= 0.0 && three >= 0.0) || (one <= 0.0 && two <= 0.0 && three <= 0.0)
}

/// The triangles that fill an outline that does not cross itself, as numbers of its points:
/// each ear cut off in turn.
#[must_use]
pub fn filled(outline: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut cut = Vec::new();
    let with_clock = area(outline) > 0.0;
    let at = |index: usize| outline.get(index).copied().unwrap_or((0.0, 0.0));
    // Each pass cuts at least one ear from an outline that does not cross itself; an outline
    // that does is filled as far as it goes.
    let mut spare = outline.len() * outline.len() + 8;
    while left.len() > 3 && spare > 0 {
        spare -= 1;
        let many = left.len();
        let mut found = None;
        for ear in 0..many {
            let (Some(&before), Some(&tip), Some(&after)) = (
                left.get((ear + many - 1) % many),
                left.get(ear),
                left.get((ear + 1) % many),
            ) else {
                continue;
            };
            let turn = turns_in(at(before), at(tip), at(after));
            let bulges = if with_clock { turn > 0.0 } else { turn < 0.0 };
            if !bulges {
                continue;
            }
            let empty = left.iter().all(|&other| {
                other == before
                    || other == tip
                    || other == after
                    || !holds(at(before), at(tip), at(after), at(other))
            });
            if empty {
                found = Some((ear, [before, tip, after]));
                break;
            }
        }
        let Some((ear, triangle)) = found else {
            break;
        };
        cut.push(triangle);
        left.remove(ear);
    }
    if let [one, two, three] = left.as_slice() {
        cut.push([*one, *two, *three]);
    }
    cut
}

/// An outline on the ground raised to a height of one about its middle: `outline` gives each
/// corner by so far to her right and so far towards her. Its top and foot are flat and its
/// walls upright.
#[must_use]
pub fn prism(outline: &[(f64, f64)]) -> Mesh {
    let mut mesh = Mesh::default();
    let outline: Vec<(f64, f64)> = outline
        .iter()
        .copied()
        .filter(|(x, z)| x.is_finite() && z.is_finite())
        .collect();
    if outline.len() < 3 {
        return mesh;
    }
    let with_clock = area(&outline) > 0.0;
    let triangles = filled(&outline);
    for (y, up) in [(0.5, true), (-0.5, false)] {
        let normal = [0.0, if up { 1.0 } else { -1.0 }, 0.0];
        let corners: Vec<u32> = outline
            .iter()
            .map(|(x, z)| mesh.corner([*x, y, *z], normal))
            .collect();
        for [one, two, three] in &triangles {
            let (Some(&one), Some(&two), Some(&three)) =
                (corners.get(*one), corners.get(*two), corners.get(*three))
            else {
                continue;
            };
            // Seen from above, an outline that runs with the clock gives triangles that do.
            if up == with_clock {
                mesh.triangle(one, three, two);
            } else {
                mesh.triangle(one, two, three);
            }
        }
    }
    for at in 0..outline.len() {
        let (Some(&here), Some(&next)) = (outline.get(at), outline.get((at + 1) % outline.len()))
        else {
            continue;
        };
        // The wall looks away from the outline's inside.
        let along = (next.0 - here.0, next.1 - here.1);
        let out = if with_clock {
            [along.1, 0.0, -along.0]
        } else {
            [-along.1, 0.0, along.0]
        };
        let normal = unit(out);
        let (foot_here, foot_next) = ([here.0, -0.5, here.1], [next.0, -0.5, next.1]);
        let (head_here, head_next) = ([here.0, 0.5, here.1], [next.0, 0.5, next.1]);
        if with_clock {
            mesh.quad([foot_next, foot_here, head_here, head_next], normal);
        } else {
            mesh.quad([foot_here, foot_next, head_next, head_here], normal);
        }
    }
    mesh
}

/// A mesh's faces shaded as flat: each triangle's corners made its own, looking the way the
/// triangle does. What a program brings as corners and triangles alone is drawn so.
#[must_use]
pub fn faceted(points: &[Point], order: &[u32]) -> Mesh {
    let mut mesh = Mesh::default();
    for triangle in order.as_chunks::<3>().0 {
        let corner = |at: usize| {
            triangle
                .get(at)
                .and_then(|index| points.get(*index as usize))
                .copied()
        };
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
            continue;
        };
        let (ab, ac) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let normal = unit([
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ]);
        let (one, two, three) = (
            mesh.corner(a, normal),
            mesh.corner(b, normal),
            mesh.corner(c, normal),
        );
        mesh.triangle(one, two, three);
    }
    mesh
}

/// The shade a thing casts on the ground beneath it: a flat shape that is as dark as it gets
/// within `outline` and falls off to nothing `soft` beyond it. `outline` gives each corner by
/// so far to her right and so far towards her, and bulges everywhere.
#[must_use]
pub fn shade(outline: &[(f64, f64)], soft: f64) -> Mesh {
    let mut mesh = Mesh::default();
    if outline.len() < 3 || !soft.is_finite() {
        return mesh;
    }
    let soft = soft.max(0.0);
    let with_clock = area(outline) > 0.0;
    let up = [0.0, 1.0, 0.0];
    let middle = {
        #[allow(
            clippy::cast_precision_loss,
            reason = "an outline has a handful of corners"
        )]
        let many = outline.len() as f64;
        let (x, z) = outline
            .iter()
            .fold((0.0, 0.0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
        (x / many, z / many)
    };
    let centre = mesh.corner([middle.0, 0.0, middle.1], up);
    mesh.tints.push([1.0, 1.0, 1.0, 1.0]);
    let mut rim = Vec::with_capacity(outline.len());
    for (x, z) in outline {
        let inner = mesh.corner([*x, 0.0, *z], up);
        mesh.tints.push([1.0, 1.0, 1.0, 1.0]);
        // Out from the middle: an outline that bulges everywhere is widened evenly enough so.
        let (out_x, out_z) = (x - middle.0, z - middle.1);
        let long = out_x.hypot(out_z).max(f64::EPSILON);
        let outer = mesh.corner([x + out_x / long * soft, 0.0, z + out_z / long * soft], up);
        mesh.tints.push([1.0, 1.0, 1.0, 0.0]);
        rim.push((inner, outer));
    }
    for at in 0..rim.len() {
        let (Some(&(inner, outer)), Some(&(next_inner, next_outer))) =
            (rim.get(at), rim.get((at + 1) % rim.len()))
        else {
            continue;
        };
        if with_clock {
            mesh.triangle(centre, next_inner, inner);
            mesh.triangle(inner, next_inner, next_outer);
            mesh.triangle(inner, next_outer, outer);
        } else {
            mesh.triangle(centre, inner, next_inner);
            mesh.triangle(inner, next_outer, next_inner);
            mesh.triangle(inner, outer, next_outer);
        }
    }
    mesh
}

/// Of the solids her pointer's line of sight meets, the one her press falls on: each given by
/// how far along the line it is met, whether it is part of the ground, and whether it takes a
/// press. The number of the first that stands in the way, where that one takes a press.
///
/// A solid that stands hides what stands behind it, whether or not it takes a press: nobody
/// presses what she cannot see. A part of the ground that takes none lies *on* the ground
/// beneath it: a rug on a room's floor, a slab on a plot. Her press on it is a press on that
/// ground, since a floor is laid flat beneath everything and hides nothing that stands.
#[must_use]
pub fn pressed(met: impl IntoIterator<Item = (f64, bool, bool)>) -> Option<usize> {
    let mut first: Option<(usize, f64, bool)> = None;
    for (number, (far, floor, takes)) in met.into_iter().enumerate() {
        if floor && !takes {
            continue;
        }
        if far.is_finite() && first.is_none_or(|(_, held, _)| far < held) {
            first = Some((number, far, takes));
        }
    }
    first
        .filter(|(.., takes)| *takes)
        .map(|(number, ..)| number)
}

/// A line of sight: where it begins, and the way it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// Where it begins.
    pub from: Point,
    /// The way it runs; any length but nought.
    pub towards: Point,
}

impl Ray {
    /// The point `far` along the ray, in lengths of its direction.
    #[must_use]
    pub fn at(&self, far: f64) -> Point {
        [
            self.from[0] + self.towards[0] * far,
            self.from[1] + self.towards[1] * far,
            self.from[2] + self.towards[2] * far,
        ]
    }

    /// The ray as a thing turned by `turn` radians about its own upright axis at `place` meets
    /// it: in the thing's own measure, about its middle.
    fn within(&self, place: Point, turn: f64) -> Self {
        let (sin, cos) = turn.sin_cos();
        // A thing turned by `turn` has the ray turned back by as much.
        let back = |of: Point| [of[0] * cos - of[2] * sin, of[1], of[0] * sin + of[2] * cos];
        Self {
            from: back([
                self.from[0] - place[0],
                self.from[1] - place[1],
                self.from[2] - place[2],
            ]),
            towards: back(self.towards),
        }
    }

    /// How far along the ray it meets a block of `size` about `place`, turned by `turn` radians
    /// about its upright axis; nothing where it misses.
    #[must_use]
    pub fn meets_block(&self, place: Point, size: Point, turn: f64) -> Option<f64> {
        let ray = self.within(place, turn);
        let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
        for axis in 0..3 {
            let (Some(from), Some(towards), Some(size)) =
                (ray.from.get(axis), ray.towards.get(axis), size.get(axis))
            else {
                continue;
            };
            let half = size.abs() / 2.0;
            if towards.abs() < f64::EPSILON {
                if from.abs() > half {
                    return None;
                }
                continue;
            }
            let (one, other) = ((-half - from) / towards, (half - from) / towards);
            near = near.max(one.min(other));
            far = far.min(one.max(other));
        }
        (near <= far && far >= 0.0).then_some(near.max(0.0))
    }

    /// How far along the ray it meets an upright cylinder of `radius` and `height` about
    /// `place`; nothing where it misses.
    #[must_use]
    pub fn meets_cylinder(&self, place: Point, radius: f64, height: f64) -> Option<f64> {
        let ray = self.within(place, 0.0);
        let half = height.abs() / 2.0;
        let mut nearest: Option<f64> = None;
        let mut take = |far: f64| {
            if far >= 0.0 && nearest.is_none_or(|held| far < held) {
                nearest = Some(far);
            }
        };
        // Its wall.
        let (a, b, c) = (
            ray.towards[0] * ray.towards[0] + ray.towards[2] * ray.towards[2],
            2.0 * (ray.from[0] * ray.towards[0] + ray.from[2] * ray.towards[2]),
            ray.from[0] * ray.from[0] + ray.from[2] * ray.from[2] - radius * radius,
        );
        let under = b * b - 4.0 * a * c;
        if a > f64::EPSILON && under >= 0.0 {
            for far in [
                (-b - under.sqrt()) / (2.0 * a),
                (-b + under.sqrt()) / (2.0 * a),
            ] {
                if ray.at(far)[1].abs() <= half {
                    take(far);
                }
            }
        }
        // Its top and its foot.
        if ray.towards[1].abs() > f64::EPSILON {
            for y in [half, -half] {
                let far = (y - ray.from[1]) / ray.towards[1];
                let at = ray.at(far);
                if at[0] * at[0] + at[2] * at[2] <= radius * radius {
                    take(far);
                }
            }
        }
        nearest
    }

    /// How far along the ray it meets a ball of `radius` about `place`; nothing where it
    /// misses.
    #[must_use]
    pub fn meets_ball(&self, place: Point, radius: f64) -> Option<f64> {
        let ray = self.within(place, 0.0);
        let (a, b, c) = (
            ray.towards[0] * ray.towards[0]
                + ray.towards[1] * ray.towards[1]
                + ray.towards[2] * ray.towards[2],
            2.0 * (ray.from[0] * ray.towards[0]
                + ray.from[1] * ray.towards[1]
                + ray.from[2] * ray.towards[2]),
            ray.from[0] * ray.from[0] + ray.from[1] * ray.from[1] + ray.from[2] * ray.from[2]
                - radius * radius,
        );
        let under = b * b - 4.0 * a * c;
        if a <= f64::EPSILON || under < 0.0 {
            return None;
        }
        [
            (-b - under.sqrt()) / (2.0 * a),
            (-b + under.sqrt()) / (2.0 * a),
        ]
        .into_iter()
        .find(|far| *far >= 0.0)
    }

    /// Where the ray meets the ground at the height `y`, so far to her right and so far
    /// towards her; nothing where it runs along the ground or away from it.
    #[must_use]
    pub fn meets_ground(&self, y: f64) -> Option<(f64, f64)> {
        if self.towards[1].abs() < f64::EPSILON {
            return None;
        }
        let far = (y - self.from[1]) / self.towards[1];
        (far >= 0.0).then(|| {
            let at = self.at(far);
            (at[0], at[2])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Mesh, Ray, arc, area, ball, block, cone, cylinder, eased, filled, pressed, prism, ring,
        shade,
    };

    #[test]
    fn a_press_falls_through_a_floor_that_takes_none_and_never_through_what_stands() {
        // Each: how far along her line of sight, whether it is part of the ground, whether it
        // takes a press. A solid she never meets is given as infinitely far.
        let never = f64::INFINITY;
        // A slab that takes no press lies on a plot that takes one: the press is the plot's.
        assert_eq!(pressed([(9.0, true, false), (9.1, true, true)]), Some(1));
        // A table on that slab takes its own press, being nearer.
        assert_eq!(
            pressed([(9.0, true, false), (9.1, true, true), (8.0, false, true)]),
            Some(2)
        );
        // A wall that takes none hides the table behind it: nothing is pressed.
        assert_eq!(pressed([(5.0, false, false), (8.0, false, true)]), None);
        // What is not met is not pressed, and nothing at all gives nothing.
        assert_eq!(pressed([(never, false, true), (7.0, true, true)]), Some(1));
        assert_eq!(pressed([(never, true, true)]), None);
        assert_eq!(pressed(std::iter::empty()), None);
    }

    #[test]
    fn a_part_of_a_ring_begins_at_the_far_side_and_runs_with_the_clock() {
        // A quarter of a ring from no turn: it begins straight beyond the middle and ends at
        // her right.
        let outline = arc(2.0, 1.0, 0.0, 0.25, 48);
        let (first, last_outer) = (outline[0], outline[outline.len() / 2 - 1]);
        assert!(
            first.0.abs() < 1e-9 && (first.1 + 2.0).abs() < 1e-9,
            "{first:?}"
        );
        assert!(
            (last_outer.0 - 2.0).abs() < 1e-9 && last_outer.1.abs() < 1e-9,
            "{last_outer:?}"
        );
        // It bounds a quarter of the band between its radii, less what straight sides cut off.
        let bounds = area(&outline).abs() / 2.0;
        let band = std::f64::consts::PI * (4.0 - 1.0) / 4.0;
        assert!((bounds - band).abs() < band * 0.01, "{bounds} of {band}");
        // And it is a body like any outline: every triangle of it faces out.
        faces_out(&prism(&outline));
    }

    #[test]
    fn a_part_of_a_ring_that_is_nothing_has_no_outline_and_a_whole_one_does_not_meet_itself() {
        assert_eq!(arc(2.0, 1.0, 0.0, 0.0, 48), []);
        assert_eq!(arc(1.0, 1.0, 0.0, 0.5, 48), []);
        assert_eq!(arc(f64::NAN, 1.0, 0.0, 0.5, 48), []);
        // A whole turn is cut just short of one: its two ends stand apart.
        let outline = arc(2.0, 1.5, 0.3, 4.0, 48);
        let (first, last_outer) = (outline[0], outline[outline.len() / 2 - 1]);
        assert!((first.0 - last_outer.0).hypot(first.1 - last_outer.1) > 1e-3);
        assert_eq!(
            filled(&outline).len(),
            outline.len() - 2,
            "it is filled whole"
        );
        // A band that reaches the middle is a sector with one point there.
        let sector = arc(1.0, 0.0, 0.0, 0.25, 48);
        assert_eq!(sector.last(), Some(&(0.0, 0.0)));
        faces_out(&prism(&sector));
    }

    /// Every triangle of `mesh` runs against the clock as seen from where its corners look.
    fn faces_out(mesh: &Mesh) {
        assert_eq!(mesh.points.len(), mesh.normals.len());
        assert!(mesh.triangles() > 0);
        for triangle in mesh.order.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|at| mesh.points[triangle[at] as usize]);
            let (ab, ac) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let looks = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            // A triangle with no area, as at a ball's foot and head, looks nowhere.
            if looks.iter().map(|part| part * part).sum::<f64>() < 1e-18 {
                continue;
            }
            for corner in triangle {
                let normal = mesh.normals[*corner as usize];
                let agrees = looks[0] * normal[0] + looks[1] * normal[1] + looks[2] * normal[2];
                assert!(agrees > 0.0, "a triangle is wound away from its corners");
            }
        }
    }

    #[test]
    fn every_form_is_wound_to_be_seen_from_outside() {
        faces_out(&block());
        faces_out(&cylinder(24));
        faces_out(&cone(24));
        faces_out(&ball(24));
        faces_out(&ring(0.5, 24));
        // An outline given with the clock and one given against it are both seen from outside.
        let ell = [
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ];
        faces_out(&prism(&ell));
        let mut back = ell;
        back.reverse();
        faces_out(&prism(&back));
    }

    #[test]
    fn a_block_is_one_across_about_its_middle() {
        assert_eq!(block().reach(), ([-0.5; 3], [0.5; 3]));
        assert_eq!(block().triangles(), 12);
    }

    #[test]
    fn an_eased_block_keeps_its_room_and_its_top_is_smaller_all_round_by_the_ease() {
        let mesh = eased([4.0, 1.0, 2.0], 0.25);
        // It stands in the room a plain block of its size stands in.
        assert_eq!(mesh.reach(), ([-2.0, -0.5, -1.0], [2.0, 0.5, 1.0]));
        // A top, a foot, four sides and four eased faces.
        assert_eq!(mesh.triangles(), 20);
        faces_out(&mesh);
        // Every corner that looks straight up is a corner of its top, which is smaller by the
        // ease at each edge.
        let top: Vec<[f64; 3]> = mesh
            .points
            .iter()
            .zip(&mesh.normals)
            .filter(|(_, normal)| normal[1] > 0.99)
            .map(|(point, _)| *point)
            .collect();
        assert_eq!(top.len(), 4);
        for point in top {
            assert!((point[0].abs() - 1.75).abs() < 1e-12 && (point[2].abs() - 0.75).abs() < 1e-12);
            assert!((point[1] - 0.5).abs() < 1e-12);
        }
        // Each eased face looks half up and half out.
        let sloped = mesh
            .normals
            .iter()
            .filter(|normal| normal[1] > 0.5 && normal[1] < 0.99);
        assert_eq!(sloped.count(), 16);
    }

    #[test]
    fn an_ease_greater_than_a_block_allows_is_the_greatest_it_allows() {
        // Half its depth here: its top is then a line, and nothing of it leaves its room.
        let most = eased([4.0, 3.0, 2.0], 9.0);
        assert_eq!(most.reach(), ([-2.0, -1.5, -1.0], [2.0, 1.5, 1.0]));
        assert!(most.points.iter().flatten().all(|part| part.is_finite()));
        faces_out(&most);
        // No ease, and one that is no number, give the room of a plain block.
        for ease in [0.0, -1.0, f64::NAN] {
            assert_eq!(eased([1.0; 3], ease).reach(), block().reach());
        }
        // A block of no size has corners and no room.
        assert_eq!(eased([0.0; 3], 0.1).reach(), ([0.0; 3], [0.0; 3]));
    }

    #[test]
    fn an_outline_with_a_notch_is_filled_by_two_fewer_triangles_than_it_has_corners() {
        let ell = [
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ];
        assert_eq!(filled(&ell).len(), 4);
        // No triangle reaches into the notch.
        for [a, b, c] in filled(&ell) {
            let middle = (
                (ell[a].0 + ell[b].0 + ell[c].0) / 3.0,
                (ell[a].1 + ell[b].1 + ell[c].1) / 3.0,
            );
            assert!(!(middle.0 > 1.0 && middle.1 > 1.0), "{middle:?}");
        }
    }

    #[test]
    fn a_shade_is_whole_within_its_outline_and_nothing_at_its_rim() {
        let cast = shade(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)], 0.5);
        assert_eq!(cast.tints.len(), cast.points.len());
        let (least, most) = cast.reach();
        assert!(least[0] < -1.3 && most[0] > 1.3);
        for (point, tint) in cast.points.iter().zip(&cast.tints) {
            let inside = point[0].abs() <= 1.0 + 1e-9 && point[2].abs() <= 1.0 + 1e-9;
            assert_eq!(tint[3], if inside { 1.0 } else { 0.0 });
        }
        faces_out(&cast);
    }

    fn down_at(x: f64, z: f64) -> Ray {
        Ray {
            from: [x, 10.0, z],
            towards: [0.0, -1.0, 0.0],
        }
    }

    #[test]
    fn a_ray_meets_what_it_points_at_and_nothing_beside_it() {
        // A block two wide, one high and one deep at the scene's middle, looked down on.
        assert_eq!(
            down_at(0.9, 0.0).meets_block([0.0, 0.5, 0.0], [2.0, 1.0, 1.0], 0.0),
            Some(9.0)
        );
        assert_eq!(
            down_at(0.9, 0.6).meets_block([0.0, 0.5, 0.0], [2.0, 1.0, 1.0], 0.0),
            None
        );
        // Turned a quarter, it reaches where it did not and no longer where it did.
        let quarter = std::f64::consts::FRAC_PI_2;
        assert!(
            down_at(0.0, 0.9)
                .meets_block([0.0, 0.5, 0.0], [2.0, 1.0, 1.0], quarter)
                .is_some()
        );
        assert_eq!(
            down_at(0.9, 0.0).meets_block([0.0, 0.5, 0.0], [2.0, 1.0, 1.0], quarter),
            None
        );
        assert_eq!(
            down_at(0.5, 0.5).meets_cylinder([0.0, 1.0, 0.0], 1.0, 2.0),
            Some(8.0)
        );
        assert_eq!(
            down_at(0.8, 0.8).meets_cylinder([0.0, 1.0, 0.0], 1.0, 2.0),
            None
        );
        assert_eq!(
            down_at(0.0, 0.0).meets_ball([0.0, 1.0, 0.0], 1.0),
            Some(8.0)
        );
        assert_eq!(down_at(1.1, 0.0).meets_ball([0.0, 1.0, 0.0], 1.0), None);
        assert_eq!(down_at(3.0, -2.0).meets_ground(0.0), Some((3.0, -2.0)));
    }
}
