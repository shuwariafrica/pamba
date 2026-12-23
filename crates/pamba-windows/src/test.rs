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

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use pamba::{Loop, Manual, Performer, Program};

use crate::outline::{Outline, Problem, Role, Thing};
use crate::request::{self as ask, ByWindow, Request};
use crate::view::Id;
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
    /// The keyboard stands on nothing that takes what the case typed. `asked` is what the
    /// program last asked the keyboard to that the window did not draw, where that is why.
    /// `stands` is the window's outline as it stood.
    NoKeyboard {
        /// What the program asked the keyboard to and the drawing gave to nothing.
        asked: Option<String>,
        /// The window as it stood.
        stands: String,
    },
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
            Self::NoKeyboard {
                asked: Some(asked),
                stands,
            } => write!(
                formatter,
                "the program asked the keyboard to {asked}, which the window does not draw:\n{stands}"
            ),
            Self::NoKeyboard {
                asked: None,
                stands,
            } => write!(
                formatter,
                "the keyboard stands on nothing that takes this:\n{stands}"
            ),
        }
    }
}

impl Error for Missed {}

/// A program run with no window, and its window used as a hand uses it: see the
/// [module](self).
pub struct Tester<P: Program, W: Performer<P> = ByWindow> {
    running: Loop<P, W>,
    threads: Arc<Manual>,
    view: Draws<P>,
    keyboard: Keyboard,
    announced: Vec<String>,
    shown: Vec<String>,
    clipboard: Option<String>,
    printed: Vec<String>,
    hidden: bool,
    ended: bool,
    notices: Vec<(String, String)>,
}

/// What draws a program's window.
type Draws<P> = Box<dyn Fn(&P) -> Window<<P as Program>::Message>>;

/// Where the keyboard stands in a tester's window.
#[derive(Clone, Debug, Default)]
enum Keyboard {
    /// On nothing the tester knows of: where a window stands as it opens.
    #[default]
    Nowhere,
    /// Where the program asked it, at the thing called so or the first inside it that takes it.
    /// `selected` says that a field there holds its text selected, so that typing replaces it.
    Asked { id: Id, selected: bool },
    /// On the thing she pressed, known by its id where it has one and else by its kind and name.
    Pressed {
        id: Option<Id>,
        role: Role,
        name: String,
    },
    /// The program asked it to something the drawing gave to nothing.
    Unreached(String),
}

impl<P> Tester<P>
where
    P: Program,
    P::Message: 'static,
    ByWindow: Performer<P>,
{
    /// A program whose effects the window performs by itself, begun, with the function that
    /// draws its window: [`app(program, view).test()`](crate::App::test).
    pub fn new(program: P, view: impl Fn(&P) -> Window<P::Message> + 'static) -> Self {
        Self::begun(program, Vec::new(), ByWindow, view)
    }
}

impl<P, W> Tester<P, W>
where
    P: Program,
    P::Message: 'static,
    W: Performer<P>,
{
    /// A program begun with the effects its making asked for and what performs them, with the
    /// function that draws its window. Work the performer spawns runs on the calling thread, in
    /// the order asked, each time the tester settles.
    pub(crate) fn begun(
        program: P,
        effects: Vec<P::Effect>,
        performer: W,
        view: impl Fn(&P) -> Window<P::Message> + 'static,
    ) -> Self {
        let threads = Manual::new();
        let dispatcher: Arc<dyn pamba::Dispatcher> = threads.clone();
        // What the effects of its making ask of the window is heard as any step's is.
        let (running, asked) =
            ask::hearing(|| Loop::start(program, effects, performer, dispatcher));
        let mut tester = Self {
            running,
            threads,
            view: Box::new(view),
            keyboard: Keyboard::Nowhere,
            announced: Vec::new(),
            shown: Vec::new(),
            clipboard: None,
            printed: Vec::new(),
            hidden: false,
            ended: false,
            notices: Vec::new(),
        };
        tester.heard(asked);
        // A program that never settles at its start is found at the first act.
        let _ = tester.settle();
        tester
    }

    /// The program as its last step left it.
    pub fn program(&self) -> &P {
        self.running.program()
    }

    /// The window as the program now draws it, as a person meets it.
    pub fn outline(&self) -> Outline<P::Message> {
        Outline::of(&(self.view)(self.running.program()))
    }

    /// The window as the program now draws it, printed as its outline.
    pub fn stands(&self) -> String {
        self.outline().to_string()
    }

    /// Whether any words in the window contain `words`.
    pub fn says(&self, words: &str) -> bool {
        self.outline().says(words)
    }

    /// What in the window a person could not use.
    pub fn problems(&self) -> Vec<Problem> {
        self.outline().problems()
    }

    /// Steps `message` as something that happened to the program from outside, such as what a
    /// subscription tells, and settles.
    ///
    /// # Errors
    ///
    /// [`Missed::Unsettled`] where the program does not settle.
    pub fn tell(&mut self, message: P::Message) -> Result<(), Missed> {
        let ((), asked) = ask::hearing(|| self.running.step(message));
        self.heard(asked);
        self.settle()
    }

    /// Takes what a step asked of the window: the keyboard goes where it was last asked, and
    /// what was said and brought into sight is kept for the case to read.
    fn heard(&mut self, asked: Vec<Request>) {
        for ask in asked {
            match ask {
                Request::Focus(id) => {
                    self.keyboard = Keyboard::Asked { id, selected: true };
                }
                Request::ScrollTo(id) => self.shown.push(format!("{id:?}")),
                Request::Announce(words) => self.announced.push(words),
                Request::Copy { text, .. } => self.clipboard = Some(text),
                Request::Hide => self.hidden = true,
                Request::Show => self.hidden = false,
                Request::Quit => self.ended = true,
                Request::Notify { title, words } => self.notices.push((title, words)),
            }
        }
        self.printed.append(&mut ask::printed());
        // An ask is for the drawing that follows it: one the drawing gives to nothing is lost.
        if let Keyboard::Asked { id, .. } = &self.keyboard {
            let drawn = self.outline().keyboard_at(id).is_some();
            if !drawn {
                self.keyboard = Keyboard::Unreached(format!("{id:?}"));
            }
        }
    }

    /// What a screen reader was told through [`announce`](crate::announce), in order, since the
    /// program began.
    pub fn announced(&self) -> &[String] {
        &self.announced
    }

    /// Whether the program has taken its window from the screen with [`hide`](crate::hide) and
    /// not shown it again.
    pub const fn hidden(&self) -> bool {
        self.hidden
    }

    /// Whether the program has ended, by [`quit`](crate::quit) or by her closing a window that
    /// takes no closing.
    pub const fn ended(&self) -> bool {
        self.ended
    }

    /// The notices the program has had Windows show through [`notify`](crate::notify), each
    /// with its title and its words, in order.
    pub fn notices(&self) -> &[(String, String)] {
        &self.notices
    }

    /// Does what the window draws for something around it, and steps the message of it.
    fn around(
        &mut self,
        what: &str,
        of: impl FnOnce(&Window<P::Message>) -> Option<P::Message>,
    ) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        let sent = of(&window).ok_or_else(|| Missed::Unable {
            name: what.to_owned(),
            stands: Outline::of(&window).to_string(),
        })?;
        drop(window);
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Asks the window to close, as its cross, Alt+F4 and the taskbar do. A window that takes
    /// no closing ends the program.
    ///
    /// # Errors
    ///
    /// [`Missed::Unsettled`] where the program does not settle after it.
    pub fn close_window(&mut self) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        if window.close.is_none() {
            self.ended = true;
            return Ok(());
        }
        drop(window);
        self.around("the window's closing", |window| {
            window.close.as_ref().map(|close| close())
        })
    }

    /// Presses the program's icon beside the clock. An icon with nothing said of its press
    /// shows the window.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where the window gives no icon, and [`Missed::Unsettled`].
    pub fn press_tray(&mut self) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        if window
            .tray
            .as_ref()
            .is_some_and(|tray| tray.press.is_none())
        {
            self.hidden = false;
            return Ok(());
        }
        drop(window);
        self.around("the icon beside the clock", |window| {
            window
                .tray
                .as_ref()
                .and_then(|tray| tray.press.as_ref().map(|press| press()))
        })
    }

    /// Takes the act called `act` from the menu of the program's icon beside the clock.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where the window gives no icon or its menu does not offer `act` now,
    /// and [`Missed::Unsettled`].
    pub fn take_from_tray(&mut self, act: &str) -> Result<(), Missed> {
        self.around(act, |window| {
            window.tray.as_ref().and_then(|tray| tray.menu.taken(act))
        })
    }

    /// Presses the notice Windows last showed for the program.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where no notice was shown or the window takes no press of one, and
    /// [`Missed::Unsettled`].
    pub fn press_notice(&mut self) -> Result<(), Missed> {
        if self.notices.is_empty() {
            return Err(Missed::Unable {
                name: "a notice".to_owned(),
                stands: self.stands(),
            });
        }
        self.around("a notice", |window| {
            window.notice.as_ref().map(|notice| notice())
        })
    }

    /// The documents the program has asked to be printed through [`print`](crate::print), each
    /// as its id prints, in order. Nothing is printed in a case: each ask is answered as printed.
    pub fn printed(&self) -> &[String] {
        &self.printed
    }

    /// What the program last put on the clipboard through [`copy`](crate::copy) or
    /// [`copy_private`](crate::copy_private).
    pub fn clipboard(&self) -> Option<&str> {
        self.clipboard.as_deref()
    }

    /// What the program asked to be brought into sight through
    /// [`scroll_to`](crate::scroll_to), each as its id prints, in order.
    pub fn brought_into_sight(&self) -> &[String] {
        &self.shown
    }

    /// The name of the thing the keyboard stands on, where it stands on anything the window
    /// draws.
    pub fn focused(&self) -> Option<String> {
        Self::held(&self.outline(), &self.keyboard).map(|thing| thing.name.clone())
    }

    /// The thing of `outline` the keyboard stands on.
    fn held<'o>(
        outline: &'o Outline<P::Message>,
        keyboard: &Keyboard,
    ) -> Option<&'o Thing<P::Message>> {
        match keyboard {
            Keyboard::Nowhere | Keyboard::Unreached(_) => None,
            Keyboard::Asked { id, .. } | Keyboard::Pressed { id: Some(id), .. } => {
                outline.keyboard_at(id)
            }
            Keyboard::Pressed {
                id: None,
                role,
                name,
            } => outline
                .things()
                .iter()
                .find(|thing| thing.role == *role && thing.name == *name && thing.takes_keyboard()),
        }
    }

    /// Does to the thing the keyboard stands on what `act` makes of it, and steps the message
    /// that comes of it.
    fn at_keyboard(
        &mut self,
        act: impl FnOnce(&Thing<P::Message>, bool) -> Option<P::Message>,
    ) -> Result<(), Missed> {
        let outline = self.outline();
        let selected = matches!(self.keyboard, Keyboard::Asked { selected: true, .. });
        let sent = Self::held(&outline, &self.keyboard)
            .and_then(|thing| act(thing, selected))
            .ok_or_else(|| Missed::NoKeyboard {
                asked: match &self.keyboard {
                    Keyboard::Unreached(asked) => Some(asked.clone()),
                    _ => None,
                },
                stands: outline.to_string(),
            });
        drop(outline);
        let sent = sent?;
        // What she typed stands in the field: what she types next follows it.
        if let Keyboard::Asked { selected, .. } = &mut self.keyboard {
            *selected = false;
        }
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Types `text` where the keyboard stands, as her hand does without looking: into the field
    /// the program sent the keyboard to, or the one she last pressed. Where the program's ask
    /// brought the keyboard to a field, what it held is replaced, as Windows holds such a
    /// field's text selected; typed on, the text follows what stands.
    ///
    /// ```
    /// use pamba_windows::test::{Missed, Tester};
    /// use pamba_windows::view::{Element as _, button, column, text_field};
    /// use pamba_windows::{Program, Request, Window, focus};
    ///
    /// #[derive(Default)]
    /// struct Till {
    ///     paying: bool,
    ///     amount: String,
    ///     taken: Vec<String>,
    /// }
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Pay,
    ///     Amount(String),
    ///     Take,
    /// }
    ///
    /// #[derive(Debug, PartialEq, Eq, Hash)]
    /// struct Amount;
    ///
    /// impl Program for Till {
    ///     type Message = Message;
    ///     type Effect = Request;
    ///     type Subscription = !;
    ///
    ///     fn update(&mut self, message: Message) -> Vec<Request> {
    ///         match message {
    ///             Message::Pay => {
    ///                 self.paying = true;
    ///                 return vec![focus(Amount)];
    ///             }
    ///             Message::Amount(amount) => self.amount = amount,
    ///             Message::Take => {
    ///                 self.taken.push(std::mem::take(&mut self.amount));
    ///                 self.paying = false;
    ///             }
    ///         }
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// fn view(till: &Till) -> Window<Message> {
    ///     let paying = till.paying.then(|| {
    ///         text_field(till.amount.as_str())
    ///             .label("Amount")
    ///             .on_change(Message::Amount)
    ///             .on_submit(Message::Take)
    ///             .id(Amount)
    ///     });
    ///     Window::new("Till", column((button("Pay").on_press(Message::Pay), paying)))
    /// }
    ///
    /// let mut till = Tester::new(Till::default(), view);
    /// // Typed before anything was pressed, the figure has nowhere to go.
    /// assert!(matches!(till.type_text("500"), Err(Missed::NoKeyboard { .. })));
    ///
    /// // "Pay", then the figure and Enter without looking: the program sent the keyboard there.
    /// till.press("Pay")?;
    /// assert_eq!(till.focused().as_deref(), Some("Amount"));
    /// till.type_text("500")?;
    /// till.enter()?;
    /// assert_eq!(till.program().taken, ["500"]);
    /// # Ok::<(), Missed>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Missed::NoKeyboard`] where the keyboard stands on nothing that takes typing, which says
    /// what the program asked it to where the drawing gave that to nothing; and
    /// [`Missed::Unsettled`].
    pub fn type_text(&mut self, text: &str) -> Result<(), Missed> {
        self.at_keyboard(|thing, selected| {
            let stood = thing.value.as_deref().unwrap_or_default();
            let typed = if selected {
                text.to_owned()
            } else {
                format!("{stood}{text}")
            };
            thing.type_text(typed)
        })
    }

    /// Presses Enter where the keyboard stands: a field's own press, or the press of a button.
    ///
    /// # Errors
    ///
    /// [`Missed::NoKeyboard`] where the keyboard stands on nothing Enter does anything to, and
    /// [`Missed::Unsettled`].
    pub fn enter(&mut self) -> Result<(), Missed> {
        self.at_keyboard(|thing, _| match thing.role {
            Role::TextField => thing.submit(),
            _ => thing.press(),
        })
    }

    /// Runs what the performer spawned and takes what it sent, until nothing is left.
    ///
    /// # Errors
    ///
    /// [`Missed::Unsettled`] where the program does not settle.
    pub fn settle(&mut self) -> Result<(), Missed> {
        let (settled, asked) = ask::hearing(|| self.threads.settle(&mut self.running, MOST_STEPS));
        self.heard(asked);
        settled.map(|_| ()).map_err(|_| Missed::Unsettled)
    }

    /// Does to the thing called `name` what `act` makes of it, and steps the message that comes
    /// of it.
    fn act(
        &mut self,
        name: &str,
        act: impl FnOnce(&Thing<P::Message>) -> Option<P::Message>,
    ) -> Result<(), Missed> {
        let outline = self.outline();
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
        // A press brings the keyboard to what was pressed, where it takes the keyboard.
        let pressed = outline
            .find(name)
            .filter(|thing| thing.takes_keyboard())
            .map(|thing| Keyboard::Pressed {
                id: thing.id.clone(),
                role: thing.role,
                name: thing.name.clone(),
            });
        drop(outline);
        let sent = sent?;
        if let Some(pressed) = pressed {
            self.keyboard = pressed;
        }
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Presses the thing called `name`, as a pointer, a finger, a key or a screen reader does.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it cannot be pressed now, or where the
    /// program does not settle after it.
    pub fn press(&mut self, name: &str) -> Result<(), Missed> {
        self.act(name, Thing::press)
    }

    /// Presses the field called `name` and makes its text be `text`, as a pointer's press on it
    /// and typing or pasting does. A case that holds where the program sends the keyboard types
    /// with [`type_text`](Self::type_text), which goes to whatever has it.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no field is called so, where it tells of no text, or where the program
    /// does not settle after it.
    pub fn type_into(&mut self, name: &str, text: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.type_text(text))
    }

    /// Chooses the option whose words are `option` in the choice called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no choice is called so, where it offers no such option or cannot be
    /// changed now, or where the program does not settle after it.
    pub fn choose(&mut self, name: &str, option: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.choose(option))
    }

    /// Closes the tab whose words are `option` in the tabs called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no tabs are called so, where they hold no such tab or tabs cannot be
    /// closed, or where the program does not settle after it.
    pub fn close(&mut self, name: &str, option: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.close(option))
    }

    /// Picks `day` in the date field called `name`, or clears it with none.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no date field is called so, where it cannot be changed now, or where
    /// the program does not settle after it.
    pub fn set_date(&mut self, name: &str, day: Option<crate::view::Date>) -> Result<(), Missed> {
        self.act(name, |thing| thing.set_date(day))
    }

    /// Makes the number field called `name` hold `number`, or nothing with none.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no number field is called so, where it cannot be changed now, or where
    /// the program does not settle after it.
    pub fn set_number(&mut self, name: &str, number: Option<f64>) -> Result<(), Missed> {
        self.act(name, |thing| thing.set_number(number))
    }

    /// Moves the slider called `name` to `value`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no slider is called so, where it cannot be moved now, or where the
    /// program does not settle after it.
    pub fn slide(&mut self, name: &str, value: f64) -> Result<(), Missed> {
        self.act(name, |thing| thing.slide(value))
    }

    /// Takes the act called `act` from the menu of the thing called `name`, as a right press on
    /// it and a press on the act does. An act inside another's list is called by both with
    /// ` > ` between.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called `name`, where its menu does not offer `act` now, or
    /// where the program does not settle after it.
    pub fn take(&mut self, name: &str, act: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.take(act))
    }

    /// Presses the row at `at` of the list called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no list is called so, where its rows are not pressed or it has no such
    /// row, or where the program does not settle after it.
    pub fn press_row(&mut self, name: &str, at: usize) -> Result<(), Missed> {
        self.act(name, |thing| thing.press_row(at))
    }

    /// Chooses the rows of `chosen`, and no others, in the list called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no list is called so, where she chooses no rows in it, or where the
    /// program does not settle after it.
    pub fn select(
        &mut self,
        name: &str,
        chosen: impl IntoIterator<Item = usize>,
    ) -> Result<(), Missed> {
        let chosen: crate::view::Selection = chosen.into_iter().collect();
        self.act(name, |thing| thing.select(&chosen))
    }

    /// Opens the first chosen row of the list called `name`, as Enter or a double press does.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no list is called so, where no row is chosen or rows are not opened, or
    /// where the program does not settle after it.
    pub fn open(&mut self, name: &str) -> Result<(), Missed> {
        self.act(name, Thing::open)
    }

    /// What Ctrl+C copies from the list called `name`: the lines of its chosen rows.
    pub fn copied(&self, name: &str) -> Option<String> {
        self.outline().find(name).and_then(Thing::copied)
    }

    /// Takes hold of the thing called `name`, moves it `by` so far to the right and down, in
    /// effective pixels, and lets go.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it is not moved by hand, or where the
    /// program does not settle.
    pub fn drag(&mut self, name: &str, by: (f64, f64)) -> Result<(), Missed> {
        let outline = self.outline();
        let Some(thing) = outline.find(name) else {
            return Err(Missed::NotThere {
                name: name.to_owned(),
                stands: outline.to_string(),
            });
        };
        let sent = thing.drag(by).ok_or_else(|| Missed::Unable {
            name: name.to_owned(),
            stands: outline.to_string(),
        })?;
        for message in sent {
            let ((), asked) = ask::hearing(|| self.running.step(message));
            self.heard(asked);
        }
        self.settle()
    }

    /// Brings the keyboard into the thing called `name` from outside it, as Tab or a press on
    /// something inside it does. A view is found by a case where it has a
    /// [name](crate::view::Element::name).
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it is not told of the keyboard's coming,
    /// or where the program does not settle.
    pub fn focus_in(&mut self, name: &str) -> Result<(), Missed> {
        self.act(name, Thing::focus_in)
    }

    /// Takes hold of the thing called `from`, carries it onto the thing called `onto` and lets
    /// go.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called by either name, where `from` is not carried or
    /// `onto` does not take what it carries, or where the program does not settle.
    pub fn carry(&mut self, from: &str, onto: &str) -> Result<(), Missed> {
        let outline = self.outline();
        let missing = |name: &str| Missed::NotThere {
            name: name.to_owned(),
            stands: outline.to_string(),
        };
        let carried = outline.find(from).ok_or_else(|| missing(from))?;
        let target = outline.find(onto).ok_or_else(|| missing(onto))?;
        let sent = carried.carry_onto(target).ok_or_else(|| Missed::Unable {
            name: format!("{from} onto {onto}"),
            stands: outline.to_string(),
        })?;
        drop(outline);
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Does `act` in the window as it now stands, as a model that was handed the window's
    /// [outline](Self::outline) would: each message the act comes to is stepped.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where the window has no such thing or it does not take the act now,
    /// and [`Missed::Unsettled`].
    pub fn perform(&mut self, act: &crate::Act) -> Result<(), Missed> {
        let outline = self.outline();
        let sent = outline.perform(act);
        if sent.is_empty() {
            return Err(Missed::Unable {
                name: act.to_json(),
                stands: outline.to_string(),
            });
        }
        drop(outline);
        for message in sent {
            let ((), asked) = ask::hearing(|| self.running.step(message));
            self.heard(asked);
        }
        self.settle()
    }

    /// Strikes `shortcut` with the keyboard on the thing called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it does not answer that key, or where the
    /// program does not settle.
    pub fn strike_on(&mut self, name: &str, shortcut: crate::view::Shortcut) -> Result<(), Missed> {
        self.act(name, |thing| thing.strike(shortcut))
    }

    /// Strikes a key the window answers wherever the keyboard stands in it.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where the window does not answer `shortcut`, and
    /// [`Missed::Unsettled`].
    pub fn strike(&mut self, shortcut: crate::view::Shortcut) -> Result<(), Missed> {
        let outline = self.outline();
        let sent = outline.strike(shortcut).ok_or_else(|| Missed::Unable {
            name: shortcut.to_string(),
            stands: outline.to_string(),
        })?;
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Presses Enter in the field called `name`.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no field is called so, where Enter does nothing in it, or where the
    /// program does not settle after it.
    pub fn submit(&mut self, name: &str) -> Result<(), Missed> {
        self.act(name, Thing::submit)
    }
}

impl<P: Program, W: Performer<P>> fmt::Debug for Tester<P, W> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Tester").finish_non_exhaustive()
    }
}
