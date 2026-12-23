//! A voice note's slider, set where the reactor does not reach.

use windows_core::{HSTRING, Interface as _};

use super::bindings::{AutomationProperties, DependencyObject, RangeBase, Slider};
use super::tagged;

/// Sets how far one arrow key, and one Page Up or Page Down, moves the slider tagged `tag`, and
/// takes away the tooltip over its thumb, whose raw seconds the row's own clock beside it says.
pub(crate) fn step(tag: &str, small: f64, large: f64) {
    let Some(element) = tagged(tag) else {
        return;
    };
    // Where Windows refuses, the slider keeps its own step and its tooltip.
    if let Ok(slider) = element.cast::<RangeBase>() {
        let _ = slider.SetSmallChange(small);
        let _ = slider.SetLargeChange(large);
    }
    if let Ok(slider) = element.cast::<Slider>() {
        let _ = slider.SetIsThumbToolTipEnabled(false);
    }
}

/// Has a screen reader read the slider tagged `tag` as standing at `place`, the words of where the
/// note stands, since its own value is a number of seconds.
pub(crate) fn place(tag: &str, place: &str) {
    if let Some(slider) = tagged(tag).and_then(|element| element.cast::<DependencyObject>().ok()) {
        // Where Windows refuses, the slider is read by its number alone.
        let _ = AutomationProperties::SetItemStatus(&slider, &HSTRING::from(place));
    }
}
