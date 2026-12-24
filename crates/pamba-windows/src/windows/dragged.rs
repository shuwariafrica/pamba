//! A view she takes hold of and moves: a pointer, a pen or a finger followed from where it went
//! down, by the rule of [`logic::drag`](crate::logic::drag), and the program told as the drag
//! begins, moves and ends.
//!
//! The hand is followed by Windows' own manipulation of the view, which is the same for a mouse,
//! a pen and a finger, and which the view keeps to itself: what holds the view, such as a plan
//! she moves by a drag of its ground, does not move while she moves the view.
//!
//! A finger takes the view only once it has rested on it, by the rule of
//! [`takes`](crate::logic::drag::takes). A finger that moves at once, and two fingers drawn
//! apart, are left to what the view stands in, so a day full of visits is still moved through
//! and made nearer by a finger.
//!
//! A drag is never also a press. A button she can move has its press heard here and not by the
//! engine, and a press Windows raises for a hold that became a drag is not sent on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _, Ref, Result};
use windows_reactor::Setting;

use crate::logic::drag::{Hold, Pointer, SLACK, takes};
use crate::view::Drag;
use crate::windows::drawn::{Ui, bindings, element};
use crate::windows::xaml::agile::boxed;

/// What takes each thing told of a drag.
pub(crate) type Drags = Rc<dyn Fn(Drag)>;

/// What a view that is moved by hand asks of its element.
#[derive(Clone)]
pub(crate) struct Dragged {
    /// Told each thing of a drag.
    pub(crate) told: Drags,
    /// What her press of the view does, where the view is a button that is pressed.
    pub(crate) press: Option<Rc<dyn Fn()>>,
    /// What she carries by the view, where she carries it onto another: the view follows her
    /// hand while she holds it, and where she lets go, what stands there is asked to take it.
    pub(crate) carried: Option<Rc<dyn std::any::Any>>,
}

impl PartialEq for Dragged {
    fn eq(&self, other: &Self) -> bool {
        fn same<T: ?Sized>(one: Option<&Rc<T>>, other: Option<&Rc<T>>) -> bool {
            match (one, other) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
        }
        Rc::ptr_eq(&self.told, &other.told)
            && same(self.press.as_ref(), other.press.as_ref())
            && same(self.carried.as_ref(), other.carried.as_ref())
    }
}

/// What the handlers of one view share.
struct Shared {
    element: bindings::UIElement,
    asked: RefCell<Dragged>,
    /// A drag has ended and what Windows is delivering with its end has not all been heard: a
    /// press raised now is that drag's letting go.
    ended: Cell<bool>,
    /// Where in the view the pointer last went down, from the view's top left corner.
    within: Cell<(f64, f64)>,
    /// Where in the window the pointer last went down.
    down: Cell<(f64, f64)>,
    /// What went down last, and when.
    pressed: Cell<(Pointer, std::time::Instant)>,
    /// Whether the hold under way is the view's or is left to what the view stands in: not yet
    /// known while a finger has neither rested nor moved.
    ours: Cell<Option<bool>>,
    /// Her hold on the view, from the first move after the pointer went down until she lets go.
    hold: Cell<Option<Hold>>,
    /// What a drawing made while she holds the view asks to be told of the next drag.
    next: RefCell<Option<Drags>>,
}

/// What a view keeps while it is moved by hand.
pub(crate) struct Hearing {
    shared: Rc<Shared>,
    pressed: Option<(bindings::RoutedEvent, IInspectable)>,
    _heard: Vec<windows_core::EventRevoker>,
}

impl Drop for Hearing {
    fn drop(&mut self) {
        if let Some((event, handler)) = &self.pressed {
            let _ = self.shared.element.RemoveHandler(event, handler);
        }
    }
}

fn tell(shared: &Shared, drag: Option<Drag>) {
    if let Some(drag) = drag {
        let told = Rc::clone(&shared.asked.borrow().told);
        told(drag);
    }
}

/// How far the hand has come since it took hold, as Windows tells it.
fn come(total: &bindings::ManipulationDelta) -> (f64, f64) {
    (
        f64::from(total.Translation.X),
        f64::from(total.Translation.Y),
    )
}

/// The hand has moved `total` from where it took hold.
fn moved(shared: &Shared, total: (f64, f64)) {
    let mut hold = shared
        .hold
        .get()
        .unwrap_or_else(|| Hold::new(shared.within.get(), (0.0, 0.0)));
    let before = hold.began();
    let [first, then] = hold.moved(total);
    shared.hold.set(Some(hold));
    if !before && hold.began() {
        // The press in the view ends here: a button that loses the pointer has not been pressed.
        let _ = shared.element.ReleasePointerCaptures();
    }
    tell(shared, first);
    tell(shared, then);
    // What she carries follows her hand, drawn over what it passes.
    if hold.began() && shared.asked.borrow().carried.is_some() {
        follow(shared, total);
    }
}

/// Draws the view `by` from where layout put it, without telling layout.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Windows holds a place on the screen as floats"
)]
fn follow(shared: &Shared, by: (f64, f64)) {
    let _ = shared.element.SetTranslation(bindings::Vector3 {
        X: by.0 as f32,
        Y: by.1 as f32,
        Z: 0.0,
    });
}

/// Her hand has let go: a press Windows delivers with that is none, until everything it delivers
/// with it has been heard.
fn ends(shared: &Rc<Shared>) {
    shared.ended.set(true);
    let later = Ui::new(Rc::clone(shared));
    crate::windows::xaml::put(move || {
        if let Some(shared) = later.get() {
            shared.ended.set(false);
            shared.ours.set(Some(true));
        }
    });
}

fn hear(shared: &Rc<Shared>) -> Result<Vec<windows_core::EventRevoker>> {
    let moving = Ui::new(Rc::clone(shared));
    let delta = shared.element.ManipulationDelta(move |_, args| {
        let (Some(shared), Some(args)) = (moving.get(), args.as_ref()) else {
            return;
        };
        let Ok(total) = args.Cumulative() else {
            return;
        };
        let by = come(&total);
        if shared.ours.get().is_none() {
            // Two fingers drawn apart are making what she sees nearer, and are not the view's.
            let view = shared.element.cast();
            if view.is_ok_and(|view| crate::windows::plan::pinched(&view)) {
                shared.ours.set(Some(false));
            } else if by.0.hypot(by.1) > SLACK {
                let (pointer, since) = shared.pressed.get();
                shared.ours.set(Some(takes(pointer, since.elapsed())));
            }
        }
        match shared.ours.get() {
            // Left to what the view stands in, which hears it next.
            Some(false) => {}
            // Hers alone: what holds the view does not move with it.
            Some(true) => {
                let _ = args.SetHandled(true);
                moved(shared, by);
            }
            // Not yet known: nothing moves for it.
            None => {
                let _ = args.SetHandled(true);
            }
        }
    })?;
    let ending = Ui::new(Rc::clone(shared));
    let completed = shared.element.ManipulationCompleted(move |_, args| {
        let (Some(shared), Some(args)) = (ending.get(), args.as_ref()) else {
            return;
        };
        if shared.ours.get() == Some(false) {
            ends(shared);
            return;
        }
        let _ = args.SetHandled(true);
        if let Some(hold) = shared.hold.take() {
            if hold.began() {
                ends(shared);
            }
            let total = args.Cumulative().ok().map(|total| come(&total));
            let carried = shared.asked.borrow().carried.clone();
            if let (true, Some(carried)) = (hold.began(), carried) {
                // It goes back where layout has it, and what stands where she let go is asked
                // to take what it carries.
                follow(shared, (0.0, 0.0));
                let (down, by) = (shared.down.get(), total.unwrap_or((0.0, 0.0)));
                let (at, within) = ((down.0 + by.0, down.1 + by.1), shared.within.get());
                crate::windows::accepting::dropped(
                    &*carried,
                    at,
                    (at.0 - within.0, at.1 - within.1),
                );
            }
            tell(shared, hold.ended(total, true));
            // From here the newest drawing is what is told.
            if let Some(next) = shared.next.take() {
                shared.asked.borrow_mut().told = next;
            }
        }
    })?;
    let mut heard = vec![delta, completed];
    // A button's press, sent on unless it is the letting go of a drag.
    if let Ok(button) = shared.element.cast::<bindings::ButtonBase>() {
        let pressing = Ui::new(Rc::clone(shared));
        heard.push(button.Click(move |_, _| {
            let Some(shared) = pressing.get() else {
                return;
            };
            // What she sees moves with a finger that is not the view's, so it comes up on the view
            // it went down on, and has pressed nothing.
            let passing = shared.ours.get() == Some(false);
            let dragging = shared.hold.get().is_some_and(|hold| hold.began());
            if passing || dragging || shared.ended.get() {
                return;
            }
            let press = shared.asked.borrow().press.clone();
            if let Some(press) = press {
                press();
            }
        })?);
    }
    Ok(heard)
}

/// Hears where in the view each pointer goes down, whether or not something in the view takes
/// the press, as a button does.
fn hear_presses(shared: &Rc<Shared>) -> Result<(bindings::RoutedEvent, IInspectable)> {
    let held = Ui::new(Rc::clone(shared));
    let handler = boxed(bindings::PointerEventHandler::new(
        move |_, args: Ref<'_, bindings::PointerRoutedEventArgs>| {
            if let (Some(shared), Some(args)) = (held.get(), args.as_ref())
                && let Ok(at) = args
                    .GetCurrentPoint(&shared.element)
                    .and_then(|point| point.Position())
            {
                let pointer = match args
                    .Pointer()
                    .and_then(|pointer| pointer.PointerDeviceType())
                {
                    Ok(bindings::PointerDeviceType::Touch) => Pointer::Finger,
                    Ok(bindings::PointerDeviceType::Pen) => Pointer::Pen,
                    _ => Pointer::Mouse,
                };
                shared.pressed.set((pointer, std::time::Instant::now()));
                // A mouse and a pen take the view at once.
                shared
                    .ours
                    .set((pointer != Pointer::Finger).then_some(true));
                shared.within.set((f64::from(at.X), f64::from(at.Y)));
                if let Ok(at) = args
                    .GetCurrentPoint(None)
                    .and_then(|point| point.Position())
                {
                    shared.down.set((f64::from(at.X), f64::from(at.Y)));
                }
                // A hold that never ended, as where Windows took the pointer away untold.
                shared.hold.set(None);
            }
            Ok(())
        },
    ))?;
    let event = bindings::UIElement::PointerPressedEvent()?;
    shared.element.AddHandler(&event, &handler, true)?;
    Ok((event, handler))
}

impl Setting for Dragged {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        let across_and_down = bindings::ManipulationModes(
            bindings::ManipulationModes::TranslateX.0 | bindings::ManipulationModes::TranslateY.0,
        );
        if let Err(refused) = element.SetManipulationMode(across_and_down) {
            crate::windows::told::refused("a view's following of her hand", &refused);
        }
        let shared = Rc::new(Shared {
            element,
            asked: RefCell::new(self.clone()),
            ended: Cell::new(false),
            within: Cell::new((0.0, 0.0)),
            down: Cell::new((0.0, 0.0)),
            pressed: Cell::new((Pointer::Mouse, std::time::Instant::now())),
            ours: Cell::new(Some(true)),
            hold: Cell::new(None),
            next: RefCell::new(None),
        });
        let told = |refused: &windows_core::Error| {
            crate::windows::told::refused("a view's hearing of a drag", refused);
        };
        let heard = hear(&shared).unwrap_or_else(|refused| {
            told(&refused);
            Vec::new()
        });
        let pressed = hear_presses(&shared).map_err(|refused| told(&refused)).ok();
        Some(Hearing {
            shared,
            pressed,
            _heard: heard,
        })
    }

    // The view goes on hearing her through the drawings a drag causes. A drag under way is told
    // to what the drawing she took hold in carried, so that what it reckons from, such as where
    // an edge stood, is what stood as she took hold; the newest drawing is told the next one.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(hearing) = held else {
            return self.apply(native);
        };
        let shared = &hearing.shared;
        shared.asked.borrow_mut().press.clone_from(&self.press);
        shared.asked.borrow_mut().carried.clone_from(&self.carried);
        if shared.hold.get().is_some() {
            shared.next.replace(Some(Rc::clone(&self.told)));
        } else {
            shared.asked.borrow_mut().told = Rc::clone(&self.told);
        }
        Some(hearing)
    }
}
