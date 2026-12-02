//! What came under the person's hand, and when, so that no key of hers presses a control she
//! cannot have seen, by the rule of [`press::unseen`](crate::press::unseen).
//!
//! The keyboard's coming is heard as Windows moves it, with its state and the kind of input behind
//! it: a key of hers that moved it, or her pointer, is her own move. A move from code, the layer's
//! own ask or Windows' own, was put there by whatever made the drawing it stands in: a step of an
//! input of hers or a turn of news, which the window's host says before each. Enter, and Space where
//! no field holds the keyboard, are taken from a control that came under the keyboard that way less
//! than her double-press time before, at their going down and their release, unless she has typed
//! into it since and her own input made the drawing.
//!
//! A mouse and a pen rest somewhere: where the root last heard one move. Once each drawing is shown,
//! the control that stands at the resting place is read; one that is not the control read there
//! before came there then, put by whatever made the drawing. A press of the mouse at the resting
//! place, on that control, less than her double-press time after it came, lets go the control's
//! capture of the pointer at the press, so that the control never takes the press. A pointer that
//! moved since the control came was aimed at it, and its press is hers.

use std::cell::RefCell;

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
    placed: Vec<(Control, Rect, At)>,
}

thread_local! {
    static SEEN: RefCell<Seen> = const {
        RefCell::new(Seen {
            making: Put::Step,
            keyboard: None,
            typed: false,
            rest: None,
            resting: None,
            asked: None,
            placed: Vec::new(),
        })
    };
}

/// The window's host is about to step what `put` names: the drawings that follow are its.
pub(crate) fn making(put: Put) {
    SEEN.with_borrow_mut(|seen| seen.making = put);
}

/// The window has gone.
pub(crate) fn gone() {
    let asked = SEEN.with_borrow_mut(|seen| {
        seen.making = Put::Step;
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
                let stood = seen
                    .placed
                    .iter()
                    .find(|(was, at, _)| *was == control && same(at, &bounds));
                (control, bounds, stood.map_or(now, |(_, _, since)| *since))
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
    SEEN.with_borrow(|seen| {
        seen.placed
            .iter()
            .find(|(placed, _, _)| *placed == control)
            .map(|(_, _, at)| *at)
    })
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
    if state == FocusState::Unfocused {
        return;
    }
    let by_key = getting
        .InputDevice()
        .is_ok_and(|device| device == FocusInputDeviceKind::Keyboard);
    let hers = state == FocusState::Pointer || (state == FocusState::Keyboard && by_key);
    let at = clock::now();
    SEEN.with_borrow_mut(|seen| {
        let by = if hers { Put::Her } else { seen.making };
        seen.keyboard = Some(Came { at, by });
        seen.typed = false;
    });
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
