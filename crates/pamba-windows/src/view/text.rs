//! Words.

use super::{Paint, element};

/// What words are read as, which decides their size and weight: Windows' own steps of type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextStyle {
    /// What is read beside something else: a time, a unit, a label. 12 effective pixels.
    Caption,
    /// Running words. 14.
    #[default]
    Body,
    /// Running words that stand out. 14, semibold.
    Strong,
    /// Running words set larger. 18.
    Large,
    /// The heading of a part. 20, semibold.
    Subtitle,
    /// The heading of a page. 28, semibold.
    Title,
    /// The heading of a whole window. 40, semibold.
    LargeTitle,
    /// A figure that is the one thing a page says. 68, semibold.
    Display,
}

impl TextStyle {
    /// The size of the style's letters, in effective pixels, before the person's own text size
    /// is applied.
    #[must_use]
    pub const fn size(self) -> f64 {
        match self {
            Self::Caption => 12.0,
            Self::Body | Self::Strong => 14.0,
            Self::Large => 18.0,
            Self::Subtitle => 20.0,
            Self::Title => 28.0,
            Self::LargeTitle => 40.0,
            Self::Display => 68.0,
        }
    }

    /// The weight of the style's letters.
    #[must_use]
    pub const fn weight(self) -> Weight {
        match self {
            Self::Caption | Self::Body | Self::Large => Weight::Regular,
            Self::Strong | Self::Subtitle | Self::Title | Self::LargeTitle | Self::Display => {
                Weight::Semibold
            }
        }
    }
}

/// How heavy letters are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Weight {
    /// Lighter than running words.
    Light,
    /// Running words.
    #[default]
    Regular,
    /// Between regular and bold: Windows' weight for a heading.
    Semibold,
    /// Bold.
    Bold,
}

/// What a [`Text`] holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextSpec {
    pub(crate) words: Box<str>,
    pub(crate) style: TextStyle,
    pub(crate) size: Option<f64>,
    pub(crate) weight: Option<Weight>,
    /// The typeface the letters are set in, by the name Windows knows it by; `None` is Windows' own.
    pub(crate) typeface: Option<Box<str>>,
    pub(crate) paint: Option<Paint>,
    /// The most lines the words take; `None` wraps to as many as they need.
    pub(crate) lines: Option<u32>,
    pub(crate) selectable: Option<bool>,
    pub(crate) centered: bool,
    /// What the words follow by themselves: a number they run to, a time they tell.
    pub(crate) follows: Option<super::live::Follows>,
}

element! {
    /// Words, as [`text`] gives them.
    Text<M>(TextSpec) => Text
}

/// Words. They wrap onto as many lines as they need unless [`Text::one_line`] or
/// [`Text::lines`] says otherwise, and a person can select and copy them where they stand in
/// nothing she presses.
///
/// ```
/// use pamba_windows::view::{TextStyle, View, column, text};
///
/// fn heading() -> View<()> {
///     column((
///         text("Today").style(TextStyle::Title),
///         text("3 visits, 1 waiting").secondary(),
///     ))
///     .into()
/// }
/// # let _ = heading();
/// ```
pub fn text<M>(words: impl AsRef<str>) -> Text<M> {
    Text {
        attrs: super::Attrs::default(),
        spec: TextSpec {
            words: words.as_ref().into(),
            style: TextStyle::Body,
            size: None,
            weight: None,
            typeface: None,
            paint: None,
            lines: None,
            selectable: None,
            centered: false,
            follows: None,
        },
    }
}

impl<M> Text<M> {
    /// What the words are read as.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Read beside something else: [`TextStyle::Caption`].
    pub fn caption(self) -> Self {
        self.style(TextStyle::Caption)
    }

    /// Running words that stand out: [`TextStyle::Strong`].
    pub fn strong(self) -> Self {
        self.style(TextStyle::Strong)
    }

    /// The size of the letters, in effective pixels, in place of the style's own.
    pub fn size(mut self, size: f64) -> Self {
        self.spec.size = Some(size);
        self
    }

    /// The weight of the letters, in place of the style's own.
    pub fn weight(mut self, weight: Weight) -> Self {
        self.spec.weight = Some(weight);
        self
    }

    /// The typeface the letters are set in, by the name Windows knows it by, in place of the one
    /// Windows gives a program's words: figures that stand in columns read better in a face made
    /// for figures, such as `"Bahnschrift"`, which every Windows 11 computer has. Where the
    /// computer has no typeface of that name Windows draws the words in its own, so a face that
    /// does not ship with Windows is a wish and never something a drawing may rest on.
    pub fn typeface(mut self, name: impl AsRef<str>) -> Self {
        self.spec.typeface = Some(name.as_ref().into());
        self
    }

    /// What the letters are drawn in.
    pub fn paint(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.paint = Some(paint.into());
        self
    }

    /// Drawn as words read second: Windows' own colour for them, which keeps its contrast in
    /// every mode and under a contrast theme.
    pub fn secondary(self) -> Self {
        self.paint(super::ThemeColor::TextSecondary)
    }

    /// The words stay on one line and end in an ellipsis where the room ends.
    pub fn one_line(self) -> Self {
        self.lines(1)
    }

    /// The words take at most `lines` lines and end in an ellipsis where they would take more.
    pub fn lines(mut self, lines: u32) -> Self {
        self.spec.lines = Some(lines.max(1));
        self
    }

    /// Whether a person can select and copy the words. Words inside something she presses are
    /// never selected, whatever this says.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.spec.selectable = Some(selectable);
        self
    }

    /// Each line stands in the middle of the text's width.
    pub fn centered_lines(mut self) -> Self {
        self.spec.centered = true;
        self
    }
}
