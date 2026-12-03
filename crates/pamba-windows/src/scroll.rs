//! Windows' scrolling areas, whose content stands clear of their edge by the room the keyboard's
//! mark takes outside a stop.
//!
//! A scrolling area cuts what it scrolls at its own edge, and the keyboard's mark stands outside
//! the edge of what holds the keyboard, so a stop at the content's edge would show its mark on
//! three sides. The area's own padding does not help: Windows' style for it narrows the area that
//! shows the content by it (`generic.xaml`, `DefaultScrollViewerStyle`, the content presenter's
//! margin). So the content is set inside a border that holds it clear of every edge.

use windows_reactor::{
    AutomationHeadingLevel, AutomationLiveSetting, Border, HorizontalAlignment,
    ScrollBarVisibility, ScrollView, ThemeTransition, Thickness, VerticalAlignment, View,
};

use crate::xaml::MARK_ROOM;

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

#[cfg(test)]
mod tests {
    use windows_reactor::{Border, Button, ScrollView, Thickness, View};

    use super::{InsetContent as _, ScrollViewer};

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
