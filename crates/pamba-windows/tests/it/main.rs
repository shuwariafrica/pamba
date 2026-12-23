//! The rules the crate holds with no platform in them, each held by a case.

#![allow(
    clippy::unwrap_used,
    reason = "a case fails by panicking, in its helpers as in its body"
)]

mod asks;
mod given_again;
mod places;
mod twice;
