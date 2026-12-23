//! A program run in its window.

use std::error::Error;
use std::fmt;

use pamba::{Performer, Program};

use crate::window::Window;

/// Why a program's window did not open, or why it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// The program was built for a system that is not Windows, where this crate draws nothing.
    NotWindows,
    /// Windows could not open the window, or ended it: its own code and words for why. The
    /// commonest is that the Windows App Runtime is neither beside the program nor installed.
    Windows {
        /// The `HRESULT` Windows gave.
        code: i32,
        /// Windows' words for it, where it has any.
        message: String,
    },
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWindows => {
                formatter.write_str("this program's window is drawn on Windows alone")
            }
            Self::Windows { code, message } => write!(formatter, "{message} (0x{code:08X})"),
        }
    }
}

impl Error for Fault {}

/// A program about to be run: its rules, what performs its effects, and how it is drawn. Made by
/// [`app`].
#[must_use = "a program runs only once `run` is called"]
pub struct App<P: Program, W, V> {
    program: P,
    performer: W,
    effects: Vec<P::Effect>,
    view: V,
    log: Option<Log>,
}

/// What is told each thing the window found.
pub(crate) type Log = std::rc::Rc<dyn Fn(&str)>;

/// `program`, to be drawn by `view`, which is called after every step with the program as that
/// step left it.
///
/// A program that asks for effects is given what performs them before it is run:
///
/// ```no_run
/// # use pamba_windows::{Fault, Performer, Program, Running, Sender, Window, app};
/// # struct Notes;
/// # enum Effect { Load }
/// # impl Program for Notes {
/// #     type Message = ();
/// #     type Effect = Effect;
/// #     type Subscription = !;
/// #     fn update(&mut self, _: ()) -> Vec<Effect> { Vec::new() }
/// # }
/// # struct Disk;
/// # impl Performer<Notes> for Disk {
/// #     fn perform(&mut self, _: Effect, _: &Sender<()>) {}
/// #     fn subscribe(&mut self, never: &!, _: Sender<()>) -> Running { *never }
/// # }
/// # fn view(_: &Notes) -> Window<()> { Window::new("Notes", "") }
/// fn main() -> Result<(), Fault> {
///     app(Notes, view).performer(Disk).effects(vec![Effect::Load]).run()
/// }
/// ```
pub fn app<P, V>(program: P, view: V) -> App<P, (), V>
where
    P: Program,
    V: Fn(&P) -> Window<P::Message>,
{
    App {
        program,
        performer: (),
        effects: Vec::new(),
        view,
        log: None,
    }
}

impl<P: Program, W, V> App<P, W, V> {
    /// What carries out the program's effects and runs its subscriptions.
    pub fn performer<N>(self, performer: N) -> App<P, N, V> {
        App {
            program: self.program,
            performer,
            effects: self.effects,
            view: self.view,
            log: self.log,
        }
    }

    /// Has `line` called with one line of words for each thing the window finds wrong as it
    /// runs and deals with: something of a drawing Windows refused as it was written, which is
    /// left as it stood; a name the drawing gave to two things; the keyboard asked to
    /// something the drawing did not show; keys of hers that reached no field. Each line says
    /// what it was in the words of the drawing, with the place in the program's source where
    /// it has one.
    ///
    /// A program writes the lines where it keeps its own log, so that what went wrong at a
    /// customer's is read there and not only seen. With none, they are written nowhere.
    pub fn log(mut self, line: impl Fn(&str) + 'static) -> Self {
        self.log = Some(std::rc::Rc::new(line));
        self
    }

    /// The effects the program's making asked for, performed as it starts.
    pub fn effects(mut self, effects: Vec<P::Effect>) -> Self {
        self.effects = effects;
        self
    }
}

impl<P, W, V> App<P, W, V>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P) -> Window<P::Message> + 'static,
{
    /// Opens the program's window and runs it until the window is closed.
    ///
    /// # Errors
    ///
    /// [`Fault`] where the window could not be opened or Windows ended it, and on any system that
    /// is not Windows.
    pub fn run(self) -> Result<(), Fault> {
        #[cfg(windows)]
        {
            crate::windows::run::run(
                self.program,
                self.effects,
                self.performer,
                self.view,
                self.log,
            )
        }
        #[cfg(not(windows))]
        {
            let Self {
                program: _,
                performer: _,
                effects: _,
                view: _,
                log: _,
            } = self;
            Err(Fault::NotWindows)
        }
    }
}

/// Opens the window of a program that asks for no effect and subscribes to nothing, and runs it
/// until the window is closed.
///
/// ```no_run
/// use pamba_windows::view::{button, column, text};
/// use pamba_windows::{Fault, Program, Window, run};
///
/// struct Counter {
///     count: u32,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Add,
/// }
///
/// impl Program for Counter {
///     type Message = Message;
///     type Effect = !;
///     type Subscription = !;
///
///     fn update(&mut self, message: Message) -> Vec<!> {
///         match message {
///             Message::Add => self.count += 1,
///         }
///         Vec::new()
///     }
/// }
///
/// fn view(counter: &Counter) -> Window<Message> {
///     Window::new(
///         "Counter",
///         column((
///             text(format!("Pressed {} times", counter.count)),
///             button("Press").on_press(Message::Add),
///         ))
///         .padding(24.0),
///     )
/// }
///
/// fn main() -> Result<(), Fault> {
///     run(Counter { count: 0 }, view)
/// }
/// ```
///
/// # Errors
///
/// As [`App::run`].
pub fn run<P, V>(program: P, view: V) -> Result<(), Fault>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    (): Performer<P>,
    V: Fn(&P) -> Window<P::Message> + 'static,
{
    app(program, view).run()
}
