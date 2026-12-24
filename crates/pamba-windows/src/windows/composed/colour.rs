//! A paint as the numbers Windows' compositor takes, for what is drawn outside XAML's brushes:
//! a solid's material, a shade, a light.
//!
//! XAML resolves a theme's brush by itself. The compositor is given a colour, so a colour of
//! Windows' theme is stated here as WinUI's theme resources state it
//! (`microsoft-ui-xaml`, `Common_themeresources_any.xaml`), for how Windows draws now. The
//! person's accent is asked of Windows.

use windows_reactor::Color as EngineColor;

use super::bindings as b;
use crate::view::{Color, Paint, ThemeColor};
use crate::windows::appearance::Appearance;

/// A colour as red, green, blue and how solid it is, each from 0 to 1, as a screen holds it.
pub(crate) type Stated = [f64; 4];

const fn stated(color: EngineColor) -> Stated {
    [
        color.r as f64 / 255.0,
        color.g as f64 / 255.0,
        color.b as f64 / 255.0,
        color.a as f64 / 255.0,
    ]
}

const fn hex(digits: u32) -> Stated {
    [
        ((digits >> 16) & 0xff) as f64 / 255.0,
        ((digits >> 8) & 0xff) as f64 / 255.0,
        (digits & 0xff) as f64 / 255.0,
        1.0,
    ]
}

/// `over` laid on `ground` as solid as it says: one solid colour.
pub(crate) fn laid(over: Stated, ground: Stated) -> Stated {
    let solid = over[3];
    let mix = |above: f64, beneath: f64| above * solid + beneath * (1.0 - solid);
    [
        mix(over[0], ground[0]),
        mix(over[1], ground[1]),
        mix(over[2], ground[2]),
        1.0,
    ]
}

/// `of` as the engine's own colour.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each part is held between nought and one before it is made a byte"
)]
pub(crate) fn engine(of: Stated) -> EngineColor {
    let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    EngineColor::argb(byte(of[3]), byte(of[0]), byte(of[1]), byte(of[2]))
}

/// One of the steps of the person's accent, as Windows holds them.
fn accent(step: b::UIColorType, otherwise: Stated) -> Stated {
    b::UISettings::new()
        .and_then(|settings| settings.GetColorValue(step))
        .map_or(otherwise, |color| {
            [
                f64::from(color.R) / 255.0,
                f64::from(color.G) / 255.0,
                f64::from(color.B) / 255.0,
                1.0,
            ]
        })
}

/// A colour of Windows' theme for `appearance`, as one solid colour: where the theme states a
/// colour that lets the window through, it is laid on the window's ground.
pub(crate) fn theme(color: ThemeColor, appearance: Appearance) -> Stated {
    let contrast = match appearance {
        Appearance::Contrast(theme) => Some(theme),
        Appearance::Light | Appearance::Dark => None,
    };
    if let Some(theme) = contrast {
        return match color {
            ThemeColor::Accent => stated(theme.highlight.ground),
            ThemeColor::OnAccent => stated(theme.highlight.words),
            ThemeColor::AccentText => stated(theme.page.link),
            ThemeColor::TextDisabled => stated(theme.page.inactive),
            ThemeColor::Ground
            | ThemeColor::GroundSecondary
            | ThemeColor::Card
            | ThemeColor::SuccessGround
            | ThemeColor::CautionGround
            | ThemeColor::CriticalGround
            | ThemeColor::NeutralGround => stated(theme.page.ground),
            ThemeColor::Text
            | ThemeColor::TextSecondary
            | ThemeColor::TextTertiary
            | ThemeColor::CardEdge
            | ThemeColor::Divider
            | ThemeColor::Success
            | ThemeColor::Caution
            | ThemeColor::Critical
            | ThemeColor::Neutral => stated(theme.page.words),
        };
    }
    let dark = appearance == Appearance::Dark;
    let pick = |light: Stated, dark_one: Stated| if dark { dark_one } else { light };
    // What the program states for a key of the theme stands in Windows' place, the window's
    // ground among them, which what lets it through is laid on.
    let own = |color: ThemeColor| crate::windows::own::colour(color.key(), appearance).map(stated);
    let ground = own(ThemeColor::Ground).map_or_else(
        || pick(hex(0x00F3_F3F3), hex(0x0020_2020)),
        |own| Stated::from([own[0], own[1], own[2], 1.0]),
    );
    if let Some(own) = own(color) {
        return laid(own, ground);
    }
    let ink = |light: f64, dark_one: f64| {
        // Black in the light mode and white in the dark, as solid as the theme says.
        let (shade, solid) = if dark { (1.0, dark_one) } else { (0.0, light) };
        laid([shade, shade, shade, solid], ground)
    };
    match color {
        ThemeColor::Text => ink(0.894, 1.0),
        ThemeColor::TextSecondary => ink(0.62, 0.773),
        ThemeColor::TextTertiary | ThemeColor::Neutral => ink(0.447, 0.537),
        ThemeColor::TextDisabled => ink(0.361, 0.365),
        ThemeColor::Accent => {
            if dark {
                accent(b::UIColorType::AccentLight2, hex(0x0060_CDFF))
            } else {
                accent(b::UIColorType::AccentDark1, hex(0x0000_5FB8))
            }
        }
        ThemeColor::OnAccent => pick(hex(0x00FF_FFFF), hex(0x0000_0000)),
        ThemeColor::AccentText => {
            if dark {
                accent(b::UIColorType::AccentLight3, hex(0x0099_EBFF))
            } else {
                accent(b::UIColorType::AccentDark2, hex(0x0000_3E92))
            }
        }
        ThemeColor::Ground => ground,
        ThemeColor::GroundSecondary => pick(hex(0x00EE_EEEE), hex(0x001C_1C1C)),
        ThemeColor::Card => {
            if dark {
                laid([1.0, 1.0, 1.0, 0.051], ground)
            } else {
                laid([1.0, 1.0, 1.0, 0.702], ground)
            }
        }
        ThemeColor::CardEdge => ink(0.059, 0.098),
        ThemeColor::Divider => ink(0.059, 0.082),
        ThemeColor::Success => pick(hex(0x000F_7B0F), hex(0x006C_CB5F)),
        ThemeColor::SuccessGround => pick(hex(0x00DF_F6DD), hex(0x0039_3D1B)),
        ThemeColor::Caution => pick(hex(0x009D_5D00), hex(0x00FC_E100)),
        ThemeColor::CautionGround => pick(hex(0x00FF_F4CE), hex(0x0043_3519)),
        ThemeColor::Critical => pick(hex(0x00C4_2B1C), hex(0x00FF_99A4)),
        ThemeColor::CriticalGround => pick(hex(0x00FD_E7E9), hex(0x0044_2726)),
        ThemeColor::NeutralGround => ink(0.024, 0.031),
    }
}

/// `paint` as one colour for `appearance`. Colours that run take the first of them.
pub(crate) fn of(paint: &Paint, appearance: Appearance) -> Stated {
    let own = |color: &Color| {
        [
            f64::from(color.red) / 255.0,
            f64::from(color.green) / 255.0,
            f64::from(color.blue) / 255.0,
            f64::from(color.alpha) / 255.0,
        ]
    };
    match paint {
        Paint::Color(color) => own(color),
        Paint::Colors { light, dark } => own(if appearance.dark_ground() {
            dark
        } else {
            light
        }),
        Paint::Theme(color) => theme(*color, appearance),
        Paint::Gradient(gradient) => gradient
            .stops
            .first()
            .map_or([0.0, 0.0, 0.0, 0.0], |(_, first)| own(first)),
    }
}

/// A part of a colour as a screen holds it, as the light it stands for.
pub(crate) fn light(part: f64) -> f64 {
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::{light, of, theme};
    use crate::view::{Color, Paint, ThemeColor};
    use crate::windows::appearance::Appearance;

    #[test]
    fn a_colour_said_for_each_mode_is_drawn_in_hers() {
        let stone = Paint::colors(Color::rgb(255, 0, 0), Color::rgb(0, 0, 255));
        assert!(of(&stone, Appearance::Light)[0] > 0.9);
        assert!(of(&stone, Appearance::Dark)[2] > 0.9);
        assert!(of(&stone, Appearance::Dark)[0] < 0.1);
    }

    #[test]
    fn a_card_is_lighter_than_the_ground_it_lies_on_in_each_mode() {
        for mode in [Appearance::Light, Appearance::Dark] {
            let (card, ground) = (
                theme(ThemeColor::Card, mode),
                theme(ThemeColor::Ground, mode),
            );
            assert!(card[0] > ground[0], "{mode:?}");
            assert!((card[3] - 1.0).abs() < f64::EPSILON);
        }
    }

    #[test]
    fn light_runs_from_nought_to_one() {
        assert!(light(0.0).abs() < f64::EPSILON);
        assert!((light(1.0) - 1.0).abs() < 1e-9);
        assert!(light(0.5) < 0.5);
    }
}
