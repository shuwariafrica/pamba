//! What a table of rows keeps for her that names no platform: the order of its rows by a column she
//! chose, the widths of its columns as she left them, and the text a copy of its rows writes.
//!
//! A platform's layer draws the table and compares words as its platform compares them in her
//! language; everything here is arithmetic over what the program gave.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

/// The highest scale a [`Figure`] takes: ten to its power still fits an `i128`.
const MOST_SCALE: u8 = 38;

/// What a cell is ordered by. A column is meant to hold one kind; cells of different kinds order
/// by kind, figures before days before words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Words, compared as her platform compares them in her language.
    Words(Box<str>),
    /// A figure, compared exactly.
    Figure(Figure),
    /// A moment, as a count the program keeps in one unit for the whole column.
    Moment(i64),
}

impl Order {
    /// The kind's place among kinds, for cells of different kinds in one column.
    const fn rank(&self) -> u8 {
        match self {
            Self::Figure(_) => 0,
            Self::Moment(_) => 1,
            Self::Words(_) => 2,
        }
    }
}

/// A figure as `units` of ten to the power of minus `scale`, so 12.50 is `1250` at scale 2.
/// Figures of different scales compare exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figure {
    units: i128,
    scale: u8,
}

impl Figure {
    /// `units` of ten to the power of minus `scale`.
    ///
    /// # Errors
    ///
    /// [`Unfigured`] where `scale` is above 38, beyond which ten to its power does not fit.
    pub const fn new(units: i128, scale: u8) -> Result<Self, Unfigured> {
        if scale > MOST_SCALE {
            return Err(Unfigured { scale });
        }
        Ok(Self { units, scale })
    }

    /// Compares two figures exactly, whatever their scales: their whole parts first, then their
    /// fractions brought to the larger scale, neither of which overflows.
    fn compare(self, other: Self) -> Ordering {
        let (whole, part) = self.split();
        let (other_whole, other_part) = other.split();
        whole.cmp(&other_whole).then_with(|| {
            let top = self.scale.max(other.scale);
            (part * ten(top - self.scale)).cmp(&(other_part * ten(top - other.scale)))
        })
    }

    /// The figure as near as a length on screen needs it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a figure becomes a length on screen, which f64 holds far past a pixel"
    )]
    pub(crate) fn approximate(self) -> f64 {
        self.units as f64 / 10_f64.powi(i32::from(self.scale))
    }

    /// The whole part and the fraction's units, each carrying the figure's sign.
    const fn split(self) -> (i128, i128) {
        let unit = ten(self.scale);
        (self.units / unit, self.units % unit)
    }
}

/// Ten to the power of `scale`, for a scale no higher than 38.
const fn ten(scale: u8) -> i128 {
    10_i128.pow(scale as u32)
}

/// A figure whose scale is above 38.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unfigured {
    scale: u8,
}

impl fmt::Display for Unfigured {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a figure's scale is at most 38, not {}",
            self.scale
        )
    }
}

impl Error for Unfigured {}

/// What a column's cells hold, which chooses the words of its acts and of its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Words, ordered as her language orders them.
    Words,
    /// Figures, drawn aligned on the right.
    Figures,
    /// Days or moments.
    Days,
}

/// How a screen reader says a head in one order: the program's words, with `{head}` standing where
/// the column's head goes, as in `"{head}, smallest first"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    before: Box<str>,
    after: Box<str>,
}

/// Where a heard form's column head goes.
const HEAD: &str = "{head}";

impl Heard {
    /// The form `form`, which names `{head}` once.
    ///
    /// # Errors
    ///
    /// [`Headless`] where `form` names `{head}` other than once: the head would go unsaid, or be
    /// said as `{head}`.
    pub fn new(form: &str) -> Result<Self, Headless> {
        match form.split_once(HEAD) {
            Some((before, after)) if !after.contains(HEAD) => Ok(Self {
                before: before.into(),
                after: after.into(),
            }),
            _ => Err(Headless {
                heads: form.matches(HEAD).count(),
            }),
        }
    }

    /// The form said of the column headed `head`.
    #[must_use]
    pub fn said(&self, head: &str) -> String {
        [&*self.before, head, &*self.after].concat()
    }
}

/// A heard form that does not name `{head}` once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Headless {
    heads: usize,
}

impl Headless {
    /// How many times the form named `{head}`.
    #[must_use]
    pub const fn heads(self) -> usize {
        self.heads
    }
}

impl fmt::Display for Headless {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a heard form names {{head}} once, not {} times",
            self.heads
        )
    }
}

impl Error for Headless {}

/// One order of a kind of column: the act of its head's menu that orders so, and how a screen
/// reader says the head while the rows stand so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// The act, as `"Smallest first"`.
    pub act: Box<str>,
    /// The head heard, as `"{head}, smallest first"`.
    pub heard: Heard,
}

/// Both orders of a kind of column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ways {
    /// Smallest, earliest or first in her language's order first.
    pub ascending: Way,
    /// Largest, latest or last first.
    pub descending: Way,
}

impl Ways {
    /// The order `direction`.
    #[must_use]
    pub const fn way(&self, direction: Direction) -> &Way {
        match direction {
            Direction::Ascending => &self.ascending,
            Direction::Descending => &self.descending,
        }
    }
}

/// Every word a table says beyond its heads and cells, the program's, given once to the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wording {
    /// The orders of a column of words.
    pub words: Ways,
    /// The orders of a column of figures.
    pub figures: Ways,
    /// The orders of a column of days.
    pub days: Ways,
    /// The act that puts the rows back in the program's order.
    pub back: Box<str>,
    /// The act that widens a column.
    pub wider: Box<str>,
    /// The act that narrows a column.
    pub narrower: Box<str>,
}

impl Wording {
    /// The orders of a column of `kind`.
    #[must_use]
    pub const fn ways(&self, kind: Kind) -> &Ways {
        match kind {
            Kind::Words => &self.words,
            Kind::Figures => &self.figures,
            Kind::Days => &self.days,
        }
    }

    /// A head as a screen reader says it: its words alone while the rows stand in the program's
    /// order or in another column's, else in the heard form of its order.
    #[must_use]
    pub fn heard(&self, head: &str, kind: Kind, order: Option<Direction>) -> String {
        order.map_or_else(
            || head.to_owned(),
            |direction| self.ways(kind).way(direction).heard.said(head),
        )
    }
}

/// Which way a column orders the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Smallest, earliest or first in her language's order first.
    Ascending,
    /// Largest, latest or last first.
    Descending,
}

/// The places of the rows in the order the column's cells give, `cells` holding each row's order
/// in the program's order. Equal cells keep the program's order in either direction, and a cell
/// with no order stands last in either: a figure withheld from her is not the least of them.
#[must_use]
pub fn ordered(
    cells: &[Option<&Order>],
    direction: Direction,
    words: impl Fn(&str, &str) -> Ordering,
) -> Vec<usize> {
    let mut places: Vec<usize> = (0..cells.len()).collect();
    places.sort_by(|&one, &other| {
        match (
            cells.get(one).copied().flatten(),
            cells.get(other).copied().flatten(),
        ) {
            (Some(one), Some(other)) => {
                let by = compare(one, other, &words);
                match direction {
                    Direction::Ascending => by,
                    Direction::Descending => by.reverse(),
                }
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    });
    places
}

fn compare(one: &Order, other: &Order, words: &impl Fn(&str, &str) -> Ordering) -> Ordering {
    match (one, other) {
        (Order::Words(one), Order::Words(other)) => words(one, other),
        (Order::Figure(one), Order::Figure(other)) => one.compare(*other),
        (Order::Moment(one), Order::Moment(other)) => one.cmp(other),
        _ => one.rank().cmp(&other.rank()),
    }
}

/// How wide a column stands before she widens it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Width {
    /// This many effective pixels.
    Fixed(f64),
    /// This share of the room the other columns leave, among the columns that share it.
    Share(u32),
}

/// A column as the layout of widths reads it: its key, how wide it stands, and the least it may
/// be made.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    key: Box<str>,
    width: Width,
    least: f64,
}

impl Measure {
    /// The column `key`, standing `width` wide and never narrower than `least`.
    #[must_use]
    pub fn new(key: impl Into<Box<str>>, width: Width, least: f64) -> Self {
        Self {
            key: key.into(),
            width,
            least: sized(least),
        }
    }
}

/// The columns as she left them: the width she gave each, by its key, and the column she ordered
/// the rows by. A program keeps it and gives it back, so a table opens as she left it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Columns {
    widths: Vec<(Box<str>, f64)>,
    order: Option<(Box<str>, Direction)>,
}

impl Columns {
    /// Columns she has not touched: each as wide as the program draws it, the rows in its order.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The column she ordered the rows by and which way, or none where they stand in the program's
    /// order.
    #[must_use]
    pub fn order(&self) -> Option<(&str, Direction)> {
        self.order
            .as_ref()
            .map(|(key, direction)| (&**key, *direction))
    }

    /// The width she gave the column `key`, where she gave it one that a platform can draw.
    #[must_use]
    pub fn width(&self, key: &str) -> Option<f64> {
        self.widths
            .iter()
            .find(|(kept, _)| &**kept == key)
            .map(|&(_, width)| width)
            .filter(|width| width.is_finite() && *width > 0.0)
    }

    /// Her press on the head of the column `key`: ascending where the rows stood in another order,
    /// then descending, then the program's order again.
    pub fn pressed(&mut self, key: &str) {
        self.order = match self.order.take() {
            Some((by, Direction::Ascending)) if &*by == key => Some((by, Direction::Descending)),
            Some((by, Direction::Descending)) if &*by == key => None,
            _ => Some((key.into(), Direction::Ascending)),
        };
    }

    /// Her pick from a head's menu: the rows ordered by the column `key` the way `direction`
    /// goes, or in the program's order where it is `None`.
    pub fn set_order(&mut self, key: &str, direction: Option<Direction>) {
        self.order = direction.map(|direction| (key.into(), direction));
    }

    /// The column `key` made `by` effective pixels wider (narrower where `by` is below nought)
    /// from the width it stands at in `laid`, never narrower than its least.
    pub fn widened(&mut self, columns: &[Measure], laid: &[f64], key: &str, by: f64) {
        let Some((at, column)) = columns
            .iter()
            .enumerate()
            .find(|(_, column)| &*column.key == key)
        else {
            return;
        };
        let Some(&from) = laid.get(at) else {
            return;
        };
        let width = (from + if by.is_finite() { by } else { 0.0 }).max(column.least);
        match self.widths.iter_mut().find(|(kept, _)| &**kept == key) {
            Some(kept) => kept.1 = width,
            None => self.widths.push((key.into(), width)),
        }
    }
}

/// How wide each of `columns` stands in `room` effective pixels, in their order: the width she
/// gave it, else its fixed width, else its share of what the others leave; never below its least.
/// Columns wider together than the room are drawn so, and the table scrolls sideways.
#[must_use]
pub fn laid(columns: &[Measure], left: &Columns, room: f64) -> Vec<f64> {
    let set: Vec<Option<f64>> = columns
        .iter()
        .map(|column| match (left.width(&column.key), column.width) {
            (Some(width), _) => Some(width.max(column.least)),
            (None, Width::Fixed(width)) => Some(sized(width).max(column.least)),
            (None, Width::Share(_)) => None,
        })
        .collect();
    let taken: f64 = set.iter().flatten().sum();
    let shares: u32 = columns
        .iter()
        .zip(&set)
        .filter_map(|(column, set)| match (set, column.width) {
            (None, Width::Share(share)) => Some(share),
            _ => None,
        })
        .fold(0, u32::saturating_add);
    let rest = (sized(room) - taken).max(0.0);
    columns
        .iter()
        .zip(set)
        .map(|(column, set)| {
            set.unwrap_or_else(|| match column.width {
                Width::Share(share) if shares > 0 => {
                    (rest * f64::from(share) / f64::from(shares)).max(column.least)
                }
                _ => column.least,
            })
        })
        .collect()
}

/// A length a platform can draw: nought for one that is no number or below nought.
fn sized(length: f64) -> f64 {
    if length.is_finite() && length > 0.0 {
        length
    } else {
        0.0
    }
}

/// The text a copy of `rows` writes, the heads as its first line: each cell's words between tabs
/// and each row on a line of its own, so a spreadsheet takes each cell into a cell of its own. A
/// tab or a line break within a cell's words is written as a space.
#[must_use]
pub fn tab_separated<'a>(
    heads: &[&str],
    rows: impl IntoIterator<Item = impl IntoIterator<Item = &'a str>>,
) -> String {
    let mut text = String::new();
    line(&mut text, heads.iter().copied());
    for row in rows {
        line(&mut text, row);
    }
    text
}

fn line<'a>(text: &mut String, cells: impl IntoIterator<Item = &'a str>) {
    for (at, cell) in cells.into_iter().enumerate() {
        if at > 0 {
            text.push('\t');
        }
        text.extend(cell.chars().map(|character| match character {
            '\t' | '\r' | '\n' => ' ',
            other => other,
        }));
    }
    text.push_str("\r\n");
}

/// The table a copy of `rows` writes for a message or a document, the heads first, each cell's
/// words as they are, and the cells of a column whose `figures` is set aligned to the right.
#[must_use]
pub fn html<'a>(
    heads: &[&str],
    figures: &[bool],
    rows: impl IntoIterator<Item = impl IntoIterator<Item = &'a str>>,
) -> String {
    let mut html = String::from("<table><thead><tr>");
    cells(&mut html, "th", figures, heads.iter().copied());
    html.push_str("</tr></thead><tbody>");
    for row in rows {
        html.push_str("<tr>");
        cells(&mut html, "td", figures, row);
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table>");
    html
}

fn cells<'a>(
    html: &mut String,
    tag: &str,
    figures: &[bool],
    cells: impl IntoIterator<Item = &'a str>,
) {
    for (at, cell) in cells.into_iter().enumerate() {
        let right = figures.get(at).copied().unwrap_or(false);
        let _ = write!(
            html,
            "<{tag}{}>",
            if right {
                " style=\"text-align:right\""
            } else {
                ""
            }
        );
        for character in cell.chars() {
            match character {
                '&' => html.push_str("&amp;"),
                '<' => html.push_str("&lt;"),
                '>' => html.push_str("&gt;"),
                '"' => html.push_str("&quot;"),
                other => html.push(other),
            }
        }
        let _ = write!(html, "</{tag}>");
    }
}

#[cfg(test)]
mod tests;
