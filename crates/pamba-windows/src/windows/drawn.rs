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

/// The methods every element takes, forwarded to the element a builder of this crate holds in
/// `$field`, so that what Pamba draws is sized, placed and named as WinUI's own controls are.
macro_rules! element_methods {
    ($field:ident) => {
        element_methods!(@each $field;
            /// The element's width, in effective pixels.
            width(width: f64);
            /// The element's height, in effective pixels.
            height(height: f64);
            /// The least the element is wide.
            min_width(min_width: f64);
            /// The most the element is wide.
            max_width(max_width: f64);
            /// The least the element is high.
            min_height(min_height: f64);
            /// The most the element is high.
            max_height(max_height: f64);
            /// The room kept clear around the element.
            margin(margin: impl Into<windows_reactor::Thickness>);
            /// Where the element stands across the room it is given.
            horizontal_alignment(alignment: windows_reactor::HorizontalAlignment);
            /// Where the element stands down the room it is given.
            vertical_alignment(alignment: windows_reactor::VerticalAlignment);
            /// How much of the element is seen, from nought to one.
            opacity(opacity: f64);
            /// Whether a pointer finds the element.
            is_hit_test_visible(visible: bool);
            /// The element's place from the left of a canvas.
            canvas_left(left: f64);
            /// The element's place from the top of a canvas.
            canvas_top(top: f64);
            /// Which of a panel's children are painted over which: the higher over the lower.
            canvas_z_index(index: i32);
            /// The row of a grid the element stands in.
            grid_row(row: i32);
            /// The column of a grid the element stands in.
            grid_column(column: i32);
            /// How many rows of a grid the element takes.
            grid_row_span(span: i32);
            /// How many columns of a grid the element takes.
            grid_column_span(span: i32);
            /// What a screen reader calls the element.
            automation_name(name: impl AsRef<str>);
            /// What a screen reader says more of the element where it is asked.
            automation_help_text(text: impl AsRef<str>);
            /// The name a test or a tool finds the element by.
            automation_id(id: impl AsRef<str>);
        );
    };
    (@each $field:ident; $($(#[$doc:meta])* $name:ident($arg:ident: $type:ty);)*) => {
        $(
            $(#[$doc])*
            #[must_use]
            #[allow(
                clippy::wrong_self_convention,
                reason = "a builder's method is named as the property it sets"
            )]
            pub fn $name(mut self, $arg: $type) -> Self {
                self.$field = self.$field.$name($arg);
                self
            }
        )*
    };
}
pub(crate) use element_methods;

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
