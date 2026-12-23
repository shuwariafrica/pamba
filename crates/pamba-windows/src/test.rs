//! A program and its window tested as a hand uses them, with no window.
//!
//! A [`Tester`] runs a program with its real performer on the calling thread, draws its window
//! as a value after every step, and does to it what a person does: finds a control by the name a
//! screen reader says, presses it, types into it. Each act comes to the message the control
//! carries, which is stepped as her press would be. It runs on every system the program's rules
//! build on.
//!
//! ```
//! use pamba_windows::test::Tester;
//! use pamba_windows::view::{button, column, text, text_field};
//! use pamba_windows::{Program, Window};
//!
//! #[derive(Default)]
//! struct Guests {
//!     name: String,
//!     here: Vec<String>,
//! }
//!
//! #[derive(Clone)]
//! enum Message {
//!     Name(String),
//!     Add,
//! }
//!
//! impl Program for Guests {
//!     type Message = Message;
//!     type Effect = !;
//!     type Subscription = !;
//!
//!     fn update(&mut self, message: Message) -> Vec<!> {
//!         match message {
//!             Message::Name(name) => self.name = name,
//!             // A press with nothing entered adds nobody.
//!             Message::Add if self.name.trim().is_empty() => {}
//!             Message::Add => self.here.push(std::mem::take(&mut self.name)),
//!         }
//!         Vec::new()
//!     }
//! }
//!
//! fn view(guests: &Guests) -> Window<Message> {
//!     Window::new(
//!         "Guests",
//!         column((
//!             text(format!("{} here", guests.here.len())),
//!             text_field(guests.name.as_str())
//!                 .label("Name")
//!                 .on_change(Message::Name)
//!                 .on_submit(Message::Add),
//!             button("Add").on_press(Message::Add),
//!         )),
//!     )
//! }
//!
//! let mut guests = Tester::new(Guests::default(), view);
//! guests.press("Add")?;
//! assert!(guests.says("0 here"));
//!
//! guests.type_into("Name", "Asha")?;
//! guests.press("Add")?;
//! guests.type_into("Name", "Baraka")?;
//! guests.submit("Name")?;
//! assert!(guests.says("2 here"));
//! assert_eq!(guests.program().here, ["Asha", "Baraka"]);
//! // The window was drawn with nothing a person could not use.
//! assert_eq!(guests.problems(), []);
//! # Ok::<(), pamba_windows::test::Missed>(())
//! ```

#![allow(
    clippy::redundant_closure_for_method_calls,
    reason = "a method's own path is of one lifetime, where the tester asks for a reading of any"
)]

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use pamba::{Loop, Manual, Performer, Program};

use crate::outline::{Outline, Problem, Thing};
use crate::window::Window;

/// How many steps a tester lets one act of a person come to before it says the program does not
/// settle: an effect whose message asks for the effect again never does.
const MOST_STEPS: usize = 10_000;

/// Why an act a case asked for was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Missed {
    /// Nothing in the window is called this. `stands` is the window's outline as it stood.
    NotThere {
        /// The name the case gave.
        name: String,
        /// The window as it stood.
        stands: String,
    },
    /// The thing called this takes no such act now: a button with nothing to send, or one that
    /// is not available. `stands` is the window's outline as it stood.
    Unable {
        /// The name the case gave.
        name: String,
        /// The window as it stood.
        stands: String,
    },
    /// The program was still stepping after ten thousand steps.
    Unsettled,
}

impl fmt::Display for Missed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotThere { name, stands } => {
                write!(
                    formatter,
                    "nothing in the window is called {name:?}:\n{stands}"
                )
            }
            Self::Unable { name, stands } => {
                write!(formatter, "{name:?} does not take that now:\n{stands}")
            }
            Self::Unsettled => {
                formatter.write_str("the program was still stepping after ten thousand steps")
            }
        }
    }
}

impl Error for Missed {}

/// A program run with no window, and its window used as a hand uses it: see the
/// [module](self).
pub struct Tester<P: Program, W: Performer<P>, V> {
    running: Loop<P, W>,
    threads: Arc<Manual>,
    view: V,
}

impl<P, V> Tester<P, (), V>
where
    P: Program,
    (): Performer<P>,
    V: Fn(&P) -> Window<P::Message>,
{
    /// A program that asks for no effect, begun, with the function that draws its window.
    pub fn new(program: P, view: V) -> Self {
        Self::with(program, Vec::new(), (), view)
    }
}

impl<P, W, V> Tester<P, W, V>
where
    P: Program,
    W: Performer<P>,
    V: Fn(&P) -> Window<P::Message>,
{
    /// A program begun with the effects its making asked for and what performs them, with the
    /// function that draws its window. Work the performer spawns runs on the calling thread, in
    /// the order asked, each time the tester settles.
    pub fn with(program: P, effects: Vec<P::Effect>, performer: W, view: V) -> Self {
        let threads = Manual::new();
        let dispatcher: Arc<dyn pamba::Dispatcher> = threads.clone();
        let mut tester = Self {
            running: Loop::start(program, effects, performer, dispatcher),
            threads,
            view,
        };
        // A program that never settles at its start is found at the first act.
        let _ = tester.settle();
        tester
    }

    /// The program as its last step left it.
    pub fn program(&self) -> &P {
        self.running.program()
    }

    /// The window as the program now draws it, read by `read`.
    pub fn outline<T>(&self, read: impl FnOnce(&Outline<'_, P::Message>) -> T) -> T {
        let window = (self.view)(self.running.program());
        read(&Outline::of(&window))
    }

    /// The window as the program now draws it, printed as its outline.
    pub fn stands(&self) -> String {
        self.outline(|outline| outline.to_string())
    }

    /// Whether any words in the window contain `words`.
    pub fn says(&self, words: &str) -> bool {
        self.outline(|outline| outline.says(words))
    }

    /// What in the window a person could not use.
    pub fn problems(&self) -> Vec<Problem> {
        self.outline(|outline| outline.problems())
    }

    /// Steps `message` as something that happened to the program from outside, such as what a
    /// subscription tells, and settles.
    ///
    /// # Errors
    ///
    /// [`Missed::Unsettled`] where the program does not settle.
    pub fn tell(&mut self, message: P::Message) -> Result<(), Missed> {
        self.running.step(message);
        self.settle()
    }

    /// Runs what the performer spawned and takes what it sent, until nothing is left.
    ///
    /// # Errors
    ///
    /// [`Missed::Unsettled`] where the program does not settle.
    pub fn settle(&mut self) -> Result<(), Missed> {
        self.threads
            .settle(&mut self.running, MOST_STEPS)
            .map(|_| ())
            .map_err(|_| Missed::Unsettled)
    }

    /// Does to the thing called `name` what `act` makes of it, and steps the message that comes
    /// of it.
    fn act(
        &mut self,
        name: &str,
        act: impl FnOnce(&Thing<'_, P::Message>) -> Option<P::Message>,
    ) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        let outline = Outline::of(&window);
        let sent = match outline.find(name) {
            None => Err(Missed::NotThere {
                name: name.to_owned(),
                stands: outline.to_string(),
            }),
            Some(thing) => act(thing).ok_or_else(|| Missed::Unable {
                name: name.to_owned(),
                stands: outline.to_string(),
            }),
        };
        drop(outline);
        drop(window);
        self.running.step(sent?);
        self.settle()
    }

    /// Presses the thing called `name`, as a pointer, a finger, a key or a screen reader does.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it cannot be pressed now, or where the
    /// program does not settle after it.
    pub fn press(&mut self, name: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.press())
    }

    /// Makes the text of the field called `name` be `text`, as typing or pasting does.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no field is called so, where it tells of no text, or where the program
    /// does not settle after it.
    pub fn type_into(&mut self, name: &str, text: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.type_text(text))
    }

    /// Presses Enter in the field called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no field is called so, where Enter does nothing in it, or where the
    /// program does not settle after it.
    pub fn submit(&mut self, name: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.submit())
    }
}

impl<P: Program, W: Performer<P>, V> fmt::Debug for Tester<P, W, V> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Tester").finish_non_exhaustive()
    }
}
