//! A Windows program, written as what stands in its window and what it does.
//!
//! *This front page is rewritten as the redesign stands: the vocabulary of `old` is being replaced.*

#![deny(unsafe_code)]
#![cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "a view holds how it is drawn, which only the Windows side reads"
    )
)]

mod app;
mod ask;
#[doc(hidden)]
pub mod logic;
mod outline;
pub mod test;
pub mod view;
mod window;
#[cfg(windows)]
mod windows;

/// The drawing vocabulary this crate had before its own: Microsoft's `windows-reactor`, given
/// again whole. It goes once every program has moved to the crate's own.
#[cfg(windows)]
pub mod old {
    pub use crate::windows::*;

    /// A drawing in the old vocabulary, as a view of the crate's own: what lets a program move to
    /// the new vocabulary a part at a time. What the old drawing sends, it sends as it did.
    pub fn in_view<M>(old: impl Into<ui::View>) -> crate::view::View<M> {
        crate::view::View::of(crate::view::Kind::Old(Box::new(old.into())))
    }

    /// A view of the crate's own, as a drawing in the old vocabulary: its messages go where
    /// `messages` sends them.
    pub fn from_view<M: 'static>(
        view: impl Into<crate::view::View<M>>,
        messages: &Messages<M>,
    ) -> ui::View {
        let lowering = crate::windows::lower::Lowering::new(messages);
        crate::windows::lower::view(view.into(), &lowering)
    }
}

pub use app::{App, Fault, app, run};
pub use ask::{announce, focus, scroll_to};
pub use outline::{Outline, Problem, ROWS_READ, Role, Thing};
pub use pamba::{
    Dispatcher, Loop, Manual, Performer, Program, ROOM, Running, Sender, Turn, Unsent, Unsettled,
};
pub use window::{Backdrop, Placement, Window};
