//! What a panic leaves where Windows keeps a program's end.
//!
//! A panic in any callback Windows makes into the program cannot unwind back through Windows, so
//! the process ends at that boundary with `0xc0000409` (a fast fail). Rust's own hook writes the
//! panic to standard error, which a program of the Windows subsystem does not have, so without
//! this the end leaves no word anywhere.

#![allow(
    unsafe_code,
    reason = "Windows Error Reporting and the debugger's output are reached through their C interfaces, and nothing safe beneath this crate offers them"
)]

use std::fmt::Write as _;
use std::iter::once;
use std::panic::{self, PanicHookInfo};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn WerRegisterCustomMetadata(key: *const u16, value: *const u16) -> i32;
    fn OutputDebugStringW(text: *const u16);
}

/// How many panics of one process Windows' report names: the panic a callback raised and the one
/// its boundary then raises, with room for a panic in a hook or a drop on the way.
const NAMED: usize = 4;

/// The longest value Windows keeps for one key of a report's metadata, in ASCII characters.
const VALUE: usize = 128;

static PANICS: AtomicUsize = AtomicUsize::new(0);

type Hook = dyn Fn(&PanicHookInfo<'_>) + Send + Sync + 'static;

/// The hook that stood before [`keep`]; it is put back when this is dropped, so that what
/// [`run`](crate::windows::run) changed of the process ends with it.
pub(crate) struct Kept {
    earlier: Arc<Hook>,
}

/// Puts a hook in place that leaves each panic's place, its words and a backtrace where Windows
/// keeps the end, then calls the hook that stood before it, which may be the program's own.
pub(crate) fn keep() -> Kept {
    let earlier: Arc<Hook> = Arc::from(panic::take_hook());
    let called = Arc::clone(&earlier);
    panic::set_hook(Box::new(move |info| {
        leave(info);
        called(info);
    }));
    Kept { earlier }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // A hook is not changed by a thread that is panicking: std refuses it with a panic.
        if std::thread::panicking() {
            return;
        }
        let earlier = Arc::clone(&self.earlier);
        drop(panic::take_hook());
        panic::set_hook(Box::new(move |info| earlier(info)));
    }
}

/// Windows' report takes each panic as two keys, `Panic<n>At` and `Panic<n>Said`, in the order the
/// panics came, so that the boundary's panic does not hide the callback's; the debugger's output
/// takes the whole line with its backtrace. Nothing here holds a lock past its own call, so a hook
/// after it may start a process.
fn leave(info: &PanicHookInfo<'_>) {
    let at = info.location().map_or_else(
        || String::from("an unknown place"),
        |place| format!("{}:{}:{}", place.file(), place.line(), place.column()),
    );
    let said = info.payload_as_str().unwrap_or("a panic with no words");
    let n = PANICS.fetch_add(1, Ordering::Relaxed);
    if n < NAMED {
        report(&format!("Panic{}At", n + 1), &at);
        report(&format!("Panic{}Said", n + 1), said);
    }
    let mut line = format!("panic at {at}: {said}\n");
    let _ = write!(line, "{}", std::backtrace::Backtrace::force_capture());
    let text = wide(&line);
    // SAFETY: `text` is NUL-terminated UTF-16 that outlives the call, which reads it and keeps none.
    unsafe { OutputDebugStringW(text.as_ptr()) };
}

/// Registers `key` with `value` cut to what Windows keeps: at most [`VALUE`] characters, each
/// printable ASCII, any other character standing as `?`. A refusal is not reported: the process is
/// ending, and the debugger's output and the earlier hook still take the line.
fn report(key: &str, value: &str) {
    let kept: String = value
        .chars()
        .map(|c| {
            if c == ' ' || c.is_ascii_graphic() {
                c
            } else {
                '?'
            }
        })
        .take(VALUE)
        .collect();
    let (key, kept) = (wide(key), wide(&kept));
    // SAFETY: both are NUL-terminated UTF-16 that outlive the call, which copies them.
    unsafe { WerRegisterCustomMetadata(key.as_ptr(), kept.as_ptr()) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::{Kept, keep};
    use std::panic;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    // The hook is the process's, so the cases that change it run one at a time.
    static HOOK: Mutex<()> = Mutex::new(());

    /// Counts the panics of this test's own thread: the hook is the process's, and another test
    /// panicking meanwhile reaches it too.
    fn counting() -> Arc<AtomicUsize> {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&calls);
        let this = std::thread::current().id();
        panic::set_hook(Box::new(move |_| {
            if std::thread::current().id() == this {
                counted.fetch_add(1, Ordering::Relaxed);
            }
        }));
        calls
    }

    #[test]
    fn the_program_s_own_hook_is_called_for_a_panic_while_kept() {
        let _one = HOOK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let calls = counting();
        let kept: Kept = keep();
        let _ = panic::catch_unwind(|| panic!("ended"));
        drop(kept);
        // Rust's own hook stands again before the assertion, so that a failure says where.
        drop(panic::take_hook());
        assert_eq!(
            calls.load(Ordering::Relaxed),
            1,
            "the program's hook was not called"
        );
    }

    #[test]
    fn the_program_s_own_hook_stands_alone_again_once_dropped() {
        let _one = HOOK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let calls = counting();
        drop(keep());
        let before = super::PANICS.load(Ordering::Relaxed);
        let _ = panic::catch_unwind(|| panic!("ended"));
        let after = super::PANICS.load(Ordering::Relaxed);
        drop(panic::take_hook());
        assert_eq!(
            calls.load(Ordering::Relaxed),
            1,
            "the program's hook was not called"
        );
        assert_eq!(after, before, "Pamba's hook still stood once dropped");
    }
}
