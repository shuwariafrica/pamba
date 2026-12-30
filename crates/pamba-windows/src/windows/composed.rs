//! Windows' composition, for what stands in depth and what moves.

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
pub(crate) mod bindings;

pub(crate) mod cast;
pub(crate) mod colour;
pub(crate) mod held;
pub(crate) mod level;
mod mirror;
pub(crate) mod moving;
pub(crate) mod refused;
pub(crate) mod solids;
pub(crate) mod stage;
