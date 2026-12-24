use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Instant;

use crate::logic::Dispatcher;
use crate::logic::painted::Unpainted;

#[derive(Default)]
struct Asked {
    woken: bool,
    ended: bool,
    /// What news has drawn and the window has not painted.
    unpainted: Unpainted,
}

/// The window's thread and Windows' thread pool, as the loop needs them.
///
/// The reactor delivers to the window's thread, from another, only what a background task returns
/// when it ends, so a wake is carried by one task that waits here for it; the window starts the
/// next when it has taken its turn.
#[derive(Default)]
pub(crate) struct Threads {
    asked: Mutex<Asked>,
    told: Condvar,
}

impl Threads {
    /// Waits until a wake is asked for and the window can show what it brings (see [`Unpainted`]),
    /// and takes it; returns at once when the window has gone.
    pub(crate) fn woken(&self) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        while !asked.ended {
            if !asked.woken {
                asked = self
                    .told
                    .wait(asked)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let Some(wait) = asked.unpainted.wait(Instant::now()) else {
                break;
            };
            asked = self
                .told
                .wait_timeout(asked, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        asked.woken = false;
    }

    /// News is about to be drawn. Gives whether its frame is to be listened for.
    pub(crate) fn drawn(&self) -> bool {
        self.unpainted(|unpainted| unpainted.drawn(Instant::now()))
    }

    /// The window has done all it had to do since the news was drawn, and waits for its frame.
    pub(crate) fn rests(&self) {
        self.unpainted(|unpainted| unpainted.rests(Instant::now()));
    }

    /// What news drew has been painted.
    pub(crate) fn painted(&self) {
        self.unpainted(Unpainted::painted);
    }

    fn unpainted<R>(&self, change: impl FnOnce(&mut Unpainted) -> R) -> R {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = change(&mut asked.unpainted);
        drop(asked);
        self.told.notify_all();
        changed
    }

    /// The window has gone: the task that waits for a wake is let go.
    pub(crate) fn end(&self) {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ended = true;
        self.told.notify_all();
    }
}

impl Dispatcher for Threads {
    fn wake(&self) {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .woken = true;
        self.told.notify_one();
    }

    fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
        windows_threading::submit(work);
    }
}
