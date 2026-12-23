//! The keyboard coming into a view from outside it.
//!
//! Windows tells each element between the window and what takes the keyboard, before the
//! keyboard moves, with what held it and what is to take it. A view is entered where what held
//! it stood outside the view and what takes it stands inside: a move from one thing to another
//! inside the view is no coming in.

use std::cell::RefCell;
use std::rc::Rc;

use windows_core::{IInspectable, IUnknown, Interface as _};
use windows_reactor::Setting;

use crate::windows::drawn::{Ui, bindings, element};

/// What a view that is told of the keyboard's coming asks of its element.
#[derive(Clone)]
pub(crate) struct Entered(pub(crate) Rc<dyn Fn()>);

impl PartialEq for Entered {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What a view keeps while it is told.
pub(crate) struct Hearing {
    told: Rc<RefCell<Rc<dyn Fn()>>>,
    _heard: Option<windows_core::EventRevoker>,
}

/// Whether `inner` is `outer` or stands inside it.
fn within(inner: &bindings::DependencyObject, outer: &IUnknown) -> bool {
    let mut at = Some(inner.clone());
    // No window is so deep: a tree that never ends is not walked for ever.
    for _ in 0..512 {
        let Some(here) = at else {
            return false;
        };
        if here.cast::<IUnknown>().is_ok_and(|here| here == *outer) {
            return true;
        }
        at = bindings::VisualTreeHelper::GetParent(&here).ok();
    }
    false
}

impl Setting for Entered {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let view = element(native)?;
        let own: IUnknown = native.cast().ok()?;
        let told = Rc::new(RefCell::new(Rc::clone(&self.0)));
        let shared = Ui::new((own, Rc::clone(&told)));
        let heard = view.GettingFocus(move |_, args| {
            let (Some((own, told)), Some(args)) = (shared.get(), args.as_ref()) else {
                return;
            };
            let comes = args
                .NewFocusedElement()
                .is_ok_and(|takes| within(&takes, own));
            // Nothing held the keyboard before, as when the window comes forward, is outside.
            let from_inside = args
                .OldFocusedElement()
                .is_ok_and(|held| within(&held, own));
            if comes && !from_inside {
                let told = Rc::clone(&told.borrow());
                told();
            }
        });
        let heard = match heard {
            Ok(heard) => Some(heard),
            Err(refused) => {
                crate::windows::told::refused(
                    "a view's hearing of the keyboard's coming",
                    &refused,
                );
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
