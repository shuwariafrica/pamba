use std::fmt::Debug;
use std::hash::Hash;
use std::panic::Location;

use windows_reactor::{Callback, View, WindowPlacement, WindowSize, WindowVisuals};

use crate::windows::appearance::Appearance;
use crate::windows::begins::Begins;
use crate::windows::clipboard::Uncopied;
use crate::windows::taskbar::Needs;
use crate::windows::told::Told;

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
    pub(crate) begin: Option<Begins>,
    pub(crate) title: Option<String>,
    pub(crate) visuals: Option<WindowVisuals>,
    pub(crate) sized: Option<Callback<WindowSize>>,
    pub(crate) appeared: Option<Callback<Appearance>>,
    pub(crate) placed: Option<Callback<WindowPlacement>>,
    pub(crate) active: Option<Callback<bool>>,
    pub(crate) told: Option<Callback<Told>>,
    pub(crate) copied: Option<Callback<Result<(), Uncopied>>>,
    pub(crate) needs: Needs,
}

impl Window {
    /// A window that holds `content`.
    pub fn new(content: impl Into<View>) -> Self {
        Self {
            content: content.into(),
            begin: None,
            title: None,
            visuals: None,
            sized: None,
            appeared: None,
            placed: None,
            active: None,
            told: None,
            copied: None,
            needs: Needs::none(),
        }
    }

    /// Where the keyboard begins: the program's foremost act in what is in front, or its mark for
    /// more, by the name its drawing gives that control with [`named`](crate::windows::Nameable::named) or
    /// that place with [`place`](crate::windows::place), as each drawing has it. The keyboard goes there
    /// when the window first shows with no step's ask waiting; when a step's ask comes to nothing
    /// in a drawing that took out the control holding the keyboard; and when a drawing with no ask
    /// waiting takes out that control and gives its name to no other, where the program put the
    /// keyboard on it, or where she brought the keyboard there herself and the part of a deck she
    /// worked in no longer begins her anywhere. Where the drawing gives the name to nothing, the
    /// keyboard goes on to the stop after that control, else to the window's first stop, and the
    /// program is told, at that moment, of a [`BeginningNotDrawn`](crate::logic::BeginningNotDrawn).
    #[track_caller]
    #[must_use]
    pub fn begins_at<K: Hash + Eq + Debug + 'static>(mut self, name: K) -> Self {
        self.begin = Some(Begins::new(name, Location::caller()));
        self
    }

    /// What needs her: while anything does, the window's taskbar button carries a mark with the
    /// count, `9+` past nine, which Windows says in the program's words; when more need her while
    /// the window is not in front, the button flashes once and stays lit until she brings the
    /// window forward. [`Needs::none`], as a window that names nothing, takes the mark away.
    #[must_use]
    pub fn needs(mut self, needs: Needs) -> Self {
        self.needs = needs;
        self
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

    /// Tells the program whether the window is the one she works in, at the start and whenever that
    /// changes. It is not while another program's window is in front, nor while a dialog of
    /// Windows' own, such as its picker of files, stands over it.
    #[must_use]
    pub fn on_active(mut self, active: Callback<bool>) -> Self {
        self.active = Some(active);
        self
    }

    /// Tells the program how Windows draws now - in the person's light colours, in her dark
    /// ones, or by her contrast theme - at the start and whenever it changes. A program keeps
    /// what it is told and resolves a [`FillColor`](crate::windows::ui::FillColor) with it.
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
    /// use pamba_windows::old::Window;
    /// use pamba_windows::old::ui::{Callback, TextBlock};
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
    /// [`copies`](crate::windows::copies): put on the clipboard, or why not. A key that found no copies to
    /// make tells nothing.
    #[must_use]
    pub fn on_copied(mut self, copied: Callback<Result<(), Uncopied>>) -> Self {
        self.copied = Some(copied);
        self
    }
}
