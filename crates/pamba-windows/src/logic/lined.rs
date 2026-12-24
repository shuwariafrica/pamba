//! A solid as a line drawing: the rules, with no platform in them.
//!
//! Under a contrast theme nothing is shaded, since a shade takes from the contrast she asked
//! for. A solid is then told from the ground and from its neighbours by its edges alone, so
//! each is drawn in two colours: what is of the line's colour, and what is of the fill's.
//!
//! **Flat faces.** The body itself is drawn in the line's colour, and over each face lies a
//! skin of the fill's colour, a line's thickness short of the face's edges and a hair proud
//! of it. Every edge of the body is then a line, whatever stands behind it: two boxes that
//! touch show the line between them.
//!
//! **Round walls** have no edge where they turn away from her, so about a round body stands
//! its own form a line's thickness larger and seen from within: only the part of it that
//! lies beyond the body's rim is seen, and that is its outline.

use std::collections::HashMap;

use super::gathered::{Stood, UNTURNED, gathered};
use super::solid::{self, Mesh, Point, area, disc, filled, length, round, unit, wall};

/// How a line drawing is measured, in the measure of the solid it is made for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// How thick a line is.
    pub thick: f64,
    /// How far a skin stands proud of the face it lies on, so that it is drawn over it.
    pub proud: f64,
    /// Whether the fill is what stands out from the page and the lines are of the page's own
    /// colour. A face with no room for a skin within its lines is then covered whole, so
    /// that a thin thing is drawn in what stands out either way: a post of a filled kind is
    /// a filled post, and one of an empty kind is a line.
    pub filled: bool,
}

impl Line {
    /// Whether a face so long along one of its sides has room for a skin within its lines.
    fn has_room(self, long: f64) -> bool {
        long > 2.5 * self.thick
    }

    /// How far short of a face's edge a skin stands along a side so long: a line's thickness
    /// where there is room, nothing where the face is covered whole, and none where the face
    /// has no skin.
    fn short(self, long: f64) -> Option<f64> {
        if self.has_room(long) {
            Some(self.thick)
        } else {
            self.filled.then_some(0.0)
        }
    }
}

/// A form as a line drawing has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lined {
    /// What is drawn in the line's colour.
    pub lines: Mesh,
    /// What is drawn in the fill's colour.
    pub fill: Mesh,
}

/// `more` written after what `mesh` holds.
fn join(mesh: &mut Mesh, more: &Mesh) {
    let first = u32::try_from(mesh.points.len()).unwrap_or(u32::MAX);
    mesh.points.extend_from_slice(&more.points);
    mesh.normals.extend_from_slice(&more.normals);
    mesh.order
        .extend(more.order.iter().map(|corner| corner + first));
}

/// `mesh`, made at a size of one, at the size `scale` along each of its axes.
#[must_use]
pub fn sized(mesh: &Mesh, scale: Point) -> Mesh {
    gathered(&[Stood {
        mesh,
        scale,
        turn: UNTURNED,
        place: [0.0; 3],
    }])
}

/// `mesh` a line's thickness larger and seen from within: each corner moved out by `thick`
/// along every way the surface looks there, and each triangle turned about. Drawn with the
/// mesh, only what lies beyond the mesh's rim is seen of it.
#[must_use]
pub fn hull(mesh: &Mesh, thick: f64) -> Mesh {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a corner's place is held to a part in four thousand to find the corners that share it"
    )]
    let key = |point: Point| point.map(|part| (part * 4096.0).round() as i64);
    // Every way the surface looks at each place: a block's corner has three.
    let mut ways: HashMap<[i64; 3], Vec<Point>> = HashMap::new();
    for (point, normal) in mesh.points.iter().zip(&mesh.normals) {
        let held = ways.entry(key(*point)).or_default();
        let same = held
            .iter()
            .any(|way| way[0] * normal[0] + way[1] * normal[1] + way[2] * normal[2] > 0.999);
        if !same {
            held.push(*normal);
        }
    }
    let mut out = Mesh::default();
    for (point, normal) in mesh.points.iter().zip(&mesh.normals) {
        let mut push = [0.0; 3];
        for way in ways.get(&key(*point)).map_or(&[][..], Vec::as_slice) {
            push = [push[0] + way[0], push[1] + way[1], push[2] + way[2]];
        }
        // A point where many faces meet is not thrown far out.
        let long = length(push);
        let by = if long > 2.0 { 2.0 / long } else { 1.0 } * thick;
        out.points.push([
            point[0] + push[0] * by,
            point[1] + push[1] * by,
            point[2] + push[2] * by,
        ]);
        out.normals.push([-normal[0], -normal[1], -normal[2]]);
    }
    for triangle in mesh.order.as_chunks::<3>().0 {
        out.order.extend([triangle[0], triangle[2], triangle[1]]);
    }
    out
}

/// A block so wide, so high and so deep about its middle.
#[must_use]
pub fn block(size: Point, line: Line) -> Lined {
    let lines = sized(&solid::block(), size);
    let half = size.map(|side| side / 2.0);
    let mut fill = Mesh::default();
    // Each face by the way it looks and the two ways that run along it, the first turned
    // into the second against the clock as seen from outside.
    let faces: [(usize, f64, usize, usize); 6] = [
        (0, 1.0, 1, 2),
        (0, -1.0, 2, 1),
        (1, 1.0, 2, 0),
        (1, -1.0, 0, 2),
        (2, 1.0, 0, 1),
        (2, -1.0, 1, 0),
    ];
    for (looks, side, first, second) in faces {
        let (Some(out), Some(along), Some(up)) =
            (half.get(looks), half.get(first), half.get(second))
        else {
            continue;
        };
        // Where either side has no room, the whole face is one or the other.
        let (Some(short_along), Some(short_up)) = (line.short(2.0 * along), line.short(2.0 * up))
        else {
            continue;
        };
        let (short_along, short_up) = if short_along == 0.0 || short_up == 0.0 {
            (0.0, 0.0)
        } else {
            (short_along, short_up)
        };
        let corner = |a: f64, b: f64| {
            let mut point = [0.0; 3];
            if let Some(part) = point.get_mut(looks) {
                *part = side * (out + line.proud);
            }
            if let Some(part) = point.get_mut(first) {
                *part = a * (along - short_along);
            }
            if let Some(part) = point.get_mut(second) {
                *part = b * (up - short_up);
            }
            point
        };
        let mut normal = [0.0; 3];
        if let Some(part) = normal.get_mut(looks) {
            *part = side;
        }
        fill.quad(
            [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ],
            normal,
        );
    }
    Lined { lines, fill }
}

/// An upright cylinder of this radius and this height about its middle.
#[must_use]
pub fn cylinder(radius: f64, high: f64, sides: u32, line: Line) -> Lined {
    let body = sized(&solid::cylinder(sides), [radius, high, radius]);
    let mut lines = hull(&body, line.thick);
    join(&mut lines, &body);
    let mut fill = Mesh::default();
    let sides = sides.max(3);
    if let Some(short) = line.short(high) {
        let stands = radius + line.proud;
        wall(
            &mut fill,
            sides,
            stands,
            stands,
            -high / 2.0 + short,
            high / 2.0 - short,
            true,
        );
    }
    if let Some(short) = line.short(2.0 * radius) {
        disc(
            &mut fill,
            sides,
            high / 2.0 + line.proud,
            radius - short,
            true,
        );
    }
    Lined { lines, fill }
}

/// An upright ring of this outer radius, hollow within `inner`, and this high about its
/// middle.
#[must_use]
pub fn ring(outer: f64, inner: f64, high: f64, sides: u32, line: Line) -> Lined {
    let share = if outer > 0.0 { inner / outer } else { 0.0 };
    let body = sized(&solid::ring(share, sides), [outer, high, outer]);
    let mut lines = hull(&body, line.thick);
    join(&mut lines, &body);
    let mut fill = Mesh::default();
    let sides = sides.max(3);
    if let Some(short) = line.short(high) {
        let stands = outer + line.proud;
        wall(
            &mut fill,
            sides,
            stands,
            stands,
            -high / 2.0 + short,
            high / 2.0 - short,
            true,
        );
    }
    if let Some(short) = line.short(outer - inner) {
        let (y, up) = (high / 2.0 + line.proud, [0.0, 1.0, 0.0]);
        let (far, near) = (outer - short, inner + short);
        let corners: Vec<(u32, u32)> = (0..=sides)
            .map(|side| {
                let (x, z) = round(side, sides);
                (
                    fill.corner([x * far, y, z * far], up),
                    fill.corner([x * near, y, z * near], up),
                )
            })
            .collect();
        for pair in corners.windows(2) {
            let [(out_here, in_here), (out_next, in_next)] = pair else {
                continue;
            };
            fill.triangle(*out_here, *in_here, *in_next);
            fill.triangle(*out_here, *in_next, *out_next);
        }
    }
    Lined { lines, fill }
}

/// `outline` drawn a line's thickness within itself: each corner moved in along the line
/// that halves its angle. Nothing where the outline has no room for it.
fn inset(outline: &[(f64, f64)], thick: f64) -> Option<Vec<(f64, f64)>> {
    let with_clock = area(outline) > 0.0;
    let many = outline.len();
    // The way into the outline from a side that runs along `along`.
    let inward = |along: (f64, f64)| {
        let long = along.0.hypot(along.1);
        if long <= 0.0 {
            return (0.0, 0.0);
        }
        let (x, z) = (along.0 / long, along.1 / long);
        if with_clock { (-z, x) } else { (z, -x) }
    };
    let mut within = Vec::with_capacity(many);
    for at in 0..many {
        let (Some(before), Some(here), Some(after)) = (
            outline.get((at + many - 1) % many),
            outline.get(at),
            outline.get((at + 1) % many),
        ) else {
            continue;
        };
        let (one, two) = (
            inward((here.0 - before.0, here.1 - before.1)),
            inward((after.0 - here.0, after.1 - here.1)),
        );
        // How much the two ways agree: the sharper the corner, the further in it moves.
        let agree = (1.0 + one.0 * two.0 + one.1 * two.1).max(0.25);
        within.push((
            here.0 + (one.0 + two.0) * thick / agree,
            here.1 + (one.1 + two.1) * thick / agree,
        ));
    }
    if within.len() < 3 || within.len() != many {
        return None;
    }
    // An outline with no room for its lines turns through itself: a side of it then runs the
    // other way than the side it came from.
    let runs_on = (0..many).all(|at| {
        let side = |of: &[(f64, f64)]| {
            let (Some(here), Some(next)) = (of.get(at), of.get((at + 1) % many)) else {
                return (0.0, 0.0);
            };
            (next.0 - here.0, next.1 - here.1)
        };
        let (was, now) = (side(outline), side(&within));
        was.0 * now.0 + was.1 * now.1 > 0.0
    });
    runs_on.then_some(within)
}

/// An outline on the ground raised this high about its middle.
#[must_use]
pub fn prism(outline: &[(f64, f64)], high: f64, line: Line) -> Lined {
    let outline: Vec<(f64, f64)> = outline
        .iter()
        .copied()
        .filter(|(x, z)| x.is_finite() && z.is_finite())
        .collect();
    let lines = sized(&solid::prism(&outline), [1.0, high, 1.0]);
    let mut fill = Mesh::default();
    if outline.len() < 3 {
        return Lined { lines, fill };
    }
    let with_clock = area(&outline) > 0.0;
    let top = inset(&outline, line.thick).or_else(|| line.filled.then(|| outline.clone()));
    if let Some(within) = top {
        let (y, up) = (high / 2.0 + line.proud, [0.0, 1.0, 0.0]);
        let corners: Vec<u32> = within
            .iter()
            .map(|(x, z)| fill.corner([*x, y, *z], up))
            .collect();
        for [one, two, three] in filled(&within) {
            let (Some(&one), Some(&two), Some(&three)) =
                (corners.get(one), corners.get(two), corners.get(three))
            else {
                continue;
            };
            if with_clock {
                fill.triangle(one, three, two);
            } else {
                fill.triangle(one, two, three);
            }
        }
    }
    if let Some(short) = line.short(high) {
        let (low, top) = (-high / 2.0 + short, high / 2.0 - short);
        for at in 0..outline.len() {
            let (Some(&here), Some(&next)) =
                (outline.get(at), outline.get((at + 1) % outline.len()))
            else {
                continue;
            };
            let along = (next.0 - here.0, next.1 - here.1);
            let long = along.0.hypot(along.1);
            let Some(short) = line.short(long).filter(|_| long > 0.0) else {
                continue;
            };
            let step = (along.0 / long * short, along.1 / long * short);
            let normal = unit(if with_clock {
                [along.1, 0.0, -along.0]
            } else {
                [-along.1, 0.0, along.0]
            });
            let out = (normal[0] * line.proud, normal[2] * line.proud);
            let (here, next) = (
                (here.0 + step.0 + out.0, here.1 + step.1 + out.1),
                (next.0 - step.0 + out.0, next.1 - step.1 + out.1),
            );
            let (foot_here, foot_next) = ([here.0, low, here.1], [next.0, low, next.1]);
            let (head_here, head_next) = ([here.0, top, here.1], [next.0, top, next.1]);
            if with_clock {
                fill.quad([foot_next, foot_here, head_here, head_next], normal);
            } else {
                fill.quad([foot_here, foot_next, head_next, head_here], normal);
            }
        }
    }
    Lined { lines, fill }
}

/// A body with no flat face to lay a skin on, as a ball, a cone, a form of the program's own:
/// the body in the fill's colour, with its outline about it.
#[must_use]
pub fn rounded(body: Mesh, line: Line) -> Lined {
    Lined {
        lines: hull(&body, line.thick),
        fill: body,
    }
}

/// A body that is seen through, as glass about what it holds: its outline alone, with what
/// stands inside it seen whole. The body seen from within is drawn in the fill's colour, and
/// about it the same a line's thickness larger in the line's: of the two only the rim shows,
/// and both lie behind whatever the body holds.
#[must_use]
pub fn hollow(body: &Mesh, line: Line) -> Lined {
    Lined {
        lines: hull(body, line.thick),
        fill: hull(body, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::{Line, block, cylinder, hollow, hull, inset, prism, ring, rounded};
    use crate::logic::solid::{self, Mesh, Point};

    const LINE: Line = Line {
        thick: 0.05,
        proud: 0.01,
        filled: false,
    };

    /// Six times the room a closed mesh holds: above nought where it is seen from outside.
    fn holds(mesh: &Mesh) -> f64 {
        mesh.order
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| {
                let at = |corner: u32| {
                    mesh.points
                        .get(corner as usize)
                        .copied()
                        .unwrap_or([0.0; 3])
                };
                let (a, b, c): (Point, Point, Point) =
                    (at(triangle[0]), at(triangle[1]), at(triangle[2]));
                a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum()
    }

    #[test]
    fn a_block_has_a_skin_on_each_face_that_has_room_for_one() {
        let lined = block([2.0, 1.0, 1.0], LINE);
        assert_eq!(lined.fill.triangles(), 12);
        assert_eq!(lined.lines.triangles(), 12);
        // A shelf's upright has no room on any face: it is a line whole.
        assert_eq!(block([0.1, 2.0, 0.1], LINE).fill.triangles(), 0);
        // A slab has room on its top and its foot alone.
        assert_eq!(block([1.0, 0.1, 1.0], LINE).fill.triangles(), 4);
    }

    #[test]
    fn a_thin_thing_of_a_filled_kind_is_covered_whole() {
        let filled = Line {
            filled: true,
            ..LINE
        };
        // Every face of a post has its skin, to the face's own edges.
        let post = block([0.1, 2.0, 0.1], filled);
        assert_eq!(post.fill.triangles(), 12);
        let (least, most) = post.fill.reach();
        assert!((most[1] - (1.0 + LINE.proud)).abs() < 1e-9);
        assert!((least[0] + (0.05 + LINE.proud)).abs() < 1e-9);
        // A rod likewise.
        assert_eq!(cylinder(0.04, 1.0, 16, filled).fill.triangles(), 32 + 16);
    }

    #[test]
    fn a_skin_stands_a_lines_thickness_short_of_its_faces_edges_and_proud_of_it() {
        let lined = block([2.0, 1.0, 1.0], LINE);
        let (least, most) = lined.fill.reach();
        for (axis, half) in [1.0, 0.5, 0.5].into_iter().enumerate() {
            assert!((most[axis] - (half + LINE.proud)).abs() < 1e-9, "{axis}");
            assert!((least[axis] + (half + LINE.proud)).abs() < 1e-9, "{axis}");
        }
        // No corner of a skin lies in a line: each is short of two edges of its face.
        for point in &lined.fill.points {
            let short = point
                .iter()
                .zip([1.0, 0.5, 0.5])
                .filter(|(part, half)| (part.abs() - (half - LINE.thick)).abs() < 1e-9)
                .count();
            assert_eq!(short, 2, "{point:?}");
        }
    }

    #[test]
    fn a_skin_is_seen_from_outside() {
        for lined in [
            block([2.0, 1.0, 1.0], LINE),
            cylinder(0.6, 0.8, 24, LINE),
            prism(
                &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)],
                1.0,
                LINE,
            ),
            prism(
                &[(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)],
                1.0,
                LINE,
            ),
        ] {
            for triangle in lined.fill.order.as_chunks::<3>().0 {
                let at = |corner: u32| {
                    lined
                        .fill
                        .points
                        .get(corner as usize)
                        .copied()
                        .unwrap_or([0.0; 3])
                };
                let (a, b, c) = (at(triangle[0]), at(triangle[1]), at(triangle[2]));
                let (ab, ac) = (
                    [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                    [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
                );
                let looks = [
                    ab[1] * ac[2] - ab[2] * ac[1],
                    ab[2] * ac[0] - ab[0] * ac[2],
                    ab[0] * ac[1] - ab[1] * ac[0],
                ];
                // A triangle of a body about its own middle looks away from that middle.
                let away = looks[0] * a[0] + looks[1] * a[1] + looks[2] * a[2];
                assert!(away > 0.0, "{a:?} {b:?} {c:?}");
            }
        }
    }

    #[test]
    fn a_hull_is_the_body_a_lines_thickness_larger_and_seen_from_within() {
        let body = solid::block();
        let about = hull(&body, 0.1);
        let (least, most) = about.reach();
        for axis in 0..3 {
            assert!((most[axis] - 0.6).abs() < 1e-9);
            assert!((least[axis] + 0.6).abs() < 1e-9);
        }
        assert_eq!(about.triangles(), body.triangles());
        assert!(holds(&body) > 0.0);
        assert!(holds(&about) < 0.0);
    }

    #[test]
    fn a_round_body_keeps_its_own_colour_and_has_its_outline_about_it() {
        let ball = solid::ball(12);
        let lined = rounded(ball.clone(), LINE);
        assert_eq!(lined.fill, ball);
        let (_, most) = lined.lines.reach();
        assert!((most[1] - (1.0 + LINE.thick)).abs() < 1e-6);
    }

    #[test]
    fn what_is_seen_through_is_its_outline_with_nothing_before_what_it_holds() {
        let glass = hollow(&solid::block(), LINE);
        // Both parts are seen from within: neither stands before what the body holds.
        assert!(holds(&glass.fill) < 0.0);
        assert!(holds(&glass.lines) < 0.0);
        assert_eq!(glass.fill.reach(), solid::block().reach());
    }

    #[test]
    fn a_cylinder_and_a_ring_have_a_wall_and_a_top_within_their_lines() {
        let post = cylinder(0.5, 1.0, 16, LINE);
        // The wall's sixteen parts and the top's.
        assert_eq!(post.fill.triangles(), 32 + 16);
        let (least, most) = post.fill.reach();
        assert!((most[1] - (0.5 + LINE.proud)).abs() < 1e-9);
        assert!((least[1] + (0.5 - LINE.thick)).abs() < 1e-9);
        let rim = ring(1.0, 0.5, 0.2, 16, LINE);
        assert_eq!(rim.fill.triangles(), 32 + 32);
        // A rim too narrow for a skin is a line whole on its top.
        assert_eq!(ring(1.0, 0.95, 0.2, 16, LINE).fill.triangles(), 32);
    }

    #[test]
    fn an_outline_drawn_within_itself_keeps_its_shape() {
        let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let within = inset(&square, 0.1).unwrap_or_default();
        for (x, z) in &within {
            assert!((x.abs() - 0.9).abs() < 1e-9 && (z.abs() - 0.9).abs() < 1e-9);
        }
        // The other way round, it goes in the same.
        let other: Vec<(f64, f64)> = square.iter().rev().copied().collect();
        let within = inset(&other, 0.1).unwrap_or_default();
        for (x, z) in &within {
            assert!((x.abs() - 0.9).abs() < 1e-9 && (z.abs() - 0.9).abs() < 1e-9);
        }
        // One with no room for its lines has no skin.
        assert!(inset(&square, 1.2).is_none());
    }
}
