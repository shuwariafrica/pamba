//! What each drawing cost, written for whoever measures a program: a line a drawing to the file
//! the environment variable `PAMBA_TIMES` names, and nothing where it names none.

use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::time::Duration;

/// Where the lines go, once looked for.
enum Kept {
    Unasked,
    Nowhere,
    To(File),
}

thread_local! {
    static FILE: RefCell<Kept> = const { RefCell::new(Kept::Unasked) };
}

/// Whether anything is written, looked up once a thread.
pub(crate) fn asked() -> bool {
    FILE.with_borrow_mut(|file| {
        if matches!(file, Kept::Unasked) {
            let opened = std::env::var_os("PAMBA_TIMES").and_then(|named| {
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(named)
                    .ok()
            });
            *file = match opened {
                Some(opened) => {
                    windows_reactor::on_applied(|changes, took| note("written", took, changes));
                    windows_reactor::on_planned(|changes, took| note("stepped", took, changes));
                    Kept::To(opened)
                }
                None => Kept::Nowhere,
            };
        }
        matches!(file, Kept::To(_))
    })
}

/// Writes that `what` took `took` over `count` things.
pub(crate) fn note(what: &str, took: Duration, count: usize) {
    FILE.with_borrow_mut(|file| {
        if let Kept::To(file) = file {
            // A line that cannot be written is a measure lost, and nothing of the program's.
            let _ = writeln!(file, "{what} {} us {count}", took.as_micros());
        }
    });
}
