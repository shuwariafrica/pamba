//! A dialog of the platform's own controls, for a program with no window of its own to tell her
//! something in, to ask her to choose, or to show its progress while it works: it stands when the
//! program's own interface cannot, and a screen reader reads each of its presses as a button and
//! its link as a link.
//!
//! On Windows its link is Common Controls 6's: the program's manifest must ask for
//! `Microsoft.Windows.Common-Controls` 6.0.0.0. Without it the dialog is refused, and nothing else
//! of the program changes.

use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::Refused;

#[cfg(windows)]
mod windows;

/// What a dialog says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told<'a> {
    /// The window's title.
    pub title: &'a str,
    /// The words in large type, where there are any.
    pub instruction: Option<&'a str>,
    /// The words beneath it.
    pub words: &'a str,
    /// The sign beside the words.
    pub tone: Tone,
    /// The words of its one press, which closes it, as Escape and its close box do.
    pub press: PressWords<'a>,
}

/// What a progress dialog says while its work runs. It draws no press until its work names one
/// by [`Progress::stoppable`], and its work's end closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Working<'a> {
    /// The window's title.
    pub title: &'a str,
    /// The words in large type, where there are any; [`Progress::set_words`] may set them later.
    pub instruction: Option<&'a str>,
    /// The words beneath it.
    pub words: &'a str,
    /// The sign beside the words.
    pub tone: Tone,
}

/// A press's words, never empty: a press with no words is nothing to a screen reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressWords<'a>(&'a str);

impl<'a> PressWords<'a> {
    /// `words` as a press's words.
    ///
    /// # Errors
    ///
    /// [`NoWords`] where `words` hold nothing but white space.
    pub fn new(words: &'a str) -> Result<Self, NoWords> {
        if words.trim().is_empty() {
            Err(NoWords)
        } else {
            Ok(Self(words))
        }
    }

    /// The words.
    #[must_use]
    pub fn as_str(&self) -> &'a str {
        self.0
    }
}

/// A press's words held nothing to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoWords;

impl fmt::Display for NoWords {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a press's words hold nothing to read")
    }
}

impl std::error::Error for NoWords {}

/// The sign beside a dialog's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// No sign.
    Plain,
    /// The platform's sign for information.
    Information,
    /// The platform's sign for an error.
    Error,
    /// The platform's sign for a warning.
    Warning,
}

/// Shows `told` and waits for her to close it.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it would not show the dialog,
/// as where the program's manifest does not ask for Common Controls 6; [`Refused::Unbuilt`] off
/// Windows.
pub fn tell(told: &Told<'_>) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::tell(told)
    }
    #[cfg(not(windows))]
    {
        let _ = told;
        Err(Refused::Unbuilt)
    }
}

/// A press she may make in a choice: its words, and what [`choose`] answers when she makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer<'a, T> {
    /// The press's words.
    pub words: PressWords<'a>,
    /// What the choice answers for it.
    pub value: T,
}

/// A [`Choice`] whose foremost press is still to be named.
#[derive(Debug)]
pub enum Unset {}

/// A [`Choice`] whose foremost press is named: one that [`choose`] can show.
#[derive(Debug)]
pub enum Set {}

/// The press that holds the keyboard as a choice opens, which Enter makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Foremost {
    Unchanged,
    Before(usize),
    After(usize),
}

/// A link at the foot of a choice, after words of its own: pressing it does `act` and leaves the
/// dialog standing.
#[cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "Windows alone shows a choice; elsewhere it answers its press that changes nothing"
    )
)]
pub struct Footer<'a> {
    tone: Tone,
    words: &'a str,
    link: &'a str,
    act: Box<dyn FnMut() + 'a>,
}

impl<'a> Footer<'a> {
    /// The words `words`, then the link `link`, beside the sign `tone`.
    pub fn new(tone: Tone, words: &'a str, link: &'a str, act: impl FnMut() + 'a) -> Self {
        Self {
            tone,
            words,
            link,
            act: Box::new(act),
        }
    }
}

/// A dialog that asks her to choose among presses in the program's words: the presses before
/// the press that changes nothing, that press, then the presses after it, each run in the order
/// they were given. Escape, the close box and Alt+F4 make the press that changes nothing.
///
/// One press is foremost, named once by [`foremost_unchanged`](Choice::foremost_unchanged),
/// [`foremost_before`](Choice::foremost_before) or [`foremost_after`](Choice::foremost_after);
/// only then can the choice be shown.
#[cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "Windows alone shows a choice; elsewhere it answers its press that changes nothing"
    )
)]
pub struct Choice<'a, T, F = Unset> {
    title: &'a str,
    instruction: Option<&'a str>,
    words: &'a str,
    tone: Tone,
    before: Vec<Offer<'a, T>>,
    unchanged: Offer<'a, T>,
    after: Vec<Offer<'a, T>>,
    foremost: Foremost,
    footer: Option<Footer<'a>>,
    named: std::marker::PhantomData<F>,
}

impl<'a, T> Choice<'a, T, Unset> {
    /// A choice titled `title` saying `words`, whose press that changes nothing is `unchanged`.
    pub fn new(title: &'a str, words: &'a str, unchanged: Offer<'a, T>) -> Self {
        Self {
            title,
            instruction: None,
            words,
            tone: Tone::Plain,
            before: Vec::new(),
            unchanged,
            after: Vec::new(),
            foremost: Foremost::Unchanged,
            footer: None,
            named: std::marker::PhantomData,
        }
    }

    /// Makes the press that changes nothing foremost.
    pub fn foremost_unchanged(self) -> Choice<'a, T, Set> {
        self.named(Foremost::Unchanged)
    }

    /// Adds `offer` before the press that changes nothing, after those already there, foremost.
    pub fn foremost_before(mut self, offer: Offer<'a, T>) -> Choice<'a, T, Set> {
        let at = self.before.len();
        self.before.push(offer);
        self.named(Foremost::Before(at))
    }

    /// Adds `offer` after the press that changes nothing, after those already there, foremost.
    pub fn foremost_after(mut self, offer: Offer<'a, T>) -> Choice<'a, T, Set> {
        let at = self.after.len();
        self.after.push(offer);
        self.named(Foremost::After(at))
    }

    fn named(self, foremost: Foremost) -> Choice<'a, T, Set> {
        Choice {
            title: self.title,
            instruction: self.instruction,
            words: self.words,
            tone: self.tone,
            before: self.before,
            unchanged: self.unchanged,
            after: self.after,
            foremost,
            footer: self.footer,
            named: std::marker::PhantomData,
        }
    }
}

impl<'a, T, F> Choice<'a, T, F> {
    /// The words in large type above the choice's words.
    #[must_use]
    pub fn instruction(mut self, instruction: &'a str) -> Self {
        self.instruction = Some(instruction);
        self
    }

    /// The sign beside the choice's words.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds `offer` before the press that changes nothing, after those already there.
    #[must_use]
    pub fn before(mut self, offer: Offer<'a, T>) -> Self {
        self.before.push(offer);
        self
    }

    /// Adds `offer` after the press that changes nothing, after those already there.
    #[must_use]
    pub fn after(mut self, offer: Offer<'a, T>) -> Self {
        self.after.push(offer);
        self
    }

    /// The link at the choice's foot.
    #[must_use]
    pub fn footer(mut self, footer: Footer<'a>) -> Self {
        self.footer = Some(footer);
        self
    }
}

/// What came of a choice: the value of the press she made, and why the dialog was not shown
/// where it was not, in which case the value is that of the press that changes nothing.
#[derive(Debug)]
pub struct Chosen<T> {
    /// What her press answers.
    pub value: T,
    /// Why the dialog was not shown, where it was not.
    pub unshown: Option<Refused>,
}

/// Shows `choice` and waits for her press.
pub fn choose<T>(choice: Choice<'_, T, Set>) -> Chosen<T> {
    #[cfg(windows)]
    {
        windows::choose(choice)
    }
    #[cfg(not(windows))]
    {
        Chosen {
            value: choice.unchanged.value,
            unshown: Some(Refused::Unbuilt),
        }
    }
}

#[cfg(any(windows, test))]
/// Windows' answer for the press that changes nothing, which Escape, the close box and Alt+F4
/// give as well (`IDCANCEL`).
const UNCHANGED: i32 = 2;
#[cfg(any(windows, test))]
/// The answer of the first press other than the one that changes nothing; the rest follow it.
const FIRST_OFFERED: i32 = 1000;

#[cfg(any(windows, test))]
impl<T> Choice<'_, T, Set> {
    /// Each press's answer and words, in the order shown.
    fn presses(&self) -> Vec<(i32, &str)> {
        let before = self.before.iter().map(|offer| offer.words.as_str());
        let after = self.after.iter().map(|offer| offer.words.as_str());
        let offered = (FIRST_OFFERED..).zip(before.chain(after));
        let before_count = self.before.len();
        let mut presses: Vec<(i32, &str)> = offered.collect();
        presses.insert(before_count, (UNCHANGED, self.unchanged.words.as_str()));
        presses
    }

    /// The answer of the foremost press.
    fn foremost_answer(&self) -> i32 {
        let offered = |at: usize| {
            i32::try_from(at)
                .ok()
                .and_then(|at| FIRST_OFFERED.checked_add(at))
                .unwrap_or(UNCHANGED)
        };
        match self.foremost {
            Foremost::Unchanged => UNCHANGED,
            Foremost::Before(at) => offered(at),
            Foremost::After(at) => offered(self.before.len().saturating_add(at)),
        }
    }

    /// The value of the press Windows answered with `answer`; an answer that names no press is
    /// the press that changes nothing.
    fn answered(self, answer: i32) -> T {
        let at = answer
            .checked_sub(FIRST_OFFERED)
            .and_then(|at| usize::try_from(at).ok());
        let mut offered = self.before.into_iter().chain(self.after);
        match at.and_then(|at| offered.nth(at)) {
            Some(offer) => offer.value,
            None => self.unchanged.value,
        }
    }
}

#[cfg(any(windows, test))]
/// `words` as Windows shows them where it reads links in a dialog's words: a `<` that would
/// begin a link's markup or end one is followed by a zero-width space, so words of hers, such as
/// a client's name, never become a link.
fn unlinked(words: &str) -> String {
    let mut shown = String::with_capacity(words.len());
    let mut chars = words.chars().peekable();
    while let Some(here) = chars.next() {
        shown.push(here);
        if here == '<'
            && chars
                .peek()
                .is_some_and(|next| matches!(next, 'a' | 'A' | '/'))
        {
            shown.push('\u{200B}');
        }
    }
    shown
}

#[cfg(any(windows, test))]
/// The dialog's words as Ctrl+C puts them on the clipboard, for her to send to whoever looks after
/// the computer: its title, heading, words and footer as shown, the link as its words, each part
/// apart by an empty line and every line ended as Windows ends one. Its presses are left off.
fn copied(title: &str, heading: &str, words: &str, footer: Option<(&str, &str)>) -> String {
    let footer = footer.map(|(words, link)| format!("{words} {link}"));
    [Some(title), Some(heading), Some(words), footer.as_deref()]
        .into_iter()
        .flatten()
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            part.replace("\r\n", "\n")
                .replace('\r', "\n")
                .replace('\n', "\r\n")
        })
        .collect::<Vec<_>>()
        .join("\r\n\r\n")
}

#[cfg(any(windows, test))]
/// A footer's words and link as Windows' markup for them.
fn footer_markup(words: &str, link: &str) -> String {
    format!("{} <A HREF=\"act\">{}</A>", unlinked(words), unlinked(link))
}

/// What the work tells a progress dialog, and what it hears from her.
#[derive(Debug)]
pub struct Progress {
    thousandths: AtomicU32,
    measured: AtomicBool,
    words: std::sync::Mutex<Option<(String, String)>>,
    asked_to_stop: AtomicBool,
    /// The stop press's words while she may ask the work to stop.
    stop: Mutex<Option<String>>,
    ended: AtomicBool,
}

impl Progress {
    fn new() -> Self {
        Self {
            thousandths: AtomicU32::new(0),
            measured: AtomicBool::new(true),
            words: std::sync::Mutex::new(None),
            asked_to_stop: AtomicBool::new(false),
            stop: Mutex::new(None),
            ended: AtomicBool::new(false),
        }
    }

    /// Moves the bar to `thousandths` of the work, at most 1000, showing it measured again where
    /// [`unmeasured`](Self::unmeasured) had it moving without a measure.
    pub fn set(&self, thousandths: u32) {
        self.thousandths
            .store(thousandths.min(1000), Ordering::Relaxed);
        self.measured.store(true, Ordering::Relaxed);
    }

    /// Shows the bar moving without a measure, as Windows shows work of no known length, until
    /// the next [`set`](Self::set).
    pub fn unmeasured(&self) {
        self.measured.store(false, Ordering::Relaxed);
    }

    /// Puts `heading` in large type and `words` beneath it, in place of what the dialog showed.
    pub fn set_words(&self, heading: &str, words: &str) {
        let mut held = match self.words.lock() {
            Ok(held) => held,
            Err(poisoned) => poisoned.into_inner(),
        };
        *held = Some((heading.to_owned(), words.to_owned()));
    }

    /// Whether she has asked the work to stop. The dialog stays until the work ends.
    #[must_use]
    pub fn asked_to_stop(&self) -> bool {
        self.asked_to_stop.load(Ordering::Relaxed)
    }

    /// Lets her ask the work to stop by a press of `words`, or no longer where there are none, as
    /// where the work is past the point it can stop at. A progress dialog begins with no stop
    /// press.
    pub fn stoppable(&self, words: Option<PressWords<'_>>) {
        let mut held = match self.stop.lock() {
            Ok(held) => held,
            Err(poisoned) => poisoned.into_inner(),
        };
        *held = words.map(|words| words.as_str().to_owned());
    }
}

/// What came of a progress dialog: the work's value, and why the dialog was not shown where it was
/// not. The work runs to its end in either case.
#[derive(Debug)]
pub struct Progressed<T> {
    /// What the work answered.
    pub value: T,
    /// Why the dialog was not shown, where it was not.
    pub unshown: Option<Refused>,
}

/// Runs `work` on a thread of its own while the platform's dialog shows `working` and a bar of
/// its progress; the dialog closes once the work ends. Where the work names a stop press by
/// [`Progress::stoppable`], that press, Escape and the close box ask the work to stop.
pub fn progress<T: Send>(
    working: &Working<'_>,
    work: impl FnOnce(&Progress) -> T + Send,
) -> Progressed<T> {
    let progress = Progress::new();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let value = work(&progress);
            progress.ended.store(true, Ordering::Release);
            value
        });
        let unshown = show_progress(working, &progress).err();
        let value = match worker.join() {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        Progressed { value, unshown }
    })
}

fn show_progress(working: &Working<'_>, progress: &Progress) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::progress(working, progress)
    }
    #[cfg(not(windows))]
    {
        let _ = (working, progress);
        Err(Refused::Unbuilt)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::{
        Choice, FIRST_OFFERED, NoWords, Offer, PressWords, Progress, UNCHANGED, copied,
        footer_markup, unlinked,
    };

    fn offer(words: &str) -> Offer<'_, &str> {
        Offer {
            words: PressWords::new(words).unwrap(),
            value: words,
        }
    }

    #[test]
    fn a_press_with_nothing_to_read_is_refused() {
        for empty in ["", " ", "\t\n", "\u{3000}"] {
            assert_eq!(PressWords::new(empty), Err(NoWords), "{empty:?}");
        }
        assert_eq!(
            PressWords::new(" Close ").map(|words| words.as_str()),
            Ok(" Close ")
        );
    }

    #[test]
    fn a_stop_press_is_named_and_taken_away_by_the_work() {
        let progress = Progress::new();
        let stop = || progress.stop.lock().map(|held| held.clone()).ok().flatten();
        assert_eq!(stop(), None, "a progress begins with no stop press");
        progress.stoppable(Some(PressWords::new("Cancel").unwrap()));
        assert_eq!(stop().as_deref(), Some("Cancel"));
        progress.stoppable(None);
        assert_eq!(stop(), None);
    }

    /// Step 4's window: Cancel, foremost and changing nothing, then Install anyway.
    fn cancel_first() -> Choice<'static, &'static str, super::Set> {
        Choice::new("Azkaban", "Unsent work", offer("Cancel"))
            .after(offer("Install anyway"))
            .foremost_unchanged()
    }

    /// Two presses before the press that changes nothing, the second foremost, and two after.
    fn mixed() -> Choice<'static, &'static str, super::Set> {
        Choice::new("Azkaban", "Words", offer("Close"))
            .before(offer("One"))
            .foremost_before(offer("Two"))
            .after(offer("Three"))
            .after(offer("Four"))
    }

    #[test]
    fn presses_stand_before_and_after_the_press_that_changes_nothing_in_the_order_given() {
        let choice = mixed();
        let presses = choice.presses();
        assert_eq!(
            presses,
            vec![
                (FIRST_OFFERED, "One"),
                (FIRST_OFFERED + 1, "Two"),
                (UNCHANGED, "Close"),
                (FIRST_OFFERED + 2, "Three"),
                (FIRST_OFFERED + 3, "Four"),
            ]
        );
    }

    #[test]
    fn the_foremost_press_is_the_one_named_foremost() {
        assert_eq!(cancel_first().foremost_answer(), UNCHANGED);
        assert_eq!(mixed().foremost_answer(), FIRST_OFFERED + 1);
        let after = Choice::new("Azkaban", "Words", offer("Close"))
            .before(offer("One"))
            .after(offer("Two"))
            .foremost_after(offer("Three"));
        assert_eq!(after.foremost_answer(), FIRST_OFFERED + 2);
        let (answer, words) = after.presses()[3];
        assert_eq!((answer, words), (after.foremost_answer(), "Three"));
    }

    #[test]
    fn each_answer_gives_the_value_of_its_press() {
        for (answer, words) in mixed().presses() {
            assert_eq!(mixed().answered(answer), words, "answer {answer}");
        }
    }

    #[test]
    fn an_answer_naming_no_press_is_the_press_that_changes_nothing() {
        for answer in [0, 1, 8, FIRST_OFFERED + 4, FIRST_OFFERED - 1, -1, i32::MAX] {
            assert_eq!(mixed().answered(answer), "Close", "answer {answer}");
        }
        assert_eq!(cancel_first().answered(UNCHANGED), "Cancel");
        assert_eq!(cancel_first().answered(FIRST_OFFERED), "Install anyway");
    }

    #[test]
    fn words_of_hers_never_become_a_link() {
        assert_eq!(
            unlinked("Grace <a href=\"x\">Njeri</a> <A>"),
            "Grace <\u{200B}a href=\"x\">Njeri<\u{200B}/a> <\u{200B}A>"
        );
        assert_eq!(unlinked("1 < 2, <b>, a<"), "1 < 2, <b>, a<");
    }

    #[test]
    fn a_footer_holds_one_link_round_its_link_words() {
        let markup = footer_markup("See <a>what happened:", "Show the <A>log");
        assert_eq!(markup.matches("<A HREF=").count(), 1, "{markup}");
        assert_eq!(markup.matches("</A>").count(), 1, "{markup}");
        assert!(
            markup.ends_with("\">Show the <\u{200B}A>log</A>"),
            "{markup}"
        );
        assert!(
            markup.starts_with("See <\u{200B}a>what happened: "),
            "{markup}"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn a_choice_not_shown_answers_its_press_that_changes_nothing() {
        let chosen = super::choose(cancel_first().tone(super::Tone::Warning));
        assert_eq!(chosen.value, "Cancel");
        assert!(matches!(chosen.unshown, Some(crate::Refused::Unbuilt)));
    }

    #[test]
    fn a_set_measure_ends_an_unmeasured_bar() {
        let progress = Progress::new();
        progress.unmeasured();
        assert!(!progress.measured.load(Ordering::Relaxed));
        progress.set(400);
        assert!(progress.measured.load(Ordering::Relaxed));
        assert_eq!(progress.thousandths.load(Ordering::Relaxed), 400);
    }

    #[test]
    fn the_newest_words_are_the_ones_shown() {
        let progress = Progress::new();
        progress.set_words("Waiting", "First");
        progress.set_words("Waiting", "Second");
        let held = progress
            .words
            .lock()
            .map(|held| held.clone())
            .ok()
            .flatten();
        assert_eq!(held, Some(("Waiting".to_owned(), "Second".to_owned())));
    }

    #[test]
    fn a_copy_holds_title_heading_words_and_footer_in_order_each_line_ended_as_windows_ends_it() {
        let copy = copied(
            "Example",
            "Example stopped",
            "It stopped on its own.\nNothing was lost.\rTry again.",
            Some(("What happened is written in a log.", "Show the log")),
        );
        assert_eq!(
            copy,
            "Example\r\n\r\nExample stopped\r\n\r\nIt stopped on its own.\r\nNothing was lost.\r\n\
             Try again.\r\n\r\nWhat happened is written in a log. Show the log"
        );
    }

    #[test]
    fn a_copy_leaves_out_a_part_with_nothing_to_read_and_keeps_her_words_as_written() {
        let copy = copied(
            "Example setup",
            " ",
            "<a href=\"x\">Amina</a>, 1 sale\r\nGrace Njeri",
            None,
        );
        assert_eq!(
            copy,
            "Example setup\r\n\r\n<a href=\"x\">Amina</a>, 1 sale\r\nGrace Njeri"
        );
    }
}
