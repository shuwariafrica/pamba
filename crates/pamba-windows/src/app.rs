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
    /// The identifier given to [`App::identity`] is not one Windows takes: it is 1 to 100
    /// letters of the Latin alphabet, digits, dots and hyphens, begins with a letter and
    /// ends with a letter or a digit.
    Identity {
        /// The identifier given.
        id: String,
    },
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
            Self::Identity { id } => write!(
                formatter,
                "{id:?} is no identifier for a program: letters, digits, dots and hyphens, \
                 a letter first and no dot or hyphen last"
            ),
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
    costs: Option<Costs>,
    identity: Option<Identity>,
    square: bool,
    theme: crate::Theme,
}

/// What one drawing of a program's window cost: how long each part of it took, and how much
/// it changed in Windows. Told after every drawing to what [`App::cost`] names.
///
/// A drawing is everything between a step of the program and the window standing as the step
/// left it. The parts are taken one after another on the window's thread, so their sum is how
/// long that thread was held, and a hand that types meanwhile waits that long.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cost {
    /// How long the program's own function that draws its window took.
    pub view: std::time::Duration,
    /// How long it took to make of that drawing what is compared with the one before.
    pub lowering: std::time::Duration,
    /// How long it took to find what differs from the drawing before.
    pub comparing: std::time::Duration,
    /// How long it took to change in Windows what differs.
    pub writing: std::time::Duration,
    /// How many changes were written to Windows: nought where the drawing was as the one
    /// before.
    pub changes: usize,
    /// How long the window's [plans](crate::view::plan) took to lay their things out since
    /// the drawing before this one.
    pub plans: std::time::Duration,
}

impl Cost {
    /// No cost.
    pub(crate) const NONE: Self = Self {
        view: std::time::Duration::ZERO,
        lowering: std::time::Duration::ZERO,
        comparing: std::time::Duration::ZERO,
        writing: std::time::Duration::ZERO,
        changes: 0,
        plans: std::time::Duration::ZERO,
    };

    /// How long the drawing held the window's thread, from the program's own function to the
    /// last change written.
    #[must_use]
    pub fn whole(&self) -> std::time::Duration {
        self.view + self.lowering + self.comparing + self.writing
    }
}

/// What is told each drawing's cost.
pub(crate) type Costs = std::rc::Rc<dyn Fn(&Cost)>;

/// What a program said of how it is run, beside its rules, its performer and its drawing.
#[cfg_attr(not(windows), allow(dead_code, reason = "read by the window alone"))]
pub(crate) struct Said<'a> {
    pub(crate) log: Option<Log>,
    pub(crate) costs: Option<Costs>,
    pub(crate) identity: Option<&'a Identity>,
    pub(crate) square: bool,
    pub(crate) theme: crate::Theme,
}

/// A program as Windows knows it: its identifier and the name people call it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) id: Box<str>,
    pub(crate) name: Box<str>,
}

impl Identity {
    /// Whether `id` is an identifier Windows takes for a program, and that can also begin
    /// the links its notifications and tasks start it by.
    pub(crate) fn takes(id: &str) -> bool {
        let letters = id.as_bytes();
        (1..=100).contains(&letters.len())
            && letters.first().is_some_and(u8::is_ascii_alphabetic)
            && letters.last().is_some_and(u8::is_ascii_alphanumeric)
            && letters
                .iter()
                .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, b'.' | b'-'))
    }
}

/// Whether her computer draws with no graphics card: by its processor alone, as a virtual
/// machine and a desk reached from afar most often do. A program asks where it would choose
/// for itself: a scene in depth that it shows as a list there, a movement it leaves out,
/// [corners drawn square](App::square_corners). False off Windows.
#[must_use]
pub fn draws_in_software() -> bool {
    pamba_host::drawing::in_software()
}

/// The folder of the program's own under her account, for what it keeps from one run to the
/// next: made where it is not yet, and kept to her alone. `id` is the identifier the program
/// is [known by](App::identity). On Windows it is a folder of that name among her local
/// application data, where Pamba also keeps where the program's window stood; elsewhere, one
/// among her data as her system names that place. None where `id` is no identifier, or her
/// account gives no such place.
///
/// What a program writes there, and how, is its own.
///
/// ```no_run
/// let kept = pamba_windows::folder("africa.example.till").map(|folder| folder.join("left.txt"));
/// # let _ = kept;
/// ```
#[must_use]
pub fn folder(id: impl AsRef<str>) -> Option<std::path::PathBuf> {
    let id = id.as_ref();
    if !Identity::takes(id) {
        return None;
    }
    #[cfg(windows)]
    let among = pamba_host::places::local_data().ok()?;
    #[cfg(not(windows))]
    let among = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|named| named.is_absolute())
        .or_else(|| {
            let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
            Some(home.join(".local").join("share"))
        })?;
    let folder = among.join(id);
    std::fs::create_dir_all(&folder).ok()?;
    #[cfg(windows)]
    pamba_host::files::keep_to_her(&folder).ok()?;
    Some(folder)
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
        costs: None,
        identity: None,
        square: false,
        theme: crate::Theme::new(),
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
            costs: self.costs,
            identity: self.identity,
            square: self.square,
            theme: self.theme,
        }
    }

    /// Draws every corner in the window square where `square` is true: buttons, fields,
    /// surfaces, and the other controls Windows draws with round corners.
    ///
    /// On a computer that draws with no graphics card, Windows keeps a picture of its own for
    /// every thing it draws with round corners, some 300 KB each: measured there, three
    /// hundred buttons held 158 MB with round corners and 45 MB with square ones. A program
    /// that stands on such computers, as on desks reached from afar, and shows hundreds of
    /// things at once, says so:
    ///
    /// ```no_run
    /// # use pamba_windows::{Fault, Program, Window, app, draws_in_software};
    /// # struct Floor;
    /// # impl Program for Floor {
    /// #     type Message = ();
    /// #     type Effect = !;
    /// #     type Subscription = !;
    /// #     fn update(&mut self, (): ()) -> Vec<!> { Vec::new() }
    /// # }
    /// # fn view(_: &Floor) -> Window<()> { Window::new("Floor", "") }
    /// fn main() -> Result<(), Fault> {
    ///     app(Floor, view).square_corners(draws_in_software()).run()
    /// }
    /// ```
    ///
    /// With nothing said, corners are as Windows draws them everywhere.
    pub fn square_corners(mut self, square: bool) -> Self {
        self.square = square;
        self
    }

    /// The program's own colours for the theme's keys, and how round its corners are, for the
    /// whole program: see [`Theme`](crate::Theme). With nothing said, everything is drawn in
    /// Windows' own theme.
    pub fn theme(mut self, theme: crate::Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Has `told` called after every drawing of the window with what it [cost](Cost), on the
    /// window's thread. A program writes the slow ones where it keeps its own log, so that a
    /// window that is slow at a customer's says which part was slow and how much it changed;
    /// whoever measures a program writes them all.
    ///
    /// ```no_run
    /// # use std::time::Duration;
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
    ///     app(Notes, view)
    ///         .cost(|cost| {
    ///             // A drawing she would have felt.
    ///             if cost.whole() > Duration::from_millis(50) {
    ///                 eprintln!("a slow drawing: {cost:?}");
    ///             }
    ///         })
    ///         .run()
    /// }
    /// ```
    pub fn cost(mut self, told: impl Fn(&Cost) + 'static) -> Self {
        self.costs = Some(std::rc::Rc::new(told));
        self
    }

    /// Makes the program known to Windows as one thing: by `id`, an identifier of its own
    /// that no other program uses, written as a domain its maker holds turned about, such as
    /// `africa.example.till`, and by `name`, what people call it.
    ///
    /// With an identity:
    ///
    /// - **It runs once.** Started again while it runs, the later start hands the words it
    ///   was given to the one that runs, which comes to the front, and ends: see
    ///   [`Window::on_launch`].
    /// - **A [`Notification`](crate::Notification) is headed by its name**, has buttons, and
    ///   starts the program again where she presses it after the program has ended.
    /// - **Its windows, its pin on the taskbar and its entry in Start are one button**, called by
    ///   its name, with the [tasks](Window::tasks) the window gives in its list.
    /// - **Its window opens where she left it**, at the place and the size it last stood,
    ///   unless the window says where itself with [`placement`](Window::placement). Where the
    ///   screen it stood on has gone or become smaller, it is brought into sight.
    ///
    /// Nothing has to be installed for it: what Windows needs is written under her own
    /// account as the program starts. An identifier Windows does not take is told by
    /// [`run`](Self::run) as [`Fault::Identity`].
    ///
    /// ```no_run
    /// # use pamba_windows::{Fault, Program, Window, app};
    /// # struct Till;
    /// # impl Program for Till {
    /// #     type Message = ();
    /// #     type Effect = !;
    /// #     type Subscription = !;
    /// #     fn update(&mut self, (): ()) -> Vec<!> { Vec::new() }
    /// # }
    /// # fn view(_: &Till) -> Window<()> { Window::new("Till", "") }
    /// fn main() -> Result<(), Fault> {
    ///     app(Till, view).identity("africa.example.till", "Till").run()
    /// }
    /// ```
    pub fn identity(mut self, id: impl AsRef<str>, name: impl AsRef<str>) -> Self {
        self.identity = Some(Identity {
            id: id.as_ref().into(),
            name: name.as_ref().into(),
        });
        self
    }

    /// The effects the program's making asked for, performed as it starts. Where none of them asks
    /// for the keyboard, the window opens with it on the first thing beneath the title bar that
    /// takes it.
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
        if let Some(identity) = &self.identity
            && !Identity::takes(&identity.id)
        {
            return Err(Fault::Identity {
                id: identity.id.to_string(),
            });
        }
        #[cfg(windows)]
        {
            crate::windows::run::run(
                self.program,
                self.begin,
                self.performer,
                self.view,
                Said {
                    log: self.log,
                    costs: self.costs,
                    identity: self.identity.as_ref(),
                    square: self.square,
                    theme: self.theme,
                },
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
                costs: _,
                identity: _,
                square: _,
                theme: _,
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

#[cfg(test)]
mod tests {
    use super::Identity;

    #[test]
    fn an_identifier_is_letters_digits_dots_and_hyphens_from_a_letter_to_a_letter_or_digit() {
        for taken in ["africa.example.till", "a", "Till-2", "x.y-z.9"] {
            assert!(Identity::takes(taken), "{taken}");
        }
        let long = "a".repeat(101);
        for refused in [
            "",
            "9lives",
            ".till",
            "till.",
            "till-",
            "my till",
            "till/one",
            r"till\one",
            "till:one",
            "tíll",
            long.as_str(),
        ] {
            assert!(!Identity::takes(refused), "{refused}");
        }
    }
}
