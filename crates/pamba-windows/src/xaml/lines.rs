//! Windows' measure of a line's parts: where its fact stands, read whenever the line's size
//! changes and after a drawing that changes the line.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_core::{EventRevoker, Interface as _, Weak};
use windows_reactor::Callback;

use super::bindings::{
    DependencyObject, FrameworkElement, Grid, Size, UIElement, VisualTreeHelper,
};
use super::{root, tagged, when_reached};

/// A line heard: its grid, what tells its component where the fact stands, what it was last told,
/// and the hearing of its size, which stops as the entry goes.
struct Heard {
    grid: Weak<Grid>,
    told: Callback<bool>,
    beneath: bool,
    _sized: EventRevoker,
}

thread_local! {
    /// Each line heard, by its tag.
    static LINES: RefCell<HashMap<Rc<str>, Heard>> = RefCell::new(HashMap::new());
}

/// Hears each change of the size of the line tagged `tag`, telling `told` whether its fact now
/// stands beneath its lead whenever that changes, and measures it once now: once the window's root
/// is known, since the line is found from it. Does nothing where the line is not in the window's
/// content by then.
pub(crate) fn hear(tag: Rc<str>, told: Callback<bool>) {
    if root().is_none() {
        when_reached(move || hear(tag, told));
        return;
    }
    let Some(grid) = tagged(&tag).and_then(|line| line.cast::<Grid>().ok()) else {
        return;
    };
    let Ok(sized) = grid.cast::<FrameworkElement>() else {
        return;
    };
    // XAML raises the change on the window's thread; its handler must still be sendable.
    let heard = tag.to_string();
    let Ok(revoker) = sized.SizeChanged(move |_, _| measure(&heard)) else {
        return;
    };
    let Ok(weak) = grid.downgrade() else {
        return;
    };
    LINES.with_borrow_mut(|lines| {
        lines.insert(
            Rc::clone(&tag),
            Heard {
                grid: weak,
                told,
                beneath: false,
                _sized: revoker,
            },
        );
    });
    measure(&tag);
}

/// The line tagged `tag` is gone: its size is heard no more.
pub(crate) fn gone(tag: &str) {
    // The thread's state can be gone as the window's thread ends.
    let _ = LINES.try_with(|lines| lines.borrow_mut().remove(tag));
}

/// Measures the line tagged `tag` as it now stands and tells its component where its fact stands,
/// where that changed. Does nothing where the line is not heard or not yet laid out.
pub(crate) fn measure(tag: &str) {
    let Some(grid) = LINES.with_borrow(|lines| lines.get(tag).and_then(|line| line.grid.upgrade()))
    else {
        return;
    };
    let Some(beneath) = beneath(&grid) else {
        return;
    };
    let told = LINES.with_borrow_mut(|lines| {
        let line = lines.get_mut(tag).filter(|line| line.beneath != beneath)?;
        line.beneath = beneath;
        Some(line.told.clone())
    });
    // Not borrowed while the component is told: telling can reach the lines through here.
    if let Some(told) = told {
        told.call(beneath);
    }
}

/// Whether the fact of the line `grid` stands beneath its lead, by Windows' measure: None where
/// the line is not yet laid out.
fn beneath(grid: &Grid) -> Option<bool> {
    let whole = grid.cast::<FrameworkElement>().ok()?.ActualWidth().ok()?;
    if whole <= 0.0 {
        return None;
    }
    let parent = grid.cast::<DependencyObject>().ok()?;
    let count = VisualTreeHelper::GetChildrenCount(&parent).ok()?;
    let parts: Vec<UIElement> = (0..count)
        .filter_map(|index| VisualTreeHelper::GetChild(&parent, index).ok())
        .filter_map(|part| part.cast::<UIElement>().ok())
        .collect();
    // The lead, the fact, then each fixed part, in the order the line draws them.
    let [lead, fact, fixed @ ..] = parts.as_slice() else {
        return None;
    };
    // What each part asks, which does not depend on where the fact stands.
    let asks = |part: &UIElement| part.DesiredSize().map_or(0.0, |size| f64::from(size.Width));
    // The fact's words with no bound across; the next layout measures it again in its cell.
    let unbounded = Size {
        Width: f32::INFINITY,
        Height: f32::INFINITY,
    };
    fact.Measure(unbounded).ok()?;
    let own = asks(fact);
    let _ = fact.InvalidateMeasure();
    let fixed: Vec<f64> = fixed.iter().map(asks).collect();
    let spacing = grid.ColumnSpacing().unwrap_or(0.0);
    Some(!beside(whole, spacing, asks(lead), &fixed, own))
}

/// Whether a fact `fact` wide stands beside the lead on a line `line` wide, whose lead is `lead`
/// wide and whose fixed parts are as wide as `fixed`, with `spacing` between each column and the
/// next: the lead's, the fact's and each fixed part's, the fact's column standing whether or not
/// the fact is in it.
fn beside(line: f64, spacing: f64, lead: f64, fixed: &[f64], fact: f64) -> bool {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a line holds a handful of parts, far inside an `f64`'s exact range"
    )]
    let gaps = (fixed.len() + 1) as f64;
    let left = line - lead - fixed.iter().sum::<f64>() - spacing * gaps;
    fact <= left
}

#[cfg(test)]
mod tests {
    use super::beside;

    #[test]
    fn a_fact_as_wide_as_the_room_left_stands_beside_and_one_wider_beneath() {
        // 400 wide: lead 120, fixed 60 and 40, three gaps of 10: 150 left.
        assert!(beside(400.0, 10.0, 120.0, &[60.0, 40.0], 150.0));
        assert!(!beside(400.0, 10.0, 120.0, &[60.0, 40.0], 150.5));
    }

    #[test]
    fn the_gap_before_the_facts_column_counts_with_no_fixed_part() {
        assert!(beside(200.0, 8.0, 100.0, &[], 92.0));
        assert!(!beside(200.0, 8.0, 100.0, &[], 93.0));
    }

    #[test]
    fn a_line_its_fixed_parts_overfill_puts_any_fact_beneath() {
        assert!(!beside(150.0, 0.0, 100.0, &[80.0], 0.5));
    }
}
