//! The two clocks a window's thread keeps for what goes on by itself: a beat a second for what
//! shows time, and a quick step for what runs to a new value and cannot be given to Windows'
//! compositor, as words and the outline of a shape. Each clock runs only while something asks
//! for it, so a window in which nothing changes has none.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use windows_core::Result;

use crate::logic::moment::Gait;
use crate::windows::composed::bindings as b;

/// How long a beat is.
const BEAT: Duration = Duration::from_secs(1);
/// How long a step of what runs is: some thirty to the second, past which words are not read
/// as they change and each step's cost is the window's own thread's.
const STEP: Duration = Duration::from_millis(33);

/// What a clock calls.
pub(crate) trait Moves {
    /// Goes on by one step; whether there is more to come.
    fn step(&self) -> bool;
}

#[derive(Default)]
struct Clock {
    asked: Vec<Weak<dyn Moves>>,
    timer: Option<(b::DispatcherQueueTimer, windows_core::EventRevoker)>,
}

thread_local! {
    static BEATS: RefCell<Clock> = RefCell::new(Clock::default());
    static STEPS: RefCell<Clock> = RefCell::new(Clock::default());
}

fn clock(of: &'static std::thread::LocalKey<RefCell<Clock>>, every: Duration) -> Result<()> {
    if of.with_borrow(|clock| clock.timer.is_some()) {
        return Ok(());
    }
    let timer = b::DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
    timer.SetInterval(b::TimeSpan {
        Duration: i64::try_from(every.as_nanos() / 100).unwrap_or(i64::MAX),
    })?;
    timer.SetIsRepeating(true)?;
    let ticked = timer.Tick(move |_, _| tick(of))?;
    timer.Start()?;
    of.with_borrow_mut(|clock| clock.timer = Some((timer, ticked)));
    Ok(())
}

fn tick(of: &'static std::thread::LocalKey<RefCell<Clock>>) {
    // What is called may ask for the clock again, so nothing is held while it is.
    let asked = of.with_borrow_mut(|clock| std::mem::take(&mut clock.asked));
    let mut left: Vec<Weak<dyn Moves>> = asked
        .into_iter()
        .filter(|moves| moves.upgrade().is_some_and(|moves| moves.step()))
        .collect();
    let over = of.with_borrow_mut(|clock| {
        left.append(&mut clock.asked);
        clock.asked = left;
        if clock.asked.is_empty() {
            clock.timer.take()
        } else {
            None
        }
    });
    if let Some((timer, _)) = over {
        let _ = timer.Stop();
    }
    crate::windows::told::clock();
}

fn ask(
    of: &'static std::thread::LocalKey<RefCell<Clock>>,
    every: Duration,
    moves: Weak<dyn Moves>,
) {
    of.with_borrow_mut(|clock| {
        if !clock.asked.iter().any(|held| held.ptr_eq(&moves)) {
            clock.asked.push(moves);
        }
    });
    if let Err(refused) = clock(of, every) {
        crate::windows::told::refused("a clock for what moves by itself", &refused);
    }
}

/// Has everything that shows time say it again at once: the time it is has been said anew.
pub(crate) fn now() {
    tick(&BEATS);
}

/// Has `moves` called once a second from now, until it says that nothing more is to come or is
/// let go.
pub(crate) fn beat(moves: &Rc<impl Moves + 'static>) {
    let held = Rc::clone(moves);
    let moves: Rc<dyn Moves> = held;
    ask(&BEATS, BEAT, Rc::downgrade(&moves));
}

/// Has `moves` called some thirty times a second from now, until it says that it has come to
/// rest or is let go.
pub(crate) fn run(moves: &Rc<impl Moves + 'static>) {
    let held = Rc::clone(moves);
    let moves: Rc<dyn Moves> = held;
    ask(&STEPS, STEP, Rc::downgrade(&moves));
}

/// A way from one place to another that began at a moment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    began: Instant,
    lasts: Duration,
    gait: Gait,
}

impl Way {
    pub(crate) fn begins(lasts: Duration, gait: Gait) -> Self {
        Self {
            began: Instant::now(),
            lasts,
            gait,
        }
    }

    /// How much of the way has been made, and whether it has ended.
    pub(crate) fn share(&self) -> (f64, bool) {
        let through = if self.lasts.is_zero() {
            1.0
        } else {
            self.began.elapsed().as_secs_f64() / self.lasts.as_secs_f64()
        };
        (self.gait.share(through), through >= 1.0)
    }
}
