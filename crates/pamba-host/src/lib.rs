//! What a native program asks of the computer it runs on, beside the window it draws.
//!
//! A service here needs no window and no drawing library, so a program with no window takes it as
//! well as one drawn on a platform's layer. Each is called with no `cfg` of the program's: the
//! crate builds on every platform, and each platform's side answers by that platform's own means.
//!
//! [`session`] holds what concerns the session the program runs in: leaving the screen to another
//! person, where the computer has someone to leave it to.
//!
//! [`processes`] holds the program's processes: held with it, a confined child for work over bytes
//! that may be hostile, and a start that outlives the program.
//!
//! [`dialog`] holds the platform's own dialog, for a program with no window of its own.
//!
//! [`door`] holds the door a running program answers at, and a later launch knocks on.
//!
//! [`files`] holds files replaced while others read them, and folders kept to the person alone.
//!
//! [`places`] names her account's folders, and [`registry`] keeps values under her own part of
//! the platform's registry.
//!
//! [`drawing`] says whether the computer draws with a graphics card or by its processor alone.
//!
//! [`language`] names the languages she has asked her computer to speak to her in.
//!
//! [`trust`] holds what the platform says of a file's signature, and whether it would load it.
//!
//! What the platform refuses comes back as a [`Refused`], with its code and its own words.

#![deny(unsafe_code)]

pub mod dialog;
pub mod door;
pub mod drawing;
pub mod files;
#[cfg(windows)]
mod found;
pub mod language;
pub mod places;
pub mod processes;
mod refused;
pub mod registry;
pub mod session;
pub mod trust;

pub use refused::Refused;
