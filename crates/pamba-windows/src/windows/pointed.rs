//! A mouse or a pen over a view, told to the program.
//!
//! Windows tells an element when a pointer comes over it or anything it holds, and when the
//! pointer is over none of it any more: moving from one thing to another inside the element
//! is neither. A finger's coming is a press and no rest, and is left out: it would tell the
//! program that she points at a thing at the moment she presses it, and never that she left.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::IInspectable;
use windows_reactor::Setting;

use crate::windows::drawn::{Ui, bindings, element};

/// What is told that the pointer is over the view, or no longer is.
type Tells = Rc<dyn Fn(bool)>;

/// What a view that is told of a pointer over it asks of its element.
#[derive(Clone)]
pub(crate) struct Pointed(pub(crate) Tells);

impl PartialEq for Pointed {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What a view keeps while it is told.
pub(crate) struct Hearing {
    told: Rc<RefCell<Tells>>,
    _came: Option<windows_core::EventRevoker>,
    _left: Option<windows_core::EventRevoker>,
}

/// Whether what `args` tells of is a mouse or a pen: a finger is neither.
fn rests(args: Option<&bindings::PointerRoutedEventArgs>) -> bool {
    args.and_then(|args| args.Pointer().ok())
        .and_then(|pointer| pointer.PointerDeviceType().ok())
        .is_some_and(|device| device != bindings::PointerDeviceType::Touch)
}

impl Setting for Pointed {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let view = element(native)?;
        let told = Rc::new(RefCell::new(Rc::clone(&self.0)));
        // Whether the program was last told that the pointer is over it: each is said once.
        let over: Rc<Cell<bool>> = Rc::new(Cell::new(false));
        let tell = |comes: bool| {
            let shared = Ui::new((Rc::clone(&told), Rc::clone(&over)));
            move |_: windows_core::Ref<'_, IInspectable>,
                  args: windows_core::Ref<'_, bindings::PointerRoutedEventArgs>| {
                let Some((told, over)) = shared.get() else {
                    return;
                };
                // A pointer that leaves is told whatever it is: only what came was sifted.
                if (comes && !rests(args.as_ref())) || over.get() == comes {
                    return;
                }
                over.set(comes);
                let told = Rc::clone(&told.borrow());
                told(comes);
            }
        };
        let heard = |heard: windows_core::Result<windows_core::EventRevoker>,
                     what: &'static str| {
            match heard {
                Ok(heard) => Some(heard),
                Err(refused) => {
                    crate::windows::told::refused(what, &refused);
                    None
                }
            }
        };
        let came = heard(
            view.PointerEntered(tell(true)),
            "a view's hearing of a pointer coming over it",
        );
        let left = heard(
            view.PointerExited(tell(false)),
            "a view's hearing of a pointer leaving it",
        );
        Some(Hearing {
            told,
            _came: came,
            _left: left,
        })
    }

    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(hearing) = held else {
            return self.apply(native);
        };
        hearing.told.replace(Rc::clone(&self.0));
        Some(hearing)
    }
}
