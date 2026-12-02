//! What the keyboard's coming does to what it comes to: a field of one line holds its text
//! selected where the keyboard came by a key of hers that moved it or by the program's ask, and an
//! element that takes the keyboard and is no control of Windows' own is marked by Windows as a
//! control is.
//!
//! How the keyboard came is heard as Windows moves it: a key of hers moved it where the getting's
//! state and input are the keyboard's, her pointer where its state is the pointer's, and from code
//! otherwise. Of the moves from code, the program's own ask is known by the layer's answer to it,
//! and every other is Windows' own: the window coming forward, a menu, a list or a flyout closing.
//! Her pointer places her caret, and Windows' own moves leave her text and her caret as they were,
//! so neither selects.

use std::cell::Cell;

use windows_core::{IInspectable, Interface as _};

use super::bindings::{
    AutoSuggestBox, ComboBox, Control as XamlControl, DependencyObject, FocusInputDeviceKind,
    FocusState, FrameworkElement, GettingFocusEventArgs, PasswordBox, TextBox, Thickness,
    UIElement, VisualTreeHelper,
};

/// How the keyboard came to what it came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Came {
    /// A key of hers that moved it: Tab, Shift with Tab, an access key.
    HerKey,
    /// The program's ask.
    Asked,
    /// Her pointer's press.
    HerPointer,
    /// Windows' own move.
    Windows,
}

/// What the keyboard came to, as the selection rule tells fields apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A text box of one line, a secret's box, or the box inside a find.
    OneLine,
    /// A text box that takes Return: words on several lines.
    SeveralLines,
    /// Anything else: a control, or no field.
    Other,
}

/// Whether the field's text is selected as the keyboard comes to it. Where the keyboard already
/// stood in the field, nothing changes.
pub(crate) fn selects(came: Came, kind: Kind, held_already: bool) -> bool {
    !held_already && kind == Kind::OneLine && matches!(came, Came::HerKey | Came::Asked)
}

thread_local! {
    /// How the keyboard is coming to the element it is getting, from its getting to its arrival.
    static COMING: Cell<Came> = const { Cell::new(Came::Windows) };
}

/// The keyboard is getting an element: how it comes is kept for its arrival.
pub(super) fn getting(getting: &GettingFocusEventArgs) {
    let state = getting.FocusState().unwrap_or(FocusState::Programmatic);
    let by_key = getting
        .InputDevice()
        .is_ok_and(|device| device == FocusInputDeviceKind::Keyboard);
    let came = match state {
        FocusState::Keyboard if by_key => Came::HerKey,
        FocusState::Pointer => Came::HerPointer,
        _ => Came::Windows,
    };
    COMING.set(came);
}

/// The keyboard has come to `element` by a move that was not the program's ask: an element that
/// is no control is marked, and a field of one line her key moved it to is selected.
pub(super) fn arrived(element: &IInspectable) {
    mark(element);
    if selects(COMING.get(), kind(element), false) {
        select(element);
    }
}

/// The keyboard has come to `element` by the program's ask, where it did not already stand there:
/// the same as any arrival, and a field of one line is selected.
pub(super) fn asked(element: &IInspectable, held_already: bool) {
    mark(element);
    if selects(Came::Asked, kind(element), held_already) {
        select(element);
    }
}

/// Windows marks an element that takes the keyboard and is no control of its own as it marks a
/// button, outside the element's edge. A control's own style decides its mark, and is left alone.
fn mark(element: &IInspectable) {
    if element.cast::<XamlControl>().is_ok() {
        return;
    }
    // Where Windows refuses either, the element keeps the mark it had: none, or one drawn inside
    // its edge.
    if let Ok(element) = element.cast::<FrameworkElement>() {
        let _ = element.SetFocusVisualMargin(OUTSIDE_THE_EDGE);
    }
    if let Ok(element) = element.cast::<UIElement>() {
        let _ = element.SetUseSystemFocusVisuals(true);
    }
}

/// The margin Windows' own button styles give their mark. Drawn inside the edge instead, the mark
/// falls on the element's own fill, which under a contrast theme can be the mark's colour.
const OUTSIDE_THE_EDGE: Thickness = Thickness {
    Left: -super::MARK_OUTSET,
    Top: -super::MARK_OUTSET,
    Right: -super::MARK_OUTSET,
    Bottom: -super::MARK_OUTSET,
};

/// What the selection rule takes `element` to be. Windows' own number box and its editable
/// combo box keep Windows' own way, so the text box inside either is no field here.
fn kind(element: &IInspectable) -> Kind {
    if element.cast::<PasswordBox>().is_ok() {
        return Kind::OneLine;
    }
    let Ok(field) = element.cast::<TextBox>() else {
        return Kind::Other;
    };
    let mut above = element.cast::<DependencyObject>().ok();
    while let Some(at) = above.and_then(|at| VisualTreeHelper::GetParent(&at).ok()) {
        if at.cast::<AutoSuggestBox>().is_ok() {
            return Kind::OneLine;
        }
        if at.cast::<ComboBox>().is_ok() || named_class(&at, "Microsoft.UI.Xaml.Controls.NumberBox")
        {
            return Kind::Other;
        }
        above = Some(at);
    }
    if field.AcceptsReturn().unwrap_or(false) {
        Kind::SeveralLines
    } else {
        Kind::OneLine
    }
}

fn named_class(element: &DependencyObject, class: &str) -> bool {
    element
        .cast::<IInspectable>()
        .and_then(|element| element.GetRuntimeClassName())
        .is_ok_and(|name| name == class)
}

/// The whole text of the field `element` is, selected.
fn select(element: &IInspectable) {
    // Where Windows refuses, the caret stands where Windows put it.
    if let Ok(field) = element.cast::<TextBox>() {
        let _ = field.SelectAll();
    } else if let Ok(field) = element.cast::<PasswordBox>() {
        let _ = field.SelectAll();
    }
}

#[cfg(test)]
mod tests {
    use super::{Came, Kind, selects};

    const EVERY_WAY: [Came; 4] = [Came::HerKey, Came::Asked, Came::HerPointer, Came::Windows];

    #[test]
    fn a_field_of_one_line_come_to_by_her_key_or_the_ask_is_selected() {
        assert!(selects(Came::HerKey, Kind::OneLine, false));
        assert!(selects(Came::Asked, Kind::OneLine, false));
    }

    #[test]
    fn her_pointers_press_places_her_caret_and_selects_nothing() {
        assert!(!selects(Came::HerPointer, Kind::OneLine, false));
    }

    #[test]
    fn windows_own_moves_leave_her_text_and_her_caret_as_she_left_them() {
        assert!(!selects(Came::Windows, Kind::OneLine, false));
    }

    #[test]
    fn words_on_several_lines_are_never_selected_by_the_keyboards_coming() {
        for came in EVERY_WAY {
            assert!(
                !selects(came, Kind::SeveralLines, false),
                "selected when come to by {came:?}"
            );
        }
    }

    #[test]
    fn what_is_no_field_is_never_selected() {
        for came in EVERY_WAY {
            assert!(
                !selects(came, Kind::Other, false),
                "selected when come to by {came:?}"
            );
        }
    }

    #[test]
    fn an_ask_of_the_field_that_holds_the_keyboard_changes_nothing() {
        assert!(!selects(Came::Asked, Kind::OneLine, true));
    }
}
