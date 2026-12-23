//! What a thing is drawn in: a colour of the program's, or one of Windows' theme.

/// A colour: red, green and blue, and how much of what is beneath shows through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red, from 0 to 255.
    pub red: u8,
    /// Green, from 0 to 255.
    pub green: u8,
    /// Blue, from 0 to 255.
    pub blue: u8,
    /// How solid the colour is: 255 covers what is beneath and 0 is not seen.
    pub alpha: u8,
}

impl Color {
    /// Nothing: what is beneath shows whole.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// A solid colour.
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, 255)
    }

    /// A colour that lets what is beneath show through.
    #[must_use]
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// A solid colour from the six digits a designer writes: `Color::hex(0x00_78_D4)`.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "each part is masked to a byte"
    )]
    pub const fn hex(digits: u32) -> Self {
        Self::rgb(
            ((digits >> 16) & 0xff) as u8,
            ((digits >> 8) & 0xff) as u8,
            (digits & 0xff) as u8,
        )
    }

    /// This colour, as solid as `alpha` says.
    #[must_use]
    pub const fn with_alpha(mut self, alpha: u8) -> Self {
        self.alpha = alpha;
        self
    }
}

/// A colour of Windows' theme, by what it is for. Windows draws each for the person's light or
/// dark mode, and under a contrast theme puts the theme's own colour in its place, so what is
/// drawn with these is read by everybody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ThemeColor {
    /// Words read first.
    Text,
    /// Words read second.
    TextSecondary,
    /// Words read third: a unit beside its figure, an hour on an axis.
    TextTertiary,
    /// Words of what cannot be used now.
    TextDisabled,
    /// The person's accent: what is hers now, what is chosen, the foremost press.
    Accent,
    /// Words drawn in the accent on the window's ground.
    AccentText,
    /// The window's own ground.
    Ground,
    /// The window's ground, one step back.
    GroundSecondary,
    /// The ground of a card: what belongs together, a step above what it lies on.
    Card,
    /// The edge of a card.
    CardEdge,
    /// A line between parts of one thing.
    Divider,
    /// What is well, as a mark, a word or an edge.
    Success,
    /// The ground beneath what is well.
    SuccessGround,
    /// What asks for care.
    Caution,
    /// The ground beneath what asks for care.
    CautionGround,
    /// What is wrong.
    Critical,
    /// The ground beneath what is wrong.
    CriticalGround,
    /// What is neither well nor wrong, as a mark or an edge.
    Neutral,
    /// The ground beneath what is neither.
    NeutralGround,
}

/// What a thing is drawn in.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Paint {
    /// A colour of the program's own. It is the same in every mode, so the program answers for
    /// its contrast; under a contrast theme Windows may put the theme's colour in its place.
    Color(Color),
    /// A colour of Windows' theme.
    Theme(ThemeColor),
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Self::Color(color)
    }
}

impl From<ThemeColor> for Paint {
    fn from(color: ThemeColor) -> Self {
        Self::Theme(color)
    }
}
