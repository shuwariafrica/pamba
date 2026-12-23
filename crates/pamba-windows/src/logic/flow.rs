/// A part of a flow as the platform measured it: its desired width and height, and whether it
/// stands on a row of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    width: f32,
    height: f32,
    alone: bool,
}

impl Measured {
    /// A part `width` by `height`, standing beside the others while a row holds it.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            alone: false,
        }
    }

    /// The part on a row of its own.
    #[must_use]
    pub const fn alone(self) -> Self {
        Self {
            alone: true,
            ..self
        }
    }
}

/// The room left between two parts beside each other, and between two rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaps {
    /// Between two parts on a row.
    pub across: f32,
    /// Between a row and the row beneath it.
    pub down: f32,
}

/// Where each part of a flow stands, from the flow's top left corner, and the room the whole takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    /// Each part's top left corner, in the parts' order.
    pub places: Vec<(f32, f32)>,
    /// The far edge of the widest row.
    pub width: f32,
    /// The bottom of the last row.
    pub height: f32,
}

/// Lays `parts` in a work `across` wide: each beside the part before while the row holds it, else
/// at the start of a row beneath the row's tallest part. A part `alone` stands on a row of its
/// own; a part wider than the work starts a row and is laid whole. A row holds a part whose far
/// edge meets `across` exactly.
#[must_use]
pub fn lay(parts: &[Measured], across: f32, gaps: Gaps) -> Laid {
    let mut places = Vec::with_capacity(parts.len());
    let (mut x, mut y, mut tallest, mut widest) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    // Whether the row holds a part, and whether that part stands alone.
    let (mut begun, mut shut) = (false, false);
    for part in parts {
        if begun && (part.alone || shut || x + part.width > across) {
            y += tallest + gaps.down;
            x = 0.0;
            tallest = 0.0;
        }
        places.push((x, y));
        widest = widest.max(x + part.width);
        x += part.width + gaps.across;
        tallest = tallest.max(part.height);
        begun = true;
        shut = part.alone;
    }
    Laid {
        places,
        width: widest,
        height: if begun { y + tallest } else { 0.0 },
    }
}

#[cfg(test)]
mod tests {
    use super::{Gaps, Laid, Measured, lay};

    const GAPS: Gaps = Gaps {
        across: 24.0,
        down: 16.0,
    };

    #[test]
    fn parts_the_row_holds_stand_beside_each_other_a_gap_apart() {
        let laid = lay(
            &[Measured::new(300.0, 100.0), Measured::new(200.0, 80.0)],
            1000.0,
            GAPS,
        );

        assert_eq!(laid.places, [(0.0, 0.0), (324.0, 0.0)]);
        assert_eq!((laid.width, laid.height), (524.0, 100.0));
    }

    #[test]
    fn a_part_the_row_cannot_hold_starts_a_row_beneath_the_rows_tallest() {
        let laid = lay(
            &[
                Measured::new(400.0, 200.0),
                Measured::new(400.0, 120.0),
                Measured::new(300.0, 50.0),
            ],
            1000.0,
            GAPS,
        );

        assert_eq!(laid.places, [(0.0, 0.0), (424.0, 0.0), (0.0, 216.0)]);
        assert_eq!((laid.width, laid.height), (824.0, 266.0));
    }

    #[test]
    fn a_part_meeting_the_works_edge_exactly_stands_beside() {
        let laid = lay(
            &[Measured::new(476.0, 10.0), Measured::new(500.0, 10.0)],
            1000.0,
            GAPS,
        );

        assert_eq!(laid.places, [(0.0, 0.0), (500.0, 0.0)]);
    }

    #[test]
    fn a_part_wider_than_the_work_is_laid_whole_at_a_rows_start_and_the_next_goes_beneath() {
        let laid = lay(
            &[
                Measured::new(300.0, 40.0),
                Measured::new(1600.0, 60.0),
                Measured::new(100.0, 20.0),
            ],
            900.0,
            GAPS,
        );

        assert_eq!(laid.places, [(0.0, 0.0), (0.0, 56.0), (0.0, 132.0)]);
        assert_eq!((laid.width, laid.height), (1600.0, 152.0));
    }

    #[test]
    fn a_part_alone_stands_on_a_row_of_its_own_though_the_row_has_room() {
        let laid = lay(
            &[
                Measured::new(100.0, 30.0),
                Measured::new(100.0, 40.0).alone(),
                Measured::new(100.0, 50.0),
            ],
            1000.0,
            GAPS,
        );

        assert_eq!(laid.places, [(0.0, 0.0), (0.0, 46.0), (0.0, 102.0)]);
        assert_eq!((laid.width, laid.height), (100.0, 152.0));
    }

    #[test]
    fn a_first_part_alone_starts_no_empty_row() {
        let laid = lay(&[Measured::new(100.0, 30.0).alone()], 1000.0, GAPS);

        assert_eq!(laid.places, [(0.0, 0.0)]);
        assert_eq!((laid.width, laid.height), (100.0, 30.0));
    }

    #[test]
    fn no_parts_take_no_room() {
        assert_eq!(
            lay(&[], 1000.0, GAPS),
            Laid {
                places: Vec::new(),
                width: 0.0,
                height: 0.0,
            }
        );
    }
}
