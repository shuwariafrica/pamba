//! What a window met as it ran and dealt with, as a value in the words of what a program wrote.

use std::fmt;

/// Something a program's window met as it ran, and dealt with: the window stands, and this says
/// what happened in the words of what the program wrote, with the place in its source where
/// that is known. A program is handed each through [`App::log`](crate::App::log) and writes it
/// where it keeps its own log, so that what went wrong at a customer's is read there.
///
/// `Display` gives one line for a log. A program that treats one kind apart names it and takes
/// every other in one arm, so that a kind a later release finds reaches its log unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Trouble {
    /// [`focus`](crate::focus) or [`scroll_to`](crate::scroll_to) named an id that the drawing
    /// which followed gave to no view. The keyboard stayed where it was.
    IdNotDrawn {
        /// The id, as its `Debug` writes it.
        id: String,
        /// Where the program asked: its file, line and column.
        asked_at: String,
    },
    /// [`focus`](crate::focus) named a view that, as it was drawn, cannot take the keyboard.
    CannotFocus {
        /// The id, as its `Debug` writes it.
        id: String,
        /// Where the program asked.
        asked_at: String,
        /// Why it cannot: it is not available now, it is out of sight, or nothing in it takes
        /// the keyboard.
        why: String,
    },
    /// One drawing gave one [id](crate::view::Element::id) to several views. The first keeps
    /// it, and an ask of the id reaches that one.
    IdTwice {
        /// The id, as its `Debug` writes it.
        id: String,
        /// Where the drawing first gave it.
        first_at: String,
        /// Where it gave it again.
        again_at: String,
    },
    /// A drawing gave a value Windows takes no such value for, as a width below nought or a
    /// number that is none. What it was given to is drawn without it.
    Refused {
        /// What the value was given to, as Windows knows it.
        what: String,
        /// The value as given.
        value: String,
        /// Why it is not taken.
        why: String,
    },
    /// A drawing said a length of a view that is none: below nought, or no number. The view is
    /// drawn without it. [`Outline::problems`](crate::Outline::problems) finds these in a case.
    NoLength {
        /// What it was said of: `width`, `min_height`.
        what: String,
        /// The value as given.
        value: String,
        /// Where the program said it: its file, line and column.
        said_at: String,
    },
    /// Windows refused something as it was written or asked. It was left as it stood.
    Windows {
        /// What was being written or asked, in a few words.
        what: String,
        /// The `HRESULT` Windows gave, or 0 where it gave none.
        code: i32,
        /// Windows' words for it.
        message: String,
    },
    /// Keys she typed reached no field: typed after a press and before the keyboard had come
    /// where that press's step sent it, with nothing there to take them.
    KeysLost {
        /// How many keys.
        keys: usize,
        /// Whether her Enter was among them.
        enter: bool,
        /// Where they were typed for: the id the keyboard was asked to, or `a field`.
        meant_for: String,
    },
    /// A pointer's press was not taken: what it fell on had come under her pointer, by no
    /// move of hers, too lately for the press to have been aimed at it, as the second tap of
    /// two lands on what the first brought. She was shown so by a ring where it fell. A window
    /// that tells this often has things arriving where her hand already is.
    PressTooSoon {
        /// What a screen reader calls the thing it fell on, or `something`.
        on: String,
        /// For how many milliseconds the thing had stood under her pointer: nought where it
        /// was still on its way there.
        stood_ms: u64,
    },
    /// The time it is lies behind a moment the window was given to show as passed: an order
    /// "sent" some minutes from now, or more left of a stretch than the whole of it. The clock
    /// the program's moments come from and the clock the window reckons by stand apart, and
    /// every ring and every count of minutes is out by as much. A program whose moments come
    /// from elsewhere says what time it is there with [`time_is`](crate::time_is). Told once,
    /// until the program says the time.
    ClockBehind {
        /// By how many seconds, at the least.
        by_seconds: u64,
    },
    /// A view she reaches is drawn with no name a screen reader can say.
    /// [`Outline::problems`](crate::Outline::problems) finds these in a case, before a window
    /// does.
    Nameless {
        /// What it is, as Windows knows it.
        what: String,
        /// Where in the drawing it stands.
        within: String,
    },
    /// Anything else the window found, in its own words.
    Other(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdNotDrawn { id, asked_at } => write!(
                formatter,
                "the id {id} was asked for at {asked_at}, and the drawing that followed gave it to no view: nothing was done"
            ),
            Self::CannotFocus { id, asked_at, why } => write!(
                formatter,
                "focus({id}) at {asked_at}: the view of that id cannot take the keyboard, because {why}"
            ),
            Self::IdTwice {
                id,
                first_at,
                again_at,
            } => write!(
                formatter,
                "the id {id} is given to more than one view, at {first_at} and at {again_at}: the first keeps it"
            ),
            Self::Refused { what, value, why } => {
                write!(
                    formatter,
                    "{what} was given {value}, which is not drawn: {why}"
                )
            }
            Self::NoLength {
                what,
                value,
                said_at,
            } => write!(
                formatter,
                "{what}({value}) at {said_at} is no length: the view is drawn without it"
            ),
            Self::Windows {
                what,
                code,
                message,
            } => write!(
                formatter,
                "Windows refused {what}: {message} (0x{code:08X})"
            ),
            Self::KeysLost {
                keys,
                enter,
                meant_for,
            } => {
                let noun = if *keys == 1 { "key" } else { "keys" };
                write!(
                    formatter,
                    "{keys} {noun} she typed for {meant_for} reached no field"
                )?;
                if *enter {
                    formatter.write_str(", her Enter among them")?;
                }
                Ok(())
            }
            Self::PressTooSoon { on, stood_ms } => write!(
                formatter,
                "a press on \"{on}\" was not taken: it had stood under her pointer for {stood_ms} ms"
            ),
            Self::ClockBehind { by_seconds } => write!(
                formatter,
                "the time it is lies {by_seconds} s behind a moment shown as passed: the clock \
                 the program's times come from and this computer's stand apart; say what time \
                 it is with `time_is`"
            ),
            Self::Nameless { what, within } => write!(
                formatter,
                "a {what} at {within} has no name a screen reader can say: give it one with `name` or `label`"
            ),
            Self::Other(words) => formatter.write_str(words),
        }
    }
}
