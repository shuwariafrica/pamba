//! What the drawing of a deck's part gave the window's names, places, keys, copies and documents,
//! kept so that a later drawing that does not make the part anew gives each again, in the order the
//! part gave them, and is told what making the part would tell.

use std::cell::RefCell;
use std::mem;
use std::rc::Rc;

/// One thing a part's drawing gave, to be given again.
pub(crate) type Again = Rc<dyn Fn()>;

thread_local! {
    /// What the parts being made on this thread have given so far, the innermost last.
    static MAKING: RefCell<Vec<Vec<Again>>> = const { RefCell::new(Vec::new()) };
}

/// Whether a part being made keeps what is given now. Where none is, nothing given is kept and
/// nothing is allocated for it.
pub(crate) fn kept() -> bool {
    MAKING.with_borrow(|making| !making.is_empty())
}

/// Keeps `again`, which gives what was given just now, for the part being made.
pub(crate) fn keep(again: impl Fn() + 'static) {
    MAKING.with_borrow_mut(|making| {
        if let Some(part) = making.last_mut() {
            part.push(Rc::new(again));
        }
    });
}

/// Makes a part with `make`, and gives what it made with what its drawing gave. What it gave is
/// also the giving of any part being made around it.
pub(crate) fn making<T>(make: impl FnOnce() -> T) -> (T, Rc<[Again]>) {
    struct Popped;
    impl Drop for Popped {
        fn drop(&mut self) {
            MAKING.with_borrow_mut(|making| {
                making.pop();
            });
        }
    }
    MAKING.with_borrow_mut(|making| making.push(Vec::new()));
    let popped = Popped;
    // Not borrowed while the part is made: its drawing gives, and makes parts of its own.
    let part = make();
    let given: Rc<[Again]> = MAKING
        .with_borrow_mut(|making| {
            let Some(innermost) = making.last_mut() else {
                return Vec::new();
            };
            mem::take(innermost)
        })
        .into();
    drop(popped);
    around(&given);
    (part, given)
}

/// Gives again, in order, what a part's drawing gave, as also the giving of any part being made
/// around it.
pub(crate) fn give_again(given: &[Again]) {
    for again in given {
        again();
    }
    around(given);
}

fn around(given: &[Again]) {
    MAKING.with_borrow_mut(|making| {
        if let Some(part) = making.last_mut() {
            part.extend(given.iter().cloned());
        }
    });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{give_again, keep, kept, making};

    #[test]
    fn what_a_part_gives_is_kept_in_order_and_given_again_in_order() {
        let said = Rc::new(RefCell::new(Vec::new()));
        assert!(!kept(), "something is kept with no part being made");
        let ((), given) = making(|| {
            for word in ["first", "second"] {
                assert!(kept(), "a part being made keeps nothing");
                let said = Rc::clone(&said);
                keep(move || said.borrow_mut().push(word));
            }
        });
        assert!(!kept(), "the part made is still being kept for");
        give_again(&given);
        assert_eq!(*said.borrow(), ["first", "second"]);
    }

    #[test]
    fn what_a_part_inside_another_gives_is_the_outer_parts_giving_too() {
        let said = Rc::new(RefCell::new(Vec::new()));
        let word = |word: &'static str| {
            let said = Rc::clone(&said);
            move || said.borrow_mut().push(word)
        };
        let ((), outer) = making(|| {
            keep(word("before"));
            let ((), inner) = making(|| keep(word("inside")));
            // A part inside, made once and given again in a later making of the outer part.
            give_again(&inner);
            keep(word("after"));
        });
        said.borrow_mut().clear();
        give_again(&outer);
        assert_eq!(*said.borrow(), ["before", "inside", "inside", "after"]);
    }
}
