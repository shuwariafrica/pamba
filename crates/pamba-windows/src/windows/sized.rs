//! The size a view was laid out at, told to the program.
//!
//! Windows raises a change of an element's size once the layout pass that made it has ended.
//! What the program is told is put on the window's queue from there and not said inside the
//! pass's own event: the program's step may draw, and a drawing lays the tree out anew.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _};
use windows_reactor::Setting;

use crate::windows::drawn::{Ui, bindings};

/// What is told a size: its width and its height, in effective pixels.
type Tells = Rc<dyn Fn((f64, f64))>;

/// What a view that is told the size it is drawn at asks of its element.
#[derive(Clone)]
pub(crate) struct DrawnAt(pub(crate) Tells);

impl PartialEq for DrawnAt {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What a view keeps while it is told.
pub(crate) struct Hearing {
    told: Rc<RefCell<Tells>>,
    _heard: Option<windows_core::EventRevoker>,
}

/// Whether two sizes are one to the eye: under half an effective pixel apart each way.
fn same(one: (f64, f64), other: (f64, f64)) -> bool {
    (one.0 - other.0).abs() < 0.5 && (one.1 - other.1).abs() < 0.5
}

impl Setting for DrawnAt {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let framework = native.cast::<bindings::FrameworkElement>().ok()?;
        let told = Rc::new(RefCell::new(Rc::clone(&self.0)));
        // The size the program was last told: one it already holds is not told again.
        let last: Rc<Cell<Option<(f64, f64)>>> = Rc::new(Cell::new(None));
        let shared = Ui::new((framework.clone(), Rc::clone(&told), last));
        let heard = framework.SizeChanged(move |_, _| {
            let Some((framework, told, last)) = shared.get() else {
                return;
            };
            let (Ok(wide), Ok(high)) = (framework.ActualWidth(), framework.ActualHeight()) else {
                return;
            };
            if !(wide.is_finite() && high.is_finite())
                || last.get().is_some_and(|held| same(held, (wide, high)))
            {
                return;
            }
            last.set(Some((wide, high)));
            // Said from the window's queue, with the layout pass behind it; and to whatever
            // the view asks to be told by then, which a later drawing may have changed.
            let later = Ui::new(Rc::clone(told));
            crate::windows::xaml::put(move || {
                if let Some(told) = later.get() {
                    let tells = Rc::clone(&told.borrow());
                    tells((wide, high));
                }
            });
        });
        let heard = match heard {
            Ok(heard) => Some(heard),
            Err(refused) => {
                crate::windows::told::refused("a view's hearing of its size", &refused);
                None
            }
        };
        Some(Hearing {
            told,
            _heard: heard,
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

#[cfg(test)]
mod tests {
    use super::same;

    #[test]
    fn a_size_under_half_a_pixel_from_the_last_is_the_same_size() {
        assert!(same((640.0, 215.2), (640.3, 215.0)));
        assert!(!same((640.0, 215.0), (640.0, 216.0)));
        assert!(!same((640.0, 215.0), (641.0, 215.0)));
    }
}
