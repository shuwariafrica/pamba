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

/// How strongly one solid colour stands on another, to one, as WCAG 2 reckons it.
fn stands(one: Stated, other: Stated) -> f64 {
    let weight = |of: Stated| 0.2126 * light(of[0]) + 0.7152 * light(of[1]) + 0.0722 * light(of[2]);
    let (one, other) = (weight(one), weight(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// The ground a scene's own colours are judged against under a contrast theme: the scene's
/// own ground where it is a colour of the program's, else the window's, each as it is by day.
/// A place is judged in its day's colours whatever the theme's own ground is, so that it is
/// the same drawing under a dark contrast theme and under a light one.
pub(crate) fn against(ground: Option<&Paint>) -> Stated {
    let window = hex(0x00F3_F3F3);
    match ground {
        Some(paint @ (Paint::Color(_) | Paint::Colors { .. } | Paint::Gradient(_))) => {
            laid(of(paint, Appearance::Light), window)
        }
        _ => window,
    }
}

/// What a solid painted in `paint` is as a line drawing, under a contrast theme: what it is
/// filled with, and what its edges are drawn in. Nothing where no contrast theme is on.
///
/// A contrast theme has a ground, words, and a pair for what is chosen, and nothing between.
/// A colour of Windows' theme is the theme's own for it. A colour of the program's own is the
/// theme's words where by day it stands out from the scene's `against` (three to one or
/// more), or is `exact`, a colour that is itself the fact; else it is the theme's ground. So
/// what is a dark thing on a pale floor by day is a filled thing among empty ones. The edges
/// are drawn in the other of the pair, and the last of what is given says whether the fill is
/// the one that stands out from the page.
pub(crate) fn lined(
    paint: &Paint,
    exact: bool,
    appearance: Appearance,
    against: Stated,
) -> Option<(Stated, Stated, bool)> {
    let Appearance::Contrast(held) = appearance else {
        return None;
    };
    let (ground, words) = (stated(held.page.ground), stated(held.page.words));
    let fill = match paint {
        Paint::Theme(color) => theme(*color, appearance),
        Paint::Color(_) | Paint::Colors { .. } | Paint::Gradient(_) => {
            let own = laid(of(paint, Appearance::Light), against);
            if exact || stands(own, against) >= 3.0 {
                words
            } else {
                ground
            }
        }
    };
    let same = |one: Stated, other: Stated| {
        one.iter()
            .zip(other)
            .take(3)
            .all(|(one, other)| (one - other).abs() < 0.004)
    };
    let line = if same(fill, ground) {
        words
    } else if same(fill, stated(held.highlight.ground)) {
        stated(held.highlight.words)
    } else {
        ground
    };
    Some((
        [fill[0], fill[1], fill[2], 1.0],
        [line[0], line[1], line[2], 1.0],
        !same(fill, ground),
    ))
}

/// What a light of `paint` is drawn in under a contrast theme, where it is a ring about what
/// calls: the theme's own colour for the paint, and never its ground, on which nothing would
/// be seen. Nothing where no contrast theme is on.
pub(crate) fn calls(paint: &Paint, appearance: Appearance, against: Stated) -> Option<Stated> {
    let (fill, line, stands_out) = lined(paint, true, appearance, against)?;
    Some(if stands_out { fill } else { line })
}

/// What is laid over the thing her pointer stands on in a scene: a light veil, and under a
/// contrast theme the theme's colour for what is chosen.
pub(crate) fn mark(appearance: Appearance) -> Stated {
    match appearance {
        Appearance::Contrast(held) => {
            let chosen = stated(held.highlight.ground);
            [chosen[0], chosen[1], chosen[2], 0.55]
        }
        Appearance::Light | Appearance::Dark => [1.0, 1.0, 1.0, 0.2],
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
    use super::{against, calls, light, lined, of, theme};
    use crate::view::{Color, Paint, ThemeColor};
    use crate::windows::appearance::Appearance;
    use crate::windows::contrast::{Contrast, Page, Pair};

    /// A dark contrast theme: pale words on a dark ground, and a pair for what is chosen.
    const NIGHT: Appearance = Appearance::Contrast(Contrast {
        page: Page {
            ground: windows_reactor::Color::rgb(0, 0, 0),
            words: windows_reactor::Color::rgb(255, 255, 255),
            link: windows_reactor::Color::rgb(255, 255, 0),
            inactive: windows_reactor::Color::rgb(63, 242, 63),
        },
        control: Pair {
            ground: windows_reactor::Color::rgb(0, 0, 0),
            words: windows_reactor::Color::rgb(255, 255, 255),
        },
        highlight: Pair {
            ground: windows_reactor::Color::rgb(26, 235, 255),
            words: windows_reactor::Color::rgb(0, 0, 0),
        },
    });

    #[test]
    fn under_a_contrast_theme_a_solid_is_one_of_the_themes_pairs() {
        let floor = Paint::colors(Color::hex(0xE4_E0_D8), Color::hex(0x2A_2C_31));
        let stone = against(Some(&floor));
        let (black, white) = ([0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]);
        // A top a step from the floor is empty, with the words' colour for its edges.
        let top = Paint::colors(Color::hex(0xF4_F1_EB), Color::hex(0x4A_4E_58));
        assert_eq!(
            lined(&top, false, NIGHT, stone),
            Some((black, white, false))
        );
        // A seat somebody sits on stands out from the floor by day, and is filled.
        let taken = Paint::colors(Color::hex(0x2F_38_4B), Color::hex(0xC9_D2_E6));
        assert_eq!(
            lined(&taken, false, NIGHT, stone),
            Some((white, black, true))
        );
        // A colour that is itself the fact is filled however near the floor's it is.
        assert_eq!(lined(&top, true, NIGHT, stone), Some((white, black, true)));
        // The accent is the theme's pair for what is chosen.
        let (fill, line, _) =
            lined(&Paint::Theme(ThemeColor::Accent), false, NIGHT, stone).unwrap_or_default();
        assert!(fill[2] > 0.9 && line[2] < 0.1);
        // With no contrast theme on, nothing is a line drawing.
        assert_eq!(lined(&top, false, Appearance::Dark, stone), None);
    }

    #[test]
    fn a_light_is_never_drawn_in_the_grounds_colour() {
        let stone = against(None);
        let card = calls(&Paint::Theme(ThemeColor::Card), NIGHT, stone).unwrap_or_default();
        assert!(card[0] > 0.9, "{card:?}");
        let own = calls(&Paint::Color(Color::hex(0xF5_9E_0B)), NIGHT, stone).unwrap_or_default();
        assert!(own[0] > 0.9, "{own:?}");
    }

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
