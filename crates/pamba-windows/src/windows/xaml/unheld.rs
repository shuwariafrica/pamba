//! The keyboard is never left resting on nothing, whatever lost it.
//!
//! Each way the keyboard leaves what a drawing takes out trusts another to bring it somewhere: a
//! drawing's landing yields to an ask of the program's, an ask to a newer one, and Windows refuses
//! either. Where all of them yield, nothing holds the keyboard, and no key of hers is heard until
//! she presses something. So after each drawing, and as she comes back to the window, it is looked
//! whether anything holds the keyboard, by the rule of [`keep::next`](crate::windows::keep::next).

use std::cell::{Cell, RefCell};
use std::time::Duration;

use windows_core::Interface as _;

use super::bindings::{DependencyObject, FocusManager};
use super::{
    Began, HELD_BACK, LATER, Landing, Left, PROGRAM_ASKS, Rc, WAITING, ask_under_way, ask_waits,
    deck, land, landings, open_popups, root, seen, stands_in_sight,
};
use crate::windows::composed::bindings::{DispatcherQueue, DispatcherQueueTimer, TimeSpan};
use crate::windows::keep::{Next, next};
use crate::windows::told::{Told, now};

/// How long after a drawing, and after a look that found nothing held, the next look is.
const BETWEEN: Duration = Duration::from_millis(100);

/// The timer of the looks, with its hearing.
struct Looks {
    timer: DispatcherQueueTimer,
    _tick: windows_core::EventRevoker,
}

thread_local! {
    static LOOKS: RefCell<Option<Looks>> = const { RefCell::new(None) };
    /// Whether a look is to come.
    static COMES: Cell<bool> = const { Cell::new(false) };
    /// How many looks one after another found nothing held.
    static EMPTY: Cell<u32> = const { Cell::new(0) };
    /// How many times the keyboard has been landed since something last held it.
    static LANDED: Cell<u32> = const { Cell::new(0) };
    /// How many times the window has found the keyboard held by nothing.
    static FOUND: Cell<u64> = const { Cell::new(0) };
}

/// A drawing stands, or she has come back to the window: it is looked soon whether anything holds
/// the keyboard.
pub(crate) fn watch() {
    LANDED.set(0);
    if !COMES.get() {
        EMPTY.set(0);
        again();
    }
}

/// The window goes: no look comes.
pub(super) fn gone() {
    if let Some(looks) = LOOKS.take() {
        let _ = looks.timer.Stop();
    }
    COMES.set(false);
}

fn again() {
    let started = LOOKS.with_borrow_mut(|looks| -> windows_core::Result<()> {
        if looks.is_none() {
            let timer = DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
            timer.SetInterval(TimeSpan {
                Duration: i64::try_from(BETWEEN.as_nanos() / 100).unwrap_or(i64::MAX),
            })?;
            timer.SetIsRepeating(false)?;
            let tick = timer.Tick(|_, _| look())?;
            *looks = Some(Looks { timer, _tick: tick });
        }
        looks.as_ref().map_or(Ok(()), |looks| looks.timer.Start())
    });
    match started {
        Ok(()) => COMES.set(true),
        Err(refused) => {
            crate::windows::told::refused("a look at what holds the keyboard", &refused);
        }
    }
}

fn look() {
    COMES.set(false);
    // Another program has the keyboard, or nothing of this window has held it yet.
    let Some(window) = root().filter(|_| crate::windows::beside::active()) else {
        return;
    };
    let Ok(content) = window.Content() else {
        return;
    };
    let focused = FocusManager::GetFocusedElementWithRoot(&window)
        .and_then(|focused| focused.cast::<DependencyObject>());
    let held = focused.is_ok_and(|focused| {
        content
            .cast::<DependencyObject>()
            .is_ok_and(|content| stands_in_sight(&focused, &content, &open_popups(&window)))
    });
    EMPTY.set(if held { 0 } else { EMPTY.get() + 1 });
    match next(held, coming(), EMPTY.get()) {
        Next::Rest => LANDED.set(0),
        Next::Look => again(),
        Next::Land => {
            EMPTY.set(0);
            let landed = LANDED.replace(LANDED.get() + 1);
            // Where the window begins, else what stands first; and once more by itself what stands
            // first, where the beginning waits for what does not come. Nothing that takes the
            // keyboard stands in a window where that came to nothing too.
            let ways: &[Landing] = match landed {
                0 => landings(None),
                1 => &[Landing::Windows],
                _ => return,
            };
            if landed == 0 {
                FOUND.set(FOUND.get() + 1);
                now(Told::Unheld(FOUND.get()));
            }
            let left = Rc::new(Left {
                content,
                from: None,
                to: None,
                began: Began::default(),
                asked: Cell::new(PROGRAM_ASKS.get()),
            });
            land(&left, ways);
            again();
        }
    }
}

/// Whether something still on its way is to take the keyboard.
fn coming() -> bool {
    ask_waits()
        || ask_under_way()
        || deck::carry_waits()
        || seen::carrying_out()
        || HELD_BACK.with_borrow(Option::is_some)
        || WAITING.with_borrow(Option::is_some)
        || LATER.with_borrow(|later| !later.is_empty())
}
