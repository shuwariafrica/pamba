//! A view she takes hold of and moves: a pointer, a pen or a finger followed from where it went
//! down, by the rule of [`logic::drag`](crate::logic::drag), and the program told as the drag
//! begins, moves and ends.
//!
//! A mouse and a pen are followed by their own moves, with the pointer kept by the view from
//! its press until it is let go. A finger is followed by Windows' own manipulation of the view,
//! which the view keeps to itself: what holds the view, such as a plan she moves by a drag of
//! its ground, does not move while she moves the view. The two are kept apart because a
//! manipulation takes the pointer from everything else in the window, the compositor's own
//! knowledge of where it stands included, and what she carries by a mouse or a pen is moved by
//! the compositor from that knowledge.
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
use crate::windows::composed::held::Fate;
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
    /// The view in her hand, while she carries it.
    hand: RefCell<Option<crate::windows::composed::held::Held>>,
    /// The mouse or the pen that went down on the view and has not been let go, which is
    /// followed by its own moves.
    followed: RefCell<Option<bindings::Pointer>>,
    /// The view is giving up a button's own keeping of the pointer for its own: the loss
    /// Windows tells of is no end of her hold.
    taking: Cell<bool>,
}

/// What a view keeps while it is moved by hand.
pub(crate) struct Hearing {
    shared: Rc<Shared>,
    pointers: Vec<(bindings::RoutedEvent, IInspectable)>,
    _heard: Vec<windows_core::EventRevoker>,
}

impl Drop for Hearing {
    fn drop(&mut self) {
        for (event, handler) in &self.pointers {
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
        // A mouse or a pen is the view's own to follow from here.
        shared.taking.set(true);
        let _ = shared.element.ReleasePointerCaptures();
        if let Some(pointer) = shared.followed.borrow().as_ref() {
            let _ = shared.element.CapturePointer(pointer);
        }
        shared.taking.set(false);
    }
    tell(shared, first);
    tell(shared, then);
    // What she carries is in her hand: a picture of it over everything else, which Windows
    // moves with her pointer by itself.
    if hold.began() && shared.asked.borrow().carried.is_some() {
        let down = shared.down.get();
        let pointer = (down.0 + total.0, down.1 + total.1);
        let mut hand = shared.hand.borrow_mut();
        if let Some(carried) = hand.as_ref() {
            carried.moved(pointer);
        } else {
            // Windows gives its compositor a mouse and a pen to follow, and not a finger.
            let follows = shared.pressed.get().0 != Pointer::Finger;
            let taken = windows_core::Interface::cast::<IInspectable>(&shared.element).and_then(
                |element| {
                    crate::windows::composed::held::Held::take(
                        &element,
                        shared.within.get(),
                        pointer,
                        follows,
                    )
                },
            );
            match taken {
                Ok(taken) => *hand = Some(taken),
                Err(refused) => {
                    crate::windows::told::refused("a view taken in her hand", &refused);
                }
            }
        }
        // The place under her hand is asked what it makes of the thing, and its answer is
        // shown before she lets go: where it would stand, or why not here.
        let carried = shared.asked.borrow().carried.clone();
        if let (Some(carried), Some(in_hand)) = (carried, hand.as_ref()) {
            let within = shared.within.get();
            let over = crate::windows::accepting::over(
                &*carried,
                pointer,
                (pointer.0 - within.0, pointer.1 - within.1),
            );
            in_hand.answer(over.as_ref(), pointer);
        }
    }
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

/// Her hold on the view has ended, `total` from where she took hold: let go where `landed`,
/// and taken from her by Windows where not.
fn let_go(shared: &Rc<Shared>, total: Option<(f64, f64)>, landed: bool) {
    let Some(hold) = shared.hold.take() else {
        return;
    };
    if hold.began() {
        ends(shared);
    }
    let carried = shared.asked.borrow().carried.clone();
    if let (true, Some(carried)) = (hold.began(), carried) {
        // What stands where she let go is asked to take what it carries, and the picture in
        // her hand goes where that takes it, or back.
        let (down, by) = (shared.down.get(), total.unwrap_or((0.0, 0.0)));
        let (at, within) = ((down.0 + by.0, down.1 + by.1), shared.within.get());
        let over = landed
            .then(|| {
                crate::windows::accepting::over(&*carried, at, (at.0 - within.0, at.1 - within.1))
            })
            .flatten();
        // Where the place said the thing will stand, the picture travels into that place.
        let lands = over
            .as_ref()
            .filter(|over| over.placed && !over.refused)
            .map(|over| (over.room.0, over.room.1));
        let took = over.is_some_and(crate::windows::accepting::Over::taken);
        let fate = match (took, lands) {
            (true, Some(corner)) => Fate::Lands(corner),
            (true, None) => Fate::Taken,
            (false, _) => Fate::Back,
        };
        let in_hand = shared.hand.borrow_mut().take();
        if let Some(in_hand) = in_hand {
            in_hand.let_go(at, fate);
        }
    }
    tell(shared, hold.ended(total, landed));
    // From here the newest drawing is what is told.
    if let Some(next) = shared.next.take() {
        shared.asked.borrow_mut().told = next;
    }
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
        let total = args.Cumulative().ok().map(|total| come(&total));
        let_go(shared, total, true);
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
                // Heard here and not by the window's root, it is told to the window as a
                // press on a thing of its own, so that it is judged as any other press is:
                // against the press before it, and for the one after.
                let thing = shared
                    .element
                    .cast::<windows_core::IUnknown>()
                    .map_or(0, |unknown| unknown.as_raw() as u64);
                crate::windows::xaml::pressed_drawn(thing, shared.down.get(), || press());
            }
        })?);
    }
    Ok(heard)
}

/// Where a pointer stands in the window, as Windows tells of it.
fn in_window(args: &bindings::PointerRoutedEventArgs) -> Option<(f64, f64)> {
    let at = args
        .GetCurrentPoint(None)
        .and_then(|point| point.Position())
        .ok()?;
    Some((f64::from(at.X), f64::from(at.Y)))
}

/// Whether `args` tells of the mouse or the pen the view follows.
fn of_followed(shared: &Shared, args: &bindings::PointerRoutedEventArgs) -> bool {
    let told = args.Pointer().and_then(|pointer| pointer.PointerId());
    let held = shared
        .followed
        .borrow()
        .as_ref()
        .map(bindings::Pointer::PointerId);
    matches!((told, held), (Ok(told), Some(Ok(held))) if told == held)
}

/// A handler of a pointer's event on the view, heard whether or not something in the view
/// takes the event, as a button does.
fn on_pointer(
    shared: &Rc<Shared>,
    event: bindings::RoutedEvent,
    does: fn(&Rc<Shared>, &bindings::PointerRoutedEventArgs),
) -> Result<(bindings::RoutedEvent, IInspectable)> {
    let held = Ui::new(Rc::clone(shared));
    let handler = boxed(bindings::PointerEventHandler::new(
        move |_, args: Ref<'_, bindings::PointerRoutedEventArgs>| {
            if let (Some(shared), Some(args)) = (held.get(), args.as_ref()) {
                does(shared, args);
            }
            Ok(())
        },
    ))?;
    shared.element.AddHandler(&event, &handler, true)?;
    Ok((event, handler))
}

/// A pointer has gone down in the view.
fn went_down(shared: &Rc<Shared>, args: &bindings::PointerRoutedEventArgs) {
    let Ok(at) = args
        .GetCurrentPoint(&shared.element)
        .and_then(|point| point.Position())
    else {
        return;
    };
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
    if let Some(at) = in_window(args) {
        shared.down.set(at);
        // A thing of a scene is held where the scene draws it, which Windows does not know:
        // at the same share of its own width and height as of the room it takes on the glass.
        if let Ok(size) = shared.element.ActualSize() {
            let own = (f64::from(size.X), f64::from(size.Y));
            let room = crate::windows::composed::stage::on_glass(&shared.element, own);
            if let Some((left, top, wide, high)) = room
                && wide > 0.0
                && high > 0.0
            {
                shared.within.set((
                    ((at.0 - left) / wide).clamp(0.0, 1.0) * own.0,
                    ((at.1 - top) / high).clamp(0.0, 1.0) * own.1,
                ));
            }
        }
    }
    // A hold that never ended, as where Windows took the pointer away untold.
    shared.hold.set(None);
    shared.hand.borrow_mut().take();
    // A finger is followed by Windows' manipulation, which knows a rest from a move and one
    // finger from two. A mouse and a pen are followed by their own moves, and kept by the
    // view from here so that a move past its edge is still heard.
    let by_finger = pointer == Pointer::Finger;
    let mode = if by_finger {
        bindings::ManipulationModes(
            bindings::ManipulationModes::TranslateX.0 | bindings::ManipulationModes::TranslateY.0,
        )
    } else {
        // No manipulation at all: left to Windows' own, what the view stands in would take
        // the pointer for its own moving.
        bindings::ManipulationModes::None
    };
    let _ = shared.element.SetManipulationMode(mode);
    let followed = args.Pointer().ok().filter(|_| !by_finger);
    if let Some(pointer) = &followed {
        let _ = shared.element.CapturePointer(pointer);
    }
    *shared.followed.borrow_mut() = followed;
}

/// A mouse or a pen the view follows has been let go at `args`.
fn released(shared: &Rc<Shared>, args: &bindings::PointerRoutedEventArgs) {
    let down = shared.down.get();
    let total = in_window(args).map(|at| (at.0 - down.0, at.1 - down.1));
    let followed = shared.followed.borrow_mut().take();
    let_go(shared, total, true);
    if let Some(pointer) = followed {
        let _ = shared.element.ReleasePointerCapture(&pointer);
    }
}

/// The view no longer keeps the pointer it follows. Windows tells of that first when she lets
/// go over a button, which gives the pointer up before the release is told: a pointer that is
/// no longer down has been let go. One that is still down was taken away, as where another
/// window came in front.
fn lost(shared: &Rc<Shared>, args: &bindings::PointerRoutedEventArgs) {
    if shared.taking.get() || !of_followed(shared, args) {
        return;
    }
    let still_down = args
        .GetCurrentPoint(None)
        .and_then(|point| point.Properties())
        .and_then(|properties| properties.IsLeftButtonPressed())
        .unwrap_or(false);
    if still_down {
        shared.followed.borrow_mut().take();
        let_go(shared, None, false);
    } else {
        released(shared, args);
    }
}

/// Hears the pointers that go down in the view, and the moves and the letting go of a mouse
/// and a pen.
fn hear_pointers(shared: &Rc<Shared>) -> Result<Vec<(bindings::RoutedEvent, IInspectable)>> {
    let pressed = on_pointer(
        shared,
        bindings::UIElement::PointerPressedEvent()?,
        went_down,
    )?;
    let moved_on = on_pointer(
        shared,
        bindings::UIElement::PointerMovedEvent()?,
        |shared, args| {
            if !of_followed(shared, args) {
                return;
            }
            let (Some(at), down) = (in_window(args), shared.down.get()) else {
                return;
            };
            moved(shared, (at.0 - down.0, at.1 - down.1));
        },
    )?;
    let let_go_of = on_pointer(
        shared,
        bindings::UIElement::PointerReleasedEvent()?,
        |shared, args| {
            if of_followed(shared, args) {
                released(shared, args);
            }
        },
    )?;
    let cancelled = on_pointer(shared, bindings::UIElement::PointerCanceledEvent()?, lost)?;
    let taken = on_pointer(
        shared,
        bindings::UIElement::PointerCaptureLostEvent()?,
        lost,
    )?;
    Ok(vec![pressed, moved_on, let_go_of, cancelled, taken])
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
            hand: RefCell::new(None),
            followed: RefCell::new(None),
            taking: Cell::new(false),
        });
        let told = |refused: &windows_core::Error| {
            crate::windows::told::refused("a view's hearing of a drag", refused);
        };
        let heard = hear(&shared).unwrap_or_else(|refused| {
            told(&refused);
            Vec::new()
        });
        let pointers = hear_pointers(&shared).unwrap_or_else(|refused| {
            told(&refused);
            Vec::new()
        });
        Some(Hearing {
            shared,
            pointers,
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
