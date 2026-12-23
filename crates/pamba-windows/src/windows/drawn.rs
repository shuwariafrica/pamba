//! What a program draws itself: shapes and what fills them, an element moved, turned and stood in
//! depth, movement between two drawings, and a pointer followed in an area's own measure.
//!
//! Each of these is an [`ElementKind`](windows_reactor::ElementKind) or a
//! [`Setting`](windows_reactor::Setting) the engine applies to the element itself: nothing here
//! is found by a tag or written once a drawing stands.

use std::mem::ManuallyDrop;
use std::thread::{self, ThreadId};

use windows_core::{IInspectable, Interface as _};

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
    reason = "written by Microsoft's generator from XAML's own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
pub(crate) mod bindings;

pub(crate) mod moved;
pub(crate) mod paint;
pub(crate) mod shape;

/// A value of the window's thread, held where Windows asks for what may be sent: a handler XAML
/// calls back on the thread that registered it. Read from any other thread it gives nothing, and
/// dropped on any other thread it is left as it is and never released.
pub(crate) struct Ui<T> {
    thread: ThreadId,
    value: ManuallyDrop<T>,
}

impl<T> Ui<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            thread: thread::current().id(),
            value: ManuallyDrop::new(value),
        }
    }

    /// The value, on the thread that made it.
    pub(crate) fn get(&self) -> Option<&T> {
        (thread::current().id() == self.thread).then(|| &*self.value)
    }
}

impl<T> Drop for Ui<T> {
    fn drop(&mut self) {
        if thread::current().id() == self.thread {
            // SAFETY: dropped once, here, and never read after.
            #[allow(
                unsafe_code,
                reason = "the value is dropped only on the thread that made it"
            )]
            unsafe {
                ManuallyDrop::drop(&mut self.value);
            }
        }
    }
}

// SAFETY: the value is reached only through `get`, which gives it on the thread that made it
// alone, and is dropped on that thread or not at all.
#[allow(
    unsafe_code,
    reason = "a value bound to its thread is sent but never used elsewhere"
)]
unsafe impl<T> Send for Ui<T> {}
// SAFETY: as for `Send`.
#[allow(
    unsafe_code,
    reason = "a value bound to its thread is shared but never used elsewhere"
)]
unsafe impl<T> Sync for Ui<T> {}

/// The element an engine's setting is handed, as this module's bindings name it.
pub(crate) fn element(native: &IInspectable) -> Option<bindings::UIElement> {
    native.cast().ok()
}

/// A span of time as Windows counts it, in hundreds of nanoseconds.
pub(crate) fn span(time: std::time::Duration) -> bindings::TimeSpan {
    bindings::TimeSpan {
        Duration: i64::try_from(time.as_nanos() / 100).unwrap_or(i64::MAX),
    }
}
