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
//!
//! A scroller brings what the keyboard comes to into view by the element's own edge, and the mark
//! drawn outside that edge would stand cut at the scroller's. So the stop the keyboard is getting,
//! where it is one this module marks, widens its own request by the mark's outset. One stop widens
//! at a time, held weakly, so that nothing of the reactor's is kept alive by it. A place the
//! program brings into view is brought by its own rule, and is not widened.

use std::cell::{Cell, RefCell};

use windows_core::{EventRevoker, IInspectable, Interface, Weak};

use crate::windows::named::Caret;

use super::bindings::{
    AutoSuggestBox, BringIntoViewRequestedEventArgs, ComboBox, Control as XamlControl,
    DependencyObject, FocusInputDeviceKind, FocusState, FrameworkElement, GettingFocusEventArgs,
    PasswordBox, Rect, TextBox, Thickness, UIElement, VisualTreeHelper,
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
    /// The stop that widens its requests to be brought into view, with its handler's registration.
    static WIDENING: RefCell<Widening<Widens>> = const { RefCell::new(Widening { stop: None }) };
    /// Whether the layer is bringing a place into view for the program.
    static BRINGING: Cell<bool> = const { Cell::new(false) };
}

/// Runs `bring`, the layer's bringing of a place into view for the program, which no stop widens.
pub(super) fn bringing<R>(bring: impl FnOnce() -> R) -> R {
    let before = BRINGING.replace(true);
    let brought = bring();
    BRINGING.set(before);
    brought
}

/// Whether a request passing a stop that widens is widened: the stop's own, `own`, unless the
/// layer is bringing a place into view for the program, `for_program`.
fn widens(own: bool, for_program: bool) -> bool {
    own && !for_program
}

/// Which stop widens its requests to be brought into view: the last one the keyboard got that
/// `mark` marks, and never two at once.
#[derive(Debug)]
struct Widening<S> {
    stop: Option<S>,
}

impl<S> Widening<S> {
    /// The keyboard is getting another element, which `mark` marks or not: the stop that widened
    /// is handed back to be let go, and whether the element got is to widen is said.
    fn getting(&mut self, marked: bool) -> (Option<S>, bool) {
        (self.stop.take(), marked)
    }

    /// `stop` widens from now on.
    fn widens(&mut self, stop: S) {
        self.stop = Some(stop);
    }
}

/// A stop whose handler widens what it asks, held weakly, with the handler's registration.
struct Widens {
    stop: Weak<UIElement>,
    token: i64,
}

impl Widens {
    /// The handler is removed, where the stop still stands.
    fn let_go(self) {
        if let Some(stop) = self.stop.upgrade() {
            let remove = Interface::vtable(&stop).RemoveBringIntoViewRequested;
            drop(EventRevoker::new(stop, self.token, remove));
        }
    }
}

/// What a request to bring `target` into view by `rect` becomes on its way through `sender`, a
/// stop that widens: the stop's own request takes in its mark, `outset` beyond each edge; a
/// request of anything inside the stop is left as it was asked.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a mark's outset is a few view pixels, far inside an `f32`'s range"
)]
fn widened(rect: Rect, own: bool, outset: Thickness) -> Option<Rect> {
    own.then_some(Rect {
        X: rect.X - outset.Left as f32,
        Y: rect.Y - outset.Top as f32,
        Width: rect.Width + (outset.Left + outset.Right) as f32,
        Height: rect.Height + (outset.Top + outset.Bottom) as f32,
    })
}

/// How far the keyboard's mark on `element` stands outside its edge on each side: the layer's own
/// mark on what is no control, else as far as the control's style draws its mark outside.
fn outset(element: &IInspectable) -> Thickness {
    if marks(element) {
        return Thickness {
            Left: super::MARK_OUTSET,
            Top: super::MARK_OUTSET,
            Right: super::MARK_OUTSET,
            Bottom: super::MARK_OUTSET,
        };
    }
    let margin = element
        .cast::<FrameworkElement>()
        .and_then(|element| element.FocusVisualMargin())
        .unwrap_or_default();
    Thickness {
        Left: (-margin.Left).max(0.0),
        Top: (-margin.Top).max(0.0),
        Right: (-margin.Right).max(0.0),
        Bottom: (-margin.Bottom).max(0.0),
    }
}

/// The keyboard is getting `element`, final after every handler that might send it elsewhere: the
/// stop it leaves stops widening, and an element `mark` marks starts.
fn widen(element: Option<&IInspectable>) {
    let stop = element.and_then(|element| element.cast::<UIElement>().ok());
    let outset = element.map_or_else(Thickness::default, outset);
    let marked = stop.is_some() && outset != Thickness::default();
    let (left, widens) = WIDENING.with_borrow_mut(|widening| widening.getting(marked));
    // Let go outside the borrow: removing the handler calls into XAML.
    if let Some(left) = left {
        left.let_go();
    }
    let Some(stop) = stop.filter(|_| widens) else {
        return;
    };
    // A stop that cannot be held weakly is not widened: its handler could not be let go.
    let Ok(weak) = stop.downgrade() else {
        return;
    };
    let registered = stop.BringIntoViewRequested(move |sender, args| {
        if let (Some(sender), Some(args)) = (sender.as_ref(), args.as_ref()) {
            brought(sender, args, outset);
        }
    });
    if let Ok(registered) = registered {
        let token = registered.into_token();
        WIDENING.with_borrow_mut(|widening| widening.widens(Widens { stop: weak, token }));
    }
}

/// A request to be brought into view passes the stop that widens. Where Windows refuses a read or
/// the change, the request goes on as it was asked.
fn brought(sender: &UIElement, args: &BringIntoViewRequestedEventArgs, outset: Thickness) {
    let own = args.TargetElement().is_ok_and(|target| &target == sender);
    let widens = widens(own, BRINGING.get());
    if let Some(rect) = args
        .TargetRect()
        .ok()
        .and_then(|rect| widened(rect, widens, outset))
    {
        let _ = args.SetTargetRect(rect);
    }
}

/// The window has gone: the stop that widened is let go.
pub(super) fn gone() {
    let left = WIDENING.with_borrow_mut(|widening| widening.stop.take());
    if let Some(left) = left {
        left.let_go();
    }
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
    widen(
        getting
            .NewFocusedElement()
            .ok()
            .and_then(|element| element.cast::<IInspectable>().ok())
            .as_ref(),
    );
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
/// the same as any arrival, and the caret stands where the ask said, else a field of one line is
/// selected.
pub(super) fn asked(element: &IInspectable, held_already: bool, caret: Option<Caret>) {
    mark(element);
    if let (false, Some(caret), Ok(field)) = (held_already, caret, element.cast::<TextBox>()) {
        let text = field
            .Text()
            .ok()
            .map_or_default(|text| text.to_string_lossy());
        let (start, length) = span(&text, caret);
        // Where Windows refuses, the caret stands where Windows put it.
        let _ = field.Select(start, length);
        return;
    }
    if selects(Came::Asked, kind(element), held_already) {
        select(element);
    }
}

/// Where `caret` stands in `text`, as Windows counts it: the first UTF-16 unit selected and how
/// many are.
fn span(text: &str, caret: Caret) -> (i32, i32) {
    let units =
        |characters: usize| -> usize { text.chars().take(characters).map(char::len_utf16).sum() };
    let (from, to) = match caret {
        Caret::Start => (0, 0),
        Caret::End => {
            let end = units(usize::MAX);
            (end, end)
        }
        Caret::Selected { from, to } => (units(from.min(to)), units(from.max(to))),
    };
    let start = i32::try_from(from).unwrap_or(i32::MAX);
    let length = i32::try_from(to - from).unwrap_or(i32::MAX);
    (start, length)
}

/// How thick a stop may be, in effective pixels, and still be a line: too thin to hold Windows'
/// own mark, which is drawn three pixels outside an element's edge and three thick, and so
/// makes of a stop three pixels high a bar of nine across its whole place.
const LINE: f64 = 6.0;

thread_local! {
    /// The line that is filled as the keyboard's mark, while the keyboard stands on it.
    static FILLED: RefCell<Option<Weak<crate::windows::composed::bindings::Border>>> =
        const { RefCell::new(None) };
}

/// Takes its fill from the line that was the keyboard's mark, where one is.
fn unfill() {
    use crate::windows::composed::bindings as b;
    if let Some(line) = FILLED.take().and_then(|line| line.upgrade()) {
        // Where Windows refuses, the line stays filled until it goes.
        let _ = line.SetBackground(None::<&b::Brush>);
    }
}

/// Fills `element` with the theme's accent as the keyboard's mark, where it is a border no
/// thicker than a line one way: whether it was.
fn fill(element: &IInspectable) -> bool {
    use crate::windows::composed::bindings as b;
    let Ok(sized) = element.cast::<FrameworkElement>() else {
        return false;
    };
    let thin = |length: windows_core::Result<f64>| {
        length.is_ok_and(|length| length > 0.0 && length <= LINE)
    };
    if !(thin(sized.ActualWidth()) || thin(sized.ActualHeight())) {
        return false;
    }
    let Ok(line) = element.cast::<b::Border>() else {
        return false;
    };
    let hue = crate::windows::composed::colour::theme(
        crate::view::ThemeColor::Accent,
        crate::windows::lower::appearance(),
    );
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "held between nought and one before it is made a byte"
    )]
    let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let filled = b::SolidColorBrush::new().and_then(|brush| {
        brush.SetColor(b::Color {
            A: 255,
            R: byte(hue[0]),
            G: byte(hue[1]),
            B: byte(hue[2]),
        })?;
        line.SetBackground(&brush)
    });
    if filled.is_err() {
        return false;
    }
    FILLED.set(line.downgrade().ok());
    true
}

/// Windows marks an element that takes the keyboard and is no control of its own as it marks a
/// button, outside the element's edge. A control's own style decides its mark, and is left alone.
///
/// **A line is its own mark.** A stop no thicker than six effective pixels one way, as the
/// rest a program keeps at the head of a place for the keyboard to stand on when nothing is in
/// hand, is too thin to carry Windows' mark. It is filled with the theme's accent for as long
/// as the keyboard stands on it, which under a contrast theme is that theme's own colour for
/// what is chosen, and is not filled otherwise: she sees which place the keyboard is in as one
/// thin line and nothing heavier.
fn mark(element: &IInspectable) {
    unfill();
    if !marks(element) {
        return;
    }
    if fill(element) {
        if let Ok(element) = element.cast::<UIElement>() {
            let _ = element.SetUseSystemFocusVisuals(false);
        }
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

/// Whether `mark` marks `element`: what is no control of Windows' own.
fn marks(element: &IInspectable) -> bool {
    element.cast::<XamlControl>().is_err()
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
    use super::{Came, Kind, Rect, Thickness, Widening, selects, span, widened, widens};
    use crate::windows::named::Caret;

    #[test]
    fn the_caret_stands_where_the_ask_said_counted_as_windows_counts() {
        // The face takes two of Windows' units, so a place after it is one further on.
        let text = "Habari \u{1F600} yes";
        assert_eq!(span(text, Caret::Start), (0, 0));
        assert_eq!(span(text, Caret::End), (13, 0));
        assert_eq!(span(text, Caret::Selected { from: 7, to: 8 }), (7, 2));
        assert_eq!(span(text, Caret::Selected { from: 9, to: 7 }), (7, 3));
        assert_eq!(span(text, Caret::Selected { from: 9, to: 400 }), (10, 3));
    }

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

    const STOP: Rect = Rect {
        X: 10.0,
        Y: 400.0,
        Width: 160.0,
        Height: 48.0,
    };

    /// A check box's mark, as its style draws it outside its edge.
    const CHECK_BOX: Thickness = Thickness {
        Left: 7.0,
        Top: 3.0,
        Right: 7.0,
        Bottom: 3.0,
    };

    #[test]
    fn a_stops_own_request_takes_in_its_mark_on_every_side_as_far_as_it_stands_out() {
        let widened = widened(STOP, true, CHECK_BOX).expect("the stop's own request is widened");
        assert_eq!(
            (widened.X, widened.Y, widened.Width, widened.Height),
            (3.0, 397.0, 174.0, 54.0)
        );
    }

    #[test]
    fn a_request_of_something_inside_the_stop_is_left_as_asked() {
        assert!(widened(STOP, false, CHECK_BOX).is_none());
    }

    #[test]
    fn the_stop_the_keyboard_leaves_is_let_go_before_another_widens() {
        let mut widening = Widening { stop: None };
        assert_eq!(widening.getting(true).0, None);
        widening.widens("first");
        assert_eq!(widening.getting(true).0, Some("first"));
        widening.widens("second");
        assert_eq!(widening.getting(false).0, Some("second"));
        assert_eq!(widening.getting(false).0, None);
    }

    #[test]
    fn only_an_element_the_layer_marks_widens() {
        let mut widening = Widening::<&str> { stop: None };
        assert!(widening.getting(true).1);
        assert!(!widening.getting(false).1);
    }

    #[test]
    fn a_place_the_layer_brings_for_the_program_is_not_widened_by_the_stop() {
        assert!(widens(true, false));
        assert!(!widens(true, true));
        assert!(!widens(false, false));
    }
}
