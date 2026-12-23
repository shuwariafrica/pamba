//! The calendar a date picker opens, given the keyboard on a day.
//!
//! Windows gives an opened calendar's keyboard to its first control, the month's header, whether
//! Enter or a click opened it (`FlyoutBase_partial.cpp:2256` in `microsoft-ui-xaml`), and an arrow
//! there moves nothing she meant: the days are three Tabs on. So as the keyboard comes into such
//! a calendar from outside it, it is moved to the day the calendar opens on (`days::opened_on`).
//! Today there is the day the border of the picker states (`DayPicker::today`), else the
//! computer's: read from the picker through its parents, and from the calendar by the walk up that
//! goes on from its popup to where it is shown.
//!
//! The day's cell must be made when the keyboard comes, and a calendar makes the cells of the month
//! it shows. A picker holding a day shows that day's month. One holding none shows the month it
//! was last given, else the computer's today's (`calendardatepicker_partial.cpp:994`), so as the
//! keyboard comes to the picker it is given the month of the day its calendar will open on.
//! The move keeps the state the opening gave: after a click no mark is drawn, and her arrow still
//! acts on the day. A move inside the calendar is hers, and left as it is. A picker she presses
//! takes the keyboard, so that the calendar's close returns it there (`pressed`).

use windows_core::Interface as _;

use super::bindings::{
    AutomationProperties, CalendarDatePicker, CalendarView, CalendarViewDayItem, DateTime,
    DependencyObject, FocusState, GettingFocusEventArgs, PointerRoutedEventArgs, UIElement,
    VisualTreeHelper,
};
use super::{from_element, open_popups, root, walk_from};
use crate::windows::days::{self, CalendarDay};

/// The keyboard is getting an element: where it comes into a calendar a popup shows from outside
/// that calendar, it is given the cell of the day the calendar opens on, where that cell is made.
pub(super) fn getting(getting: &GettingFocusEventArgs) {
    let Ok(new) = getting.NewFocusedElement() else {
        return;
    };
    if let Ok(picker) = new.cast::<CalendarDatePicker>() {
        shows_today(&picker);
        return;
    }
    let Some(calendar) = calendar_of(new) else {
        return;
    };
    let from_inside = getting
        .OldFocusedElement()
        .ok()
        .and_then(calendar_of)
        .is_some_and(|old| old == calendar);
    if from_inside || !shown_by_popup(&calendar) {
        return;
    }
    let Some(day) = opened_on(&calendar) else {
        return;
    };
    if let Some(cell) = cell_of(&calendar, day) {
        // Refused only where the cell cannot take the keyboard, which then lands where Windows sent it.
        let _ = getting.TrySetNewFocusedElement(&cell);
    }
}

/// A press the root hears went down on what `source` stands in. Where a picker took it, as it takes
/// a left press, a finger's or a pen's on itself to open its calendar at the release, the picker
/// is given the keyboard as a button takes it on its press (`ButtonBase_Partial.cpp:689-703`):
/// the picker takes the press without it (`calendardatepicker_partial.cpp:669-675`), and the
/// calendar's close returns the keyboard to what held it before, where Enter would act again. A
/// press `stopped` at the picker's template, which the picker did not take, gives it nothing.
pub(super) fn pressed(
    args: &PointerRoutedEventArgs,
    source: Option<windows_core::IInspectable>,
    stopped: bool,
) {
    if stopped || !args.Handled().unwrap_or(false) {
        return;
    }
    let mut at = source.and_then(|source| source.cast::<DependencyObject>().ok());
    while let Some(element) = at {
        if element.cast::<CalendarDatePicker>().is_ok() {
            if let Ok(picker) = element.cast::<UIElement>() {
                // Refused only where the picker cannot take the keyboard, which then stays.
                let _ = picker.Focus(FocusState::Pointer);
            }
            return;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
}

/// Gives `picker` the month of the day its calendar opens on where it holds no day: today, or the
/// end of the days it offers nearer today. Where it holds a day, Windows shows that day's month as
/// the calendar opens, whatever it was given.
fn shows_today(picker: &CalendarDatePicker) {
    let (Some(first), Some(last)) = (
        picker.MinDate().ok().and_then(day_of),
        picker.MaxDate().ok().and_then(day_of),
    ) else {
        return;
    };
    let today = picker_today(picker).unwrap_or_else(days::today);
    if let Some(noon) = days::noon(days::opened_on(None, (first, last), today)) {
        // Refused only where Windows cannot show the day, which then shows the month it would have.
        let _ = picker.SetDisplayDate(DateTime {
            UniversalTime: noon.universal_time,
        });
    }
}

/// The day the border `picker` stands in states as today, through its parents. The picker stands
/// in the window, so this needs no root: the root is not yet known when the keyboard first comes to
/// a picker as the window opens.
fn picker_today(picker: &CalendarDatePicker) -> Option<CalendarDay> {
    let mut at = picker.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if let Some(day) = AutomationProperties::GetAutomationId(&element)
            .ok()
            .and_then(|id| days::stated(&id.to_string_lossy()))
        {
            return Some(day);
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// The day the border of the picker whose calendar `element` stands in states as today, by the walk
/// up from it that goes on from a popup to where it is shown.
fn stated_today(element: DependencyObject) -> Option<CalendarDay> {
    from_element(&root()?, element, days::stated)
}

/// The calendar `element` stands in, itself included.
fn calendar_of(element: DependencyObject) -> Option<CalendarView> {
    let mut at = Some(element);
    while let Some(element) = at {
        if let Ok(calendar) = element.cast::<CalendarView>() {
            return Some(calendar);
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// Whether what an open popup shows holds `calendar`: a calendar a picker opened, not one laid in
/// the window, whose keyboard a Tab brings in at its edge as Windows places it. What a popup shows
/// stands under the window's popup root, so the walk up meets it on the way, not at the top.
fn shown_by_popup(calendar: &CalendarView) -> bool {
    let Some(root) = root() else {
        return false;
    };
    let popups = open_popups(&root);
    let mut at = calendar.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if popups.iter().any(|(shown, _)| *shown == element) {
            return true;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    false
}

/// The day `calendar` opens on, from the day it holds and the days it offers, read from the
/// calendar itself, which its picker keeps as the program gave them, and the day its picker's
/// border states as today.
fn opened_on(calendar: &CalendarView) -> Option<CalendarDay> {
    let held = calendar
        .SelectedDates()
        .ok()
        .filter(|dates| dates.Size().unwrap_or(0) > 0)
        .and_then(|dates| dates.GetAt(0).ok())
        .and_then(day_of);
    let first = calendar.MinDate().ok().and_then(day_of)?;
    let last = calendar.MaxDate().ok().and_then(day_of)?;
    let today = calendar
        .cast::<DependencyObject>()
        .ok()
        .and_then(stated_today)
        .unwrap_or_else(days::today);
    Some(days::opened_on(held, (first, last), today))
}

/// The cell of `day` among those `calendar` has made.
fn cell_of(calendar: &CalendarView, day: CalendarDay) -> Option<CalendarViewDayItem> {
    walk_from(calendar.cast::<DependencyObject>().ok()?, |element| {
        let cell = element.cast::<CalendarViewDayItem>().ok()?;
        (cell.Date().ok().and_then(day_of) == Some(day)).then_some(cell)
    })
}

fn day_of(instant: DateTime) -> Option<CalendarDay> {
    days::day_of(windows_reactor::DateTime {
        universal_time: instant.UniversalTime,
    })
}
