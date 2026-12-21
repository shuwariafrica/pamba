use std::cell::Cell;

use windows_core::{HRESULT, IInspectable, Result};

thread_local! {
    static COMPOSE: Cell<Option<fn() -> Result<IInspectable>>> = const { Cell::new(None) };
}

/// `E_NOTIMPL`: no panel was given for a landmark.
const UNGIVEN: HRESULT = HRESULT(0x8000_4001_u32.cast_signed());

/// Gives the thread the panel each [`Landmark`](crate::Landmark) it draws is made as: `compose`
/// makes one object deriving from WinUI's `Panel`, whose automation peer a screen reader finds as
/// the landmark. A landmark drawn on a thread given none is refused as WinUI refuses an element it
/// cannot make.
pub fn compose_landmark_with(compose: fn() -> Result<IInspectable>) {
    COMPOSE.set(Some(compose));
}

pub(crate) fn composed() -> Result<IInspectable> {
    COMPOSE.get().map_or_else(
        || Err(windows_core::Error::from_hresult(UNGIVEN)),
        |compose| compose(),
    )
}
