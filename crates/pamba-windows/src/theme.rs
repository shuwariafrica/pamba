//! A program's own colours in place of Windows' theme's, for the whole program.

use std::borrow::Cow;
use std::fmt::Write as _;

use crate::view::{Color, ThemeColor};

/// A program's own colours for the theme's keys, and how round its corners are: stated once,
/// for the whole program, with [`App::theme`](crate::App::theme).
///
/// Every colour is stated twice, for her light colours and for her dark ones, and the window
/// follows her as she changes between them while the program runs. Under a contrast theme
/// nothing stated here is drawn: Windows' own colours for her theme stand everywhere, since
/// she asked for them.
///
/// What is stated is drawn wherever the key is: by every view of this crate that takes a
/// [`ThemeColor`], by what the crate draws itself, such as a [`level`](crate::view::level), a
/// shadow and a solid, and by Windows' own controls, whose looks read the same keys.
///
/// ```
/// use pamba_windows::Theme;
/// use pamba_windows::view::{Color, ThemeColor};
///
/// // A house's own tones: a warm page, cards a step lighter, and tight corners.
/// fn house() -> Theme {
///     Theme::new()
///         .color(ThemeColor::Ground, Color::hex(0xE2_DF_D9), Color::hex(0x10_12_16))
///         .color(ThemeColor::Card, Color::hex(0xF4_F2_EE), Color::hex(0x1A_1D_23))
///         .color(ThemeColor::CardEdge, Color::rgba(0, 0, 0, 24), Color::rgba(255, 255, 255, 20))
///         // What `ThemeColor` does not name is named as Windows names it.
///         .resource("ButtonBackground", Color::hex(0xFF_FF_FF), Color::hex(0x24_28_30))
///         .corners(2.0)
/// }
/// # let _ = house();
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Theme {
    /// Each key with its colour in the light mode and in the dark.
    colors: Vec<(Cow<'static, str>, Color, Color)>,
    corners: Option<f64>,
    overlay_corners: Option<f64>,
}

impl Theme {
    /// Windows' own theme, with nothing of the program's stated yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            colors: Vec::new(),
            corners: None,
            overlay_corners: None,
        }
    }

    /// `color` of the theme is drawn in `light` where her colours are light and in `dark`
    /// where they are dark. A colour stated twice is as it was last stated.
    ///
    /// The [accent](ThemeColor::Accent) is hers, set in Windows, and is left to her unless a
    /// program states one here. One that does states [`ThemeColor::OnAccent`] with it, since
    /// the words on an accent are only legible as a pair with it.
    #[must_use]
    pub fn color(self, color: ThemeColor, light: Color, dark: Color) -> Self {
        self.stated(Cow::Borrowed(color.key()), light, dark)
    }

    /// A colour of Windows' theme by the name of its resource, for what [`ThemeColor`] does not
    /// name: the ground of a button (`ButtonBackground`), of a field
    /// (`TextControlBackground`), of a control at rest (`ControlFillColorDefaultBrush`).
    /// Windows' controls each read keys of their own, which WinUI's theme resources list
    /// (`microsoft-ui-xaml`, the `*_themeresources.xaml` of each control); a key Windows does
    /// not read changes nothing. A name that holds anything but letters, figures and `_` is
    /// not a resource's name and is left out.
    #[must_use]
    pub fn resource(self, key: impl Into<String>, light: Color, dark: Color) -> Self {
        self.stated(Cow::Owned(key.into()), light, dark)
    }

    fn stated(mut self, key: Cow<'static, str>, light: Color, dark: Color) -> Self {
        let sound = !key.is_empty()
            && key
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '_');
        if sound {
            self.colors.retain(|(held, ..)| *held != key);
            self.colors.push((key, light, dark));
        }
        self
    }

    /// How round the corners of Windows' controls are: buttons, fields, boxes that are
    /// ticked. Windows draws them at 4.
    #[must_use]
    pub const fn corners(mut self, radius: f64) -> Self {
        self.corners = Some(radius);
        self
    }

    /// How round the corners are of what stands over the window: a menu, a flyout, a dialog,
    /// a tooltip. Windows draws them at 8.
    #[must_use]
    pub const fn overlay_corners(mut self, radius: f64) -> Self {
        self.overlay_corners = Some(radius);
        self
    }

    /// Whether nothing is stated.
    #[cfg_attr(not(windows), allow(dead_code, reason = "read by the window alone"))]
    pub(crate) fn is_empty(&self) -> bool {
        self.colors.is_empty() && self.corners.is_none() && self.overlay_corners.is_none()
    }

    /// The program's colour for the resource `key`, in the dark mode or the light.
    #[cfg_attr(not(windows), allow(dead_code, reason = "read by the window alone"))]
    pub(crate) fn own(&self, key: &str, dark: bool) -> Option<Color> {
        self.colors
            .iter()
            .find(|(held, ..)| held == key)
            .map(|(_, light, dark_one)| if dark { *dark_one } else { *light })
    }

    /// The theme as the markup of a dictionary of resources, which the application's own
    /// resources take in after Windows'. A key that names a brush is given the colour of the
    /// same name too, as Windows states each: `CardBackgroundFillColorDefaultBrush` and
    /// `CardBackgroundFillColorDefault`.
    #[cfg_attr(not(windows), allow(dead_code, reason = "read by the window alone"))]
    pub(crate) fn markup(&self) -> String {
        let hex = |color: Color| {
            format!(
                "#{:02X}{:02X}{:02X}{:02X}",
                color.alpha, color.red, color.green, color.blue
            )
        };
        let mut markup = String::from(
            "<ResourceDictionary \
             xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' \
             xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>\
             <ResourceDictionary.ThemeDictionaries>",
        );
        for (mode, dark) in [("Light", false), ("Dark", true)] {
            let _ = write!(markup, "<ResourceDictionary x:Key='{mode}'>");
            for (key, light, dark_one) in &self.colors {
                let color = hex(if dark { *dark_one } else { *light });
                let _ = write!(markup, "<SolidColorBrush x:Key='{key}' Color='{color}'/>");
                if let Some(named) = key.strip_suffix("Brush").filter(|named| !named.is_empty()) {
                    let _ = write!(markup, "<Color x:Key='{named}'>{color}</Color>");
                }
            }
            markup.push_str("</ResourceDictionary>");
        }
        // A contrast theme is hers and Windows': a dictionary that states nothing for it. With none,
        // Windows reads the light one under a contrast theme, and the program's light ground stood
        // under the theme's own white words.
        markup.push_str("<ResourceDictionary x:Key='HighContrast'/>");
        markup.push_str("</ResourceDictionary.ThemeDictionaries>");
        for (key, radius) in [
            ("ControlCornerRadius", self.corners),
            ("OverlayCornerRadius", self.overlay_corners),
        ] {
            if let Some(radius) = radius.filter(|radius| radius.is_finite() && *radius >= 0.0) {
                let _ = write!(
                    markup,
                    "<CornerRadius x:Key='{key}'>{radius}</CornerRadius>"
                );
            }
        }
        markup.push_str("</ResourceDictionary>");
        markup
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;
    use crate::view::{Color, ThemeColor};

    #[test]
    fn a_colour_is_stated_for_each_mode_and_the_last_statement_stands() {
        let theme = Theme::new()
            .color(ThemeColor::Card, Color::rgb(1, 2, 3), Color::rgb(4, 5, 6))
            .color(ThemeColor::Card, Color::rgb(7, 8, 9), Color::rgb(4, 5, 6));
        let key = ThemeColor::Card.key();
        assert_eq!(theme.own(key, false), Some(Color::rgb(7, 8, 9)));
        assert_eq!(theme.own(key, true), Some(Color::rgb(4, 5, 6)));
        assert_eq!(theme.own(ThemeColor::Text.key(), false), None);
    }

    #[test]
    fn a_name_that_is_no_resources_name_is_left_out_of_the_markup() {
        let theme = Theme::new()
            .resource(
                "ButtonBackground",
                Color::rgb(255, 255, 255),
                Color::rgb(0, 0, 0),
            )
            .resource("x' /><Evil", Color::rgb(1, 1, 1), Color::rgb(1, 1, 1))
            .corners(2.0);
        let markup = theme.markup();
        assert!(markup.contains("<SolidColorBrush x:Key='ButtonBackground' Color='#FFFFFFFF'/>"));
        assert!(markup.contains("<CornerRadius x:Key='ControlCornerRadius'>2</CornerRadius>"));
        assert!(!markup.contains("Evil"));
        assert!(!markup.contains("OverlayCornerRadius"));
    }

    #[test]
    fn nothing_is_stated_for_a_contrast_theme_which_is_left_to_windows() {
        let markup = Theme::new()
            .color(
                ThemeColor::Ground,
                Color::rgb(226, 223, 217),
                Color::rgb(18, 22, 27),
            )
            .markup();
        assert!(
            markup.contains("<ResourceDictionary x:Key='HighContrast'/>"),
            "a dictionary of its own, and empty: {markup}"
        );
        assert_eq!(
            markup.matches("SolidColorBrush").count(),
            2,
            "one for light and one for dark"
        );
    }

    #[test]
    fn a_brush_is_given_the_colour_of_its_name_too() {
        let theme = Theme::new().color(
            ThemeColor::Card,
            Color::rgba(255, 255, 255, 128),
            Color::rgb(0, 0, 0),
        );
        let markup = theme.markup();
        assert!(markup.contains("<Color x:Key='CardBackgroundFillColorDefault'>#80FFFFFF</Color>"));
    }
}
