//! What the person types ahead of the keyboard, heard at the window's root, and given at the place
//! a press's step asked the keyboard to, by the rule of [`ahead`](crate::windows::ahead).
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
//!
//! A busy window can hear her click in a field after keys she made later. The field takes no
//! character from the press until it hears the release, and one heard before the press goes to
//! whatever held the keyboard then. The click is settled once the release has been heard: the field
//! is given what she typed since, by the rule of a press's window.

use std::cell::RefCell;

use crate::logic::Asked;
use windows_core::{HSTRING, IInspectable, Interface as _, Weak};

use super::bindings::{
    CharacterReceivedRoutedEventArgs, DependencyObject, FocusInputDeviceKind, FocusManager,
    FocusState, GettingFocusEventArgs, KeyRoutedEventArgs, TextBox,
};
use super::fields::{self, Control as Field};
use super::{Control, control_of, root};
use crate::windows::ahead::{Arrival, Ended, Giving, Heard, Struck, Window};
use crate::windows::clock;
use crate::windows::named;
use crate::windows::press::At;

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
    /// So many keys of hers reached a field holding the keyboard, outside any press's window, and
    /// the field did not take them, as while a pointer's button is down in the field.
    Untaken(usize),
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

/// A pointer's press in the field that holds the keyboard. The field takes no character until it
/// hears the release, which a busy window hears after keys she made later.
struct Pressing {
    pointer: u32,
    /// When the pointer went down, which tells this press from the pointer's next.
    made: At,
    field: Control,
    /// The field, where what she typed can be given in it: a secret's box is given nothing, since
    /// her later typing would land before what was given.
    into: Option<Weak<TextBox>>,
    /// When she made each character the field has not taken since.
    untaken: Vec<At>,
    /// When the button came up, once that is heard.
    released: Option<At>,
}

/// What a click in a field comes to.
#[derive(Debug, Default, PartialEq, Eq)]
struct Settled {
    /// What she typed after it, to be given at the field's caret.
    giving: Option<Giving>,
    /// How many keys of hers are told as not arrived.
    lost: usize,
}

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
    /// The control whose field took the last character one took.
    taker: Option<Control>,
    /// When she last made a key that pressed what held the keyboard.
    acted: Option<At>,
    /// A pointer's press in a field, until its click is settled.
    pressing: Option<Pressing>,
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
        // The press of an Enter that took opens its window from the Enter itself.
        typing.holding = false;
        let from = typing.enter.take().map_or(made, |enter| enter.min(made));
        let heard = typing.heard.until(typing.moved_since(from));
        typing.window = Some(Window::opened(from, heard));
        before
    });
    if let Some((window, asked)) = ended {
        end(asked, window.given_up(), None);
    }
}

/// The press's step has run, and made `asked`, or made no ask: a window whose step asks nowhere
/// closes and tells nothing, as what she typed was typed at nothing, or at a field she clicked in
/// since, whose click is not heard yet.
///
/// Where she moved on by her own hand after the press was made and before its step ran, the ask
/// is given up at once and her keys are told.
pub(crate) fn stepped(asked: Option<Asked>) {
    let ended = TYPING.with_borrow_mut(|typing| {
        let window = typing.window.take()?;
        let asked = asked?;
        let moved = typing.moved_since(window.made());
        typing.heard.let_go(moved);
        if moved.is_some() {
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
        super::arrival::asked(
            element,
            held_already,
            crate::windows::named::caret_for(asked),
        );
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
        // A key struck after the move, whose character never came, edits where she moved to.
        if let Some(made) = typing.key.take()
            && made > at
        {
            typing.heard.heard(made, Struck::Edits);
        }
        typing.holding = false;
        typing.moved = typing.moved.max(Some(at));
        let mut ended = typing.ask.take().zip(typing.window.take());
        // What she typed after her move is typed where she moved to.
        if let Some((_, window)) = &mut ended {
            let after = window.moved_on(at);
            typing.heard.carried(after);
        }
        ended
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
    // Before the field takes this key, so that what she typed stands in its order.
    settle(None, None);
    let made = clock::key_made();
    let in_field = super::source(args)
        .as_ref()
        .and_then(fields::field_of)
        .is_some();
    // No key is taken for having come soon after a drawing: every press of hers is hers.
    TYPING.with_borrow_mut(|typing| typing.down(code, in_field, made, || false))
}

/// The key now going down is one the window answers itself: she typed nothing by it.
pub(crate) fn taken() {
    TYPING.with_borrow_mut(|typing| typing.key = None);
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
    let source = super::source(args);
    let in_field = source.as_ref().and_then(fields::field_of).is_some();
    let control = control_of(source);
    let untaken = TYPING.with_borrow_mut(|typing| typing.character(character, in_field, control));
    untold(usize::from(untaken));
}

/// Tells that `keys` keys of hers reached a field that did not take them.
fn untold(keys: usize) {
    if keys > 0 {
        hand(Typed::Untaken(keys));
    }
}

/// A pointer went down on `on` at `made`, as the root hears it once the control there has had it.
/// A click in a field before it is settled first, by what she typed before this press.
pub(super) fn pointer_down(pointer: u32, on: Option<IInspectable>, made: At) {
    let pressing = pressing(pointer, on, made);
    let again = pressing.as_ref().map(|pressing| pressing.field);
    settle(Some(made), again);
    let untaken = TYPING.with_borrow_mut(|typing| typing.pointer_down(pressing));
    untold(untaken);
}

/// The press of `pointer` on `on`, where it stands in the field that holds the keyboard.
fn pressing(pointer: u32, on: Option<IInspectable>, made: At) -> Option<Pressing> {
    let element = root().and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok())?;
    let into = match fields::field_of(&element)? {
        Field::Text(field) | Field::Suggest { inner: field, .. } => field.downgrade().ok(),
        Field::Password(_) => None,
    };
    let on = on?.cast::<DependencyObject>().ok()?;
    super::deck::within(&on, &element.cast().ok()?).then_some(())?;
    Some(Pressing {
        pointer,
        made,
        field: control_of(Some(element))?,
        into,
        untaken: Vec::new(),
        released: None,
    })
}

/// A pointer's button came up at `released`, as the root hears it once the control there has had
/// it. The click is settled at her next key or press, or once the window has no input left to hear:
/// a press she made since may be heard next, and what she typed after that one is not this one's.
pub(super) fn pointer_up(pointer: u32, released: At) {
    let clicked = TYPING.with_borrow_mut(|typing| typing.pointer_up(pointer, released));
    if clicked {
        super::put_last(|| settle(None, None));
    }
}

/// Settles the click in a field whose release has been heard: the field is given what she typed
/// from the release until `until`, where she pressed again then, `again` the field she pressed in.
fn settle(until: Option<At>, again: Option<Control>) {
    let Some(pressing) = TYPING.with_borrow_mut(|typing| {
        typing
            .pressing
            .take_if(|pressing| pressing.released.is_some())
    }) else {
        return;
    };
    let field = pressing.into.as_ref().and_then(Weak::upgrade);
    let field = field.filter(|field| {
        !field.IsReadOnly().unwrap_or(true)
            // Pressed in again, its caret stands elsewhere than where she typed.
            && again != Some(pressing.field)
    });
    let Settled { giving, mut lost } =
        TYPING.with_borrow_mut(|typing| typing.settled(&pressing, until, field.is_some()));
    if let (Some(giving), Some(field)) = (giving, field) {
        let read_back = give(&field, giving.text());
        lost += given(giving, read_back).lost.map_or(0, |lost| lost.keys);
    }
    untold(lost);
}

/// `pointer` has ended, by a release or without one, which is known only once what is raised with
/// this has been heard: where none was, what the field it went down in did not take is told.
pub(super) fn pointer_ended(pointer: u32) {
    let made = TYPING.with_borrow(|typing| {
        let pressing = typing.pressing.as_ref()?;
        (pressing.pointer == pointer).then_some(pressing.made)
    });
    if let Some(made) = made {
        super::put(move || {
            let untaken = TYPING.with_borrow_mut(|typing| typing.unreleased(made));
            untold(untaken);
        });
    }
}

impl Typing {
    /// When she moved on by her own hand since a press made at `made`, whose own pointer going down
    /// was made at the press's instant and is no move on.
    fn moved_since(&self, made: At) -> Option<At> {
        self.moved.filter(|moved| *moved > made)
    }

    /// A pointer went down, in the field that holds the keyboard where `pressing` says so: how many
    /// keys an earlier pointer's field had not taken, which no release of it will give.
    fn pointer_down(&mut self, pressing: Option<Pressing>) -> usize {
        std::mem::replace(&mut self.pressing, pressing).map_or(0, |pressing| pressing.untaken.len())
    }

    /// `pointer` came up at `released`: whether it is the one down in a field.
    fn pointer_up(&mut self, pointer: u32, released: At) -> bool {
        self.pressing
            .as_mut()
            .filter(|pressing| pressing.pointer == pointer)
            .map(|pressing| pressing.released = Some(released))
            .is_some()
    }

    /// The press made at `made` has ended: how many keys its field had not taken, where no release
    /// of it was heard.
    fn unreleased(&mut self, made: At) -> usize {
        self.pressing
            .take_if(|pressing| pressing.made == made && pressing.released.is_none())
            .map_or(0, |pressing| pressing.untaken.len())
    }

    /// What `pressing` comes to, a click in a field that can be given her typing or not: it is a
    /// press whose place is the field, so what she typed from its release until `until` is given
    /// there by the rule of a press's window. What she typed before the button came up is told.
    fn settled(&mut self, pressing: &Pressing, until: Option<At>, takes: bool) -> Settled {
        let Some(released) = pressing.released else {
            return Settled::default();
        };
        let from = At(released.0.saturating_sub(clock::KEY_GRAIN));
        let under = pressing.untaken.iter().filter(|made| **made < from).count();
        let own = self.taker == Some(pressing.field);
        let heard = self.heard.until(until);
        self.heard.let_go(until);
        let mut window = Window::opened(
            from,
            heard
                .into_iter()
                .filter(|(at, _)| *at >= from)
                // What the field itself took before it heard the click stands in it.
                .skip_while(|(_, struck)| own && *struck == Struck::TakenElsewhere),
        );
        // A key whose character has not come edits, and one that pressed what held the keyboard
        // acted there and leaves a gap in what she typed.
        for made in [self.key, self.acted].into_iter().flatten() {
            if made >= from && until.is_none_or(|until| made <= until) {
                window.struck(made, Struck::Edits);
            }
        }
        match window.arrived(takes) {
            Arrival::Give(giving) => Settled {
                giving: Some(giving),
                lost: under,
            },
            Arrival::Ended(ended) => Settled {
                giving: None,
                lost: under + ended.lost.map_or(0, |lost| lost.keys),
            },
        }
    }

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
        } else if pressing {
            self.acted = Some(made);
        } else {
            self.key = Some(made);
        }
        taken
    }

    /// A character heard after `control`, which holds the keyboard, had it, in a field or not:
    /// whether it is one a field did not take outside any window, which is told. While a pointer is
    /// down in the field it is kept, for the pointer's release.
    fn character(&mut self, character: char, in_field: bool, control: Option<Control>) -> bool {
        let Some(made) = self.key.take() else {
            return false;
        };
        if self.changed && !character.is_control() {
            super::seen::typed();
            self.taker = control;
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
        let untaken =
            !held && self.window.is_none() && in_field && matches!(struck, Struck::Typed(_));
        if untaken && let Some(pressing) = &mut self.pressing {
            pressing.untaken.push(made);
            return false;
        }
        untaken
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
    use super::{Control, ENTER, Pressing, SPACE, Settled, TYPING, Typing, by_her_key, presses};
    use super::{moved, pressed, stepped};
    use crate::windows::ahead::{Struck, Window};
    use crate::windows::press::At;
    use crate::windows::xaml::bindings::{FocusInputDeviceKind, FocusState};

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
            assert!(!typing.character(character, in_field, None));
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
        assert!(!typing.character('7', false, None));
        assert!(!typing.down(SPACE, true, MADE, || false));
        typing.character(' ', true, None);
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
            !typing.character('7', true, None),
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

    const BACKSPACE: i32 = 8;
    const MOUSE: u32 = 1;
    const FIELD: Control = Control(1);
    const BUTTON: Control = Control(2);
    /// When a pointer went down in `FIELD`.
    const DOWN: At = At(930_000);
    /// When its button came up there, a second after it all began.
    const UP: At = At(1_000_000);

    /// So many milliseconds after the button came up.
    fn after(milliseconds: u64) -> At {
        At(UP.0 + milliseconds * 1_000)
    }

    /// She types `text` from `from` on, ten characters a second, with the keyboard in `control`,
    /// which takes none of it.
    fn types(typing: &mut Typing, text: &str, from: At, control: Control) {
        for (at, character) in (0..).step_by(100_000).zip(text.chars()) {
            let made = At(from.0 + at);
            assert!(!typing.down(SEVEN, control == FIELD, made, || false));
            assert!(
                !typing.character(character, control == FIELD, Some(control)),
                "{character} was told before the release was heard"
            );
        }
    }

    /// A pointer goes down in `FIELD`, as the root hears it.
    fn down(typing: &mut Typing) {
        down_at(typing, DOWN);
    }

    fn down_at(typing: &mut Typing, made: At) {
        let untaken = typing.pointer_down(Some(Pressing {
            pointer: MOUSE,
            made,
            field: FIELD,
            into: None,
            untaken: Vec::new(),
            released: None,
        }));
        assert_eq!(untaken, 0);
    }

    /// What is given in the field for the click whose button came up at `UP`, a field that `takes`
    /// typing or not, and how many keys are told, where she pressed again at `until` or has not.
    fn settled(typing: &mut Typing, until: Option<At>, takes: bool) -> (Option<String>, usize) {
        assert!(typing.pointer_up(MOUSE, UP));
        let pressing = typing.pressing.take().unwrap();
        let Settled { giving, lost } = typing.settled(&pressing, until, takes);
        (giving.map(|giving| giving.text().to_owned()), lost)
    }

    #[test]
    fn what_she_types_after_a_click_in_a_field_is_given_there_where_the_click_is_heard_late() {
        let mut typing = Typing::default();
        types(&mut typing, "wan", after(25), BUTTON);
        down(&mut typing);
        types(&mut typing, "jiku", after(325), FIELD);
        assert_eq!(
            settled(&mut typing, None, true),
            (Some("wanjiku".to_owned()), 0)
        );
        assert_eq!(
            typing.heard.take(),
            [],
            "what was given is kept for a later press"
        );
    }

    #[test]
    fn a_double_clicks_first_press_ending_late_leaves_the_second_what_she_types() {
        let mut typing = Typing::default();
        down_at(&mut typing, At(DOWN.0 - 173_000));
        down(&mut typing);
        types(&mut typing, "wa", after(100), FIELD);
        assert_eq!(typing.unreleased(At(DOWN.0 - 173_000)), 0);
        assert_eq!(settled(&mut typing, None, true), (Some("wa".to_owned()), 0));
    }

    #[test]
    fn a_press_that_ends_with_no_release_tells_what_its_field_did_not_take() {
        let mut typing = Typing::default();
        down(&mut typing);
        types(&mut typing, "ab", after(20), FIELD);
        assert_eq!(typing.unreleased(DOWN), 2);
    }

    #[test]
    fn what_she_types_while_the_button_is_down_is_told_and_what_follows_it_given() {
        let mut typing = Typing::default();
        down(&mut typing);
        types(&mut typing, "ab", At(UP.0 - 220_000), FIELD);
        types(&mut typing, "c", after(0), FIELD);
        assert_eq!(settled(&mut typing, None, true), (Some("c".to_owned()), 2));
    }

    #[test]
    fn what_she_types_after_her_next_press_is_not_the_first_clicks() {
        let mut typing = Typing::default();
        types(&mut typing, "ab", after(20), BUTTON);
        types(&mut typing, "cd", after(320), BUTTON);
        down(&mut typing);
        assert_eq!(
            settled(&mut typing, Some(after(250)), true),
            (Some("ab".to_owned()), 0)
        );
        assert_eq!(
            typing.heard.take(),
            [
                (after(320), Struck::Typed('c')),
                (after(420), Struck::Typed('d'))
            ],
            "what she typed after her next press is not kept for it"
        );
    }

    #[test]
    fn a_character_the_clicked_field_took_before_it_heard_the_click_is_neither_given_nor_told() {
        let mut typing = Typing {
            taker: Some(FIELD),
            ..Typing::default()
        };
        typing.heard.heard(after(20), Struck::TakenElsewhere);
        down(&mut typing);
        types(&mut typing, "b", after(120), FIELD);
        assert_eq!(settled(&mut typing, None, true), (Some("b".to_owned()), 0));
    }

    #[test]
    fn a_character_a_field_took_out_of_its_order_leaves_nothing_given() {
        // Another field took the first; then the clicked field took the one she typed last.
        let mut typing = Typing {
            taker: Some(BUTTON),
            ..Typing::default()
        };
        typing.heard.heard(after(20), Struck::TakenElsewhere);
        down(&mut typing);
        types(&mut typing, "b", after(120), FIELD);
        assert_eq!(settled(&mut typing, None, true), (None, 2));

        let mut typing = Typing {
            taker: Some(FIELD),
            ..Typing::default()
        };
        down(&mut typing);
        types(&mut typing, "b", after(20), FIELD);
        typing.heard.heard(after(120), Struck::TakenElsewhere);
        assert_eq!(settled(&mut typing, None, true), (None, 2));
    }

    #[test]
    fn a_key_that_edits_or_presses_after_a_click_leaves_nothing_given_and_every_key_told() {
        let mut typing = Typing::default();
        types(&mut typing, "ab", after(20), BUTTON);
        typing.down(BACKSPACE, false, after(220), || false);
        types(&mut typing, "c", after(320), BUTTON);
        down(&mut typing);
        assert_eq!(settled(&mut typing, None, true), (None, 4));

        let mut typing = Typing::default();
        down(&mut typing);
        types(&mut typing, "ab", after(20), FIELD);
        typing.down(BACKSPACE, true, after(220), || false);
        assert_eq!(settled(&mut typing, None, true), (None, 3));

        TYPING.with_borrow_mut(|typing| {
            types(typing, "ab", after(20), BUTTON);
            typing.down(BACKSPACE, false, after(220), || false);
        });
        moved(At(UP.0 - 70_000));
        TYPING.with_borrow_mut(|typing| {
            down(typing);
            assert_eq!(settled(typing, None, true), (None, 3));
        });

        let mut typing = Typing::default();
        types(&mut typing, "mary", after(20), BUTTON);
        typing.down(SPACE, false, after(420), || false);
        down(&mut typing);
        types(&mut typing, "ann", after(520), FIELD);
        assert_eq!(settled(&mut typing, None, true), (None, 8));
    }

    #[test]
    fn a_field_that_takes_no_typing_is_given_nothing_and_every_key_told() {
        let mut typing = Typing::default();
        down(&mut typing);
        types(&mut typing, "ab", after(20), FIELD);
        assert_eq!(settled(&mut typing, None, false), (None, 2));
    }

    #[test]
    fn a_press_that_asks_nowhere_keeps_what_she_typed_for_the_field_she_clicked_in_since() {
        TYPING.with_borrow_mut(|typing| types(typing, "wan", after(25), BUTTON));
        pressed(MADE);
        stepped(None);
        TYPING.with_borrow_mut(|typing| {
            down(typing);
            assert_eq!(settled(typing, None, true), (Some("wan".to_owned()), 0));
        });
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
