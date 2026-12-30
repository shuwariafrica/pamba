//! What Windows has laid out of a flat thing of a scene, read back as marks: its words and its
//! plain surfaces, each where it lies, for the renderer that draws the scene's solids to draw
//! into the same picture.
//!
//! Windows' elements stay what a flat thing *is*: they are laid out, pressed, reached by keys
//! and read aloud as before, and nothing a program says changes. Only what is seen of them is
//! taken over, and only where all of it can be: a thing that holds anything but words and
//! plain surfaces (a picture, a field, a drawn path, a brush of several colours) is left to
//! Windows whole, and is then in step with the scene only while the camera rests.

use windows_core::Interface as _;

use super::bindings as b;
use crate::logic::marks::{Across, Mark, Plate, Shown, Words};

/// The family Windows writes in where an element names none of its own.
const USUAL_FACE: &str = "Segoe UI Variable";

/// The marks of the flat thing `root`, whose own middle lies `half` effective pixels from its
/// left and its top, where Windows' text is set to `letters` times its size: from what lies
/// beneath to what lies over it. None where it holds something that is not a mark.
pub(super) fn read(root: &b::UIElement, half: f64, letters: f64) -> Option<Vec<Mark>> {
    let mut marks = Vec::new();
    let top: b::DependencyObject = root.cast().ok()?;
    let count = b::VisualTreeHelper::GetChildrenCount(&top).ok()?;
    for index in 0..count {
        let child = b::VisualTreeHelper::GetChild(&top, index).ok()?;
        walk(root, &child, half, letters, 1.0, &mut marks)?;
    }
    Some(marks)
}

/// What a brush paints: nothing, one colour as far as it is `seen`, or something that is no
/// mark's to paint.
enum Painted {
    Nothing,
    Colour([f64; 4]),
    Other,
}

fn painted(brush: windows_core::Result<b::Brush>, seen: f64) -> Painted {
    // An element with no brush answers with none.
    let Ok(brush) = brush else {
        return Painted::Nothing;
    };
    let Ok(solid) = brush.cast::<b::SolidColorBrush>() else {
        return Painted::Other;
    };
    let Ok(colour) = solid.Color() else {
        return Painted::Other;
    };
    let through = brush.Opacity().map_or(1.0, |by| by.clamp(0.0, 1.0));
    let part = |of: u8| f64::from(of) / 255.0;
    let solid = part(colour.A) * through * seen;
    if solid <= 0.002 {
        return Painted::Nothing;
    }
    Painted::Colour([part(colour.R), part(colour.G), part(colour.B), solid])
}

/// The family an element's own names first.
fn face_of(source: &str) -> String {
    let first = source.split(',').next().unwrap_or_default().trim();
    // A family of the program's own is named after the file that holds it.
    let named = first.rsplit('#').next().unwrap_or_default().trim();
    if named.is_empty() || named == "XamlAutoFontFamily" {
        USUAL_FACE.to_owned()
    } else {
        named.to_owned()
    }
}

/// A plain surface as an element says it: what fills it, the line about it with how thick it
/// is, and how round its corners are. An ellipse is as round as it is small.
struct Surface {
    fill: windows_core::Result<b::Brush>,
    line: windows_core::Result<b::Brush>,
    thick: f64,
    round: f64,
}

fn none() -> windows_core::Result<b::Brush> {
    Err(windows_core::Error::empty())
}

#[allow(
    clippy::too_many_lines,
    reason = "one element read: what kind it is, what it paints, and what stands in it"
)]
fn walk(
    root: &b::UIElement,
    at: &b::DependencyObject,
    half: f64,
    letters: f64,
    seen: f64,
    marks: &mut Vec<Mark>,
) -> Option<()> {
    let element: b::UIElement = at.cast().ok()?;
    if element.Visibility().ok()? != b::Visibility::Visible {
        return Some(());
    }
    let seen = seen * element.Opacity().ok()?.clamp(0.0, 1.0);
    if seen <= 0.002 {
        return Some(());
    }
    let framework: b::FrameworkElement = at.cast().ok()?;
    let size = (
        framework.ActualWidth().ok()?,
        framework.ActualHeight().ok()?,
    );
    // Where its left top lies from the thing's middle.
    let corner = || -> Option<(f64, f64)> {
        let to = element.TransformToVisual(root).ok()?;
        let lies = to.TransformPoint(b::Point { X: 0.0, Y: 0.0 }).ok()?;
        Some((f64::from(lies.X) - half, f64::from(lies.Y) - half))
    };
    if let Ok(text) = at.cast::<b::TextBlock>() {
        let said = text.Text().ok()?.to_string_lossy();
        if said.is_empty() || size.0 <= 0.0 || size.1 <= 0.0 {
            return Some(());
        }
        let colour = match painted(text.Foreground(), seen) {
            Painted::Nothing => return Some(()),
            Painted::Colour(colour) => colour,
            Painted::Other => return None,
        };
        let inset = text.Padding().unwrap_or_default();
        let scaled = if text.IsTextScaleFactorEnabled().unwrap_or(true) {
            letters
        } else {
            1.0
        };
        let face = text
            .FontFamily()
            .and_then(|family| family.Source())
            .map_or_else(
                |_| USUAL_FACE.to_owned(),
                |source| face_of(&source.to_string_lossy()),
            );
        let across = match text.TextAlignment().ok()? {
            b::TextAlignment::Center => Across::Middle,
            b::TextAlignment::Right => Across::End,
            _ => Across::Start,
        };
        let (left, top) = corner()?;
        marks.push(Mark {
            room: (
                left + inset.Left,
                top + inset.Top,
                (size.0 - inset.Left - inset.Right).max(0.0),
                (size.1 - inset.Top - inset.Bottom).max(0.0),
            ),
            shown: Shown::Words(Words {
                text: said,
                face,
                // As high as Windows' own text stands at her size of letters, which is no
                // plain multiple: in the room Windows gave them, the words then fit.
                size: crate::logic::marks::scaled(text.FontSize().ok()?, scaled),
                weight: text.FontWeight().ok()?.Weight,
                slanted: text.FontStyle().ok()? != b::FontStyle::Normal,
                colour,
                wraps: text.TextWrapping().ok()? != b::TextWrapping::NoWrap,
                trims: matches!(
                    text.TextTrimming().ok()?,
                    b::TextTrimming::CharacterEllipsis | b::TextTrimming::WordEllipsis
                ),
                across,
            }),
        });
        return Some(());
    }
    // What it paints of its own, where it is of a kind that paints a plain surface; a control
    // paints through the parts it is made of, which stand in it.
    let surface = if let Ok(border) = at.cast::<b::Border>() {
        Some(Surface {
            fill: border.Background(),
            line: border.BorderBrush(),
            thick: border.BorderThickness().ok()?.Left,
            round: border.CornerRadius().ok()?.TopLeft,
        })
    } else if let Ok(presenter) = at.cast::<b::ContentPresenter>() {
        Some(Surface {
            fill: presenter.Background(),
            line: presenter.BorderBrush(),
            thick: presenter.BorderThickness().ok()?.Left,
            round: presenter.CornerRadius().ok()?.TopLeft,
        })
    } else if let Ok(panel) = at.cast::<b::Panel>() {
        Some(Surface {
            fill: panel.Background(),
            line: none(),
            thick: 0.0,
            round: 0.0,
        })
    } else if let Ok(shape) = at.cast::<b::Shape>() {
        let round = if let Ok(rectangle) = at.cast::<b::Rectangle>() {
            rectangle.RadiusX().ok()?
        } else if at.cast::<b::Ellipse>().is_ok() {
            size.0.min(size.1) / 2.0
        } else {
            // A drawn path is no plain surface.
            return None;
        };
        Some(Surface {
            fill: shape.Fill(),
            line: shape.Stroke(),
            thick: shape.StrokeThickness().ok()?,
            round,
        })
    } else if at.cast::<b::Control>().is_ok() {
        None
    } else {
        return None;
    };
    // Where the keyboard stands, once it came there by a key: Windows' own mark of it belongs
    // to the element, which is kept unseen, so it is drawn with the thing's other marks.
    let keyed = at.cast::<b::Control>().is_ok_and(|control| {
        control
            .FocusState()
            .is_ok_and(|by| by == b::FocusState::Keyboard)
    });
    if let Some(surface) = surface {
        let fill = match painted(surface.fill, seen) {
            Painted::Nothing => None,
            Painted::Colour(colour) => Some(colour),
            Painted::Other => return None,
        };
        let line = match painted(surface.line, seen) {
            Painted::Colour(colour) if surface.thick > 0.0 => Some(colour),
            Painted::Other if surface.thick > 0.0 => return None,
            _ => None,
        };
        if (fill.is_some() || line.is_some()) && size.0 > 0.0 && size.1 > 0.0 {
            let (left, top) = corner()?;
            marks.push(Mark {
                room: (left, top, size.0, size.1),
                shown: Shown::Plate(Plate {
                    fill: fill.unwrap_or([0.0; 4]),
                    line: line.unwrap_or([0.0; 4]),
                    thick: if line.is_some() { surface.thick } else { 0.0 },
                    round: surface.round.max(0.0),
                }),
            });
        }
    }
    let count = b::VisualTreeHelper::GetChildrenCount(at).ok()?;
    for index in 0..count {
        let child = b::VisualTreeHelper::GetChild(at, index).ok()?;
        walk(root, &child, half, letters, seen, marks)?;
    }
    if keyed && size.0 > 0.0 && size.1 > 0.0 {
        // As Windows draws it: a line of two effective pixels a little outside the thing, in
        // the colour that stands out from the window's ground, and a thin one of the ground's
        // own colour inside it, so that it is told from whatever lies behind.
        let dark = framework
            .ActualTheme()
            .is_ok_and(|theme| theme == b::ElementTheme::Dark);
        let (outer, inner) = if dark {
            ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0])
        } else {
            ([0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0])
        };
        let (left, top) = corner()?;
        for (out, thick, line) in [(1.0, 1.0, inner), (3.0, 2.0, outer)] {
            marks.push(Mark {
                room: (
                    left - out,
                    top - out,
                    size.0 + 2.0 * out,
                    size.1 + 2.0 * out,
                ),
                shown: Shown::Plate(Plate {
                    fill: [0.0; 4],
                    line,
                    thick,
                    round: 4.0 + out,
                }),
            });
        }
    }
    Some(())
}
