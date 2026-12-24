//! An outline a program draws: straight lines, curves and arcs, in the measure of the element that
//! shows it.
//!
//! A [`Path`] is a value. A platform's layer fills it, strokes it, or both, and writes it to its
//! own drawing in the path syntax that SVG, XAML and Android's vector drawables share, which
//! [`Path`]'s `Display` gives.

use std::fmt::{self, Write as _};

/// An angle, held as a share of a whole turn.
///
/// Where an angle says a direction, as [`Path::arc`]'s `from` does, it is measured clockwise from
/// the top, as a clock's hand and a progress ring are read: a quarter turn points right.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Angle(f64);

impl Angle {
    /// No turn: the top, as a direction.
    pub const ZERO: Self = Self(0.0);
    /// One whole turn.
    pub const FULL: Self = Self(1.0);

    /// `turns` whole turns: `0.25` is a quarter of the way round.
    #[must_use]
    pub const fn turns(turns: f64) -> Self {
        Self(turns)
    }

    /// `degrees` degrees, of which a whole turn has 360.
    #[must_use]
    pub const fn degrees(degrees: f64) -> Self {
        Self(degrees / 360.0)
    }

    /// `radians` radians, of which a whole turn has 2π.
    #[must_use]
    pub const fn radians(radians: f64) -> Self {
        Self(radians / std::f64::consts::TAU)
    }

    /// The angle in whole turns.
    #[must_use]
    pub const fn as_turns(self) -> f64 {
        self.0
    }

    /// The angle in degrees.
    #[must_use]
    pub const fn as_degrees(self) -> f64 {
        self.0 * 360.0
    }

    /// The angle in radians.
    #[must_use]
    pub const fn as_radians(self) -> f64 {
        self.0 * std::f64::consts::TAU
    }

    /// The point `radius` from `(x, y)` in this direction, where down the screen is positive.
    fn point(self, x: f64, y: f64, radius: f64) -> (f64, f64) {
        let (sin, cos) = self.as_radians().sin_cos();
        (radius.mul_add(sin, x), radius.mul_add(-cos, y))
    }
}

impl std::ops::Add for Angle {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl std::ops::Sub for Angle {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl std::ops::Mul<f64> for Angle {
    type Output = Self;

    fn mul(self, by: f64) -> Self {
        Self(self.0 * by)
    }
}

/// Which way an arc runs between two points, and which of the two arcs that way it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sweep {
    /// The arc runs clockwise on the screen.
    pub clockwise: bool,
    /// The arc is the longer of the two that join the points at its radius.
    pub long: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Move(f64, f64),
    Line(f64, f64),
    Quad([f64; 4]),
    Cubic([f64; 6]),
    Arc {
        radius: (f64, f64),
        sweep: Sweep,
        to: (f64, f64),
    },
    Close,
}

/// An outline: figures of straight lines, curves and arcs.
///
/// Lengths are in the measure of the element that shows the path, with `x` to the right and `y`
/// down. A number that is not finite is drawn as nought.
///
/// ```
/// use pamba_windows::view::{Angle, Path};
///
/// // Three quarters of a ring, from the top, to stroke as a level.
/// let level = Path::arc(20.0, 20.0, 16.0, Angle::ZERO, Angle::turns(0.75));
/// assert_eq!(level.to_string(), "M20,4A16,16 0 1 1 4,20");
///
/// let roof = Path::new().move_to(0.0, 10.0).line_to(10.0, 0.0).line_to(20.0, 10.0).close();
/// assert_eq!(roof.to_string(), "M0,10L10,0L20,10Z");
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    steps: Vec<Step>,
}

impl Path {
    /// A path of no figure.
    #[must_use]
    pub const fn new() -> Self {
        Self { steps: Vec::new() }
    }

    /// Begins a figure at `(x, y)`.
    #[must_use]
    pub fn move_to(mut self, x: f64, y: f64) -> Self {
        self.steps.push(Step::Move(x, y));
        self
    }

    /// A straight line to `(x, y)`.
    #[must_use]
    pub fn line_to(mut self, x: f64, y: f64) -> Self {
        self.steps.push(Step::Line(x, y));
        self
    }

    /// A curve to `(x, y)` that leaves towards `(towards_x, towards_y)`.
    #[must_use]
    pub fn quad_to(mut self, towards_x: f64, towards_y: f64, x: f64, y: f64) -> Self {
        self.steps.push(Step::Quad([towards_x, towards_y, x, y]));
        self
    }

    /// A curve to `(x, y)` that leaves towards `leaves` and arrives from `arrives`.
    #[must_use]
    pub fn curve_to(mut self, leaves: (f64, f64), arrives: (f64, f64), x: f64, y: f64) -> Self {
        self.steps.push(Step::Cubic([
            leaves.0, leaves.1, arrives.0, arrives.1, x, y,
        ]));
        self
    }

    /// An arc of an ellipse of the radii `radius` to `(x, y)`, running as `sweep` says.
    #[must_use]
    pub fn arc_to(mut self, radius: (f64, f64), sweep: Sweep, x: f64, y: f64) -> Self {
        self.steps.push(Step::Arc {
            radius,
            sweep,
            to: (x, y),
        });
        self
    }

    /// Ends the figure with a straight line back to where it began.
    #[must_use]
    pub fn close(mut self) -> Self {
        self.steps.push(Step::Close);
        self
    }

    /// The figures of `other` after this path's own.
    #[must_use]
    pub fn and(mut self, other: Self) -> Self {
        self.steps.extend(other.steps);
        self
    }

    /// Whether the path holds no figure.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// A rectangle with its top left corner at `(x, y)`.
    #[must_use]
    pub fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self::new()
            .move_to(x, y)
            .line_to(x + width, y)
            .line_to(x + width, y + height)
            .line_to(x, y + height)
            .close()
    }

    /// A rectangle with its top left corner at `(x, y)` and corners rounded at `corner`, which is
    /// held to half the shorter side.
    #[must_use]
    pub fn rounded(x: f64, y: f64, width: f64, height: f64, corner: f64) -> Self {
        let corner = corner.clamp(0.0, (width.min(height) / 2.0).max(0.0));
        if corner == 0.0 {
            return Self::rectangle(x, y, width, height);
        }
        let turn = Sweep {
            clockwise: true,
            long: false,
        };
        let (right, bottom) = (x + width, y + height);
        Self::new()
            .move_to(x + corner, y)
            .line_to(right - corner, y)
            .arc_to((corner, corner), turn, right, y + corner)
            .line_to(right, bottom - corner)
            .arc_to((corner, corner), turn, right - corner, bottom)
            .line_to(x + corner, bottom)
            .arc_to((corner, corner), turn, x, bottom - corner)
            .line_to(x, y + corner)
            .arc_to((corner, corner), turn, x + corner, y)
            .close()
    }

    /// A circle about `(x, y)`.
    #[must_use]
    pub fn circle(x: f64, y: f64, radius: f64) -> Self {
        Self::ellipse(x, y, radius, radius)
    }

    /// An ellipse about `(x, y)`.
    #[must_use]
    pub fn ellipse(x: f64, y: f64, radius_x: f64, radius_y: f64) -> Self {
        let half = Sweep {
            clockwise: true,
            long: false,
        };
        Self::new()
            .move_to(x, y - radius_y)
            .arc_to((radius_x, radius_y), half, x, y + radius_y)
            .arc_to((radius_x, radius_y), half, x, y - radius_y)
            .close()
    }

    /// An open arc of the circle about `(x, y)`, beginning in the direction `from` and running
    /// `sweep` round: clockwise where `sweep` is positive. It is stroked as a ring's share. A
    /// sweep of a whole turn or more is the whole circle.
    #[must_use]
    pub fn arc(x: f64, y: f64, radius: f64, from: Angle, sweep: Angle) -> Self {
        let Some(arc) = Round::of(x, y, radius, from, sweep) else {
            return Self::new();
        };
        let begun = Self::new().move_to(arc.begins.0, arc.begins.1);
        arc.onto(begun)
    }

    /// The part of the disc about `(x, y)` between the direction `from` and `sweep` round from
    /// it, with its point at the centre. A sweep of a whole turn or more is the whole disc.
    #[must_use]
    pub fn sector(x: f64, y: f64, radius: f64, from: Angle, sweep: Angle) -> Self {
        let Some(arc) = Round::of(x, y, radius, from, sweep) else {
            return Self::new();
        };
        if arc.whole {
            return Self::circle(x, y, radius);
        }
        arc.onto(
            Self::new()
                .move_to(x, y)
                .line_to(arc.begins.0, arc.begins.1),
        )
        .close()
    }

    /// The part of a ring about `(x, y)` between the radii `inner` and `outer`, from the
    /// direction `from` and `sweep` round from it: a band to fill.
    #[must_use]
    pub fn ring(x: f64, y: f64, outer: f64, inner: f64, from: Angle, sweep: Angle) -> Self {
        let (Some(out), Some(back)) = (
            Round::of(x, y, outer, from, sweep),
            Round::of(x, y, inner, from + sweep, sweep * -1.0),
        ) else {
            return Self::new();
        };
        if out.whole {
            return Self::circle(x, y, outer).and(Self::circle(x, y, inner));
        }
        let outside = out.onto(Self::new().move_to(out.begins.0, out.begins.1));
        back.onto(outside.line_to(back.begins.0, back.begins.1))
            .close()
    }

    /// The outline `share` of the way from this one to `other`, where the two are made of the
    /// same steps: each point stands between the two it stands at, and an arc between two
    /// arcs is an arc, so that a ring's end goes round and not across. Lines through more points
    /// come from lines through fewer by the last point parting into those that are new. With
    /// other steps there is no way between the two.
    pub(crate) fn between(&self, other: &Self, share: f64) -> Option<Self> {
        let mix = |from: f64, to: f64| (to - from).mul_add(share, from);
        let straight = |path: &Self| {
            path.steps.iter().enumerate().all(|(at, step)| {
                matches!(step, Step::Line(..)) || (at == 0 && matches!(step, Step::Move(..)))
            })
        };
        let (mut one, mut two) = (self.steps.clone(), other.steps.clone());
        if one.len() != two.len() {
            if !(straight(self) && straight(other)) {
                return None;
            }
            for (short, long) in [(one.len(), two.len()), (two.len(), one.len())] {
                if short < long {
                    let fewer = if one.len() < two.len() {
                        &mut one
                    } else {
                        &mut two
                    };
                    let last = match fewer.last()? {
                        Step::Move(x, y) | Step::Line(x, y) => Step::Line(*x, *y),
                        _ => return None,
                    };
                    fewer.resize(long, last);
                }
            }
        }
        // Where the pen stands in each, which an arc is reckoned from.
        let (mut at_one, mut at_two) = ((0.0, 0.0), (0.0, 0.0));
        let mut steps = Vec::with_capacity(one.len());
        for (one, two) in one.iter().zip(&two) {
            let (step, to_one, to_two) = match (*one, *two) {
                (Step::Move(x, y), Step::Move(to_x, to_y)) => {
                    (Step::Move(mix(x, to_x), mix(y, to_y)), (x, y), (to_x, to_y))
                }
                (Step::Line(x, y), Step::Line(to_x, to_y)) => {
                    (Step::Line(mix(x, to_x), mix(y, to_y)), (x, y), (to_x, to_y))
                }
                (Step::Quad(from), Step::Quad(to)) => {
                    let mut mixed = from;
                    for (part, to) in mixed.iter_mut().zip(to) {
                        *part = mix(*part, to);
                    }
                    (Step::Quad(mixed), (from[2], from[3]), (to[2], to[3]))
                }
                (Step::Cubic(from), Step::Cubic(to)) => {
                    let mut mixed = from;
                    for (part, to) in mixed.iter_mut().zip(to) {
                        *part = mix(*part, to);
                    }
                    (Step::Cubic(mixed), (from[4], from[5]), (to[4], to[5]))
                }
                (
                    Step::Arc { radius, sweep, to },
                    Step::Arc {
                        radius: to_radius,
                        sweep: to_sweep,
                        to: to_to,
                    },
                ) => {
                    let from = Bow::of(at_one, radius, sweep, to);
                    let then = Bow::of(at_two, to_radius, to_sweep, to_to);
                    let mixed = match (from, then) {
                        (Some(from), Some(then)) => Bow {
                            centre: (
                                mix(from.centre.0, then.centre.0),
                                mix(from.centre.1, then.centre.1),
                            ),
                            radius: (
                                mix(from.radius.0, then.radius.0),
                                mix(from.radius.1, then.radius.1),
                            ),
                            begins: mix(from.begins, then.begins),
                            sweep: mix(from.sweep, then.sweep),
                        }
                        .step(),
                        _ => Step::Arc {
                            radius: to_radius,
                            sweep: to_sweep,
                            to: (mix(to.0, to_to.0), mix(to.1, to_to.1)),
                        },
                    };
                    (mixed, to, to_to)
                }
                (Step::Close, Step::Close) => (Step::Close, at_one, at_two),
                _ => return None,
            };
            steps.push(step);
            (at_one, at_two) = (to_one, to_two);
        }
        Some(Self { steps })
    }

    /// Straight lines through `points` in turn, left open.
    #[must_use]
    pub fn lines(points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let mut path = Self::new();
        for (at, (x, y)) in points.into_iter().enumerate() {
            path = if at == 0 {
                path.move_to(x, y)
            } else {
                path.line_to(x, y)
            };
        }
        path
    }

    /// Straight lines through `points` in turn and back to the first.
    #[must_use]
    pub fn polygon(points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let path = Self::lines(points);
        if path.is_empty() { path } else { path.close() }
    }
}

/// An arc by its centre: how it is told between two arcs.
#[derive(Clone, Copy, Debug)]
struct Bow {
    centre: (f64, f64),
    radius: (f64, f64),
    /// Where it begins, in radians from the right by down the screen.
    begins: f64,
    /// How far it runs round, clockwise where above nought.
    sweep: f64,
}

impl Bow {
    /// The arc from `from` to `to` at `radius`, run as `sweep` says; none where the two points
    /// are one or the radius is nothing.
    fn of(from: (f64, f64), radius: (f64, f64), sweep: Sweep, to: (f64, f64)) -> Option<Self> {
        let (mut rx, mut ry) = (radius.0.abs(), radius.1.abs());
        if rx < 1e-9 || ry < 1e-9 {
            return None;
        }
        // On a circle of radius one, half of the way from the one point to the other.
        let half = ((from.0 - to.0) / 2.0 / rx, (from.1 - to.1) / 2.0 / ry);
        let far = half.0.hypot(half.1);
        if far < 1e-9 {
            return None;
        }
        // A radius too small to reach is made as large as it must be, as every renderer does.
        let reach = far.max(1.0);
        (rx, ry) = (rx * reach, ry * reach);
        let (half, far) = ((half.0 / reach, half.1 / reach), far / reach);
        let off = (1.0 - far * far).max(0.0).sqrt() / far;
        let side = if sweep.long == sweep.clockwise {
            -1.0
        } else {
            1.0
        };
        let middle = (side * off * half.1, -side * off * half.0);
        let begins = (half.1 - middle.1).atan2(half.0 - middle.0);
        let ends = (-half.1 - middle.1).atan2(-half.0 - middle.0);
        let mut runs = ends - begins;
        if sweep.clockwise && runs < 0.0 {
            runs += std::f64::consts::TAU;
        } else if !sweep.clockwise && runs > 0.0 {
            runs -= std::f64::consts::TAU;
        }
        Some(Self {
            centre: (
                middle.0.mul_add(rx, f64::midpoint(from.0, to.0)),
                middle.1.mul_add(ry, f64::midpoint(from.1, to.1)),
            ),
            radius: (rx, ry),
            begins,
            sweep: runs,
        })
    }

    fn step(self) -> Step {
        let ends = self.begins + self.sweep;
        Step::Arc {
            radius: self.radius,
            sweep: Sweep {
                clockwise: self.sweep > 0.0,
                long: self.sweep.abs() > std::f64::consts::PI,
            },
            to: (
                ends.cos().mul_add(self.radius.0, self.centre.0),
                ends.sin().mul_add(self.radius.1, self.centre.1),
            ),
        }
    }
}

/// An arc of a circle, as the steps that draw it.
struct Round {
    radius: f64,
    begins: (f64, f64),
    /// The point half way, which a whole circle is drawn through.
    middle: (f64, f64),
    ends: (f64, f64),
    sweep: Sweep,
    whole: bool,
}

impl Round {
    /// None where the arc has no length or no radius.
    fn of(x: f64, y: f64, radius: f64, from: Angle, sweep: Angle) -> Option<Self> {
        let turns = sweep.as_turns();
        if !(turns.is_finite() && radius.is_finite() && radius > 0.0) || turns == 0.0 {
            return None;
        }
        let whole = turns.abs() >= 1.0;
        let turns = turns.clamp(-1.0, 1.0);
        Some(Self {
            radius,
            begins: from.point(x, y, radius),
            middle: (from + Angle::turns(turns / 2.0)).point(x, y, radius),
            ends: (from + Angle::turns(turns)).point(x, y, radius),
            sweep: Sweep {
                clockwise: turns > 0.0,
                long: turns.abs() > 0.5,
            },
            whole,
        })
    }

    /// The arc drawn onto `path`, which stands at its beginning.
    fn onto(&self, path: Path) -> Path {
        let radius = (self.radius, self.radius);
        if self.whole {
            // One arc cannot end where it began: a whole circle is two halves.
            let half = Sweep {
                clockwise: self.sweep.clockwise,
                long: false,
            };
            return path
                .arc_to(radius, half, self.middle.0, self.middle.1)
                .arc_to(radius, half, self.begins.0, self.begins.1);
        }
        path.arc_to(radius, self.sweep, self.ends.0, self.ends.1)
    }
}

/// A length as the path syntax writes it: at most three places, no trailing noughts, and nought
/// for what is not finite.
fn written(out: &mut fmt::Formatter<'_>, length: f64) -> fmt::Result {
    if !length.is_finite() {
        return out.write_char('0');
    }
    let rounded = (length * 1000.0).round() / 1000.0;
    // Nought has one writing.
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    write!(out, "{rounded}")
}

fn pair(out: &mut fmt::Formatter<'_>, x: f64, y: f64) -> fmt::Result {
    written(out, x)?;
    out.write_char(',')?;
    written(out, y)
}

impl fmt::Display for Path {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for step in &self.steps {
            match *step {
                Step::Move(x, y) => {
                    out.write_char('M')?;
                    pair(out, x, y)?;
                }
                Step::Line(x, y) => {
                    out.write_char('L')?;
                    pair(out, x, y)?;
                }
                Step::Quad([cx, cy, x, y]) => {
                    out.write_char('Q')?;
                    pair(out, cx, cy)?;
                    out.write_char(' ')?;
                    pair(out, x, y)?;
                }
                Step::Cubic([ax, ay, bx, by, x, y]) => {
                    out.write_char('C')?;
                    pair(out, ax, ay)?;
                    out.write_char(' ')?;
                    pair(out, bx, by)?;
                    out.write_char(' ')?;
                    pair(out, x, y)?;
                }
                Step::Arc { radius, sweep, to } => {
                    out.write_char('A')?;
                    pair(out, radius.0.abs(), radius.1.abs())?;
                    write!(
                        out,
                        " 0 {} {} ",
                        u8::from(sweep.long),
                        u8::from(sweep.clockwise)
                    )?;
                    pair(out, to.0, to.1)?;
                }
                Step::Close => out.write_char('Z')?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Angle, Path};

    #[test]
    fn an_arc_of_a_whole_turn_or_more_is_drawn_as_two_halves() {
        // One arc from a point to itself draws nothing, so a full ring would vanish as it fills.
        let whole = Path::arc(10.0, 10.0, 5.0, Angle::ZERO, Angle::FULL).to_string();
        assert_eq!(whole, "M10,5A5,5 0 0 1 10,15A5,5 0 0 1 10,5");
        assert_eq!(
            Path::arc(10.0, 10.0, 5.0, Angle::ZERO, Angle::turns(3.0)).to_string(),
            whole
        );
    }

    #[test]
    fn an_arc_runs_clockwise_from_the_top_and_backwards_where_its_sweep_is_negative() {
        assert_eq!(
            Path::arc(0.0, 0.0, 10.0, Angle::ZERO, Angle::turns(0.25)).to_string(),
            "M0,-10A10,10 0 0 1 10,0"
        );
        assert_eq!(
            Path::arc(0.0, 0.0, 10.0, Angle::ZERO, Angle::turns(-0.25)).to_string(),
            "M0,-10A10,10 0 0 0 -10,0"
        );
        // Past half a turn it is the longer of the two arcs between its ends.
        assert_eq!(
            Path::arc(0.0, 0.0, 10.0, Angle::degrees(90.0), Angle::degrees(270.0)).to_string(),
            "M10,0A10,10 0 1 1 0,-10"
        );
    }

    #[test]
    fn an_arc_of_no_sweep_no_radius_or_no_number_is_no_figure() {
        assert!(Path::arc(0.0, 0.0, 10.0, Angle::ZERO, Angle::ZERO).is_empty());
        assert!(Path::arc(0.0, 0.0, 0.0, Angle::ZERO, Angle::FULL).is_empty());
        assert!(Path::arc(0.0, 0.0, 10.0, Angle::ZERO, Angle::turns(f64::NAN)).is_empty());
        assert!(Path::sector(0.0, 0.0, f64::INFINITY, Angle::ZERO, Angle::FULL).is_empty());
    }

    #[test]
    fn a_sector_has_its_point_at_the_centre_and_a_ring_runs_out_and_back() {
        assert_eq!(
            Path::sector(0.0, 0.0, 10.0, Angle::ZERO, Angle::turns(0.25)).to_string(),
            "M0,0L0,-10A10,10 0 0 1 10,0Z"
        );
        assert_eq!(
            Path::ring(0.0, 0.0, 10.0, 6.0, Angle::ZERO, Angle::turns(0.5)).to_string(),
            "M0,-10A10,10 0 0 1 0,10L0,6A6,6 0 0 0 0,-6Z"
        );
    }

    #[test]
    fn a_corner_is_held_to_half_the_shorter_side() {
        assert_eq!(
            Path::rounded(0.0, 0.0, 20.0, 10.0, 50.0),
            Path::rounded(0.0, 0.0, 20.0, 10.0, 5.0)
        );
        assert_eq!(
            Path::rounded(0.0, 0.0, 20.0, 10.0, 0.0),
            Path::rectangle(0.0, 0.0, 20.0, 10.0)
        );
    }

    #[test]
    fn a_length_is_written_to_three_places_and_what_is_not_finite_as_nought() {
        let path = Path::new().move_to(1.0 / 3.0, -0.0).line_to(f64::NAN, 2.5);
        assert_eq!(path.to_string(), "M0.333,0L0,2.5");
    }

    #[test]
    fn a_polygon_of_no_point_is_no_figure() {
        assert!(Path::polygon([]).is_empty());
        assert_eq!(
            Path::polygon([(0.0, 0.0), (4.0, 0.0), (2.0, 3.0)]).to_string(),
            "M0,0L4,0L2,3Z"
        );
    }

    #[test]
    fn a_rings_end_goes_round_and_not_across() {
        use super::Angle;
        let ring = |share: f64| Path::arc(20.0, 20.0, 16.0, Angle::ZERO, Angle::turns(share));
        // From a quarter to three quarters, half of the way is half a turn: its foot.
        let half = ring(0.25).between(&ring(0.75), 0.5).unwrap();
        assert_eq!(half.to_string(), ring(0.5).to_string());
        let near = ring(0.25).between(&ring(0.75), 0.75).unwrap();
        assert_eq!(near.to_string(), ring(0.625).to_string());
    }

    #[test]
    fn lines_through_one_more_point_grow_out_of_the_last_and_other_steps_have_no_way_between() {
        let two = Path::lines([(0.0, 10.0), (10.0, 4.0)]);
        let three = Path::lines([(0.0, 10.0), (10.0, 4.0), (20.0, 8.0)]);
        let half = two.between(&three, 0.5).unwrap();
        assert_eq!(half.to_string(), "M0,10L10,4L15,6");
        assert_eq!(
            three.between(&two, 1.0).unwrap().to_string(),
            "M0,10L10,4L10,4"
        );
        assert!(two.between(&Path::circle(0.0, 0.0, 4.0), 0.5).is_none());
    }
}
