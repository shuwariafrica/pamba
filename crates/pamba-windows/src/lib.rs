//! A Windows program, written as what stands in its window and what it does.
//!
//! *This front page is rewritten as the redesign stands: the vocabulary of `old` is being replaced.*

#![deny(unsafe_code)]

#[doc(hidden)]
pub mod logic;
#[cfg(windows)]
mod windows;

/// The drawing vocabulary this crate had before its own: Microsoft's `windows-reactor`, given
/// again whole. It goes once every program has moved to the crate's own.
#[cfg(windows)]
pub mod old {
    pub use crate::windows::*;
}
