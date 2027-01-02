//! Whether the window is the one she works in, told at the start and at each change.

use std::cell::RefCell;

use windows_reactor::Callback;

/// What the program was told, and where it asks to be.
struct Front {
    told: Option<bool>,
    asks: Option<Callback<bool>>,
}

impl Front {
    const fn new() -> Self {
        Self {
            told: None,
            asks: None,
        }
    }

    /// Where the program asks to be told, as the drawing in hand has it. One that stops asking and
    /// asks again is told afresh.
    fn asked(&mut self, asks: Option<Callback<bool>>) {
        if asks.is_none() {
            self.told = None;
        }
        self.asks = asks;
    }

    /// Windows says whether she works in the window: whom to tell, where that is news to a
    /// program that asks.
    fn now(&mut self, active: bool) -> Option<Callback<bool>> {
        let asks = self.asks.clone()?;
        (self.told.replace(active) != Some(active)).then_some(asks)
    }
}

thread_local! {
    static FRONT: RefCell<Front> = const { RefCell::new(Front::new()) };
}

pub(crate) fn asks(asks: Option<Callback<bool>>) {
    FRONT.with_borrow_mut(|front| front.asked(asks));
}

/// Tells the program where `active` is not what it was last told.
pub(crate) fn tell(active: bool) {
    if active {
        crate::windows::xaml::unheld::watch();
    }
    // Not borrowed while the program is told: its handler sends a message.
    let due = FRONT.with_borrow_mut(|front| front.now(active));
    if let Some(asks) = due {
        asks.call(active);
    }
}

pub(crate) fn gone() {
    FRONT.with_borrow_mut(|front| *front = Front::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking() -> Callback<bool> {
        Callback::new(|_| ())
    }

    #[test]
    fn a_program_is_told_at_the_start_and_at_each_change_alone() {
        let mut front = Front::new();
        front.asked(Some(asking()));

        assert!(front.now(true).is_some(), "the start was not told");
        front.asked(Some(asking()));
        assert!(
            front.now(true).is_none(),
            "a drawing told again what had not changed"
        );
        assert!(
            front.now(false).is_some(),
            "leaving the window was not told"
        );
    }

    #[test]
    fn a_program_that_asks_later_is_told_how_the_window_stands_then() {
        let mut front = Front::new();
        assert!(front.now(false).is_none());

        front.asked(Some(asking()));
        assert!(front.now(false).is_some(), "asking late was told nothing");
        front.asked(None);
        front.asked(Some(asking()));
        assert!(front.now(false).is_some(), "asking again was told nothing");
    }
}
