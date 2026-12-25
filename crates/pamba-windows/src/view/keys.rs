//! Keys a program takes for itself.

/// A key of the keyboard, by what is written on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyboardKey {
    /// A letter or a digit, written as its capital: `KeyboardKey::Char('K')`, `KeyboardKey::Char('1')`.
    Char(char),
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    /// Tab.
    Tab,
    /// The space bar.
    Space,
    /// Delete.
    Delete,
    /// The arrow to the left.
    Left,
    /// The arrow to the right.
    Right,
    /// The arrow up.
    Up,
    /// The arrow down.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// A function key: `KeyboardKey::F(6)` is F6.
    F(u8),
}

/// A letter or a digit is its key: `'K'`, `'1'`.
impl From<char> for KeyboardKey {
    fn from(letter: char) -> Self {
        Self::Char(letter)
    }
}

impl KeyboardKey {
    /// Windows' number of the key, where it has one.
    #[must_use]
    pub(crate) const fn code(self) -> Option<u32> {
        Some(match self {
            Self::Char(letter) => {
                let capital = letter.to_ascii_uppercase();
                if capital.is_ascii_uppercase() || capital.is_ascii_digit() {
                    capital as u32
                } else {
                    return None;
                }
            }
            Self::Enter => 0x0d,
            Self::Escape => 0x1b,
            Self::Tab => 0x09,
            Self::Space => 0x20,
            Self::Delete => 0x2e,
            Self::Left => 0x25,
            Self::Up => 0x26,
            Self::Right => 0x27,
            Self::Down => 0x28,
            Self::Home => 0x24,
            Self::End => 0x23,
            Self::PageUp => 0x21,
            Self::PageDown => 0x22,
            Self::F(number) => {
                if number >= 1 && number <= 24 {
                    0x6f + number as u32
                } else {
                    return None;
                }
            }
        })
    }
}

/// A key with the keys held as it is struck: what a window answers wherever the keyboard stands
/// in it.
///
/// ```
/// use pamba_windows::view::{KeyboardKey, Shortcut};
///
/// assert_eq!(Shortcut::ctrl('K').to_string(), "Ctrl+K");
/// assert_eq!(Shortcut::key(KeyboardKey::F(6)).shift().to_string(), "Shift+F6");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub(crate) key: KeyboardKey,
    pub(crate) ctrl: bool,
    pub(crate) shift: bool,
    pub(crate) alt: bool,
}

impl Shortcut {
    /// `key` alone. A letter, a digit or the space bar alone is what she types, so a window
    /// takes those only with Ctrl or Alt.
    #[must_use]
    pub fn key(key: impl Into<KeyboardKey>) -> Self {
        Self {
            key: key.into(),
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    /// `key` with Ctrl: `Shortcut::ctrl('K')`.
    #[must_use]
    pub fn ctrl(key: impl Into<KeyboardKey>) -> Self {
        Self::key(key).with_ctrl()
    }

    /// `key` with Alt.
    #[must_use]
    pub fn alt(key: impl Into<KeyboardKey>) -> Self {
        let mut made = Self::key(key);
        made.alt = true;
        made
    }

    /// With Ctrl held as well.
    #[must_use]
    pub const fn with_ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    /// With Shift held as well.
    #[must_use]
    pub const fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// Whether a window may take it: a key that types, struck with neither Ctrl nor Alt, is
    /// hers to type.
    #[must_use]
    pub(crate) const fn taken(&self) -> bool {
        self.ctrl || self.alt || !matches!(self.key, KeyboardKey::Char(_) | KeyboardKey::Space)
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (held, words) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if held {
                formatter.write_str(words)?;
            }
        }
        match self.key {
            KeyboardKey::Char(letter) => write!(formatter, "{}", letter.to_ascii_uppercase()),
            KeyboardKey::F(number) => write!(formatter, "F{number}"),
            KeyboardKey::PageUp => formatter.write_str("Page Up"),
            KeyboardKey::PageDown => formatter.write_str("Page Down"),
            other => write!(formatter, "{other:?}"),
        }
    }
}
