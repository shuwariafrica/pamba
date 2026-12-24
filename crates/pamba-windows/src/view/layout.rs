//! Views that hold others and decide where each stands.

use super::{Align, Attrs, Edges, Kind, View, Views, collected, element};

/// What a [`Line`] holds.
pub(crate) struct LineSpec<M> {
    /// Whether its children stand one beneath the other, as a column's do.
    pub(crate) down: bool,
    pub(crate) children: Vec<View<M>>,
    pub(crate) spacing: f64,
    pub(crate) padding: Edges,
    /// Where each child stands across the line, unless the child says for itself.
    pub(crate) across: Option<Align>,
    /// Whether a row's children go on to a further row where one does not hold them.
    pub(crate) wraps: bool,
}

element! {
    /// Views one after another, as [`row`] and [`column`](fn@column) give them.
    Line<M>(LineSpec<M>) => Line
}

fn line<M>(down: bool, children: impl Views<M>) -> Line<M> {
    Line {
        attrs: Attrs::default(),
        spec: LineSpec {
            down,
            children: collected(children),
            spacing: 8.0,
            padding: Edges::NONE,
            across: None,
            wraps: false,
        },
    }
}

/// Views beside one another, each as wide as it needs and in the middle of the row's height. A
/// child that [grows](super::Element::grow) takes its share of the room the others leave.
/// What has no height of its own takes the row's, unless it or [`Line::align`] says
/// otherwise: a [`scene`](super::scene()), a [`plan`](super::plan()), a
/// [`list`](super::list()), a [`table`](super::table()), a [`document`](super::document())
/// and what [scrolls](scroll()).
///
/// ```
/// use pamba_windows::view::{Element as _, View, button, row, text};
///
/// fn found(count: usize) -> View<()> {
///     row((text(format!("{count} found")).grow(1.0), button("Clear").on_press(()))).into()
/// }
/// # let _ = found(3);
/// ```
pub fn row<M>(children: impl Views<M>) -> Line<M> {
    line(false, children)
}

/// Views one beneath the other, each as high as it needs. Words, a field and whatever else holds
/// other views take the column's width; a control with a width of its own, as a button, keeps
/// it and stands at the column's start, unless it or [`Line::align`] says
/// [`Align::Fill`]. A child that [grows](super::Element::grow) takes its share of the room the
/// others leave.
pub fn column<M>(children: impl Views<M>) -> Line<M> {
    line(true, children)
}

impl<M> Line<M> {
    /// The room between one child and the next. It is 8 effective pixels unless this says
    /// otherwise: Windows' own gap between controls.
    pub fn spacing(mut self, spacing: f64) -> Self {
        self.spec.spacing = spacing;
        self
    }

    /// The room between the line's edge and its children.
    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.spec.padding = padding.into();
        self
    }

    /// Where each child stands across the line, top to bottom in a row and side to side in a
    /// column, unless the child says for itself.
    pub fn align(mut self, across: Align) -> Self {
        self.spec.across = Some(across);
        self
    }

    /// A row's children go on to a further row where the row's width does not hold them all, as
    /// words do on a line: tiles, tags, the marks of a toolbar in a narrow window. Each child
    /// is as wide as it needs, and the rows stand as far apart as the children do.
    ///
    /// ```
    /// use pamba_windows::view::{View, button, each, row};
    ///
    /// fn tags(tags: &[&str]) -> View<()> {
    ///     row(each(tags.iter().map(|tag| button(*tag).on_press(())))).wrap().into()
    /// }
    /// # let _ = tags(&["Regular", "Allergy", "Owes"]);
    /// ```
    pub fn wrap(mut self) -> Self {
        self.spec.wraps = true;
        self
    }
}

/// Views one over another in the same room, the first beneath and the last on top, as
/// [`layers`] gives them.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Layers<M> {
    attrs: Attrs<M>,
    children: Vec<View<M>>,
}

impl<M> super::Element<M> for Layers<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Layers<M>> for View<M> {
    fn from(layers: Layers<M>) -> Self {
        Self {
            attrs: layers.attrs,
            ..Self::of(Kind::Layers(layers.children))
        }
    }
}

/// Views one over another in the same room: the first is beneath and the last on top. Each takes
/// the whole room unless it says where it stands.
///
/// ```
/// use pamba_windows::view::{Align, Element as _, View, layers, text};
///
/// // A count at the top right corner of a picture.
/// fn counted(picture: View<()>, count: u32) -> View<()> {
///     layers((
///         picture,
///         text(count.to_string()).align_x(Align::End).align_y(Align::Start),
///     ))
///     .into()
/// }
/// # let _ = counted(View::empty(), 2);
/// ```
pub fn layers<M>(children: impl Views<M>) -> Layers<M> {
    Layers {
        attrs: Attrs::default(),
        children: collected(children),
    }
}

/// How wide a column of a [`grid`] is, or how high a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// As large as the largest thing in it.
    Fit,
    /// A share of the room the others leave: two tracks that fill by 1 and 2 take a third and
    /// two thirds of it.
    Fill(f64),
    /// This many effective pixels.
    Fixed(f64),
}

/// What a [`Grid`] holds.
pub(crate) struct GridSpec<M> {
    pub(crate) columns: Vec<Track>,
    pub(crate) rows: Vec<Track>,
    pub(crate) children: Vec<View<M>>,
    pub(crate) spacing: (f64, f64),
    pub(crate) padding: Edges,
}

element! {
    /// Views in rows and columns, as [`grid`] gives them.
    Grid<M>(GridSpec<M>) => Grid
}

/// Views in rows and columns. Each child takes the next free cell, row by row, unless it says
/// its own [cell](super::Element::cell); rows are added as they are needed, each as high as the
/// highest thing in it unless [`Grid::rows`] says otherwise.
///
/// ```
/// use pamba_windows::view::{Track, View, grid, text};
///
/// // Names beside their values, the names as wide as the widest.
/// fn facts() -> View<()> {
///     grid(
///         [Track::Fit, Track::Fill(1.0)],
///         (text("Name"), text("Asha Mwangi"), text("Phone"), text("0722 555 202")),
///     )
///     .into()
/// }
/// # let _ = facts();
/// ```
pub fn grid<M>(columns: impl IntoIterator<Item = Track>, children: impl Views<M>) -> Grid<M> {
    Grid {
        attrs: Attrs::default(),
        spec: GridSpec {
            columns: columns.into_iter().collect(),
            rows: Vec::new(),
            children: collected(children),
            spacing: (8.0, 8.0),
            padding: Edges::NONE,
        },
    }
}

impl<M> Grid<M> {
    /// How high each row is, from the first. Rows past those said are as high as the highest
    /// thing in them.
    pub fn rows(mut self, rows: impl IntoIterator<Item = Track>) -> Self {
        self.spec.rows = rows.into_iter().collect();
        self
    }

    /// The room between columns and between rows. Each is 8 effective pixels unless this says
    /// otherwise.
    pub fn spacing(mut self, across: f64, down: f64) -> Self {
        self.spec.spacing = (across, down);
        self
    }

    /// The room between the grid's edge and its children.
    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.spec.padding = padding.into();
        self
    }
}

/// What a [`Scroll`] holds.
pub(crate) struct ScrollSpec<M> {
    pub(crate) content: View<M>,
    pub(crate) across: bool,
    pub(crate) down: bool,
    /// Whether it opens at its end and follows its end as more is added.
    pub(crate) at_end: bool,
}

element! {
    /// A view larger than its room, moved through, as [`scroll`] gives it.
    Scroll<M>(ScrollSpec<M>) => Scroll
}

/// `content` in a room it may be larger than: a person moves through it by wheel, finger, keys
/// and its bar. It moves down unless [`Scroll::across`] or [`Scroll::both`] says otherwise.
pub fn scroll<M>(content: impl Into<View<M>>) -> Scroll<M> {
    Scroll {
        attrs: Attrs::default(),
        spec: ScrollSpec {
            content: content.into(),
            across: false,
            down: true,
            at_end: false,
        },
    }
}

impl<M> Scroll<M> {
    /// The content moves across and not down.
    pub fn across(mut self) -> Self {
        self.spec.across = true;
        self.spec.down = false;
        self
    }

    /// The content opens at its end and stays there as more is added while she stands at the
    /// end, as a conversation does: once she has moved back to read, what she reads stays
    /// where it is. For content that moves down.
    pub fn keep_at_end(mut self) -> Self {
        self.spec.at_end = true;
        self
    }

    /// The content moves both ways.
    pub fn both(mut self) -> Self {
        self.spec.across = true;
        self.spec.down = true;
        self
    }
}

/// What a [`Spacer`] holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpacerSpec {
    pub(crate) length: Option<f64>,
}

/// Empty room, as [`spacer`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Spacer<M> {
    attrs: Attrs<M>,
    spec: SpacerSpec,
}

impl<M> super::Element<M> for Spacer<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Spacer<M>> for View<M> {
    fn from(spacer: Spacer<M>) -> Self {
        Self {
            attrs: spacer.attrs,
            ..Self::of(Kind::Spacer(spacer.spec))
        }
    }
}

/// Empty room in a [`row`] or a [`column`](fn@column): all the room the others leave, which puts what
/// follows it at the line's end.
///
/// ```
/// use pamba_windows::view::{View, button, row, spacer, text};
///
/// fn head() -> View<()> {
///     row((text("Visits"), spacer(), button("New").on_press(()))).into()
/// }
/// # let _ = head();
/// ```
pub fn spacer<M>() -> Spacer<M> {
    Spacer {
        attrs: Attrs::default(),
        spec: SpacerSpec { length: None },
    }
}

impl<M> Spacer<M> {
    /// The spacer is this long along its line and takes no more.
    pub fn fixed(mut self, length: f64) -> Self {
        self.spec.length = Some(length);
        self
    }
}
