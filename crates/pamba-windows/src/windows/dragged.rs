//! A view she takes hold of and moves: a pointer, a pen or a finger followed from where it went
//! down, by the rule of [`logic::drag`](crate::logic::drag), and the program told as the drag
//! begins, moves and ends.
//!
//! The pointer is heard whether or not something in the view took its press, so a button she
//! presses is also a thing she moves. Once the press has become a drag, the view takes the
//! pointer for itself, which ends whatever press was under way in it: a drag is never also a
//! press.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _, Ref, Result};
use windows_reactor::Setting;

use crate::logic::drag::Hold;
use crate::view::Drag;
use crate::windows::drawn::{Ui, bindings, element};
use crate::windows::xaml::agile::boxed;

/// What takes each thing told of a drag.
pub(crate) type Drags = Rc<dyn Fn(Drag)>;

/// What a view that is moved by hand asks of its element.
#[derive(Clone)]
pub(crate) struct Dragged(pub(crate) Drags);

impl PartialEq for Dragged {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A pointer held down on the view.
#[derive(Clone, Copy)]
struct Under {
    pointer: u32,
    hold: Hold,
}

/// What the handlers of one view share.
struct Shared {
    element: bindings::UIElement,
    told: RefCell<Drags>,
    under: Cell<Option<Under>>,
    /// The view is letting the pointer go to take it again, which Windows tells as a pointer lost.
    retaking: Cell<bool>,
}

/// What a view keeps while it is moved by hand.
pub(crate) struct Hearing {
    shared: Rc<Shared>,
    handlers: Vec<(bindings::RoutedEvent, IInspectable)>,
}

impl Drop for Hearing {
    fn drop(&mut self) {
        for (event, handler) in &self.handlers {
            let _ = self.shared.element.RemoveHandler(event, handler);
        }
    }
}

/// Where a pointer stands as Windows tells of it.
#[derive(Clone, Copy)]
struct Point {
    pointer: u32,
    /// Its place in the view, from the view's top left corner.
    within: (f64, f64),
    /// Its place in the window.
    window: (f64, f64),
    /// Whether it is down: a mouse's left button, a finger or a pen in contact.
    down: bool,
}

/// Where the pointer of `args` stands.
fn point(shared: &Shared, args: &bindings::PointerRoutedEventArgs) -> Option<Point> {
    let pointer = args.Pointer().ok()?.PointerId().ok()?;
    let inside = args.GetCurrentPoint(&shared.element).ok()?;
    let within = inside.Position().ok()?;
    let window = args.GetCurrentPoint(None).ok()?.Position().ok()?;
    let down = inside
        .Properties()
        .and_then(|properties| properties.IsLeftButtonPressed())
        .unwrap_or(false);
    Some(Point {
        pointer,
        within: (f64::from(within.X), f64::from(within.Y)),
        window: (f64::from(window.X), f64::from(window.Y)),
        down,
    })
}

fn tell(shared: &Shared, drag: Option<Drag>) {
    if let Some(drag) = drag {
        let told = shared.told.borrow().clone();
        told(drag);
    }
}

fn pressed(shared: &Shared, args: &bindings::PointerRoutedEventArgs) {
    let Some(Point {
        pointer,
        within,
        window,
        down: true,
    }) = point(shared, args)
    else {
        return;
    };
    // One pointer moves a view: a second finger put down on it is not followed.
    if shared.under.get().is_some() {
        return;
    }
    shared.under.set(Some(Under {
        pointer,
        hold: Hold::new(within, window),
    }));
    // Held from the press, so that a move that leaves the view is still heard.
    if let Ok(held) = args.Pointer() {
        let _ = shared.element.CapturePointer(&held);
    }
}

fn moved(shared: &Shared, args: &bindings::PointerRoutedEventArgs) {
    let (Some(mut under), Some(now)) = (shared.under.get(), point(shared, args)) else {
        return;
    };
    if under.pointer != now.pointer {
        return;
    }
    let before = under.hold.began();
    let [first, then] = under.hold.moved(now.window);
    shared.under.set(Some(under));
    if !before && under.hold.began() {
        // The press in the view ends here: it lets go of the pointer, which a button takes as
        // its press abandoned, and takes it again for the drag.
        shared.retaking.set(true);
        let _ = shared.element.ReleasePointerCaptures();
        shared.retaking.set(false);
        if let Ok(held) = args.Pointer() {
            let _ = shared.element.CapturePointer(&held);
        }
    }
    tell(shared, first);
    tell(shared, then);
    if under.hold.began() {
        let _ = args.SetHandled(true);
    }
}

fn ended(shared: &Shared, args: &bindings::PointerRoutedEventArgs, let_go: bool) {
    if shared.retaking.get() {
        return;
    }
    let Some(under) = shared.under.get() else {
        return;
    };
    let at = point(shared, args);
    if at.is_some_and(|at| at.pointer != under.pointer) {
        return;
    }
    shared.under.set(None);
    let dragged = under.hold.began();
    if let (true, Ok(held)) = (let_go, args.Pointer()) {
        let _ = shared.element.ReleasePointerCapture(&held);
    }
    tell(shared, under.hold.ended(at.map(|at| at.window), let_go));
    if dragged {
        let _ = args.SetHandled(true);
    }
}

fn hear(shared: &Rc<Shared>) -> Result<Vec<(bindings::RoutedEvent, IInspectable)>> {
    let handler = |act: fn(&Shared, &bindings::PointerRoutedEventArgs)| {
        let held = Ui::new(Rc::clone(shared));
        boxed(bindings::PointerEventHandler::new(
            move |_, args: Ref<'_, bindings::PointerRoutedEventArgs>| {
                if let (Some(shared), Some(args)) = (held.get(), args.as_ref()) {
                    act(shared, args);
                }
                Ok(())
            },
        ))
    };
    let wanted = [
        (
            bindings::UIElement::PointerPressedEvent()?,
            handler(pressed)?,
        ),
        (bindings::UIElement::PointerMovedEvent()?, handler(moved)?),
        (
            bindings::UIElement::PointerReleasedEvent()?,
            handler(|shared, args| ended(shared, args, true))?,
        ),
        (
            bindings::UIElement::PointerCanceledEvent()?,
            handler(|shared, args| ended(shared, args, false))?,
        ),
        (
            bindings::UIElement::PointerCaptureLostEvent()?,
            handler(|shared, args| ended(shared, args, false))?,
        ),
    ];
    let mut heard = Vec::with_capacity(wanted.len());
    for (event, handler) in wanted {
        // Heard where something inside took the press too.
        shared.element.AddHandler(&event, &handler, true)?;
        heard.push((event, handler));
    }
    Ok(heard)
}

impl Setting for Dragged {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        // A finger's drag on the view is the view's, and moves nothing that holds the view.
        let _ = element.SetManipulationMode(bindings::ManipulationModes::None);
        let shared = Rc::new(Shared {
            element,
            told: RefCell::new(Rc::clone(&self.0)),
            under: Cell::new(None),
            retaking: Cell::new(false),
        });
        let handlers = match hear(&shared) {
            Ok(handlers) => handlers,
            Err(refused) => {
                crate::windows::told::refused("a view's hearing of a drag", &refused);
                Vec::new()
            }
        };
        Some(Hearing { shared, handlers })
    }

    // The view goes on hearing her: only what is told is given anew, so a drag under way goes on
    // through the drawings it causes.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(hearing) = held else {
            return self.apply(native);
        };
        hearing.shared.told.replace(Rc::clone(&self.0));
        Some(hearing)
    }
}
