//! Rows she reads across, under heads: a table.

use std::rc::Rc;

use super::list::{ListSpec, Selection};
use super::{Attrs, Sends, SendsOf, Track, View, element, row};

/// Which way a column's rows stand ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sorted {
    /// The least, the earliest or the first of the alphabet at the top.
    Up,
    /// The greatest, the latest or the last of the alphabet at the top.
    Down,
}

/// One column of a [`table`]: its head, how wide it stands, and what a press of its head sends.
#[must_use = "a column is drawn only where a table is given it"]
pub struct Column<M> {
    pub(crate) head: Box<str>,
    pub(crate) name: Option<Box<str>>,
    pub(crate) track: Track,
    pub(crate) figures: bool,
    pub(crate) sorted: Option<Sorted>,
    pub(crate) press: Option<Sends<M>>,
}

impl<M> Column<M> {
    /// A column headed `head`, which takes an equal share of the room the others leave until
    /// [`width`](Column::width) or [`fill`](Column::fill) says otherwise.
    pub fn new(head: impl AsRef<str>) -> Self {
        Self {
            head: head.as_ref().into(),
            name: None,
            track: Track::Fill(1.0),
            figures: false,
            sorted: None,
            press: None,
        }
    }

    /// The column is this many effective pixels wide.
    pub fn width(mut self, width: f64) -> Self {
        self.track = Track::Fixed(width);
        self
    }

    /// The column takes this share of the room the columns of a stated width leave.
    pub fn fill(mut self, share: f64) -> Self {
        self.track = Track::Fill(share);
        self
    }

    /// The column holds figures: its head and its cells stand at its end, so that figures of
    /// one length stand digit under digit.
    pub fn figures(mut self) -> Self {
        self.figures = true;
        self
    }

    /// The rows stand ordered by this column, this way: its head carries the mark of it. The
    /// program orders the rows; the table draws them as given.
    pub fn sorted(mut self, sorted: Option<Sorted>) -> Self {
        self.sorted = sorted;
        self
    }

    /// What the program is sent when she presses the head, as to order the rows by it.
    pub fn on_press(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.press = Some(Rc::new(move || message.clone()));
        self
    }

    /// What a screen reader calls the head, where that is more than its words: "Owed, greatest
    /// first".
    pub fn name(mut self, name: impl AsRef<str>) -> Self {
        self.name = Some(name.as_ref().into());
        self
    }
}

/// What a [`Table`] holds.
pub(crate) struct TableSpec<M> {
    pub(crate) columns: Vec<Column<M>>,
    /// The cells of the row at a place, in the order of the columns.
    pub(crate) cells: Rc<dyn Fn(usize) -> Vec<View<M>>>,
    /// The rows as a list holds them: how many, which are chosen, and what she does with them.
    pub(crate) list: ListSpec<M>,
}

element! {
    /// Rows she reads across under heads, as [`table`] gives them.
    Table<M>(TableSpec<M>) => Table
}

/// A table of `len` rows under the heads of `columns`: `cells` gives the cells of the row at a
/// place, one for each column and in their order, and is asked only for the rows in sight, so a
/// table of a hundred thousand rows costs what the screen holds.
///
/// Windows reads it as a table: a screen reader says how many rows and columns it has, and each
/// column's head as she moves across a row. A head with [`on_press`](Column::on_press) is a
/// press, by which a program orders its rows; the program keeps the order and says which column
/// shows it with [`sorted`](Column::sorted).
///
/// ```
/// use std::rc::Rc;
///
/// use pamba_windows::view::{Column, Selection, Sorted, View, table, text};
///
/// #[derive(Clone)]
/// enum Message {
///     ByName,
///     ByOwed,
///     Chose(Selection),
///     Open(usize),
/// }
///
/// struct Client {
///     name: String,
///     owed: u32,
/// }
///
/// fn clients(all: &Rc<[Client]>, chosen: &Selection, by_owed: bool) -> View<Message> {
///     let shown = Rc::clone(all);
///     table(
///         [
///             Column::new("Name")
///                 .on_press(Message::ByName)
///                 .sorted((!by_owed).then_some(Sorted::Up)),
///             Column::new("Owed")
///                 .figures()
///                 .width(96.0)
///                 .on_press(Message::ByOwed)
///                 .sorted(by_owed.then_some(Sorted::Down)),
///         ],
///         all.len(),
///         move |at| {
///             let client = &shown[at];
///             vec![text(&client.name).into(), text(client.owed.to_string()).into()]
///         },
///     )
///     .selected(chosen)
///     .on_select(Message::Chose)
///     .on_open(Message::Open)
///     .into()
/// }
/// # let _ = clients(&Rc::from(Vec::new()), &Selection::none(), false);
/// ```
///
/// She moves through it and chooses rows as in a [`list`](super::list): what
/// [`selected`](Table::selected), [`on_select`](Table::on_select), [`on_open`](Table::on_open),
/// [`on_press`](Table::on_press) and [`copies`](Table::copies) say is the same.
pub fn table<M: 'static>(
    columns: impl IntoIterator<Item = Column<M>>,
    len: usize,
    cells: impl Fn(usize) -> Vec<View<M>> + 'static,
) -> Table<M> {
    let cells: Rc<dyn Fn(usize) -> Vec<View<M>>> = Rc::new(cells);
    let read = Rc::clone(&cells);
    Table {
        attrs: Attrs::default(),
        spec: TableSpec {
            columns: columns.into_iter().collect(),
            cells,
            list: ListSpec {
                len,
                // A row as it is read where nothing draws it: its cells beside one another.
                row: Rc::new(move |at| row(read(at)).into()),
                press: None,
                selection: None,
                select: None,
                open: None,
                copy: None,
            },
        },
    }
}

impl<M> Table<M> {
    /// Each row is one press: what the program is sent when she presses the row at a place, or
    /// presses Enter or Space with the keyboard on it.
    pub fn on_press(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.spec.list.press = Some(Rc::new(message));
        self
    }

    /// She chooses rows, and `chosen` are those that stand chosen.
    pub fn selected(mut self, chosen: &Selection) -> Self {
        self.spec.list.selection = Some(chosen.within(self.spec.list.len));
        self
    }

    /// What the program is sent when she changes which rows are chosen: what `message` makes of
    /// all that are then chosen.
    pub fn on_select(mut self, message: impl Fn(Selection) -> M + 'static) -> Self {
        self.spec.list.selection.get_or_insert_with(Selection::none);
        let message: SendsOf<Selection, M> = Rc::new(message);
        self.spec.list.select = Some(message);
        self
    }

    /// What the program is sent when she opens a chosen row, by Enter or a double press: what
    /// `message` makes of the first chosen row's place.
    pub fn on_open(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.spec.list.open = Some(Rc::new(message));
        self
    }

    /// Ctrl+C with the keyboard in the table copies the chosen rows as text, a line each: `line`
    /// gives the line of the row at a place, its cells set apart by tabs, which a spreadsheet
    /// takes as cells.
    pub fn copies(mut self, line: impl Fn(usize) -> String + 'static) -> Self {
        self.spec.list.copy = Some(Rc::new(line));
        self
    }
}
