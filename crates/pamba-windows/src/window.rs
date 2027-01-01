//! A window, as a value the program's drawing returns.

use std::rc::Rc;

use crate::view::{Mode, Sends, SendsOf, Shortcut, View};

/// What Windows draws behind a window's content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Backdrop {
    /// The window's own ground, solid.
    None,
    /// Mica: the person's wallpaper, softened, behind the whole window. Windows' backdrop for a
    /// window people work in for long. Where Windows cannot draw it, as on a computer that draws
    /// in software, the window's own ground stands in its place.
    #[default]
    Mica,
    /// Mica drawn stronger, for a window whose tabs stand in its title bar.
    MicaAlt,
    /// Acrylic: what is behind the window, blurred. Windows' backdrop for what is shown briefly.
    Acrylic,
}

/// Where a window stands on the screen and how large it is, in the screen's own pixels: what a
/// program keeps as she leaves, and gives back at its next start so that the window stands
/// where she left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placement {
    /// Its left edge, from the left of the screens.
    pub x: i32,
    /// Its top edge, from the top of the screens.
    pub y: i32,
    /// How wide it is while it does not fill a screen.
    pub width: i32,
    /// How high it is while it does not fill a screen.
    pub height: i32,
    /// Whether it fills its screen.
    pub maximized: bool,
}

/// A window: what it is called and what stands in it.
///
/// It is the value a program's drawing returns. Each time the program's state changes the drawing
/// is made again, and the window on the screen is brought to it by changing only what differs.
///
/// ```
/// use pamba_windows::Window;
/// use pamba_windows::view::{button, column, text};
///
/// #[derive(Clone)]
/// enum Message {
///     Add,
/// }
///
/// fn view(count: &u32) -> Window<Message> {
///     Window::new(
///         "Counter",
///         column((
///             text(format!("Pressed {count} times")),
///             button("Press").on_press(Message::Add),
///         ))
///         .padding(24.0),
///     )
/// }
/// # let _ = view(&0);
/// ```
#[must_use = "a window is shown only where a program's drawing returns it"]
pub struct Window<M> {
    pub(crate) title: Box<str>,
    pub(crate) content: View<M>,
    pub(crate) size: Option<(f64, f64)>,
    pub(crate) least: Option<(f64, f64)>,
    pub(crate) backdrop: Backdrop,
    pub(crate) mode: Option<Mode>,
    pub(crate) placement: Option<Placement>,
    pub(crate) placed: Option<SendsOf<Placement, M>>,
    pub(crate) sized: Option<SendsOf<(f64, f64), M>>,
    pub(crate) active: Option<SendsOf<bool, M>>,
    pub(crate) waiting: Option<(u32, Box<str>)>,
    pub(crate) shortcuts: Vec<(Shortcut, Sends<M>)>,
    pub(crate) bar: Option<(View<M>, View<M>)>,
    pub(crate) dialog: Option<Dialog<M>>,
    pub(crate) close: Option<Sends<M>>,
    pub(crate) tray: Option<Tray<M>>,
    pub(crate) notification: Option<SendsOf<String, M>>,
    pub(crate) tasks: Vec<(Box<str>, Box<str>)>,
    pub(crate) task: Option<SendsOf<String, M>>,
    pub(crate) launch: Option<SendsOf<Vec<String>, M>>,
    pub(crate) language: Option<Box<str>>,
}

/// The program's icon beside the clock, which stands there while a window's drawing gives it:
/// what lets a program be found, and told to do something, while its window is shut or behind.
/// Given to a window with [`tray`](Window::tray).
///
/// ```
/// use pamba_windows::view::Menu;
/// use pamba_windows::{Tray, Window};
///
/// #[derive(Clone)]
/// enum Message {
///     Open,
///     Quit,
/// }
///
/// fn view(waiting: usize) -> Window<Message> {
///     Window::new("Messages", "").tray(
///         Tray::new(format!("Messages: {waiting} waiting"))
///             .on_press(Message::Open)
///             .menu(Menu::new().item("Open", Message::Open).item("Quit", Message::Quit)),
///     )
/// }
/// # let _ = view(2);
/// ```
#[must_use = "an icon stands beside the clock only where a window is given it"]
pub struct Tray<M> {
    pub(crate) tooltip: Box<str>,
    pub(crate) press: Option<Sends<M>>,
    pub(crate) menu: crate::view::Menu<M>,
}

impl<M> Tray<M> {
    /// The program's icon, with the `tooltip` shown while a pointer rests on it and said by a
    /// screen reader: what the program is and, in a few words, how it stands. The icon is the
    /// program's own, as its window's title bar shows it.
    pub fn new(tooltip: impl AsRef<str>) -> Self {
        Self {
            tooltip: tooltip.as_ref().into(),
            press: None,
            menu: crate::view::Menu::new(),
        }
    }

    /// What the program is sent when she presses the icon, or Enter with the keyboard on it.
    /// With none, a press shows the window.
    pub fn on_press(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.press = Some(Rc::new(move || message.clone()));
        self
    }

    /// What can be done from the icon, in the list its right button and the menu key open.
    /// Acts that open beside another are listed after it.
    pub fn menu(mut self, menu: crate::view::Menu<M>) -> Self {
        self.menu = menu;
        self
    }
}

/// A question the window asks over its content, which waits for her answer: while it stands,
/// nothing else in the window can be reached. Given to a window with
/// [`dialog`](Window::dialog).
///
/// A dialog always has a way out, which Escape also takes. What she presses is sent to the
/// program, which then stops giving the dialog: the program's state says whether it stands.
///
/// ```
/// use pamba_windows::{Dialog, Window};
///
/// #[derive(Clone)]
/// enum Message {
///     Delete,
///     Keep,
/// }
///
/// fn view(deleting: Option<&str>) -> Window<Message> {
///     Window::new("Clients", "").dialog(deleting.map(|who| {
///         Dialog::new(
///             format!("Delete {who}?"),
///             "Her visits and what she owes go with her.",
///             "Keep",
///             Message::Keep,
///         )
///         .irreversible("Delete", "This cannot be undone", Message::Delete)
///     }))
/// }
/// # let _ = view(Some("Asha Mwangi"));
/// ```
#[must_use = "a dialog is shown only where a window is given it"]
pub struct Dialog<M> {
    pub(crate) title: Box<str>,
    pub(crate) content: View<M>,
    pub(crate) primary: Option<(Box<str>, Option<Sends<M>>)>,
    /// What is said of the primary press, where it cannot be undone.
    pub(crate) irreversible: Option<Box<str>>,
    pub(crate) secondary: Option<(Box<str>, Option<Sends<M>>)>,
    pub(crate) close: (Box<str>, Sends<M>),
}

impl<M> Dialog<M> {
    /// A dialog called `title`, holding `content`, which is words or any view, with the press
    /// that puts it down: its `close` words and what the program is sent when she presses it or
    /// Escape.
    pub fn new(
        title: impl AsRef<str>,
        content: impl Into<View<M>>,
        close: impl AsRef<str>,
        message: impl Into<M>,
    ) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        Self {
            title: title.as_ref().into(),
            content: content.into(),
            primary: None,
            irreversible: None,
            secondary: None,
            close: (close.as_ref().into(), Rc::new(move || message.clone())),
        }
    }

    /// The press the dialog most asks for, drawn in her accent, which Enter also takes: its
    /// words and what the program is sent. A press that cannot be undone is
    /// [`irreversible`](Self::irreversible) in place of this.
    pub fn primary(mut self, words: impl AsRef<str>, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.primary = Some((
            words.as_ref().into(),
            Some(Rc::new(move || message.clone())),
        ));
        self.irreversible = None;
        self
    }

    /// The press the dialog asks about, where it cannot be undone: its words, what says so in
    /// the program's own language, and what the program is sent.
    ///
    /// `cannot` stands beneath the dialog's content with a warning sign, so the content need not
    /// say it, and a screen reader says it of the press too. The keyboard begins on the press
    /// that puts the dialog down, which Enter takes: Enter pressed twice on what opened the
    /// question changes nothing. See [`Button::irreversible`](crate::view::Button::irreversible).
    pub fn irreversible(
        mut self,
        words: impl AsRef<str>,
        cannot: impl AsRef<str>,
        message: impl Into<M>,
    ) -> Self
    where
        M: Clone + 'static,
    {
        self = self.primary(words, message);
        self.irreversible = Some(cannot.as_ref().into());
        self
    }

    /// As [`primary`](Self::primary), and it can be pressed only while `offered`: a form in a
    /// dialog whose answer is not yet whole.
    pub fn primary_if(
        mut self,
        offered: bool,
        words: impl AsRef<str>,
        message: impl Into<M>,
    ) -> Self
    where
        M: Clone + 'static,
    {
        if offered {
            return self.primary(words, message);
        }
        self.primary = Some((words.as_ref().into(), None));
        self.irreversible = None;
        self
    }

    /// A second press beside the first: its words and what the program is sent.
    pub fn secondary(mut self, words: impl AsRef<str>, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.secondary = Some((
            words.as_ref().into(),
            Some(Rc::new(move || message.clone())),
        ));
        self
    }
}

impl<M> Window<M> {
    /// A window called `title`, which its title bar, the taskbar and a screen reader say, holding
    /// `content`.
    pub fn new(title: impl AsRef<str>, content: impl Into<View<M>>) -> Self {
        Self {
            title: title.as_ref().into(),
            content: content.into(),
            size: None,
            least: None,
            backdrop: Backdrop::default(),
            mode: None,
            placement: None,
            placed: None,
            sized: None,
            active: None,
            waiting: None,
            shortcuts: Vec::new(),
            bar: None,
            dialog: None,
            close: None,
            tray: None,
            notification: None,
            tasks: Vec::new(),
            task: None,
            launch: None,
            language: None,
        }
    }

    /// How large the window's inside first is, in effective pixels. A person sizes it from there;
    /// it is read once, as the window opens.
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.size = Some((width, height));
        self
    }

    /// The least a person can make the window.
    pub fn min_size(mut self, width: f64, height: f64) -> Self {
        self.least = Some((width, height));
        self
    }

    /// What Windows draws behind the window's content.
    pub fn backdrop(mut self, backdrop: Backdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// The mode the whole window is drawn in, whatever she has set Windows to: for a program in
    /// which she chooses light or dark for herself, and finds it so at every computer she sits at.
    ///
    /// The window's content, Windows' own controls in it, the menus and panels it opens, its
    /// title bar, and every colour of the theme and of the program that is said for both modes
    /// are then drawn in that mode, and a scene's paints with them. A part of the window can still
    /// stand in the other mode ([`mode`](crate::view::Element::mode) on a view). Her contrast
    /// theme stands over it, as over everything: under one there is no light or dark to choose.
    /// With `None`, which is how a window stands that says nothing, it follows Windows, and
    /// changes as she changes Windows.
    ///
    /// ```
    /// use pamba_windows::Window;
    /// use pamba_windows::view::{Mode, text};
    ///
    /// struct Orders {
    ///     /// What she chose under her own name: none while she has chosen nothing.
    ///     look: Option<Mode>,
    /// }
    ///
    /// fn view(orders: &Orders) -> Window<()> {
    ///     Window::new("Orders", text("Nothing waits")).mode(orders.look)
    /// }
    /// # let _ = view(&Orders { look: Some(Mode::Dark) });
    /// ```
    pub fn mode(mut self, mode: impl Into<Option<Mode>>) -> Self {
        self.mode = mode.into();
        self
    }

    /// Where the window first stands, as she left it the last time: read once, as the window
    /// opens. A place that is on no screen now, as after a screen was taken away, is brought
    /// onto one by Windows.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// What the program is sent as the window opens and whenever she moves or sizes it: what
    /// `message` makes of where it then stands. A program keeps it, writes it where its
    /// settings are kept, and gives it to [`placement`](Self::placement) at its next start.
    pub fn on_placement(mut self, message: impl Fn(Placement) -> M + 'static) -> Self {
        self.placed = Some(Rc::new(message));
        self
    }

    /// What the program is sent as the window opens and whenever the size of its inside
    /// changes: what `message` makes of its width and height in effective pixels. A drawing
    /// that lays itself out differently in a narrow window reads the width it was last sent.
    pub fn on_size(mut self, message: impl Fn(f64, f64) -> M + 'static) -> Self {
        self.sized = Some(Rc::new(move |(width, height)| message(width, height)));
        self
    }

    /// What the program is sent as the window opens and whenever she comes to work in it or
    /// leaves it for another: what `message` makes of whether it is the window she works in.
    pub fn on_active(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.active = Some(Rc::new(message));
        self
    }

    /// A key the window answers wherever the keyboard stands in it, before whatever holds the
    /// keyboard hears it: what the program is sent when she strikes `shortcut`. A key that
    /// types, with neither Ctrl nor Alt, is hers to type and is not taken. While a
    /// [dialog](Self::dialog) or a [flyout](crate::view::Element::flyout) stands, it holds the
    /// keyboard and the window's keys are not answered.
    ///
    /// ```
    /// use pamba_windows::Window;
    /// use pamba_windows::view::Shortcut;
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Find,
    ///     Close,
    /// }
    ///
    /// let window: Window<Message> = Window::new("Day", "")
    ///     .shortcut(Shortcut::ctrl('K'), Message::Find)
    ///     .shortcut(Shortcut::ctrl('W'), Message::Close);
    /// # drop(window);
    /// ```
    pub fn shortcut(mut self, shortcut: Shortcut, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        if shortcut.taken() {
            self.shortcuts
                .push((shortcut, Rc::new(move || message.clone())));
        }
        self
    }

    /// What stands in the window's title bar beside its name: `middle` in its middle, as a box
    /// that finds, and `end` before Windows' own marks, as who is signed in. She still moves the
    /// window by the bar's free room.
    pub fn title_bar(mut self, middle: impl Into<View<M>>, end: impl Into<View<M>>) -> Self {
        self.bar = Some((middle.into(), end.into()));
        self
    }

    /// What the program is sent when she asks the window to close, by its cross, Alt+F4 or the
    /// taskbar: the window then stays, and the program says what becomes of it. It answers
    /// with [`hide`](crate::hide) to go on beside the clock, or with [`quit`](crate::quit) to
    /// end, perhaps after a [dialog](Self::dialog) about work not kept. With none, closing the
    /// window ends the program.
    ///
    /// ```
    /// use pamba_windows::{Program, Request, Tray, Window, hide, quit, show};
    ///
    /// struct Messages;
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Closed,
    ///     Open,
    ///     Quit,
    /// }
    ///
    /// impl Program for Messages {
    ///     type Message = Message;
    ///     type Effect = Request;
    ///     type Subscription = !;
    ///
    ///     fn update(&mut self, message: Message) -> Vec<Request> {
    ///         match message {
    ///             // Shut, the program stays beside the clock.
    ///             Message::Closed => vec![hide()],
    ///             Message::Open => vec![show()],
    ///             Message::Quit => vec![quit()],
    ///         }
    ///     }
    /// }
    ///
    /// fn view(_: &Messages) -> Window<Message> {
    ///     Window::new("Messages", "")
    ///         .on_close(Message::Closed)
    ///         .tray(Tray::new("Messages").on_press(Message::Open))
    /// }
    /// # let _ = view(&Messages);
    /// ```
    pub fn on_close(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.close = Some(Rc::new(move || message.clone()));
        self
    }

    /// The program's icon beside the clock: see [`Tray`].
    pub fn tray(mut self, tray: Tray<M>) -> Self {
        self.tray = Some(tray);
        self
    }

    /// The language the window's words are in, by its tag, such as `sw`, `en-GB` or `ar-EG`:
    /// what a program that speaks several languages says of the one it now draws in. A screen
    /// reader then says the words as that language's. Where the language is written from the
    /// right, the whole window is laid out from the right: a [`row`](crate::view::row) runs
    /// from the right, and [`Align::Start`](crate::view::Align::Start) is the right. A flyout and a
    /// dialog are written as the window is.
    ///
    /// With none said, the words are taken to be in the language she has set Windows to, and
    /// the window is laid out from the left. [`languages`](crate::languages) gives the
    /// languages she has asked for, for a program to choose among those it speaks.
    ///
    /// ```
    /// use pamba_windows::Window;
    ///
    /// // The words a program draws, in each language it speaks. The compiler holds every
    /// // language to every word: one added here is missing in each until it is given.
    /// trait Words {
    ///     fn title(&self) -> &'static str;
    ///     fn pressed(&self, times: u32) -> String;
    /// }
    ///
    /// struct English;
    /// struct Kiswahili;
    ///
    /// impl Words for English {
    ///     fn title(&self) -> &'static str {
    ///         "Counter"
    ///     }
    ///     fn pressed(&self, times: u32) -> String {
    ///         match times {
    ///             1 => "Pressed once".to_owned(),
    ///             times => format!("Pressed {times} times"),
    ///         }
    ///     }
    /// }
    ///
    /// impl Words for Kiswahili {
    ///     fn title(&self) -> &'static str {
    ///         "Kihesabu"
    ///     }
    ///     fn pressed(&self, times: u32) -> String {
    ///         format!("Imebonyezwa mara {times}")
    ///     }
    /// }
    ///
    /// fn view(count: u32, kiswahili: bool) -> Window<()> {
    ///     let (words, language): (&dyn Words, _) = if kiswahili {
    ///         (&Kiswahili, "sw")
    ///     } else {
    ///         (&English, "en")
    ///     };
    ///     Window::new(words.title(), words.pressed(count)).language(language)
    /// }
    /// # drop(view(1, true));
    /// ```
    pub fn language(mut self, tag: impl AsRef<str>) -> Self {
        self.language = Some(tag.as_ref().into());
        self
    }

    /// What the program is sent when she presses a notification it had Windows show, or one
    /// of its buttons: what `message` makes of the words that the notification or the button
    /// [carries](crate::Notification::carries). Most often it shows the window and what the
    /// notification was about. With none, a press shows the window.
    ///
    /// Where the program has an [identity](crate::App::identity), a press made after the
    /// program has ended starts it again, and this is sent as its window opens.
    ///
    /// The words are the program's own, as it gave them to the notification: the link a
    /// press starts the program by carries a secret that only the program's own folder
    /// holds, and a link of anybody else's writing, as a page in a browser may hold one,
    /// tells the program nothing and only brings its window forward.
    pub fn on_notification(mut self, message: impl Fn(&str) -> M + 'static) -> Self {
        self.notification = Some(Rc::new(move |carried: String| message(&carried)));
        self
    }

    /// What she can start from the program's button on the taskbar and its entry in Start,
    /// in the list a right press opens there, whether or not the program runs: each as the
    /// words it carries and the words she reads, with what `message` makes of the words a task
    /// she took carries. A task taken while the program has ended starts it, and the message
    /// is sent as its window opens.
    ///
    /// It needs the program's [identity](crate::App::identity): without one no list is shown.
    /// The list stays as the latest drawing gave it after the program ends. As with a
    /// [notification](Self::on_notification), the words are the program's own and nobody
    /// else's link is taken for a task.
    ///
    /// ```
    /// use pamba_windows::Window;
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Task(String),
    /// }
    ///
    /// let window: Window<Message> = Window::new("Till", "").tasks(
    ///     [("new-bill", "New bill"), ("day", "Close the day")],
    ///     |carried| Message::Task(carried.to_owned()),
    /// );
    /// # drop(window);
    /// ```
    pub fn tasks<C: AsRef<str>, W: AsRef<str>>(
        mut self,
        tasks: impl IntoIterator<Item = (C, W)>,
        message: impl Fn(&str) -> M + 'static,
    ) -> Self {
        self.tasks = tasks
            .into_iter()
            .map(|(carried, words)| (carried.as_ref().into(), words.as_ref().into()))
            .collect();
        self.task = Some(Rc::new(move |carried: String| message(&carried)));
        self
    }

    /// What the program is sent when it is started again while it runs, as by its entry in
    /// Start or by a file of its kind opened: what `message` makes of the words that start
    /// was given, without the program's own path. A program with an
    /// [identity](crate::App::identity) runs once: the later start hands its words to the one
    /// that runs and ends. With none said here, a later start shows the window.
    ///
    /// The words are whatever that start was given, by her or by any program of hers: take
    /// them as a file opened from anywhere. A start by a link of the program's scheme that
    /// the program did not write comes with no words at all.
    pub fn on_launch(mut self, message: impl Fn(&[String]) -> M + 'static) -> Self {
        self.launch = Some(Rc::new(move |given: Vec<String>| message(&given)));
        self
    }

    /// A question asked over the window's content, while the program gives one: see
    /// [`Dialog`].
    pub fn dialog(mut self, dialog: Option<Dialog<M>>) -> Self {
        self.dialog = dialog;
        self
    }

    /// So many things wait for her: while any does, the window's button on the taskbar carries
    /// the count, which a screen reader says with `words`, and where more come to wait while
    /// she works in another window the button flashes once and stays lit until she comes back.
    /// A count of nought takes the mark away.
    pub fn waiting(mut self, count: u32, words: impl AsRef<str>) -> Self {
        self.waiting = (count > 0).then(|| (count, words.as_ref().into()));
        self
    }
}
