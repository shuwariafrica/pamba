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
    pub(crate) shadow: Option<Shadow>,
    pub(crate) lamp: Option<(SurfacePaint, f64)>,
}

/// The shadow a surface casts on what is beneath it, said whole: where it falls, how soft its
/// rim is and what it is drawn in.
///
/// [`Surface::depth`] reckons a shadow from how far a surface stands above its page. A program
/// with a rule of its own for how height is seen gives each surface its shadow by that rule:
///
/// ```
/// use pamba_windows::view::{Color, Shadow, Surface, ThemeColor};
///
/// // Light from her upper left: a shadow that falls right and down, further and softer the
/// // higher the thing stands.
/// const fn stands(height: f64) -> Surface {
///     Surface::new()
///         .ground(ThemeColor::Card)
///         .corners(4.0)
///         .shadow(Shadow::new(0.3 * height, 0.46 * height, 1.0 + 0.9 * height).color(Color::rgba(0, 0, 0, 64)))
/// }
/// # let _ = stands(8.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub(crate) offset: (f64, f64),
    pub(crate) soft: f64,
    pub(crate) color: Option<super::Color>,
}

impl Shadow {
    /// A shadow that falls `right` and `down` of what casts it, in effective pixels, its rim
    /// soft over `soft` effective pixels. It is drawn in the black Windows draws its own
    /// shadows in for her mode unless [`color`](Self::color) says otherwise.
    #[must_use]
    pub const fn new(right: f64, down: f64, soft: f64) -> Self {
        Self {
            offset: (right, down),
            soft,
            color: None,
        }
    }

    /// What the shadow is drawn in, as solid as the colour says.
    #[must_use]
    pub const fn color(mut self, color: super::Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// A paint a constant can hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SurfacePaint {
    Color(super::Color),
    /// A colour for the light mode and one for the dark.
    Colors(super::Color, super::Color),
    Theme(ThemeColor),
}

impl From<SurfacePaint> for Paint {
    fn from(paint: SurfacePaint) -> Self {
        match paint {
            SurfacePaint::Color(color) => Self::Color(color),
            SurfacePaint::Colors(light, dark) => Self::Colors { light, dark },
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
        shadow: None,
        lamp: None,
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
            shadow: None,
            lamp: None,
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

    /// What the surface is filled with, as colours of the program's own: `light` where her
    /// colours are light and `dark` where they are dark. See [`Paint::colors`].
    #[must_use]
    pub const fn ground_colors(mut self, light: super::Color, dark: super::Color) -> Self {
        self.ground = Some(SurfacePaint::Colors(light, dark));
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

    /// The line around the surface as colours of the program's own, `light` where her colours
    /// are light and `dark` where they are dark, and how thick it is.
    #[must_use]
    pub const fn edge_colors(
        mut self,
        light: super::Color,
        dark: super::Color,
        thickness: f64,
    ) -> Self {
        self.edge = Some((SurfacePaint::Colors(light, dark), thickness));
        self
    }

    /// How round the surface's corners are: the radius of each, in effective pixels. A
    /// program that asked for [square corners](crate::App::square_corners) has them square.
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

    /// How far the surface stands above what is beneath it, in effective pixels: it casts a
    /// shadow on what is beneath, further and softer the higher it stands, so that what is in
    /// front is seen to be in front. Windows' own steps are 2 for a card at rest, 8 for one a
    /// pointer is over, 16 for a tooltip, 32 for a flyout and 64 for a dialog.
    ///
    /// Where a later drawing gives the same surface another depth, its shadow travels to it:
    /// a card that is taken up is seen to rise. A surface that stands above its page is drawn
    /// solid, since a shadow would show through a ground that lets the page through. Under a
    /// contrast theme there is no shadow, and the surface's edge is the heavier the higher it
    /// stands.
    ///
    /// **What stands higher is drawn over its neighbours.** Among views that lie over one
    /// another, the views of one [`layers`](super::layers) and the flat things of one
    /// [`scene`](super::scene()), a surface with a depth, a [`shadow`](Self::shadow) or a
    /// [`lamp`](Self::lamp) is painted over every neighbour that stands lower, wherever each
    /// was written: the order of the drawing decides only between two that stand equally high. So a ground that other things
    /// are laid on is given no depth of its own where those things are its neighbours: put them
    /// inside it as its content, or leave it flush and give the depth to what holds all of them.
    ///
    /// ```
    /// use pamba_windows::view::{Surface, View, surface, text};
    ///
    /// // A sheet of paper with its line on it: the line is the sheet's own content, so the
    /// // sheet's shadow falls beneath both. Written as two neighbours of one `layers`, the
    /// // raised sheet would be drawn over the line.
    /// fn sheet(line: &str) -> View<()> {
    ///     surface(Surface::new().depth(16.0), text(line)).into()
    /// }
    /// # let _ = sheet("Table 4");
    /// ```
    #[must_use]
    pub const fn depth(mut self, above: f64) -> Self {
        self.depth = above;
        self
    }

    /// The shadow the surface casts, said whole, in place of the one its
    /// [`depth`](Self::depth) gives: see [`Shadow`]. A surface that casts one is drawn over its
    /// neighbours that cast none, as one with a depth is.
    #[must_use]
    pub const fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }

    /// A soft light of the theme's colour `paint` beneath the surface, which reaches `reach`
    /// effective pixels beyond its edge: what waits on somebody, what calls. It comes up and
    /// goes out as a drawing gives it and takes it away. Under a contrast theme it is a heavy
    /// edge in the theme's colour for what stands out.
    #[must_use]
    pub const fn lamp(mut self, paint: ThemeColor, reach: f64) -> Self {
        self.lamp = Some((SurfacePaint::Theme(paint), reach));
        self
    }

    /// A soft light beneath the surface in a colour of the program's own, which reaches
    /// `reach` effective pixels beyond its edge.
    #[must_use]
    pub const fn lamp_color(mut self, color: super::Color, reach: f64) -> Self {
        self.lamp = Some((SurfacePaint::Color(color), reach));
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
