//! Where a thing of a scene is drawn, from where it stands and from where the scene is seen:
//! the rules, with no platform in them.
//!
//! A scene's own measure has its first axis to her right, its second up and its third towards
//! her, at no turn. The screen's has its second axis down. A matrix here is written as Windows
//! holds one: sixteen numbers row by row, applied to a point written as a row.

use crate::view::{Camera, Stance};

/// A matrix of four rows and four columns, row by row.
pub type Matrix = [[f64; 4]; 4];

const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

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

fn cell(matrix: &Matrix, row: usize, column: usize) -> f64 {
    matrix
        .get(row)
        .and_then(|row| row.get(column))
        .copied()
        .unwrap_or(0.0)
}

/// A turn about the upright axis.
fn about_upright(radians: f64) -> Matrix {
    let (sin, cos) = radians.sin_cos();
    [
        [cos, 0.0, -sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// A turn about the axis across.
fn about_across(radians: f64) -> Matrix {
    let (sin, cos) = radians.sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos, sin, 0.0],
        [0.0, -sin, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn moved(by: (f64, f64, f64)) -> Matrix {
    let mut made = IDENTITY;
    made[3] = [by.0, by.1, by.2, 1.0];
    made
}

fn finite(value: f64, otherwise: f64) -> f64 {
    if value.is_finite() { value } else { otherwise }
}

/// A scene as it is seen: its camera, and how many effective pixels a unit is at its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    turn: f64,
    tilt: f64,
    /// How far her eye stands from the scene's centre, in effective pixels.
    eye: f64,
    unit: f64,
}

impl Seen {
    /// A scene seen from `camera`, `unit` effective pixels to the unit. What is no number is
    /// taken as the calm first sight's.
    #[must_use]
    pub fn new(camera: Camera, unit: f64) -> Self {
        let unit = if unit.is_finite() && unit > 0.0 {
            unit
        } else {
            48.0
        };
        let distance = if camera.distance.is_finite() && camera.distance > 0.0 {
            camera.distance
        } else {
            Camera::FIRST.distance
        };
        Self {
            turn: finite(camera.turn.as_radians(), 0.0),
            tilt: finite(camera.tilt.as_radians(), 0.0),
            eye: distance * unit,
            unit,
        }
    }

    /// The scene turned as the camera sees it: about its upright axis, then tipped towards her.
    fn turned(&self) -> Matrix {
        and(&about_upright(-self.turn), &about_across(-self.tilt))
    }

    /// Where the centre of a thing at `spot` stands as the camera sees it, in effective pixels
    /// from the scene's centre: to her right, down the screen, and towards her.
    #[must_use]
    pub fn centre(&self, spot: (f64, f64, f64)) -> (f64, f64, f64) {
        let at = self.at(spot);
        let turned = and(&moved(at), &self.turned());
        (
            cell(&turned, 3, 0),
            cell(&turned, 3, 1),
            cell(&turned, 3, 2),
        )
    }

    /// `spot` in the screen's measure: effective pixels, its second axis down.
    fn at(&self, spot: (f64, f64, f64)) -> (f64, f64, f64) {
        (
            finite(spot.0, 0.0) * self.unit,
            -finite(spot.1, 0.0) * self.unit,
            finite(spot.2, 0.0) * self.unit,
        )
    }

    /// How near a thing at `spot` stands: what is nearer is drawn over what is further.
    #[must_use]
    pub fn nearness(&self, spot: (f64, f64, f64)) -> f64 {
        self.centre(spot).2
    }

    /// How near the farthest corner of a flat thing stands, `size` effective pixels wide and
    /// high, of `stance` at `spot`: what things are painted in the order of, the farthest
    /// first, so that a floor is painted beneath whatever stands anywhere on it and not only
    /// beneath what stands nearer than its middle.
    #[must_use]
    pub fn farthest(&self, spot: (f64, f64, f64), stance: Stance, size: (f64, f64)) -> f64 {
        let placed = and(
            &and(&self.stood(stance), &moved(self.at(spot))),
            &self.turned(),
        );
        let (half_wide, half_high) = (finite(size.0, 0.0) / 2.0, finite(size.1, 0.0) / 2.0);
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .into_iter()
            .map(|(across, down)| {
                let corner = and(&moved((across * half_wide, down * half_high, 0.0)), &placed);
                cell(&corner, 3, 2)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// How many times its own size a thing facing her at `spot` is drawn; none where it stands
    /// at her eye or behind it, where nothing of it is seen.
    #[must_use]
    pub fn scale(&self, spot: (f64, f64, f64)) -> Option<f64> {
        let behind = self.eye - self.nearness(spot);
        (behind > self.eye * 0.05).then(|| self.eye / behind)
    }

    /// How a thing of `stance` is turned where it stands, before the camera turns the scene.
    fn stood(&self, stance: Stance) -> Matrix {
        match stance {
            // Turned back by what the camera turns, so that it faces her.
            Stance::Facing => and(&about_across(self.tilt), &about_upright(self.turn)),
            // Turned back by the camera's turn alone: it stands on the ground and faces her.
            Stance::Standing => about_upright(self.turn),
            // Its top away from her, its face up.
            Stance::Flat => about_across(std::f64::consts::FRAC_PI_2),
            Stance::Upright(by) => about_upright(finite(by.as_radians(), 0.0)),
        }
    }

    /// Whether the face of a flat thing of `stance` at `spot` is turned towards her eye, so that
    /// its front is what she sees and not its back.
    #[must_use]
    pub fn faces_her(&self, spot: (f64, f64, f64), stance: Stance) -> bool {
        let turned = and(&self.stood(stance), &self.turned());
        // The way its face looks, as the camera sees it.
        let looks = (
            cell(&turned, 2, 0),
            cell(&turned, 2, 1),
            cell(&turned, 2, 2),
        );
        let centre = self.centre(spot);
        let to_eye = (-centre.0, -centre.1, self.eye - centre.2);
        looks.0 * to_eye.0 + looks.1 * to_eye.1 + looks.2 * to_eye.2 > 0.0
    }

    /// How much of the scene's light the face of a flat thing of `stance` takes, from 0 to 1:
    /// the light stands over her left shoulder at no turn and turns with the scene, as the sun
    /// stays where it is while she walks round a thing. A face turned from the light still takes
    /// what the sky gives.
    #[must_use]
    pub fn light(&self, stance: Stance) -> f64 {
        /// Where the light comes from, in the screen's measure: from her left, from above and
        /// from her side of the scene. Its length is one.
        const FROM: (f64, f64, f64) = (-0.347, -0.794, 0.496);
        /// What the sky gives a face the light does not reach.
        const SKY: f64 = 0.45;
        let stood = self.stood(stance);
        let looks = (cell(&stood, 2, 0), cell(&stood, 2, 1), cell(&stood, 2, 2));
        let taken = (looks.0 * FROM.0 + looks.1 * FROM.1 + looks.2 * FROM.2).clamp(0.0, 1.0);
        SKY + (1.0 - SKY) * taken
    }

    /// The matrix by which a thing is drawn whose own centre is the point it is turned and
    /// placed about: its stance, its place, the camera's turn, and the narrowing of what is
    /// further.
    #[must_use]
    pub fn matrix(&self, spot: (f64, f64, f64), stance: Stance) -> Matrix {
        let stood = self.stood(stance);
        let placed = and(&and(&stood, &moved(self.at(spot))), &self.turned());
        // What stands `z` towards her is drawn `eye / (eye - z)` times its size.
        let mut narrowing = IDENTITY;
        narrowing[2][3] = -1.0 / self.eye;
        and(&placed, &narrowing)
    }
}

/// One flat face of a solid: where its centre stands, how it stands there, and how large it is,
/// in the scene's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Where its centre stands.
    pub spot: (f64, f64, f64),
    /// How it stands there.
    pub stance: Stance,
    /// How wide and how high it is, as it stands.
    pub size: (f64, f64),
    /// Whether it is round: the top of a cylinder.
    pub round: bool,
}

fn length(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// The faces of a block whose centre stands at `at`, `size` wide, high and deep: its top, then
/// its four sides from the one towards her at no turn round by her right. Its foot is never
/// seen, since she never looks from beneath the ground.
#[must_use]
pub fn block(at: (f64, f64, f64), size: (f64, f64, f64)) -> [Face; 5] {
    use crate::view::Angle;
    let (wide, high, deep) = (length(size.0), length(size.1), length(size.2));
    let wall = |quarter: u8, spot, size| Face {
        spot,
        stance: Stance::Upright(Angle::degrees(f64::from(quarter) * 90.0)),
        size,
        round: false,
    };
    [
        Face {
            spot: (at.0, at.1 + high / 2.0, at.2),
            stance: Stance::Flat,
            size: (wide, deep),
            round: false,
        },
        wall(0, (at.0, at.1, at.2 + deep / 2.0), (wide, high)),
        wall(1, (at.0 + wide / 2.0, at.1, at.2), (deep, high)),
        wall(2, (at.0, at.1, at.2 - deep / 2.0), (wide, high)),
        wall(3, (at.0 - wide / 2.0, at.1, at.2), (deep, high)),
    ]
}

/// How many flat sides stand for a cylinder's round wall.
pub const SIDES: u8 = 16;

/// The faces of an upright cylinder whose centre stands at `at`, of `radius` and `height`: its
/// round top, then the flat sides that stand for its wall, from the one towards her at no turn
/// round by her right.
#[must_use]
pub fn cylinder(at: (f64, f64, f64), radius: f64, height: f64) -> Vec<Face> {
    use crate::view::Angle;
    let (radius, high) = (length(radius), length(height));
    let step = std::f64::consts::TAU / f64::from(SIDES);
    // Each side reaches from one corner of the wall's many-sided foot to the next, and stands
    // as far from the middle as the middle of that edge does.
    let (wide, out) = (
        2.0 * radius * (step / 2.0).sin(),
        radius * (step / 2.0).cos(),
    );
    let mut faces = vec![Face {
        spot: (at.0, at.1 + high / 2.0, at.2),
        stance: Stance::Flat,
        size: (2.0 * radius, 2.0 * radius),
        round: true,
    }];
    faces.extend((0..SIDES).map(|side| {
        let turn = f64::from(side) * step;
        Face {
            spot: (at.0 + out * turn.sin(), at.1, at.2 + out * turn.cos()),
            stance: Stance::Upright(Angle::radians(turn)),
            size: (wide, high),
            round: false,
        }
    }));
    faces
}

/// `matrix`, which draws a thing about its own centre, as the matrix of a square of side
/// `2 * half` in whose middle the thing stands: the middle is first brought to the square's
/// corner, where a matrix of Windows' is applied from, and what is drawn is then moved back.
#[must_use]
pub fn about_middle(matrix: &Matrix, half: f64) -> Matrix {
    and(
        &and(&moved((-half, -half, 0.0)), matrix),
        &moved((half, half, 0.0)),
    )
}

/// Where `matrix` draws the point `at` of what it is applied to: across and down, once what is
/// further is narrowed.
#[must_use]
pub fn drawn_at(matrix: &Matrix, at: (f64, f64)) -> (f64, f64) {
    let row = and(&moved((at.0, at.1, 0.0)), matrix);
    let depth = cell(&row, 3, 3);
    (cell(&row, 3, 0) / depth, cell(&row, 3, 1) / depth)
}

/// The camera `from`, turned by a drag of `by` effective pixels to the right and down: across
/// turns the scene about its upright axis, and down tips it towards her, between looking along
/// the ground and straight down on it.
#[must_use]
pub fn dragged(from: Camera, by: (f64, f64)) -> Camera {
    use crate::view::Angle;
    /// How far a drag of one effective pixel turns the scene, in degrees.
    const PER_PIXEL: f64 = 0.4;
    let tilt = (from.tilt.as_degrees() + finite(by.1, 0.0) * PER_PIXEL).clamp(0.0, 90.0);
    Camera {
        turn: Angle::degrees(from.turn.as_degrees() - finite(by.0, 0.0) * PER_PIXEL),
        tilt: Angle::degrees(tilt),
        distance: from.distance,
    }
}

#[cfg(test)]
mod solids {
    use super::{Seen, block, cylinder};
    use crate::view::{Angle, Camera, Stance};

    fn seen(turn: f64, tilt: f64) -> Seen {
        Seen::new(
            Camera {
                turn: Angle::degrees(turn),
                tilt: Angle::degrees(tilt),
                distance: 12.0,
            },
            48.0,
        )
    }

    /// Which faces of a block at the scene's centre she sees: its top, then its sides from the
    /// one towards her at no turn round by her right.
    fn shown(seen: &Seen) -> [bool; 5] {
        block((0.0, 0.0, 0.0), (2.0, 1.0, 2.0)).map(|face| seen.faces_her(face.spot, face.stance))
    }

    #[test]
    fn looked_at_along_the_ground_a_block_shows_the_side_towards_her_alone() {
        assert_eq!(shown(&seen(0.0, 0.0)), [false, true, false, false, false]);
    }

    #[test]
    fn looked_down_on_and_turned_a_block_shows_its_top_and_two_sides() {
        // Turned an eighth: what stood at her right has come towards her.
        assert_eq!(shown(&seen(45.0, 30.0)), [true, true, true, false, false]);
        assert_eq!(shown(&seen(-45.0, 30.0)), [true, true, false, false, true]);
        // From straight above, the top alone.
        assert_eq!(shown(&seen(0.0, 90.0)), [true, false, false, false, false]);
    }

    #[test]
    fn the_top_takes_most_light_and_the_side_turned_from_it_only_the_skys() {
        let seen = seen(30.0, 30.0);
        let [top, front, right, back, left] =
            block((0.0, 0.0, 0.0), (1.0, 1.0, 1.0)).map(|face| seen.light(face.stance));
        assert!(
            top > front && front > left && left > right,
            "{top} {front} {left} {right}"
        );
        assert!((right - 0.45).abs() < 1e-9 && (back - 0.45).abs() < 1e-9);
        // The light turns with the scene: a face is as bright from wherever she looks.
        let turned = super::Seen::new(
            Camera {
                turn: Angle::degrees(200.0),
                tilt: Angle::degrees(10.0),
                distance: 12.0,
            },
            48.0,
        );
        assert!((turned.light(Stance::Flat) - top).abs() < 1e-9);
    }

    #[test]
    fn a_cylinder_shows_its_top_and_the_half_of_its_wall_towards_her() {
        let seen = seen(0.0, 30.0);
        let faces = cylinder((0.0, 0.0, 0.0), 1.0, 2.0);
        assert_eq!(faces.len(), 17);
        let facing = faces
            .iter()
            .skip(1)
            .filter(|face| seen.faces_her(face.spot, face.stance))
            .count();
        // About half the wall, a side more or less for her eye standing near.
        assert!((7..=9).contains(&facing), "{facing}");
        assert!(
            faces
                .first()
                .is_some_and(|top| top.round && seen.faces_her(top.spot, top.stance))
        );
        // The sides meet edge to edge: each as wide as the wall's foot is between two corners.
        let wide = faces.get(1).map_or(0.0, |side| side.size.0);
        assert!((wide - 2.0 * (std::f64::consts::PI / 16.0).sin()).abs() < 1e-9);
    }

    #[test]
    fn a_floor_is_painted_before_what_stands_behind_its_middle() {
        let seen = seen(30.0, 30.0);
        // A floor ten units square, and a low thing standing three units behind its middle.
        let floor = seen.farthest((0.0, 0.0, 0.0), Stance::Flat, (480.0, 480.0));
        let behind = block((0.0, 0.25, -3.0), (1.0, 0.5, 1.0));
        for face in behind {
            let size = (face.size.0 * 48.0, face.size.1 * 48.0);
            assert!(seen.farthest(face.spot, face.stance, size) > floor);
        }
        // By their middles alone the floor would be painted over it.
        assert!(seen.nearness((0.0, 0.25, -3.0)) < seen.nearness((0.0, 0.0, 0.0)));
    }

    #[test]
    fn a_size_that_is_no_number_or_below_nought_is_no_size() {
        let faces = block((0.0, 0.0, 0.0), (f64::NAN, -3.0, 2.0));
        assert_eq!(
            faces.map(|face| face.size),
            [(0.0, 2.0), (0.0, 0.0), (2.0, 0.0), (0.0, 0.0), (2.0, 0.0)]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Seen, dragged};
    use crate::view::{Angle, Camera, Stance};

    fn near(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-6
    }

    const AHEAD: Camera = Camera {
        turn: Angle::ZERO,
        tilt: Angle::ZERO,
        distance: 10.0,
    };

    #[test]
    fn at_no_turn_a_thing_stands_right_up_and_near_as_its_place_says() {
        let seen = Seen::new(AHEAD, 50.0);
        let (right, down, towards) = seen.centre((2.0, 1.0, 3.0));
        assert!(near(right, 100.0) && near(down, -50.0) && near(towards, 150.0));
    }

    #[test]
    fn what_is_nearer_is_drawn_larger_and_what_is_at_the_centre_at_its_own_size() {
        let seen = Seen::new(AHEAD, 50.0);
        assert!(near(seen.scale((0.0, 0.0, 0.0)).unwrap_or(0.0), 1.0));
        // Half way to her eye, twice its size; as far again behind the centre, two thirds.
        assert!(near(seen.scale((0.0, 0.0, 5.0)).unwrap_or(0.0), 2.0));
        assert!(near(seen.scale((0.0, 0.0, -5.0)).unwrap_or(0.0), 2.0 / 3.0));
        assert_eq!(
            seen.scale((0.0, 0.0, 10.0)),
            None,
            "nothing at her eye is seen"
        );
    }

    #[test]
    fn a_quarter_turn_brings_what_stood_at_her_right_nearest() {
        let seen = Seen::new(
            Camera {
                turn: Angle::degrees(90.0),
                ..AHEAD
            },
            50.0,
        );
        let (right, _, towards) = seen.centre((2.0, 0.0, 0.0));
        assert!(near(right, 0.0), "it stands in the middle: {right}");
        assert!(near(towards, 100.0), "and towards her: {towards}");
    }

    #[test]
    fn tipped_a_quarter_turn_what_stood_further_stands_higher_on_the_screen() {
        let seen = Seen::new(
            Camera {
                tilt: Angle::degrees(90.0),
                ..AHEAD
            },
            50.0,
        );
        let (_, down, towards) = seen.centre((0.0, 0.0, -2.0));
        assert!(near(down, -100.0), "up the screen: {down}");
        assert!(near(towards, 0.0));
    }

    #[test]
    fn a_thing_that_faces_her_is_drawn_unturned_however_the_scene_is_turned() {
        let seen = Seen::new(
            Camera {
                turn: Angle::degrees(40.0),
                tilt: Angle::degrees(25.0),
                distance: 10.0,
            },
            50.0,
        );
        let matrix = seen.matrix((0.0, 0.0, 0.0), Stance::Facing);
        for (row, column, wanted) in [(0, 0, 1.0), (1, 1, 1.0), (0, 1, 0.0), (1, 0, 0.0)] {
            assert!(
                near(super::cell(&matrix, row, column), wanted),
                "{row},{column}: {matrix:?}"
            );
        }
    }

    #[test]
    fn a_thing_in_the_middle_of_its_square_is_drawn_about_where_its_place_is_seen() {
        let camera = Camera {
            turn: Angle::degrees(30.0),
            tilt: Angle::degrees(20.0),
            distance: 10.0,
        };
        let seen = Seen::new(camera, 50.0);
        let spot = (2.0, 1.0, -3.0);
        let (right, down, _) = seen.centre(spot);
        let scale = seen.scale(spot).unwrap_or(0.0);
        for stance in [
            Stance::Facing,
            Stance::Flat,
            Stance::Upright(Angle::degrees(45.0)),
        ] {
            let matrix = super::about_middle(&seen.matrix(spot, stance), 2048.0);
            let (across, beneath) = super::drawn_at(&matrix, (2048.0, 2048.0));
            assert!(near(across, 2048.0 + right * scale), "{stance:?}: {across}");
            assert!(
                near(beneath, 2048.0 + down * scale),
                "{stance:?}: {beneath}"
            );
        }
        // A thing that faces her is drawn at its scale, unsheared: a point ten to its right is
        // drawn ten scaled to the right and no higher or lower.
        let facing = super::about_middle(&seen.matrix(spot, Stance::Facing), 2048.0);
        let (across, beneath) = super::drawn_at(&facing, (2058.0, 2048.0));
        assert!(near(across, 2048.0 + (right + 10.0) * scale), "{across}");
        assert!(near(beneath, 2048.0 + down * scale), "{beneath}");
    }

    #[test]
    fn a_drag_across_turns_and_a_drag_down_tips_no_further_than_straight_down() {
        let made = dragged(AHEAD, (-100.0, 50.0));
        assert!(near(made.turn.as_degrees(), 40.0));
        assert!(near(made.tilt.as_degrees(), 20.0));
        assert!(near(
            dragged(AHEAD, (0.0, 10_000.0)).tilt.as_degrees(),
            90.0
        ));
        assert!(near(
            dragged(AHEAD, (0.0, -10_000.0)).tilt.as_degrees(),
            0.0
        ));
    }
}
