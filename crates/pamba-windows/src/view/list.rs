//! Rows, as many as there are: only those in sight are built.

use std::ops::Range;
use std::rc::Rc;

use super::{Attrs, SendsOf, View, element};

/// Which rows of a list stand chosen: a set of places in the list, the first being 0.
///
/// ```
/// use pamba_windows::view::Selection;
///
/// let chosen: Selection = [4, 2, 3, 9].into_iter().collect();
/// assert_eq!(chosen.ranges(), [2..5, 9..10]);
/// assert_eq!(chosen.len(), 4);
/// assert!(chosen.contains(3) && !chosen.contains(5));
/// assert_eq!(chosen.first(), Some(2));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Selection(Vec<Range<usize>>);

impl Selection {
    /// No row.
    #[must_use]
    pub const fn none() -> Self {
        Self(Vec::new())
    }

    /// The row at `at` alone.
    #[must_use]
    #[allow(
        clippy::single_range_in_vec_init,
        reason = "a selection is runs of rows, and one row is a run of one"
    )]
    pub fn one(at: usize) -> Self {
        Self(vec![at..at.saturating_add(1)])
    }

    /// Every row of `ranges`. Ranges that meet or overlap are one, and an empty one is none.
    #[must_use]
    pub fn from_ranges(ranges: impl IntoIterator<Item = Range<usize>>) -> Self {
        let mut given: Vec<Range<usize>> = ranges
            .into_iter()
            .filter(|range| range.start < range.end)
            .collect();
        given.sort_by_key(|range| range.start);
        let mut merged: Vec<Range<usize>> = Vec::with_capacity(given.len());
        for range in given {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => merged.push(range),
            }
        }
        Self(merged)
    }

    /// The chosen rows as runs of neighbours, in order, none meeting the next.
    #[must_use]
    pub fn ranges(&self) -> &[Range<usize>] {
        &self.0
    }

    /// Whether the row at `at` is chosen.
    #[must_use]
    pub fn contains(&self, at: usize) -> bool {
        self.0.iter().any(|range| range.contains(&at))
    }

    /// How many rows are chosen.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.iter().map(ExactSizeIterator::len).sum()
    }

    /// Whether no row is chosen.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The first chosen row.
    #[must_use]
    pub fn first(&self) -> Option<usize> {
        self.0.first().map(|range| range.start)
    }

    /// Each chosen row, in order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().flat_map(Clone::clone)
    }

    /// The chosen rows that a list of `len` rows has.
    #[must_use]
    pub fn within(&self, len: usize) -> Self {
        Self::from_ranges(
            self.0
                .iter()
                .map(|range| range.start.min(len)..range.end.min(len)),
        )
    }
}

impl FromIterator<usize> for Selection {
    fn from_iter<I: IntoIterator<Item = usize>>(rows: I) -> Self {
        Self::from_ranges(rows.into_iter().map(|at| at..at.saturating_add(1)))
    }
}

/// What a [`List`] holds.
pub(crate) struct ListSpec<M> {
    pub(crate) len: usize,
    pub(crate) row: Rc<dyn Fn(usize) -> View<M>>,
    pub(crate) press: Option<SendsOf<usize, M>>,
    /// Which rows stand chosen, where she chooses rows at all.
    pub(crate) selection: Option<Selection>,
    pub(crate) select: Option<SendsOf<Selection, M>>,
    pub(crate) open: Option<SendsOf<usize, M>>,
    pub(crate) copy: Option<Rc<dyn Fn(usize) -> String>>,
}

element! {
    /// Rows, as many as there are, as [`list`] gives them.
    List<M>(ListSpec<M>) => List
}

/// A list of `len` rows, of which only those in sight are built: `row` is asked for the row at
/// a place when Windows comes to show it, as she scrolls, so a list of a hundred thousand rows
/// costs what the rows on the screen cost. She moves through it by wheel, finger, its bar, the
/// arrows, Page Up and Page Down, Home and End, and by typing the first letters of a row.
///
/// `row` is called after the drawing that gave it, so it owns or shares what it reads: a program
/// keeps its rows where a clone is cheap, as in an `Rc<[Row]>`, and gives the list a clone.
///
/// ```
/// use std::rc::Rc;
///
/// use pamba_windows::view::{Selection, View, list, text};
///
/// #[derive(Clone)]
/// enum Message {
///     Chose(Selection),
///     Open(usize),
/// }
///
/// fn clients(names: &Rc<[String]>, chosen: &Selection) -> View<Message> {
///     let (shown, copied) = (Rc::clone(names), Rc::clone(names));
///     list(names.len(), move |at| text(shown[at].as_str()).into())
///         .selected(chosen)
///         .on_select(Message::Chose)
///         .on_open(Message::Open)
///         .copies(move |at| copied[at].clone())
///         .into()
/// }
/// # let _ = clients(&Rc::from(vec![String::from("Asha")]), &Selection::none());
/// ```
///
/// **A list she presses** has [`on_press`](List::on_press): each row is one press, as in a list
/// of places to go. **A list she chooses from** has [`selected`](List::selected) and
/// [`on_select`](List::on_select): a press chooses a row, Ctrl with a press adds one, Shift with
/// a press or an arrow chooses through to it, Ctrl+A chooses all, and Enter or a double press
/// opens the first chosen row through [`on_open`](List::on_open). The program keeps which rows
/// are chosen and gives them back; where it sorts or narrows its rows, it says which places its
/// chosen things now stand at.
///
/// A row whose place is the same from one drawing to the next is the same row: a list that is
/// sorted or narrowed shows new rows at the old places.
///
/// **Rows that come and go by themselves say which thing each is**, by a
/// [`key`](super::Element::key) on the row's view: calls that are answered elsewhere, orders
/// that another hand sends on. Her finger comes down on a row, the row is answered and
/// leaves, and the row beneath slides up under the finger before it lifts. With keys the
/// window knows that the thing she pressed is gone, and nothing is pressed; without them the
/// press is the next row's.
///
/// ```
/// use std::rc::Rc;
///
/// use pamba_windows::view::{Element as _, View, list, text};
///
/// // Each call is told apart by its number, wherever in the list it stands.
/// fn waiting(calls: &Rc<[u32]>) -> View<usize> {
///     let shown = Rc::clone(calls);
///     list(calls.len(), move |at| {
///         text(format!("Call {}", shown[at])).key(u64::from(shown[at])).into()
///     })
///     .on_press(|at| at)
///     .into()
/// }
/// # let _ = waiting(&Rc::from(vec![41, 42]));
/// ```
///
/// A view inside a row takes no [id](super::Element::id): the keyboard is asked to the list.
pub fn list<M>(len: usize, row: impl Fn(usize) -> View<M> + 'static) -> List<M> {
    List {
        attrs: Attrs::default(),
        spec: ListSpec {
            len,
            row: Rc::new(row),
            press: None,
            selection: None,
            select: None,
            open: None,
            copy: None,
        },
    }
}

impl<M> List<M> {
    /// Each row is one press: what the program is sent when she presses the row at a place, or
    /// presses Enter or Space with the keyboard on it.
    pub fn on_press(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.spec.press = Some(Rc::new(message));
        self
    }

    /// She chooses rows, and `chosen` are those that stand chosen.
    pub fn selected(mut self, chosen: &Selection) -> Self {
        self.spec.selection = Some(chosen.within(self.spec.len));
        self
    }

    /// What the program is sent when she changes which rows are chosen: what `message` makes of
    /// all that are then chosen.
    pub fn on_select(mut self, message: impl Fn(Selection) -> M + 'static) -> Self {
        self.spec.selection.get_or_insert_with(Selection::none);
        self.spec.select = Some(Rc::new(message));
        self
    }

    /// What the program is sent when she opens a chosen row, by Enter or a double press: what
    /// `message` makes of the first chosen row's place.
    pub fn on_open(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.spec.open = Some(Rc::new(message));
        self
    }

    /// Ctrl+C with the keyboard in the list copies the chosen rows as text, a line each: `line`
    /// gives the line of the row at a place, its parts set apart by tabs where it has several,
    /// which a spreadsheet takes as cells.
    pub fn copies(mut self, line: impl Fn(usize) -> String + 'static) -> Self {
        self.spec.copy = Some(Rc::new(line));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Selection;

    #[test]
    fn ranges_that_meet_or_overlap_are_one_and_an_empty_one_is_none() {
        let chosen = Selection::from_ranges([5..8, 0..2, 2..3, 7..9, 4..4]);
        assert_eq!(chosen.ranges(), [0..3, 5..9]);
        assert_eq!(chosen.len(), 7);
        assert_eq!(chosen.iter().collect::<Vec<_>>(), [0, 1, 2, 5, 6, 7, 8]);
    }

    #[test]
    fn a_selection_is_cut_to_the_rows_a_list_has() {
        let chosen = Selection::from_ranges([1..3, 8..12]);
        assert_eq!(chosen.within(10).ranges(), [1..3, 8..10]);
        assert_eq!(chosen.within(2), Selection::one(1));
        assert!(chosen.within(0).is_empty());
    }
}
