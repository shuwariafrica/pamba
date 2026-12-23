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

    /// How many times its own size a thing facing her at `spot` is drawn; none where it stands
    /// at her eye or behind it, where nothing of it is seen.
    #[must_use]
    pub fn scale(&self, spot: (f64, f64, f64)) -> Option<f64> {
        let behind = self.eye - self.nearness(spot);
        (behind > self.eye * 0.05).then(|| self.eye / behind)
    }

    /// The matrix by which a thing is drawn whose own centre is the point it is turned and
    /// placed about: its stance, its place, the camera's turn, and the narrowing of what is
    /// further.
    #[must_use]
    pub fn matrix(&self, spot: (f64, f64, f64), stance: Stance) -> Matrix {
        let stood = match stance {
            // Turned back by what the camera turns, so that it faces her.
            Stance::Facing => and(&about_across(self.tilt), &about_upright(self.turn)),
            // Turned back by the camera's turn alone: it stands on the ground and faces her.
            Stance::Standing => about_upright(self.turn),
            // Its top away from her, its face up.
            Stance::Flat => about_across(std::f64::consts::FRAC_PI_2),
            Stance::Upright(by) => about_upright(finite(by.as_radians(), 0.0)),
        };
        let placed = and(&and(&stood, &moved(self.at(spot))), &self.turned());
        // What stands `z` towards her is drawn `eye / (eye - z)` times its size.
        let mut narrowing = IDENTITY;
        narrowing[2][3] = -1.0 / self.eye;
        and(&placed, &narrowing)
    }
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
