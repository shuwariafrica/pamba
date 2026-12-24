//! What a drawn shape is filled or stroked with, as Windows draws it.

use std::cell::RefCell;
use std::collections::HashMap;

use windows_core::{HSTRING, Interface as _, Result};
use windows_reactor::{Brush, Color};

use super::bindings;
use crate::view::{Gradient, Paint};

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

/// The key of the theme resource `paint` is drawn from, where Windows' theme holds a brush for
/// it: such a paint is given by a style, so that it follows the theme by itself.
pub(crate) fn theme(paint: &Paint) -> Option<&'static str> {
    match paint {
        Paint::Theme(_) => match crate::windows::lower::brush(paint) {
            Brush::Theme(brush) => Some(brush.resource_key()),
            Brush::Solid(_) => None,
        },
        Paint::Color(_) | Paint::Colors { .. } | Paint::Gradient(_) => None,
    }
}

/// The brush Windows fills with, where `paint` is not drawn from a theme resource.
pub(crate) fn brush(paint: &Paint) -> Result<Option<bindings::Brush>> {
    let solid = |colour: Color| {
        let brush = bindings::SolidColorBrush::new()?;
        brush.SetColor(native(colour))?;
        brush.cast().map(Some)
    };
    match paint {
        Paint::Gradient(gradient) => linear(gradient).map(Some),
        Paint::Color(_) | Paint::Colors { .. } | Paint::Theme(_) => {
            match crate::windows::lower::brush(paint) {
                Brush::Theme(_) => Ok(None),
                Brush::Solid(colour) => solid(colour),
            }
        }
    }
}

fn linear(gradient: &Gradient) -> Result<bindings::Brush> {
    let brush = bindings::LinearGradientBrush::new()?;
    brush.SetStartPoint(point(gradient.from))?;
    brush.SetEndPoint(point(gradient.to))?;
    let stops = brush.cast::<bindings::GradientBrush>()?.GradientStops()?;
    for (offset, colour) in gradient.stops.iter() {
        let stop = bindings::GradientStop::new()?;
        stop.SetColor(bindings::Color {
            A: colour.alpha,
            R: colour.red,
            G: colour.green,
            B: colour.blue,
        })?;
        stop.SetOffset(if offset.is_finite() {
            offset.clamp(0.0, 1.0)
        } else {
            0.0
        })?;
        stops.Append(&stop)?;
    }
    brush.cast()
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
