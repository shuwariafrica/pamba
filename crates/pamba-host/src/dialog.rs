//! The platform's own dialog, for a program with no window of its own to tell her something in, or
//! to show its progress while it works.
//!
//! On Windows this is the task dialog, which Common Controls 6 alone holds: the program's manifest
//! must ask for `Microsoft.Windows.Common-Controls` 6.0.0.0. Without it the dialog is refused, and
//! nothing else of the program changes.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::Refused;

#[cfg(windows)]
mod windows;

/// What a dialog says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told<'a> {
    /// The window's title.
    pub title: &'a str,
    /// The words in large type, where there are any.
    pub instruction: Option<&'a str>,
    /// The words beneath it.
    pub words: &'a str,
    /// The sign beside the words.
    pub tone: Tone,
    /// The one press that closes it; Escape and its close box close it too.
    pub press: Press,
}

/// The sign beside a dialog's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// No sign.
    Plain,
    /// The platform's sign for information.
    Information,
    /// The platform's sign for an error.
    Error,
}

/// The one press that closes a dialog, in the platform's own words for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// "OK".
    Ok,
    /// "Close".
    Close,
}

/// Shows `told` and waits for her to close it.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it would not show the dialog,
/// as where the program's manifest does not ask for Common Controls 6; [`Refused::Unbuilt`] off
/// Windows.
pub fn tell(told: &Told<'_>) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::tell(told)
    }
    #[cfg(not(windows))]
    {
        let _ = told;
        Err(Refused::Unbuilt)
    }
}

/// What the work tells a progress dialog, and what it hears from her.
#[derive(Debug)]
pub struct Progress {
    thousandths: AtomicU32,
    asked_to_stop: AtomicBool,
    stoppable: AtomicBool,
    ended: AtomicBool,
}

impl Progress {
    fn new() -> Self {
        Self {
            thousandths: AtomicU32::new(0),
            asked_to_stop: AtomicBool::new(false),
            stoppable: AtomicBool::new(true),
            ended: AtomicBool::new(false),
        }
    }

    /// Moves the bar to `thousandths` of the work, at most 1000.
    pub fn set(&self, thousandths: u32) {
        self.thousandths
            .store(thousandths.min(1000), Ordering::Relaxed);
    }

    /// Whether she has asked the work to stop. The dialog stays until the work ends.
    #[must_use]
    pub fn asked_to_stop(&self) -> bool {
        self.asked_to_stop.load(Ordering::Relaxed)
    }

    /// Lets her ask the work to stop, or no longer, as where the work is past the point it can
    /// stop at.
    pub fn stoppable(&self, stoppable: bool) {
        self.stoppable.store(stoppable, Ordering::Relaxed);
    }
}

/// What came of a progress dialog: the work's value, and why the dialog was not shown where it was
/// not. The work runs to its end in either case.
#[derive(Debug)]
pub struct Progressed<T> {
    /// What the work answered.
    pub value: T,
    /// Why the dialog was not shown, where it was not.
    pub unshown: Option<Refused>,
}

/// Runs `work` on a thread of its own while the platform's dialog shows `told` and a bar of its
/// progress; the dialog closes once the work ends. Its one press is the platform's Cancel, which
/// asks the work to stop, in place of `told`'s.
pub fn progress<T: Send>(
    told: &Told<'_>,
    work: impl FnOnce(&Progress) -> T + Send,
) -> Progressed<T> {
    let progress = Progress::new();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let value = work(&progress);
            progress.ended.store(true, Ordering::Release);
            value
        });
        let unshown = show_progress(told, &progress).err();
        let value = match worker.join() {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        Progressed { value, unshown }
    })
}

fn show_progress(told: &Told<'_>, progress: &Progress) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::progress(told, progress)
    }
    #[cfg(not(windows))]
    {
        let _ = (told, progress);
        Err(Refused::Unbuilt)
    }
}
