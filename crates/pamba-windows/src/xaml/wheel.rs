//! A wheel heard over an element drawn with a tag of its own.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows_core::IInspectable;
use windows_reactor::{Callback, InputModifiers};

use super::agile::boxed;
use super::bindings::{
    PointerEventHandler, PointerRoutedEventArgs, RoutedEvent, UIElement, VirtualKeyModifiers,
};
use super::{tagged, when_reached};
use crate::wheel::Wheel;

/// An element heard: where its wheel is told, and the handler XAML holds for it.
struct Heard {
    told: Callback<Wheel>,
    hearing: Option<(UIElement, RoutedEvent, IInspectable)>,
}

impl Drop for Heard {
    fn drop(&mut self) {
        if let Some((element, event, handler)) = self.hearing.take() {
            let _ = element.RemoveHandler(&event, &handler);
        }
    }
}

thread_local! {
    /// Each element heard, by its tag.
    static HEARD: RefCell<HashMap<Rc<str>, Heard>> = RefCell::new(HashMap::new());
}

/// Hears the wheel over the element tagged `tag`, telling `told`: once the window's root is known,
/// and the element drawn by then. A tag heard already has only its callback changed.
pub(crate) fn hear(tag: Rc<str>, told: Callback<Wheel>) {
    let fresh = HEARD.with_borrow_mut(|heard| {
        if let Some(standing) = heard.get_mut(&tag) {
            standing.told = told;
            return false;
        }
        heard.insert(
            Rc::clone(&tag),
            Heard {
                told,
                hearing: None,
            },
        );
        true
    });
    if fresh {
        when_reached(move || attach(&tag));
    }
}

/// Lets go of the element tagged `tag`.
pub(crate) fn forget(tag: &str) {
    // Dropped outside the borrow: removing XAML's handler may run code that reaches here.
    let gone = HEARD.with_borrow_mut(|heard| heard.remove(tag));
    drop(gone);
}

fn attach(tag: &Rc<str>) {
    let Some(element) = tagged(tag) else {
        return;
    };
    // Held as text: XAML asks a handler that may be sent between threads.
    let heard = tag.to_string();
    let Ok(handler) = boxed(PointerEventHandler::new(move |_, args| {
        if let Some(args) = args.as_ref()
            && let Some(wheel) = read(args)
        {
            let told = HEARD.with_borrow(|elements| {
                elements
                    .get(heard.as_str())
                    .map(|element| element.told.clone())
            });
            if let Some(told) = told {
                told.call(wheel);
            }
        }
        Ok(())
    })) else {
        return;
    };
    let Ok(event) = UIElement::PointerWheelChangedEvent() else {
        return;
    };
    // Heard whether or not a control inside took the wheel for itself, and left to go on to
    // whatever holds the element: the program decides what a turn means here.
    if element.AddHandler(&event, &handler, true).is_err() {
        return;
    }
    HEARD.with_borrow_mut(|heard| {
        if let Some(standing) = heard.get_mut(tag) {
            standing.hearing = Some((element, event, handler));
        } else {
            let _ = element.RemoveHandler(&event, &handler);
        }
    });
}

/// The wheel a pointer's event carries, where it carries one.
fn read(args: &PointerRoutedEventArgs) -> Option<Wheel> {
    let properties = args
        .GetCurrentPoint(None::<&UIElement>)
        .ok()?
        .Properties()
        .ok()?;
    let delta = properties.MouseWheelDelta().ok()?;
    let horizontal = properties.IsHorizontalMouseWheel().ok()?;
    let held = args.KeyModifiers().unwrap_or(VirtualKeyModifiers::None);
    Some(Wheel {
        delta,
        horizontal,
        modifiers: modifiers(held),
    })
}

/// The keys `held` names, as the reactor names them.
fn modifiers(held: VirtualKeyModifiers) -> InputModifiers {
    let mut modifiers = InputModifiers::NONE;
    for (windows, ours) in [
        (VirtualKeyModifiers::Shift, InputModifiers::SHIFT),
        (VirtualKeyModifiers::Control, InputModifiers::CONTROL),
        (VirtualKeyModifiers::Menu, InputModifiers::ALT),
        (VirtualKeyModifiers::Windows, InputModifiers::WINDOWS),
    ] {
        if held.contains(windows) {
            modifiers |= ours;
        }
    }
    modifiers
}

#[cfg(test)]
mod tests {
    use windows_reactor::InputModifiers;

    use super::{VirtualKeyModifiers, modifiers};

    #[test]
    fn each_key_held_is_named_as_the_reactor_names_it() {
        assert_eq!(modifiers(VirtualKeyModifiers::None), InputModifiers::NONE);
        let all = modifiers(
            VirtualKeyModifiers::Shift
                | VirtualKeyModifiers::Control
                | VirtualKeyModifiers::Menu
                | VirtualKeyModifiers::Windows,
        );
        for key in [
            InputModifiers::SHIFT,
            InputModifiers::CONTROL,
            InputModifiers::ALT,
            InputModifiers::WINDOWS,
        ] {
            assert!(all.contains(key));
        }
        let shift = modifiers(VirtualKeyModifiers::Shift);
        assert!(shift.contains(InputModifiers::SHIFT));
        assert!(!shift.contains(InputModifiers::CONTROL));
        assert!(!shift.contains(InputModifiers::ALT));
        assert!(!modifiers(VirtualKeyModifiers::Menu).contains(InputModifiers::SHIFT));
    }
}
