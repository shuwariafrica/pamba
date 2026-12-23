//! A wheel turned or tilted over an element.

use std::cell::Cell;
use std::rc::Rc;

use windows_reactor::{
    Border, Callback, Component, ComponentContext, InputModifiers, IntoPayloadCallback, View,
    ViewContext,
};

use crate::windows::xaml;

/// A wheel turned or tilted over an element: a mouse's wheel, or a precision touchpad's pan where
/// Windows makes wheel turns of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Wheel {
    /// How far it turned, in Windows' wheel units, 120 to one notch of a wheel: away from her or
    /// to the right is above nought. A precision touchpad gives as little as 1 at a time, so a
    /// step that stands for a notch is taken once the turns add up to 120.
    pub delta: i32,
    /// Whether it turned sideways: a wheel tilted, or a touchpad's sideways pan. Shift with an
    /// upright wheel is upright here, its `modifiers` holding Shift.
    pub horizontal: bool,
    /// Shift, Ctrl, Alt and the Windows key, as held when it turned.
    pub modifiers: InputModifiers,
}

/// `child`, with each wheel turned over it told to `heard`, after the controls inside have heard it
/// and whether or not one of them took it. The turn goes on to whatever holds the element. It is
/// heard only where `child` takes the pointer: an element with no background takes it over its
/// content alone, so an area meant to hear the wheel across its whole room is given one.
pub fn wheeled(child: impl Into<View>, heard: impl IntoPayloadCallback<Wheel>) -> Wheeled {
    Wheeled {
        child: child.into(),
        heard: heard.into_payload_callback(),
    }
}

/// What [`wheeled`] gives: an element that tells each wheel turned over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wheeled {
    child: View,
    heard: Callback<Wheel>,
}

impl From<Wheeled> for View {
    fn from(wheeled: Wheeled) -> Self {
        View::component::<Heard>(wheeled)
    }
}

thread_local! {
    static HEARD: Cell<u64> = const { Cell::new(0) };
}

/// The element as drawn: a border the layer finds by its own tag.
struct Heard {
    tag: Rc<str>,
}

impl Drop for Heard {
    fn drop(&mut self) {
        xaml::wheel::forget(&self.tag);
    }
}

impl Component for Heard {
    type Input = Wheeled;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = HEARD.get();
        HEARD.set(number.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-wheel-{number}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, heard) = (Rc::clone(&self.tag), input.heard.clone());
        // Once the drawing stands; again whenever the program gives another callback.
        context.use_effect(
            "pamba-windows: a wheel heard",
            input.heard.clone(),
            move || {
                xaml::wheel::hear(&tag, heard);
                None
            },
        );
        Border::new()
            .automation_id(&*self.tag)
            .content(input.child.clone())
            .into()
    }
}
