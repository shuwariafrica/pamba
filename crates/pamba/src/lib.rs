//! A program's rules, apart from any platform, and the loop that runs them.
//!
//! A program is written as a [`Program`]: state that answers each message by changing and by
//! returning the side effects it wants, as data, and that says what it stays subscribed to. It
//! names no platform, no thread and no clock. A [`Performer`] carries the effects out on one
//! platform, and a [`Loop`] runs the two together under that platform's window: one message at a
//! time, each step's effects performed before the next message is taken, nothing delivered from a
//! subscription once it is stopped.
//!
//! Because effects are values, every rule of a program is a function call and a comparison, with
//! no window, thread or clock. A program with its real performer runs the same way under
//! [`Manual`], a dispatcher driven by hand.
//!
//! This crate has no dependency and no `unsafe`. What draws a program's window on Windows is the
//! crate `pamba-windows`, which gives these names again, so a Windows program names that crate
//! alone and its rules, where they live in a crate of their own, name this one.

#![forbid(unsafe_code)]

mod mailbox;
mod manual;
mod performer;
mod program;
mod run;

pub use mailbox::{Dispatcher, Sender, Unsent};
pub use manual::{Manual, Unsettled};
pub use performer::{PerformWith, Performer, Running};
pub use program::Program;
pub use run::{Loop, ROOM, Turn};
