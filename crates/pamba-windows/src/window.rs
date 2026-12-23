//! A window, as a value the program's drawing returns.

use std::rc::Rc;

use crate::view::{Sends, SendsOf, Shortcut, View};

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
    pub(crate) placement: Option<Placement>,
    pub(crate) placed: Option<SendsOf<Placement, M>>,
    pub(crate) sized: Option<SendsOf<(f64, f64), M>>,
    pub(crate) active: Option<SendsOf<bool, M>>,
    pub(crate) waiting: Option<(u32, Box<str>)>,
    pub(crate) shortcuts: Vec<(Shortcut, Sends<M>)>,
    pub(crate) bar: Option<(View<M>, View<M>)>,
    pub(crate) dialog: Option<Dialog<M>>,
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
///             "Her visits and what she owes go with her. This cannot be undone.",
///             "Keep",
///             Message::Keep,
///         )
///         .primary("Delete", Message::Delete)
///     }))
/// }
/// # let _ = view(Some("Asha Mwangi"));
/// ```
#[must_use = "a dialog is shown only where a window is given it"]
pub struct Dialog<M> {
    pub(crate) title: Box<str>,
    pub(crate) content: View<M>,
    pub(crate) primary: Option<(Box<str>, Option<Sends<M>>)>,
    pub(crate) secondary: Option<(Box<str>, Option<Sends<M>>)>,
    pub(crate) close: (Box<str>, Sends<M>),
}

impl<M> Dialog<M> {
    /// A dialog called `title`, holding `content`, which is words or any view, with the press
    /// that puts it down: its `close` words and what the program is sent when she presses it or
    /// Escape.
    pub fn new(
        title: impl Into<Box<str>>,
        content: impl Into<View<M>>,
        close: impl Into<Box<str>>,
        message: impl Into<M>,
    ) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        Self {
            title: title.into(),
            content: content.into(),
            primary: None,
            secondary: None,
            close: (close.into(), Rc::new(move || message.clone())),
        }
    }

    /// The press the dialog most asks for, drawn in her accent, which Enter also takes: its
    /// words and what the program is sent.
    pub fn primary(mut self, words: impl Into<Box<str>>, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.primary = Some((words.into(), Some(Rc::new(move || message.clone()))));
        self
    }

    /// As [`primary`](Self::primary), and it can be pressed only while `offered`: a form in a
    /// dialog whose answer is not yet whole.
    pub fn primary_if(
        mut self,
        offered: bool,
        words: impl Into<Box<str>>,
        message: impl Into<M>,
    ) -> Self
    where
        M: Clone + 'static,
    {
        if offered {
            return self.primary(words, message);
        }
        self.primary = Some((words.into(), None));
        self
    }

    /// A second press beside the first: its words and what the program is sent.
    pub fn secondary(mut self, words: impl Into<Box<str>>, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.secondary = Some((words.into(), Some(Rc::new(move || message.clone()))));
        self
    }
}

impl<M> Window<M> {
    /// A window called `title`, which its title bar, the taskbar and a screen reader say, holding
    /// `content`.
    pub fn new(title: impl Into<Box<str>>, content: impl Into<View<M>>) -> Self {
        Self {
            title: title.into(),
            content: content.into(),
            size: None,
            least: None,
            backdrop: Backdrop::default(),
            placement: None,
            placed: None,
            sized: None,
            active: None,
            waiting: None,
            shortcuts: Vec::new(),
            bar: None,
            dialog: None,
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
    /// types, with neither Ctrl nor Alt, is hers to type and is not taken.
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
    pub fn waiting(mut self, count: u32, words: impl Into<Box<str>>) -> Self {
        self.waiting = (count > 0).then(|| (count, words.into()));
        self
    }
}
