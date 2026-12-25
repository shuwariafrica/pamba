//! What a thing is drawn in: a colour of the program's, one of Windows' theme, or colours that
//! run into one another.

use std::rc::Rc;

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
    /// Words and signs that stand on a ground of the [accent](Self::Accent).
    OnAccent,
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

impl ThemeColor {
    /// The name of the brush Windows' theme holds for this colour, as its resources name it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Text => "TextFillColorPrimaryBrush",
            Self::TextSecondary => "TextFillColorSecondaryBrush",
            Self::TextTertiary => "TextFillColorTertiaryBrush",
            Self::TextDisabled => "TextFillColorDisabledBrush",
            Self::Accent => "AccentFillColorDefaultBrush",
            Self::OnAccent => "TextOnAccentFillColorPrimaryBrush",
            Self::AccentText => "AccentTextFillColorPrimaryBrush",
            Self::Ground => "SolidBackgroundFillColorBaseBrush",
            Self::GroundSecondary => "SolidBackgroundFillColorSecondaryBrush",
            Self::Card => "CardBackgroundFillColorDefaultBrush",
            Self::CardEdge => "CardStrokeColorDefaultBrush",
            Self::Divider => "DividerStrokeColorDefaultBrush",
            Self::Success => "SystemFillColorSuccessBrush",
            Self::SuccessGround => "SystemFillColorSuccessBackgroundBrush",
            Self::Caution => "SystemFillColorCautionBrush",
            Self::CautionGround => "SystemFillColorCautionBackgroundBrush",
            Self::Critical => "SystemFillColorCriticalBrush",
            Self::CriticalGround => "SystemFillColorCriticalBackgroundBrush",
            Self::Neutral => "SystemFillColorNeutralBrush",
            Self::NeutralGround => "SystemFillColorNeutralBackgroundBrush",
        }
    }
}

/// Colours that run into one another along a line across what they fill.
///
/// The line's ends are given as shares of the filled thing's own box: `(0.0, 0.0)` is its top
/// left corner and `(1.0, 1.0)` its bottom right.
///
/// ```
/// use pamba_windows::view::{Color, Gradient};
///
/// // From the top down: clear at the top, a tenth of black at the foot.
/// let shade = Gradient::down([Color::TRANSPARENT, Color::rgba(0, 0, 0, 26)]);
/// # let _ = shade;
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub(crate) from: (f64, f64),
    pub(crate) to: (f64, f64),
    pub(crate) stops: Rc<[(f64, Color)]>,
}

impl Gradient {
    /// `colors` spaced evenly from left to right.
    #[must_use]
    pub fn across(colors: impl IntoIterator<Item = Color>) -> Self {
        Self::along((0.0, 0.5), (1.0, 0.5), evenly(colors))
    }

    /// `colors` spaced evenly from the top down.
    #[must_use]
    pub fn down(colors: impl IntoIterator<Item = Color>) -> Self {
        Self::along((0.5, 0.0), (0.5, 1.0), evenly(colors))
    }

    /// Each colour of `stops` at its share of the way along the line from `from` to `to`.
    #[must_use]
    pub fn along(
        from: (f64, f64),
        to: (f64, f64),
        stops: impl IntoIterator<Item = (f64, Color)>,
    ) -> Self {
        Self {
            from,
            to,
            stops: stops.into_iter().collect(),
        }
    }
}

fn evenly(colors: impl IntoIterator<Item = Color>) -> Vec<(f64, Color)> {
    let colors: Vec<Color> = colors.into_iter().collect();
    #[allow(
        clippy::cast_precision_loss,
        reason = "a gradient holds a handful of colours"
    )]
    let last = colors.len().saturating_sub(1).max(1) as f64;
    colors
        .into_iter()
        .enumerate()
        .map(|(at, color)| {
            #[allow(
                clippy::cast_precision_loss,
                reason = "a gradient holds a handful of colours"
            )]
            (at as f64 / last, color)
        })
        .collect()
}

/// What a thing is drawn in.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Paint {
    /// A colour of the program's own. It is the same in every mode, so the program answers for
    /// its contrast; under a contrast theme Windows may put the theme's colour in its place.
    Color(Color),
    /// A colour of the program's own for each mode, as [`Paint::colors`] gives it.
    Colors {
        /// What it is where her colours are light.
        light: Color,
        /// What it is where her colours are dark.
        dark: Color,
    },
    /// A colour of Windows' theme.
    Theme(ThemeColor),
    /// Colours that run into one another along a line. Words take the first of them.
    Gradient(Gradient),
}

impl Paint {
    /// A colour of the program's own, said once for each mode: `light` where her colours are
    /// light and `dark` where they are dark. The window follows her as she changes between
    /// them while the program runs.
    ///
    /// It is how a place keeps its own materials by day and by night. A floor that is pale
    /// stone by day is dark stone by night, and the theme's words on it are read in both; a
    /// floor said as one [`Color`] stays a pale slab in a dark window, with the theme's white
    /// words lost on it.
    ///
    /// ```
    /// use pamba_windows::view::{Color, Paint};
    ///
    /// const FLOOR: Paint = Paint::colors(Color::hex(0xE4_E0_D8), Color::hex(0x2B_2D_31));
    /// const WOOD: Paint = Paint::colors(Color::hex(0xF4_F1_EB), Color::hex(0x3A_3D_44));
    /// # let _ = (FLOOR, WOOD);
    /// ```
    ///
    /// Under a contrast theme the one nearer her theme's own ground is taken, and Windows may
    /// put the theme's colour in its place.
    #[must_use]
    pub const fn colors(light: Color, dark: Color) -> Self {
        Self::Colors { light, dark }
    }
}

impl From<Gradient> for Paint {
    fn from(gradient: Gradient) -> Self {
        Self::Gradient(gradient)
    }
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
