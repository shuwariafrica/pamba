//! How the ground is laid when nobody has drawn a plan of anything: from which thing stands in
//! which room, and what each is plugged into.
//!
//! A thing that is plugged into nothing of its room begins a row, and what is plugged into it
//! stands beside it in that row, so a computer has its printer at its side and the printer its
//! drawer. A room is as wide as its longest row and as deep as it has rows. A place's rooms stand
//! side by side on its plot, and the plots are laid in rows in the order the places are said,
//! with open ground between them for her hand. Nothing here depends on anything but what is
//! said, so a thing stands where it stood yesterday.

use crate::said::Place;

/// How wide a thing's room is in its row, and how deep a row is.
const CELL: f64 = 1.5;
const ROW: f64 = 1.7;
/// The room about a room's things, and about a plot's rooms.
const WITHIN: f64 = 0.3;
const MARGIN: f64 = 0.45;
/// The bare strip at a plot's near edge, where its name stands.
const APRON: f64 = 0.7;
/// The open ground between two plots.
const BETWEEN: f64 = 1.8;

pub(crate) struct LaidRoom {
    /// Its left and far corner on the ground.
    pub(crate) corner: (f64, f64),
    pub(crate) size: (f64, f64),
    /// How many things stand in it.
    pub(crate) things: usize,
}

pub(crate) struct LaidPlace {
    pub(crate) corner: (f64, f64),
    pub(crate) size: (f64, f64),
    pub(crate) rooms: Vec<LaidRoom>,
    /// Where each thing stands on the ground, in the order they are said.
    pub(crate) things: Vec<(f64, f64)>,
}

pub(crate) struct Laid {
    pub(crate) places: Vec<LaidPlace>,
    pub(crate) least: (f64, f64),
    pub(crate) most: (f64, f64),
}

/// One place, with its corner at nought.
fn place(said: &Place) -> LaidPlace {
    let mut rooms = Vec::new();
    let mut things = vec![(0.0, 0.0); said.things.len()];
    let mut left = MARGIN;
    let mut deepest: f64 = 0.0;
    for room in 0..said.rooms.len() {
        // The rows of this room: each begun by a thing plugged into nothing here.
        let mut rows: Vec<Vec<usize>> = Vec::new();
        for (number, thing) in said.things.iter().enumerate() {
            if thing.room != room {
                continue;
            }
            let beside = thing
                .on
                .and_then(|on| rows.iter().position(|row| row.contains(&on)));
            match beside {
                Some(row) => rows[row].push(number),
                None => rows.push(vec![number]),
            }
        }
        let longest = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
        let size = (
            longest as f64 * CELL + 2.0 * WITHIN,
            rows.len().max(1) as f64 * ROW + 2.0 * WITHIN,
        );
        for (down, row) in rows.iter().enumerate() {
            for (across, number) in row.iter().enumerate() {
                things[*number] = (
                    left + WITHIN + (across as f64 + 0.5) * CELL,
                    MARGIN + WITHIN + (down as f64 + 0.55) * ROW,
                );
            }
        }
        rooms.push(LaidRoom {
            corner: (left, MARGIN),
            size,
            things: rows.iter().map(Vec::len).sum(),
        });
        left += size.0 + WITHIN;
        deepest = deepest.max(size.1);
    }
    LaidPlace {
        corner: (0.0, 0.0),
        size: (left - WITHIN + MARGIN, deepest + 2.0 * MARGIN + APRON),
        rooms,
        things,
    }
}

/// The whole ground, its middle at nought.
pub(crate) fn laid(said: &[Place]) -> Laid {
    let mut places: Vec<LaidPlace> = said.iter().map(place).collect();
    let area: f64 = places
        .iter()
        .map(|place| (place.size.0 + BETWEEN) * (place.size.1 + BETWEEN))
        .sum();
    // Wider than deep, as her glass is, and the far side is drawn the flatter.
    let across = (area * 2.1).sqrt();
    // Which plots stand in which row, and how wide each row is.
    let mut rows: Vec<(Vec<usize>, f64)> = vec![(Vec::new(), 0.0)];
    for (at, place) in places.iter().enumerate() {
        let row = rows
            .last_mut()
            .unwrap_or_else(|| unreachable!("a row was begun"));
        if row.0.is_empty() || row.1 + BETWEEN + place.size.0 <= across {
            row.1 += if row.0.is_empty() { 0.0 } else { BETWEEN } + place.size.0;
            row.0.push(at);
        } else {
            rows.push((vec![at], place.size.0));
        }
    }
    let widest = rows.iter().map(|row| row.1).fold(0.0_f64, f64::max);
    let mut begins = vec![(0.0_f64, 0.0_f64); places.len()];
    let mut towards = 0.0_f64;
    for (row, wide) in &rows {
        // A row narrower than the widest stands in its middle.
        let mut right = (widest - wide) / 2.0;
        let mut deepest = 0.0_f64;
        for at in row {
            begins[*at] = (right, towards);
            right += places[*at].size.0 + BETWEEN;
            deepest = deepest.max(places[*at].size.1);
        }
        towards += deepest + BETWEEN;
    }
    let mut most = (0.0_f64, 0.0_f64);
    for (at, place) in places.iter_mut().enumerate() {
        let by = begins[at];
        place.corner = by;
        for room in &mut place.rooms {
            room.corner = (room.corner.0 + by.0, room.corner.1 + by.1);
        }
        for thing in &mut place.things {
            *thing = (thing.0 + by.0, thing.1 + by.1);
        }
        most = (
            most.0.max(by.0 + place.size.0),
            most.1.max(by.1 + place.size.1),
        );
    }
    let half = (most.0 / 2.0, most.1 / 2.0);
    for place in &mut places {
        place.corner = (place.corner.0 - half.0, place.corner.1 - half.1);
        for room in &mut place.rooms {
            room.corner = (room.corner.0 - half.0, room.corner.1 - half.1);
        }
        for thing in &mut place.things {
            *thing = (thing.0 - half.0, thing.1 - half.1);
        }
    }
    Laid {
        places,
        least: (-half.0, -half.1),
        most: half,
    }
}
