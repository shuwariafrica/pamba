//! What the person types ahead of the keyboard, heard at the window's root, and given at the place
//! a press's step asked the keyboard to, by the rule of [`ahead`](crate::ahead).
//!
//! Each key going down is heard in its preview, before any control acts on it, and the character
//! it types is heard after the control that holds the keyboard has had it. A field takes a
//! character inside its own handling of it, where the change of its text begins, so a character
//! heard with no change begun since its key went down was taken by no field. A key that types no
//! character edits. A key that presses, Enter or a Space where no field holds the keyboard, types
//! nothing: the character Windows raises for it is not kept, or it would stand in the window of the
//! very press it makes.
//!
//! While a press's window is open, no key of hers presses what holds the keyboard: her Enter, and
//! a Space struck where no field holds the keyboard, are taken from it at their going down and at
//! their release, and the window keeps them. Windows raises a button's click from a key at the
//! key's release, and a field's own key at its going down, so both edges are taken.

use std::cell::RefCell;

use pamba::Asked;
use windows_core::HSTRING;

use super::bindings::{
    CharacterReceivedRoutedEventArgs, FocusInputDeviceKind, FocusManager, FocusState,
    GettingFocusEventArgs, KeyRoutedEventArgs, TextBox,
};
use super::fields::{self, Control as Field};
use super::{Control, control_of, root};
use crate::ahead::{Arrival, Ended, Giving, Heard, Struck, Window};
use crate::clock;
use crate::named;
use crate::press::At;

/// How a press's ask ended for what she typed ahead of it, for the window's host: the ask, what
/// comes of her keys, and the control the keyboard came to, where it came.
pub(crate) struct Outcome {
    pub(crate) asked: Asked,
    pub(crate) ended: Ended,
    pub(crate) control: Option<Control>,
}

/// What the window's host is handed.
pub(crate) enum Typed {
    /// A press's ask has ended with her Enter to hand on, or keys of hers to tell of.
    Ended(Outcome),
    /// A character reached a field holding the keyboard, outside any press's window, and the field
    /// did not take it, as while a pointer's button is down in the field.
    Untaken,
}

/// Wakes the window's host to take what waits.
type Wake = Box<dyn Fn()>;

/// Windows' numbers of the keys that are nothing by themselves: Shift, Control, Alt and the Windows
/// key on either side, and the lock keys.
const NOTHING: [i32; 14] = [
    16, 17, 18, 20, 91, 92, 144, 145, 160, 161, 162, 163, 164, 165,
];
pub(super) const ENTER: i32 = 13;
const SPACE: i32 = 32;
/// Tab moves the keyboard: her move is heard as it moves, and the key itself is nothing here.
const TAB: i32 = 9;

#[derive(Default)]
struct Typing {
    window: Option<Window>,
    /// The ask the window's press's step made, once the step has run.
    ask: Option<Asked>,
    heard: Heard,
    /// A key gone down whose character has not been heard, with when it was made.
    key: Option<At>,
    /// A field's text began to change since that key went down.
    changed: bool,
    /// The keys whose going down was taken, whose release is taken too.
    swallowed: Vec<i32>,
    /// When she made an Enter that took, whose press is yet to be judged: that press's window opens
    /// from it.
    enter: Option<At>,
    /// What she strikes is kept for that press's window, and no field takes it: until the press
    /// is judged, or she moves on herself.
    holding: bool,
    /// When she last moved on by her own hand.
    moved: Option<At>,
    /// When the keyboard was last got, and when the layer last carried an ask out.
    got: Option<At>,
    carried: Option<At>,
    /// What waits for the host, in order.
    waiting: Vec<Typed>,
    wake: Option<Wake>,
}

thread_local! {
    static TYPING: RefCell<Typing> = RefCell::new(Typing::default());
}

/// The window stands on this thread: how an ask ended, and a character a field did not take, wait
/// for the window's host, which `wake` wakes to [`take`] them.
pub(crate) fn stands(wake: impl Fn() + 'static) {
    TYPING.with_borrow_mut(|typing| {
        *typing = Typing {
            wake: Some(Box::new(wake)),
            ..Typing::default()
        };
    });
}

/// What waits for the window's host, in order.
pub(crate) fn take() -> Vec<Typed> {
    TYPING.with_borrow_mut(|typing| std::mem::take(&mut typing.waiting))
}

/// The window has gone, and what it kept with it.
pub(crate) fn gone() {
    let typing = TYPING.with_borrow_mut(std::mem::take);
    drop(typing);
}

fn hand(typed: Typed) {
    let wake = TYPING.with_borrow_mut(|typing| {
        typing.waiting.push(typed);
        typing.wake.take()
    });
    // Called outside the borrow, and put back after.
    if let Some(wake) = &wake {
        wake();
    }
    TYPING.with_borrow_mut(|typing| {
        if typing.wake.is_none() {
            typing.wake = wake;
        }
    });
}

/// A press her hand made at `made` is about to be stepped: its window opens, with the keys heard
/// since the last window that were made after it. A window still open is for an ask she has moved
/// on from, and ends.
pub(crate) fn pressed(made: At) {
    let ended = TYPING.with_borrow_mut(|typing| {
        let before = typing.window.take().zip(typing.ask.take());
        let heard = typing.heard.take();
        // The press of an Enter that took opens its window from the Enter itself.
        typing.holding = false;
        let from = typing.enter.take().map_or(made, |enter| enter.min(made));
        typing.window = Some(Window::opened(from, heard));
        before
    });
    if let Some((window, asked)) = ended {
        end(asked, window.given_up(), None);
    }
}

/// The press's step has run, and made `asked`, or made no ask: a window whose step asks nowhere
/// closes and tells nothing, as what she typed was typed at nothing.
///
/// Where she moved on by her own hand after the press was made and before its step ran, the ask
/// is given up at once and her keys are told.
pub(crate) fn stepped(asked: Option<Asked>) {
    let ended = TYPING.with_borrow_mut(|typing| {
        let window = typing.window.take()?;
        let asked = asked?;
        // Her press's own pointer going down was made at the press's instant, and is no move on.
        if typing.moved.is_some_and(|moved| moved > window.made()) {
            return Some((asked, window));
        }
        typing.ask = Some(asked);
        typing.window = Some(window);
        None
    });
    if let Some((asked, window)) = ended {
        let _ = named::by_hand();
        end(asked, window.given_up(), None);
    }
}

/// The ask `asked` has been given up, by her move or because it can no longer be carried out.
pub(crate) fn given_up(asked: Option<&Asked>) {
    let ended = TYPING.with_borrow_mut(|typing| {
        let open = typing
            .ask
            .as_ref()
            .is_some_and(|ask| asked.is_some_and(|asked| asked.is(ask)));
        if open {
            typing.key = None;
            typing.ask.take().zip(typing.window.take())
        } else {
            None
        }
    });
    if let Some((asked, window)) = ended {
        end(asked, window.given_up(), None);
    }
}

/// The keyboard has come where `asked` sent it, `element` holding it: what she typed is given
/// there, in this answer, before the window's thread comes to her next key.
pub(crate) fn arrived(asked: &Asked) {
    let element = root().and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok());
    // The field's text is selected before anything she typed ahead is given, so that it replaces
    // what the field held, as her typing would.
    let held_already = TYPING.with_borrow(|typing| {
        typing
            .got
            .is_none_or(|got| typing.carried.is_some_and(|carried| got < carried))
    });
    if let Some(element) = &element {
        super::arrival::asked(element, held_already, crate::named::caret_for(asked));
    }
    let window = TYPING.with_borrow_mut(|typing| {
        let open = typing.ask.as_ref().is_some_and(|ask| asked.is(ask));
        if !open {
            return None;
        }
        // A key whose character was never heard typed none: it edits.
        if let Some(made) = typing.key.take()
            && let Some(window) = typing.window.as_mut()
        {
            window.struck(made, Struck::Edits);
        }
        typing.ask.take();
        typing.window.take()
    });
    let Some(window) = window else {
        return;
    };
    let control = control_of(element.clone());
    let field = element.as_ref().and_then(fields::field_of);
    // A secret's box is given nothing: her later typing would land before what was given.
    let into = match &field {
        Some(Field::Text(field) | Field::Suggest { inner: field, .. }) => Some(field.clone()),
        Some(Field::Password(_)) | None => None,
    };
    let ended = match window.arrived(into.is_some()) {
        Arrival::Ended(ended) => ended,
        Arrival::Give(giving) => {
            let read_back = into.is_some_and(|field| give(&field, giving.text()));
            given(giving, read_back)
        }
    };
    end(asked.clone(), ended, control);
}

/// What she typed ahead was set in the field holding the keyboard, standing there as `read_back`
/// says. Where it stands it is her typing into that field, and an Enter she strikes after it
/// presses what she has seen.
pub(super) fn given(giving: Giving, read_back: bool) -> Ended {
    if read_back {
        super::seen::typed();
    }
    giving.given(read_back)
}

/// Sets `text` at the field's selection, as typing would, puts the caret after it, and says
/// whether the field then holds it there.
fn give(field: &TextBox, text: &str) -> bool {
    let Ok(start) = field.SelectionStart() else {
        return false;
    };
    let given: Vec<u16> = text.encode_utf16().collect();
    let Ok(length) = i32::try_from(given.len()) else {
        return false;
    };
    if field.SetSelectedText(&HSTRING::from(text)).is_err() {
        return false;
    }
    let holds = field.Text().is_ok_and(|now| {
        usize::try_from(start)
            .ok()
            .and_then(|start| now.get(start..start.checked_add(given.len())?))
            .is_some_and(|stands| stands == given.as_slice())
    });
    // Where the caret cannot be put after it, what was given still stands.
    let _ = field.Select(start.saturating_add(length), 0);
    holds
}

fn end(asked: Asked, ended: Ended, control: Option<Control>) {
    if ended.taking.is_some() || ended.lost.is_some() {
        hand(Typed::Ended(Outcome {
            asked,
            ended,
            control,
        }));
    }
}

/// Her Enter made at `made` took, and its press waits to be judged: `after`, what she struck after
/// it, and whatever she strikes until the press is judged, are typed ahead of that press.
pub(crate) fn carry(made: At, after: Vec<(At, Struck)>) {
    TYPING.with_borrow_mut(|typing| {
        typing.enter = Some(made);
        typing.holding = true;
        typing.heard.carried(after);
    });
}

/// Her Enter's press was judged the same gesture as her last press, and dropped: what she struck
/// after it is that last press's, given at its place where its ask is open, and typed into what
/// holds the keyboard where it is not.
pub(crate) fn same_gesture() {
    let closed = TYPING.with_borrow_mut(|typing| {
        let enter = typing.enter.take()?;
        typing.holding = false;
        let mut after = typing.heard.take();
        after.retain(|(at, _)| *at >= enter);
        match typing.window.as_mut() {
            Some(window) if typing.ask.is_some() => {
                for (at, struck) in after {
                    window.struck(at, struck);
                }
                None
            }
            _ => Some(after),
        }
    });
    let Some(after) = closed else {
        return;
    };
    let text: String = after
        .into_iter()
        .filter_map(|(_, struck)| match struck {
            Struck::Typed(character) => Some(character),
            Struck::TakenElsewhere | Struck::Takes | Struck::Edits => None,
        })
        .collect();
    let element = root().and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok());
    if !text.is_empty()
        && let Some(Field::Text(field) | Field::Suggest { inner: field, .. }) =
            element.as_ref().and_then(fields::field_of)
    {
        let _ = give(&field, &text);
    }
}

/// Whether a field's change now begun is a key of hers struck while an Enter's press waits, which
/// no field takes.
pub(super) fn holds_her_key() -> bool {
    TYPING.with_borrow(|typing| typing.holding && typing.key.is_some())
}

/// Her own move, made at `at`: the keyboard moved by a key of hers, or her pointer went down. The
/// ask she moved on from is given up, and so is the one a press made before it has yet to make:
/// keys held for an Enter's press are held no longer, and that press's window, given up for her
/// move, tells them.
pub(crate) fn moved(at: At) {
    let _ = named::by_hand();
    let ended = TYPING.with_borrow_mut(|typing| {
        typing.key = None;
        typing.holding = false;
        typing.moved = typing.moved.max(Some(at));
        typing.ask.take().zip(typing.window.take())
    });
    if let Some((asked, window)) = ended {
        end(asked, window.given_up(), None);
    }
}

/// The keyboard is getting a control: where a key of hers moved it, that is her own move.
pub(super) fn getting(getting: &GettingFocusEventArgs) {
    let (Ok(state), Ok(device)) = (getting.FocusState(), getting.InputDevice()) else {
        return;
    };
    if by_her_key(state, device, super::seen::applying()) {
        moved(clock::key_made());
    }
}

/// Whether the keyboard came by a key of hers. While a drawing is being applied it did not: where
/// the drawing takes out what holds the keyboard, Windows moves it on with the state that control
/// held, as her key would (`Control.cpp` 418-433 at `microsoft-ui-xaml` 7cc6dcc), and that move
/// is the drawing's.
fn by_her_key(state: FocusState, device: FocusInputDeviceKind, applying: bool) -> bool {
    state != FocusState::Programmatic
        && state != FocusState::Unfocused
        && device == FocusInputDeviceKind::Keyboard
        && !applying
}

/// The keyboard is getting an element.
pub(super) fn got() {
    let now = clock::now();
    TYPING.with_borrow_mut(|typing| typing.got = Some(now));
}

/// The layer is carrying an ask out.
pub(crate) fn carried() {
    let now = clock::now();
    TYPING.with_borrow_mut(|typing| typing.carried = Some(now));
}

/// A field's text has begun to change.
pub(super) fn changed() {
    TYPING.with_borrow_mut(|typing| typing.changed = true);
}

/// A key's going down, in its preview at the root: whether it is taken from what holds the
/// keyboard.
pub(super) fn down(args: &KeyRoutedEventArgs) -> bool {
    let Ok(code) = args.Key().map(|key| key.0) else {
        return false;
    };
    if NOTHING.contains(&code) || code == TAB {
        return false;
    }
    let made = clock::key_made();
    let in_field = super::source(args)
        .as_ref()
        .and_then(fields::field_of)
        .is_some();
    TYPING.with_borrow_mut(|typing| {
        typing.down(code, in_field, made, || {
            super::seen::key(code, in_field, made)
        })
    })
}

/// Whether the key `code` presses what holds the keyboard: Enter, and Space where no field holds
/// it.
pub(super) fn presses(code: i32, in_field: bool) -> bool {
    code == ENTER || (code == SPACE && !in_field)
}

/// A held key's repeat, in its preview at the root: taken where its first going down was.
pub(super) fn held(args: &KeyRoutedEventArgs) -> bool {
    let Ok(code) = args.Key().map(|key| key.0) else {
        return false;
    };
    TYPING.with_borrow(|typing| typing.swallowed.contains(&code))
}

/// A key's release, in its preview at the root: taken where its going down was.
pub(super) fn up(args: &KeyRoutedEventArgs) -> bool {
    let Ok(code) = args.Key().map(|key| key.0) else {
        return false;
    };
    TYPING.with_borrow_mut(|typing| {
        let at = typing
            .swallowed
            .iter()
            .position(|swallowed| *swallowed == code);
        at.map(|at| typing.swallowed.remove(at)).is_some()
    })
}

/// A character, heard at the root once the control holding the keyboard has had it.
pub(super) fn character(args: &CharacterReceivedRoutedEventArgs) {
    let Some(character) = args
        .Character()
        .ok()
        .and_then(|unit| char::decode_utf16([unit]).next())
        .and_then(Result::ok)
    else {
        return;
    };
    let in_field = super::source(args)
        .as_ref()
        .and_then(fields::field_of)
        .is_some();
    let untaken = TYPING.with_borrow_mut(|typing| typing.character(character, in_field));
    if untaken {
        hand(Typed::Untaken);
    }
}

impl Typing {
    /// A key going down, `code`, made at `made`, with a field holding the keyboard or not: whether
    /// it is taken from what holds the keyboard. `unseen` says whether it is a press on what she
    /// cannot have seen, asked only of a key no open ask takes.
    fn down(&mut self, code: i32, in_field: bool, made: At, unseen: impl FnOnce() -> bool) -> bool {
        // A key gone down before this one whose character never came typed none: it edits.
        if let Some(before) = self.key.take() {
            self.struck(Struck::Edits, before);
        }
        self.changed = false;
        let pressing = presses(code, in_field);
        let taken = (self.ask.is_some() || self.holding) && pressing;
        if !taken && unseen() {
            // A press on what she cannot have seen: taken at both edges, and kept by no window.
            self.swallowed.push(code);
            return true;
        }
        if taken {
            self.swallowed.push(code);
            let struck = if code == ENTER {
                Struck::Takes
            } else {
                Struck::Typed(' ')
            };
            self.struck(struck, made);
        } else if !pressing {
            self.key = Some(made);
        }
        taken
    }

    /// A character heard after the control holding the keyboard had it, in a field or not: whether
    /// it is one a field holding the keyboard did not take outside any window, which is told.
    fn character(&mut self, character: char, in_field: bool) -> bool {
        let Some(made) = self.key.take() else {
            return false;
        };
        if self.changed && !character.is_control() {
            super::seen::typed();
        }
        let struck = if character.is_control() {
            Struck::Edits
        } else if self.changed {
            Struck::TakenElsewhere
        } else {
            Struck::Typed(character)
        };
        let held = self.holding;
        self.struck(struck, made);
        !held && self.window.is_none() && in_field && matches!(struck, Struck::Typed(_))
    }

    /// A key she struck: the open window's, or kept for a press not yet heard.
    fn struck(&mut self, struck: Struck, made: At) {
        match &mut self.window {
            Some(window) if self.ask.is_some() => window.struck(made, struck),
            Some(_) | None if self.holding => self.heard.carried([(made, struck)]),
            Some(_) | None => self.heard.heard(made, struck),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ENTER, SPACE, Typing, by_her_key, presses};
    use crate::ahead::{Struck, Window};
    use crate::press::At;
    use crate::xaml::bindings::{FocusInputDeviceKind, FocusState};

    const SEVEN: i32 = 0x37;
    const MADE: At = At(10);

    /// The window a press made at `MADE` opens with, from the keys heard before it was.
    fn opened(typing: &mut Typing) -> Window {
        Window::opened(MADE, typing.heard.take())
    }

    /// The window a press made at `MADE` opens with where only `struck` was heard.
    fn holding(struck: &[Struck]) -> Window {
        let mut window = Window::opened(MADE, []);
        for struck in struck {
            window.struck(MADE, *struck);
        }
        window
    }

    #[test]
    fn a_key_of_hers_that_moves_the_keyboard_is_her_move() {
        for state in [FocusState::Keyboard, FocusState::Pointer] {
            assert!(by_her_key(state, FocusInputDeviceKind::Keyboard, false));
        }
    }

    #[test]
    fn the_move_on_from_what_a_drawing_takes_out_is_not_hers() {
        assert!(!by_her_key(
            FocusState::Keyboard,
            FocusInputDeviceKind::Keyboard,
            true
        ));
    }

    #[test]
    fn a_move_from_code_or_by_another_device_is_not_a_key_of_hers() {
        assert!(!by_her_key(
            FocusState::Programmatic,
            FocusInputDeviceKind::Keyboard,
            false
        ));
        assert!(!by_her_key(
            FocusState::Unfocused,
            FocusInputDeviceKind::Keyboard,
            false
        ));
        assert!(!by_her_key(
            FocusState::Keyboard,
            FocusInputDeviceKind::Mouse,
            false
        ));
    }

    #[test]
    fn the_key_that_makes_a_press_leaves_nothing_in_its_window() {
        for (code, character, in_field) in [
            (ENTER, '\r', false),
            (ENTER, '\r', true),
            (SPACE, ' ', false),
        ] {
            let mut typing = Typing::default();
            assert!(!typing.down(code, in_field, MADE, || false));
            assert!(!typing.character(character, in_field));
            assert_eq!(
                opened(&mut typing),
                holding(&[]),
                "key {code} in a field {in_field}"
            );
        }
    }

    #[test]
    fn a_key_that_types_at_the_press_instant_is_in_its_window() {
        let mut typing = Typing::default();
        assert!(!typing.down(SEVEN, false, MADE, || false));
        assert!(!typing.character('7', false));
        assert!(!typing.down(SPACE, true, MADE, || false));
        typing.character(' ', true);
        assert_eq!(
            opened(&mut typing),
            holding(&[Struck::Typed('7'), Struck::Typed(' ')])
        );
    }

    #[test]
    fn what_she_strikes_while_her_enters_press_waits_is_kept_for_that_press() {
        let mut typing = Typing {
            enter: Some(MADE),
            holding: true,
            ..Typing::default()
        };
        assert!(!typing.down(SEVEN, true, At(11), || false));
        assert!(
            !typing.character('7', true),
            "a key kept for her Enter's press was told as one no field took"
        );
        assert!(
            typing.down(ENTER, true, At(12), || false),
            "her Enter pressed what holds the keyboard while her last Enter's press waited"
        );
        assert_eq!(
            Window::opened(MADE, typing.heard.take()),
            Window::opened(
                MADE,
                [(At(11), Struck::Typed('7')), (At(12), Struck::Takes)]
            )
        );
    }

    #[test]
    fn enter_and_a_space_outside_a_field_press_and_nothing_else_does() {
        assert!(presses(ENTER, false));
        assert!(presses(ENTER, true));
        assert!(presses(SPACE, false));
        assert!(!presses(SPACE, true));
        assert!(!presses(SEVEN, false));
    }
}
