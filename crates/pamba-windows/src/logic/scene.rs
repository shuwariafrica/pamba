//! Where a thing of a scene is drawn, from where it stands and from where the scene is seen:
//! the rules, with no platform in them.
//!
//! A scene's own measure has its first axis to her right, its second up and its third towards
//! her, at no turn. The screen's has its second axis down. A matrix here is written as Windows
//! holds one: sixteen numbers row by row, applied to a point written as a row.

use crate::logic::solid::Ray;
use crate::view::{Angle, Camera, Stance};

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

/// From how many units off one unit of a scene is as many effective pixels as the scene says.
pub const FOCAL: f64 = 12.0;

/// How far her eye stands from the glass, in the scene's units, before the scene's room is
/// known.
pub const EYE: f64 = 40.0;

/// The angle her eye takes a scene's room in from top to bottom, in degrees, where the scene
/// does not say: narrow, so that uprights stay upright, a room stays a rectangle and a thing's
/// far side is only a little smaller, as a place is drawn and not as a wide lens sees it.
pub const LENS: f64 = 13.0;

/// From where a scene's eye sees, as the scene says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eye {
    /// It takes the scene's room in at this angle from top to bottom, in degrees, whatever
    /// room the scene is given.
    Lens(f64),
    /// It stands this many effective pixels from the glass.
    Pixels(f64),
}

impl Default for Eye {
    fn default() -> Self {
        Self::Lens(LENS)
    }
}

impl Eye {
    /// How far the eye stands from the glass, in effective pixels, where the scene's room is
    /// `high` effective pixels high and a unit is `unit` of them. Before the room is known,
    /// and for a distance that is none, it stands [`EYE`] units off.
    #[must_use]
    pub fn pixels(self, high: f64, unit: f64) -> f64 {
        match self {
            Self::Lens(lens) if high.is_finite() && high > 0.0 => eye_for(lens, high),
            Self::Pixels(pixels) if pixels.is_finite() && pixels >= 1.0 => pixels,
            Self::Lens(_) | Self::Pixels(_) => EYE * unit,
        }
    }
}

/// How far an eye stands from the glass, in effective pixels, from where nothing is seen to
/// narrow.
pub const FAR: f64 = 1.0e7;

/// The tilt of the camera whose light a plan's bodies are given, in degrees. A plan is seen
/// from above, where the renderer's light, which stands with her, falls alike on a face that
/// looks up and on one that looks at her, and a body is one flat colour. So a plan's bodies
/// are made deeper before they are lit, by as much as has a face that looks up take the
/// light it would from a camera at this tilt: well above the face that looks at her, so
/// that a body reads as a body. It changes nothing of where anything is drawn: what stands
/// higher or nearer still covers what stands lower or further.
pub const LIT: f64 = 30.0;

/// How far an eye stands from the glass, in effective pixels, that takes a room `high`
/// effective pixels high in at an angle of `lens` degrees from top to bottom. At no angle
/// it stands so far that nothing narrows at all: lines that run side by side stay so.
#[must_use]
pub fn eye_for(lens: f64, high: f64) -> f64 {
    let lens = if lens.is_finite() {
        lens.clamp(0.0, 120.0)
    } else {
        LENS
    };
    if lens < 0.05 || !high.is_finite() || high <= 0.0 {
        return FAR;
    }
    (high / 2.0 / (lens.to_radians() / 2.0).tan()).clamp(1.0, FAR)
}

/// The flattest her hand tips a scene, in degrees above the ground: flatter, the ground closes
/// to a line and nothing on it can be told from what stands behind it.
pub const FLATTEST: f64 = 15.0;

/// The nearest and the furthest her eye may stand, in the scene's units.
const NEAREST: f64 = 1.0;
const FURTHEST: f64 = 240.0;

/// A scene as it is seen: its camera, and how many effective pixels a unit is where the camera
/// looks from [`FOCAL`] units off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    turn: f64,
    tilt: f64,
    /// How many times its size everything is drawn, for how near her eye stands.
    zoom: f64,
    /// How far her eye stands from the screen, in effective pixels: what is further narrows by
    /// it.
    eye: f64,
    unit: f64,
    /// What the camera looks at, in effective pixels, its second axis down.
    at: (f64, f64, f64),
    /// How what the camera has turned and tipped is laid out: `high` times as far up and
    /// down the glass, and `deep` times as near and as far. A camera lays nothing out: one
    /// and one.
    high: f64,
    deep: f64,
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
        let camera = held(camera);
        Self {
            turn: camera.turn.as_radians(),
            tilt: camera.tilt.as_radians(),
            zoom: FOCAL / camera.distance,
            eye: EYE * unit,
            unit,
            at: (
                camera.looks_at.0 * unit,
                -camera.looks_at.1 * unit,
                camera.looks_at.2 * unit,
            ),
            high: 1.0,
            deep: 1.0,
        }
    }

    /// The same scene seen as a plan, where `rise` says so: from straight above, with nothing
    /// narrowing, so that what lies on the ground is drawn where it is and as large as it
    /// is, and with each unit of a thing's height drawn `rise` units straight up the glass.
    /// How the camera is tipped is then not asked. With no rise, the sight as it was.
    #[must_use]
    pub fn oblique(mut self, rise: Option<f64>) -> Self {
        let Some(rise) = rise else {
            return self;
        };
        let rise = risen(rise);
        // A camera tipped so that a unit of height is `rise` times as long on the glass as a
        // unit of ground towards her, with nothing narrowing, and the whole then stretched
        // up and down the glass until that unit of ground is as long as one across: the
        // ground is true, and height is `rise` of itself straight up.
        self.tilt = 1.0_f64.atan2(rise);
        self.high = rise.hypot(1.0);
        // As deep as has a face that looks up lit as from a camera at `LIT`, and no deeper
        // than six times: a plan of next to no rise shows no fronts to tell from its tops.
        self.deep =
            (self.high * self.high * self.tilt.tan() / LIT.to_radians().tan()).clamp(1.0, 6.0);
        self.eye = f64::INFINITY;
        self
    }

    /// How what is tipped is laid out, up the glass and in depth: see
    /// [`oblique`](Self::oblique). What a platform's layer gives its compositor beside what
    /// [`drawn_by`](Self::drawn_by) gives.
    #[must_use]
    pub const fn laid_by(&self) -> (f64, f64) {
        (self.high, self.deep)
    }

    /// The tilt of a camera to which a face that looks up would look as it does to this
    /// sight once laid out, in radians: what the renderer's light on such a face is told by.
    #[must_use]
    pub fn lit(&self) -> f64 {
        // Measured on the counter of goods at a rise of 0.62, at three depths: the renderer
        // lights a face that looks up, once it is laid out, as this says to within two in a
        // hundred. A camera lays nothing out, and this is its own tilt.
        (self.tilt.sin() * self.high * self.high / self.deep).atan2(self.tilt.cos())
    }

    /// Laid out, as a matrix.
    fn laid(&self) -> Matrix {
        let mut laid = IDENTITY;
        laid[1][1] = self.high;
        laid[2][2] = self.deep;
        laid
    }

    /// What undoes [`laid`](Self::laid).
    fn unlaid(&self) -> Matrix {
        let mut unlaid = IDENTITY;
        unlaid[1][1] = 1.0 / self.high;
        unlaid[2][2] = 1.0 / self.deep;
        unlaid
    }

    /// How far her eye stands from the screen, in effective pixels: without end where the
    /// scene is seen as a plan, and nothing narrows.
    #[must_use]
    pub const fn eye(&self) -> f64 {
        self.eye
    }

    /// By how much of itself a thing is drawn the larger for each effective pixel it stands
    /// nearer, as a matrix holds it: nought less one over how far her eye stands.
    #[must_use]
    pub fn narrows(&self) -> f64 {
        if self.eye.is_infinite() {
            0.0
        } else {
            -1.0 / self.eye
        }
    }

    /// The same sight from an eye `eye` effective pixels from the screen, where the scene
    /// says how far its eye stands; as it was where it says nothing, or no length.
    #[must_use]
    pub fn seen_from(mut self, eye: Option<f64>) -> Self {
        if let Some(eye) = eye.filter(|eye| eye.is_finite() && *eye >= 1.0) {
            self.eye = eye;
        }
        self
    }

    /// How many effective pixels a unit is from [`FOCAL`] units off.
    #[must_use]
    pub const fn unit(&self) -> f64 {
        self.unit
    }

    /// The same sight with everything drawn `by` times its size: what [`fit`] gives for the
    /// room a scene stands in.
    #[must_use]
    pub fn fitted(mut self, by: f64) -> Self {
        if by.is_finite() && by > 0.0 {
            self.zoom *= by;
        }
        self
    }

    /// How far the scene is turned and tipped, in radians, how many times its size it is
    /// drawn, and what the camera looks at in effective pixels with its second axis down: what
    /// a platform's layer gives its compositor to draw by.
    #[must_use]
    pub const fn drawn_by(&self) -> (f64, f64, f64, (f64, f64, f64)) {
        (self.turn, self.tilt, self.zoom, self.at)
    }

    /// The scene turned as the camera sees it: about its upright axis, tipped towards her, and
    /// drawn as large as her eye is near.
    fn turned(&self) -> Matrix {
        let mut sized = IDENTITY;
        sized[0][0] = self.zoom;
        sized[1][1] = self.zoom;
        sized[2][2] = self.zoom;
        and(
            &and(
                &and(&about_upright(-self.turn), &about_across(-self.tilt)),
                &self.laid(),
            ),
            &sized,
        )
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

    /// `spot` in the screen's measure from what the camera looks at: effective pixels, its
    /// second axis down.
    fn at(&self, spot: (f64, f64, f64)) -> (f64, f64, f64) {
        (
            finite(spot.0, 0.0) * self.unit - self.at.0,
            -finite(spot.1, 0.0) * self.unit - self.at.1,
            finite(spot.2, 0.0) * self.unit - self.at.2,
        )
    }

    /// `spot` in effective pixels with its second axis down, from the scene's own centre: what
    /// a platform's layer gives its compositor beside what [`drawn_by`](Self::drawn_by) gives.
    #[must_use]
    pub fn pixels(&self, spot: (f64, f64, f64)) -> (f64, f64, f64) {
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
    /// high, of `stance` at `spot`: what flat things are painted in the order of, the farthest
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
        self.nearer(self.nearness(spot)).map(|by| self.zoom * by)
    }

    /// How many times larger a thing is drawn that stands `near` effective pixels towards
    /// her of what the camera looks at; none where it stands at her eye or behind it. Where
    /// nothing narrows, everything is drawn as large as it is.
    fn nearer(&self, near: f64) -> Option<f64> {
        if self.eye.is_infinite() {
            return Some(1.0);
        }
        let behind = self.eye - near;
        (behind > self.eye * 0.05).then(|| self.eye / behind)
    }

    /// Where a point at `spot` is drawn: so many effective pixels to the right of the scene's
    /// centre and so many down; none where it stands at her eye or behind it.
    #[must_use]
    pub fn drawn(&self, spot: (f64, f64, f64)) -> Option<(f64, f64)> {
        let centre = self.centre(spot);
        self.nearer(centre.2)
            .map(|by| (centre.0 * by, centre.1 * by))
    }

    /// How a thing of `stance` is turned where it stands, before the camera turns the scene.
    fn stood(&self, stance: Stance) -> Matrix {
        match stance {
            // Turned back by what the camera turns, so that it faces her.
            Stance::Facing => and(
                &and(&self.unlaid(), &about_across(self.tilt)),
                &about_upright(self.turn),
            ),
            // Turned back by the camera's turn alone: it stands on the ground and faces her.
            Stance::Standing => about_upright(self.turn),
            // Its top away from her, its face up.
            Stance::Flat => about_across(std::f64::consts::FRAC_PI_2),
            Stance::Upright(by) => about_upright(finite(by.as_radians(), 0.0)),
        }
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
        narrowing[2][3] = self.narrows();
        and(&placed, &narrowing)
    }

    /// The matrix by which a point of the scene, in the scene's own units with its second axis
    /// up, comes to stand on the glass: so many effective pixels to the right of the scene's
    /// centre, down from it, and towards her. What stands towards her is then drawn the larger
    /// by [`narrows`](Self::narrows), which this leaves out: a renderer that draws the scene's
    /// solids takes both, and draws each where [`drawn`](Self::drawn) says.
    #[must_use]
    pub fn glass(&self) -> Matrix {
        let mut measured = IDENTITY;
        measured[0][0] = self.unit;
        measured[1][1] = -self.unit;
        measured[2][2] = self.unit;
        and(
            &and(&measured, &moved((-self.at.0, -self.at.1, -self.at.2))),
            &self.turned(),
        )
    }

    /// The sight `share` of the way from this one to `other`, each of the values a platform's
    /// compositor draws by going evenly: where the camera stands between two of a glide's
    /// steps, as the compositor itself reckons it.
    #[must_use]
    pub fn toward(&self, other: &Self, share: f64) -> Self {
        let share = finite(share, 0.0).clamp(0.0, 1.0);
        let mix = |from: f64, to: f64| from + (to - from) * share;
        Self {
            turn: mix(self.turn, other.turn),
            tilt: mix(self.tilt, other.tilt),
            zoom: mix(self.zoom, other.zoom),
            at: (
                mix(self.at.0, other.at.0),
                mix(self.at.1, other.at.1),
                mix(self.at.2, other.at.2),
            ),
            ..*self
        }
    }

    /// The matrix by which a thing that is of the glass is drawn over `spot`: at its own size,
    /// its centre on the whole pixel nearest to where the place is drawn, so that its words
    /// are as sharp as any others. What stands at her eye or behind it is drawn far out of
    /// sight.
    #[must_use]
    pub fn pinned(&self, spot: (f64, f64, f64)) -> Matrix {
        let at = self.drawn(spot).unwrap_or((1e7, 1e7));
        moved((at.0.round(), at.1.round(), 0.0))
    }

    /// The line of sight through the point of the screen `at` effective pixels to the right of
    /// the scene's centre and down from it, in the scene's own units and measure: its second
    /// axis up. What it meets first is what stands under a pointer there.
    #[must_use]
    pub fn ray(&self, at: (f64, f64)) -> Ray {
        // As the camera sees it, with the second axis up: her eye, and the point of the screen.
        // Where nothing narrows, every line of sight runs straight into the glass.
        let through = [finite(at.0, 0.0), -finite(at.1, 0.0), 0.0];
        let eye = if self.eye.is_infinite() {
            [through[0], through[1], FAR]
        } else {
            [0.0, 0.0, self.eye]
        };
        // Back through the camera's sizing, how it is laid on the glass, its tip and its turn.
        let back = |of: [f64; 3]| {
            let of = [of[0] / self.zoom, of[1] / self.zoom, of[2] / self.zoom];
            let of = [of[0], of[1] / self.high, of[2] / self.deep];
            let (sin, cos) = self.tilt.sin_cos();
            let tipped = [of[0], of[1] * cos + of[2] * sin, -of[1] * sin + of[2] * cos];
            let (sin, cos) = self.turn.sin_cos();
            [
                tipped[0] * cos + tipped[2] * sin,
                tipped[1],
                -tipped[0] * sin + tipped[2] * cos,
            ]
        };
        let (from, through) = (back(eye), back(through));
        // What the camera looks at, with the second axis up.
        let looks_at = [self.at.0, -self.at.1, self.at.2];
        let unit = self.unit;
        Ray {
            from: [
                (from[0] + looks_at[0]) / unit,
                (from[1] + looks_at[1]) / unit,
                (from[2] + looks_at[2]) / unit,
            ],
            towards: [
                (through[0] - from[0]) / unit,
                (through[1] - from[1]) / unit,
                (through[2] - from[2]) / unit,
            ],
        }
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

/// How many times its size a scene is drawn so that everything that stands in it, between the
/// corners `least` and `most` in the scene's units, is in sight in a room `room` effective
/// pixels wide and high, seen as `camera` turns and tips it from [`FOCAL`] units off: a scene
/// that says no measure of its own fills the room it is given, on a small screen and on a
/// large one. `eye` is how far her eye stands from the glass where the scene says, and `rise`
/// what a scene seen as a [plan](Seen::oblique) says. One where nothing stands, or with no
/// room, is drawn at its own size.
#[must_use]
pub fn fit(
    camera: Camera,
    unit: f64,
    (eye, rise): (Option<f64>, Option<f64>),
    least: [f64; 3],
    most: [f64; 3],
    room: (f64, f64),
) -> f64 {
    /// How much of the room what stands may take: a margin is left about it.
    const TAKES: f64 = 0.9;
    let whole = Seen::new(
        Camera {
            distance: FOCAL,
            ..camera
        },
        unit,
    )
    .seen_from(eye)
    .oblique(rise);
    let (mut across, mut down) = (0.0_f64, 0.0_f64);
    for corner in 0..8_u8 {
        let pick = |axis: usize| {
            let (least, most) = (
                least.get(axis).copied().unwrap_or(0.0),
                most.get(axis).copied().unwrap_or(0.0),
            );
            if corner >> axis & 1 == 0 { least } else { most }
        };
        let spot = (pick(0), pick(1), pick(2));
        if !(spot.0.is_finite() && spot.1.is_finite() && spot.2.is_finite()) {
            return 1.0;
        }
        // What is nearer is drawn larger: its reach from the middle grows with it.
        let at = whole.centre(spot);
        let nearer = if whole.eye.is_infinite() {
            1.0
        } else {
            whole.eye / (whole.eye - at.2).max(whole.eye * 0.25)
        };
        across = across.max(at.0.abs() * nearer);
        down = down.max(at.1.abs() * nearer);
    }
    let (wide, high) = (finite(room.0, 0.0), finite(room.1, 0.0));
    if wide <= 0.0 || high <= 0.0 || across <= 0.0 || down <= 0.0 {
        return 1.0;
    }
    (TAKES * (wide / (2.0 * across)).min(high / (2.0 * down))).clamp(0.02, 50.0)
}

/// `camera` as a scene can be seen: tipped between looking along the ground and straight down
/// on it, her eye no nearer than a unit and no further than 240, and every number a number.
#[must_use]
pub fn held(camera: Camera) -> Camera {
    let first = Camera::FIRST;
    let distance = if camera.distance.is_finite() && camera.distance > 0.0 {
        camera.distance.clamp(NEAREST, FURTHEST)
    } else {
        first.distance
    };
    Camera {
        turn: Angle::degrees(finite(camera.turn.as_degrees(), first.turn.as_degrees())),
        tilt: Angle::degrees(
            finite(camera.tilt.as_degrees(), first.tilt.as_degrees()).clamp(0.0, 90.0),
        ),
        distance,
        looks_at: (
            finite(camera.looks_at.0, 0.0),
            finite(camera.looks_at.1, 0.0),
            finite(camera.looks_at.2, 0.0),
        ),
    }
}

/// How far a drag of one effective pixel turns a scene, in degrees.
pub const PER_PIXEL: f64 = 0.4;

/// The camera `from`, turned and tipped by so many degrees by her hand: tipped no flatter than
/// [`FLATTEST`], or than it stood where the program gave it flatter, and no further than
/// straight down.
#[must_use]
pub fn turned_by(from: Camera, turn: f64, tilt: f64) -> Camera {
    let from = held(from);
    let flattest = from.tilt.as_degrees().min(FLATTEST);
    held(Camera {
        turn: Angle::degrees(from.turn.as_degrees() + finite(turn, 0.0)),
        tilt: Angle::degrees((from.tilt.as_degrees() + finite(tilt, 0.0)).clamp(flattest, 90.0)),
        ..from
    })
}

/// The camera `from`, turned by a drag of `by` effective pixels to the right and down: across
/// turns the scene about its upright axis, and down tips it towards her, between
/// [`FLATTEST`] and straight down on it.
#[must_use]
pub fn dragged(from: Camera, by: (f64, f64)) -> Camera {
    turned_by(
        from,
        -finite(by.0, 0.0) * PER_PIXEL,
        finite(by.1, 0.0) * PER_PIXEL,
    )
}

/// The camera `from`, moved across the ground by a drag of `by` effective pixels to the right
/// and down, `unit` effective pixels to the unit: the ground follows her hand.
#[must_use]
pub fn moved_across(from: Camera, by: (f64, f64), unit: f64) -> Camera {
    let from = held(from);
    let unit = if unit.is_finite() && unit > 0.0 {
        unit
    } else {
        48.0
    };
    // One pixel of the screen is this much of the scene where the camera looks.
    let per_pixel = from.distance / (FOCAL * unit);
    let (sin, cos) = from.turn.as_radians().sin_cos();
    // Down the screen is away along the ground, the further the flatter she looks along it.
    let away = finite(by.1, 0.0) / from.tilt.as_radians().sin().max(0.2);
    let (right, towards) = (-finite(by.0, 0.0) * per_pixel, -away * per_pixel);
    held(Camera {
        looks_at: (
            from.looks_at.0 + right * cos + towards * sin,
            from.looks_at.1,
            from.looks_at.2 - right * sin + towards * cos,
        ),
        ..from
    })
}

/// The camera `from`, drawn `steps` nearer, where each step is a tenth: a notch of a wheel,
/// one press of Ctrl with plus. `towards` is the place on the ground her pointer stands on,
/// which stays under it; with none she draws near to what the camera looks at.
#[must_use]
pub fn drawn_near(from: Camera, steps: f64, towards: Option<(f64, f64)>) -> Camera {
    let from = held(from);
    let distance = (from.distance / 1.1_f64.powf(finite(steps, 0.0))).clamp(NEAREST, FURTHEST);
    // What she points at keeps its place: what the camera looks at moves towards it by as much
    // as everything grows.
    let share = 1.0 - distance / from.distance;
    let looks_at = towards.map_or(from.looks_at, |(right, near)| {
        (
            from.looks_at.0 + (finite(right, from.looks_at.0) - from.looks_at.0) * share,
            from.looks_at.1,
            from.looks_at.2 + (finite(near, from.looks_at.2) - from.looks_at.2) * share,
        )
    });
    held(Camera {
        distance,
        looks_at,
        ..from
    })
}

/// How far up the glass a plan draws each unit of height where the scene does not say: a
/// body's front shows beneath its top at some three fifths of its height, as a draughtsman
/// draws a plan that stands up.
pub const RISE: f64 = 0.62;

/// How far up the glass a plan draws each unit of height, held to what can be drawn: from
/// nothing, where no height is seen, to twice the height itself.
#[must_use]
pub fn risen(rise: f64) -> f64 {
    if rise.is_finite() {
        rise.clamp(0.0, 2.0)
    } else {
        0.0
    }
}

/// `camera` as a plan is seen: from straight above, however the camera says it is tipped.
#[must_use]
pub fn above(camera: Camera) -> Camera {
    Camera {
        tilt: Angle::degrees(90.0),
        ..held(camera)
    }
}

/// A plan's camera held to the plan: it looks no further aside than brings the edge of what
/// stands there to the edge of the room, so that her hand moves a plan across and never
/// away. `least` and `most` are the corners of what stands, to her right and towards her;
/// `half` is half the room's width and height in the scene's units, from as far off as the
/// camera stands; `home` is the camera the program gave, which may always be gone back to.
/// Where everything is in sight already, the plan stays where the program put it.
#[must_use]
pub fn kept_on(
    camera: Camera,
    home: Camera,
    least: (f64, f64),
    most: (f64, f64),
    half: (f64, f64),
) -> Camera {
    let camera = held(camera);
    let home = held(home);
    // The room as it lies on the ground, turned as the plan is: its reach each way.
    let (sin, cos) = camera.turn.as_radians().sin_cos();
    let reach = (
        (cos * half.0).abs() + (sin * half.1).abs(),
        (sin * half.0).abs() + (cos * half.1).abs(),
    );
    let within = |at: f64, home: f64, least: f64, most: f64, reach: f64| {
        let (low, high) = (least + reach, most - reach);
        if !(low.is_finite() && high.is_finite()) {
            at
        } else if low > high {
            home
        } else {
            at.clamp(low.min(home), high.max(home))
        }
    };
    Camera {
        looks_at: (
            within(camera.looks_at.0, home.looks_at.0, least.0, most.0, reach.0),
            camera.looks_at.1,
            within(camera.looks_at.2, home.looks_at.2, least.1, most.1, reach.1),
        ),
        ..camera
    }
}

/// How a camera comes from one sight to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// Let go while it turned: fast at first, then slower, as a thing that coasts to rest.
    Coast,
    /// Brought there: it starts gently, and comes gently to rest.
    Brought,
    /// Brought there as a program says.
    By(super::moment::Gait),
}

/// A camera on its way from one sight to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    /// Where it sets out from.
    pub from: Camera,
    /// Where it comes to rest.
    pub to: Camera,
    /// How it gets there.
    pub pace: Pace,
    /// How long it takes, in seconds.
    pub lasts: f64,
}

/// How many straight steps a glide is made of. A platform's layer gives its compositor the
/// glide as this many steps, and reckons where the camera stands by the same steps, so that
/// the two agree at every moment.
pub const STEPS: u8 = 16;

impl Glide {
    /// A camera let go while it turned `speed` degrees a second about the upright axis and
    /// tipped so many: it coasts on and comes to rest.
    #[must_use]
    pub fn coasting(from: Camera, speed: (f64, f64)) -> Self {
        /// How long a coasting scene takes to lose most of its speed, in seconds.
        const SLOWS: f64 = 0.32;
        /// The fastest a scene coasts, in degrees a second: a flick does not spin it.
        const FASTEST: f64 = 540.0;
        let speed = (
            finite(speed.0, 0.0).clamp(-FASTEST, FASTEST),
            finite(speed.1, 0.0).clamp(-FASTEST, FASTEST),
        );
        let from = held(from);
        Self {
            from,
            to: turned_by(from, speed.0 * SLOWS, speed.1 * SLOWS),
            pace: Pace::Coast,
            lasts: SLOWS * 4.0,
        }
    }

    /// A camera let go while her hand moved it across the ground: it slides on to `to` and
    /// comes to rest there, fast at first and then slower.
    #[must_use]
    pub fn sliding(from: Camera, to: Camera) -> Self {
        Self {
            from: held(from),
            to: held(to),
            pace: Pace::Coast,
            lasts: 0.9,
        }
    }

    /// A camera brought from `from` to `to`, turning the shorter way round.
    #[must_use]
    pub fn brought(from: Camera, to: Camera) -> Self {
        let (from, to) = (held(from), held(to));
        // The shorter way round: never more than half a turn.
        let round = (to.turn.as_degrees() - from.turn.as_degrees()).rem_euclid(360.0);
        let by = if round > 180.0 { round - 360.0 } else { round };
        Self {
            from,
            to: Camera {
                turn: Angle::degrees(from.turn.as_degrees() + by),
                ..to
            },
            pace: Pace::Brought,
            lasts: 0.42,
        }
    }

    /// Whether the glide goes anywhere.
    #[must_use]
    pub fn moves(&self) -> bool {
        self.from != self.to
    }

    /// How much of the way the camera has come at `step` of [`STEPS`].
    #[must_use]
    pub fn share(&self, step: u8) -> f64 {
        let through = f64::from(step.min(STEPS)) / f64::from(STEPS);
        match self.pace {
            // What is left of its speed falls away evenly: most of the way is made early.
            Pace::Coast => (1.0 - (-4.0 * through).exp()) / (1.0 - (-4.0_f64).exp()),
            Pace::Brought => through * through * (3.0 - 2.0 * through),
            Pace::By(gait) => gait.share(through),
        }
    }

    /// Where the camera stands `elapsed` seconds after it set out: between the two steps of
    /// [`STEPS`] about that moment, by a straight line.
    #[must_use]
    pub fn at(&self, elapsed: f64) -> Camera {
        if self.lasts.is_nan() || self.lasts <= 0.0 || !elapsed.is_finite() || elapsed >= self.lasts
        {
            return self.to;
        }
        let through = (elapsed.max(0.0) / self.lasts) * f64::from(STEPS);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "held between nought and the count of steps"
        )]
        let step = through.floor() as u8;
        let within = through - through.floor();
        let (before, after) = (self.share(step), self.share(step.saturating_add(1)));
        self.between(before + (after - before) * within)
    }

    /// The camera `share` of the way from where the glide sets out to where it rests.
    #[must_use]
    pub fn between(&self, share: f64) -> Camera {
        let mix = |from: f64, to: f64| from + (to - from) * share;
        Camera {
            turn: Angle::degrees(mix(self.from.turn.as_degrees(), self.to.turn.as_degrees())),
            tilt: Angle::degrees(mix(self.from.tilt.as_degrees(), self.to.tilt.as_degrees())),
            // Nearness is felt by how many times larger things grow, so it runs evenly in
            // that.
            distance: self.from.distance * (self.to.distance / self.from.distance).powf(share),
            looks_at: (
                mix(self.from.looks_at.0, self.to.looks_at.0),
                mix(self.from.looks_at.1, self.to.looks_at.1),
                mix(self.from.looks_at.2, self.to.looks_at.2),
            ),
        }
    }
}

/// What of a scene a camera is to hold in sight: the room between two corners, in the
/// scene's units, and how much of the scene's own room is left clear about it at its left,
/// top, right and bottom, in effective pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framed {
    /// The corner with the least of each measure: to her right, up, and towards her.
    pub least: [f64; 3],
    /// The corner with the most of each.
    pub most: [f64; 3],
    /// The room left clear at the left, top, right and bottom.
    pub margins: (f64, f64, f64, f64),
}

/// Where a camera draws a place: so far right of the room's middle, and so far down.
type Drawn<'a> = &'a dyn Fn(Camera, (f64, f64, f64)) -> Option<(f64, f64)>;

/// Where what `framed` names is drawn by a camera: the least and the most of its corners.
fn seen_by(framed: &Framed, by: Camera, drawn: Drawn<'_>) -> Option<((f64, f64), (f64, f64))> {
    let (mut least, mut most) = (
        (f64::INFINITY, f64::INFINITY),
        (f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for corner in 0..8_u8 {
        let pick = |axis: usize| {
            let (low, high) = (
                framed.least.get(axis).copied().unwrap_or(0.0),
                framed.most.get(axis).copied().unwrap_or(0.0),
            );
            if corner >> axis & 1 == 0 { low } else { high }
        };
        let at = drawn(by, (pick(0), pick(1), pick(2)))?;
        least = (least.0.min(at.0), least.1.min(at.1));
        most = (most.0.max(at.0), most.1.max(at.1));
    }
    Some((least, most))
}

/// `by`, looking at such a place that what it draws `off` effective pixels from where it
/// should stand, it draws there: a step of the camera along the ground moves what it draws,
/// and how far is asked of `drawn`.
fn looking_on(by: Camera, off: (f64, f64), drawn: Drawn<'_>) -> Option<Camera> {
    let at = by.looks_at;
    let here = drawn(by, at)?;
    let aside = drawn(by, (at.0 + 1.0, at.1, at.2))?;
    let nearer = drawn(by, (at.0, at.1, at.2 + 1.0))?;
    let (ax, ay) = (aside.0 - here.0, aside.1 - here.1);
    let (nx, ny) = (nearer.0 - here.0, nearer.1 - here.1);
    let turns = ax * ny - ay * nx;
    if turns.abs() <= 1e-9 {
        return Some(by);
    }
    let (right, towards) = (
        (off.0 * ny - off.1 * nx) / turns,
        (ax * off.1 - ay * off.0) / turns,
    );
    Some(held(Camera {
        looks_at: (at.0 + right, at.1, at.2 + towards),
        ..by
    }))
}

/// `camera`, turned and tipped as it is, from as far off and looking at such a place that
/// what `framed` names fills a room `room` effective pixels wide and high less its margins,
/// and stands in the middle of what the margins leave. `drawn` gives where a camera draws a
/// place: so far right of the room's middle and so far down. The camera as it is where
/// nothing can be reckoned: no room, or nothing between the corners.
#[must_use]
pub fn framed(
    camera: Camera,
    framed: &Framed,
    room: (f64, f64),
    drawn: impl Fn(Camera, (f64, f64, f64)) -> Option<(f64, f64)>,
) -> Camera {
    let (left, top, right, bottom) = framed.margins;
    let free = (room.0 - left - right, room.1 - top - bottom);
    let sound = free.0 > 8.0
        && free.1 > 8.0
        && framed
            .least
            .iter()
            .chain(&framed.most)
            .all(|part| part.is_finite());
    if !sound {
        return camera;
    }
    // Where the middle of what the margins leave lies from the room's own middle.
    let aim = ((left - right) / 2.0, (top - bottom) / 2.0);
    let mut now = held(Camera {
        looks_at: (
            f64::midpoint(framed.least[0], framed.most[0]),
            f64::midpoint(framed.least[1], framed.most[1]),
            f64::midpoint(framed.least[2], framed.most[2]),
        ),
        ..camera
    });
    // What is nearer is drawn larger, so no step is exact: a few bring it there.
    for _ in 0..6 {
        let Some((least, most)) = seen_by(framed, now, &drawn) else {
            return camera;
        };
        let (wide, high) = (most.0 - least.0, most.1 - least.1);
        if wide <= 0.0 && high <= 0.0 {
            return camera;
        }
        let larger = (free.0 / wide.max(1e-6)).min(free.1 / high.max(1e-6));
        now = held(Camera {
            distance: now.distance / larger,
            ..now
        });
        let Some((least, most)) = seen_by(framed, now, &drawn) else {
            return camera;
        };
        let off = (
            f64::midpoint(least.0, most.0) - aim.0,
            f64::midpoint(least.1, most.1) - aim.1,
        );
        let Some(looking) = looking_on(now, off, &drawn) else {
            return camera;
        };
        now = looking;
    }
    now
}

/// A way on the glass, as an arrow key points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    /// To her left.
    Left,
    /// To her right.
    Right,
    /// Up the glass.
    Up,
    /// Down the glass.
    Down,
}

/// Of `things`, each by its number and where it is drawn on the glass, so far to the right and
/// so far down, those that lie `way` of `from`, the one an arrow should go to first.
///
/// A thing lies that way where it is further along the way than it is aside of it by half:
/// what stands straight ahead is preferred to what stands nearer and aside, so that an arrow
/// held down runs along a row and does not wander between two.
#[must_use]
pub fn towards(from: (f64, f64), things: &[(u64, (f64, f64))], way: Way) -> Vec<u64> {
    let ahead = match way {
        Way::Left => (-1.0, 0.0),
        Way::Right => (1.0, 0.0),
        Way::Up => (0.0, -1.0),
        Way::Down => (0.0, 1.0),
    };
    let mut lying: Vec<(f64, u64)> = things
        .iter()
        .filter_map(|(number, at)| {
            let off = (at.0 - from.0, at.1 - from.1);
            let along = off.0 * ahead.0 + off.1 * ahead.1;
            let aside = (off.0 * ahead.1 - off.1 * ahead.0).abs();
            (along > 0.5 && aside <= 2.0 * along && along.is_finite() && aside.is_finite())
                .then(|| (along.hypot(aside) + aside, *number))
        })
        .collect();
    lying.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
    lying.into_iter().map(|(_, number)| number).collect()
}

#[cfg(test)]
mod sight {
    use super::{
        FLATTEST, FOCAL, Glide, STEPS, Seen, dragged, drawn_near, fit, held, moved_across,
    };
    use crate::view::{Angle, Camera};

    fn seen(turn: f64, tilt: f64) -> Seen {
        Seen::new(
            Camera::FIRST
                .turned(Angle::degrees(turn))
                .tilted(Angle::degrees(tilt)),
            48.0,
        )
    }

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-6
    }

    #[test]
    fn the_line_of_sight_through_where_a_point_is_drawn_passes_through_that_point() {
        for (turn, tilt) in [(0.0, 0.0), (30.0, 30.0), (200.0, 75.0), (-45.0, 90.0)] {
            let seen = Seen::new(
                Camera::FIRST
                    .turned(Angle::degrees(turn))
                    .tilted(Angle::degrees(tilt))
                    .from(7.0)
                    .looking_at(1.5, 0.0, -2.0),
                40.0,
            );
            for (spot, rise) in [
                ((0.0, 0.0, 0.0), None),
                ((2.0, 1.0, -3.0), None),
                ((-4.0, 0.5, 2.5), None),
                ((2.0, 1.0, -3.0), Some(0.62)),
                ((-4.0, 0.5, 2.5), Some(0.0)),
                ((6.0, 2.5, 5.0), Some(1.0)),
            ] {
                let seen = seen.oblique(rise);
                let drawn = seen.drawn(spot).unwrap();
                let ray = seen.ray(drawn);
                // The point lies on the ray: what joins it to the ray's start runs the ray's way.
                let to = [
                    spot.0 - ray.from[0],
                    spot.1 - ray.from[1],
                    spot.2 - ray.from[2],
                ];
                let cross = [
                    to[1] * ray.towards[2] - to[2] * ray.towards[1],
                    to[2] * ray.towards[0] - to[0] * ray.towards[2],
                    to[0] * ray.towards[1] - to[1] * ray.towards[0],
                ];
                // Told by how far aside of the line the point lies, however long the line is.
                let long = ray
                    .towards
                    .iter()
                    .map(|part| part * part)
                    .sum::<f64>()
                    .sqrt();
                assert!(
                    cross.iter().all(|part| part.abs() / long < 1e-6),
                    "{turn} {tilt} {spot:?}: {cross:?}"
                );
            }
        }
    }

    #[test]
    fn a_plan_draws_the_ground_where_it_is_and_height_straight_up_the_glass() {
        let above = Camera::FIRST.turned(Angle::ZERO).looking_at(2.0, 0.0, 1.0);
        let plan = Seen::new(above, 40.0).oblique(Some(0.62));
        // What lies on the ground is as far from what the camera looks at as it is, across
        // and down the glass, wherever it lies: nothing narrows and nothing is pressed.
        for (right, towards) in [(2.0, 1.0), (-7.5, -6.0), (11.0, 4.0), (0.0, 9.5)] {
            let at = plan.drawn((right, 0.0, towards)).unwrap();
            assert!(
                (at.0 - (right - 2.0) * 40.0).abs() < 0.01
                    && (at.1 - (towards - 1.0) * 40.0).abs() < 0.01,
                "{right} {towards}: {at:?}"
            );
            // What stands a unit and a half high over it is drawn that times the rise
            // further up, and no way aside.
            let over = plan.drawn((right, 1.5, towards)).unwrap();
            assert!(
                (over.0 - at.0).abs() < 0.01 && (at.1 - over.1 - 1.5 * 0.62 * 40.0).abs() < 0.01,
                "{over:?} {at:?}"
            );
        }
        // Turned a quarter, it is the same plan turned: what stood at her right is nearest.
        let turned = Seen::new(above.turned(Angle::degrees(90.0)), 40.0).oblique(Some(0.62));
        let at = turned.drawn((3.0, 0.0, 1.0)).unwrap();
        assert!(close(at.0, 0.0) && (at.1 - 40.0).abs() < 0.01, "{at:?}");
        // Of two things on one line of sight, the higher is the nearer, and the one that
        // stands nearer her on the ground is nearer than the one behind it.
        assert!(plan.nearness((0.0, 2.0, 0.0)) > plan.nearness((0.0, 0.0, 0.0)));
        assert!(plan.nearness((0.0, 0.0, 3.0)) > plan.nearness((0.0, 0.0, 0.0)));
        // With no rise said, the sight is the camera's own.
        assert_eq!(Seen::new(above, 40.0).oblique(None), Seen::new(above, 40.0));
    }

    #[test]
    fn a_plan_is_moved_across_and_never_away() {
        use super::kept_on;
        let home = Camera::FIRST.turned(Angle::ZERO).looking_at(1.0, 0.0, 0.0);
        let (least, most) = ((-10.0, -6.0), (10.0, 6.0));
        // Drawn near, with a room four units wide and three deep in sight: her hand takes
        // the eye as far as the plan's edge comes to the room's edge, and no further.
        let near = home.from(3.0);
        let far = Camera {
            looks_at: (40.0, 0.0, -40.0),
            ..near
        };
        let kept = kept_on(far, home, least, most, (2.0, 1.5));
        assert_eq!(kept.looks_at, (8.0, 0.0, -4.5));
        // Within the plan she looks where she likes.
        let inside = Camera {
            looks_at: (-3.0, 0.0, 2.0),
            ..near
        };
        assert_eq!(kept_on(inside, home, least, most, (2.0, 1.5)), inside);
        // With everything in sight already the plan stays where the program put it.
        let whole = kept_on(far, home, least, most, (12.0, 9.0));
        assert_eq!(whole.looks_at, home.looks_at);
        // Through a camera that is moved across, what she looks at stays over what stands.
        assert_eq!(
            kept_on(far, home, least, most, (0.0, 0.0)).looks_at,
            (10.0, 0.0, -6.0)
        );
        // Turned a quarter, the room lies the other way on the ground.
        let turned = Camera {
            turn: Angle::degrees(90.0),
            ..far
        };
        let kept = kept_on(turned, home, least, most, (2.0, 1.5));
        assert!(close(kept.looks_at.0, 8.5) && close(kept.looks_at.2, -4.0));
    }

    #[test]
    fn what_faces_her_in_a_plan_is_drawn_upright_and_at_the_scenes_size() {
        use crate::view::Stance;
        let plan = Seen::new(Camera::FIRST.turned(Angle::degrees(40.0)).from(6.0), 48.0)
            .oblique(Some(0.62));
        let matrix = plan.matrix((1.0, 0.5, -2.0), Stance::Facing);
        // Neither turned nor pressed: twice its size, since the eye stands at half the way.
        assert!(close(matrix[0][0], 2.0) && close(matrix[1][1], 2.0));
        assert!(close(matrix[0][1], 0.0) && close(matrix[1][0], 0.0));
    }

    #[test]
    fn what_the_camera_looks_at_is_drawn_at_the_scenes_centre_at_any_turn() {
        let seen = Seen::new(
            Camera::FIRST
                .turned(Angle::degrees(70.0))
                .looking_at(3.0, 0.0, -1.0),
            48.0,
        );
        let (across, down) = seen.drawn((3.0, 0.0, -1.0)).unwrap();
        assert!(close(across, 0.0) && close(down, 0.0));
    }

    #[test]
    fn from_half_as_far_everything_is_drawn_twice_as_large() {
        let above = Camera::FIRST
            .turned(Angle::ZERO)
            .tilted(Angle::degrees(90.0));
        let far = Seen::new(above, 48.0);
        let near = Seen::new(above.from(FOCAL / 2.0), 48.0);
        let (far, near) = (
            far.drawn((1.0, 0.0, 0.0)).unwrap(),
            near.drawn((1.0, 0.0, 0.0)).unwrap(),
        );
        assert!(
            close(far.0, 48.0) && close(near.0, 96.0),
            "{far:?} {near:?}"
        );
    }

    #[test]
    fn at_a_quarter_turn_what_stood_at_her_right_stands_nearest() {
        let seen = seen(90.0, 0.0);
        assert!(seen.nearness((1.0, 0.0, 0.0)) > seen.nearness((0.0, 0.0, 0.0)));
        assert!(close(seen.centre((1.0, 0.0, 0.0)).0, 0.0));
    }

    #[test]
    fn a_drag_turns_and_tips_and_never_tips_flatter_than_can_be_read_or_past_the_sky() {
        let turned = dragged(Camera::FIRST, (100.0, 0.0));
        assert!(close(turned.turn.as_degrees(), -10.0));
        assert!(close(
            dragged(Camera::FIRST, (0.0, 1e6)).tilt.as_degrees(),
            90.0
        ));
        assert!(close(
            dragged(Camera::FIRST, (0.0, -1e6)).tilt.as_degrees(),
            FLATTEST
        ));
        // A sight the program gave flatter than that is not tipped up by a hand that turns it.
        let flat = Camera::FIRST.tilted(Angle::degrees(5.0));
        assert!(close(dragged(flat, (30.0, -1e6)).tilt.as_degrees(), 5.0));
    }

    #[test]
    fn a_lens_holds_whatever_room_the_scene_is_given() {
        use super::{Eye, eye_for};
        // The same angle in twice the room: the eye stands twice as far, so the same place
        // is the same picture, twice as large.
        let (small, large) = (eye_for(13.0, 700.0), eye_for(13.0, 1400.0));
        assert!(close(large, 2.0 * small));
        assert!(small > 3000.0 && small < 3150.0, "{small}");
        // A wider lens stands nearer; no angle at all narrows nothing.
        assert!(eye_for(50.0, 700.0) < 800.0);
        assert!(eye_for(0.0, 700.0) >= 1.0e7);
        // Before the room is known the eye stands forty units off, and a distance said in
        // pixels is that distance in every room.
        assert!(close(Eye::default().pixels(0.0, 48.0), 40.0 * 48.0));
        assert!(close(Eye::Pixels(600.0).pixels(900.0, 48.0), 600.0));
        assert!(close(
            Eye::Pixels(f64::NAN).pixels(900.0, 48.0),
            40.0 * 48.0
        ));
    }

    #[test]
    fn a_scene_that_fits_is_drawn_as_large_as_its_room_allows() {
        let (least, most) = ([-4.0, 0.0, -2.0], [4.0, 1.0, 2.0]);
        let small = fit(
            Camera::FIRST,
            48.0,
            (None, None),
            least,
            most,
            (683.0, 384.0),
        );
        let large = fit(
            Camera::FIRST,
            48.0,
            (None, None),
            least,
            most,
            (1366.0, 768.0),
        );
        // Twice the room, twice as large; twice as much standing, half as large.
        assert!(close(large, 2.0 * small));
        let more = fit(
            Camera::FIRST,
            48.0,
            (None, None),
            least.map(|at| at * 2.0),
            most.map(|at| at * 2.0),
            (1366.0, 768.0),
        );
        assert!(more < large * 0.56 && more > large * 0.44);
        // Every corner of what stands is drawn inside the room.
        let seen = Seen::new(Camera::FIRST, 48.0).fitted(large);
        for corner in [
            (least[0], least[1], least[2]),
            (most[0], most[1], most[2]),
            (least[0], most[1], most[2]),
            (most[0], least[1], least[2]),
        ] {
            let at = seen.drawn(corner).unwrap();
            assert!(at.0.abs() <= 683.0 && at.1.abs() <= 384.0, "{at:?}");
        }
        // Nothing standing, or no room, and the scene is drawn at its own size.
        assert!(close(
            fit(
                Camera::FIRST,
                48.0,
                (None, None),
                [0.0; 3],
                [0.0; 3],
                (800.0, 600.0)
            ),
            1.0
        ));
        assert!(close(
            fit(Camera::FIRST, 48.0, (None, None), least, most, (0.0, 600.0)),
            1.0
        ));
    }

    #[test]
    fn what_faces_her_stands_at_its_own_size_on_a_whole_pixel_over_its_place() {
        let seen = Seen::new(Camera::FIRST.from(5.0), 48.0);
        let spot = (1.3, 0.7, -2.1);
        let pinned = seen.pinned(spot);
        let drawn = seen.drawn(spot).unwrap();
        // It is moved and neither sized nor turned.
        assert!(close(pinned[0][0], 1.0) && close(pinned[1][1], 1.0) && close(pinned[0][1], 0.0));
        assert!(close(pinned[3][0], drawn.0.round()) && close(pinned[3][1], drawn.1.round()));
    }

    #[test]
    fn drawing_near_keeps_what_she_points_at_where_it_is_drawn() {
        let from = Camera::FIRST.tilted(Angle::degrees(60.0));
        let pointed = (4.0, 0.0, -3.0);
        let before = Seen::new(from, 48.0).drawn(pointed).unwrap();
        let near = drawn_near(from, 5.0, Some((pointed.0, pointed.2)));
        assert!(near.distance < from.distance);
        let after = Seen::new(near, 48.0).drawn(pointed).unwrap();
        // With depth of sight a point off the middle shifts a little; it stays within a few
        // pixels of where it stood, where everything else has grown by half.
        assert!(
            (before.0 - after.0).abs() < 12.0 && (before.1 - after.1).abs() < 12.0,
            "{before:?} {after:?}"
        );
    }

    #[test]
    fn the_ground_follows_a_hand_that_moves_across_it() {
        let from = Camera::FIRST
            .turned(Angle::ZERO)
            .tilted(Angle::degrees(90.0));
        let moved = moved_across(from, (48.0, 0.0), 48.0);
        // The ground went a unit to her right: she now looks at what stood a unit to the left.
        assert!(close(moved.looks_at.0, -1.0) && close(moved.looks_at.2, 0.0));
        let seen = Seen::new(moved, 48.0);
        assert!(close(seen.drawn((0.0, 0.0, 0.0)).unwrap().0, 48.0));
    }

    #[test]
    fn a_camera_that_is_no_camera_is_the_first_sight() {
        let wrong = Camera {
            turn: Angle::degrees(f64::NAN),
            tilt: Angle::degrees(400.0),
            distance: -3.0,
            looks_at: (f64::INFINITY, 0.0, 0.0),
        };
        let held = held(wrong);
        assert!(close(held.turn.as_degrees(), 30.0));
        assert!(close(held.tilt.as_degrees(), 90.0));
        assert!(close(held.distance, 12.0));
        assert_eq!(held.looks_at, (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_glide_begins_where_it_sets_out_ends_where_it_rests_and_never_goes_back() {
        let coast = Glide::coasting(Camera::FIRST, (200.0, 0.0));
        assert_eq!(coast.at(0.0), coast.from);
        assert_eq!(coast.at(coast.lasts), coast.to);
        assert!(coast.to.turn.as_degrees() > coast.from.turn.as_degrees());
        let mut last = coast.from.turn.as_degrees();
        for step in 1..=u32::from(STEPS) * 4 {
            let now = coast
                .at(coast.lasts * f64::from(step) / f64::from(u32::from(STEPS) * 4))
                .turn
                .as_degrees();
            assert!(now >= last, "it went back at {step}");
            last = now;
        }
        // Most of the way is made in the first third.
        let third = coast.at(coast.lasts / 3.0).turn.as_degrees() - coast.from.turn.as_degrees();
        let whole = coast.to.turn.as_degrees() - coast.from.turn.as_degrees();
        assert!(third > whole * 0.6);
    }

    #[test]
    fn a_camera_is_brought_the_shorter_way_round() {
        let brought = Glide::brought(
            Camera::FIRST.turned(Angle::degrees(350.0)),
            Camera::FIRST.turned(Angle::degrees(10.0)),
        );
        assert!(close(brought.to.turn.as_degrees(), 370.0));
        assert!(brought.moves());
        assert!(!Glide::brought(Camera::FIRST, Camera::FIRST).moves());
    }

    #[test]
    fn an_arrow_goes_to_what_stands_straight_ahead_before_what_is_nearer_and_aside() {
        use super::{Way, towards};
        let things = [
            (1, (100.0, 0.0)),
            (2, (60.0, 50.0)),
            (3, (-80.0, 0.0)),
            (4, (10.0, -200.0)),
            (5, (200.0, 10.0)),
        ];
        assert_eq!(towards((0.0, 0.0), &things, Way::Right), [1, 2, 5]);
        assert_eq!(towards((0.0, 0.0), &things, Way::Left), [3]);
        assert_eq!(towards((0.0, 0.0), &things, Way::Up), [4]);
        // What lies more aside than twice as far as it lies ahead is not that way.
        assert_eq!(towards((0.0, 0.0), &things, Way::Down), [2]);
        assert_eq!(
            towards((0.0, 0.0), &[(9, (0.0, 0.0))], Way::Down),
            [0_u64; 0]
        );
    }

    #[test]
    fn a_camera_frames_what_it_is_told_to_in_every_room_and_within_its_margins() {
        use super::{Framed, Seen, framed};
        let what = Framed {
            least: [-6.0, 0.0, -2.0],
            most: [4.0, 0.0, 5.0],
            margins: (40.0, 20.0, 380.0, 60.0),
        };
        for (room, turn, tilt) in [
            ((1366.0, 700.0), 0.0, 52.0),
            ((3840.0, 2000.0), 30.0, 30.0),
            ((900.0, 1400.0), -70.0, 65.0),
        ] {
            let camera = Camera::FIRST
                .turned(Angle::degrees(turn))
                .tilted(Angle::degrees(tilt));
            let drawn = |by: Camera, spot| Seen::new(by, 48.0).seen_from(Some(4000.0)).drawn(spot);
            let to = framed(camera, &what, room, drawn);
            assert_eq!((to.turn, to.tilt), (camera.turn, camera.tilt));
            let (mut least, mut most) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
            for (x, z) in [(-6.0, -2.0), (4.0, -2.0), (4.0, 5.0), (-6.0, 5.0)] {
                let at = drawn(to, (x, 0.0, z)).unwrap_or_default();
                least = (least.0.min(at.0), least.1.min(at.1));
                most = (most.0.max(at.0), most.1.max(at.1));
            }
            // Within what the margins leave, about the room's own middle.
            let (left, top, right, bottom) = what.margins;
            let edges = (
                -room.0 / 2.0 + left,
                -room.1 / 2.0 + top,
                room.0 / 2.0 - right,
                room.1 / 2.0 - bottom,
            );
            assert!(
                least.0 >= edges.0 - 1.0 && most.0 <= edges.2 + 1.0,
                "{room:?}"
            );
            assert!(
                least.1 >= edges.1 - 1.0 && most.1 <= edges.3 + 1.0,
                "{room:?}"
            );
            // It fills one way of it, and stands in its middle the other way.
            let fills_across = (most.0 - least.0 - (edges.2 - edges.0)).abs() < 2.0;
            let fills_down = (most.1 - least.1 - (edges.3 - edges.1)).abs() < 2.0;
            assert!(fills_across || fills_down, "{room:?}");
            assert!(
                (least.0 + most.0 - edges.0 - edges.2).abs() < 2.0,
                "{room:?}"
            );
            assert!(
                (least.1 + most.1 - edges.1 - edges.3).abs() < 2.0,
                "{room:?}"
            );
        }
        // With no room it is the camera as it was.
        let camera = Camera::FIRST;
        let drawn = |by: Camera, spot| Seen::new(by, 48.0).drawn(spot);
        assert_eq!(framed(camera, &what, (0.0, 0.0), drawn), camera);
    }
}
