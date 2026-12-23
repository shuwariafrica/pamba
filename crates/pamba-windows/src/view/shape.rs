//! A shape a program draws: a path, filled, stroked or both.

use std::rc::Rc;

use super::{Attrs, Paint, Path, element};

/// How the ends of a stroke, and of each of its dashes, are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Join {
    /// A sharp corner.
    #[default]
    Miter,
    /// A rounded corner.
    Round,
    /// A corner cut off.
    Bevel,
}

/// How a path is fitted to the room its shape is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Drawn at its own measure, in effective pixels from the shape's top left corner.
    #[default]
    AsDrawn,
    /// Scaled to fill the room, keeping its proportions, so that all of it is seen.
    Whole,
    /// Stretched to the room both ways.
    Stretched,
}

/// What a [`Shape`] holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShapeSpec {
    pub(crate) path: Path,
    pub(crate) fill: Option<Paint>,
    pub(crate) stroke: Option<(Paint, f64)>,
    pub(crate) ends: Cap,
    pub(crate) joins: Join,
    pub(crate) dashes: Option<Rc<[f64]>>,
    pub(crate) fit: Fit,
}

element! {
    /// A path filled, stroked or both, as [`shape`] gives it.
    Shape<M>(ShapeSpec) => Shape
}

/// The shape of `path`, which draws nothing until it is filled or stroked.
///
/// A shape takes no press and is said by no screen reader unless it is given a
/// [name](super::Element::name): what a shape alone tells is told in words by its name, or by
/// the control it stands in.
///
/// ```
/// use pamba_windows::view::{Angle, Cap, Element as _, Path, ThemeColor, View, shape};
///
/// // How much of what is owed is paid, as a ring.
/// fn paid(share: f64) -> View<()> {
///     shape(Path::arc(20.0, 20.0, 16.0, Angle::ZERO, Angle::turns(share)))
///         .stroke(ThemeColor::Accent, 4.0)
///         .ends(Cap::Round)
///         .width(40.0)
///         .height(40.0)
///         .name(format!("{:.0} per cent paid", share * 100.0))
///         .into()
/// }
/// # let _ = paid(0.4);
/// ```
pub fn shape<M>(path: Path) -> Shape<M> {
    Shape {
        attrs: Attrs::default(),
        spec: ShapeSpec {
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

impl<M> Shape<M> {
    /// What the inside of the path is filled with.
    pub fn fill(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.fill = Some(paint.into());
        self
    }

    /// A stroke along the path, `width` effective pixels wide.
    pub fn stroke(mut self, paint: impl Into<Paint>, width: f64) -> Self {
        self.spec.stroke = Some((paint.into(), width));
        self
    }

    /// How the stroke's ends are drawn.
    pub fn ends(mut self, ends: Cap) -> Self {
        self.spec.ends = ends;
        self
    }

    /// How the stroke turns a corner.
    pub fn joins(mut self, joins: Join) -> Self {
        self.spec.joins = joins;
        self
    }

    /// The stroke broken into dashes: the lengths of a dash and of the gap after it, in turn,
    /// each counted in widths of the stroke.
    pub fn dashes(mut self, lengths: impl IntoIterator<Item = f64>) -> Self {
        self.spec.dashes = Some(lengths.into_iter().collect());
        self
    }

    /// How the path is fitted to the room the shape is given.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.spec.fit = fit;
        self
    }
}
