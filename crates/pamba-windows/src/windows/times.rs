//! What each drawing cost, told to the program that asks: see [`Cost`](crate::Cost).

use std::cell::{Cell, RefCell};
use std::time::Duration;

use crate::Cost;
use crate::app::Costs;

thread_local! {
    /// What is told each drawing's cost, where the program asked.
    static TOLD: RefCell<Option<Costs>> = const { RefCell::new(None) };
    /// The cost of the drawing under way, as far as it has come.
    static NOW: Cell<Cost> = const { Cell::new(Cost::NONE) };
}

/// From now each drawing's cost is told to `told`. Whether anything is told.
pub(crate) fn asked(told: Option<Costs>) -> bool {
    let asked = told.is_some();
    if asked {
        windows_reactor::on_planned(|_, took| add(|cost| cost.comparing += took));
        windows_reactor::on_applied(written);
        // Where the environment names a file as `PAMBA_COST_WRITTEN`, each drawing's changes are
        // written to it by kind before they go to Windows: what a window writes while nothing
        // in it changes is found there.
        if std::env::var_os("PAMBA_COST_WRITTEN").is_some() {
            windows_reactor::on_written_as(|said| {
                let Some(file) = std::env::var_os("PAMBA_COST_WRITTEN") else {
                    return;
                };
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(file)
                {
                    use std::io::Write as _;
                    let _ = writeln!(file, "{said}");
                }
            });
        }
    }
    TOLD.set(told);
    asked
}

/// Adds to the cost of the drawing under way.
fn add(to: impl FnOnce(&mut Cost)) {
    let mut cost = NOW.get();
    to(&mut cost);
    NOW.set(cost);
}

/// The program's own drawing took `took`.
pub(crate) fn drew(took: Duration) {
    add(|cost| cost.view += took);
}

/// Making that drawing what the engine compares took `took`.
pub(crate) fn lowered(took: Duration) {
    add(|cost| cost.lowering += took);
}

/// A plan's laying out took `took`.
pub(crate) fn laid_out(took: Duration) {
    add(|cost| cost.plans += took);
}

/// A drawing was written to Windows in `changes` changes, which took `took`: the drawing is
/// whole, and its cost is told.
fn written(changes: usize, took: Duration) {
    add(|cost| {
        cost.writing += took;
        cost.changes += changes;
    });
    let cost = NOW.replace(Cost::NONE);
    // Not borrowed while it runs: what is told may ask the window for something.
    let told = TOLD.with_borrow(Clone::clone);
    if let Some(told) = told {
        told(&cost);
    }
}
