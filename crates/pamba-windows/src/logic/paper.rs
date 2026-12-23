//! What a print puts on paper: how many copies, of which pages, which way round.

use std::fmt;
use std::num::NonZeroU32;

use std::error::Error;

/// A print of a document: the printer it goes to, and what it puts on paper.
///
/// Made from a [`Printer`] alone, it puts one copy of every page on paper, portrait. What else a
/// print takes - the paper's size and tray, its quality, both sides or one - is the printer's own:
/// she sets it in Windows' settings for the printer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Print {
    pub(crate) to: Printer,
    pub(crate) copies: Copies,
    pub(crate) pages: Vec<Pages>,
    pub(crate) orientation: PageOrientation,
}

impl Print {
    /// A print on `to`: one copy of every page, portrait.
    #[must_use]
    pub const fn to(to: Printer) -> Self {
        Self {
            to,
            copies: Copies::ONE,
            pages: Vec::new(),
            orientation: PageOrientation::Portrait,
        }
    }

    /// Puts `copies` copies on paper.
    #[must_use]
    pub const fn copies(mut self, copies: Copies) -> Self {
        self.copies = copies;
        self
    }

    /// Puts only these pages on paper; with none given, every page. They go in the document's
    /// order and each once, whatever the order the runs are given in and however they overlap.
    #[must_use]
    pub fn pages(mut self, pages: impl IntoIterator<Item = Pages>) -> Self {
        self.pages = pages.into_iter().collect();
        self
    }

    /// Lays each page on the paper `orientation`.
    #[must_use]
    pub const fn orientation(mut self, orientation: PageOrientation) -> Self {
        self.orientation = orientation;
        self
    }
}

impl From<Printer> for Print {
    fn from(to: Printer) -> Self {
        Self::to(to)
    }
}

/// How many copies of a document a print puts on paper: from one to [`Copies::MOST`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Copies(u16);

impl Copies {
    pub const ONE: Self = Self(1);
    /// The most the web view's engine prints at once: 999.
    pub const MOST: Self = Self(999);

    /// `count` copies; none where `count` is 0 or more than [`Copies::MOST`].
    #[must_use]
    pub const fn new(count: u16) -> Option<Self> {
        if count == 0 || count > Self::MOST.0 {
            None
        } else {
            Some(Self(count))
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl Default for Copies {
    fn default() -> Self {
        Self::ONE
    }
}

/// A run of a document's pages, counted from 1.
///
/// A document's pages are counted when a print naming some is carried out, laid out as that print
/// lays them, and a print with a run reaching past the last is refused then, before anything goes
/// to paper: [`Unprinted::NoSuchPage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pages {
    first: NonZeroU32,
    /// The run's last page; none for every page to the document's end.
    last: Option<NonZeroU32>,
}

impl Pages {
    /// The one page `page`; none for 0.
    #[must_use]
    pub const fn one(page: u32) -> Option<Self> {
        Self::between(page, page)
    }

    /// Pages `first` to `last`, both of them printed; none where `first` is 0 or `last` comes
    /// before it.
    #[must_use]
    pub const fn between(first: u32, last: u32) -> Option<Self> {
        match (NonZeroU32::new(first), NonZeroU32::new(last)) {
            (Some(first), Some(last)) if first.get() <= last.get() => Some(Self {
                first,
                last: Some(last),
            }),
            _ => None,
        }
    }

    /// Page `first` and every page after it; none for 0.
    #[must_use]
    pub const fn onward(first: u32) -> Option<Self> {
        match NonZeroU32::new(first) {
            Some(first) => Some(Self { first, last: None }),
            None => None,
        }
    }
}

/// As a person writes it: `2`, `4-6`, or `9-` for page 9 to the end.
impl fmt::Display for Pages {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.last {
            Some(last) if last == self.first => write!(formatter, "{}", self.first),
            Some(last) => write!(formatter, "{}-{last}", self.first),
            None => write!(formatter, "{}-", self.first),
        }
    }
}

/// Which way round a page lies on the paper.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PageOrientation {
    /// Its long edge upright.
    #[default]
    Portrait,
    /// Its long edge across.
    Landscape,
}

/// The engine's words for runs of pages, as [`Pages`] writes each, joined by commas, and nothing
/// for every page. The runs are said as their union, each page once, in the document's order: the
/// engine drops a run that starts before the one said ahead of it, and stops on a page said twice.
pub(crate) fn ranges(pages: &[Pages]) -> String {
    let mut runs = pages.to_vec();
    runs.sort_by_key(|run| run.first);
    let mut union: Vec<Pages> = Vec::with_capacity(runs.len());
    for run in runs {
        match union.last_mut() {
            // A run that overlaps or adjoins the one before joins it.
            Some(held)
                if held
                    .last
                    .is_none_or(|last| run.first.get() <= last.get().saturating_add(1)) =>
            {
                held.last = held.last.zip(run.last).map(|(held, run)| held.max(run));
            }
            _ => union.push(run),
        }
    }
    union
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// The first of `pages`, in the order given, that names a page past the document's `count`.
pub(crate) fn past(pages: &[Pages], count: u32) -> Option<Pages> {
    pages
        .iter()
        .copied()
        .find(|run| run.first.get() > count || run.last.is_some_and(|last| last.get() > count))
}

/// Why a document is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unshown {
    /// The web view's engine did not start: Windows has none, or the engine could not make the
    /// folder it keeps. Windows' code, where it gave one: the web view does not always say why.
    NoEngine(Option<i32>),
    /// The engine started and refused a step of making the view inert, as one too old for a step
    /// does, so it was given nothing. Windows' code.
    Refused(i32),
    /// The engine did not load the document. Its own status for why.
    Unloaded(i32),
    /// The engine's process ended while the document stood.
    Stopped,
}

impl fmt::Display for Unshown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoEngine(Some(code)) => {
                write!(
                    formatter,
                    "the web view's engine did not start (0x{code:08X})"
                )
            }
            Self::NoEngine(None) => formatter.write_str("the web view's engine did not start"),
            Self::Refused(code) => write!(
                formatter,
                "the web view's engine refused a step of making it inert (0x{code:08X})"
            ),
            Self::Unloaded(status) => write!(
                formatter,
                "the web view's engine did not load the document (status {status})"
            ),
            Self::Stopped => formatter.write_str("the web view's engine stopped"),
        }
    }
}

impl Error for Unshown {}

/// Where a print goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Printer {
    /// The printer Windows holds as the person's default.
    Default,
    /// The printer of this name, as Windows lists it.
    Named(String),
}

/// Why a document was not printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unprinted {
    /// The drawing that followed the ask gave no document that name, or the document left the
    /// drawing before its turn came. Nothing was sent to a printer.
    NoDocument,
    /// The document could not be shown, so there was nothing to print.
    Unshown(Unshown),
    /// Windows has no printer of the name given, or none by default, or the printer does not
    /// answer.
    NoPrinter,
    /// A run of pages asked reaches past the document's last page, as the print lays the document
    /// out: the document's count of pages, and the first run asked, in the order given, that
    /// reaches past it. Nothing was printed.
    NoSuchPage { pages: u32, refused: Pages },
    /// The engine took the print and then said it failed, and no more.
    Failed,
    /// The engine refused the print. Windows' code.
    Refused(i32),
    /// The document left the drawing, or its engine stopped, while the engine had the print in
    /// hand. Whether it printed is not known: asking again may print it twice.
    Unheard,
}

impl fmt::Display for Unprinted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDocument => formatter.write_str("no document of that name is shown"),
            Self::Unshown(why) => write!(formatter, "the document is not shown: {why}"),
            Self::NoPrinter => formatter.write_str("the printer is not there or does not answer"),
            Self::NoSuchPage { pages, refused } => write!(
                formatter,
                "the pages {refused} reach past the document's {pages}"
            ),
            Self::Failed => formatter.write_str("the print failed"),
            Self::Refused(code) => write!(formatter, "the print was refused (0x{code:08X})"),
            Self::Unheard => formatter.write_str("the document left before its print was heard of"),
        }
    }
}

impl Error for Unprinted {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unshown(why) => Some(why),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Copies, Pages, past, ranges};

    fn pages(runs: &[Option<Pages>]) -> String {
        let runs: Vec<Pages> = runs.iter().map(|run| run.unwrap()).collect();
        ranges(&runs)
    }

    #[test]
    fn copies_are_one_to_the_most_the_engine_prints() {
        assert_eq!(Copies::new(0), None);
        assert_eq!(Copies::new(1), Some(Copies::ONE));
        assert_eq!(Copies::new(999), Some(Copies::MOST));
        assert_eq!(Copies::new(1000), None);
        assert_eq!(Copies::new(2).map(Copies::get), Some(2));
    }

    #[test]
    fn no_page_zero_and_no_run_that_ends_before_it_starts() {
        assert_eq!(Pages::one(0), None);
        assert_eq!(Pages::onward(0), None);
        assert_eq!(Pages::between(0, 3), None);
        assert_eq!(Pages::between(3, 2), None);
        assert_eq!(Pages::between(2, 2), Pages::one(2));
    }

    #[test]
    fn every_page_is_said_by_saying_none() {
        assert_eq!(ranges(&[]), "");
    }

    #[test]
    fn each_run_is_said_as_the_engine_reads_it() {
        assert_eq!(pages(&[Pages::one(2)]), "2");
        assert_eq!(pages(&[Pages::between(4, 6)]), "4-6");
        assert_eq!(pages(&[Pages::onward(9)]), "9-");
        assert_eq!(pages(&[Pages::one(1), Pages::between(5, 7)]), "1,5-7");
    }

    #[test]
    fn runs_are_said_in_the_order_of_their_first_pages() {
        assert_eq!(
            pages(&[Pages::between(5, 7), Pages::onward(9), Pages::one(1)]),
            "1,5-7,9-"
        );
    }

    #[test]
    fn nothing_is_said_after_a_run_to_the_end() {
        assert_eq!(
            pages(&[Pages::onward(3), Pages::one(1), Pages::between(5, 7)]),
            "1,3-"
        );
    }

    #[test]
    fn runs_that_overlap_are_said_as_one() {
        assert_eq!(pages(&[Pages::between(1, 3), Pages::between(2, 4)]), "1-4");
        assert_eq!(pages(&[Pages::between(2, 6), Pages::between(3, 4)]), "2-6");
        assert_eq!(pages(&[Pages::between(1, 5), Pages::onward(3)]), "1-");
    }

    #[test]
    fn a_page_said_twice_is_said_once() {
        assert_eq!(pages(&[Pages::one(2), Pages::one(2)]), "2");
        assert_eq!(pages(&[Pages::onward(4), Pages::onward(4)]), "4-");
    }

    #[test]
    fn runs_that_adjoin_are_said_as_one() {
        assert_eq!(pages(&[Pages::between(3, 4), Pages::between(1, 2)]), "1-4");
        assert_eq!(pages(&[Pages::one(1), Pages::one(3)]), "1,3");
    }

    #[test]
    fn a_run_is_written_as_a_person_writes_it() {
        assert_eq!(
            Pages::one(2).map(|run| run.to_string()).as_deref(),
            Some("2")
        );
        assert_eq!(
            Pages::between(4, 6).map(|run| run.to_string()).as_deref(),
            Some("4-6")
        );
        assert_eq!(
            Pages::onward(9).map(|run| run.to_string()).as_deref(),
            Some("9-")
        );
    }

    #[test]
    fn runs_within_the_document_are_none_past_it() {
        let runs: Vec<Pages> = [Pages::between(1, 3), Pages::one(2), Pages::onward(3)]
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(past(&runs, 3), None);
        assert_eq!(past(&[], 0), None);
    }

    #[test]
    fn a_run_that_starts_or_ends_past_the_last_page_is_past_it() {
        let ends = Pages::between(2, 4).unwrap();
        assert_eq!(past(&[Pages::one(1).unwrap(), ends], 3), Some(ends));
        let onward = Pages::onward(4).unwrap();
        assert_eq!(past(&[onward], 3), Some(onward));
        let starts = Pages::one(4).unwrap();
        assert_eq!(past(&[starts], 3), Some(starts));
    }

    #[test]
    fn the_run_past_the_end_named_is_the_first_given() {
        let five = Pages::one(5).unwrap();
        let four = Pages::one(4).unwrap();
        assert_eq!(past(&[five, four], 3), Some(five));
    }
}
