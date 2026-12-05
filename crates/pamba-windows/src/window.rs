use windows_reactor::{Callback, View, WindowPlacement, WindowSize, WindowVisuals};

use crate::appearance::Appearance;
use crate::clipboard::Uncopied;
use crate::told::Told;

/// One window as a program's present state has it: what it holds, and what it says of itself.
///
/// A pointer's press moves the keyboard only onto something that takes it: a press on the ground,
/// on words or on the title band leaves the keyboard where it stood.
///
/// Where the keyboard stands is marked by Windows, on a control by its own style and on anything
/// else that takes the keyboard, such as a border made a stop, as on a control: after a key of
/// hers, and after the program's ask where her last input was a key, never after a pointer's
/// press. A field of one line (a text box, a secret's box, the box of a find) holds its text
/// selected when the keyboard comes to it by a key of hers that moved it or by the program's ask,
/// so that what she types replaces what it held. Her pointer's press places her caret, Windows'
/// own moves (the window coming forward, a menu or a list closing) leave her text and caret as
/// they were, and words on several lines are never selected.
#[derive(Debug)]
pub struct Window {
    pub(crate) content: View,
    pub(crate) title: Option<String>,
    pub(crate) visuals: Option<WindowVisuals>,
    pub(crate) sized: Option<Callback<WindowSize>>,
    pub(crate) appeared: Option<Callback<Appearance>>,
    pub(crate) placed: Option<Callback<WindowPlacement>>,
    pub(crate) told: Option<Callback<Told>>,
    pub(crate) copied: Option<Callback<Result<(), Uncopied>>>,
}

impl Window {
    /// A window that holds `content`.
    pub fn new(content: impl Into<View>) -> Self {
        Self {
            content: content.into(),
            title: None,
            visuals: None,
            sized: None,
            appeared: None,
            placed: None,
            told: None,
            copied: None,
        }
    }

    /// What the title bar, the taskbar and a screen reader call the window.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The window's backdrop, theme, icon, the place and size it first takes and the sizes it may
    /// take.
    #[must_use]
    pub fn visuals(mut self, visuals: WindowVisuals) -> Self {
        self.visuals = Some(visuals);
        self
    }

    /// Tells the program the size of the window's inside, in device-independent pixels, at the
    /// start and whenever it changes.
    #[must_use]
    pub fn on_size(mut self, sized: Callback<WindowSize>) -> Self {
        self.sized = Some(sized);
        self
    }

    /// Tells the program where the window stands on the screen and how large it is, in the
    /// screen's own pixels, at the start and whenever she moves or sizes it: what a program keeps
    /// to open its window where she left it.
    #[must_use]
    pub fn on_placement(mut self, placed: Callback<WindowPlacement>) -> Self {
        self.placed = Some(placed);
        self
    }

    /// Tells the program how Windows draws now - in the person's light colours, in her dark
    /// ones, or by her contrast theme - at the start and whenever it changes. A program keeps
    /// what it is told and resolves a [`FillColor`](crate::ui::FillColor) with it.
    #[must_use]
    pub fn on_appearance(mut self, appeared: Callback<Appearance>) -> Self {
        self.appeared = Some(appeared);
        self
    }

    /// Tells the program of what the layer found and dealt with. An unfilled start is told once,
    /// at the check that ends the layer's mends, a second or two after the window first stands. A
    /// slip in a drawing is told once that drawing stands, at the first drawing of each run of
    /// drawings that slip so. A window that stood right and drawings that slip nowhere tell
    /// nothing.
    ///
    /// ```
    /// use pamba_windows::Window;
    /// use pamba_windows::ui::{Callback, TextBlock};
    ///
    /// // A program that keeps its own log writes each line there.
    /// let window = Window::new(TextBlock::new().text("Ready"))
    ///     .on_told(Callback::new(|told| eprintln!("the window: {told}")));
    /// # drop(window);
    /// ```
    #[must_use]
    pub fn on_told(mut self, told: Callback<Told>) -> Self {
        self.told = Some(told);
        self
    }

    /// Tells the program what came of each copy Ctrl+C or Ctrl+Insert made on a border of
    /// [`copies`](crate::copies): put on the clipboard, or why not. A key that found no copies to
    /// make tells nothing.
    #[must_use]
    pub fn on_copied(mut self, copied: Callback<Result<(), Uncopied>>) -> Self {
        self.copied = Some(copied);
        self
    }
}
