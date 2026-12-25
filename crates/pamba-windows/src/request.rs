//! What a program asks of its window, as values.

use std::cell::RefCell;
use std::fmt::Debug;
use std::hash::Hash;

use pamba::{Performer, Program, Running, Sender};

use crate::view::Id;

/// Something a program asks of its window, as a value `update` returns.
///
/// A program's rules name no window. What they ask of it is plain data: where the keyboard
/// goes, what is brought into sight, what a screen reader is told, what is put on the
/// clipboard. So a rule that asks one is tested by comparing what `update` returns.
///
/// A program whose only effects are requests writes `type Effect = Request;` and needs nothing
/// to perform them. One with effects of its own holds a request in one of them, and what
/// performs its effects carries that one out with [`perform`](Self::perform).
///
/// ```
/// use pamba_windows::{Program, Request, focus};
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// enum Field {
///     Amount,
/// }
///
/// struct Till;
///
/// impl Program for Till {
///     type Message = ();
///     type Effect = Request;
///     type Subscription = !;
///
///     // "Pay" opens the payment and sends the keyboard to its amount.
///     fn update(&mut self, (): ()) -> Vec<Request> {
///         vec![focus(Field::Amount)]
///     }
/// }
///
/// assert_eq!(Till.update(()), [focus(Field::Amount)]);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[must_use = "a request does nothing until `update` returns it or a performer performs it"]
pub enum Request {
    /// The keyboard goes to the view the drawing calls this: see [`focus`].
    Focus(Id),
    /// The view the drawing calls this is brought into sight: see [`scroll_to`].
    ScrollTo(Id),
    /// A screen reader says these words: see [`announce`].
    Announce(String),
    /// These words are put on the clipboard: see [`copy`] and [`copy_private`].
    Copy {
        /// The words.
        text: String,
        /// Whether they are kept out of Windows' clipboard history and off her other devices.
        private: bool,
    },
    /// The window is taken from the screen and the taskbar: see [`hide`].
    Hide,
    /// The window is shown again: see [`show`].
    Show,
    /// The program ends: see [`quit`].
    Quit,
    /// Windows shows a notification: see [`notify`] and [`Notification`].
    Notify(Notification),
    /// The notifications shown under this tag are taken back: see [`withdraw`].
    Withdraw(String),
    /// Windows plays one of its own sounds: see [`sound`].
    Sound(Sound),
    /// It is this time now, by the clock the program trusts: see [`time_is`].
    TimeIs(std::time::SystemTime),
}

/// One of the sounds Windows plays for every program, as she has set them: what a program has
/// her hear of something she may not be looking at, such as a code that is not known as it is
/// scanned. Each is the sound she has chosen for that kind of thing, and none where she has
/// turned Windows' sounds off, so what it tells also stands in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Sound {
    /// Something came, or was done.
    Information,
    /// Something wants her care.
    Warning,
    /// Something is wrong, or was refused.
    Error,
}

/// Something Windows tells her for the program while she works elsewhere: a title, the words
/// under it, and up to five buttons. Windows shows it as it shows every program's, keeps it in
/// its notification centre, and holds it back while she has asked not to be disturbed.
///
/// What she presses comes back to the program as words: the notification and each of its
/// buttons carry a few words of the program's own, and the window's
/// [`on_notification`](crate::Window::on_notification) makes a message of the words of what
/// she pressed. They are words and not a value because a notification outlives the program:
/// where the program has an [identity](crate::App::identity), a press starts it again if it
/// has ended, and the words are what it is started with.
///
/// ```
/// use pamba_windows::{Notification, Program, Request, Window};
///
/// struct Floor;
///
/// #[derive(Clone, Debug, PartialEq)]
/// enum Message {
///     Ready(u32),
///     Pressed(String),
/// }
///
/// impl Program for Floor {
///     type Message = Message;
///     type Effect = Request;
///     type Subscription = !;
///
///     fn update(&mut self, message: Message) -> Vec<Request> {
///         match message {
///             Message::Ready(room) => vec![
///                 Notification::new(format!("Room {room} is ready"), "Cleaned and checked")
///                     .carries(format!("room:{room}"))
///                     .button("Tell the guest", format!("tell:{room}"))
///                     .tag(format!("room:{room}"))
///                     .show(),
///             ],
///             Message::Pressed(_) => Vec::new(),
///         }
///     }
/// }
///
/// fn view(_: &Floor) -> Window<Message> {
///     Window::new("Floor", "").on_notification(|carried| Message::Pressed(carried.to_owned()))
/// }
///
/// let mut floor = pamba_windows::test::Tester::new(Floor, view);
/// floor.tell(Message::Ready(3))?;
/// floor.press_notification_button("Tell the guest")?;
/// # Ok::<(), pamba_windows::test::Missed>(())
/// ```
///
/// Without an identity a notification is shown by the program's icon beside the clock, headed
/// by the name of the program's file and with no buttons, and its press is heard only while
/// the program runs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use = "a notification is shown only once `show` makes it a request that `update` returns"]
pub struct Notification {
    pub(crate) title: String,
    pub(crate) words: String,
    pub(crate) carried: String,
    pub(crate) buttons: Vec<(String, String)>,
    pub(crate) tag: Option<String>,
}

impl Notification {
    /// The most buttons Windows shows on one notification.
    pub const MOST_BUTTONS: usize = 5;

    /// A notification with a `title`, what it is about in a few words, and the `words` under
    /// it.
    pub fn new(title: impl Into<String>, words: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            words: words.into(),
            carried: String::new(),
            buttons: Vec::new(),
            tag: None,
        }
    }

    /// The words her press on the notification itself comes back with. With none said, they
    /// are empty.
    pub fn carries(mut self, carried: impl Into<String>) -> Self {
        self.carried = carried.into();
        self
    }

    /// A button under the notification's words, with the words her press on it comes back
    /// with. Windows shows at most [five](Self::MOST_BUTTONS): a sixth is not added.
    pub fn button(mut self, words: impl Into<String>, carried: impl Into<String>) -> Self {
        if self.buttons.len() < Self::MOST_BUTTONS {
            self.buttons.push((words.into(), carried.into()));
        }
        self
    }

    /// What the notification is about, as a tag of the program's own: one shown under a tag
    /// takes the place of the one shown under it before, so that she is told of a thing once,
    /// as it now stands, and [`withdraw`] takes it back.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// The request that has Windows show it.
    pub fn show(self) -> Request {
        Request::Notify(self)
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The words under its title.
    #[must_use]
    pub fn words(&self) -> &str {
        &self.words
    }

    /// The words of each of its buttons, in order.
    pub fn buttons(&self) -> impl Iterator<Item = &str> {
        self.buttons.iter().map(|(words, _)| words.as_str())
    }
}

thread_local! {
    /// What is asked while a tester steps a program on this thread, in place of a window.
    static HEARD: RefCell<Option<Vec<Request>>> = const { RefCell::new(None) };
    /// The documents asked to be printed while a tester steps a program on this thread, each as
    /// its id prints.
    static PRINTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Runs `step` with what it asks of the window kept and returned, and no window asked.
pub(crate) fn hearing<T>(step: impl FnOnce() -> T) -> (T, Vec<Request>) {
    let before = HEARD.replace(Some(Vec::new()));
    let made = step();
    let heard = HEARD.replace(before).unwrap_or_default();
    (made, heard)
}

/// The documents asked to be printed since this was last read, where a tester heard them.
pub(crate) fn printed() -> Vec<String> {
    PRINTED.take()
}

/// Asks for the document the drawing calls `id` to be printed, and sends what `message` makes of
/// what came of it: what a program's performer calls for the effect that says a document goes to
/// paper.
///
/// `print` is a [`Printer`](crate::Printer) alone, for one copy of every page, or a
/// [`Print`](crate::Print) that says more. It is carried out once the drawing that follows the
/// step stands and the document does, so a document may be printed by the step that first shows
/// it. No window of Windows' is opened. `Ok` is Windows taking the document for the printer.
///
/// ```
/// use pamba_windows::{Printer, Sender, Unprinted, print};
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// struct Receipt;
///
/// enum Message {
///     Printed(Result<(), Unprinted>),
/// }
///
/// enum Effect {
///     PrintReceipt,
/// }
///
/// fn perform(effect: Effect, messages: &Sender<Message>) {
///     match effect {
///         Effect::PrintReceipt => print(Receipt, Printer::Default, messages, Message::Printed),
///     }
/// }
/// # let _ = perform;
/// ```
///
/// In a [`Tester`](crate::test::Tester) nothing is printed: the ask is kept for the case to
/// read, and answered as printed.
#[track_caller]
pub fn print<M: Send + 'static>(
    id: impl Hash + Eq + Debug + 'static,
    print: impl Into<crate::Print>,
    messages: &Sender<M>,
    message: impl FnOnce(Result<(), crate::Unprinted>) -> M + 'static,
) {
    let id = Id::new(id);
    if heard_by_a_tester() {
        PRINTED.with_borrow_mut(|printed| printed.push(format!("{id:?}")));
        // The loop outlives the step that asked.
        let _ = messages.send(message(Ok(())));
        return;
    }
    #[cfg(windows)]
    {
        let messages = messages.clone();
        crate::windows::document::print(id, print, move |printed| {
            let _ = messages.send(message(printed));
        });
    }
    #[cfg(not(windows))]
    {
        drop(print.into());
        let _ = messages.send(message(Err(crate::Unprinted::NoDocument)));
    }
}

impl Request {
    /// Carries the request out: what a performer of the program's own calls for the effect that
    /// holds a request. Called while an effect is performed, on the window's thread.
    ///
    /// ```
    /// use pamba_windows::{Request, Sender};
    ///
    /// enum Effect {
    ///     Save(String),
    ///     Window(Request),
    /// }
    ///
    /// fn perform(effect: Effect, _messages: &Sender<()>) {
    ///     match effect {
    ///         Effect::Save(_text) => { /* written to disk */ }
    ///         Effect::Window(request) => request.perform(),
    ///     }
    /// }
    /// # let _ = perform;
    /// ```
    pub fn perform(self) {
        let asked = HEARD.with_borrow_mut(|heard| match heard {
            Some(heard) => {
                heard.push(self);
                None
            }
            None => Some(self),
        });
        #[cfg(windows)]
        match asked {
            Some(Self::Focus(id)) => {
                let at = id.at();
                crate::windows::named::ask_at(id, at);
            }
            Some(Self::ScrollTo(id)) => crate::windows::arrive::bring_into_view(id),
            Some(Self::Announce(words)) => crate::windows::arrive::announce(&words),
            Some(Self::Copy { text, private }) => crate::windows::run::copy(text, private),
            Some(Self::Hide) => crate::windows::around::hide(),
            Some(Self::Show) => crate::windows::around::show(),
            Some(Self::Quit) => crate::windows::around::quit(),
            Some(Self::Notify(notification)) => crate::windows::around::notify(&notification),
            Some(Self::Withdraw(tag)) => crate::windows::around::withdraw(&tag),
            Some(Self::Sound(sound)) => crate::windows::around::sound(sound),
            Some(Self::TimeIs(now)) => {
                crate::logic::moment::say(now);
                crate::windows::pulse::now();
            }
            None => {}
        }
        #[cfg(not(windows))]
        drop(asked);
    }
}

/// Asks the keyboard to the view the drawing calls `id`, with [`id`](crate::view::Element::id).
///
/// It is carried out once the drawing that follows the step stands, so the view may be one that
/// only that drawing shows: the field of a form her press has just opened. The keyboard goes to
/// the view itself where it takes the keyboard, and else to the first thing inside it that does.
/// A field of one line then holds its text selected, so that what she types replaces it. What
/// she types between her press and the keyboard's coming is kept and given to the field.
///
/// Where the drawing gives the id to nothing, the keyboard stays where it is, and the window's
/// log says so.
#[track_caller]
pub fn focus(id: impl Hash + Eq + Debug + 'static) -> Request {
    Request::Focus(Id::new(id))
}

/// Asks that the view the drawing calls `id` be brought into sight, by scrolling what holds it:
/// what the program answered with, such as a refusal, where she may not be looking.
#[track_caller]
pub fn scroll_to(id: impl Hash + Eq + Debug + 'static) -> Request {
    Request::ScrollTo(Id::new(id))
}

/// Has a screen reader say `words` now: what happened that she cannot see happen. A person who
/// uses no screen reader is told nothing by this, so what it says also stands in the window.
pub fn announce(words: impl Into<String>) -> Request {
    Request::Announce(words.into())
}

/// Says that it is `now`, by the clock the program trusts: what shows time in the window, a
/// [`dial`](crate::view::dial) or a [`level`](crate::view::level) of a
/// [`Share`](crate::view::Share) of time, [`elapsed`](crate::view::elapsed) and
/// [`remaining`](crate::view::remaining), runs by that time from here on, and no longer by
/// this computer's clock.
///
/// A program whose moments come from somewhere else needs it: an order is stamped by the
/// office's server, and the ring that shows how long it has waited is reckoned on a computer
/// at the counter, whose clock may be minutes or days out. Whatever the program hears the
/// other clock from, an answer's own date among them, it says here, as often as it hears it.
/// Between two sayings the time goes on by the computer's steady clock, which a change of
/// its date and its sleep leave alone.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use pamba_windows::test::Tester;
/// use pamba_windows::view::elapsed;
/// use pamba_windows::{Program, Request, Window, time_is};
///
/// struct Orders {
///     sent: SystemTime,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     /// The office answered, and its answer says what time it is there.
///     Heard { office_time: SystemTime },
/// }
///
/// impl Program for Orders {
///     type Message = Message;
///     type Effect = Request;
///     type Subscription = !;
///
///     fn update(&mut self, Message::Heard { office_time }: Message) -> Vec<Request> {
///         vec![time_is(office_time)]
///     }
/// }
///
/// fn view(orders: &Orders) -> Window<Message> {
///     Window::new(
///         "Orders",
///         elapsed(orders.sent, |waited| format!("{} min", waited.as_secs() / 60)),
///     )
/// }
///
/// // The office is thirteen days ahead of this computer; the order was sent there seven
/// // minutes ago.
/// let office = SystemTime::now() + Duration::from_secs(13 * 24 * 3600);
/// let sent = office - Duration::from_secs(7 * 60);
/// let mut orders = Tester::new(Orders { sent }, view);
/// orders.tell(Message::Heard { office_time: office })?;
/// assert!(orders.says("7 min"));
/// # Ok::<(), pamba_windows::test::Missed>(())
/// ```
pub fn time_is(now: std::time::SystemTime) -> Request {
    Request::TimeIs(now)
}

/// Puts `text` on the clipboard as its whole content: what a menu's Copy does.
pub fn copy(text: impl Into<String>) -> Request {
    Request::Copy {
        text: text.into(),
        private: false,
    }
}

/// Puts `text` on the clipboard and keeps it out of Windows' clipboard history and off her
/// other devices: for what names a person or opens a door, such as a number or a code.
pub fn copy_private(text: impl Into<String>) -> Request {
    Request::Copy {
        text: text.into(),
        private: true,
    }
}

/// Whether a tester is stepping a program on this thread, with no window to ask.
fn heard_by_a_tester() -> bool {
    HEARD.with_borrow(Option::is_some)
}

/// Shows Windows' own dialog for opening a file over the window, reads the file she chose, and
/// sends what `message` makes of its path and bytes, or of none where she closed the dialog
/// without choosing: what a program's performer calls for the effect that takes a file in.
///
/// The window takes no input while the dialog stands and goes on drawing. `open` says which
/// kinds of file are offered and the most bytes a file may hold, so that a file made to
/// exhaust the program is refused before it is read.
///
/// ```
/// use pamba_windows::{FileType, Open, Opened, Sender, Unopened, open_file};
///
/// enum Message {
///     Chosen(Result<Option<Opened>, Unopened>),
/// }
///
/// enum Effect {
///     ChoosePicture,
/// }
///
/// fn perform(effect: Effect, messages: &Sender<Message>) {
///     match effect {
///         // Pictures of at most eight million bytes.
///         Effect::ChoosePicture => {
///             let open = Open::new(8_000_000).file_type(FileType::new("Pictures", ["png", "jpg"]));
///             open_file(&open, messages, Message::Chosen);
///         }
///     }
/// }
/// # let _ = perform;
/// ```
///
/// In a [`Tester`](crate::test::Tester) no dialog is shown: the ask is answered as closed
/// without a choice, and a case sends the message of a file chosen itself, with
/// [`tell`](crate::test::Tester::tell).
pub fn open_file<M: Send + 'static>(
    open: &crate::Open,
    messages: &Sender<M>,
    message: impl FnOnce(Result<Option<crate::Opened>, crate::Unopened>) -> M + 'static,
) {
    if heard_by_a_tester() || cfg!(not(windows)) {
        let _ = messages.send(message(Ok(None)));
        return;
    }
    #[cfg(windows)]
    {
        let messages = messages.clone();
        crate::windows::files::open_file(open, move |opened| {
            let _ = messages.send(message(opened));
        });
    }
    #[cfg(not(windows))]
    let _ = open;
}

/// Shows Windows' own dialog for saving a file over the window, and sends what `message` makes
/// of the path she chose, or of none where she closed the dialog without choosing. Nothing is
/// written: the program writes the file where she said. As [`open_file`] otherwise.
pub fn save_file<M: Send + 'static>(
    save: &crate::Save,
    messages: &Sender<M>,
    message: impl FnOnce(Result<Option<std::path::PathBuf>, crate::Unchosen>) -> M + 'static,
) {
    if heard_by_a_tester() || cfg!(not(windows)) {
        let _ = messages.send(message(Ok(None)));
        return;
    }
    #[cfg(windows)]
    {
        let messages = messages.clone();
        crate::windows::files::save_file(save, move |saved| {
            let _ = messages.send(message(saved));
        });
    }
    #[cfg(not(windows))]
    let _ = save;
}

/// Takes the window from the screen and from the taskbar, and the program goes on: what a
/// program answers her closing its window with, where it stays beside the clock. Give the
/// window a [`Tray`](crate::Tray), or she has no way back to it.
pub const fn hide() -> Request {
    Request::Hide
}

/// Shows the window again as it stood, in front of the others where Windows allows: what a
/// press of the program's icon beside the clock, or of a notice, most often comes to.
pub const fn show() -> Request {
    Request::Show
}

/// Ends the program: its window closes, whatever the program takes of her closing it.
pub const fn quit() -> Request {
    Request::Quit
}

/// Has Windows show a notification with a `title` and the `words` under it: what tells her
/// something while she works in another program. Her press on it is sent as the window's
/// [`on_notification`](crate::Window::on_notification) says. One with buttons, or that takes
/// the place of an earlier one, is made as a [`Notification`].
///
/// A notification is for what she would want to be interrupted by. What only needs showing
/// when she next looks stands in the window, with a count on the taskbar by
/// [`waiting`](crate::Window::waiting).
pub fn notify(title: impl Into<String>, words: impl Into<String>) -> Request {
    Notification::new(title, words).show()
}

/// Has Windows play one of its own [sounds](Sound), as she has set it: what tells her of
/// something without her looking.
///
/// ```
/// use pamba_windows::{Program, Request, Sound, sound};
///
/// struct Delivery {
///     ordered: Vec<&'static str>,
/// }
///
/// impl Program for Delivery {
///     type Message = String;
///     type Effect = Request;
///     type Subscription = !;
///
///     // A code that was never ordered is heard as it is scanned.
///     fn update(&mut self, code: String) -> Vec<Request> {
///         if self.ordered.contains(&code.as_str()) {
///             Vec::new()
///         } else {
///             vec![sound(Sound::Error)]
///         }
///     }
/// }
///
/// let mut delivery = Delivery { ordered: vec!["6001"] };
/// assert_eq!(delivery.update("7777".into()), [sound(Sound::Error)]);
/// ```
pub const fn sound(sound: Sound) -> Request {
    Request::Sound(sound)
}

/// Takes back the notifications shown under `tag`, from the screen and from Windows'
/// notification centre: what a program asks once the thing they told of is seen to, so that
/// nothing stale waits for her there. It needs the program's
/// [identity](crate::App::identity); without one nothing is taken back.
pub fn withdraw(tag: impl Into<String>) -> Request {
    Request::Withdraw(tag.into())
}

/// An effect the window carries out by itself, with nothing of the program's to perform it: a
/// [`Request`], or `!` for a program that asks for no effect.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is an effect of the program's own, which the window cannot perform by itself",
    label = "nothing performs this program's effects",
    note = "give `app(..)` what performs them, with `.perform(|effect, messages| ..)` or `.performer(..)`"
)]
pub trait WindowEffect {
    /// Carries the effect out.
    fn perform(self);
}

impl WindowEffect for ! {
    fn perform(self) {
        self
    }
}

impl WindowEffect for Request {
    fn perform(self) {
        Self::perform(self);
    }
}

/// What performs for a program whose only effects are those the window carries out by itself:
/// what [`app`](crate::app) gives a program until it is given a performer of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct ByWindow;

impl<P> Performer<P> for ByWindow
where
    P: Program<Subscription = !>,
    P::Effect: WindowEffect,
{
    fn perform(&mut self, effect: P::Effect, _messages: &Sender<P::Message>) {
        effect.perform();
    }

    fn subscribe(&mut self, subscription: &!, _messages: Sender<P::Message>) -> Running {
        *subscription
    }
}
