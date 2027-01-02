//! Windows' scrolling areas, whose content stands clear of their edge by the room the keyboard's
//! mark takes outside a stop.
//!
//! A scrolling area cuts what it scrolls at its own edge, and the keyboard's mark stands outside
//! the edge of what holds the keyboard, so a stop at the content's edge would show its mark on
//! three sides. The area's own padding does not help: Windows' style for it narrows the area that
//! shows the content by it (`generic.xaml`, `DefaultScrollViewerStyle`, the content presenter's
//! margin). So the content is set inside a border that holds it clear of every edge.

use windows_reactor::{
    AutomationHeadingLevel, AutomationLiveSetting, Border, Callback, Component, ComponentContext,
    ElementRef, HorizontalAlignment, ScrollBarVisibility, ScrollView, ScrollViewMetrics,
    ThemeTransition, Thickness, VerticalAlignment, View, ViewContext,
};

use crate::windows::xaml::MARK_ROOM;

/// `content` held clear of a scrolling area's every edge.
fn inset(content: impl Into<View>) -> Border {
    Border::new()
        .padding(Thickness::xy(MARK_ROOM.0, MARK_ROOM.1))
        .content(content)
}

/// Windows' `ScrollViewer`, whose content stands clear of its every edge by the room the keyboard's
/// mark takes, so that a stop at the content's edge shows its mark whole.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use]
pub struct ScrollViewer(windows_reactor::ScrollViewer);

/// Methods that hand their arguments on to the reactor's `ScrollViewer` unchanged.
macro_rules! forwarded {
    ($($name:ident($($argument:ident: $kind:ty),*);)*) => {
        $(
            pub fn $name(self, $($argument: $kind),*) -> Self {
                Self(self.0.$name($($argument),*))
            }
        )*
    };
}

impl ScrollViewer {
    pub fn new() -> Self {
        Self(windows_reactor::ScrollViewer::new())
    }

    /// Sets what the area scrolls, held clear of its every edge.
    pub fn content(self, content: impl Into<View>) -> Self {
        Self(self.0.content(inset(content)))
    }

    forwarded! {
        horizontal_scroll_bar_visibility(visibility: ScrollBarVisibility);
        vertical_scroll_bar_visibility(visibility: ScrollBarVisibility);
        canvas_left(left: f64);
        canvas_top(top: f64);
        canvas_z_index(index: i32);
        grid_row(row: i32);
        grid_column(column: i32);
        grid_row_span(span: i32);
        grid_column_span(span: i32);
        relative_align_left();
        relative_align_top();
        relative_align_right();
        relative_align_bottom();
        relative_align_horizontal_center();
        relative_align_vertical_center();
        automation_name(name: impl AsRef<str>);
        automation_id(id: impl AsRef<str>);
        automation_heading_level(level: AutomationHeadingLevel);
        automation_help_text(text: impl AsRef<str>);
        automation_full_description(description: impl AsRef<str>);
        automation_live_setting(setting: AutomationLiveSetting);
        width(width: f64);
        height(height: f64);
        min_width(width: f64);
        max_width(width: f64);
        min_height(height: f64);
        max_height(height: f64);
        margin(margin: impl Into<Thickness>);
        horizontal_alignment(alignment: HorizontalAlignment);
        vertical_alignment(alignment: VerticalAlignment);
        opacity(opacity: f64);
    }

    pub fn transitions(self, transitions: impl IntoIterator<Item = ThemeTransition>) -> Self {
        Self(self.0.transitions(transitions))
    }

    pub fn transitions_optional(
        self,
        transitions: Option<impl IntoIterator<Item = ThemeTransition>>,
    ) -> Self {
        Self(self.0.transitions_optional(transitions))
    }
}

impl From<ScrollViewer> for View {
    fn from(area: ScrollViewer) -> Self {
        area.0.into()
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for windows_reactor::ScrollView {}
}

/// Windows' `ScrollView`, given content that stands clear of its every edge.
///
/// `ScrollView` keeps the reactor's own name, so that an `ElementRef<ScrollView>` still observes
/// its scrolling, and its own `content` sets the content flush with its edge, where the keyboard's
/// mark of a stop at that edge is cut away. Content goes in by
/// [`inset_content`](Self::inset_content).
pub trait InsetContent: sealed::Sealed + Sized {
    /// Sets what the area scrolls, held clear of its every edge by the room the keyboard's mark
    /// takes, so that a stop at the content's edge shows its mark whole.
    #[must_use]
    fn inset_content(self, content: impl Into<View>) -> Self;
}

impl InsetContent for ScrollView {
    fn inset_content(self, content: impl Into<View>) -> Self {
        self.content(inset(content))
    }
}

/// Windows' `ScrollView` held at its end: a conversation, a log.
pub trait EndAnchor: sealed::Sealed + Sized {
    /// The area opened at the end of what it scrolls, following the end while she stands there as
    /// more is added, and keeping what she reads where it is once she has scrolled back.
    fn anchored_at_end(self) -> EndAnchored;
}

impl EndAnchor for ScrollView {
    fn anchored_at_end(self) -> EndAnchored {
        EndAnchored {
            view: self,
            at_end: None,
            to_end: 0,
        }
    }
}

/// A scrolling area held at its end, as [`EndAnchor::anchored_at_end`] makes it.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct EndAnchored {
    view: ScrollView,
    at_end: Option<Callback<bool>>,
    to_end: u64,
}

impl EndAnchored {
    /// Tells `at_end` whether the area stands at its end, once it first shows and whenever that
    /// changes: what a program marks "newer below" by.
    pub fn on_at_end(mut self, at_end: Callback<bool>) -> Self {
        self.at_end = Some(at_end);
        self
    }

    /// Scrolls to the end each time `asked` is other than it was: a count the program moves on
    /// her press to go to the newest.
    pub const fn scroll_to_end_on(mut self, asked: u64) -> Self {
        self.to_end = asked;
        self
    }
}

impl From<EndAnchored> for View {
    fn from(anchored: EndAnchored) -> Self {
        Self::component::<Anchored>(anchored)
    }
}

/// How near the end, in view pixels, still stands at it: a layout's rounding, never a line.
const AT_THE_END: f64 = 1.0;

/// Whether an area of `metrics` stands at its end.
fn at_end(metrics: &ScrollViewMetrics) -> bool {
    metrics.extent_height - metrics.viewport_height - metrics.vertical_offset <= AT_THE_END
}

/// The offset of an area of `metrics` at its end, where it can be scrolled to.
fn end_of(metrics: &ScrollViewMetrics) -> Option<f64> {
    let end = (metrics.extent_height - metrics.viewport_height).max(0.0);
    end.is_finite().then_some(end)
}

/// What an end-anchored area knows of itself between one look at it and the next.
#[derive(Debug, PartialEq)]
struct Anchor {
    /// Whether it is held at its end: from when it opens until she scrolls back, and again once
    /// she stands there. Windows' own anchor keeps the end in view only where nothing but the
    /// content below what is in view changes; it lets go as the area itself grows or shrinks, and
    /// before its first content has its whole height.
    held: bool,
    /// The heights last seen, of the content and of the area, and how far down it stood.
    was: Option<(f64, f64, f64)>,
    /// Whether it stood at its end when last told.
    told: Option<bool>,
}

impl Default for Anchor {
    fn default() -> Self {
        Self {
            held: true,
            was: None,
            told: None,
        }
    }
}

/// What one look at the area's metrics asks: a scroll to an offset, without animation, and what
/// the program is told.
#[derive(Debug, PartialEq)]
struct Seen {
    scroll_to: Option<f64>,
    tell: Option<bool>,
}

impl Anchor {
    /// The area's metrics are `metrics` now.
    fn seen(&mut self, metrics: &ScrollViewMetrics) -> Seen {
        // Its content is laid out once it has an extent; until then it has no end to stand at.
        if metrics.extent_height <= 0.0 {
            return Seen {
                scroll_to: None,
                tell: None,
            };
        }
        // She scrolls back where neither height has changed and it stands higher than it did. Where
        // a height has changed, it was the layout that moved the end from under her; and where it
        // stands lower and still short of the end, a scroll asked for before that arrived where the
        // end had been.
        let (extent, viewport, offset) = (
            metrics.extent_height,
            metrics.viewport_height,
            metrics.vertical_offset,
        );
        // What Windows said of the list is held against what it said before: the same number
        // is the same list.
        #[allow(
            clippy::float_cmp,
            reason = "two readings of one measure are the same where Windows gives the same number"
        )]
        let back = self
            .was
            .replace((extent, viewport, offset))
            .is_some_and(|was| was.0 == extent && was.1 == viewport && offset < was.2);
        let now = at_end(metrics);
        if !now && self.held && !back {
            return Seen {
                scroll_to: end_of(metrics),
                tell: None,
            };
        }
        self.held = now;
        let tell = (self.told != Some(now)).then_some(now);
        self.told = Some(now);
        Seen {
            scroll_to: None,
            tell,
        }
    }
}

/// What an end-anchored area is told.
enum AnchoredMessage {
    Seen(ScrollViewMetrics),
}

/// An end-anchored area as drawn.
struct Anchored {
    reference: ElementRef<ScrollView>,
    anchor: Anchor,
    /// The metrics last seen, from which a scroll on her press is made.
    last: Option<ScrollViewMetrics>,
    at_end: Option<Callback<bool>>,
    to_end: u64,
}

impl Component for Anchored {
    type Input = EndAnchored;
    type Message = AnchoredMessage;

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        Self {
            reference: ElementRef::new(),
            anchor: Anchor::default(),
            last: None,
            at_end: input.at_end.clone(),
            to_end: input.to_end,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        self.at_end.clone_from(&input.at_end);
        if input.to_end != self.to_end {
            self.to_end = input.to_end;
            // Whatever is added with her press moves the end on: she goes to that one.
            self.anchor.held = true;
            // Standing at the end she is taken along by what is added. A scroll asked for here
            // would arrive after that, where the end had been, with what she sent below the edge.
            if let Some(metrics) = self.last.filter(|metrics| !at_end(metrics))
                && let Some(end) = end_of(&metrics)
            {
                let _ =
                    self.reference
                        .request_scroll_to(metrics.horizontal_offset, end, false, |_| {});
            }
        }
    }

    fn update(&mut self, message: Self::Message, _context: &ComponentContext<'_, Self>) {
        let AnchoredMessage::Seen(metrics) = message;
        self.last = Some(metrics);
        let seen = self.anchor.seen(&metrics);
        if let Some(end) = seen.scroll_to {
            let _ = self
                .reference
                .request_scroll_to(metrics.horizontal_offset, end, false, |_| {});
        }
        if let (Some(now), Some(at_end)) = (seen.tell, &self.at_end) {
            at_end.call(now);
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let reference = self.reference.clone();
        let seen = context.callback(AnchoredMessage::Seen);
        context.use_effect_guard(
            "pamba-windows: an end-anchored area's view",
            (),
            move || reference.observe_view(move |metrics| seen.call(metrics)),
        );
        // Windows keeps what she reads in place as content is added, and the end in view while she
        // stands at it; it does not open there.
        input
            .view
            .clone()
            .vertical_anchor_ratio(1.0)
            .element_ref(&self.reference)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use windows_reactor::{Border, Button, ScrollView, ScrollViewMetrics, Thickness, View};

    use super::{Anchor, InsetContent as _, ScrollViewer, Seen};

    /// An area 300 pixels high over `extent` pixels of content, scrolled `offset` down.
    fn area(extent: f64, offset: f64) -> ScrollViewMetrics {
        ScrollViewMetrics {
            viewport_width: 400.0,
            viewport_height: 300.0,
            extent_width: 400.0,
            extent_height: extent,
            vertical_offset: offset,
            ..ScrollViewMetrics::default()
        }
    }

    fn seen(scroll_to: Option<f64>, tell: Option<bool>) -> Seen {
        Seen { scroll_to, tell }
    }

    #[test]
    fn an_area_not_yet_laid_out_is_neither_scrolled_nor_told() {
        let mut anchor = Anchor::default();
        assert_eq!(anchor.seen(&area(0.0, 0.0)), seen(None, None));
        assert!(
            anchor.held,
            "an area with no content is held at the end it will have"
        );
    }

    #[test]
    fn an_area_opens_at_its_end_and_tells_it_stands_there() {
        let mut anchor = Anchor::default();
        assert_eq!(anchor.seen(&area(1000.0, 0.0)), seen(Some(700.0), None));
        assert_eq!(anchor.seen(&area(1000.0, 700.0)), seen(None, Some(true)));
        assert_eq!(anchor.seen(&area(1000.0, 700.0)), seen(None, None));
    }

    /// A conversation whose messages are laid out in two passes opens at the last of them.
    #[test]
    fn an_area_whose_content_grows_as_it_opens_goes_on_to_its_end() {
        let mut anchor = Anchor::default();
        assert_eq!(anchor.seen(&area(400.0, 0.0)), seen(Some(100.0), None));
        assert_eq!(anchor.seen(&area(1000.0, 0.0)), seen(Some(700.0), None));
        assert_eq!(anchor.seen(&area(1000.0, 700.0)), seen(None, Some(true)));
    }

    /// What takes room beneath the area while she stands at its end, and gives it back, leaves her
    /// at the end each time.
    #[test]
    fn an_area_she_stands_at_the_end_of_stays_there_as_it_grows_and_shrinks() {
        let mut anchor = Anchor::default();
        let _ = anchor.seen(&area(1000.0, 0.0));
        let _ = anchor.seen(&area(1000.0, 700.0));
        let low = |offset| ScrollViewMetrics {
            viewport_height: 120.0,
            ..area(1000.0, offset)
        };
        assert_eq!(anchor.seen(&low(700.0)), seen(Some(880.0), None));
        assert_eq!(anchor.seen(&low(880.0)), seen(None, None));
        assert_eq!(anchor.seen(&area(1200.0, 880.0)), seen(Some(900.0), None));
        assert_eq!(anchor.seen(&area(1200.0, 900.0)), seen(None, None));
    }

    #[test]
    fn an_area_whose_content_fits_is_at_its_end_without_a_scroll() {
        let mut anchor = Anchor::default();
        assert_eq!(anchor.seen(&area(200.0, 0.0)), seen(None, Some(true)));
    }

    #[test]
    fn an_area_scrolled_back_is_told_once_and_left_where_she_is() {
        let mut anchor = Anchor::default();
        let _ = anchor.seen(&area(1000.0, 0.0));
        let _ = anchor.seen(&area(1000.0, 700.0));
        assert_eq!(anchor.seen(&area(1000.0, 400.0)), seen(None, Some(false)));
        assert_eq!(anchor.seen(&area(1600.0, 400.0)), seen(None, None));
        assert_eq!(anchor.seen(&area(1600.0, 1300.0)), seen(None, Some(true)));
    }

    /// What she sends is laid out as the area beneath it changes too: the scroll asked for by the first of the two arrives
    /// where the end stood then, and she is taken on to where it stands now.
    #[test]
    fn a_scroll_that_arrives_where_the_end_had_been_goes_on_to_the_end() {
        let mut anchor = Anchor::default();
        let _ = anchor.seen(&area(1000.0, 0.0));
        let _ = anchor.seen(&area(1000.0, 700.0));
        assert_eq!(anchor.seen(&area(1080.0, 700.0)), seen(Some(780.0), None));
        let low = |offset| ScrollViewMetrics {
            viewport_height: 260.0,
            ..area(1080.0, offset)
        };
        assert_eq!(anchor.seen(&low(700.0)), seen(Some(820.0), None));
        assert_eq!(anchor.seen(&low(780.0)), seen(Some(820.0), None));
        assert_eq!(anchor.seen(&low(820.0)), seen(None, None));
        assert_eq!(
            anchor.seen(&low(500.0)),
            seen(None, Some(false)),
            "she scrolls back and is left there"
        );
    }

    #[test]
    fn half_a_pixel_short_of_the_end_stands_at_it() {
        let mut anchor = Anchor::default();
        assert_eq!(anchor.seen(&area(1000.0, 699.5)), seen(None, Some(true)));
    }

    fn held_clear(content: Button) -> Border {
        Border::new()
            .padding(Thickness::xy(7.0, 3.0))
            .content(content)
    }

    #[test]
    fn a_scroll_viewers_content_stands_clear_of_every_edge_by_the_marks_room() {
        let drawn = View::from(ScrollViewer::new().width(200.0).content(Button::new()));
        let clear = View::from(
            windows_reactor::ScrollViewer::new()
                .width(200.0)
                .content(held_clear(Button::new())),
        );
        assert_eq!(drawn, clear);
    }

    #[test]
    fn a_scroll_views_inset_content_stands_clear_of_every_edge_by_the_marks_room() {
        let drawn = View::from(ScrollView::new().inset_content(Button::new()));
        let clear = View::from(ScrollView::new().content(held_clear(Button::new())));
        assert_eq!(drawn, clear);
    }
}
