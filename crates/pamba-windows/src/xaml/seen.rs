//! What came under the person's hand, and when, so that no key of hers presses a control she
//! cannot have seen, by the rule of [`press::unseen`](crate::press::unseen).
//!
//! The keyboard's coming is heard as Windows moves it, with its state and the kind of input behind
//! it: a key of hers that moved it, or her pointer, is her own move. A move from code is put there
//! by whatever made the drawing it stands in, a step of an input of hers or a turn of news, which
//! the window's host says before each, only where the layer stands behind it: the layer's own ask,
//! until Windows answers it, or a drawing being applied, until it stands, which can take out,
//! collapse or disable what held the keyboard. Every other move from code is hers: a screen reader,
//! or any program working through UI Automation, moves the keyboard on her behalf. Enter, and Space
//! where no field holds the keyboard, are taken from a control that came under the keyboard by
//! what made a drawing less than her double-press time before, at their going down and their
//! release, unless she has typed into it since and her own input made the drawing.
//!
//! A mouse and a pen rest somewhere: where the root last heard one move. Once each drawing is shown,
//! the control that stands at the resting place is read; one that is not the control read there
//! before came there then, put by whatever made the drawing. A press of the mouse at the resting
//! place, on that control, less than her double-press time after it came, lets go the control's
//! capture of the pointer at the press, so that the control never takes the press. A pointer that
//! moved since the control came was aimed at it, and its press is hers.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows_core::Interface as _;

use super::bindings::{
    ButtonBase, CompositionTarget, Control as XamlControl, DependencyObject, FocusInputDeviceKind,
    FocusState, FrameworkElement, GettingFocusEventArgs, Point, PointerDeviceType,
    PointerRoutedEventArgs, Rect, UIElement, VisualTreeHelper,
};
use super::{Control, control_of, root};
use crate::clock;
use crate::press::{At, Came, Put, Since, unseen};

const ENTER: i32 = 13;
const SPACE: i32 = 32;

struct Seen {
    /// What made the newest drawing.
    making: Put,
    /// The layer's asks of the keyboard that Windows has not answered yet.
    asking: u32,
    /// A drawing is being applied: from its making until it stands.
    applying: bool,
    /// When the keyboard came to the control that holds it, and what put it there.
    keyboard: Option<Came>,
    /// A key of hers typed into that control since.
    typed: bool,
    /// Where a mouse or a pen last rested, and the control read there once the last drawing was
    /// shown, with when it came there and what put it; none where the pointer has moved since.
    rest: Option<Point>,
    resting: Option<(Control, Came)>,
    /// The handler of the frame asked for after a drawing, until it comes.
    asked: Option<windows_core::EventRevoker>,
    /// Each control that takes a press, as the last drawing shown placed it: where it stands on the
    /// window, and when a drawing made it or moved it there.
    placed: HashMap<Control, (Rect, At)>,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::new(Seen {
        making: Put::Step,
        asking: 0,
        applying: false,
        keyboard: None,
        typed: false,
        rest: None,
        resting: None,
        asked: None,
        placed: HashMap::new(),
    });
}

/// An ask of the layer's that the keyboard come to a control, outstanding until answered: the
/// reactor carries the ask out on a later turn of the window's queue, and answers it, or gives it
/// up, once Windows has made the move. Dropped unanswered, it is answered then.
pub(crate) struct Asking {
    open: Cell<bool>,
}

impl Asking {
    /// Windows has answered the ask, or it was given up.
    pub(crate) fn answered(&self) {
        if self.open.replace(false) {
            // The answer can be dropped as the thread ends, after its state has gone.
            let _ = SEEN.try_with(|seen| {
                let mut seen = seen.borrow_mut();
                seen.asking = seen.asking.saturating_sub(1);
            });
        }
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.answered();
    }
}

/// The layer is about to ask that the keyboard come to a control: until the ask is answered, a
/// move from code is the drawing's maker's.
pub(crate) fn asking() -> Asking {
    SEEN.with_borrow_mut(|seen| seen.asking = seen.asking.saturating_add(1));
    Asking {
        open: Cell::new(true),
    }
}

/// A drawing is being made: until it stands, a move from code is the drawing's maker's.
pub(crate) fn drawing() {
    SEEN.with_borrow_mut(|seen| seen.applying = true);
}

/// The window's host is about to step what `put` names: the drawings that follow are its.
pub(crate) fn making(put: Put) {
    SEEN.with_borrow_mut(|seen| seen.making = put);
}

/// The window has gone.
pub(crate) fn gone() {
    let asked = SEEN.with_borrow_mut(|seen| {
        seen.making = Put::Step;
        seen.asking = 0;
        seen.applying = false;
        seen.keyboard = None;
        seen.typed = false;
        seen.rest = None;
        seen.resting = None;
        seen.placed.clear();
        seen.asked.take()
    });
    // Dropped outside the borrow: removing the handler calls into XAML.
    drop(asked);
}

/// A drawing stands: at the next frame XAML renders, what stands at the pointer's resting place
/// is read. Where XAML refuses the frame, nothing is read, and the control there is taken as one
/// that stood: the rule errs to taking a press there.
pub(crate) fn drawn() {
    SEEN.with_borrow_mut(|seen| seen.applying = false);
    let asked = CompositionTarget::Rendering(|_, _| {
        read_rest();
        place_presses();
        let asked = SEEN.with_borrow_mut(|seen| seen.asked.take());
        drop(asked);
    })
    .ok();
    let replaced = SEEN.with_borrow_mut(|seen| std::mem::replace(&mut seen.asked, asked));
    drop(replaced);
}

/// What stands at the resting place now: a control other than the one read there before came
/// there now.
fn read_rest() {
    let Some(at) = SEEN.with_borrow(|seen| seen.rest) else {
        return;
    };
    let content = root().and_then(|root| root.Content().ok());
    let Some(content) = content else {
        return;
    };
    let found = VisualTreeHelper::FindAllElementsInHostCoordinatesPoint(at, &content, false)
        .ok()
        .and_then(|found| {
            found.into_iter().find_map(|element| {
                element
                    .cast::<XamlControl>()
                    .ok()
                    .and_then(|control| control_of(control.cast().ok()))
            })
        });
    let now = clock::now();
    SEEN.with_borrow_mut(|seen| {
        let making = seen.making;
        seen.resting = match (found, seen.resting) {
            (Some(control), Some((was, came))) if was == control => Some((control, came)),
            (Some(control), _) => Some((
                control,
                Came {
                    at: now,
                    by: making,
                },
            )),
            (None, _) => None,
        };
    });
}

/// Walks the window's content for every control that takes a press, and keeps where each stands:
/// one that is new, or stands elsewhere than the last drawing placed it, was made or moved now.
fn place_presses() {
    let Some(content) = root().and_then(|root| root.Content().ok()) else {
        return;
    };
    let mut found = Vec::new();
    super::walk(|element| {
        if element.cast::<ButtonBase>().is_ok()
            && let Some(control) = control_of(element.cast().ok())
            && let Some(bounds) = bounds(element, &content)
        {
            found.push((control, bounds));
        }
        None::<()>
    });
    let now = clock::now();
    SEEN.with_borrow_mut(|seen| {
        let placed = found
            .into_iter()
            .map(|(control, bounds)| {
                let since = seen
                    .placed
                    .get(&control)
                    .filter(|(at, _)| same(at, &bounds))
                    .map_or(now, |(_, since)| *since);
                (control, (bounds, since))
            })
            .collect();
        seen.placed = placed;
    });
}

/// Where `element` stands on the window's content.
fn bounds(element: &DependencyObject, content: &UIElement) -> Option<Rect> {
    let sized = element.cast::<FrameworkElement>().ok()?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a size on the screen is far inside an `f32`'s range"
    )]
    let own = Rect {
        X: 0.0,
        Y: 0.0,
        Width: sized.ActualWidth().ok()? as f32,
        Height: sized.ActualHeight().ok()? as f32,
    };
    element
        .cast::<UIElement>()
        .ok()?
        .TransformToVisual(content)
        .and_then(|transform| transform.TransformBounds(own))
        .ok()
}

/// Whether two places are one, to the pixel: a layout pass may move a control by less.
fn same(one: &Rect, other: &Rect) -> bool {
    (one.X - other.X).abs() < 1.0
        && (one.Y - other.Y).abs() < 1.0
        && (one.Width - other.Width).abs() < 1.0
        && (one.Height - other.Height).abs() < 1.0
}

/// When a drawing made `control`, or moved it where it stands, where the last drawing shown placed
/// it; none where no walk has found it.
pub(crate) fn placed(control: Control) -> Option<At> {
    SEEN.with_borrow(|seen| seen.placed.get(&control).map(|(_, at)| *at))
}

/// A pointer moved: where a mouse or a pen moved, it rests there now, and what stands there is
/// read at the next drawing shown.
pub(super) fn moved(args: &PointerRoutedEventArgs) {
    let point = args.GetCurrentPoint(None::<&UIElement>).ok();
    let resting = point.as_ref().is_some_and(|point| {
        point
            .PointerDeviceType()
            .is_ok_and(|kind| kind == PointerDeviceType::Mouse || kind == PointerDeviceType::Pen)
    });
    let at = point.and_then(|point| point.Position().ok());
    SEEN.with_borrow_mut(|seen| {
        if resting && seen.rest != at {
            seen.rest = at;
            seen.resting = None;
        }
    });
}

/// A pointer went down at `made` on `element`: where it is a mouse resting where the control it
/// fell on came under it, by no input of hers, less than her double-press time before, the
/// control's capture is let go, so that the control takes nothing of the press. Says whether it
/// was.
pub(super) fn pressed(args: &PointerRoutedEventArgs, made: At) -> bool {
    let mouse = args
        .GetCurrentPoint(None::<&UIElement>)
        .and_then(|point| point.PointerDeviceType())
        .is_ok_and(|kind| kind == PointerDeviceType::Mouse);
    if !mouse {
        return false;
    }
    let source = args.OriginalSource().ok();
    let Some(control) = control_of(source.clone()) else {
        return false;
    };
    let taken = SEEN.with_borrow(|seen| {
        seen.resting.is_some_and(|(rested, came)| {
            rested == control
                && unseen(
                    came,
                    made,
                    0,
                    clock::double_press(),
                    Since::Pointer { rested: true },
                )
        })
    });
    if taken && let Some(element) = control_element(source) {
        // Where XAML refuses, the control takes the press, as it would have.
        let _ = element.ReleasePointerCaptures();
    }
    taken
}

/// The control `element` stands in, itself included, as an element.
fn control_element(element: Option<windows_core::IInspectable>) -> Option<UIElement> {
    let mut at = element?.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if element.cast::<XamlControl>().is_ok() {
            return element.cast::<UIElement>().ok();
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// The keyboard is getting a control.
pub(super) fn getting(getting: &GettingFocusEventArgs) {
    let Ok(state) = getting.FocusState() else {
        return;
    };
    let device = getting.InputDevice().unwrap_or(FocusInputDeviceKind::None);
    let at = clock::now();
    SEEN.with_borrow_mut(|seen| {
        let Some(by) = put(state, device, behind(seen)) else {
            return;
        };
        seen.keyboard = Some(Came { at, by });
        seen.typed = false;
    });
}

/// What made the drawing, where the layer stands behind a move of the keyboard made now.
fn behind(seen: &Seen) -> Option<Put> {
    (seen.asking > 0 || seen.applying).then_some(seen.making)
}

/// What put the keyboard where a move of `state`, from `device`, brought it, given what made the
/// drawing where the layer stands behind the move: none where the move leaves the keyboard nowhere.
fn put(state: FocusState, device: FocusInputDeviceKind, behind: Option<Put>) -> Option<Put> {
    if state == FocusState::Unfocused {
        return None;
    }
    let her_hand = state == FocusState::Pointer
        || (state == FocusState::Keyboard && device == FocusInputDeviceKind::Keyboard);
    Some(if her_hand {
        Put::Her
    } else {
        behind.unwrap_or(Put::Her)
    })
}

/// A field holding the keyboard took a character of hers.
pub(super) fn typed() {
    SEEN.with_borrow_mut(|seen| seen.typed = true);
}

/// A key going down, `code`, made at `made`, with a field holding the keyboard or not: whether it is
/// taken from what holds the keyboard as a press on what she cannot have seen.
pub(super) fn key(code: i32, in_field: bool, made: crate::press::At) -> bool {
    if code != ENTER && (code != SPACE || in_field) {
        return false;
    }
    SEEN.with_borrow(|seen| {
        seen.keyboard.is_some_and(|came| {
            unseen(
                came,
                made,
                clock::KEY_GRAIN,
                clock::double_press(),
                Since::Keys { typed: seen.typed },
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{
        FocusInputDeviceKind, FocusState, Put, SEEN, asking, behind, drawing, making, put,
    };

    fn now() -> Option<Put> {
        SEEN.with_borrow(behind)
    }

    #[test]
    fn a_move_by_her_pointer_or_a_key_of_hers_is_hers_whatever_the_layer_stands_behind() {
        for behind in [None, Some(Put::Step), Some(Put::News)] {
            let pointer = put(FocusState::Pointer, FocusInputDeviceKind::Mouse, behind);
            assert_eq!(pointer, Some(Put::Her));
            let key = put(FocusState::Keyboard, FocusInputDeviceKind::Keyboard, behind);
            assert_eq!(key, Some(Put::Her));
        }
    }

    #[test]
    fn a_move_from_code_the_layer_stands_behind_is_the_drawings_maker() {
        for maker in [Put::Step, Put::News] {
            let asked = put(
                FocusState::Programmatic,
                FocusInputDeviceKind::None,
                Some(maker),
            );
            assert_eq!(asked, Some(maker));
            let keyless = put(
                FocusState::Keyboard,
                FocusInputDeviceKind::None,
                Some(maker),
            );
            assert_eq!(keyless, Some(maker));
        }
    }

    #[test]
    fn a_move_from_code_the_layer_does_not_stand_behind_is_hers() {
        let reader = put(FocusState::Programmatic, FocusInputDeviceKind::None, None);
        assert_eq!(reader, Some(Put::Her));
        let keyless = put(FocusState::Keyboard, FocusInputDeviceKind::None, None);
        assert_eq!(keyless, Some(Put::Her));
    }

    #[test]
    fn a_move_that_leaves_the_keyboard_nowhere_puts_nothing() {
        let gone = put(
            FocusState::Unfocused,
            FocusInputDeviceKind::None,
            Some(Put::Step),
        );
        assert_eq!(gone, None);
    }

    #[test]
    fn the_layer_stands_behind_moves_while_an_ask_of_its_own_waits_for_its_answer() {
        making(Put::News);
        assert_eq!(now(), None);
        let first = asking();
        let second = asking();
        assert_eq!(now(), Some(Put::News));
        first.answered();
        drop(first);
        assert_eq!(now(), Some(Put::News));
        second.answered();
        assert_eq!(now(), None);
    }

    #[test]
    fn an_ask_dropped_unanswered_stands_behind_nothing_more() {
        let dropped = asking();
        assert_eq!(now(), Some(Put::Step));
        drop(dropped);
        assert_eq!(now(), None);
    }

    #[test]
    fn the_layer_stands_behind_moves_while_a_drawing_is_applied() {
        making(Put::Step);
        assert_eq!(now(), None);
        drawing();
        assert_eq!(now(), Some(Put::Step));
    }
}
