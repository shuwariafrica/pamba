//! A field that offers what she may mean: Windows' own box for it, told which offer she takes and
//! what she submits.
//!
//! Windows tells the box's text from a timer of its own, some time after her last key, and tells
//! her Enter at once. So what she submits is told with the text as it stands at her Enter, before
//! the submitting itself: the program never takes an Enter ahead of the letters before it. An
//! offer the arrows stand on is not written into the box, so what the program is told she typed
//! is only what she typed.

use std::cell::RefCell;
use std::rc::Rc;

use windows_core::{HSTRING, IInspectable, Interface as _};
use windows_reactor::Setting;
use windows_reference::IReference;

use crate::windows::drawn::{Ui, bindings};

/// What a field that offers asks of its box.
#[derive(Clone)]
pub(crate) struct Offering {
    /// The words of each offer, in the order shown.
    pub(crate) offers: Rc<[Box<str>]>,
    /// Told the place of the offer she took.
    pub(crate) took: Option<Rc<dyn Fn(usize)>>,
    /// Told the text she submitted by Enter with the arrows on no offer.
    pub(crate) submitted: Option<Rc<dyn Fn(String)>>,
}

impl PartialEq for Offering {
    fn eq(&self, other: &Self) -> bool {
        fn same<T: ?Sized>(one: Option<&Rc<T>>, other: Option<&Rc<T>>) -> bool {
            match (one, other) {
                (Some(one), Some(other)) => Rc::ptr_eq(one, other),
                (None, None) => true,
                _ => false,
            }
        }
        self.offers == other.offers
            && same(self.took.as_ref(), other.took.as_ref())
            && same(self.submitted.as_ref(), other.submitted.as_ref())
    }
}

/// What a box keeps while it offers.
pub(crate) struct Hearing {
    asked: Rc<RefCell<Offering>>,
    _heard: Option<windows_core::EventRevoker>,
}

impl Setting for Offering {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let field: bindings::AutoSuggestBox = native.cast().ok()?;
        let _ = field.SetUpdateTextOnSelect(false);
        let asked = Rc::new(RefCell::new(self.clone()));
        let shared = Ui::new(Rc::clone(&asked));
        let heard = field.QuerySubmitted(move |_, args| {
            let (Some(asked), Some(args)) = (shared.get(), args.as_ref()) else {
                return;
            };
            let asked = asked.borrow().clone();
            let chosen = args
                .ChosenSuggestion()
                .and_then(|chosen| chosen.cast::<IReference<HSTRING>>())
                .and_then(|chosen| chosen.Value())
                .map(|chosen| chosen.to_string_lossy());
            match chosen {
                Ok(chosen) => {
                    let at = asked.offers.iter().position(|words| **words == *chosen);
                    if let (Some(at), Some(took)) = (at, &asked.took) {
                        took(at);
                    }
                }
                Err(_) => {
                    if let (Ok(text), Some(submitted)) = (args.QueryText(), &asked.submitted) {
                        submitted(text.to_string_lossy());
                    }
                }
            }
        });
        let heard = match heard {
            Ok(heard) => Some(heard),
            Err(refused) => {
                crate::windows::told::refused("a field's hearing of the offer she takes", &refused);
                None
            }
        };
        Some(Hearing {
            asked,
            _heard: heard,
        })
    }

    // The box goes on hearing: only the offers and what is told are given anew.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(hearing) = held else {
            return self.apply(native);
        };
        hearing.asked.replace(self.clone());
        Some(hearing)
    }
}
