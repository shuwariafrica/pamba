//! Words that follow something by themselves: a number they run to, a time they tell.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{HSTRING, IInspectable, Interface as _};
use windows_reactor::Setting;

use crate::view::live::Follows;
use crate::windows::composed::bindings as b;
use crate::windows::composed::moving::Travel;
use crate::windows::pulse::{self, Moves, Way};

/// What a drawing asks of words that follow something.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Following {
    pub(crate) follows: Follows,
    /// The words the drawing came to, which it is told apart from another by.
    pub(crate) words: Box<str>,
    /// How a figure runs to a new one; none where it stands there at once.
    pub(crate) travel: Option<Travel>,
}

/// Words following something in their element.
pub(crate) struct Written {
    block: b::TextBlock,
    follows: RefCell<Follows>,
    /// The words that stand in the element.
    stands: RefCell<Box<str>>,
    /// The number the words show, and the way they are on from one to another.
    shows: Cell<f64>,
    way: Cell<Option<(Way, f64, f64)>>,
}

impl Written {
    fn write(&self, words: String) {
        if *words != **self.stands.borrow() {
            let _ = self.block.SetText(&HSTRING::from(words.as_str()));
            *self.stands.borrow_mut() = words.into();
        }
    }
}

impl Moves for Written {
    fn step(&self) -> bool {
        let follows = self.follows.borrow().clone();
        match follows {
            Follows::Figure(_, write) => {
                let Some((way, from, to)) = self.way.get() else {
                    return false;
                };
                let (share, over) = way.share();
                let now = if over { to } else { from + (to - from) * share };
                self.shows.set(now);
                self.write(write(now));
                if over {
                    self.way.set(None);
                }
                !over
            }
            Follows::Since(..) | Follows::Until(..) => {
                self.write(follows.words());
                true
            }
        }
    }
}

impl Setting for Following {
    type Held = Option<Rc<Written>>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let block: b::TextBlock = native.cast().ok()?;
        let shows = match &self.follows {
            Follows::Figure(value, _) => *value,
            Follows::Since(..) | Follows::Until(..) => 0.0,
        };
        let written = Rc::new(Written {
            block,
            follows: RefCell::new(self.follows.clone()),
            stands: RefCell::new(self.words.clone()),
            shows: Cell::new(shows),
            way: Cell::new(None),
        });
        if !matches!(self.follows, Follows::Figure(..)) {
            pulse::beat(&written);
        }
        Some(written)
    }

    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(written) = held else {
            return self.apply(native);
        };
        *written.follows.borrow_mut() = self.follows.clone();
        // The drawing may have written its own words over those that stood.
        written.stands.borrow_mut().clone_from(&self.words);
        match &self.follows {
            Follows::Figure(value, write) => {
                let from = written.shows.get();
                let runs = value.is_finite() && from.is_finite() && (value - from).abs() > 0.0;
                if let Some(how) = self.travel.filter(|_| runs) {
                    written
                        .way
                        .set(Some((Way::begins(how.lasts, how.gait), from, *value)));
                    // It sets out from the figure she sees, and not from the new one.
                    written.write(write(from));
                    pulse::run(&written);
                } else {
                    written.way.set(None);
                    written.shows.set(*value);
                }
            }
            Follows::Since(..) | Follows::Until(..) => {
                written.way.set(None);
                pulse::beat(&written);
            }
        }
        Some(written)
    }
}
