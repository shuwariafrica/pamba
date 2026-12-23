/// An act of a row as the platform measured it, with the room after it, and the order it folds in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Folding {
    width: f32,
    order: u32,
}

impl Folding {
    /// An act `width` wide. Acts of an order above 0 fold first, the lowest order first and every
    /// act of one order together; acts of order 0 fold after them, one at a time from the row's end.
    #[must_use]
    pub const fn new(width: f32, order: u32) -> Self {
        Self { width, order }
    }
}

/// A row's menu mark, as the platform measured it with the room before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    width: f32,
    always: bool,
}

impl Mark {
    /// A mark `width` wide that stands only while the row folds an act.
    #[must_use]
    pub const fn when_folding(width: f32) -> Self {
        Self {
            width,
            always: false,
        }
    }

    /// A mark `width` wide that stands whatever the row folds, as it does for a row with a menu of
    /// its own.
    #[must_use]
    pub const fn always(width: f32) -> Self {
        Self {
            width,
            always: true,
        }
    }
}

/// Which of `acts`, in their order, a row `across` wide keeps in view beside its `mark`: every act
/// where all of them fit and the mark need not stand, else as many as fit beside the mark, the
/// others folded in their fold order. A width below zero or not a number takes no room. A row
/// holds acts whose far edge meets `across` exactly.
#[must_use]
pub fn fold(acts: &[Folding], across: f32, mark: Mark) -> Vec<bool> {
    let width = |act: &Folding| act.width.max(0.0);
    let mut kept = vec![true; acts.len()];
    let mut used: f32 = acts.iter().map(width).sum();
    if !mark.always && used <= across {
        return kept;
    }
    let room = across - mark.width.max(0.0);
    let mut orders: Vec<u32> = acts
        .iter()
        .map(|act| act.order)
        .filter(|order| *order > 0)
        .collect();
    orders.sort_unstable();
    orders.dedup();
    for order in orders {
        if used <= room {
            return kept;
        }
        for (act, kept) in acts.iter().zip(kept.iter_mut()) {
            if act.order == order {
                *kept = false;
                used -= width(act);
            }
        }
    }
    for (act, kept) in acts.iter().zip(kept.iter_mut()).rev() {
        if used <= room {
            break;
        }
        if act.order == 0 {
            *kept = false;
            used -= width(act);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::{Folding, Mark, fold};

    const MARK: f32 = 36.0;

    fn acts(given: &[(f32, u32)]) -> Vec<Folding> {
        given
            .iter()
            .map(|(width, order)| Folding::new(*width, *order))
            .collect()
    }

    #[test]
    fn a_row_that_holds_every_act_keeps_them_all_and_shows_no_mark() {
        let row = acts(&[(100.0, 0), (100.0, 0), (100.0, 0)]);

        assert_eq!(
            fold(&row, 300.0, Mark::when_folding(MARK)),
            [true, true, true],
            "the far edge meets the row's"
        );
    }

    #[test]
    fn acts_of_no_order_fold_from_the_rows_end_until_the_rest_fit_beside_the_mark() {
        let row = acts(&[(100.0, 0), (100.0, 0), (100.0, 0)]);

        assert_eq!(
            fold(&row, 299.0, Mark::when_folding(MARK)),
            [true, true, false],
            "one fold leaves 200 against 263 beside the mark"
        );
        assert_eq!(
            fold(&row, 235.0, Mark::when_folding(MARK)),
            [true, false, false],
            "200 against 199 beside the mark folds one more"
        );
    }

    #[test]
    fn a_row_with_a_menu_of_its_own_keeps_room_for_its_mark() {
        let row = acts(&[(100.0, 0), (100.0, 0), (100.0, 0)]);

        assert_eq!(fold(&row, 300.0, Mark::always(MARK)), [true, true, false]);
        assert_eq!(fold(&row, 336.0, Mark::always(MARK)), [true, true, true]);
    }

    #[test]
    fn acts_given_an_order_fold_first_the_lowest_first() {
        let row = acts(&[(100.0, 0), (100.0, 2), (100.0, 1), (100.0, 0)]);

        assert_eq!(
            fold(&row, 340.0, Mark::when_folding(MARK)),
            [true, true, false, true]
        );
        assert_eq!(
            fold(&row, 290.0, Mark::when_folding(MARK)),
            [true, false, false, true],
            "the ordered acts go before any act of no order"
        );
        assert_eq!(
            fold(&row, 190.0, Mark::when_folding(MARK)),
            [true, false, false, false],
            "then the acts of no order, from the end"
        );
    }

    #[test]
    fn every_act_of_one_order_folds_together() {
        let row = acts(&[(100.0, 3), (100.0, 0), (100.0, 3)]);

        assert_eq!(
            fold(&row, 290.0, Mark::when_folding(MARK)),
            [false, true, false],
            "one act of the order would have made room, and both folded"
        );
    }

    #[test]
    fn a_row_too_narrow_for_any_act_folds_them_all() {
        let row = acts(&[(100.0, 1), (100.0, 0)]);

        assert_eq!(fold(&row, 50.0, Mark::when_folding(MARK)), [false, false]);
    }

    #[test]
    fn an_act_measured_as_no_number_takes_no_room() {
        let row = acts(&[(100.0, 0), (f32::NAN, 0), (-40.0, 0)]);

        assert_eq!(
            fold(&row, 100.0, Mark::when_folding(MARK)),
            [true, true, true]
        );
    }
}
