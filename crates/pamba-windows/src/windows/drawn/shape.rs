//! A shape a program draws: a path, filled, stroked or both.

use std::rc::Rc;

use crate::logic::path::Path;
use windows_core::{HSTRING, IInspectable, Interface as _, Result};
use windows_reactor::{Element, ElementKind, Setting, SettingExt as _, View};

use super::paint::{Paint, themed};
use super::{bindings, element_methods};

/// How the ends of a stroke, and of each of its dashes, are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cap {
    /// Cut square where the path ends.
    #[default]
    Flat,
    /// Rounded past the path's end by half the stroke's width.
    Round,
    /// Cut square half the stroke's width past the path's end.
    Square,
}

/// How a stroke turns a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    /// A sharp corner.
    #[default]
    Miter,
    /// A rounded corner.
    Round,
    /// A corner cut off.
    Bevel,
}

/// How a path is fitted to the room its element is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Drawn at its own measure, from the element's top left corner.
    #[default]
    AsDrawn,
    /// Scaled to fill the room, keeping its proportions, so that all of it is seen.
    Whole,
    /// Stretched to the room both ways.
    Stretched,
}

/// A stroke along a path.
#[derive(Clone, Debug, PartialEq)]
struct Stroke {
    paint: Paint,
    width: f64,
}

/// What a shape's element is told to draw.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    path: Path,
    fill: Option<Paint>,
    stroke: Option<Stroke>,
    ends: Cap,
    joins: Join,
    dashes: Option<Rc<[f64]>>,
    fit: Fit,
}

/// A shape: a [`Path`] filled, stroked or both, in the measure of its own element.
///
/// A shape takes no press and is said by no screen reader unless it is named: what a shape alone
/// tells is told in words by [`automation_name`](Self::automation_name), or by the control it
/// stands in.
///
/// ```no_run
/// use pamba_windows::logic::path::{Angle, Path};
/// use pamba_windows::old::ui::{Cap, Shape, ThemeBrush, View};
///
/// // How much of the day is gone, as a ring.
/// fn gone(share: f64) -> View {
///     Shape::new(Path::arc(20.0, 20.0, 16.0, Angle::ZERO, Angle::turns(share)))
///         .stroke(ThemeBrush::Accent, 4.0)
///         .ends(Cap::Round)
///         .width(40.0)
///         .height(40.0)
///         .automation_name(format!("{:.0} per cent of the day gone", share * 100.0))
///         .into()
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    element: Element,
    drawn: Drawn,
}

const KIND: ElementKind = ElementKind {
    name: "pamba.shape",
    make: || bindings::Path::new()?.cast(),
};

impl Shape {
    /// The shape of `path`, which draws nothing until it is filled or stroked.
    #[must_use]
    pub fn new(path: Path) -> Self {
        Self {
            element: Element::new(KIND),
            drawn: Drawn {
                path,
                fill: None,
                stroke: None,
                ends: Cap::Flat,
                joins: Join::Miter,
                dashes: None,
                fit: Fit::AsDrawn,
            },
        }
    }

    element_methods!(element);

    /// What the inside of the path is filled with.
    #[must_use]
    pub fn fill(mut self, paint: impl Into<Paint>) -> Self {
        self.drawn.fill = Some(paint.into());
        self
    }

    /// A stroke along the path, `width` effective pixels wide.
    #[must_use]
    pub fn stroke(mut self, paint: impl Into<Paint>, width: f64) -> Self {
        self.drawn.stroke = Some(Stroke {
            paint: paint.into(),
            width,
        });
        self
    }

    /// How the stroke's ends are drawn.
    #[must_use]
    pub const fn ends(mut self, ends: Cap) -> Self {
        self.drawn.ends = ends;
        self
    }

    /// How the stroke turns a corner.
    #[must_use]
    pub const fn joins(mut self, joins: Join) -> Self {
        self.drawn.joins = joins;
        self
    }

    /// The stroke broken into dashes: the lengths of a dash and of the gap after it, in turn,
    /// each counted in widths of the stroke.
    #[must_use]
    pub fn dashes(mut self, lengths: impl IntoIterator<Item = f64>) -> Self {
        self.drawn.dashes = Some(lengths.into_iter().collect());
        self
    }

    /// How the path is fitted to the room its element is given.
    #[must_use]
    pub const fn fit(mut self, fit: Fit) -> Self {
        self.drawn.fit = fit;
        self
    }
}

impl From<Shape> for View {
    fn from(shape: Shape) -> Self {
        shape.element.setting(shape.drawn)
    }
}

impl Drawn {
    fn write(&self, native: &IInspectable) -> Result<()> {
        let path: bindings::Path = native.cast()?;
        let shape: bindings::Shape = native.cast()?;
        let geometry = geometry(&self.path)?;
        path.SetData(&geometry)?;
        let stroke = self.stroke.as_ref().map(|stroke| &stroke.paint);
        // A theme brush is given by a style, and a local value would stand over it.
        let style = themed(
            self.fill.as_ref().and_then(Paint::theme),
            stroke.and_then(Paint::theme),
        )?;
        native
            .cast::<bindings::FrameworkElement>()?
            .SetStyle(style.as_ref())?;
        let object: bindings::DependencyObject = native.cast()?;
        match self.fill.as_ref().map(Paint::brush).transpose()?.flatten() {
            Some(brush) => shape.SetFill(&brush)?,
            None => object.ClearValue(&bindings::Shape::FillProperty()?)?,
        }
        match stroke.map(Paint::brush).transpose()?.flatten() {
            Some(brush) => shape.SetStroke(&brush)?,
            None => object.ClearValue(&bindings::Shape::StrokeProperty()?)?,
        }
        let width = self.stroke.as_ref().map_or(0.0, |stroke| stroke.width);
        shape.SetStrokeThickness(if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        })?;
        let cap = match self.ends {
            Cap::Flat => bindings::PenLineCap::Flat,
            Cap::Round => bindings::PenLineCap::Round,
            Cap::Square => bindings::PenLineCap::Square,
        };
        shape.SetStrokeStartLineCap(cap)?;
        shape.SetStrokeEndLineCap(cap)?;
        shape.SetStrokeLineJoin(match self.joins {
            Join::Miter => bindings::PenLineJoin::Miter,
            Join::Round => bindings::PenLineJoin::Round,
            Join::Bevel => bindings::PenLineJoin::Bevel,
        })?;
        let dashes = bindings::DoubleCollection::new()?;
        for length in self.dashes.iter().flat_map(|dashes| dashes.iter()) {
            if length.is_finite() && *length >= 0.0 {
                dashes.Append(*length)?;
            }
        }
        shape.SetStrokeDashArray(&dashes)?;
        shape.SetStretch(match self.fit {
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

    fn apply(&self, native: &IInspectable, _held: Option<()>) {
        // A write Windows refuses leaves the shape as it stood.
        if let Err(refused) = self.write(native) {
            crate::windows::told::refused("a shape", &refused);
        }
    }
}
