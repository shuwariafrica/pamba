//! What stands flat in a scene, as the renderer that draws the scene's solids draws it: words
//! and plain surfaces, each where it lies about the thing it belongs to. The rules, with no
//! platform in them.
//!
//! A flat thing of a scene is something a person presses, reaches by keys and has read aloud,
//! and the platform's own elements stay what does that. What is *seen* of it is a few marks:
//! each a run of words or a plain surface, in a room of its own so many effective pixels from
//! the thing's middle. The renderer stands every mark where the thing's place is drawn at
//! that moment, in the same picture as the solids. So a word keeps to its thing while the
//! camera travels and while a hand pulls the scene along, which two renderers that each go
//! by their own clock cannot promise.
//!
//! Words are written once, as the platform's own text layout breaks and shapes them, into a
//! picture the chip reads ([`Shelves`] says where in it), and are then drawn point for point:
//! at rest every mark begins on a whole point of the screen, so its letters are as sharp as
//! any other text in the window.

use super::scene::Seen;

/// How many numbers a corner of a mark is: where it stands in the picture (two), where it is
/// within its own room and how far that room reaches (two and two), where its words lie in
/// the picture of words (two), its fill and its line (four and four), and how round, how
/// thick its line, which kind it is, and one to spare.
pub const CORNER: usize = 20;

/// Where a run of words stands across its room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Across {
    #[default]
    Start,
    Middle,
    End,
}

/// How high letters of `size` stand where Windows' text is set to `factor` times its size
/// ("Make text bigger", from 1 to 2.25), as Windows' own text does it.
///
/// Windows does not multiply. Small letters grow by nearly the whole factor and large ones by
/// less, so that a heading does not push everything else off the glass: a size gains
/// `max(18 - e ln(size), 0)` for each whole step of the factor. Measured against Windows' own
/// layout at a factor of 1.5: 12 becomes 17.6, 14 becomes 19.4, 16.5 becomes 21.7.
///
/// Words drawn by anything but Windows' own text (a scene's own picture) are written at this
/// size, in the room Windows gave them. Written at `size * factor` they were up to a third
/// too large for that room, and nearly every word of a scene was cut for whoever reads large
/// letters.
#[must_use]
pub fn scaled(size: f64, factor: f64) -> f64 {
    if !(size.is_finite() && factor.is_finite()) || size <= 0.0 || factor <= 1.0 {
        return size;
    }
    size + (18.0 - std::f64::consts::E * size.ln()).max(0.0) * (factor - 1.0)
}

/// A run of words as it is written.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub text: String,
    /// The family of its letters, as the platform names it.
    pub face: String,
    /// How high its letters are, in effective pixels.
    pub size: f64,
    /// How heavy they are: 400 is regular, 600 semibold, 700 bold.
    pub weight: u16,
    pub slanted: bool,
    /// Its colour as a screen holds it, and how solid it is.
    pub colour: [f64; 4],
    /// Whether it breaks into lines where its room ends.
    pub wraps: bool,
    /// Whether what its room does not hold ends in an ellipsis.
    pub trims: bool,
    pub across: Across,
}

/// A plain surface: one fill, a line about it, and corners rounded alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// Its fill and its line as a screen holds them, each with how solid it is.
    pub fill: [f64; 4],
    pub line: [f64; 4],
    /// How thick the line is and how round the corners are, in effective pixels.
    pub thick: f64,
    pub round: f64,
}

/// What a mark shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Words(Words),
    Plate(Plate),
}

/// One mark of a flat thing: what it shows, and the room it takes, in effective pixels from
/// the thing's middle: its left, its top, how wide and how high.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub room: (f64, f64, f64, f64),
    pub shown: Shown,
}

/// A flat thing of a scene as it is seen: where it stands in the scene, and its marks from
/// the one that lies beneath the others to the one that lies over them.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// What tells it from the scene's other things, from one drawing to the next: a thing
    /// that keeps it is seen to go where a later drawing stands it.
    pub key: u64,
    /// Where it stands: to her right, up, and towards her, in the scene's own units.
    pub place: (f64, f64, f64),
    pub marks: Vec<Mark>,
}

/// Where the middle of a thing that stands at `place` lies in a picture `pixels` wide and
/// high of a room `room` effective pixels wide and high, as `seen` sees the scene: so many of
/// the picture's own points from its left and from its top. On a whole point where the
/// camera `rests`, so that words begin on one; wherever the place is drawn while it travels,
/// so that nothing steps. None where the place stands at her eye or behind it.
///
/// It is where [`lit::drawn_by`](super::lit::drawn_by) draws a solid's corner at the same
/// place.
#[must_use]
pub fn stands_at(
    seen: &Seen,
    place: (f64, f64, f64),
    room: (f64, f64),
    pixels: (u32, u32),
    rests: bool,
) -> Option<(f64, f64)> {
    let (right, down) = seen.drawn(place)?;
    let by = scale(room, pixels);
    let at = ((right + room.0 / 2.0) * by.0, (down + room.1 / 2.0) * by.1);
    if !(at.0.is_finite() && at.1.is_finite()) {
        return None;
    }
    Some(if rests {
        (at.0.round(), at.1.round())
    } else {
        at
    })
}

/// How many of a picture's own points an effective pixel is, across and down.
#[must_use]
pub fn scale(room: (f64, f64), pixels: (u32, u32)) -> (f64, f64) {
    let of = |pixels: u32, room: f64| {
        if room.is_finite() && room > 0.0 {
            f64::from(pixels.max(1)) / room
        } else {
            1.0
        }
    };
    (of(pixels.0, room.0), of(pixels.1, room.1))
}

/// What a mark is painted with, once its words are written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    /// Words, where they lie in the picture of words: its left, top, right and foot as
    /// shares of that picture; and how far they are seen.
    Words {
        lie: (f64, f64, f64, f64),
        seen: f64,
    },
    /// A plain surface, how far it is seen, and how many points of the picture an effective
    /// pixel is: its line and its corners are said in effective pixels.
    Plate { plate: Plate, seen: f64, by: f64 },
}

/// A colour as a chip lays one thing over another: each part times how solid it is.
fn over(colour: [f64; 4], seen: f64) -> [f64; 4] {
    let [red, green, blue, solid] = colour;
    let solid = (solid * seen).clamp(0.0, 1.0);
    [red * solid, green * solid, blue * solid, solid]
}

/// Adds one mark to `corners` and `order`: a rectangle whose left top lies `at` points of the
/// picture from the picture's own, `size` points wide and high, in a picture `pixels` wide and
/// high.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a graphics chip holds its numbers as floats"
)]
pub fn lay(
    corners: &mut Vec<f32>,
    order: &mut Vec<u32>,
    at: (f64, f64),
    size: (f64, f64),
    pixels: (u32, u32),
    paint: Paint,
) {
    if !(size.0 > 0.0 && size.1 > 0.0) {
        return;
    }
    let first = u32::try_from(corners.len() / CORNER).unwrap_or(u32::MAX);
    let half = (size.0 / 2.0, size.1 / 2.0);
    let (reads, fill, edge, round, thick, kind) = match paint {
        Paint::Words { lie, seen } => (
            lie,
            [1.0, 1.0, 1.0, seen.clamp(0.0, 1.0)],
            [0.0; 4],
            0.0,
            0.0,
            1.0,
        ),
        Paint::Plate { plate, seen, by } => {
            let by = if by.is_finite() && by > 0.0 { by } else { 1.0 };
            (
                (0.0, 0.0, 0.0, 0.0),
                over(plate.fill, seen),
                over(plate.line, seen),
                (plate.round.max(0.0) * by).min(half.0.min(half.1)),
                plate.thick.max(0.0) * by,
                0.0,
            )
        }
    };
    let (wide, high) = (f64::from(pixels.0.max(1)), f64::from(pixels.1.max(1)));
    for (across, down) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let (x, y) = (at.0 + across * size.0, at.1 + down * size.1);
        let [fill_red, fill_green, fill_blue, fill_solid] = fill;
        let [edge_red, edge_green, edge_blue, edge_solid] = edge;
        corners.extend(
            [
                x / wide * 2.0 - 1.0,
                1.0 - y / high * 2.0,
                (across * 2.0 - 1.0) * half.0,
                (down * 2.0 - 1.0) * half.1,
                half.0,
                half.1,
                reads.0 + across * (reads.2 - reads.0),
                reads.1 + down * (reads.3 - reads.1),
                fill_red,
                fill_green,
                fill_blue,
                fill_solid,
                edge_red,
                edge_green,
                edge_blue,
                edge_solid,
                round,
                thick,
                kind,
                0.0,
            ]
            .map(|part| part as f32),
        );
    }
    order.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
}

/// Where each run of words lies in the one picture they are all written into: laid in rows
/// from its top, each row as high as the first run that began it, each run beside the last.
#[derive(Clone, Debug)]
pub struct Shelves {
    wide: u32,
    high: u32,
    rows: Vec<Shelf>,
}

#[derive(Clone, Copy, Debug)]
struct Shelf {
    top: u32,
    high: u32,
    used: u32,
}

impl Shelves {
    /// An empty picture `wide` points across and `high` down.
    #[must_use]
    pub const fn new(wide: u32, high: u32) -> Self {
        Self {
            wide,
            high,
            rows: Vec::new(),
        }
    }

    /// How wide and high the picture is.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.wide, self.high)
    }

    /// Room for a run `wide` points across and `high` down: where its left top lies. None
    /// where the picture has no such room left.
    pub fn take(&mut self, wide: u32, high: u32) -> Option<(u32, u32)> {
        if wide == 0 || high == 0 || wide > self.wide || high > self.high {
            return None;
        }
        // A row it fits that is not much higher than it: a small word is never laid into a
        // row begun by a title, which would waste the row.
        let fits = self.rows.iter_mut().find(|shelf| {
            shelf.high >= high
                && shelf.high <= high.saturating_add(high / 4).saturating_add(2)
                && self.wide - shelf.used >= wide
        });
        if let Some(shelf) = fits {
            let at = (shelf.used, shelf.top);
            shelf.used += wide;
            return Some(at);
        }
        let top = self
            .rows
            .last()
            .map_or(0, |shelf| shelf.top.saturating_add(shelf.high));
        if self.high.saturating_sub(top) < high {
            return None;
        }
        self.rows.push(Shelf {
            top,
            high,
            used: wide,
        });
        Some((0, top))
    }

    /// Everything written is let go.
    pub fn clear(&mut self) {
        self.rows.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::lit;
    use crate::view::{Angle, Camera};

    /// Letters grow as Windows' own text grows them: by nearly the whole factor where they
    /// are small, by less where they are large, and not at all at a factor of one. The
    /// figures are Windows' own, measured from what it laid out at a factor of 1.5.
    #[test]
    fn letters_grow_as_windows_own_text_grows_them() {
        let near = |size: f64, grown: f64| (scaled(size, 1.5) - grown).abs() < 0.15;
        assert!(near(12.0, 17.6) && near(14.0, 19.4) && near(16.5, 21.7));
        // Never by the whole factor, and the larger the less.
        assert!(scaled(12.0, 1.5) / 12.0 > scaled(28.0, 1.5) / 28.0);
        assert!(scaled(28.0, 2.25) < 28.0 * 2.25);
        // At the usual size, and for a size that is none, nothing changes.
        assert!((scaled(13.5, 1.0) - 13.5).abs() < f64::EPSILON);
        assert!((scaled(0.0, 1.5)).abs() < f64::EPSILON);
        // Letters never shrink, however large they are.
        assert!(scaled(900.0, 2.25) >= 900.0);
    }

    fn near(one: f64, other: f64, within: f64) -> bool {
        (one - other).abs() <= within
    }

    #[test]
    fn a_mark_stands_where_a_solids_corner_is_drawn_at_the_same_place() {
        let camera = Camera {
            turn: Angle::degrees(24.0),
            tilt: Angle::degrees(48.0),
            distance: 16.0,
            looks_at: (2.0, 0.0, -1.5),
        };
        let seen = Seen::new(camera, 40.0);
        let (room, pixels) = ((1200.0, 700.0), (1500, 875));
        let drawn = lit::drawn_by(&seen, room, [-30.0, 0.0, -30.0], [30.0, 6.0, 30.0]);
        for place in [(0.0, 0.0, 0.0), (4.5, 0.75, -3.0), (-7.0, 2.0, 5.5)] {
            // The solid's corner, as the chip stands it: divided by how the far narrows.
            let through = |column: usize| {
                let cell = |row: usize| {
                    drawn
                        .get(row)
                        .and_then(|row| row.get(column))
                        .copied()
                        .unwrap_or(0.0)
                };
                place.0 * cell(0) + place.1 * cell(1) + place.2 * cell(2) + cell(3)
            };
            let (x, y, w) = (through(0), through(1), through(3));
            let solid = (
                (x / w + 1.0) / 2.0 * f64::from(pixels.0),
                (1.0 - y / w) / 2.0 * f64::from(pixels.1),
            );
            let Some(mark) = stands_at(&seen, place, room, pixels, false) else {
                panic!("a place before her eye is drawn");
            };
            assert!(
                near(mark.0, solid.0, 1e-6) && near(mark.1, solid.1, 1e-6),
                "{place:?}: {mark:?} against {solid:?}"
            );
            // At rest it begins on a whole point, never more than half a point away.
            let Some(rested) = stands_at(&seen, place, room, pixels, true) else {
                panic!("a place before her eye is drawn");
            };
            assert!(near(rested.0, rested.0.round(), 1e-12) && near(rested.0, mark.0, 0.5 + 1e-9));
            assert!(near(rested.1, rested.1.round(), 1e-12) && near(rested.1, mark.1, 0.5 + 1e-9));
        }
    }

    #[test]
    fn a_mark_is_four_corners_that_cover_its_room_and_no_more() {
        let (mut corners, mut order) = (Vec::new(), Vec::new());
        let plate = Plate {
            fill: [1.0, 0.5, 0.0, 0.5],
            line: [0.0, 0.0, 0.0, 1.0],
            thick: 1.0,
            round: 40.0,
        };
        lay(
            &mut corners,
            &mut order,
            (100.0, 50.0),
            (60.0, 20.0),
            (200, 100),
            Paint::Plate {
                plate,
                seen: 1.0,
                by: 1.0,
            },
        );
        assert_eq!(corners.len(), 4 * CORNER);
        assert_eq!(order, [0, 1, 2, 0, 2, 3]);
        let (first, third) = (
            corners.get(..CORNER).unwrap_or(&[]),
            corners.get(2 * CORNER..3 * CORNER).unwrap_or(&[]),
        );
        // The left top at a hundred of two hundred across is the middle; the right foot at
        // seventy of a hundred down is two fifths beneath it.
        assert!(near(f64::from(*first.first().unwrap_or(&9.0)), 0.0, 1e-6));
        assert!(near(f64::from(*first.get(1).unwrap_or(&9.0)), 0.0, 1e-6));
        assert!(near(f64::from(*third.first().unwrap_or(&9.0)), 0.6, 1e-6));
        assert!(near(f64::from(*third.get(1).unwrap_or(&9.0)), -0.4, 1e-6));
        // Its fill is laid over as solid as it is: half; and no corner is rounder than the
        // room is high.
        assert!(near(f64::from(*first.get(8).unwrap_or(&9.0)), 0.5, 1e-6));
        assert!(near(f64::from(*first.get(11).unwrap_or(&9.0)), 0.5, 1e-6));
        assert!(near(f64::from(*first.get(16).unwrap_or(&9.0)), 10.0, 1e-6));
        // A mark with no room is no mark.
        lay(
            &mut corners,
            &mut order,
            (0.0, 0.0),
            (0.0, 20.0),
            (200, 100),
            Paint::Words {
                lie: (0.0, 0.0, 1.0, 1.0),
                seen: 1.0,
            },
        );
        assert_eq!(corners.len(), 4 * CORNER);
    }

    #[test]
    fn runs_of_words_never_lie_on_each_other_and_a_full_picture_says_so() {
        let mut shelves = Shelves::new(256, 64);
        let mut taken: Vec<(u32, u32, u32, u32)> = Vec::new();
        for (wide, high) in [
            (100, 20),
            (100, 18),
            (100, 20),
            (40, 30),
            (200, 12),
            (56, 20),
            (30, 12),
        ] {
            if let Some((left, top)) = shelves.take(wide, high) {
                assert!(left + wide <= 256 && top + high <= 64);
                for (other_left, other_top, other_wide, other_high) in &taken {
                    let apart = left + wide <= *other_left
                        || other_left + other_wide <= left
                        || top + high <= *other_top
                        || other_top + other_high <= top;
                    assert!(apart, "{wide} by {high} lies on another");
                }
                taken.push((left, top, wide, high));
            }
        }
        assert!(taken.len() >= 5);
        assert_eq!(shelves.take(300, 10), None);
        assert_eq!(shelves.take(10, 60), None);
        shelves.clear();
        assert_eq!(shelves.take(256, 64), Some((0, 0)));
    }
}
