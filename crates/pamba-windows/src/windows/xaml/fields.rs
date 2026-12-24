//! The text fields a press waits for, heard beside the reactor, and the presses held for them.
//!
//! A field is the control whose change the reactor tells the program: a `TextBox` that is part of
//! no other control, a `PasswordBox`, and an `AutoSuggestBox` by its own change, which Windows
//! raises from a timer of its own after the last key. A text box inside an `AutoSuggestBox` is
//! that box's, and one inside a `ComboBox` is heard by no one: the reactor tells its text to no
//! program, so nothing waits for it.
//!
//! A field is heard from the first of the keyboard's getting it, which Windows raises as the
//! keyboard moves and so before what the person types after it, and its arrival, which Windows
//! raises later from its queue but which also comes where no getting was raised. Each change of its
//! text is counted as it begins, from the event Windows raises inside the edit, for her hand and
//! the program's writing alike: a `TextBox`'s `TextChanging`, a `PasswordBox`'s `PasswordChanging`,
//! and the `TextChanging` of the text box inside an `AutoSuggestBox`, which is what the keyboard
//! gets. A telling covers the changes begun when the reactor hears the field's change, once the
//! mark put on the window's queue behind it has run: by then the reactor's own hearing of that
//! change, and the message it sends, have run before it. Nothing is read from a control at a press.

use std::cell::RefCell;
use std::time::Duration;

use windows_core::{EventRevoker, IInspectable, IUnknown, Interface};

use super::bindings::{
    AutoSuggestBox, ComboBox, DependencyObject, FocusManager, NumberBox, PasswordBox, TextBox,
    VisualTreeHelper,
};
use super::put;
use crate::windows::hold::{Held, Hold};

/// A press held, which sends its event when called.
pub(crate) type Sending = Box<dyn FnOnce()>;

/// A control, by its address, which stays its own while the control is held here.
type At = usize;

/// The control that is the field. An `AutoSuggestBox` keeps the text box inside it that the
/// keyboard last got, whose changes are its own.
#[derive(Clone)]
pub(super) enum Control {
    Text(TextBox),
    Password(PasswordBox),
    Suggest {
        field: AutoSuggestBox,
        inner: TextBox,
    },
}

impl Control {
    fn element(&self) -> Option<DependencyObject> {
        match self {
            Self::Text(field) => field.cast(),
            Self::Password(field) => field.cast(),
            Self::Suggest { field, .. } => field.cast(),
        }
        .ok()
    }

    /// Whether the control still stands in the window: one the drawing took out has no parent.
    fn stands(&self) -> bool {
        self.element()
            .is_some_and(|element| VisualTreeHelper::GetParent(&element).is_ok())
    }

    /// Hears each change of the field's text begun, counted for the field at `at`, and refuses one
    /// a key of hers makes while an Enter's press waits.
    fn hear_changing(&self, at: At) -> windows_core::Result<Changing> {
        // The handlers also run inside the reactor's own write of a text, so they only count, and
        // refuse only where a key of hers is down.
        Ok(match self {
            Self::Text(field) | Self::Suggest { inner: field, .. } => Changing {
                _began: field.TextChanging(move |_, _| began(at))?,
                _before: Some(field.BeforeTextChanging(|_, args| {
                    if let Some(args) = args.as_ref()
                        && super::typing::holds_her_key()
                    {
                        let _ = args.SetCancel(true);
                    }
                })?),
            },
            Self::Password(field) => Changing {
                _began: field.PasswordChanging(move |_, _| began(at))?,
                _before: None,
            },
        })
    }

    /// Hears the field's own change, as the reactor hears it, for the field at `at`.
    fn hear_telling(&self, at: At) -> windows_core::Result<EventRevoker> {
        match self {
            Self::Text(field) => field.TextChanged(move |_, _| telling(at)),
            Self::Password(field) => field.PasswordChanged(move |_, _| telling(at)),
            Self::Suggest { field, .. } => field.TextChanged(move |_, _| suggest_telling(at)),
        }
    }
}

/// The handlers of a field's changes begun, removed when this is dropped.
struct Changing {
    _began: EventRevoker,
    _before: Option<EventRevoker>,
}

/// A field heard, with the handlers of its changes begun and of its telling, removed when this is
/// dropped.
struct Field {
    at: At,
    control: Control,
    changing: Changing,
    _telling: EventRevoker,
}

#[derive(Default)]
struct Fields {
    heard: Vec<Field>,
    hold: Hold<At, Sending>,
}

thread_local! {
    /// The fields heard on this thread's window and the presses held for them.
    static FIELDS: RefCell<Fields> = RefCell::new(Fields::default());
}

fn address<T: Interface>(control: &T) -> At {
    control
        .cast::<IUnknown>()
        .map_or(0, |unknown| unknown.as_raw().addr())
}

/// The field that `element`, which the keyboard is getting or has reached, is: none where it is
/// no field, or a text box that is part of a control the reactor tells no text of.
pub(super) fn field_of(element: &IInspectable) -> Option<Control> {
    if let Ok(field) = element.cast::<PasswordBox>() {
        return Some(Control::Password(field));
    }
    let field = element.cast::<TextBox>().ok()?;
    let mut above = element.cast::<DependencyObject>().ok()?;
    while let Ok(parent) = VisualTreeHelper::GetParent(&above) {
        if let Ok(suggesting) = parent.cast::<AutoSuggestBox>() {
            return Some(Control::Suggest {
                field: suggesting,
                inner: field,
            });
        }
        if parent.cast::<ComboBox>().is_ok() {
            return None;
        }
        above = parent;
    }
    Some(Control::Text(field))
}

/// Whether `inner` stands within `field`: a text box an `AutoSuggestBox` dropped, as when its
/// template is applied again, does not.
fn within(inner: &TextBox, field: &AutoSuggestBox) -> bool {
    let target = address(field);
    let Ok(mut above) = inner.cast::<DependencyObject>() else {
        return false;
    };
    while let Ok(parent) = VisualTreeHelper::GetParent(&above) {
        if address(&parent) == target {
            return true;
        }
        above = parent;
    }
    false
}

/// The text box inside `field`, which a control such as an `AutoSuggestBox` hands the keyboard to;
/// none before Windows has given the control its parts.
pub(crate) fn inside(field: &IInspectable) -> Option<IInspectable> {
    super::walk_from(field.cast().ok()?, |part| {
        part.cast::<TextBox>().ok()?.cast().ok()
    })
}

/// The keyboard is getting `element`, or has reached it: where it is a field not heard yet, it is
/// heard from now, with nothing of it untold, since the program drew it. Where it is a text box
/// inside an `AutoSuggestBox` heard with another, the box's changes are heard from this one.
pub(super) fn heard(element: Option<IInspectable>) {
    let Some(element) = element else {
        return;
    };
    let Some(control) = field_of(&element) else {
        return;
    };
    let Some(at) = control.element().map(|field| address(&field)) else {
        return;
    };
    let known = FIELDS.with_borrow(|fields| {
        fields
            .heard
            .iter()
            .find(|heard| heard.at == at)
            .map(|heard| heard.control.clone())
    });
    match (known, &control) {
        (None, _) => hear(at, control),
        (Some(Control::Suggest { inner: was, .. }), Control::Suggest { inner, .. })
            if address(&was) != address(inner) =>
        {
            moved(at, control);
        }
        (Some(_), _) => {}
    }
}

/// Hears a field not heard before.
fn hear(at: At, control: Control) {
    // Added outside the borrow: XAML may raise nothing here, but the handler is its call.
    let changing = control.hear_changing(at);
    let telling = control.hear_telling(at);
    // A field whose changes cannot be counted, or whose telling cannot be heard, is not one to
    // wait for: no telling would end its hold.
    let (Ok(changing), Ok(telling)) = (changing, telling) else {
        return;
    };
    FIELDS.with_borrow_mut(|fields| {
        fields.hold.heard(at);
        fields.heard.push(Field {
            at,
            control,
            changing,
            _telling: telling,
        });
    });
}

/// The keyboard has got a text box of an `AutoSuggestBox` heard with another one: its changes are
/// counted from now. Where they cannot be heard, the hearing stays where it stood.
fn moved(at: At, control: Control) {
    let Ok(changing) = control.hear_changing(at) else {
        return;
    };
    let dropped = FIELDS.with_borrow_mut(|fields| {
        let field = fields.heard.iter_mut().find(|heard| heard.at == at)?;
        field.control = control;
        Some(std::mem::replace(&mut field.changing, changing))
    });
    // Dropped outside the borrow: removing a handler calls into XAML.
    drop(dropped);
}

/// A change of the field at `at` has begun.
fn began(at: At) {
    FIELDS.with_borrow_mut(|fields| fields.hold.changed(&at));
    super::typing::changed();
}

/// The field at `at` tells its change: the mark behind it covers every change begun now.
fn telling(at: At) {
    let covers = FIELDS.with_borrow(|fields| fields.hold.changes(&at));
    put(move || told(at, covers));
}

/// The `AutoSuggestBox` at `at` tells its change. It covers the changes begun only where it tells
/// all its text box holds: where the two differ, Windows has a change of the text box still
/// queued, and the box's timer starts again when that change is raised, so another telling
/// follows. A text box no longer within the box holds nothing of it, and the telling covers.
fn suggest_telling(at: At) {
    let heard = FIELDS.with_borrow(|fields| {
        fields
            .heard
            .iter()
            .find(|heard| heard.at == at)
            .map(|heard| heard.control.clone())
    });
    let Some(Control::Suggest { field, inner }) = heard else {
        return;
    };
    if within(&inner, &field) {
        // A text that cannot be read tells nothing.
        let (Ok(told), Ok(holds)) = (field.Text(), inner.Text()) else {
            return;
        };
        if told != holds {
            return;
        }
    }
    telling(at);
}

/// The mark behind a telling has run: the field has told the program its text after `covers`
/// changes begun, and the presses it frees are sent, in the order made.
fn told(at: At, covers: u64) {
    let freed: Vec<Sending> =
        FIELDS.with_borrow_mut(|fields| fields.hold.told(&at, covers).collect());
    // Sent outside the borrow: a sender may call back into the layer.
    for send in freed {
        send();
    }
}

/// A field of a number that holds the keyboard takes what she has typed in it as its number, as it
/// does when she leaves it: until then Windows holds it as text and tells nobody. Says whether
/// what she typed differs from the number the field held.
fn number_taken() -> bool {
    let focused = super::root()
        .and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok())
        .and_then(|focused| focused.cast::<TextBox>().ok());
    let Some(typed) = focused else {
        return false;
    };
    let mut above = typed.cast::<DependencyObject>().ok();
    while let Some(at) = above {
        if let Ok(number) = at.cast::<NumberBox>() {
            return typed.Text().is_ok_and(|typed| {
                number.Text().is_ok_and(|held| held != typed) && number.SetText(&typed).is_ok()
            });
        }
        above = VisualTreeHelper::GetParent(&at).ok();
    }
    false
}

/// Each field with a change its tellings have not covered tells the program its text now, and the
/// program takes it before this returns: what follows, a press, comes after the text she entered
/// before it and ahead of all she types after it. Inside the window's own drawing or a callback
/// the engine queued, nothing can be taken yet, and a press waits as [`pressed`] says.
pub(crate) fn tell_now() {
    let number = number_taken();
    let untold: Vec<(At, u64, IInspectable)> = FIELDS.with_borrow(|fields| {
        let untold = fields.heard.iter().filter_map(|field| {
            let covers = fields.hold.untold(&field.at)?;
            Some((field.at, covers, field.control.element()?.cast().ok()?))
        });
        untold.collect()
    });
    let mut reported = untold;
    reported.retain(|(_, _, element)| windows_reactor::report_text(element));
    if (number || !reported.is_empty()) && windows_reactor::take_now() {
        for (at, covers, _) in reported {
            told(at, covers);
        }
    }
}

/// Every field heard that no longer stands in the window has left: nothing waits for it, it is
/// heard no more, and the presses it frees are sent, in the order made.
fn leave() -> Vec<Sending> {
    let left: Vec<At> = FIELDS.with_borrow(|fields| {
        fields
            .heard
            .iter()
            .filter(|field| !field.control.stands())
            .map(|field| field.at)
            .collect()
    });
    if left.is_empty() {
        return Vec::new();
    }
    let (sent, dropped) = FIELDS.with_borrow_mut(|fields| {
        let mut sent = Vec::new();
        for at in &left {
            sent.extend(fields.hold.left(at));
        }
        let (dropped, kept) = std::mem::take(&mut fields.heard)
            .into_iter()
            .partition(|field| left.contains(&field.at));
        fields.heard = kept;
        (sent, dropped)
    });
    // Dropped outside the borrow: removing a handler calls into XAML.
    drop::<Vec<Field>>(dropped);
    sent
}

/// A drawing stands: the fields it took out have left.
pub(crate) fn drawn() {
    for send in leave() {
        send();
    }
}

/// A press is taken at `at`, on the layer's clock: it is sent now where no field heard has a
/// change begun that its tellings have not covered and no earlier press is held, and is held
/// otherwise, to be sent once those fields have told those changes or left. Says whether it was
/// held.
pub(crate) fn pressed(send: Sending, at: Duration) -> bool {
    let mut freed = leave();
    let now = FIELDS.with_borrow_mut(|fields| fields.hold.pressed(send, at));
    let held = now.is_none();
    freed.extend(now);
    for send in freed {
        send();
    }
    held
}

/// The instant at which the next held press not yet told of will have waited two seconds.
pub(crate) fn long_at() -> Option<Duration> {
    FIELDS.with_borrow(|fields| fields.hold.long_at())
}

/// At `now`: each press held two seconds or more, once for each press.
pub(crate) fn waited(now: Duration) -> Vec<Held> {
    FIELDS.with_borrow_mut(|fields| fields.hold.waited(now).collect())
}

/// The window has gone: every field is let go, and every press held with it.
pub(super) fn gone() {
    let fields = FIELDS.with_borrow_mut(std::mem::take);
    // Dropped outside the borrow: removing a handler calls into XAML.
    drop(fields);
}
