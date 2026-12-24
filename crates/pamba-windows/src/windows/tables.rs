//! A table of rows she reads across, orders by a column's head and widens, which Windows reads as
//! one table: its rows are a list Windows builds only as it shows them, its heads above them.

use std::cell::{Cell as Counter, RefCell};
use std::rc::Rc;

use crate::logic::table::{Columns, Direction, Kind, Measure, Order, Width, Wording, ordered};
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Component, ComponentContext, FontWeight, Grid,
    GridLength, HorizontalAlignment, InputModifiers, ItemInvokedInfo, Key, KeyEventInfo, ListView,
    Menu, MenuExt as _, MenuItem, RoutedCallback, TextBlock, TextTrimming, Thickness, View,
    ViewContext, VirtualKey, VirtualSource,
};

use crate::windows::clipboard::{Copied, Kept};
use crate::windows::words::compared;
use crate::windows::xaml::table as peers;

/// The least width a column is made where the program names none, in effective pixels.
const LEAST: f64 = 48.0;

/// How far Ctrl+Left and Ctrl+Right narrow and widen a column, in effective pixels: the program's
/// step for a line she moves across.
const STEP: f64 = 16.0;

/// How far a list's row insets its content, as WinUI's own style for a list's item pads it
/// (`DefaultListViewItemStyle`'s `Padding`, 16 on the left and 12 on the right). The head row
/// stands inset the same, so each head stands over its column's cells.
const ROW_INSET: Thickness = Thickness::new(16.0, 0.0, 12.0, 0.0);

/// The room between two columns, so that a figure at one column's right never meets the words that
/// begin the next.
const BETWEEN: f64 = 16.0;

/// The size a head's words stand at, and how strongly: Windows' caption, read second to the cells.
const HEAD: f64 = 12.0;
const HEAD_STRENGTH: f64 = 0.72;

/// The acts of a head's menu, by their keys.
const ASCENDING: &str = "ascending";
const DESCENDING: &str = "descending";
const BACK: &str = "back";
const WIDER: &str = "wider";
const NARROWER: &str = "narrower";

/// A column of a table: the key that keeps her width and order of it from one drawing to the next,
/// its head, what its cells hold, and how wide it stands before she widens it.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    key: Rc<str>,
    head: Rc<str>,
    kind: Kind,
    width: Width,
    least: f64,
}

impl Column {
    /// A column of words keyed `key` and headed `head`, taking an equal share of the room.
    #[must_use]
    pub fn new(key: impl AsRef<str>, head: impl AsRef<str>) -> Self {
        Self {
            key: Rc::from(key.as_ref()),
            head: Rc::from(head.as_ref()),
            kind: Kind::Words,
            width: Width::Share(1),
            least: LEAST,
        }
    }

    /// The column holds figures, aligned on the right and ordered as figures.
    #[must_use]
    pub const fn figures(mut self) -> Self {
        self.kind = Kind::Figures;
        self
    }

    /// The column holds days or moments.
    #[must_use]
    pub const fn days(mut self) -> Self {
        self.kind = Kind::Days;
        self
    }

    /// How wide the column stands before she widens it.
    #[must_use]
    pub const fn width(mut self, width: Width) -> Self {
        self.width = width;
        self
    }

    /// The least width she can make the column, in effective pixels.
    #[must_use]
    pub const fn least(mut self, least: f64) -> Self {
        self.least = least;
        self
    }
}

/// A cell: the program's view, the words a screen reader says for it, and what it is ordered by. A
/// cell with no order stands last whichever way her order goes.
#[derive(Clone)]
pub struct Cell {
    view: View,
    words: Rc<str>,
    order: Option<Order>,
}

impl Cell {
    /// The cell drawn as `view`, said and copied as `words`.
    #[must_use]
    pub fn new(view: impl Into<View>, words: impl AsRef<str>) -> Self {
        Self {
            view: view.into(),
            words: Rc::from(words.as_ref()),
            order: None,
        }
    }

    /// What the cell is ordered by when she orders the rows by its column.
    #[must_use]
    pub fn order(mut self, order: Order) -> Self {
        self.order = Some(order);
        self
    }
}

/// A row: its key, its cells in the order of the columns, and what pressing it opens.
#[derive(Clone)]
pub struct Row {
    key: Key,
    cells: Vec<Cell>,
    opens: Option<Callback<()>>,
}

impl Row {
    /// The row `key`, holding `cells` in the order of the columns.
    #[must_use]
    pub fn new(key: impl Into<Key>, cells: impl IntoIterator<Item = Cell>) -> Self {
        Self {
            key: key.into(),
            cells: cells.into_iter().collect(),
            opens: None,
        }
    }

    /// A press on the row, or Enter with the keyboard on it, tells `opens`.
    #[must_use]
    pub fn opens(mut self, opens: Callback<()>) -> Self {
        self.opens = Some(opens);
        self
    }
}

/// A table's rows, which the program gives over its own data: the table asks a row whole only as
/// Windows shows it, and the orders of one column only when she orders the rows by it.
pub trait Rows {
    /// How many rows there are.
    fn count(&self) -> usize;
    /// The key of the row at `at`, in the program's order.
    fn key(&self, at: usize) -> Key;
    /// What the cell of the row at `at` in `column` is ordered by.
    fn order(&self, at: usize, column: usize) -> Option<Order>;
    /// The row at `at`, whole.
    fn row(&self, at: usize) -> Row;
}

impl Rows for Vec<Row> {
    fn count(&self) -> usize {
        self.len()
    }

    fn key(&self, at: usize) -> Key {
        self.get(at)
            .map_or_else(|| Key::from(at), |row| row.key.clone())
    }

    fn order(&self, at: usize, column: usize) -> Option<Order> {
        self.get(at)?.cells.get(column)?.order.clone()
    }

    fn row(&self, at: usize) -> Row {
        self.get(at)
            .cloned()
            .unwrap_or_else(|| Row::new(at, Vec::new()))
    }
}

/// A table of `columns` over `rows`, in the program's words given by its [`Wording`].
///
/// Put in another order, it goes to its first row. Rows that news moves leave those in sight where
/// they stand, and the row she chose stays chosen through both.
#[derive(Clone)]
pub struct Table {
    columns: Rc<[Column]>,
    rows: Rc<dyn Rows>,
    wording: Rc<Wording>,
    kept: Columns,
    changed: Option<Callback<Columns>>,
    name: Option<Rc<str>>,
    copied: Option<Kept>,
}

impl Table {
    /// A table of `columns` over `rows`, saying its orders in `wording`.
    #[must_use]
    pub fn new(
        columns: impl IntoIterator<Item = Column>,
        rows: impl Rows + 'static,
        wording: Wording,
    ) -> Self {
        Self {
            columns: columns.into_iter().collect(),
            rows: Rc::new(rows),
            wording: Rc::new(wording),
            kept: Columns::new(),
            changed: None,
            name: None,
            copied: None,
        }
    }

    /// The columns as she left them, which the program kept from [`Table::on_columns`].
    #[must_use]
    pub fn kept(mut self, kept: Columns) -> Self {
        self.kept = kept;
        self
    }

    /// Tells `changed` the columns each time she orders the rows or widens a column, for the
    /// program to keep and give back by [`Table::kept`].
    #[must_use]
    pub fn on_columns(mut self, changed: Callback<Columns>) -> Self {
        self.changed = Some(changed);
        self
    }

    /// What a screen reader calls the table.
    #[must_use]
    pub fn automation_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = Some(Rc::from(name.as_ref()));
        self
    }

    /// Ctrl+C or Ctrl+Insert with the keyboard anywhere in the table copies its heads and every
    /// row, in the order she sees them, as [`Copied::plain_rows`] puts them, unless a border of
    /// [`copies`](crate::windows::copies) in a cell is nearer. [`Rows`] is asked for its rows at that press.
    #[must_use]
    pub const fn copied_plain(mut self) -> Self {
        self.copied = Some(Kept::AsAny);
        self
    }

    /// As [`copied_plain`](Self::copied_plain), the rows kept out of clipboard history as
    /// [`Copied::protected_rows`] keeps them: a table that names or reaches people. No text in it
    /// can be selected.
    #[must_use]
    pub const fn copied_protected(mut self) -> Self {
        self.copied = Some(Kept::Here);
        self
    }

    /// The heads and every row in the order she sees them, each row cut or filled to the columns.
    fn rows_copied(&self, kept: Kept) -> Copied {
        let heads = self
            .columns
            .iter()
            .map(|column| (&*column.head, column.kind));
        let places = places(self, &self.columns);
        let rows = places.iter().map(|&at| {
            let mut cells = self.rows.row(at).cells.into_iter();
            let words = move || cells.next().map_or_else(|| Rc::from(""), |cell| cell.words);
            std::iter::repeat_with(words).take(self.columns.len())
        });
        Copied::rows(heads, rows, kept)
    }
}

impl PartialEq for Table {
    fn eq(&self, other: &Self) -> bool {
        self.columns == other.columns
            && Rc::ptr_eq(&self.rows, &other.rows)
            && self.wording == other.wording
            && self.kept == other.kept
            && self.changed == other.changed
            && self.name == other.name
            && self.copied == other.copied
    }
}

impl From<Table> for View {
    fn from(table: Table) -> Self {
        let Some(kept) = table.copied else {
            return Self::component::<Drawn>(table);
        };
        let given = table.clone();
        crate::windows::copies::made(Self::component::<Drawn>(table), kept, move || {
            given.rows_copied(kept)
        })
        .into()
    }
}

thread_local! {
    /// The tables drawn on this thread, for each its own tag.
    static TABLES: Counter<u64> = const { Counter::new(0) };
    /// A revision for each drawing's keys, so a list never reuses keys of an earlier order.
    static REVISIONS: Counter<u64> = const { Counter::new(0) };
}

/// Her order of a table's rows as its last drawing had it, and how often she has changed it since
/// the table was first drawn.
#[derive(Default)]
struct Ordered {
    order: Option<(Rc<str>, Direction)>,
    changes: u64,
}

impl Ordered {
    /// The table drawn anew as `kept` orders it: how often her order has changed. Rows that come to
    /// stand elsewhere by the same order are news, and count for nothing.
    fn drawn(&mut self, kept: &Columns) -> u64 {
        let order = kept.order();
        if order != self.order.as_ref().map(|(key, by)| (&**key, *by)) {
            self.order = order.map(|(key, by)| (Rc::from(key), by));
            self.changes = self.changes.wrapping_add(1);
        }
        self.changes
    }
}

/// A table drawn, named by its tag.
struct Drawn {
    tag: Rc<str>,
    ordered: RefCell<Ordered>,
}

impl Component for Drawn {
    type Input = Table;
    type Message = ();

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let table = TABLES.get();
        TABLES.set(table.wrapping_add(1));
        let mut ordered = Ordered::default();
        ordered.drawn(&input.kept);
        Self {
            tag: Rc::from(format!("pamba-windows-table-{table}")),
            ordered: RefCell::new(ordered),
        }
    }

    fn view(&self, table: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let revision = REVISIONS.get();
        REVISIONS.set(revision.wrapping_add(1));
        // Before the drawing is applied, while the row she chose is still the list's.
        let chosen = peers::chosen(&self.tag);
        let tag = Rc::clone(&self.tag);
        context.use_effect("pamba-windows: a table's choice", revision, move || {
            if let Some(row) = &chosen {
                peers::choose_again(&tag, row);
            }
            None
        });
        let changes = self.ordered.borrow_mut().drawn(&table.kept);
        let tag = Rc::clone(&self.tag);
        // Once the rows stand in their new order: she ordered them to see what comes first.
        context.use_effect("pamba-windows: a table ordered", changes, move || {
            peers::to_top(&tag);
            None
        });
        let count = table.rows.count();
        let columns = Rc::clone(&table.columns);
        peers::name_list_table(
            &self.tag,
            i32::try_from(count).unwrap_or(i32::MAX),
            i32::try_from(columns.len()).unwrap_or(i32::MAX),
        );
        let widths: Vec<GridLength> = columns
            .iter()
            .map(
                |column| match (table.kept.width(&column.key), column.width) {
                    (Some(width), _) | (None, Width::Fixed(width)) => {
                        GridLength::Pixel(width.max(column.least))
                    }
                    (None, Width::Share(share)) => GridLength::Star(f64::from(share.max(1))),
                },
            )
            .collect();
        let places: Rc<[usize]> = places(table, &columns);
        let (pressed_rows, pressed_places) = (Rc::clone(&table.rows), Rc::clone(&places));
        let pressed = move |row: ItemInvokedInfo| {
            let row = pressed_places.get(row.index).copied();
            if let Some(opens) = row.and_then(|at| pressed_rows.row(at).opens) {
                opens.call(());
            }
        };
        let (rows, keys) = (Rc::clone(&table.rows), Rc::clone(&places));
        let key = move |at: usize| rows.key(keys.get(at).copied().unwrap_or(at));
        let (rows, tag, row_widths) =
            (Rc::clone(&table.rows), Rc::clone(&self.tag), widths.clone());
        let row = move |at: usize| -> View {
            use windows_reactor::SettingExt as _;
            let row = rows.row(places.get(at).copied().unwrap_or(at));
            // Marked as the row its key says it is: Windows may give the element of one row
            // to another, as when the rows are put in another order, and a press that began on
            // the one is then never given to the other.
            let thing = crate::windows::xaml::things::Thing::of_row(&row.key);
            drawn_row(&tag, &columns, &row_widths, &row).setting(thing)
        };
        let mut list = ListView::new()
            .automation_id(&*self.tag)
            .virtual_source(VirtualSource::new(revision, count, key, row))
            .on_item_invoked(pressed)
            .grid_row(1);
        if let Some(name) = &table.name {
            list = list.automation_name(&**name);
        }
        // The heads stand above the rows, out of their scrolling, so she keeps them in sight as
        // she reads down a long table.
        Grid::new()
            .rows([GridLength::Auto, GridLength::Star(1.0)])
            .children(vec![heads(&self.tag, table, widths), list.into()])
            .into()
    }
}

/// The places of the rows in her order, or in the program's where she ordered none.
fn places(table: &Table, columns: &[Column]) -> Rc<[usize]> {
    let count = table.rows.count();
    let Some((key, direction)) = table.kept.order() else {
        return (0..count).collect();
    };
    let Some(column) = columns.iter().position(|column| &*column.key == key) else {
        return (0..count).collect();
    };
    let orders: Vec<Option<Order>> = (0..count).map(|at| table.rows.order(at, column)).collect();
    let cells: Vec<Option<&Order>> = orders.iter().map(Option::as_ref).collect();
    ordered(&cells, direction, compared).into()
}

/// The head row, one stop for Tab, whose heads hear Left and Right to the next head and Home and
/// End to the first and last: each head a press that orders the rows by its column, said with its
/// order; with the keyboard on it, Ctrl+Left and Ctrl+Right narrow and widen its column from the
/// width it is laid out at.
fn heads(tag: &str, table: &Table, widths: Vec<GridLength>) -> View {
    let measures: Rc<[Measure]> = table
        .columns
        .iter()
        .map(|column| Measure::new(&*column.key, column.width, column.least))
        .collect();
    let heads: Vec<View> = (0..)
        .zip(table.columns.iter())
        .map(|(at, column)| {
            let order = table
                .kept
                .order()
                .filter(|(key, _)| *key == &*column.key)
                .map(|(_, direction)| direction);
            let heard = table.wording.heard(&column.head, column.kind, order);
            let mut next = table.kept.clone();
            next.pressed(&column.key);
            // A head is read as the name of what stands beneath it, not as a control beside the rows:
            // it is drawn quietly, with no box, over its cells' own edge, and says its order by a mark.
            let side = match column.kind {
                Kind::Figures => HorizontalAlignment::Right,
                Kind::Words | Kind::Days => HorizontalAlignment::Left,
            };
            let said = match order {
                Some(Direction::Ascending) => format!("{} \u{2191}", column.head),
                Some(Direction::Descending) => format!("{} \u{2193}", column.head),
                None => column.head.to_string(),
            };
            let mut button = Button::new()
                .style(ButtonStyle::Subtle)
                .content(
                    TextBlock::new()
                        .text(said)
                        .font_size(HEAD)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .opacity(HEAD_STRENGTH)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                )
                .padding(Thickness::new(0.0, 4.0, 0.0, 4.0))
                .min_height(0.0)
                .horizontal_content_alignment(side)
                .automation_name(heard)
                .automation_id(peers::head_tag(tag, at))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .grid_column(at);
            let mut menu = None;
            if let Some(changed) = table.changed.clone() {
                let pressed = changed.clone();
                button = button.on_click(move || pressed.call(next.clone()));
                menu = Some(head_menu(tag, table, column, &measures, changed));
            }
            let (tag, kept, key, measures, changed) = (
                Rc::<str>::from(tag),
                table.kept.clone(),
                Rc::clone(&column.key),
                Rc::clone(&measures),
                table.changed.clone(),
            );
            let keyed = RoutedCallback::new(move |key_down: KeyEventInfo| {
                let last = i32::try_from(measures.len().saturating_sub(1)).unwrap_or(i32::MAX);
                let control = key_down.modifiers.contains(InputModifiers::CONTROL);
                let (to, by) = match key_down.key {
                    VirtualKey::LEFT if control => (None, -STEP),
                    VirtualKey::RIGHT if control => (None, STEP),
                    VirtualKey::LEFT => (Some(at.saturating_sub(1).max(0)), 0.0),
                    VirtualKey::RIGHT => (Some(at.saturating_add(1).min(last)), 0.0),
                    VirtualKey::HOME => (Some(0), 0.0),
                    VirtualKey::END => (Some(last), 0.0),
                    _ => return false,
                };
                if let Some(to) = to {
                    crate::windows::xaml::focus_tagged(&peers::head_tag(&tag, to));
                    return true;
                }
                let Some(changed) = changed.as_ref() else {
                    return false;
                };
                changed.call(widened(&tag, &measures, &kept, &key, by));
                true
            });
            let framed = Border::new()
                .content(button)
                .on_key_down(keyed)
                .grid_column(at);
            // A button's own menu opens at each press: the border's opens only as it is asked for.
            match menu {
                Some(menu) => framed.menu(menu),
                None => framed.into(),
            }
        })
        .collect();
    let row = peers::heads_tag(tag);
    // The row is made one stop once XAML has made it: the reactor's grid sets no keyboard modes.
    crate::windows::xaml::after_frame({
        let row = row.clone();
        move || peers::one_stop(&row)
    });
    Grid::new()
        .columns(widths)
        .column_spacing(BETWEEN)
        .margin(ROW_INSET)
        .automation_id(row)
        .children(heads)
        .into()
}

/// The menu of the head of `column` (Shift+F10, the menu key, the right button or a long press):
/// its column's two orders, the program's order, wider and narrower, in the program's words, each
/// handing `changed` the columns it makes.
fn head_menu(
    tag: &str,
    table: &Table,
    column: &Column,
    measures: &Rc<[Measure]>,
    changed: Callback<Columns>,
) -> Menu {
    let ways = table.wording.ways(column.kind);
    let acts = [
        MenuItem::item(ASCENDING, &*ways.ascending.act),
        MenuItem::item(DESCENDING, &*ways.descending.act),
        MenuItem::item(BACK, &*table.wording.back),
        MenuItem::separator("widths"),
        MenuItem::item(WIDER, &*table.wording.wider),
        MenuItem::item(NARROWER, &*table.wording.narrower),
    ];
    let (tag, kept, key, measures) = (
        Rc::<str>::from(tag),
        table.kept.clone(),
        Rc::clone(&column.key),
        Rc::clone(measures),
    );
    let picked = Callback::new(move |act: Key| {
        let next = match act.as_str() {
            Some(ASCENDING) => ordered_so(&kept, &key, Some(Direction::Ascending)),
            Some(DESCENDING) => ordered_so(&kept, &key, Some(Direction::Descending)),
            Some(BACK) => ordered_so(&kept, &key, None),
            Some(WIDER) => widened(&tag, &measures, &kept, &key, STEP),
            Some(NARROWER) => widened(&tag, &measures, &kept, &key, -STEP),
            _ => return,
        };
        changed.call(next);
    });
    Menu::new(acts, picked)
}

/// The columns `kept` with the rows ordered by the column `key` the way `direction` goes, or in
/// the program's order where it is `None`.
fn ordered_so(kept: &Columns, key: &str, direction: Option<Direction>) -> Columns {
    let mut next = kept.clone();
    next.set_order(key, direction);
    next
}

/// The columns `kept` with the column `key` made `by` effective pixels wider than each head of
/// the table tagged `tag` is laid out at now.
fn widened(tag: &str, measures: &[Measure], kept: &Columns, key: &str, by: f64) -> Columns {
    let laid: Vec<f64> = (0..measures.len())
        .map(|at| {
            i32::try_from(at)
                .ok()
                .and_then(|at| crate::windows::xaml::laid_width(&peers::head_tag(tag, at)))
                .unwrap_or(0.0)
        })
        .collect();
    let mut next = kept.clone();
    next.widened(measures, &laid, key, by);
    next
}

/// A row drawn: each cell's view in its column, named by its words; a figure aligned on the right.
fn drawn_row(tag: &str, columns: &[Column], widths: &[GridLength], row: &Row) -> View {
    let words: Vec<&str> = row.cells.iter().map(|cell| &*cell.words).collect();
    let name = words.join(", ");
    let cells: Vec<View> = (0..)
        .zip(row.cells.iter().zip(columns))
        .map(|(at, (cell, column))| {
            let alignment = match column.kind {
                Kind::Figures => HorizontalAlignment::Right,
                Kind::Words | Kind::Days => HorizontalAlignment::Left,
            };
            Border::new()
                .content(cell.view.clone())
                .automation_name(&*cell.words)
                .automation_id(peers::cell_tag(tag, at))
                .horizontal_alignment(alignment)
                .grid_column(at)
                .into()
        })
        .collect();
    Grid::new()
        .columns(widths.to_vec())
        .column_spacing(BETWEEN)
        .automation_name(name)
        .children(cells)
        .into()
}

#[cfg(test)]
mod tests {
    use crate::logic::table::{Figure, Heard, Way, Ways};

    use super::*;

    fn wording() -> Wording {
        let way = |act: &str| Way {
            act: act.into(),
            heard: Heard::new("{head}, ordered").unwrap(),
        };
        let ways = || Ways {
            ascending: way("Up"),
            descending: way("Down"),
        };
        Wording {
            words: ways(),
            figures: ways(),
            days: ways(),
            back: "Back".into(),
            wider: "Wider".into(),
            narrower: "Narrower".into(),
        }
    }

    fn cell(words: &str) -> Cell {
        Cell::new(TextBlock::new().text("drawn"), words)
    }

    #[test]
    fn a_table_goes_to_its_top_as_she_orders_it_and_stays_as_news_moves_its_rows() {
        let mut kept = Columns::new();
        let mut ordered = Ordered::default();
        let mut goes = |kept: &Columns| {
            let before = ordered.changes;
            ordered.drawn(kept) != before
        };
        assert!(!goes(&kept), "first drawn");
        kept.pressed("owed");
        assert!(goes(&kept), "smallest first");
        assert!(!goes(&kept), "drawn again over other rows");
        kept.widened(
            &[Measure::new("owed", Width::Share(1), 48.0)],
            &[100.0],
            "owed",
            16.0,
        );
        assert!(!goes(&kept), "a column made wider");
        kept.pressed("owed");
        assert!(goes(&kept), "largest first");
        kept.pressed("client");
        assert!(goes(&kept), "by another column");
        kept.set_order("client", None);
        assert!(goes(&kept), "back in the program's order");
    }

    #[test]
    fn a_table_is_copied_in_the_order_she_sees_each_row_cut_or_filled_to_its_columns() {
        let owed = |words, units| cell(words).order(Order::Figure(Figure::new(units, 0).unwrap()));
        let rows = vec![
            Row::new(
                "amina",
                [cell("Amina"), owed("9", 9), cell("past the last")],
            ),
            Row::new("said", [cell("Said")]),
            Row::new("joseph", [cell("Joseph"), owed("4", 4)]),
        ];
        let mut kept = Columns::new();
        kept.set_order("owed", Some(Direction::Ascending));
        let table = Table::new(
            [
                Column::new("client", "Client"),
                Column::new("owed", "Owed").figures(),
            ],
            rows,
            wording(),
        )
        .kept(kept);
        assert_eq!(
            table.rows_copied(Kept::Here),
            Copied::protected_rows(
                [("Client", Kind::Words), ("Owed", Kind::Figures)],
                [["Joseph", "4"], ["Amina", "9"], ["Said", ""]],
            ),
        );
    }
}
