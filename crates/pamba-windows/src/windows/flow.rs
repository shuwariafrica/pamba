//! A flow: parts laid by Windows' measure of each, beside one another while a row holds them.

use std::cell::Cell;
use std::rc::Rc;

use crate::logic::Gaps;
use windows_reactor::{
    Component, ComponentContext, Key, KeyedView, ScrollBarVisibility, View, ViewContext,
};

use crate::windows::scroll::ScrollViewer;
use crate::windows::xaml::flow::{Spacing, given, gone};

/// Parts laid as Windows measures each: a part stands beside the one before while the row holds
/// it, else at the start of a row beneath the row's tallest part. A part wider than the work is
/// laid whole, and the flow scrolls across to it. The parts are read, and the keyboard goes
/// across them, in their order; they move only where a measure changes: the work's width, the
/// scale, the text's size, or a part's own size.
///
/// ```no_run
/// use pamba_windows::old::ui::{FlowPart, TextBlock, View, flow};
///
/// fn sections(takings: View, owed: View, notes: View) -> View {
///     flow([takings.into(), owed.into(), FlowPart::alone(notes)])
///         .gaps(24.0, 24.0)
///         .into()
/// }
/// # let _ = TextBlock::new();
/// ```
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Flow {
    parts: Vec<FlowPart>,
    gaps: Gaps,
}

/// One part of a [`Flow`].
#[derive(Clone, Debug, PartialEq)]
pub struct FlowPart {
    view: View,
    alone: bool,
    key: Option<Key>,
}

impl FlowPart {
    /// `view`, known by `key` from one drawing to the next and not by its place in the flow.
    pub(crate) fn keyed(key: Key, view: View) -> Self {
        Self {
            view,
            alone: false,
            key: Some(key),
        }
    }

    /// `view` on a row of its own.
    pub fn alone(view: impl Into<View>) -> Self {
        Self {
            view: view.into(),
            alone: true,
            key: None,
        }
    }
}

impl<T: Into<View>> From<T> for FlowPart {
    fn from(view: T) -> Self {
        Self {
            view: view.into(),
            alone: false,
            key: None,
        }
    }
}

/// `parts` laid by Windows' measure of each, with no room between them until [`Flow::gaps`].
pub fn flow<P: Into<FlowPart>>(parts: impl IntoIterator<Item = P>) -> Flow {
    Flow {
        parts: parts.into_iter().map(Into::into).collect(),
        gaps: Gaps {
            across: 0.0,
            down: 0.0,
        },
    }
}

impl Flow {
    /// The room between two parts on a row, and between two rows, in effective pixels. A gap
    /// below zero, or not a number, is taken as none.
    pub fn gaps(self, across: f64, down: f64) -> Self {
        Self {
            gaps: Gaps {
                across: room(across),
                down: room(down),
            },
            ..self
        }
    }
}

/// A gap as the panel takes it.
fn room(gap: f64) -> f32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a gap on the screen is far inside an `f32`'s range"
    )]
    let gap = gap as f32;
    if gap.is_finite() { gap.max(0.0) } else { 0.0 }
}

impl From<Flow> for View {
    fn from(flow: Flow) -> Self {
        Self::component::<Laid>(flow)
    }
}

thread_local! {
    static FLOWS: Cell<u64> = const { Cell::new(0) };
}

/// The flow as drawn: Pamba's panel in a scroller that scrolls across.
struct Laid {
    /// The tag the panel carries, by which the layer gives it its gaps, its own for its life.
    tag: Rc<str>,
}

impl Drop for Laid {
    fn drop(&mut self) {
        gone(&self.tag);
    }
}

impl Component for Laid {
    type Input = Flow;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let flow = FLOWS.get();
        FLOWS.set(flow.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-flow-{flow}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let spacing = Spacing {
            gaps: input.gaps,
            alone: input.parts.iter().map(|part| part.alone).collect(),
        };
        let tag = Rc::clone(&self.tag);
        context.use_effect(
            "pamba-windows: a flow's gaps",
            (Rc::clone(&self.tag), spacing.clone()),
            move || {
                given(&tag, spacing);
                None
            },
        );
        ScrollViewer::new()
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(
                windows_reactor::Flow::new()
                    .automation_id(&*self.tag)
                    .keyed_children(input.parts.iter().zip(0_u64..).map(|(part, at)| {
                        let key = part.key.clone().unwrap_or_else(|| Key::from(at));
                        KeyedView::new(key, part.view.clone())
                    })),
            )
            .into()
    }
}
