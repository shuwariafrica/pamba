//! Many solids as one mesh, a solid turned any way, and forms a program makes or brings: the
//! rules, with no platform in them.
//!
//! Windows' scene renderer keeps some 90 KB for each thing it draws, whatever the thing, and
//! nothing for a corner more in a mesh. So the solids of a scene that stand still are gathered
//! into few meshes, each solid's corners written where it stands, and a scene of a thousand
//! blocks is a handful of things to draw.

use std::collections::HashMap;
use std::f64::consts::TAU;

use super::solid::{Mesh, Point, Ray};

/// A turn in three dimensions, as the four numbers of a quaternion: the three of its axis and
/// the one beside them. It is the turn Windows' compositor makes of the same four numbers.
pub type Turn = [f64; 4];

/// No turn.
pub const UNTURNED: Turn = [0.0, 0.0, 0.0, 1.0];

/// A turn by `radians` about the line that runs `axis` through a thing's own middle. An axis
/// of no length is the upright one.
#[must_use]
pub fn about(axis: Point, radians: f64) -> Turn {
    let long = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let axis = if long.is_finite() && long > 0.0 {
        [axis[0] / long, axis[1] / long, axis[2] / long]
    } else {
        [0.0, 1.0, 0.0]
    };
    let radians = if radians.is_finite() { radians } else { 0.0 };
    let (sin, cos) = (radians / 2.0).sin_cos();
    [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]
}

/// `first` and then `then`, as one turn.
#[must_use]
pub fn and_then(first: Turn, then: Turn) -> Turn {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (first, then);
    [
        bw * ax + bx * aw + by * az - bz * ay,
        bw * ay - bx * az + by * aw + bz * ax,
        bw * az + bx * ay - by * ax + bz * aw,
        bw * aw - bx * ax - by * ay - bz * az,
    ]
}

/// `point` turned by `turn`.
#[must_use]
pub fn turned(turn: Turn, point: Point) -> Point {
    let [x, y, z, w] = turn;
    // The point, and twice the cross of the turn's axis with it, and with that again.
    let cross = |a: Point, b: Point| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let once = cross([x, y, z], point);
    let twice = cross([x, y, z], once);
    [
        point[0] + 2.0 * (w * once[0] + twice[0]),
        point[1] + 2.0 * (w * once[1] + twice[1]),
        point[2] + 2.0 * (w * once[2] + twice[2]),
    ]
}

/// Where a thing stands that says `spot` inside a group which stands at `place`, is turned by
/// `turn` and is drawn `size` times its own size: that many times as far from the group's
/// place as it says, turned as the group is.
#[must_use]
pub fn within(place: Point, turn: Turn, size: f64, spot: Point) -> Point {
    let turned = turned(turn, [spot[0] * size, spot[1] * size, spot[2] * size]);
    [
        place[0] + turned[0],
        place[1] + turned[1],
        place[2] + turned[2],
    ]
}

/// `point` turned back by `turn`.
#[must_use]
pub fn turned_back(turn: Turn, point: Point) -> Point {
    turned([-turn[0], -turn[1], -turn[2], turn[3]], point)
}

/// One solid as it stands: a mesh made about its own middle, scaled along its own axes,
/// turned, and set at a place.
#[derive(Clone, Debug)]
pub struct Stood<'a> {
    /// Its mesh, about its own middle.
    pub mesh: &'a Mesh,
    /// How many times its size it is along each of its own axes.
    pub scale: Point,
    /// How it is turned about its own middle.
    pub turn: Turn,
    /// Where its middle stands.
    pub place: Point,
}

impl Stood<'_> {
    /// A corner of the mesh where it stands.
    fn corner(&self, point: Point) -> Point {
        let scaled = [
            point[0] * self.scale[0],
            point[1] * self.scale[1],
            point[2] * self.scale[2],
        ];
        let turned = turned(self.turn, scaled);
        [
            turned[0] + self.place[0],
            turned[1] + self.place[1],
            turned[2] + self.place[2],
        ]
    }

    /// The way the surface looks at a corner, as it stands: a scale that is not the same along
    /// every axis leans it.
    fn looks(&self, normal: Point) -> Point {
        let part = |normal: f64, scale: f64| {
            if scale.abs() > f64::EPSILON {
                normal / scale
            } else {
                0.0
            }
        };
        let leaned = [
            part(normal[0], self.scale[0]),
            part(normal[1], self.scale[1]),
            part(normal[2], self.scale[2]),
        ];
        let long = (leaned[0] * leaned[0] + leaned[1] * leaned[1] + leaned[2] * leaned[2]).sqrt();
        let unit = if long > 0.0 {
            [leaned[0] / long, leaned[1] / long, leaned[2] / long]
        } else {
            normal
        };
        turned(self.turn, unit)
    }

    /// How far along `ray` it first meets the solid as it stands; nothing where it misses.
    #[must_use]
    pub fn met_by(&self, ray: &Ray) -> Option<f64> {
        // The ray in the mesh's own measure: taken from the solid's place, turned back, and
        // scaled back. How far along it something lies is the same in both measures.
        let back = |of: Point| {
            let turned = turned_back(self.turn, of);
            [
                turned[0] / self.scale[0],
                turned[1] / self.scale[1],
                turned[2] / self.scale[2],
            ]
        };
        if self.scale.iter().any(|scale| scale.abs() <= f64::EPSILON) {
            return None;
        }
        let within = Ray {
            from: back([
                ray.from[0] - self.place[0],
                ray.from[1] - self.place[1],
                ray.from[2] - self.place[2],
            ]),
            towards: back(ray.towards),
        };
        meets(&within, self.mesh)
    }

    /// As [`met_by`](Self::met_by), by the faces of the solid that look up alone, as it
    /// stands: a line of sight that comes on a side of it goes on through, to whatever
    /// stands behind. It is how a tall thing is pressed by its top and by nothing else.
    #[must_use]
    pub fn met_on_top_by(&self, ray: &Ray) -> Option<f64> {
        if self.scale.iter().any(|scale| scale.abs() <= f64::EPSILON) {
            return None;
        }
        let back = |of: Point| {
            let turned = turned_back(self.turn, of);
            [
                turned[0] / self.scale[0],
                turned[1] / self.scale[1],
                turned[2] / self.scale[2],
            ]
        };
        let within = Ray {
            from: back([
                ray.from[0] - self.place[0],
                ray.from[1] - self.place[1],
                ray.from[2] - self.place[2],
            ]),
            towards: back(ray.towards),
        };
        // A face looks up where it looks more up than any way aside.
        meets_where(&within, self.mesh, |looks| self.looks(looks)[1] > 0.7)
    }
}

/// The solids of `stood` as one mesh, each written where it stands.
#[must_use]
pub fn gathered(stood: &[Stood<'_>]) -> Mesh {
    let mut whole = Mesh::default();
    for one in stood {
        let first = u32::try_from(whole.points.len()).unwrap_or(u32::MAX);
        whole
            .points
            .extend(one.mesh.points.iter().map(|point| one.corner(*point)));
        whole
            .normals
            .extend(one.mesh.normals.iter().map(|normal| one.looks(*normal)));
        whole
            .order
            .extend(one.mesh.order.iter().map(|corner| corner + first));
    }
    // Where any of them says a colour for each corner, the whole does: a solid that says
    // none takes all of its paint at every corner.
    if stood.iter().any(|one| !one.mesh.tints.is_empty()) {
        for one in stood {
            let corners = one.mesh.points.len();
            whole.tints.extend(
                one.mesh
                    .tints
                    .iter()
                    .copied()
                    .chain(std::iter::repeat([1.0; 4]))
                    .take(corners),
            );
        }
    }
    whole
}

/// How far along `ray` it first meets a triangle of `mesh` that looks towards where the ray
/// comes from; nothing where it misses.
#[must_use]
pub fn meets(ray: &Ray, mesh: &Mesh) -> Option<f64> {
    meets_where(ray, mesh, |_| true)
}

/// As [`meets`], by those triangles alone of which `takes` says so, given the way each looks
/// in the mesh's own measure.
#[must_use]
pub fn meets_where(ray: &Ray, mesh: &Mesh, takes: impl Fn(Point) -> bool) -> Option<f64> {
    let (least, most) = mesh.reach();
    if !meets_room(ray, least, most) {
        return None;
    }
    let minus = |a: Point, b: Point| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: Point, b: Point| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut nearest: Option<f64> = None;
    for triangle in mesh.order.as_chunks::<3>().0 {
        let corner = |at: usize| {
            mesh.points
                .get(triangle.get(at).copied()? as usize)
                .copied()
        };
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
            continue;
        };
        let (ab, ac) = (minus(b, a), minus(c, a));
        let across = cross(ray.towards, ac);
        let facing = dot(ab, across);
        // Seen from behind, or edge on.
        if facing < 1e-12 {
            continue;
        }
        let from = minus(ray.from, a);
        let first = dot(from, across) / facing;
        if !(0.0..=1.0).contains(&first) {
            continue;
        }
        let along = cross(from, ab);
        let second = dot(ray.towards, along) / facing;
        if second < 0.0 || first + second > 1.0 {
            continue;
        }
        let far = dot(ac, along) / facing;
        if far > 0.0 && nearest.is_none_or(|held| far < held) && takes(cross(ab, ac)) {
            nearest = Some(far);
        }
    }
    nearest
}

/// Whether `ray` passes through the room between `least` and `most`.
fn meets_room(ray: &Ray, least: Point, most: Point) -> bool {
    let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
    for axis in 0..3 {
        let (Some(from), Some(towards), Some(least), Some(most)) = (
            ray.from.get(axis),
            ray.towards.get(axis),
            least.get(axis),
            most.get(axis),
        ) else {
            continue;
        };
        if towards.abs() < f64::EPSILON {
            if from < least || from > most {
                return false;
            }
            continue;
        }
        let (one, other) = ((least - from) / towards, (most - from) / towards);
        near = near.max(one.min(other));
        far = far.min(one.max(other));
    }
    near <= far && far >= 0.0
}

/// A mesh of `points` and `order` shaded as one rounded body: where triangles share a corner
/// the surface looks the way they do together, so no edge is seen between them.
#[must_use]
pub fn smooth(points: &[Point], order: &[u32]) -> Mesh {
    let mut normals = vec![[0.0_f64; 3]; points.len()];
    let mut kept = Vec::with_capacity(order.len());
    for triangle in order.as_chunks::<3>().0 {
        let corner = |at: usize| points.get(triangle.get(at).copied()? as usize).copied();
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
            continue;
        };
        let (ab, ac) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        // As long as the triangle is large, so a large face weighs more at a shared corner.
        let face = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        for corner in triangle {
            if let Some(normal) = normals.get_mut(*corner as usize) {
                for axis in 0..3 {
                    if let (Some(normal), Some(face)) = (normal.get_mut(axis), face.get(axis)) {
                        *normal += face;
                    }
                }
            }
        }
        kept.extend_from_slice(triangle);
    }
    for normal in &mut normals {
        let long = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        *normal = if long > 0.0 {
            [normal[0] / long, normal[1] / long, normal[2] / long]
        } else {
            [0.0, 1.0, 0.0]
        };
    }
    Mesh {
        points: points.to_vec(),
        normals,
        tints: Vec::new(),
        order: kept,
    }
}

/// A profile turned about the upright axis: `profile` gives each point of it from its foot to
/// its head, by how far from the axis and how high. A pawn, a vase, a dome.
#[must_use]
pub fn lathed(profile: &[(f64, f64)], sides: u32) -> Mesh {
    let sides = sides.max(3);
    let profile: Vec<(f64, f64)> = profile
        .iter()
        .copied()
        .filter(|(far, high)| far.is_finite() && high.is_finite())
        .map(|(far, high)| (far.max(0.0), high))
        .collect();
    let mut points = Vec::new();
    let mut order = Vec::new();
    let rings = u32::try_from(profile.len()).unwrap_or(0);
    for (far, high) in &profile {
        for side in 0..sides {
            let round = TAU * f64::from(side) / f64::from(sides);
            points.push([far * round.cos(), *high, far * round.sin()]);
        }
    }
    for ring in 0..rings.saturating_sub(1) {
        for side in 0..sides {
            let next = (side + 1) % sides;
            let (low, low_next) = (ring * sides + side, ring * sides + next);
            let (high, high_next) = (low + sides, low_next + sides);
            // Round from her right by towards her runs with the clock as seen from above.
            order.extend([low, high, high_next, low, high_next, low_next]);
        }
    }
    // Closed at its foot and its head where the profile does not come to the axis.
    for (ring, up) in [(0, false), (rings.saturating_sub(1), true)] {
        let Some((far, high)) = profile.get(ring as usize).copied() else {
            continue;
        };
        if far <= 0.0 || rings < 2 {
            continue;
        }
        let middle = u32::try_from(points.len()).unwrap_or(u32::MAX);
        points.push([0.0, high, 0.0]);
        for side in 0..sides {
            let (here, next) = (ring * sides + side, ring * sides + (side + 1) % sides);
            if up {
                order.extend([middle, next, here]);
            } else {
                order.extend([middle, here, next]);
            }
        }
    }
    smooth(&points, &order)
}

/// The parts of a model written in the Wavefront form (`.obj`), each by its name: the lines
/// `v` for a corner, `f` for a face of three corners or more, and `g` or `o` for the name of
/// the part that follows. The whole model is shaded as one rounded body, so parts that meet
/// show no edge between them. A corner may carry a colour after its place, as modelling
/// programs write one (`v x y z r g b`, each from nought to one): a model in which any corner
/// does is tinted by them, as [`Mesh::tinted`](crate::view::Mesh::tinted) tints, and a corner
/// that carries none is white. Everything else in the file is passed over, and a face that
/// names a corner the file does not hold is left out.
#[must_use]
pub fn wavefront(text: &str) -> Vec<(String, Mesh)> {
    let mut corners: Vec<Point> = Vec::new();
    // A colour for each corner, white where the file gives none; `coloured` once any gives one.
    let mut tints: Vec<[f64; 4]> = Vec::new();
    let mut coloured = false;
    let mut parts: Vec<(String, Vec<u32>)> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                let mut number = || words.next().and_then(|word| word.parse::<f64>().ok());
                if let (Some(x), Some(y), Some(z)) = (number(), number(), number())
                    && x.is_finite()
                    && y.is_finite()
                    && z.is_finite()
                {
                    corners.push([x, y, z]);
                    if let (Some(red), Some(green), Some(blue)) = (number(), number(), number())
                        && red.is_finite()
                        && green.is_finite()
                        && blue.is_finite()
                    {
                        coloured = true;
                        tints.push([
                            red.clamp(0.0, 1.0),
                            green.clamp(0.0, 1.0),
                            blue.clamp(0.0, 1.0),
                            1.0,
                        ]);
                    } else {
                        tints.push([1.0; 4]);
                    }
                } else {
                    // Kept, so that the corners after it keep their numbers.
                    corners.push([0.0, 0.0, 0.0]);
                    tints.push([1.0; 4]);
                }
            }
            Some("g" | "o") => {
                let name = words.collect::<Vec<_>>().join(" ");
                parts.push((name, Vec::new()));
            }
            Some("f") => {
                let many = i64::try_from(corners.len()).unwrap_or(i64::MAX);
                // A corner is named from one, or from the last backwards, and may carry more
                // after a stroke.
                let named: Option<Vec<u32>> = words
                    .map(|word| {
                        let number = word.split('/').next()?.parse::<i64>().ok()?;
                        let at = if number < 0 {
                            many + number
                        } else {
                            number - 1
                        };
                        (0..many).contains(&at).then(|| u32::try_from(at).ok())?
                    })
                    .collect();
                let Some(named) = named.filter(|named| named.len() >= 3) else {
                    continue;
                };
                if parts.is_empty() {
                    parts.push((String::new(), Vec::new()));
                }
                let Some((_, order)) = parts.last_mut() else {
                    continue;
                };
                // A face of more than three corners is a fan about its first.
                for pair in named.windows(2).skip(1) {
                    if let (Some(first), [second, third]) = (named.first(), pair) {
                        order.extend([*first, *second, *third]);
                    }
                }
            }
            _ => {}
        }
    }
    // The whole model is shaded as one body before it is parted, so that a corner two parts
    // share looks the same way in both and no seam of light runs along the border between them.
    let every: Vec<u32> = parts
        .iter()
        .flat_map(|(_, order)| order.iter().copied())
        .collect();
    let mut whole = smooth(&corners, &every);
    if coloured {
        whole.tints = tints;
    }
    parts
        .into_iter()
        .filter(|(_, order)| !order.is_empty())
        .map(|(name, order)| (name, part(&whole, &order)))
        .collect()
}

/// The corners of `whole` that a part names, as a mesh of its own that keeps the way each
/// corner looks in the whole.
fn part(whole: &Mesh, order: &[u32]) -> Mesh {
    let mut own: HashMap<u32, u32> = HashMap::new();
    let (mut points, mut normals, mut tints) = (Vec::new(), Vec::new(), Vec::new());
    let renumbered: Vec<u32> = order
        .iter()
        .map(|corner| {
            *own.entry(*corner).or_insert_with(|| {
                let at = *corner as usize;
                points.push(whole.points.get(at).copied().unwrap_or([0.0; 3]));
                normals.push(whole.normals.get(at).copied().unwrap_or([0.0, 1.0, 0.0]));
                if !whole.tints.is_empty() {
                    tints.push(whole.tints.get(at).copied().unwrap_or([1.0; 4]));
                }
                u32::try_from(points.len() - 1).unwrap_or(u32::MAX)
            })
        })
        .collect();
    Mesh {
        points,
        normals,
        tints,
        order: renumbered,
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use super::{
        Stood, UNTURNED, about, and_then, gathered, lathed, smooth, turned, wavefront, within,
    };
    use crate::logic::solid::{Ray, block};

    fn near(one: [f64; 3], other: [f64; 3]) -> bool {
        one.iter()
            .zip(other)
            .all(|(one, other)| (one - other).abs() < 1e-9)
    }

    #[test]
    fn a_quarter_turn_about_the_upright_axis_brings_what_stood_towards_her_to_her_right() {
        let turn = about([0.0, 1.0, 0.0], FRAC_PI_2);
        assert!(near(turned(turn, [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]));
        assert!(near(turned(turn, [0.0, 3.0, 0.0]), [0.0, 3.0, 0.0]));
        assert!(near(turned(UNTURNED, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]));
    }

    #[test]
    fn a_thing_in_a_group_drawn_at_half_its_size_stands_half_as_far_from_the_groups_place() {
        let place = [10.0, 0.0, -4.0];
        // Untouched at a size of one.
        assert!(near(
            within(place, UNTURNED, 1.0, [2.0, 1.0, 6.0]),
            [12.0, 1.0, 2.0]
        ));
        // Half the size: half as far each way, about the group's own place.
        assert!(near(
            within(place, UNTURNED, 0.5, [2.0, 1.0, 6.0]),
            [11.0, 0.5, -1.0]
        ));
        // And turned as the group is: what stood towards her now stands to her right.
        let quarter = about([0.0, 1.0, 0.0], FRAC_PI_2);
        assert!(near(
            within(place, quarter, 0.5, [0.0, 0.0, 6.0]),
            [13.0, 0.0, -4.0]
        ));
        // A group in a group is drawn at both sizes: the inner one's place is found by the
        // outer's size, and what stands in it by the two together.
        let inner = within(place, UNTURNED, 0.5, [4.0, 0.0, 0.0]);
        assert!(near(
            within(inner, UNTURNED, 0.5 * 0.5, [4.0, 0.0, 0.0]),
            [13.0, 0.0, -4.0]
        ));
    }

    #[test]
    fn two_turns_one_after_the_other_are_the_one_turn_of_both() {
        let (first, then) = (about([0.0, 1.0, 0.0], 0.7), about([1.0, 0.0, 0.0], -0.4));
        let point = [0.3, -1.2, 2.0];
        let both = turned(and_then(first, then), point);
        assert!(near(both, turned(then, turned(first, point))));
    }

    #[test]
    fn solids_gathered_stand_where_each_was_set_and_keep_their_triangles() {
        let unit = block();
        let stood = [
            Stood {
                mesh: &unit,
                scale: [2.0, 1.0, 1.0],
                turn: UNTURNED,
                place: [10.0, 0.0, 0.0],
            },
            Stood {
                mesh: &unit,
                scale: [1.0, 4.0, 1.0],
                turn: about([0.0, 1.0, 0.0], FRAC_PI_2),
                place: [0.0, 2.0, 5.0],
            },
        ];
        let whole = gathered(&stood);
        assert_eq!(whole.triangles(), 2 * unit.triangles());
        let (least, most) = whole.reach();
        assert!(near(least, [-0.5, -0.5, -0.5]) && near(most, [11.0, 4.0, 5.5]));
        // Every corner of a triangle is one the mesh holds.
        assert!(
            whole
                .order
                .iter()
                .all(|at| (*at as usize) < whole.points.len())
        );
    }

    #[test]
    fn a_ray_meets_a_solid_where_it_stands_turned_and_not_beside_it() {
        let unit = block();
        let stood = Stood {
            mesh: &unit,
            scale: [4.0, 1.0, 1.0],
            turn: about([0.0, 1.0, 0.0], FRAC_PI_2),
            place: [0.0, 0.0, 0.0],
        };
        let down = |x: f64, z: f64| Ray {
            from: [x, 10.0, z],
            towards: [0.0, -1.0, 0.0],
        };
        // Turned a quarter, its length runs towards her and not to her right.
        assert!((stood.met_by(&down(0.0, 1.8)).unwrap_or(0.0) - 9.5).abs() < 1e-9);
        assert_eq!(stood.met_by(&down(1.8, 0.0)), None);
    }

    #[test]
    fn solids_gathered_keep_the_colour_each_corner_was_given() {
        let plain = block();
        let mut tinted = block();
        tinted.tints = vec![[0.5, 0.25, 1.0, 1.0]; tinted.points.len()];
        let stood = |mesh| Stood {
            mesh,
            scale: [1.0, 1.0, 1.0],
            turn: about([0.0, 1.0, 0.0], 0.0),
            place: [0.0, 0.0, 0.0],
        };
        // One that says colours among one that says none: each corner of the whole has one.
        let whole = gathered(&[stood(&plain), stood(&tinted)]);
        assert_eq!(whole.tints.len(), whole.points.len());
        assert_eq!(whole.tints[0], [1.0; 4]);
        assert_eq!(whole.tints[plain.points.len()], [0.5, 0.25, 1.0, 1.0]);
        // Where none says any, the whole says none.
        assert_eq!(gathered(&[stood(&plain), stood(&plain)]).tints.len(), 0);
    }

    #[test]
    fn a_solid_pressed_by_its_top_alone_lets_a_line_of_sight_through_its_sides() {
        let unit = block();
        // A tall thin bar, three units high, at the scene's middle.
        let bar = Stood {
            mesh: &unit,
            scale: [1.0, 3.0, 0.4],
            turn: about([0.0, 1.0, 0.0], 0.0),
            place: [0.0, 1.5, 0.0],
        };
        // As a plan is seen, from above and before her: the line of sight that comes to the
        // ground `z` towards her. What stands `high` is seen 0.62 of that further up the
        // glass, which is where the line that comes to the ground that much further off
        // passes.
        let sight = |x: f64, z: f64| Ray {
            from: [x, 10.0, z + 6.2],
            towards: [0.0, -1.0, -0.62],
        };
        // On its top, three units up: both ways find it.
        assert!(bar.met_by(&sight(0.0, -1.86)).is_some());
        assert!(bar.met_on_top_by(&sight(0.0, -1.86)).is_some());
        // On its front, half way up: it is met, and by its top alone it is not.
        assert!(bar.met_by(&sight(0.0, -0.73)).is_some());
        assert_eq!(bar.met_on_top_by(&sight(0.0, -0.73)), None);
        // Beside it, neither.
        assert_eq!(bar.met_by(&sight(2.0, -1.86)), None);
    }

    #[test]
    fn a_smooth_mesh_looks_outward_at_each_corner_and_a_turned_profile_is_closed() {
        let pawn = lathed(&[(0.5, 0.0), (0.2, 0.6), (0.3, 0.9), (0.0, 1.1)], 12);
        assert!(pawn.triangles() > 60);
        for (point, normal) in pawn.points.iter().zip(&pawn.normals) {
            let out = point[0] * normal[0] + point[2] * normal[2];
            assert!(out > -1e-9, "{point:?} looks {normal:?}");
        }
        let flat = smooth(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]], &[0, 1, 2]);
        assert!(near(flat.normals[0], [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_corner_two_parts_of_a_model_share_looks_the_same_way_in_both() {
        // A roof of two slopes, each a part: along the ridge they share, each alone would look
        // its own slope's way, and a seam of light would run between them.
        let parts = wavefront(
            "v -1 0 -1\nv -1 0 1\nv 0 1 -1\nv 0 1 1\nv 1 0 -1\nv 1 0 1\n\
             g west\nf 1 2 4 3\ng east\nf 3 4 6 5\n",
        );
        let ridge = |part: usize| {
            let mesh = &parts[part].1;
            let at = mesh
                .points
                .iter()
                .position(|point| near(*point, [0.0, 1.0, 1.0]));
            mesh.normals[at.unwrap()]
        };
        assert!(near(ridge(0), ridge(1)));
        // And more upward than either slope by itself, which looks 45 degrees aside.
        assert!(ridge(0)[1] > 0.9);
    }

    #[test]
    fn a_model_is_read_by_its_parts_and_what_it_does_not_hold_is_left_out() {
        let parts = wavefront(
            "# a comment\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\ng front\nf 1 2 3 4\ng lost\nf 1 2 9\n\
             g back\nf -1/7 -2 -3\nvn 0 0 1\n",
        );
        let names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["front", "back"]);
        assert_eq!(parts[0].1.triangles(), 2);
        assert_eq!(parts[0].1.points.len(), 4);
        assert_eq!(parts[1].1.triangles(), 1);
    }
    #[test]
    fn a_wavefront_corner_may_carry_its_colour() {
        // One part whose corners carry colours, and one whose corners carry none: in a file
        // where any corner is coloured, every part is tinted and an uncoloured corner is white.
        let text = "o lit\nv 0 0 0 1 0 0\nv 1 0 0 0 1 0\nv 0 1 0 0 0 1\nf 1 2 3\n\
                    o plain\nv 0 0 1\nv 1 0 1\nv 0 1 1\nf 4 5 6\n";
        let parts = wavefront(text);
        assert_eq!(parts.len(), 2);
        assert_eq!(
            parts[0].1.tints,
            [
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0]
            ]
        );
        assert_eq!(parts[1].1.tints, [[1.0; 4]; 3]);
        // A file with no colour at any corner is tinted nowhere.
        let untinted: &[[f64; 4]] = &[];
        assert_eq!(
            wavefront("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")[0].1.tints,
            untinted
        );
    }
}
