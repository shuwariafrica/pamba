//! What the layer tells a program of its window.

use std::cell::RefCell;
use std::fmt;

use crate::logic::{Lost, Slip};

use windows_reactor::Callback;

use crate::windows::document::Hosting;
use crate::windows::hold::Held;
use crate::windows::unfilled::Unfilled;

/// What the layer tells a program of its window, through
/// [`Window::on_told`](crate::windows::Window::on_told): something it found and dealt with, which asks no
/// answer of the program.
///
/// `Display` gives the line for a log: the held value's own sentence.
///
/// More kinds are added as the layer learns to find them. The shortest program writes everything
/// it is told into its log; one that treats a kind apart names it and takes every other kind in
/// one arm, so that a kind a later release finds reaches its log with no change to the program.
///
/// ```
/// use std::cell::RefCell;
/// use std::rc::Rc;
///
/// use pamba_windows::old::ui::{Callback, TextBlock};
/// use pamba_windows::old::{Told, Window};
///
/// let log = Rc::new(RefCell::new(Vec::<String>::new()));
///
/// // Everything the window is told goes to the log.
/// let lines = Rc::clone(&log);
/// let window = Window::new(TextBlock::new().text("Ready"))
///     .on_told(Callback::new(move |told: Told| lines.borrow_mut().push(told.to_string())));
/// # drop(window);
///
/// // Unfilled starts are counted apart; everything else goes to the log.
/// let unfilled = Rc::new(RefCell::new(0_u32));
/// let (count, lines) = (Rc::clone(&unfilled), Rc::clone(&log));
/// let window = Window::new(TextBlock::new().text("Ready")).on_told(Callback::new(
///     move |told: Told| match told {
///         Told::Unfilled(_) => *count.borrow_mut() += 1,
///         other => lines.borrow_mut().push(other.to_string()),
///     },
/// ));
/// # drop(window);
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// The window's content was not found filling the window when it first stood.
    Unfilled(Unfilled),
    /// A slip in the program's drawing.
    Slip(Slip),
    /// A press held two seconds for what the person entered before it, and held still.
    Held(Held),
    /// Keys the person typed that did not arrive where she typed them.
    Lost(Unarrived),
    /// A step of hosting a document view.
    Hosting(Hosting),
    /// A step's ask for the keyboard Windows refused while what it names stood where she could see
    /// it take the keyboard: given up, with the keys she struck for it.
    Unreached(Unreached),
    /// A step's ask for the keyboard still waiting two seconds after it was carried out, for what
    /// it names to be shown: told once, while it goes on waiting.
    Waiting(Waiting),
    /// Something of a drawing Windows refused as the layer wrote it, left as it stood.
    Unwritten(Unwritten),
    /// A pointer's press that was not taken, since what it fell on had only just come under
    /// the pointer.
    TooSoon(TooSoon),
    /// The time it is lies so far behind a moment the window was given to show as passed.
    ClockBehind(std::time::Duration),
    /// Things of a scene that a list gave with no key, whose number changed.
    Unkeyed(Unkeyed),
    /// Nothing held the keyboard once the window had stood still, so that no key of hers was
    /// heard: it was brought back to where the window begins. How many times so far.
    Unheld(u64),
}

/// Things of a scene given by a list of views, as `each` gives them, that say no key, where
/// their number is another than at the drawing before. A thing with no key is known by its
/// number among those it was given with; so when one comes or goes, every thing after it is
/// taken for another, and in a scene each of those is seen to sink away and rise again. Told
/// once for a scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unkeyed {
    /// What the scene is called, where it has a name.
    pub scene: Option<String>,
    /// How many such things the drawing before gave, and how many this one gives.
    pub were: usize,
    /// How many this drawing gives.
    pub are: usize,
}

impl fmt::Display for Unkeyed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scene = self.scene.as_deref().unwrap_or("a scene");
        write!(
            formatter,
            "{} things of \"{scene}\" given by `each` say no key, and there were {}: each after \
             the one that came or went is taken for another and is seen to go and come; give \
             each a `key`",
            self.are, self.were
        )
    }
}

/// A pointer's press that was not taken: what it fell on had come under her pointer, by no
/// move of hers, too lately for the press to have been aimed at it. She was shown so by a ring
/// where the press fell. The rule is that of [`arrived`](crate::logic::arrived).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooSoon {
    /// What a screen reader calls the thing it fell on, where that is known.
    pub on: Option<String>,
    /// For how long the thing had stood under her pointer: nought where it was still on its
    /// way there.
    pub stood: std::time::Duration,
}

impl fmt::Display for TooSoon {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let on = self.on.as_deref().unwrap_or("something");
        write!(
            formatter,
            "a press on \"{on}\" was not taken: it had stood under her pointer for {} ms",
            self.stood.as_millis()
        )
    }
}

/// Something of a drawing Windows refused as the layer wrote it: what was being written is left
/// as it stood before, and the window goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unwritten {
    /// What was being written, in a few words.
    pub what: &'static str,
    /// The `HRESULT` Windows gave.
    pub code: i32,
    /// Windows' words for it, where it has any.
    pub message: String,
}

impl fmt::Display for Unwritten {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Windows refused {} as it was written: {} (0x{:08X})",
            self.what, self.message, self.code
        )
    }
}

/// A step's ask for the keyboard that Windows refused while what it names stood in the active
/// window, laid out and shown, enabled and a tab stop, and refused again after the next layout.
/// It is given up; the keys she struck while it waited are told as [`Told::Lost`], and none of
/// them acts where she did not see the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreached {
    /// The name asked for, as its `Debug` writes it.
    pub asked: String,
}

impl fmt::Display for Unreached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the keyboard was asked for at {}, which stood able to take it, and Windows refused it: the ask was given up",
            self.asked
        )
    }
}

/// A step's ask for the keyboard still waiting, two seconds after it was carried out, for what it
/// names to be shown: a slow computer realising a form, or a drawing that never shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The name asked for, as its `Debug` writes it.
    pub asked: String,
}

impl fmt::Display for Waiting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the keyboard asked for at {} has waited two seconds for it to be shown, and still waits",
            self.asked
        )
    }
}

/// Keys the person typed that did not arrive: typed after her press and before the keyboard came
/// to the place its step asked it to, and given there with none of them; her Enter made then and
/// taken by no door; or keys typed at a field that did not take them, as while a pointer's button is
/// down in it, or just after a click in it where they cannot be given there in the order typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unarrived {
    /// Where they were typed for: the place, as its name's `Debug` writes it, or `a field` for a
    /// field that held the keyboard.
    pub place: String,
    /// How many, and whether her Enter was among them.
    pub lost: Lost,
}

impl fmt::Display for Unarrived {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Lost { keys, taking } = self.lost;
        let noun = if keys == 1 { "key" } else { "keys" };
        write!(
            formatter,
            "{keys} {noun} the person typed did not arrive at {}",
            self.place
        )?;
        if taking {
            write!(formatter, ", her Enter among them")?;
        }
        Ok(())
    }
}

impl fmt::Display for Told {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unfilled(unfilled) => unfilled.fmt(formatter),
            Self::Slip(slip) => slip.fmt(formatter),
            Self::Held(held) => held.fmt(formatter),
            Self::Lost(lost) => lost.fmt(formatter),
            Self::Hosting(hosting) => hosting.fmt(formatter),
            Self::Unreached(unreached) => unreached.fmt(formatter),
            Self::Waiting(waiting) => waiting.fmt(formatter),
            Self::Unwritten(unwritten) => unwritten.fmt(formatter),
            Self::TooSoon(soon) => soon.fmt(formatter),
            Self::Unkeyed(unkeyed) => unkeyed.fmt(formatter),
            Self::Unheld(times) => write!(
                formatter,
                "nothing held the keyboard, and it was brought back to where the window begins, \
                 {times} so far"
            ),
            Self::ClockBehind(by) => write!(
                formatter,
                "the time it is lies {} s behind a moment shown as passed",
                by.as_secs()
            ),
        }
    }
}

impl From<Unfilled> for Told {
    fn from(unfilled: Unfilled) -> Self {
        Self::Unfilled(unfilled)
    }
}

impl From<Held> for Told {
    fn from(held: Held) -> Self {
        Self::Held(held)
    }
}

impl From<Slip> for Told {
    fn from(slip: Slip) -> Self {
        Self::Slip(slip)
    }
}

thread_local! {
    /// What the newest drawing of the thread's window gave to be told through.
    static NOW: RefCell<Option<Callback<Told>>> = const { RefCell::new(None) };
}

/// The newest drawing of the thread's window gives `told` to be told through, or nothing.
pub(crate) fn hold(told: Option<Callback<Told>>) {
    NOW.set(told);
}

/// Tells the program `told` at once, outside a drawing, where its window gave a callback.
pub(crate) fn now(told: Told) {
    // Not borrowed while the program is told: its callback may draw.
    let callback = NOW.with_borrow(Clone::clone);
    if let Some(callback) = callback {
        callback.call(told);
    }
}

/// Tells the program, once, where what the window shows of time has been found to lie behind
/// the moments it was given.
pub(crate) fn clock() {
    if let Some(by) = crate::logic::moment::behind() {
        now(Told::ClockBehind(by));
    }
}

/// Tells the program that Windows refused `what` as the layer wrote it.
pub(crate) fn refused(what: &'static str, error: &windows_core::Error) {
    now(Told::Unwritten(Unwritten {
        what,
        code: error.code().0,
        message: error.message(),
    }));
}
