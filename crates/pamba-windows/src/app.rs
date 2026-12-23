//! A program run in its window.

use std::error::Error;
use std::fmt;

use pamba::{PerformWith, Performer, Program, Sender};

use crate::request::ByWindow;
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

/// A program as it is run and as it is tested: its rules, what performs its effects, and how its
/// window is drawn. Made by [`app`], and then either [run](Self::run) in its window or
/// [tested](Self::test) with none.
#[must_use = "a program runs only once `run` is called, and is tested only by `test`"]
pub struct App<P: Program, W = ByWindow> {
    program: P,
    performer: W,
    begin: Vec<P::Effect>,
    view: Draws<P>,
    log: Option<Log>,
}

/// What draws a program's window.
type Draws<P> = Box<dyn Fn(&P) -> Window<<P as Program>::Message>>;

/// What is told each thing the window found.
pub(crate) type Log = std::rc::Rc<dyn Fn(&crate::Trouble)>;

/// `program`, to be drawn by `view`, which is called after every step with the program as that
/// step left it.
///
/// A program whose effects are what it asks of its window, or that has none, needs nothing more:
/// the window performs a [`Request`](crate::Request) by itself. A program with effects of its
/// own is given what performs them, as a function with [`perform`](App::perform) or as a
/// [`Performer`] with [`performer`](App::performer):
///
/// ```no_run
/// use pamba_windows::{Fault, Program, Request, Window, app};
///
/// #[derive(Default)]
/// struct Notes {
///     held: Vec<String>,
/// }
///
/// enum Message {
///     Loaded(Vec<String>),
/// }
///
/// enum Effect {
///     Load,
///     Window(Request),
/// }
///
/// impl Program for Notes {
///     type Message = Message;
///     type Effect = Effect;
///     type Subscription = !;
///
///     fn update(&mut self, message: Message) -> Vec<Effect> {
///         match message {
///             Message::Loaded(held) => self.held = held,
///         }
///         Vec::new()
///     }
/// }
///
/// fn view(notes: &Notes) -> Window<Message> {
///     Window::new("Notes", notes.held.join(", "))
/// }
///
/// fn main() -> Result<(), Fault> {
///     app(Notes::default(), view)
///         .perform(|effect, messages| match effect {
///             // Read off the window's thread, and sent back as a message.
///             Effect::Load => messages.spawn(|| Message::Loaded(Vec::new())),
///             Effect::Window(request) => request.perform(),
///         })
///         .begin_with(vec![Effect::Load])
///         .run()
/// }
/// ```
///
/// The same description is what a case tests: a program writes one function that returns its
/// `App`, which `main` runs and each case [tests](App::test), so what is tested is what ships.
///
/// ```
/// use pamba_windows::view::{button, column, text};
/// use pamba_windows::{App, Program, Window, app};
///
/// #[derive(Default)]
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
/// fn counter() -> App<Counter> {
///     app(Counter::default(), |counter| {
///         Window::new(
///             "Counter",
///             column((
///                 text(format!("Pressed {} times", counter.count)),
///                 button("Press").on_press(Message::Add),
///             )),
///         )
///     })
/// }
///
/// // In `main`: `counter().run()`. In a case:
/// let mut tested = counter().test();
/// tested.press("Press")?;
/// assert!(tested.says("Pressed 1 times"));
/// # Ok::<(), pamba_windows::test::Missed>(())
/// ```
pub fn app<P: Program>(program: P, view: impl Fn(&P) -> Window<P::Message> + 'static) -> App<P> {
    App {
        program,
        performer: ByWindow,
        begin: Vec::new(),
        view: Box::new(view),
        log: None,
    }
}

impl<P: Program, W> App<P, W> {
    /// What carries out the program's effects, as a function: it is called on the window's
    /// thread with each effect and the sender that whatever comes of it goes back through, so it
    /// may not wait. Work that waits is moved off the thread with
    /// [`Sender::spawn`](crate::Sender::spawn). For a program that subscribes to nothing.
    pub fn perform<F>(self, perform: F) -> App<P, PerformWith<F>>
    where
        P: Program<Subscription = !>,
        F: FnMut(P::Effect, &Sender<P::Message>),
    {
        self.performer(PerformWith(perform))
    }

    /// What carries out the program's effects and runs its subscriptions: a [`Performer`] of the
    /// program's own, which holds whatever its work needs, such as a connection or a store.
    pub fn performer<N>(self, performer: N) -> App<P, N> {
        App {
            program: self.program,
            performer,
            begin: self.begin,
            view: self.view,
            log: self.log,
        }
    }

    /// The effects the program's making asked for, performed as it starts.
    pub fn begin_with(mut self, effects: Vec<P::Effect>) -> Self {
        self.begin = effects;
        self
    }

    /// Has `told` called with each thing the window meets as it runs and deals with: an id
    /// asked for that the drawing gave to no view, an id given twice, a value Windows takes no
    /// such value for, keys of hers that reached no field. Each is a [`Trouble`](crate::Trouble)
    /// that says what happened in the words of what the program wrote, with the place in its
    /// source where that is known, and writes itself as one line.
    ///
    /// A program writes them where it keeps its own log, so that what went wrong at a
    /// customer's is read there and not only seen. With none, they are written nowhere.
    ///
    /// ```no_run
    /// # use pamba_windows::{Fault, Program, Window, app};
    /// # struct Notes;
    /// # impl Program for Notes {
    /// #     type Message = ();
    /// #     type Effect = !;
    /// #     type Subscription = !;
    /// #     fn update(&mut self, (): ()) -> Vec<!> { Vec::new() }
    /// # }
    /// # fn view(_: &Notes) -> Window<()> { Window::new("Notes", "") }
    /// fn main() -> Result<(), Fault> {
    ///     app(Notes, view).log(|trouble| eprintln!("{trouble}")).run()
    /// }
    /// ```
    pub fn log(mut self, told: impl Fn(&crate::Trouble) + 'static) -> Self {
        self.log = Some(std::rc::Rc::new(told));
        self
    }
}

impl<P, W> App<P, W>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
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
                self.begin,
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
                begin: _,
                view: _,
                log: _,
            } = self;
            Err(Fault::NotWindows)
        }
    }
}

impl<P, W> App<P, W>
where
    P: Program + 'static,
    P::Message: 'static,
    W: Performer<P>,
{
    /// The program begun with no window, to be used as a hand uses it: see
    /// [`Tester`](crate::test::Tester). It runs on every system the program builds on, with the
    /// performer the program is run with. Work that performer spawns runs on the calling thread.
    pub fn test(self) -> crate::test::Tester<P, W> {
        crate::test::Tester::begun(self.program, self.begin, self.performer, self.view)
    }
}

/// Opens the window of a program whose effects the window performs by itself, and runs it until
/// the window is closed: a program that asks for no effect, or only for what it asks of its
/// window as a [`Request`](crate::Request). It is [`app`] run as it stands.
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
pub fn run<P>(program: P, view: impl Fn(&P) -> Window<P::Message> + 'static) -> Result<(), Fault>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    ByWindow: Performer<P>,
{
    app(program, view).run()
}
