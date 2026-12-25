//! A paste into a text box drawn inside a border with a tag of its own, heard from the box itself.
//!
//! The box is heard as the keyboard comes to it, which it does before anything is pasted into it
//! by key or by its own menu, so a box the reactor makes again is heard again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_core::{EventRevoker, IInspectable, IUnknown, Interface};

use super::bindings::{
    AutomationProperties, DependencyObject, FocusManager, TextBox, VisualTreeHelper,
};
use crate::windows::clipboard;
use crate::windows::paste::{self, Attached, Paster};

/// A box heard: what its paste is told and written as, and the handler its text box holds, by the
/// text box's address.
struct Heard {
    paster: Paster,
    hearing: Option<(usize, EventRevoker)>,
}

thread_local! {
    /// Each box heard, by its tag.
    static HEARD: RefCell<HashMap<Rc<str>, Heard>> = RefCell::new(HashMap::new());
}

/// Hears a paste into the box tagged `tag`, as `paster` says: now where its text box holds the
/// keyboard, and whenever the keyboard comes to it. A tag heard already has only its paster
/// changed.
pub(crate) fn hear(tag: Rc<str>, paster: Paster) {
    let fresh = HEARD.with_borrow_mut(|heard| {
        if let Some(standing) = heard.get_mut(&tag) {
            standing.paster = paster;
            return false;
        }
        heard.insert(
            tag,
            Heard {
                paster,
                hearing: None,
            },
        );
        true
    });
    // A box the keyboard came to before the drawing that holds it was applied raised its getting
    // before this.
    if fresh {
        super::when_reached(|| {
            let focused =
                super::root().and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok());
            reached(focused.as_ref());
        });
    }
}

/// Lets go of the box tagged `tag`.
pub(crate) fn forget(tag: &str) {
    // Dropped outside the borrow: removing XAML's handler may run code that reaches here.
    let gone = HEARD.with_borrow_mut(|heard| heard.remove(tag));
    drop(gone);
}

/// Tells the box tagged `tag` what its paste attached, where it is still heard.
pub(crate) fn tell(tag: &str, pasted: Attached) {
    let told = HEARD.with_borrow(|heard| heard.get(tag).map(|box_| box_.paster.told.clone()));
    if let Some(told) = told {
        told.call(pasted);
    }
}

/// Whether the keyboard stands on a field she types in, which takes a paste by itself.
pub(crate) fn in_a_field() -> bool {
    let focused =
        super::root().and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok());
    focused.is_some_and(|focused| {
        focused.cast::<TextBox>().is_ok() || focused.cast::<super::bindings::PasswordBox>().is_ok()
    })
}

/// The keyboard is coming to `element`: where it is a text box inside a box heard, its paste is
/// heard from now on.
pub(super) fn reached(element: Option<&IInspectable>) {
    let Some(field) = element.and_then(|element| element.cast::<TextBox>().ok()) else {
        return;
    };
    if HEARD.with_borrow(HashMap::is_empty) {
        return;
    }
    let Some(tag) = holder(&field) else {
        return;
    };
    let at = field
        .cast::<IUnknown>()
        .map_or(0, |unknown| unknown.as_raw().addr());
    let heard_already = HEARD.with_borrow(|heard| {
        heard
            .get(&*tag)
            .and_then(|box_| box_.hearing.as_ref())
            .is_some_and(|(heard_at, _)| *heard_at == at)
    });
    if heard_already {
        return;
    }
    // Held as text: XAML asks a handler that may be sent between threads.
    let pasting = tag.to_string();
    let Ok(revoker) = field.Paste(move |_, args| {
        if let Some(args) = args.as_ref() {
            pasted(&pasting, args);
        }
    }) else {
        return;
    };
    let replaced = HEARD.with_borrow_mut(|heard| {
        heard
            .get_mut(&*tag)
            .map(|box_| box_.hearing.replace((at, revoker)))
    });
    // Dropped outside the borrow, as in `forget`.
    drop(replaced);
}

/// The tag of the box heard that holds `field`, where one does.
fn holder(field: &TextBox) -> Option<Rc<str>> {
    let mut above = field.cast::<DependencyObject>().ok()?;
    while let Ok(parent) = VisualTreeHelper::GetParent(&above) {
        if let Ok(id) = AutomationProperties::GetAutomationId(&parent) {
            let id = id.to_string_lossy();
            if let Some(tag) = HEARD.with_borrow(|heard| {
                heard
                    .get_key_value(id.as_str())
                    .map(|(tag, _)| Rc::clone(tag))
            }) {
                return Some(tag);
            }
        }
        above = parent;
    }
    None
}

/// A paste into the box tagged `tag`: taken from the box where the clipboard holds files or a
/// picture, and attached; left to the box where it holds words.
fn pasted(tag: &str, args: &super::bindings::TextControlPasteEventArgs) {
    let Some(pastable) = clipboard::pastable() else {
        return;
    };
    let Some(paster) = HEARD.with_borrow(|heard| heard.get(tag).map(|box_| box_.paster.clone()))
    else {
        return;
    };
    if args.SetHandled(true).is_err() {
        return;
    }
    paste::paste(tag, pastable, &paster);
}
