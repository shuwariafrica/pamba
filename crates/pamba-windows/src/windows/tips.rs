//! A teaching tip that holds what is wider than prose, such as a table of keys.

use std::cell::Cell;
use std::rc::Rc;

use windows_reactor::{Border, Component, ComponentContext, TeachingTip, View, ViewContext};

use crate::windows::xaml::tips;

mod sealed {
    pub trait Sealed {}
    impl Sealed for windows_reactor::TeachingTip {}
}

/// Windows' `TeachingTip`, as wide and as tall as its content up to its window's room.
pub trait WideToContent: sealed::Sealed + Sized {
    /// The tip measured to its content, bounded by its window less the tip's distance from each
    /// edge, where Windows caps every tip at a width for prose and a height of 520 effective
    /// pixels. Content wider than the room wraps or scrolls inside it as the content lays itself
    /// out. The room follows the window as it changes. Every other tip keeps Windows' cap.
    ///
    /// ```no_run
    /// use pamba_windows::old::ui::{
    ///     Grid, GridLength, TeachingTip, TextBlock, View, WideToContent,
    /// };
    ///
    /// // In the drawing: the keys that act where she stands, opened by F1.
    /// fn keys(open: bool) -> View {
    ///     let map = Grid::new()
    ///         .columns([GridLength::Auto, GridLength::STAR])
    ///         .column_spacing(24.0)
    ///         .children([
    ///             TextBlock::new().text("Ctrl+Enter").into(),
    ///             TextBlock::new().text("Take payment for the open sale").grid_column(1).into(),
    ///         ]);
    ///     TeachingTip::new()
    ///         .title("Keys here")
    ///         .content(map)
    ///         .is_light_dismiss_enabled(true)
    ///         .is_open(open)
    ///         .wide_to_content()
    ///         .into()
    /// }
    /// ```
    fn wide_to_content(self) -> WideTip;
}

impl WideToContent for TeachingTip {
    fn wide_to_content(self) -> WideTip {
        WideTip { tip: self }
    }
}

/// A tip as wide as its content, as [`WideToContent::wide_to_content`] makes it.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct WideTip {
    tip: TeachingTip,
}

impl From<WideTip> for View {
    fn from(tip: WideTip) -> Self {
        Self::component::<Shown>(tip)
    }
}

thread_local! {
    /// The number of the next tip's tag.
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// The tip as drawn: inside a border the layer finds it by, so that the tip keeps whatever
/// automation identifier the program gave it.
struct Shown {
    tag: Rc<str>,
}

impl Component for Shown {
    type Input = WideTip;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = NEXT.get();
        NEXT.set(number.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-tip-{number}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let tag = Rc::clone(&self.tag);
        // Once the drawing stands, before the tip's template is first applied at its layout; again
        // whenever a drawing changes the tip, as opening it does.
        context.use_effect(
            "pamba-windows: a tip as wide as its content",
            input.clone(),
            move || {
                tips::widen(&tag);
                None
            },
        );
        Border::new()
            .automation_id(&*self.tag)
            .content(input.tip.clone())
            .into()
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        tips::gone(&self.tag);
    }
}
