//! A wheel that a row of parts took and could not use, handed on.
//!
//! A flow stands in a scroller of its own, which scrolls across where one part is wider than the
//! work. Windows hands a wheel to the innermost scroller that can move at all, in either
//! direction (`ScrollViewer_Partial.cpp:2768-2890` and `IsContentScrollable`), and calls it handled whether or not
//! anything moved. So one part a few pixels too wide stopped the wheel over the whole of a page or
//! a form. What the flow's scroller took goes on to the nearest area around it that moves up and
//! down, as it would have with no flow between.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows_core::{IInspectable, Interface as _};

use super::agile::boxed;
use super::bindings::{
    DependencyObject, PointerEventHandler, PointerRoutedEventArgs, RoutedEventArgs, ScrollView,
    ScrollViewer, UIElement, VisualTreeHelper,
};

/// How far one notch moves an area, in effective pixels: Windows' own, measured on its own scroller.
const NOTCH: f64 = 82.0;

/// For how long after a turn the next goes on from where that one is taking the area, and not from
/// where the area has got to by then.
const ON_ITS_WAY: Duration = Duration::from_millis(400);

thread_local! {
    /// Where the last turn is taking an area, and when it was made.
    static GOING: Cell<Option<(f64, Instant)>> = const { Cell::new(None) };
}

/// Hands on what `scroller`, a flow's own, takes of the wheel and has no use for, for as long as it
/// stands.
pub(crate) fn hands_on(scroller: &UIElement) {
    let Ok(handler) = boxed(PointerEventHandler::new(|scroller, args| {
        if let (Some(scroller), Some(args)) = (scroller.as_ref(), args.as_ref()) {
            let _ = handed_on(scroller, args);
        }
        Ok(())
    })) else {
        return;
    };
    if let Ok(event) = UIElement::PointerWheelChangedEvent() {
        // Asked for whether or not it was handled: it is the handled ones that are handed on.
        let _ = scroller.AddHandler(&event, &handler, true);
    }
}

/// How far `at` can move across and down, where it is an area that scrolls.
fn moves(at: &DependencyObject) -> Option<(f64, f64)> {
    if let Ok(area) = at.cast::<ScrollViewer>() {
        return Some((
            area.ScrollableWidth().unwrap_or(0.0),
            area.ScrollableHeight().unwrap_or(0.0),
        ));
    }
    let area = at.cast::<ScrollView>().ok()?;
    let over = |extent: windows_core::Result<f64>, view: windows_core::Result<f64>| {
        extent.unwrap_or(0.0) - view.unwrap_or(0.0)
    };
    Some((
        over(area.ExtentWidth(), area.ViewportWidth()),
        over(area.ExtentHeight(), area.ViewportHeight()),
    ))
}

fn handed_on(scroller: &IInspectable, args: &PointerRoutedEventArgs) -> Option<()> {
    let wheel = super::wheel::read(args)?;
    if wheel.horizontal
        || wheel.modifiers != windows_reactor::InputModifiers::NONE
        || !args.Handled().ok()?
    {
        return None;
    }
    let own = scroller.cast::<DependencyObject>().ok()?;
    let (across, down) = moves(&own)?;
    if across <= 0.0 && down <= 0.0 {
        return None;
    }
    // Something inside it that scrolls took it first, or has handed it on itself.
    let from = args.cast::<RoutedEventArgs>().ok()?.OriginalSource().ok()?;
    let mut at = from.cast::<DependencyObject>().ok()?;
    while at != own {
        if moves(&at).is_some_and(|(across, down)| across > 0.0 || down > 0.0) {
            return None;
        }
        at = VisualTreeHelper::GetParent(&at).ok()?;
    }
    let by = -f64::from(wheel.delta) / 120.0 * NOTCH;
    loop {
        at = VisualTreeHelper::GetParent(&at).ok()?;
        if moves(&at).is_none_or(|(_, down)| down <= 0.5) {
            continue;
        }
        if let Ok(area) = at.cast::<ScrollViewer>() {
            let now = area.VerticalOffset().ok()?;
            let from = GOING
                .get()
                .filter(|(_, since)| since.elapsed() < ON_ITS_WAY)
                .map_or(now, |(to, _)| to);
            let to = (from + by).clamp(0.0, area.ScrollableHeight().ok()?);
            GOING.set(Some((to, Instant::now())));
            area.ChangeView(None, Some(to), None).ok()?;
        } else {
            at.cast::<ScrollView>().ok()?.ScrollBy(0.0, by).ok()?;
        }
        return Some(());
    }
}
