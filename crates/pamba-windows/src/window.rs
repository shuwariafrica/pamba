//! A window, as a value the program's drawing returns.

use crate::view::View;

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
}
