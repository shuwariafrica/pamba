//! What can be done with a thing, listed where she asks for it.

use std::rc::Rc;

use super::Sends;

/// One line of a [`Menu`].
pub(crate) enum MenuLine<M> {
    Item {
        words: Box<str>,
        press: Option<Sends<M>>,
        /// What is said of the act, where it cannot be undone.
        irreversible: Option<Box<str>>,
    },
    Separator,
    Submenu {
        words: Box<str>,
        lines: Vec<MenuLine<M>>,
    },
}

/// What can be done with a thing: a list that opens beside it. Given to any view with
/// [`menu`](super::Element::menu), it opens by the right button, a long press of a finger,
/// Shift+F10 and the menu key, where the pointer is or beside what holds the keyboard. Given to
/// a button that has no press of its own, the button's press opens it.
///
/// ```
/// use pamba_windows::view::{Element as _, Menu, View, text};
///
/// #[derive(Clone)]
/// enum Message {
///     Move,
///     Cancel,
///     Print,
/// }
///
/// fn visit(who: &str, over: bool) -> View<Message> {
///     text(who)
///         .menu(
///             Menu::new()
///                 .item("Move to another day", Message::Move)
///                 .item_if(!over, "Cancel the visit", Message::Cancel)
///                 .separator()
///                 .item("Print", Message::Print),
///         )
///         .into()
/// }
/// # let _ = visit("Goma Dirisha", false);
/// ```
pub struct Menu<M> {
    pub(crate) lines: Vec<MenuLine<M>>,
}

impl<M> Default for Menu<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> Menu<M> {
    /// A menu with nothing in it yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { lines: Vec::new() }
    }

    /// An act, by the `words` she reads, and what the program is sent when she takes it.
    #[must_use]
    pub fn item(mut self, words: impl AsRef<str>, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.lines.push(MenuLine::Item {
            words: words.as_ref().into(),
            press: Some(Rc::new(move || message.clone())),
            irreversible: None,
        });
        self
    }

    /// An act that cannot be undone, by the `words` she reads, with what says so in the
    /// program's own language, and what the program is sent when she takes it:
    /// `irreversible("Delete", "This cannot be undone", Message::Delete)`.
    ///
    /// It is drawn with a warning sign, a screen reader says `cannot` after its words, and it
    /// stands in what a model is told of the window. See
    /// [`Button::irreversible`](super::Button::irreversible).
    #[must_use]
    pub fn irreversible(
        mut self,
        words: impl AsRef<str>,
        cannot: impl AsRef<str>,
        message: impl Into<M>,
    ) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.lines.push(MenuLine::Item {
            words: words.as_ref().into(),
            press: Some(Rc::new(move || message.clone())),
            irreversible: Some(cannot.as_ref().into()),
        });
        self
    }

    /// An act that is offered only while `offered`: while it is not, it stands in its place and
    /// cannot be taken, so the menu keeps its shape and she sees that the act exists.
    #[must_use]
    pub fn item_if(mut self, offered: bool, words: impl AsRef<str>, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        if offered {
            return self.item(words, message);
        }
        self.lines.push(MenuLine::Item {
            words: words.as_ref().into(),
            press: None,
            irreversible: None,
        });
        self
    }

    /// A line between two groups of acts.
    #[must_use]
    pub fn separator(mut self) -> Self {
        self.lines.push(MenuLine::Separator);
        self
    }

    /// Acts that open beside a line of this menu, by the `words` of that line.
    #[must_use]
    pub fn submenu(mut self, words: impl AsRef<str>, menu: Self) -> Self {
        self.lines.push(MenuLine::Submenu {
            words: words.as_ref().into(),
            lines: menu.lines,
        });
        self
    }

    /// The message the act called `act` sends, where the menu offers it now. An act inside
    /// another's list is called by both with ` > ` between.
    pub(crate) fn taken(&self, act: &str) -> Option<M> {
        fn find<M>(lines: &[MenuLine<M>], under: &str, act: &str) -> Option<M> {
            lines.iter().find_map(|line| match line {
                MenuLine::Item { words, press, .. } => (format!("{under}{words}") == act)
                    .then(|| press.as_ref().map(|press| press()))
                    .flatten(),
                MenuLine::Separator => None,
                MenuLine::Submenu { words, lines } => {
                    find(lines, &format!("{under}{words} > "), act)
                }
            })
        }
        find(&self.lines, "", act)
    }

    /// Whether the menu holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}
