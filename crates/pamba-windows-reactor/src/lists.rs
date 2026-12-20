// Pamba's addition: a list view made as an object of Pamba's own, so that a list can be read as a table.
use std::cell::Cell;

use windows_core::{IInspectable, Result};

thread_local! {
    static COMPOSE: Cell<Option<fn() -> Result<IInspectable>>> = const { Cell::new(None) };
}

/// Gives the thread the object each [`ListView`](crate::ListView) it draws is made as: `compose`
/// makes one object deriving from WinUI's `ListView`, and each is a list view in every other way. A
/// thread given none makes WinUI's own.
pub fn compose_lists_with(compose: fn() -> Result<IInspectable>) {
    COMPOSE.set(Some(compose));
}

/// A list view made by the thread's `compose`, or none where the thread was given none.
pub(crate) fn composed() -> Option<Result<IInspectable>> {
    COMPOSE.get().map(|compose| compose())
}
