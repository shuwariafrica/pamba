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
//!             text_field(&guests.name)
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
///
/// Its `Debug` is what it says, since that is what a case that returns it with `?` prints.
#[derive(Clone, PartialEq, Eq)]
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
    /// The thing called this stands behind a flyout, where a press only puts the flyout down:
    /// the case puts it down first, with [`escape`](Tester::escape). `stands` is the window's
    /// outline as it stood.
    Behind {
        /// The name the case gave.
        name: String,
        /// The window as it stood.
        stands: String,
    },
    /// More than one thing is called this, and a name alone does not say which the case
    /// means: the first would have been taken without a word. The case presses by the
    /// program's own id for the thing, with [`press_id`](Tester::press_id), or the program
    /// gives each a name of its own, which whoever hears the screen needs too. `stands` is the
    /// window's outline as it stood.
    Shared {
        /// The name the case gave.
        name: String,
        /// How many things are called so.
        times: usize,
        /// The window as it stood.
        stands: String,
    },
    /// The place called this says that what was carried onto it cannot stand there, and `why`
    /// is what it says beside her hand. `stands` is the window's outline as it stood.
    NotHere {
        /// What was carried, and onto what, as the case named them.
        name: String,
        /// What the place says of it.
        why: String,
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
            Self::Behind { name, stands } => {
                write!(
                    formatter,
                    "{name:?} stands behind a flyout, which Escape puts down first:\n{stands}"
                )
            }
            Self::Shared {
                name,
                times,
                stands,
            } => write!(
                formatter,
                "{times} things are called {name:?}, and the name alone does not say which: \
                 press by the thing's id, or give each a name of its own:\n{stands}"
            ),
            Self::NotHere { name, why, stands } => {
                write!(formatter, "{name:?} cannot stand there: {why}\n{stands}")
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
                "the keyboard stands on nothing that takes this. A case presses a thing first, \
                 or the program asks the keyboard somewhere: `app(..).begin_with(vec![focus(id)])` \
                 has a window open ready to be typed in, where otherwise the first thing in it \
                 holds the keyboard:\n{stands}"
            ),
        }
    }
}

impl fmt::Debug for Missed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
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
    /// Where the keyboard stood as each flyout or dialog that now stands opened, the first
    /// opened first: where it goes back as that one is put down.
    beneath: Vec<Keyboard>,
    announced: Vec<String>,
    shown: Vec<String>,
    clipboard: Option<String>,
    printed: Vec<String>,
    hidden: bool,
    ended: bool,
    notifications: Vec<crate::Notification>,
    sounds: Vec<crate::Sound>,
    /// The time it is in the window, where the case has set one.
    time: Option<std::time::SystemTime>,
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
            beneath: Vec::new(),
            announced: Vec::new(),
            shown: Vec::new(),
            clipboard: None,
            printed: Vec::new(),
            hidden: false,
            ended: false,
            notifications: Vec::new(),
            sounds: Vec::new(),
            time: None,
        };
        tester.heard(asked);
        // A program that never settles at its start is found at the first act.
        let _ = tester.settle();
        tester
    }

    /// From now it is `time` in the window, until it is set again: what tells time by itself,
    /// as [`elapsed`](crate::view::elapsed) and a [`Share`](crate::view::Share) of time do, is
    /// read as it stands then. With nothing set it is the computer's own time.
    ///
    /// ```
    /// use std::time::{Duration, SystemTime};
    ///
    /// use pamba_windows::test::Tester;
    /// use pamba_windows::view::elapsed;
    /// use pamba_windows::{Program, Window};
    ///
    /// struct Order {
    ///     sent: SystemTime,
    /// }
    ///
    /// impl Program for Order {
    ///     type Message = ();
    ///     type Effect = !;
    ///     type Subscription = !;
    ///     fn update(&mut self, _: ()) -> Vec<!> {
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// let sent = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    /// let mut order = Tester::new(Order { sent }, |order| {
    ///     Window::new(
    ///         "Order",
    ///         elapsed(order.sent, |waited| format!("{} min", waited.as_secs() / 60)),
    ///     )
    /// });
    /// order.set_time(sent + Duration::from_secs(420));
    /// assert!(order.says("7 min"));
    /// ```
    pub fn set_time(&mut self, time: std::time::SystemTime) {
        self.time = Some(time);
    }

    /// The program as its last step left it.
    pub fn program(&self) -> &P {
        self.running.program()
    }

    /// The window as the program now draws it, as a person meets it.
    pub fn outline(&self) -> Outline<P::Message> {
        // The drawing reads the time as the case has set it, and no other tester's does.
        crate::logic::moment::set(self.time);
        let outline = Outline::of(&(self.view)(self.running.program()));
        crate::logic::moment::set(None);
        outline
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
        let mut sent = None;
        for ask in asked {
            match ask {
                Request::Focus(id) => sent = Some(Keyboard::Asked { id, selected: true }),
                Request::ScrollTo(id) => self.shown.push(format!("{id:?}")),
                Request::Announce(words) => self.announced.push(words),
                Request::Copy { text, .. } => self.clipboard = Some(text),
                Request::Hide => self.hidden = true,
                Request::Show => self.hidden = false,
                Request::Quit => self.ended = true,
                Request::Notify(shown) => {
                    // One shown under a tag takes the place of the one before it.
                    if shown.tag.is_some() {
                        self.notifications.retain(|stands| stands.tag != shown.tag);
                    }
                    self.notifications.push(shown);
                }
                Request::Withdraw(tag) => self
                    .notifications
                    .retain(|stands| stands.tag.as_deref() != Some(tag.as_str())),
                Request::Sound(sound) => self.sounds.push(sound),
                // The time stands where the program said it is, until the case sets another.
                Request::TimeIs(now) => self.time = Some(now),
            }
        }
        self.printed.append(&mut ask::printed());
        let outline = self.outline();
        // A flyout or a dialog that opens takes the keyboard to the first thing in it that
        // holds it, and one that is put down gives it back to where it stood before.
        let standing = outline.standing();
        while self.beneath.len() > standing {
            if let Some(before) = self.beneath.pop() {
                self.keyboard = before;
            }
        }
        while self.beneath.len() < standing {
            self.beneath
                .push(std::mem::replace(&mut self.keyboard, Keyboard::Nowhere));
            if let Some(first) = outline.first_in_front() {
                self.keyboard = Keyboard::Pressed {
                    id: first.id.clone(),
                    role: first.role,
                    name: first.name.clone(),
                };
            }
        }
        // What the step asked for stands over both: an ask is for the drawing that follows
        // it, and one the drawing gives to nothing is lost.
        if let Some(sent) = sent {
            self.keyboard = sent;
        }
        if let Keyboard::Asked { id, .. } = &self.keyboard
            && outline.keyboard_at(id).is_none()
        {
            self.keyboard = Keyboard::Unreached(format!("{id:?}"));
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

    /// The sounds the program has had Windows play through [`sound`](crate::sound), in order,
    /// since it began.
    pub fn sounds(&self) -> &[crate::Sound] {
        &self.sounds
    }

    /// The notifications of the program's that stand in Windows' notification centre, the
    /// oldest first: those it has had Windows show, apart from any she pressed, any that a
    /// later one of the same [tag](crate::Notification::tag) took the place of, and any the
    /// program [took back](crate::withdraw).
    pub fn notifications(&self) -> &[crate::Notification] {
        &self.notifications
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

    /// Presses the notification Windows last showed for the program, which goes from the
    /// notification centre. A window that takes no press of one is shown.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where no notification stands, and [`Missed::Unsettled`].
    pub fn press_notification(&mut self) -> Result<(), Missed> {
        let Some(pressed) = self.notifications.pop() else {
            return Err(Missed::Unable {
                name: "a notification".to_owned(),
                stands: self.stands(),
            });
        };
        self.notification_pressed(pressed.carried)
    }

    /// Presses the button called `words` on the latest notification that has one, which goes
    /// from the notification centre.
    ///
    /// # Errors
    ///
    /// [`Missed::NotThere`] where no notification that stands has such a button, and
    /// [`Missed::Unsettled`].
    pub fn press_notification_button(&mut self, words: &str) -> Result<(), Missed> {
        let has = |shown: &crate::Notification| shown.buttons.iter().any(|(said, _)| said == words);
        let Some(at) = self.notifications.iter().rposition(has) else {
            return Err(Missed::NotThere {
                name: words.to_owned(),
                stands: self.stands(),
            });
        };
        let pressed = self.notifications.remove(at);
        let carried = pressed
            .buttons
            .into_iter()
            .find(|(said, _)| said == words)
            .map_or_else(String::new, |(_, carried)| carried);
        self.notification_pressed(carried)
    }

    /// Steps what the window makes of a notification's press that carries `carried`, or shows
    /// the window where it makes nothing of one.
    fn notification_pressed(&mut self, carried: String) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        let Some(sent) = window.notification.as_ref().map(|sends| sends(carried)) else {
            self.hidden = false;
            return Ok(());
        };
        drop(window);
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Takes the task called `words` from the list at the program's button on the taskbar.
    ///
    /// # Errors
    ///
    /// [`Missed::NotThere`] where the window gives no such task, and [`Missed::Unsettled`].
    pub fn take_task(&mut self, words: &str) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        let carried = window
            .tasks
            .iter()
            .find(|(_, said)| &**said == words)
            .map(|(carried, _)| carried.to_string());
        let sent = carried
            .zip(window.task.as_ref())
            .map(|(carried, sends)| sends(carried))
            .ok_or_else(|| Missed::NotThere {
                name: words.to_owned(),
                stands: Outline::of(&window).to_string(),
            });
        drop(window);
        let sent = sent?;
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// Starts the program again while it runs, with `given` as the words of that start. A
    /// window that takes no later start is shown.
    ///
    /// # Errors
    ///
    /// [`Missed::Unsettled`] where the program does not settle after it.
    pub fn launch(&mut self, given: &[&str]) -> Result<(), Missed> {
        let window = (self.view)(self.running.program());
        let given: Vec<String> = given.iter().map(|&word| word.to_owned()).collect();
        let Some(sent) = window.launch.as_ref().map(|sends| sends(given)) else {
            self.hidden = false;
            return Ok(());
        };
        drop(window);
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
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
    ///         text_field(&till.amount)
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

    /// Presses Escape: puts down the flyout or the dialog that stands in front, as a press
    /// outside a flyout also does.
    ///
    /// # Errors
    ///
    /// [`Missed::Unable`] where neither stands, and [`Missed::Unsettled`].
    pub fn escape(&mut self) -> Result<(), Missed> {
        let outline = self.outline();
        let sent = outline
            .in_front()
            .and_then(Thing::dismiss)
            .ok_or_else(|| Missed::Unable {
                name: "Escape".to_owned(),
                stands: outline.to_string(),
            });
        drop(outline);
        let sent = sent?;
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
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
            Some(_) if outline.called(name) > 1 => Err(Missed::Shared {
                name: name.to_owned(),
                times: outline.called(name),
                stands: outline.to_string(),
            }),
            Some(thing) if thing.behind => Err(Missed::Behind {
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

    /// Presses the thing the program calls `id`, with [`id`](crate::view::Element::id): what
    /// a case presses where several things share a name.
    ///
    /// ```
    /// use pamba_windows::test::{Missed, Tester};
    /// use pamba_windows::view::{Element as _, button, column, each, text};
    /// use pamba_windows::{Program, Window};
    ///
    /// // What a cook reads at a grill: two plates of ribs for one table, one without chilli.
    /// struct Grill {
    ///     plates: Vec<(u32, &'static str)>,
    /// }
    ///
    /// #[derive(Clone)]
    /// struct Up(u32);
    ///
    /// #[derive(Debug, PartialEq, Eq, Hash)]
    /// struct Plate(u32);
    ///
    /// impl Program for Grill {
    ///     type Message = Up;
    ///     type Effect = !;
    ///     type Subscription = !;
    ///
    ///     fn update(&mut self, Up(number): Up) -> Vec<!> {
    ///         self.plates.retain(|(plate, _)| *plate != number);
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// fn view(grill: &Grill) -> Window<Up> {
    ///     Window::new(
    ///         "Grill",
    ///         column(each(grill.plates.iter().map(|(number, wants)| {
    ///             button(column((text("Beef ribs"), text(*wants).strong())))
    ///                 .name("Beef ribs is up, table 4")
    ///                 .on_press(Up(*number))
    ///                 .id(Plate(*number))
    ///                 .key(*number)
    ///         }))),
    ///     )
    /// }
    ///
    /// let plates = vec![(1, "As it comes"), (2, "No chilli")];
    /// let mut grill = Tester::new(Grill { plates }, view);
    /// // The name says what a press does, and what stands on each plate is still said.
    /// assert!(grill.says("No chilli"));
    /// // Two things share the name: a press by it is refused, and by the plate's id it is hers.
    /// assert!(matches!(
    ///     grill.press("Beef ribs is up, table 4"),
    ///     Err(Missed::Shared { times: 2, .. })
    /// ));
    /// grill.press_id(Plate(2))?;
    /// assert!(grill.says("As it comes") && !grill.says("No chilli"));
    /// # Ok::<(), Missed>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Missed`] where the drawing gives the id to nothing, where the thing cannot be pressed
    /// now, or where the program does not settle after it.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "an id is given here as it is given to `focus` and to `id`: as itself"
    )]
    pub fn press_id<T: std::hash::Hash + Eq + fmt::Debug + 'static>(
        &mut self,
        id: T,
    ) -> Result<(), Missed> {
        let outline = self.outline();
        let said = format!("{id:?}");
        let sent = match outline.find_id(&id) {
            None => Err(Missed::NotThere {
                name: said,
                stands: outline.to_string(),
            }),
            Some(thing) if thing.behind => Err(Missed::Behind {
                name: said,
                stands: outline.to_string(),
            }),
            Some(thing) => thing.press().ok_or_else(|| Missed::Unable {
                name: said,
                stands: outline.to_string(),
            }),
        };
        let pressed = outline
            .find_id(&id)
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

    /// Stands the scene called `name` in the room `view`, as its window does when it first
    /// stands and whenever it changes size: the scene is told its room and its measure there.
    /// A case of a scene whose things say more the larger they stand gives it a room first.
    ///
    /// # Errors
    ///
    /// [`Missed`] where no scene is called so or it does not ask to be told, or where the
    /// program does not settle after it.
    pub fn stand_in(&mut self, name: &str, view: crate::view::SceneView) -> Result<(), Missed> {
        self.act(name, |thing| thing.stands_in(view))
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

    /// Brings a mouse over the thing called `name` (`over`), or takes it away from it.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it is not told of a pointer over it, or
    /// where the program does not settle.
    pub fn point(&mut self, name: &str, over: bool) -> Result<(), Missed> {
        self.act(name, |thing| thing.pointed(over))
    }

    /// Lays the thing called `name` out `wide` across and `high` down, as Windows would on
    /// drawing it: a test has no layout, so it says what size the thing came out at.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it is not told the size it is drawn at, or
    /// where the program does not settle.
    pub fn sized(&mut self, name: &str, wide: f64, high: f64) -> Result<(), Missed> {
        self.act(name, |thing| thing.sized(wide, high))
    }

    /// Takes hold of the thing called `from`, carries it onto the thing called `onto` and lets
    /// go.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called by either name, where `from` is not carried or
    /// `onto` does not take what it carries, or where the program does not settle.
    pub fn carry(&mut self, from: &str, onto: &str) -> Result<(), Missed> {
        self.carry_to(from, onto, crate::view::Landed::default())
    }

    /// Takes hold of the thing called `from`, carries it onto the thing called `onto` and lets
    /// go at `landed`, a place in `onto`'s own measure: effective pixels from its top left
    /// corner, and for a plan its units.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called by either name, where `from` is not carried or
    /// `onto` does not take what it carries there, where `onto` says that it cannot stand
    /// there ([`Missed::NotHere`], with why), or where the program does not settle.
    pub fn carry_to(
        &mut self,
        from: &str,
        onto: &str,
        landed: crate::view::Landed,
    ) -> Result<(), Missed> {
        let answer = self.carried_over(from, onto, landed)?;
        let named = || format!("{from} onto {onto}");
        if answer.refuses() {
            return Err(Missed::NotHere {
                name: named(),
                why: answer.said().unwrap_or_default().to_owned(),
                stands: self.outline().to_string(),
            });
        }
        let sent = answer.message.ok_or_else(|| Missed::Unable {
            name: named(),
            stands: self.outline().to_string(),
        })?;
        let ((), asked) = ask::hearing(|| self.running.step(sent));
        self.heard(asked);
        self.settle()
    }

    /// What the thing called `onto` answers while the thing called `from` is carried over it
    /// with its top left corner at `landed`, before she lets go: where it would stand, what
    /// is said beside her hand, or why not here. Nothing is sent to the program.
    ///
    /// ```
    /// use pamba_windows::test::Tester;
    /// use pamba_windows::view::{Answer, Element as _, Landed, button, plan};
    /// use pamba_windows::{Program, Window};
    ///
    /// struct Day;
    /// impl Program for Day {
    ///     type Message = f64;
    ///     type Effect = !;
    ///     type Subscription = !;
    ///     fn update(&mut self, _: f64) -> Vec<!> {
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// // A day that is shut from one o'clock.
    /// fn day(_: &Day) -> Window<f64> {
    ///     let visit = button("Asha").carries(1_u8).frame(9.0, 0.0, 1.0, 1.0);
    ///     Window::new(
    ///         "Day",
    ///         plan(visit)
    ///             .accepts_at(|_: &u8, landed: Landed| {
    ///                 let hour = landed.corner.0.round();
    ///                 if hour >= 13.0 {
    ///                     Answer::not_here("Shut from 13:00")
    ///                 } else {
    ///                     Answer::takes(hour).stands(hour, 0.0, 1.0, 1.0).says(format!("{hour}:00"))
    ///                 }
    ///             })
    ///             .name("The day"),
    ///     )
    /// }
    ///
    /// let tester = Tester::new(Day, day);
    /// let over = tester.carried_over("Asha", "The day", Landed::at(10.8, 0.0))?;
    /// assert_eq!(over.said(), Some("11:00"));
    /// assert_eq!(over.room(), Some((11.0, 0.0, 1.0, 1.0)));
    /// assert!(tester.carried_over("Asha", "The day", Landed::at(14.0, 0.0))?.refuses());
    /// # Ok::<(), pamba_windows::test::Missed>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called by either name, or where `from` is not carried or
    /// `onto` takes nothing.
    pub fn carried_over(
        &self,
        from: &str,
        onto: &str,
        landed: crate::view::Landed,
    ) -> Result<crate::view::Answer<P::Message>, Missed> {
        let outline = self.outline();
        let missing = |name: &str| Missed::NotThere {
            name: name.to_owned(),
            stands: outline.to_string(),
        };
        let carried = outline.find(from).ok_or_else(|| missing(from))?;
        let target = outline.find(onto).ok_or_else(|| missing(onto))?;
        carried
            .carried_over(target, landed)
            .ok_or_else(|| Missed::Unable {
                name: format!("{from} onto {onto}"),
                stands: outline.to_string(),
            })
    }

    /// Brings `files` to the thing called `name` from outside the program, as a drop of them
    /// on it from another program does, and a paste of them with the keyboard in it.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it takes no files, or where the program
    /// does not settle.
    pub fn drop_files<F: Into<std::path::PathBuf>>(
        &mut self,
        name: &str,
        files: impl IntoIterator<Item = F>,
    ) -> Result<(), Missed> {
        let files: Vec<std::path::PathBuf> = files.into_iter().map(Into::into).collect();
        self.act(name, move |thing| thing.give_files(files))
    }

    /// Brings `words` to the thing called `name` from outside the program, as a drop of them
    /// on it from another program does, and a paste of them with the keyboard in it.
    ///
    /// # Errors
    ///
    /// [`Missed`] where nothing is called so, where it takes no words, or where the program
    /// does not settle.
    pub fn drop_text(&mut self, name: &str, words: &str) -> Result<(), Missed> {
        self.act(name, |thing| thing.give_text(words))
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
