//! What a drawn shape is filled or stroked with.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_core::{HSTRING, Interface as _, Result};
use windows_reactor::{Brush, Color, ThemeBrush};

use super::bindings;

/// What a shape is filled or stroked with: one of Windows' theme brushes, one colour, or colours
/// that run into one another along a line.
///
/// A theme brush follows the colour mode and a contrast theme by itself. A colour does not: one
/// that says something is resolved for how Windows draws now, as
/// [`Appearance`](crate::windows::ui::Appearance) gives it.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// One of Windows' theme brushes.
    Theme(ThemeBrush),
    /// One colour.
    Solid(Color),
    /// Colours that run into one another along a line.
    Linear(Linear),
}

impl From<ThemeBrush> for Paint {
    fn from(brush: ThemeBrush) -> Self {
        Self::Theme(brush)
    }
}

impl From<Color> for Paint {
    fn from(colour: Color) -> Self {
        Self::Solid(colour)
    }
}

impl From<Brush> for Paint {
    fn from(brush: Brush) -> Self {
        match brush {
            Brush::Theme(brush) => Self::Theme(brush),
            Brush::Solid(colour) => Self::Solid(colour),
        }
    }
}

impl From<Linear> for Paint {
    fn from(linear: Linear) -> Self {
        Self::Linear(linear)
    }
}

/// Colours that run into one another along a line across what they fill.
///
/// The line's ends are given as shares of the filled shape's own box: `(0.0, 0.0)` is its top
/// left corner and `(1.0, 1.0)` its bottom right.
///
/// ```no_run
/// use pamba_windows::old::ui::{Color, Linear};
///
/// // From the top down: clear at the top, a tenth of black at the foot.
/// let shade = Linear::down([Color::transparent(), Color::argb(26, 0, 0, 0)]);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Linear {
    from: (f64, f64),
    to: (f64, f64),
    stops: Rc<[(f64, Color)]>,
}

impl Linear {
    /// `colours` spaced evenly from left to right.
    #[must_use]
    pub fn across(colours: impl IntoIterator<Item = Color>) -> Self {
        Self::along((0.0, 0.5), (1.0, 0.5), evenly(colours))
    }

    /// `colours` spaced evenly from the top down.
    #[must_use]
    pub fn down(colours: impl IntoIterator<Item = Color>) -> Self {
        Self::along((0.5, 0.0), (0.5, 1.0), evenly(colours))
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

fn evenly(colours: impl IntoIterator<Item = Color>) -> Vec<(f64, Color)> {
    let colours: Vec<Color> = colours.into_iter().collect();
    #[allow(
        clippy::cast_precision_loss,
        reason = "a gradient holds a handful of colours"
    )]
    let last = colours.len().saturating_sub(1).max(1) as f64;
    colours
        .into_iter()
        .enumerate()
        .map(|(at, colour)| {
            #[allow(
                clippy::cast_precision_loss,
                reason = "a gradient holds a handful of colours"
            )]
            (at as f64 / last, colour)
        })
        .collect()
}

fn native(colour: Color) -> bindings::Color {
    bindings::Color {
        A: colour.a,
        R: colour.r,
        G: colour.g,
        B: colour.b,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a share of a box, which Windows holds as a point of two floats"
)]
fn point(at: (f64, f64)) -> bindings::Point {
    let finite = |value: f64| if value.is_finite() { value as f32 } else { 0.0 };
    bindings::Point {
        X: finite(at.0),
        Y: finite(at.1),
    }
}

impl Paint {
    /// The key of the theme resource this paint is drawn from, where it is a theme brush.
    pub(crate) const fn theme(&self) -> Option<&'static str> {
        match self {
            Self::Theme(brush) => Some(brush.resource_key()),
            Self::Solid(_) | Self::Linear(_) => None,
        }
    }

    /// The brush Windows fills with, where the paint is not a theme brush: a theme brush is
    /// given by a style, so that it follows the theme.
    pub(crate) fn brush(&self) -> Result<Option<bindings::Brush>> {
        match self {
            Self::Theme(_) => Ok(None),
            Self::Solid(colour) => {
                let brush = bindings::SolidColorBrush::new()?;
                brush.SetColor(native(*colour))?;
                brush.cast().map(Some)
            }
            Self::Linear(linear) => {
                let brush = bindings::LinearGradientBrush::new()?;
                brush.SetStartPoint(point(linear.from))?;
                brush.SetEndPoint(point(linear.to))?;
                let stops = brush.cast::<bindings::GradientBrush>()?.GradientStops()?;
                for (offset, colour) in linear.stops.iter() {
                    let stop = bindings::GradientStop::new()?;
                    stop.SetColor(native(*colour))?;
                    stop.SetOffset(if offset.is_finite() {
                        offset.clamp(0.0, 1.0)
                    } else {
                        0.0
                    })?;
                    stops.Append(&stop)?;
                }
                brush.cast().map(Some)
            }
        }
    }
}

/// The theme resources a shape is filled and stroked from.
type Resources = (Option<&'static str>, Option<&'static str>);

thread_local! {
    /// The style that gives a shape its theme brushes, by the resources it names: a style is the
    /// same for every shape that names them.
    static THEMED: RefCell<HashMap<Resources, bindings::Style>> = RefCell::new(HashMap::new());
}

/// The style by which a path takes `fill` and `stroke` from Windows' theme, so that each follows
/// the colour mode and a contrast theme; none where neither is a theme brush.
pub(crate) fn themed(
    fill: Option<&'static str>,
    stroke: Option<&'static str>,
) -> Result<Option<bindings::Style>> {
    if fill.is_none() && stroke.is_none() {
        return Ok(None);
    }
    if let Some(style) = THEMED.with_borrow(|styles| styles.get(&(fill, stroke)).cloned()) {
        return Ok(Some(style));
    }
    let setter = |property: &str, key: Option<&str>| {
        key.map_or_else(String::new, |key| {
            format!("<Setter Property='{property}' Value='{{ThemeResource {key}}}'/>")
        })
    };
    let markup = format!(
        "<Style xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' \
         TargetType='Path'>{}{}</Style>",
        setter("Fill", fill),
        setter("Stroke", stroke)
    );
    let style: bindings::Style = bindings::XamlReader::Load(&HSTRING::from(markup))?.cast()?;
    THEMED.with_borrow_mut(|styles| styles.insert((fill, stroke), style.clone()));
    Ok(Some(style))
}
