//! A shape a program draws: a path, filled, stroked or both, as Windows draws it.

use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::{Element, ElementKind, Setting, SettingExt as _, View};

use super::bindings;
use super::paint::{brush, theme, themed};
use crate::view::shape::ShapeSpec;
use crate::view::{Cap, Fit, Join, Paint, Path};
use crate::windows::appearance::Appearance;

const KIND: ElementKind = ElementKind {
    name: "pamba.shape",
    make: || bindings::Path::new()?.cast(),
};

/// What a shape's element is told to draw.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    spec: ShapeSpec,
    /// How Windows draws, where a colour of its theme is in the shape: the same shape is written
    /// again as that changes.
    by: Option<Appearance>,
}

impl Drawn {
    fn new(spec: ShapeSpec) -> Self {
        let stroke = spec.stroke.as_ref().map(|(paint, _)| paint);
        let themed = [spec.fill.as_ref(), stroke]
            .into_iter()
            .flatten()
            .any(|paint| matches!(paint, Paint::Theme(_)));
        Self {
            by: themed.then(crate::windows::lower::appearance),
            spec,
        }
    }
}

/// `shape` as the engine draws it: Windows' own path element, told what to draw.
pub(crate) fn lowered(shape: ShapeSpec) -> View {
    Element::new(KIND).setting(Drawn::new(shape))
}

impl Drawn {
    fn write(&self, native: &IInspectable) -> Result<()> {
        let path: bindings::Path = native.cast()?;
        let shape: bindings::Shape = native.cast()?;
        let spec = &self.spec;
        let geometry = geometry(&spec.path)?;
        path.SetData(&geometry)?;
        let stroke = spec.stroke.as_ref().map(|(paint, _)| paint);
        // A theme brush is given by a style, and a local value would stand over it.
        let style = themed(spec.fill.as_ref().and_then(theme), stroke.and_then(theme))?;
        native
            .cast::<bindings::FrameworkElement>()?
            .SetStyle(style.as_ref())?;
        let object: bindings::DependencyObject = native.cast()?;
        match spec.fill.as_ref().map(brush).transpose()?.flatten() {
            Some(brush) => shape.SetFill(&brush)?,
            None => object.ClearValue(&bindings::Shape::FillProperty()?)?,
        }
        match stroke.map(brush).transpose()?.flatten() {
            Some(brush) => shape.SetStroke(&brush)?,
            None => object.ClearValue(&bindings::Shape::StrokeProperty()?)?,
        }
        let width = spec.stroke.as_ref().map_or(0.0, |(_, width)| *width);
        shape.SetStrokeThickness(if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        })?;
        let cap = match spec.ends {
            Cap::Flat => bindings::PenLineCap::Flat,
            Cap::Round => bindings::PenLineCap::Round,
            Cap::Square => bindings::PenLineCap::Square,
        };
        shape.SetStrokeStartLineCap(cap)?;
        shape.SetStrokeEndLineCap(cap)?;
        shape.SetStrokeLineJoin(match spec.joins {
            Join::Miter => bindings::PenLineJoin::Miter,
            Join::Round => bindings::PenLineJoin::Round,
            Join::Bevel => bindings::PenLineJoin::Bevel,
        })?;
        let dashes = bindings::DoubleCollection::new()?;
        for length in spec.dashes.iter().flat_map(|dashes| dashes.iter()) {
            if length.is_finite() && *length >= 0.0 {
                dashes.Append(*length)?;
            }
        }
        shape.SetStrokeDashArray(&dashes)?;
        shape.SetStretch(match spec.fit {
            Fit::AsDrawn => bindings::Stretch::None,
            Fit::Whole => bindings::Stretch::Uniform,
            Fit::Stretched => bindings::Stretch::Fill,
        })
    }
}

/// XAML's geometry of `path`, read from the path's own syntax.
fn geometry(path: &Path) -> Result<bindings::Geometry> {
    let kind = bindings::TypeName {
        Name: HSTRING::from("Microsoft.UI.Xaml.Media.Geometry"),
        Kind: bindings::TypeKind::Metadata,
    };
    // An empty figure has no writing XAML reads: a path of one point draws nothing.
    let written = if path.is_empty() {
        "M0,0".to_owned()
    } else {
        path.to_string()
    };
    let boxed = windows_reference::IReference::<HSTRING>::from(HSTRING::from(written));
    bindings::XamlBindingHelper::ConvertValue(&kind, &boxed)?.cast()
}

impl Setting for Drawn {
    type Held = ();

    fn apply(&self, native: &IInspectable) {
        // A write Windows refuses leaves the shape as it stood.
        if let Err(refused) = self.write(native) {
            crate::windows::told::refused("a shape", &refused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Drawn;
    use crate::view::{Color, Kind, Paint, Path, ThemeColor, View, shape};
    use crate::windows::appearance::Appearance;
    use crate::windows::lower::appears;

    fn drawn(paint: impl Into<Paint>, by: Appearance) -> Drawn {
        let view: View<()> = shape(Path::circle(8.0, 8.0, 6.0)).stroke(paint, 2.0).into();
        let Kind::Shape(spec) = view.kind else {
            unreachable!("a shape is a shape");
        };
        appears(by);
        let drawn = Drawn::new(*spec);
        appears(Appearance::Light);
        drawn
    }

    #[test]
    fn a_shape_in_a_colour_of_the_theme_is_drawn_again_as_the_theme_changes() {
        let success = |by| drawn(ThemeColor::Success, by);
        assert_ne!(success(Appearance::Light), success(Appearance::Dark));
        // One in a colour of the program's own is as it was.
        let red = |by| drawn(Color::hex(0x00_C8_3C_28), by);
        assert_eq!(red(Appearance::Light), red(Appearance::Dark));
    }
}
