//! A ground with an edge, beneath what belongs together.

use super::{Attrs, Edges, Paint, ThemeColor, View, element};

/// How a surface is drawn: its ground, its edge, how round its corners are and how far it
/// stands above what is beneath it.
///
/// A program declares each kind of surface it draws once, as a constant, so that a card, a lane
/// or a thing that waits means one thing wherever it is drawn and is changed in one place:
///
/// ```
/// use pamba_windows::view::{Surface, ThemeColor, View, surface, text};
///
/// const WAITING: Surface = Surface::new()
///     .ground(ThemeColor::CautionGround)
///     .edge(ThemeColor::Caution, 1.0)
///     .corners(4.0);
///
/// fn waiting(who: &str) -> View<()> {
///     surface(WAITING, text(who)).into()
/// }
/// # let _ = waiting("Goma Dirisha");
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub(crate) ground: Option<SurfacePaint>,
    pub(crate) edge: Option<(SurfacePaint, f64)>,
    pub(crate) corners: f64,
    pub(crate) padding: Edges,
    pub(crate) depth: f64,
}

/// A paint a constant can hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SurfacePaint {
    Color(super::Color),
    Theme(ThemeColor),
}

impl From<SurfacePaint> for Paint {
    fn from(paint: SurfacePaint) -> Self {
        match paint {
            SurfacePaint::Color(color) => Self::Color(color),
            SurfacePaint::Theme(color) => Self::Theme(color),
        }
    }
}

impl Default for Surface {
    fn default() -> Self {
        Self::new()
    }
}

impl Surface {
    /// Windows' card: its own ground and edge for what belongs together, corners of 8, and 12
    /// effective pixels of room inside.
    pub const CARD: Self = Self {
        ground: Some(SurfacePaint::Theme(ThemeColor::Card)),
        edge: Some((SurfacePaint::Theme(ThemeColor::CardEdge), 1.0)),
        corners: 8.0,
        padding: Edges::all(12.0),
        depth: 0.0,
    };

    /// A surface with no ground, no edge, square corners and no room inside.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ground: None,
            edge: None,
            corners: 0.0,
            padding: Edges::NONE,
            depth: 0.0,
        }
    }

    /// What the surface is filled with.
    #[must_use]
    pub const fn ground(mut self, paint: ThemeColor) -> Self {
        self.ground = Some(SurfacePaint::Theme(paint));
        self
    }

    /// What the surface is filled with, as a colour of the program's own.
    #[must_use]
    pub const fn ground_color(mut self, color: super::Color) -> Self {
        self.ground = Some(SurfacePaint::Color(color));
        self
    }

    /// The line around the surface, and how thick it is.
    #[must_use]
    pub const fn edge(mut self, paint: ThemeColor, thickness: f64) -> Self {
        self.edge = Some((SurfacePaint::Theme(paint), thickness));
        self
    }

    /// The line around the surface as a colour of the program's own, and how thick it is.
    #[must_use]
    pub const fn edge_color(mut self, color: super::Color, thickness: f64) -> Self {
        self.edge = Some((SurfacePaint::Color(color), thickness));
        self
    }

    /// How round the surface's corners are: the radius of each, in effective pixels. On a
    /// computer that draws with no graphics card the corners are drawn square, as those of
    /// buttons and fields are there: Windows keeps a picture for every round corner it draws
    /// by the processor, some 300 KB for each thing, and such a computer has little memory.
    #[must_use]
    pub const fn corners(mut self, radius: f64) -> Self {
        self.corners = radius;
        self
    }

    /// The room between the surface's edge and what it holds, the same at every side.
    #[must_use]
    pub const fn padding(mut self, padding: f64) -> Self {
        self.padding = Edges::all(padding);
        self
    }

    /// The room between the surface's edge and what it holds, across and down.
    #[must_use]
    pub const fn padding_xy(mut self, across: f64, down: f64) -> Self {
        self.padding = Edges::xy(across, down);
        self
    }

    /// How far the surface stands above what is beneath it, in effective pixels: Windows draws
    /// its own shadow for it, deeper the higher it stands. Windows' own steps are 4 for a card
    /// at rest, 8 for one a pointer is over, 16 for a tooltip, 32 for a flyout and 128 for a
    /// dialog.
    #[must_use]
    pub const fn depth(mut self, above: f64) -> Self {
        self.depth = above;
        self
    }
}

/// What a [`SurfaceView`] holds.
pub(crate) struct SurfaceSpec<M> {
    pub(crate) surface: Surface,
    pub(crate) content: View<M>,
}

element! {
    /// A ground with an edge beneath a view, as [`surface`] and [`card`] give it.
    SurfaceView<M>(SurfaceSpec<M>) => Surface
}

/// `content` on a surface drawn as `surface` says.
pub fn surface<M>(surface: Surface, content: impl Into<View<M>>) -> SurfaceView<M> {
    SurfaceView {
        attrs: Attrs::default(),
        spec: SurfaceSpec {
            surface,
            content: content.into(),
        },
    }
}

/// `content` on Windows' card: what belongs together stands on one ground, a step above what it
/// lies on. It is [`surface`] with [`Surface::CARD`].
pub fn card<M>(content: impl Into<View<M>>) -> SurfaceView<M> {
    surface(Surface::CARD, content)
}

impl<M> SurfaceView<M> {
    /// The room between the surface's edge and what it holds, in place of the surface's own.
    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.spec.surface.padding = padding.into();
        self
    }
}
