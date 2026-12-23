//! Keys a view answers while the keyboard stands on it or on something inside it.
//!
//! A key is heard as it rises from what holds the keyboard, so what a control does with a key of
//! its own, as a button with Enter, is done and not answered twice. A key held down answers again
//! at each repeat: an arrow that moves a thing goes on moving it.

use std::cell::RefCell;
use std::rc::Rc;

use windows_core::IInspectable;
use windows_reactor::Setting;

use crate::view::Shortcut;
use crate::windows::drawn::{Ui, bindings, element};

/// Windows' numbers of the keys held with another.
const SHIFT: i32 = 16;
const CONTROL: i32 = 17;
const ALT: i32 = 18;

/// The keys a view answers, each with what is done when she strikes it.
pub(crate) type Answers = Rc<[(Shortcut, Rc<dyn Fn()>)]>;

/// What a view that answers keys asks of its element.
#[derive(Clone)]
pub(crate) struct Struck(pub(crate) Answers);

impl PartialEq for Struck {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What a view keeps while it answers keys.
pub(crate) struct Hearing {
    answers: Rc<RefCell<Answers>>,
    _heard: Option<windows_core::EventRevoker>,
}

fn held(key: i32) -> bool {
    bindings::InputKeyboardSource::GetKeyStateForCurrentThread(bindings::VirtualKey(key))
        .is_ok_and(|state| state.0 & bindings::CoreVirtualKeyStates::Down.0 != 0)
}

impl Setting for Struck {
    type Held = Option<Hearing>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let element = element(native)?;
        let answers = Rc::new(RefCell::new(Rc::clone(&self.0)));
        let shared = Ui::new(Rc::clone(&answers));
        let heard = element.KeyDown(move |_, key| {
            let (Some(answers), Some(key)) = (shared.get(), key.as_ref()) else {
                return;
            };
            let Ok(struck) = key.Key() else {
                return;
            };
            let code = u32::try_from(struck.0).ok();
            let answer = answers
                .borrow()
                .iter()
                .find(|(shortcut, _)| {
                    shortcut.key.code() == code
                        && shortcut.ctrl == held(CONTROL)
                        && shortcut.shift == held(SHIFT)
                        && shortcut.alt == held(ALT)
                })
                .map(|(_, answer)| Rc::clone(answer));
            if let Some(answer) = answer {
                let _ = key.SetHandled(true);
                answer();
            }
        });
        let heard = match heard {
            Ok(heard) => Some(heard),
            Err(refused) => {
                crate::windows::told::refused("a view's hearing of its keys", &refused);
                None
            }
        };
        Some(Hearing {
            answers,
            _heard: heard,
        })
    }

    // The view goes on hearing: only the keys and what each does are given anew.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(hearing) = held else {
            return self.apply(native);
        };
        hearing.answers.replace(Rc::clone(&self.0));
        Some(hearing)
    }
}
