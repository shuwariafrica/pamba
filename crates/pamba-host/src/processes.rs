//! The program's processes: held with it however it ends, a confined child bounded in memory and
//! work for bytes that may be hostile, and a start that outlives the program.
//!
//! A program built with `panic = "abort"` ends on any panic, so a decoder's panic over a client's
//! picture would end her day, and an exploited decoder would act with her account. [`Bounded`] runs
//! such work in a child of the program's own executable that the platform confines: no network,
//! none of her files, no process of its own, its memory capped and its work bounded. The child's
//! end, however it ends, comes back as a value. The child's side is [`serve`], called first in the
//! program's `main`.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read as _, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use crate::Refused;

#[cfg(windows)]
mod windows;

/// The first argument a bounded child is started with, ahead of its task's name.
const BOUNDED: &str = "--pamba-bounded";

/// The argument a start outside the program's job ends with: the handle of the program it may wait
/// on, and that program's number, which the handle must answer to.
const WAITS_ON: &str = "--pamba-waits-on=";

/// How many bytes an answer's length takes ahead of it.
const LENGTH: usize = 8;

/// The length a pulled child writes in place of an answer's where its source has ended.
const ENDED: u64 = u64::MAX;

/// The most bounded children the program holds at once, and the most of them kept over a source,
/// fewer, so that a child for one answer never waits on a source's: provisional until a child's
/// working set and start cost are measured on the budget machine.
const MOST_CHILDREN: usize = 2;
const MOST_PULLED: usize = 1;
const _: () = assert!(MOST_PULLED < MOST_CHILDREN);

/// What a bounded child is given: memory, work, the time it may take however little it works,
/// and the most it may answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    memory: usize,
    work: Duration,
    wait: Duration,
    answer: usize,
}

/// Why bounds were refused: each must give the child something to do its work in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unbounded {
    /// No memory.
    NoMemory,
    /// No work.
    NoWork,
    /// A wait shorter than the work, which would end a child within its work.
    WaitShorterThanWork,
}

impl fmt::Display for Unbounded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoMemory => "a bounded child was given no memory",
            Self::NoWork => "a bounded child was given no work",
            Self::WaitShorterThanWork => "a bounded child's wait is shorter than its work",
        })
    }
}

impl Error for Unbounded {}

impl Bounds {
    /// At most `memory` bytes committed, `work` of the processor's time spent in the child's own
    /// code, and `wait` from its start to its answer, which bounds a child that waits on nothing
    /// and so spends no work. Its answer is at most `memory` bytes until
    /// [`answering`](Self::answering) says less.
    ///
    /// # Errors
    ///
    /// [`Unbounded`] where `memory` or `work` is nothing, or `wait` is shorter than `work`.
    pub const fn new(memory: usize, work: Duration, wait: Duration) -> Result<Self, Unbounded> {
        if memory == 0 {
            return Err(Unbounded::NoMemory);
        }
        if work.is_zero() {
            return Err(Unbounded::NoWork);
        }
        if wait.as_nanos() < work.as_nanos() {
            return Err(Unbounded::WaitShorterThanWork);
        }
        Ok(Self {
            memory,
            work,
            wait,
            answer: memory,
        })
    }

    /// These bounds, the child's answer at most `at_most` bytes: the size the caller expects, so
    /// that a child cannot make the program hold more than it asked for.
    #[must_use]
    pub const fn answering(mut self, at_most: usize) -> Self {
        self.answer = at_most;
        self
    }

    /// The memory the child may commit, in bytes.
    #[must_use]
    pub const fn memory(&self) -> usize {
        self.memory
    }

    /// The processor's time the child may spend in its own code.
    #[must_use]
    pub const fn work(&self) -> Duration {
        self.work
    }

    /// The time from the child's start to its answer.
    #[must_use]
    pub const fn wait(&self) -> Duration {
        self.wait
    }

    /// The most the child may answer, in bytes.
    #[must_use]
    pub const fn answer(&self) -> usize {
        self.answer
    }
}

/// Work over bytes run in a confined child of the program's own executable, which [`serve`]
/// answers there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounded {
    task: &'static str,
    bounds: Bounds,
}

/// How a bounded child came to no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// It asked for more memory than it was given.
    Overran,
    /// It spent all the work it was given.
    OutOfWork,
    /// Its wait passed before it answered.
    OutOfTime,
    /// It ended with this code: a panic, an abort, a task [`serve`] was not given, or any other
    /// failure.
    Ended {
        /// The child's exit code.
        code: u32,
    },
    /// It ended well but its answer was not whole: shorter than it said, longer than the bounds'
    /// answer, or not as its task writes one.
    Torn,
    /// The program had no room for the answer the child said it gave.
    NoRoom,
    /// It was not started: the step the platform refused, with the platform's code. Nothing ran
    /// outside confinement.
    Unstarted {
        /// What was refused.
        step: StartStep,
        /// The platform's code for it.
        code: i32,
    },
    /// This platform has no side to start a confined child.
    Unbuilt,
    /// The program holds as many children kept over a source as it may; none was started.
    Crowded,
    /// The program ended it with a [`Stop`] before it answered.
    Stopped,
}

/// The step of a start that the platform refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartStep {
    /// The child's job, its limits, or who hears of its end.
    Job,
    /// The confinement: the child's container, its making, or the taking-out of its grants on its
    /// own storage.
    Confined,
    /// The pipes its input and answer go through.
    Pipes,
    /// The program's own path, or the process itself, refused also where the child's container may
    /// not read the program's folder.
    Started,
    /// Putting the child in its job.
    Joined,
    /// Letting the child run.
    Resumed,
    /// A handle of the program's own process for the started process to wait on.
    Handle,
    /// This platform has no side to start it.
    Unbuilt,
}

/// Why a start outside the program's job was refused: the step the platform refused, with its
/// code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unstarted {
    /// What was refused.
    pub step: StartStep,
    /// The platform's code for it.
    pub code: i32,
}

impl fmt::Display for Unstarted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the process was not started at {:?} ({:#010x})",
            self.step, self.code
        )
    }
}

impl Error for Unstarted {}

impl fmt::Display for Unanswered {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overran => formatter.write_str("the child needed more memory than it was given"),
            Self::OutOfWork => formatter.write_str("the child spent all the work it was given"),
            Self::OutOfTime => formatter.write_str("the child's wait passed"),
            Self::Ended { code } => write!(formatter, "the child ended with {code:#010x}"),
            Self::Torn => formatter.write_str("the child's answer was not whole"),
            Self::NoRoom => formatter.write_str("the program had no room for the child's answer"),
            Self::Unstarted { step, code } => {
                write!(
                    formatter,
                    "the child was not started at {step:?} ({code:#010x})"
                )
            }
            Self::Unbuilt => formatter.write_str("this platform starts no confined child"),
            Self::Crowded => {
                formatter.write_str("the program holds as many children over a source as it may")
            }
            Self::Stopped => formatter.write_str("the program stopped the child"),
        }
    }
}

impl Error for Unanswered {}

impl Bounded {
    /// The task named `task`, which [`serve`] answers in the child, within `bounds`.
    #[must_use]
    pub const fn new(task: &'static str, bounds: Bounds) -> Self {
        Self { task, bounds }
    }

    /// Runs the task over `input` in a confined child and waits for its answer: first for room
    /// while the program holds as many children as it may, then for the bounds' wait, and where
    /// the child has not ended by then, twelve seconds more at most while it is ended. Run it off
    /// the window's thread.
    ///
    /// # Errors
    ///
    /// [`Unanswered`] where the child overran its memory, its work or its wait, ended other than by
    /// answering whole, or was not started, or where this platform has no side for it.
    pub fn run(&self, input: &[u8]) -> Result<Vec<u8>, Unanswered> {
        self.run_until(input, &Stop::new())
    }

    /// Runs the task as [`run`](Self::run) does, and ends its child where `stop` is stopped before
    /// it answers.
    ///
    /// # Errors
    ///
    /// As [`run`](Self::run), and [`Unanswered::Stopped`] where `stop` ended the child, or was
    /// stopped before it started.
    pub fn run_until(&self, input: &[u8], stop: &Stop) -> Result<Vec<u8>, Unanswered> {
        #[cfg(windows)]
        {
            if stop.is_stopped() {
                return Err(Unanswered::Stopped);
            }
            let place = ROOM.waited();
            windows::run(self.task, self.bounds, input, stop, place.slot)
        }
        #[cfg(not(windows))]
        {
            let _ = (self.task, self.bounds, input, stop);
            Err(Unanswered::Unbuilt)
        }
    }
}

/// Ends a bounded child from any thread once its answer is no longer wanted: the child running with
/// it now, and any started with it after. Clones stop the same children.
#[derive(Clone, Default)]
pub struct Stop(Arc<Mutex<Stopping>>);

/// Where a [`Stop`] stands.
#[derive(Default)]
enum Stopping {
    /// No child runs with it.
    #[default]
    Waiting,
    /// A child runs with it, which this ends.
    Running(Box<dyn FnOnce() + Send>),
    /// It was stopped.
    Stopped,
}

impl fmt::Debug for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Stop")
            .field(&self.is_stopped())
            .finish()
    }
}

impl Stop {
    /// A stop that has stopped nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the child running with this, where one does, and refuses each start with it after.
    pub fn stop(&self) {
        let mut stopping = self.stopping();
        if let Stopping::Running(end) = std::mem::replace(&mut *stopping, Stopping::Stopped) {
            end();
        }
    }

    /// Whether it was stopped.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        matches!(*self.stopping(), Stopping::Stopped)
    }

    fn stopping(&self) -> MutexGuard<'_, Stopping> {
        // Nothing panics while it is held, so a poisoned stop is still whole.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds `end`, which ends the child that now runs, until [`finished`](Self::finished);
    /// `false`, holding nothing, where it was stopped already.
    #[cfg_attr(
        not(any(windows, test)),
        expect(
            dead_code,
            reason = "a platform's side starts the child, and the rule is tested on every platform"
        )
    )]
    fn running(&self, end: Box<dyn FnOnce() + Send>) -> bool {
        let mut stopping = self.stopping();
        if matches!(*stopping, Stopping::Stopped) {
            return false;
        }
        *stopping = Stopping::Running(end);
        true
    }

    /// The child has ended: its `end` is let go, never to be called.
    #[cfg_attr(
        not(any(windows, test)),
        expect(
            dead_code,
            reason = "a platform's side starts the child, and the rule is tested on every platform"
        )
    )]
    fn finished(&self) {
        let mut stopping = self.stopping();
        if !matches!(*stopping, Stopping::Stopped) {
            *stopping = Stopping::Waiting;
        }
    }
}

impl Bounded {
    /// Starts the pulled task over `source` in a confined child, which stands until the [`Pulled`]
    /// is dropped. The memory bound holds for the child's life; the work and wait bounds for each
    /// pull.
    ///
    /// # Errors
    ///
    /// [`Unanswered::Crowded`] where the program holds as many children kept over a source as it
    /// may, [`Unanswered::Unstarted`] where the platform refused a step of the start, or
    /// [`Unanswered::Unbuilt`] where this platform has no side for it.
    pub fn open(&self, source: &[u8]) -> Result<Pulled, Unanswered> {
        #[cfg(windows)]
        {
            let place = ROOM.free().ok_or(Unanswered::Crowded)?;
            windows::open(self.task, self.bounds, source, place.slot).map(|side| Pulled {
                side,
                _place: place,
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (self.task, self.bounds, source);
            Err(Unanswered::Unbuilt)
        }
    }
}

/// A confined child kept over one source, answering pulls; ended when dropped.
#[derive(Debug)]
pub struct Pulled {
    #[cfg(windows)]
    side: windows::Pulled,
    /// Given back once the child has been ended.
    #[cfg(windows)]
    _place: Place<'static>,
    #[cfg(not(windows))]
    side: std::convert::Infallible,
}

impl Pulled {
    /// The child's answer to `request`, or `None` where its source has ended; a request after that
    /// is asked again. Blocks for the bounds' wait at most, and where the pull fails, six seconds
    /// more at most while the child is ended; run it off the window's thread.
    ///
    /// # Errors
    ///
    /// [`Unanswered`] where the child overran its memory, spent the pull's work or wait, or ended
    /// or answered other than whole, or [`Unanswered::Unstarted`] where the platform refused to
    /// bound the pull's work; the child is ended then, and each pull after gives the same.
    pub fn pull(&mut self, request: &[u8]) -> Result<Option<Vec<u8>>, Unanswered> {
        #[cfg(windows)]
        {
            self.side.pull(request)
        }
        #[cfg(not(windows))]
        {
            let _ = request;
            match self.side {}
        }
    }
}

/// What the platform's side read of a child's end, which [`verdict`] judges.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child and reads its end, and the rule is tested on every platform"
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct End {
    /// The child's job said it passed its memory.
    overran: bool,
    /// The child's job said it spent its work.
    out_of_work: bool,
    /// How it came to end.
    ending: Ending,
    /// Its exit code, where it was read.
    code: Option<u32>,
}

/// How a child came to end.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child and reads its end, and the rule is tested on every platform"
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Ending {
    /// Of itself, or by the platform: its code says how.
    #[default]
    OfItself,
    /// Its wait passed and the program ended it.
    WaitPassed,
    /// The program ended it while it lived, for what was read of it, so that its code is the
    /// program's own.
    Here,
}

/// The child's answer, from what it wrote and how it ended. Each overrun is told before any code,
/// since the platform ends an overrunning child with a code of its own; a child the program ended
/// is told by what was read of it.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child and reads its end, and the rule is tested on every platform"
    )
)]
fn verdict(end: End, read: Result<Vec<u8>, Unanswered>) -> Result<Vec<u8>, Unanswered> {
    if end.overran {
        return Err(Unanswered::Overran);
    }
    if end.out_of_work {
        return Err(Unanswered::OutOfWork);
    }
    match end.ending {
        Ending::OfItself => {}
        Ending::WaitPassed => return Err(Unanswered::OutOfTime),
        Ending::Here => return Err(read.err().unwrap_or(Unanswered::Torn)),
    }
    match end.code {
        Some(0) => read,
        Some(code) => Err(Unanswered::Ended { code }),
        None => Err(Unanswered::Ended { code: u32::MAX }),
    }
}

/// Writes `answer` as the child writes it: its length, eight bytes little-endian, then the
/// answer, from where it stands, so that the child holds it once.
fn write_framed(mut writer: impl Write, answer: &[u8]) -> io::Result<()> {
    let length = u64::try_from(answer.len()).unwrap_or(u64::MAX);
    writer.write_all(&length.to_le_bytes())?;
    writer.write_all(answer)?;
    writer.flush()
}

/// How many bounded children the program holds: all of them, and those kept over a source; and
/// which of its slots each holds, since each slot is a confinement of its own, so that two children
/// living at once reach nothing of each other's.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Children {
    all: usize,
    pulled: usize,
    taken: [bool; MOST_CHILDREN],
}

#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
impl Children {
    /// Whether one child more is admitted, kept over a source where `pulled`.
    const fn admits(self, pulled: bool) -> bool {
        self.all < MOST_CHILDREN && (!pulled || self.pulled < MOST_PULLED)
    }

    /// Takes the first free slot for a child just admitted, kept over a source where `pulled`.
    fn take(&mut self, pulled: bool) -> usize {
        let Some(slot) = self.taken.iter().position(|taken| !taken) else {
            unreachable!("a child was admitted with every slot taken");
        };
        if let Some(taken) = self.taken.get_mut(slot) {
            *taken = true;
        }
        self.all += 1;
        if pulled {
            self.pulled += 1;
        }
        slot
    }
}

/// The program's room for bounded children: taken at each start, given back once the child is let
/// go.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
#[derive(Debug)]
struct Room {
    held: Mutex<Children>,
    freed: Condvar,
}

#[cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "only the Windows side holds a child's room and cancels its pipes"
    )
)]
static ROOM: Room = Room::new();

#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
impl Room {
    const fn new() -> Self {
        Self {
            held: Mutex::new(Children {
                all: 0,
                pulled: 0,
                taken: [false; MOST_CHILDREN],
            }),
            freed: Condvar::new(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Children> {
        // Nothing panics while the count is held, so a poisoned count is still whole.
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Room for a child for one answer, waited for while the program holds as many as it may.
    /// Children kept over a source never take the last of it, so the wait is for children that
    /// answer once, each bounded.
    fn waited(&self) -> Place<'_> {
        let mut held = self.held();
        while !held.admits(false) {
            held = self
                .freed
                .wait(held)
                .unwrap_or_else(PoisonError::into_inner);
        }
        let slot = held.take(false);
        Place {
            room: self,
            pulled: false,
            slot,
        }
    }

    /// Room for a child kept over a source, or `None` while the program holds as many as it may.
    fn free(&self) -> Option<Place<'_>> {
        let mut held = self.held();
        if !held.admits(true) {
            return None;
        }
        let slot = held.take(true);
        Some(Place {
            room: self,
            pulled: true,
            slot,
        })
    }
}

/// One child's room, given back when dropped.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
#[derive(Debug)]
struct Place<'a> {
    room: &'a Room,
    pulled: bool,
    /// The slot the child is confined in, its own while it lives.
    slot: usize,
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut held = self.room.held();
        held.all = held.all.saturating_sub(1);
        if let Some(taken) = held.taken.get_mut(self.slot) {
            *taken = false;
        }
        if self.pulled {
            held.pulled = held.pulled.saturating_sub(1);
        }
        drop(held);
        self.room.freed.notify_one();
    }
}

/// A pulled child's two pipes, worked on a thread of their own so that each pull's wait bounds its
/// writes as well as its answer, and the program holds no frame the child wrote unasked.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
#[derive(Debug)]
struct Exchange {
    asked: mpsc::Sender<Vec<u8>>,
    heard: mpsc::Receiver<Result<Frame, Unanswered>>,
    #[cfg_attr(
        not(windows),
        allow(
            dead_code,
            reason = "only the Windows side holds a child's room and cancels its pipes"
        )
    )]
    thread: thread::JoinHandle<()>,
}

#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
impl Exchange {
    /// Starts the thread, which writes `source` first; no frame the child answers is longer than
    /// `at_most`.
    fn new(
        input: impl Write + Send + 'static,
        answers: impl io::Read + Send + 'static,
        source: Vec<u8>,
        at_most: usize,
    ) -> io::Result<Self> {
        let (asked, requests) = mpsc::channel();
        let (told, heard) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("pamba pulled child's pipes".to_owned())
            .spawn(move || exchange(input, answers, source, &requests, &told, at_most))?;
        Ok(Self {
            asked,
            heard,
            thread,
        })
    }

    /// The frame the child answers `request` with, waited for at most `wait`; [`Frame::Closed`]
    /// where its pipes have closed.
    fn ask(&self, request: Vec<u8>, wait: Duration) -> Result<Frame, Unanswered> {
        if self.asked.send(request).is_err() {
            return Ok(Frame::Closed);
        }
        match self.heard.recv_timeout(wait) {
            Ok(frame) => frame,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Unanswered::OutOfTime),
            Err(mpsc::RecvTimeoutError::Disconnected) => Ok(Frame::Closed),
        }
    }

    /// The thread the pipes are worked on.
    #[cfg_attr(
        not(windows),
        allow(
            dead_code,
            reason = "only the Windows side holds a child's room and cancels its pipes"
        )
    )]
    const fn thread(&self) -> &thread::JoinHandle<()> {
        &self.thread
    }
}

/// A pulled child's exchange: `source` written whole, then for each request, the request written
/// and one frame read, until the requests end, a pipe fails, or the child's answers end. The
/// child's input closes as this returns.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child, and the rule is tested on every platform"
    )
)]
fn exchange(
    mut input: impl Write,
    mut answers: impl io::Read,
    source: Vec<u8>,
    requests: &mpsc::Receiver<Vec<u8>>,
    told: &mpsc::Sender<Result<Frame, Unanswered>>,
    at_most: usize,
) {
    if write_framed(&mut input, &source).is_err() {
        return;
    }
    drop(source);
    for request in requests {
        if write_framed(&mut input, &request).is_err() {
            return;
        }
        let frame = read_frame(&mut answers, at_most);
        let more = matches!(frame, Ok(Frame::Body(_) | Frame::Ended));
        if told.send(frame).is_err() || !more {
            return;
        }
    }
}

#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child and reads its end, and the rule is tested on every platform"
    )
)]
/// The answer `reader` gives as the child framed it: no more than `at_most` bytes, held in room
/// taken once for what the child said, and nothing read past it, so that neither a child's length
/// nor a pipe left open elsewhere holds the program.
fn read_answer(reader: impl io::Read, at_most: usize) -> Result<Vec<u8>, Unanswered> {
    match read_frame(reader, at_most)? {
        Frame::Body(answer) => Ok(answer),
        Frame::Ended | Frame::Closed => Err(Unanswered::Torn),
    }
}

/// What one frame read from a pipe held.
#[derive(Debug, PartialEq, Eq)]
enum Frame {
    /// The pipe ended where a frame would begin.
    Closed,
    /// A pulled child's source has ended.
    Ended,
    /// A frame's body.
    Body(Vec<u8>),
}

/// The frame `reader` gives next: no more than `at_most` bytes, held in room taken once for what
/// its length said, and nothing read past it.
fn read_frame(mut reader: impl io::Read, at_most: usize) -> Result<Frame, Unanswered> {
    let mut head = [0_u8; LENGTH];
    let mut filled = 0;
    while filled < LENGTH {
        let rest = head.get_mut(filled..).ok_or(Unanswered::Torn)?;
        match reader.read(rest) {
            Ok(0) if filled == 0 => return Ok(Frame::Closed),
            Ok(0) => return Err(Unanswered::Torn),
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Unanswered::Torn),
        }
    }
    let length = u64::from_le_bytes(head);
    if length == ENDED {
        return Ok(Frame::Ended);
    }
    let said = usize::try_from(length).map_err(|_| Unanswered::Torn)?;
    if said > at_most {
        return Err(Unanswered::Torn);
    }
    let mut answer = Vec::new();
    answer
        .try_reserve_exact(said)
        .map_err(|_| Unanswered::NoRoom)?;
    let wanted = u64::try_from(said).map_err(|_| Unanswered::Torn)?;
    reader
        .take(wanted)
        .read_to_end(&mut answer)
        .map_err(|_| Unanswered::Torn)?;
    if answer.len() != said {
        return Err(Unanswered::Torn);
    }
    Ok(Frame::Body(answer))
}

/// A task a bounded child answers: its name, and the work from its input to its answer.
#[derive(Clone, Copy)]
pub struct Task {
    name: &'static str,
    work: Work,
}

/// How a task answers.
#[derive(Clone, Copy)]
enum Work {
    /// Once, from its whole input.
    Once(fn(Vec<u8>) -> Vec<u8>),
    /// For each pull, from a source opened over its input.
    Pulled(fn(Vec<u8>) -> Box<dyn Source>),
}

/// What a pulled task's child opens over the input [`Bounded::open`] gives, and answers each
/// [`Pulled::pull`] from.
pub trait Source {
    /// The answer to `request`, or `None` where the source has ended.
    fn pull(&mut self, request: Vec<u8>) -> Option<Vec<u8>>;
}

impl Task {
    /// The task named `name`, answered once by `work` from the input [`Bounded::run`] gives.
    #[must_use]
    pub const fn new(name: &'static str, work: fn(Vec<u8>) -> Vec<u8>) -> Self {
        Self {
            name,
            work: Work::Once(work),
        }
    }

    /// The task named `name`, whose child opens its source by `open` over the input
    /// [`Bounded::open`] gives, then answers each [`Pulled::pull`] from it until the program lets
    /// it go.
    #[must_use]
    pub const fn pulled(name: &'static str, open: fn(Vec<u8>) -> Box<dyn Source>) -> Self {
        Self {
            name,
            work: Work::Pulled(open),
        }
    }
}

impl fmt::Debug for Task {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Task").field(&self.name).finish()
    }
}

/// Which of `tasks` a process started with `arguments` (its own name left out) is to answer.
#[derive(Debug, PartialEq, Eq)]
enum Routed<'a> {
    /// It was not started as a bounded child.
    NotChild,
    /// It was, for a task it was not given.
    Unknown,
    /// It was, for this task.
    Task(&'a Task),
}

impl PartialEq for Task {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Task {}

fn routed(arguments: impl IntoIterator<Item = OsString>, tasks: &[Task]) -> Routed<'_> {
    let mut arguments = arguments.into_iter();
    if arguments.next().as_deref() != Some(OsStr::new(BOUNDED)) {
        return Routed::NotChild;
    }
    let named = arguments.next();
    tasks
        .iter()
        .find(|task| named.as_deref() == Some(OsStr::new(task.name)))
        .map_or(Routed::Unknown, Routed::Task)
}

/// Answers a [`Bounded`] task where this process was started as its child, and returns the code
/// `main` returns with; returns `None` otherwise, at once. Called first in `main`, before anything
/// else the program does, which the child would otherwise do too.
#[must_use]
pub fn serve(tasks: &[Task]) -> Option<ExitCode> {
    served(tasks).map(ExitCode::from)
}

/// Answers a [`Bounded`] task where this process was started as its child, and ends the process
/// there; returns otherwise, at once. For a library that runs the program's loop and answers its
/// own tasks before the program's window, where `main` does not see the code [`serve`] gives.
pub fn end_if_served(tasks: &[Task]) {
    if let Some(code) = served(tasks) {
        #[allow(
            clippy::exit,
            reason = "the child ends where it answered, before the program it is a copy of goes on; `ExitCode::exit_process` is unstable"
        )]
        std::process::exit(i32::from(code));
    }
}

/// The code a child ends with once it has answered its task, or `None` where this process is no
/// child.
fn served(tasks: &[Task]) -> Option<u8> {
    let task = match routed(std::env::args_os().skip(1), tasks) {
        Routed::NotChild => return None,
        Routed::Unknown => return Some(2),
        Routed::Task(task) => task,
    };
    // Nothing is answered out of confinement, whoever started this process.
    if !confined() {
        return Some(5);
    }
    match task.work {
        Work::Once(work) => {
            let mut input = Vec::new();
            if io::stdin().lock().read_to_end(&mut input).is_err() {
                return Some(3);
            }
            let answer = work(input);
            if write_framed(io::stdout().lock(), &answer).is_err() {
                return Some(4);
            }
            Some(0)
        }
        Work::Pulled(open) => Some(serve_pulls(io::stdin().lock(), io::stdout().lock(), open)),
    }
}

/// A pulled child's work: its source opened over the first frame `reader` gives, then an answer
/// written for each frame after it, until the program closes its side. Gives the code the child
/// ends with.
fn serve_pulls(
    mut reader: impl io::Read,
    mut writer: impl Write,
    open: fn(Vec<u8>) -> Box<dyn Source>,
) -> u8 {
    let Ok(Frame::Body(input)) = read_frame(&mut reader, usize::MAX) else {
        return 3;
    };
    let mut source = open(input);
    loop {
        let request = match read_frame(&mut reader, usize::MAX) {
            Ok(Frame::Closed) => return 0,
            Ok(Frame::Body(request)) => request,
            Ok(Frame::Ended) | Err(_) => return 3,
        };
        let written = match source.pull(request) {
            Some(answer) => write_framed(&mut writer, &answer),
            None => writer
                .write_all(&ENDED.to_le_bytes())
                .and_then(|()| writer.flush()),
        };
        if written.is_err() {
            return 4;
        }
    }
}

/// The step of holding the program's processes with it that the platform refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStep {
    /// The job was not made.
    Made,
    /// The job was not told to end its processes when it closes.
    Limited,
    /// The program was not put in the job.
    Joined,
    /// This platform has no side to hold them.
    Unbuilt,
}

/// Why the processes the program starts may outlive it: the step the platform refused, with its
/// code. The program runs as it would without the job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unjoined {
    /// What was refused.
    pub step: JobStep,
    /// The platform's code for it.
    pub code: i32,
}

impl fmt::Display for Unjoined {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let step = match self.step {
            JobStep::Made => "made",
            JobStep::Limited => "told to end them",
            JobStep::Joined => "joined",
            JobStep::Unbuilt => "made on this platform",
        };
        write!(
            formatter,
            "the job that ends its processes with it could not be {step} ({:#010x})",
            self.code
        )
    }
}

impl Error for Unjoined {}

/// Puts this process in a job that ends it and every process it starts once it ends, however it
/// ends: closed, killed or failed. Called once, at the program's start, before anything it does
/// starts a process. [`start_outside`] starts a process that stands outside the job.
///
/// # Errors
///
/// [`Unjoined`] where the platform refuses a step, or has no side for it; the process is then as
/// it was.
pub fn end_with_this_one() -> Result<(), Unjoined> {
    #[cfg(windows)]
    {
        windows::end_with_this_one()
    }
    #[cfg(not(windows))]
    {
        Err(Unjoined {
            step: JobStep::Unbuilt,
            code: 0,
        })
    }
}

/// The step of forgetting the program's profiles that the platform refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgetStep {
    /// The program's path was not read, or names no file.
    Named,
    /// The lock a profile is made and forgotten under was not taken.
    Locked,
    /// The profile was not deleted.
    Deleted,
    /// This platform has no side to forget them.
    Unbuilt,
}

/// Why the program's profiles were not all forgotten: the first step the platform refused, with
/// its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unforgotten {
    /// What was refused.
    pub step: ForgetStep,
    /// The platform's code for it.
    pub code: i32,
}

impl fmt::Display for Unforgotten {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let step = match self.step {
            ForgetStep::Named => "found, as the program's path was not read",
            ForgetStep::Locked => "locked",
            ForgetStep::Deleted => "deleted",
            ForgetStep::Unbuilt => "found on this platform",
        };
        write!(
            formatter,
            "a profile of the program's bounded children could not be {step} ({:#010x})",
            self.code
        )
    }
}

impl Error for Unforgotten {}

/// Deletes what the platform keeps for the program's bounded children: on Windows, the profile of
/// each of its app containers, with its folder and key. A bounded child started later makes its
/// profile again. The profiles are those of the program at this executable's path: a copy of it
/// elsewhere forgets its own.
///
/// # Errors
///
/// [`Unforgotten`] for the first profile the platform refused, after every one was tried. After
/// [`ForgetStep::Deleted`] what that profile holds is undetermined, and a second call completes it.
/// A bounded child is refused, as is a platform with no side for it.
pub fn forget_profiles() -> Result<(), Unforgotten> {
    #[cfg(windows)]
    {
        windows::forget_profiles()
    }
    #[cfg(not(windows))]
    {
        Err(Unforgotten {
            step: ForgetStep::Unbuilt,
            code: 0,
        })
    }
}

/// Deletes what the platform keeps for the bounded children of the program at `program`, as
/// [`forget_profiles`] does for this one: for a remover that is not that program, as a setup
/// removing a version is. Its profiles are named from the file's full path, so the file must still
/// stand.
///
/// # Errors
///
/// [`Unforgotten`] for the first profile the platform refused, after every one was tried, or with
/// [`ForgetStep::Named`] where `program` names no file. A platform with no side for bounded children
/// is refused.
pub fn forget_profiles_of(program: &Path) -> Result<(), Unforgotten> {
    #[cfg(windows)]
    {
        windows::forget_profiles_of(program)
    }
    #[cfg(not(windows))]
    {
        let _ = program;
        Err(Unforgotten {
            step: ForgetStep::Unbuilt,
            code: 0,
        })
    }
}

/// Forgets the profile of each of the program's slots, whatever the one before it answered, so that
/// one refusal leaves no other profile standing; the first refusal.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side forgets the profiles, and the rule is tested on every platform"
    )
)]
fn each_forgotten(
    mut forget: impl FnMut(usize) -> Result<(), Unforgotten>,
) -> Result<(), Unforgotten> {
    (0..MOST_CHILDREN)
        .map(&mut forget)
        .fold(Ok(()), Result::and)
}

/// Whether a process started outside the program's job may wait on the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waits {
    /// It inherits a handle of the program's own process, able only to wait on it and say its
    /// number, which [`starter`] gives it.
    OnThisProgram,
    /// It inherits nothing.
    OnNothing,
}

/// Starts `program` with `arguments`, in the working folder `folder`, outside the job
/// [`end_with_this_one`] holds the program in, so that it outlives the program; outside each job
/// above that one too, up to the first that does not let a process leave it, in which it stays.
/// Where `waits` is
/// [`Waits::OnThisProgram`] its arguments end with one naming a handle of this process; nothing
/// else is inherited. Answers the started process's number.
///
/// # Errors
///
/// [`Unstarted`] where the platform refused the handle or the start, such as where the program's
/// own job does not let a process leave it, or has no side for it.
pub fn start_outside(
    program: &Path,
    arguments: &[&OsStr],
    folder: &Path,
    waits: Waits,
) -> Result<u32, Unstarted> {
    #[cfg(windows)]
    {
        windows::start_outside(program, arguments, folder, waits)
    }
    #[cfg(not(windows))]
    {
        let _ = (program, arguments, folder, waits);
        Err(Unstarted {
            step: StartStep::Unbuilt,
            code: 0,
        })
    }
}

/// What came of a start answered within its bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// It ended within the bound, with this code.
    Exited(u32),
    /// It had not ended at the bound, and was ended there.
    NoExit,
}

/// Starts `program` with `arguments`, with no window and nothing inherited, and waits up to `bound`
/// for it to end: a program asks a file whether it runs at all, before it relies on it.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it refused the start, as a
/// policy refusing the file does.
pub fn answer(program: &Path, arguments: &[&OsStr], bound: Duration) -> Result<Answer, Refused> {
    #[cfg(windows)]
    {
        windows::answer(program, arguments, bound)
    }
    #[cfg(not(windows))]
    {
        answer_elsewhere(program, arguments, bound)
    }
}

#[cfg(not(windows))]
fn answer_elsewhere(
    program: &Path,
    arguments: &[&OsStr],
    bound: Duration,
) -> Result<Answer, Refused> {
    let refused = |error: io::Error| Refused::Platform {
        code: error.raw_os_error().unwrap_or(-1),
        words: error.to_string(),
    };
    let mut child = std::process::Command::new(program)
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(refused)?;
    let until = std::time::Instant::now() + bound;
    loop {
        if let Some(status) = child.try_wait().map_err(refused)? {
            return Ok(Answer::Exited(
                status.code().map_or(u32::MAX, i32::cast_unsigned),
            ));
        }
        if std::time::Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Answer::NoExit);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// What came first of a watched start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstAct {
    /// The started program made its first act ([`act_first`]).
    Acted,
    /// It ended before its first act, with this code: on Windows the loader's status where its
    /// load failed.
    Exited(u32),
    /// Neither came within the wait: it is still loading, and its start goes on.
    StillLoading,
}

/// A program started by [`start_watched`], waited on for its first act.
#[derive(Debug)]
pub struct Watched {
    #[cfg(windows)]
    side: windows::Watched,
    #[cfg(not(windows))]
    side: std::convert::Infallible,
}

impl Watched {
    /// Waits up to `wait` for the started program's first act or its end, whichever comes first.
    #[must_use]
    pub fn first_act(&self, wait: Duration) -> FirstAct {
        #[cfg(windows)]
        {
            self.side.first_act(wait)
        }
        #[cfg(not(windows))]
        {
            let _ = wait;
            match self.side {}
        }
    }
}

/// Starts `program` with `arguments` in `folder`, handing it one event, inheritable and the only
/// handle it inherits, its value in the environment variable `variable`, beside the program's own
/// environment and each of `also`. The started program sets it at its first act with
/// [`act_first`], so the starter learns that its load passed before anything of the started
/// program ran.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it refused the event or the
/// start; [`Refused::Unbuilt`] off Windows.
pub fn start_watched(
    program: &Path,
    arguments: &[&OsStr],
    folder: &Path,
    variable: &OsStr,
    also: &[(&OsStr, &OsStr)],
) -> Result<Watched, Refused> {
    #[cfg(windows)]
    {
        windows::start_watched(program, arguments, folder, variable, also)
            .map(|side| Watched { side })
    }
    #[cfg(not(windows))]
    {
        let _ = (program, arguments, folder, variable, also);
        Err(Refused::Unbuilt)
    }
}

/// What a started program's first act found.
#[derive(Debug, PartialEq, Eq)]
pub struct First {
    /// Whether its starter watched the start and is now told that the program acts.
    pub acted: bool,
    /// The value each of the other variables named held, in the order named; `None` where it held
    /// none.
    pub taken: Vec<Option<OsString>>,
}

/// The started program's first act, before it starts a thread: `variable`, the event
/// [`start_watched`] names, and each of `also`, the others a watched start hands, are taken out of
/// this program's environment, so that nothing it starts inherits them; then, where `variable`
/// named the event, the event is set and its handle let go. A program started otherwise holds no
/// such event and sets none, and still has each of `also` taken. Off Windows nothing is started
/// watched, and nothing is taken.
#[must_use]
pub fn act_first(variable: &OsStr, also: &[&OsStr]) -> First {
    #[cfg(windows)]
    {
        windows::act_first(variable, also)
    }
    #[cfg(not(windows))]
    {
        let _ = variable;
        First {
            acted: false,
            taken: also.iter().map(|_| None).collect(),
        }
    }
}

/// The environment a watched start is given: this program's own, `set` standing once each with the
/// value given whatever the program's own held under that name, case aside, in the order Windows
/// reads a block in, by name with case aside.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the program, and the rule is tested on every platform"
    )
)]
fn watched_environment(
    own: impl IntoIterator<Item = (OsString, OsString)>,
    set: &[(&OsStr, &OsStr)],
) -> Vec<(OsString, OsString)> {
    let folded = |name: &OsStr| name.to_string_lossy().to_uppercase();
    let replaced: Vec<String> = set.iter().map(|(name, _)| folded(name)).collect();
    let mut block: Vec<(OsString, OsString)> = own
        .into_iter()
        .filter(|(name, _)| !replaced.contains(&folded(name)))
        .chain(
            set.iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        )
        .collect();
    block.sort_by_cached_key(|(name, _)| folded(name));
    block.dedup_by(|later, earlier| folded(&later.0) == folded(&earlier.0));
    block
}

/// Has every library this program loads later found in the system folder alone, so that a file
/// left beside it is never loaded.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it refused;
/// [`Refused::Unbuilt`] off Windows.
pub fn load_from_system_folder() -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::load_from_system_folder()
    }
    #[cfg(not(windows))]
    {
        Err(Refused::Unbuilt)
    }
}

/// Has the platform's critical-error boxes go to this program instead of standing over her desktop,
/// for this program and every program it starts, which inherit it. Nothing off Windows.
pub fn critical_errors_to_this_program() {
    #[cfg(windows)]
    windows::critical_errors_to_this_program();
}

/// Waits up to `wait` for the process numbered `number` to end; whether it has. A process that no
/// longer stands has ended; one this program may not wait on has not been seen to end.
#[must_use]
pub fn wait_for_end(number: u32, wait: Duration) -> bool {
    #[cfg(windows)]
    {
        windows::wait_for_end(number, wait)
    }
    #[cfg(not(windows))]
    {
        let _ = (number, wait);
        false
    }
}

/// Hands the process numbered `number` the right to bring its window to the front, which the
/// person's own launch of this program gave it.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it refused, as where this
/// program holds no such right; [`Refused::Unbuilt`] off Windows.
pub fn hand_foreground(number: u32) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::hand_foreground(number)
    }
    #[cfg(not(windows))]
    {
        let _ = number;
        Err(Refused::Unbuilt)
    }
}

/// Whether this process runs confined as a bounded child is: on Windows, in an app container.
fn confined() -> bool {
    #[cfg(windows)]
    {
        windows::confined()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The program that started this one with [`Waits::OnThisProgram`].
#[derive(Debug)]
pub struct Starter {
    #[cfg(windows)]
    side: windows::Starter,
    #[cfg(not(windows))]
    side: std::convert::Infallible,
}

impl Starter {
    /// Waits at most `time` for the program that started this one to end; whether it has.
    #[must_use]
    pub fn ended(&self, time: Duration) -> bool {
        #[cfg(windows)]
        {
            self.side.ended(time)
        }
        #[cfg(not(windows))]
        {
            let _ = time;
            match self.side {}
        }
    }
}

/// The program that started this one, where its arguments end with the one [`start_outside`]
/// gave it and the handle named there is that program's; `None` otherwise. A handle that is no
/// process, or another process than the one named, is refused and left as it is.
#[must_use]
pub fn starter() -> Option<Starter> {
    let (handle, number) = waits_on(&std::env::args_os().last()?)?;
    #[cfg(windows)]
    {
        windows::starter(handle, number).map(|side| Starter { side })
    }
    #[cfg(not(windows))]
    {
        let _ = (handle, number);
        None
    }
}

/// The handle's value and the starter's number in the argument `argument`, where it is the one
/// [`start_outside`] writes.
fn waits_on(argument: &OsStr) -> Option<(usize, u32)> {
    let (handle, number) = argument.to_str()?.strip_prefix(WAITS_ON)?.split_once(':')?;
    let handle: usize = handle.parse().ok()?;
    let number: u32 = number.parse().ok()?;
    (handle != 0 && number != 0).then_some((handle, number))
}

/// The argument [`start_outside`] ends a start's arguments with.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child and reads its end, and the rule is tested on every platform"
    )
)]
fn waits_on_argument(handle: usize, number: u32) -> OsString {
    OsString::from(format!("{WAITS_ON}{handle}:{number}"))
}

/// `text`'s UTF-16 units quoted for a command line as Microsoft's C runtime reads it back: in
/// quotes, a quote escaped, and the backslashes before a quote, or before the closing one,
/// doubled.
#[cfg_attr(
    not(any(windows, test)),
    expect(
        dead_code,
        reason = "a platform's side starts the child and reads its end, and the rule is tested on every platform"
    )
)]
fn quoted(text: impl IntoIterator<Item = u16>) -> Vec<u16> {
    let quote = u16::from(b'"');
    let backslash = u16::from(b'\\');
    let mut line = vec![quote];
    let mut backslashes = 0_usize;
    for unit in text {
        if unit == backslash {
            backslashes += 1;
            continue;
        }
        let shown = if unit == quote {
            backslashes * 2 + 1
        } else {
            backslashes
        };
        line.extend(std::iter::repeat_n(backslash, shown));
        line.push(unit);
        backslashes = 0;
    }
    line.extend(std::iter::repeat_n(backslash, backslashes * 2));
    line.push(quote);
    line
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::{
        Bounds, Children, ENDED, End, Ending, Exchange, ForgetStep, Frame, MOST_CHILDREN, Room,
        Routed, Source, StartStep, Stop, Task, Unanswered, Unbounded, Unforgotten, each_forgotten,
        exchange, quoted, read_answer, read_frame, routed, serve_pulls, verdict, waits_on,
        waits_on_argument, watched_environment, write_framed,
    };

    const SECOND: Duration = Duration::from_secs(1);

    fn answered(input: Vec<u8>) -> Vec<u8> {
        input
    }

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn bounds_that_give_the_child_nothing_to_work_in_are_refused() {
        assert_eq!(Bounds::new(0, SECOND, SECOND), Err(Unbounded::NoMemory));
        assert_eq!(
            Bounds::new(1, Duration::ZERO, SECOND),
            Err(Unbounded::NoWork)
        );
        assert_eq!(
            Bounds::new(1, 2 * SECOND, SECOND),
            Err(Unbounded::WaitShorterThanWork)
        );
        assert!(Bounds::new(1, SECOND, SECOND).is_ok());
    }

    /// A reader that answers `bytes` and then blocks, as a pipe another process still holds open
    /// does: a read past the end panics, so a case fails where the answer is read too far.
    struct Held<'a>(&'a [u8]);

    impl std::io::Read for Held<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            assert!(
                !self.0.is_empty(),
                "the answer was read past what the child said"
            );
            let taken = self.0.len().min(buffer.len());
            buffer[..taken].copy_from_slice(&self.0[..taken]);
            self.0 = &self.0[taken..];
            Ok(taken)
        }
    }

    fn framed(answer: &[u8]) -> Vec<u8> {
        let mut written = Vec::new();
        write_framed(&mut written, answer).unwrap();
        written
    }

    #[test]
    fn an_answer_framed_by_the_child_is_read_back_whole_and_no_further() {
        for answer in [&b""[..], b"x", b"several bytes of an answer"] {
            let mut written = framed(answer);
            written.extend_from_slice(b"what follows is never read");
            let shown = written.len() - 26;
            assert_eq!(
                read_answer(Held(&written[..shown]), 64),
                Ok(answer.to_vec())
            );
            assert_eq!(read_answer(written.as_slice(), 64), Ok(answer.to_vec()));
        }
    }

    #[test]
    fn an_answer_shorter_than_it_says_is_torn() {
        let whole = framed(b"abcd");
        assert_eq!(read_answer(&whole[..3], 64), Err(Unanswered::Torn));
        assert_eq!(
            read_answer(&whole[..whole.len() - 1], 64),
            Err(Unanswered::Torn)
        );
    }

    #[test]
    fn an_answer_longer_than_the_bounds_allow_is_torn_before_any_room_is_taken() {
        assert_eq!(
            read_answer(Held(&framed(b"abcd")[..8]), 3),
            Err(Unanswered::Torn)
        );
        assert_eq!(
            read_answer(framed(b"abcd").as_slice(), 4),
            Ok(b"abcd".to_vec())
        );
        let mut huge = (u64::MAX - 1).to_le_bytes().to_vec();
        huge.push(1);
        assert_eq!(
            read_answer(huge.as_slice(), usize::MAX),
            Err(Unanswered::NoRoom)
        );
    }

    #[test]
    fn an_overrun_is_told_before_the_code_the_platform_ended_it_with() {
        let ended = |end| verdict(end, Ok(b"ok".to_vec()));
        assert_eq!(
            ended(End {
                overran: true,
                out_of_work: true,
                ending: Ending::Here,
                code: Some(0)
            }),
            Err(Unanswered::Overran)
        );
        assert_eq!(
            ended(End {
                out_of_work: true,
                ending: Ending::WaitPassed,
                code: Some(1),
                ..End::default()
            }),
            Err(Unanswered::OutOfWork)
        );
        assert_eq!(
            ended(End {
                ending: Ending::WaitPassed,
                code: Some(0),
                ..End::default()
            }),
            Err(Unanswered::OutOfTime)
        );
    }

    #[test]
    fn a_child_that_ends_with_a_code_is_not_answered() {
        let ended = |code| {
            verdict(
                End {
                    code,
                    ..End::default()
                },
                Ok(b"ok".to_vec()),
            )
        };
        assert_eq!(
            ended(Some(0xC000_0409)),
            Err(Unanswered::Ended { code: 0xC000_0409 })
        );
        assert_eq!(ended(None), Err(Unanswered::Ended { code: u32::MAX }));
        assert_eq!(ended(Some(0)), Ok(b"ok".to_vec()));
    }

    #[test]
    fn a_child_the_program_ended_is_told_by_what_was_read_of_it_and_never_by_its_code() {
        let ended_here = |read| {
            verdict(
                End {
                    ending: Ending::Here,
                    code: Some(1),
                    ..End::default()
                },
                read,
            )
        };
        for read in [
            Unanswered::Torn,
            Unanswered::NoRoom,
            Unanswered::OutOfTime,
            Unanswered::Unstarted {
                step: StartStep::Job,
                code: 5,
            },
        ] {
            assert_eq!(ended_here(Err(read)), Err(read));
        }
        assert_eq!(ended_here(Ok(b"ok".to_vec())), Err(Unanswered::Torn));
        assert_eq!(
            verdict(
                End {
                    overran: true,
                    ending: Ending::Here,
                    code: Some(1),
                    ..End::default()
                },
                Err(Unanswered::Torn),
            ),
            Err(Unanswered::Overran)
        );
    }

    #[test]
    fn a_stop_ends_the_child_that_runs_and_refuses_every_start_after() {
        let stop = Stop::new();
        let (ended, heard) = mpsc::channel();
        let end = |number| -> Box<dyn FnOnce() + Send> {
            let ended = ended.clone();
            Box::new(move || {
                let _ = ended.send(number);
            })
        };
        assert!(stop.running(end(1)));
        stop.finished();
        assert!(!stop.is_stopped());
        assert!(stop.running(end(2)));
        stop.clone().stop();
        assert!(stop.is_stopped());
        stop.finished();
        assert!(!stop.running(end(3)));
        stop.stop();
        assert_eq!(heard.try_iter().collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn children_kept_over_a_source_never_take_the_room_a_child_for_one_answer_needs() {
        let held = |all, pulled| Children {
            all,
            pulled,
            taken: [false; MOST_CHILDREN],
        };
        assert!(held(0, 0).admits(true));
        assert!(!held(1, 1).admits(true));
        assert!(held(1, 1).admits(false));
        assert!(held(1, 0).admits(true));
        assert!(!held(2, 0).admits(false));
        assert!(!held(2, 1).admits(true));

        let room = Room::new();
        let pulled = room.free().unwrap();
        assert!(
            room.free().is_none(),
            "a second child over a source was let in"
        );
        let once = room.waited();
        let counts = |room: &Room| {
            let held = room.held();
            (held.all, held.pulled)
        };
        assert_eq!(counts(&room), (2, 1));
        drop(pulled);
        assert_eq!(counts(&room), (1, 0));
        let again = room.free().unwrap();
        drop((once, again));
        assert_eq!(counts(&room), (0, 0));
    }

    #[test]
    fn two_children_living_at_once_are_never_confined_in_one_slot() {
        let room = Room::new();
        let pulled = room.free().unwrap();
        let once = room.waited();
        assert_ne!(pulled.slot, once.slot, "two living children share a slot");
        let freed = pulled.slot;
        drop(pulled);
        let next = room.waited();
        assert_eq!(next.slot, freed, "a child let go left its slot taken");
        assert_ne!(next.slot, once.slot, "two living children share a slot");
        drop((once, next));
        assert_eq!(room.held().taken, [false; MOST_CHILDREN]);
    }

    #[test]
    fn a_child_for_one_answer_waits_for_room_and_takes_it_when_it_is_given_back() {
        let room = Room::new();
        let (first, second) = (room.waited(), room.waited());
        let (took, taken) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                let place = room.waited();
                let _ = took.send(());
                drop(place);
            });
            assert!(
                taken.recv_timeout(Duration::from_millis(50)).is_err(),
                "a third child was let in"
            );
            drop(first);
            assert!(
                taken.recv_timeout(Duration::from_secs(10)).is_ok(),
                "room given back was not taken"
            );
        });
        drop(second);
        assert_eq!(*room.held(), Children::default());
    }

    #[test]
    fn a_pulled_child_s_frames_are_read_one_for_each_request_and_none_unasked() {
        let mut said = framed(b"first");
        said.extend(framed(b"second"));
        said.extend(framed(b"third"));
        let mut answers = std::io::Cursor::new(said);
        let mut written = Vec::new();
        let (asked, requests) = mpsc::channel();
        let (told, heard) = mpsc::channel();
        asked.send(b"one".to_vec()).unwrap();
        drop(asked);
        exchange(
            &mut written,
            &mut answers,
            b"source".to_vec(),
            &requests,
            &told,
            64,
        );
        assert_eq!(
            answers.position(),
            13,
            "frames were read that no request asked for"
        );
        assert_eq!(
            heard.try_iter().collect::<Vec<_>>(),
            [Ok(Frame::Body(b"first".to_vec()))]
        );
        let mut given = framed(b"source");
        given.extend(framed(b"one"));
        assert_eq!(written, given);
    }

    #[test]
    fn a_request_after_a_source_s_end_is_asked_again() {
        let mut said = ENDED.to_le_bytes().to_vec();
        said.extend(framed(b"from the start"));
        let (asked, requests) = mpsc::channel();
        let (told, heard) = mpsc::channel();
        asked.send(vec![1]).unwrap();
        asked.send(vec![2]).unwrap();
        drop(asked);
        exchange(
            Vec::new(),
            said.as_slice(),
            Vec::new(),
            &requests,
            &told,
            64,
        );
        assert_eq!(
            heard.try_iter().collect::<Vec<_>>(),
            [
                Ok(Frame::Ended),
                Ok(Frame::Body(b"from the start".to_vec()))
            ]
        );
    }

    #[test]
    fn a_child_that_does_not_read_holds_no_pull_past_its_wait() {
        // Larger than any pipe's buffer, so a write to a child that does not read blocks.
        let large = vec![0_u8; 1 << 22];
        for (source, request) in [(large.clone(), Vec::new()), (Vec::new(), large)] {
            let (unread, input) = std::io::pipe().unwrap();
            let (answers, answering) = std::io::pipe().unwrap();
            let (returned, pulled) = mpsc::channel();
            thread::spawn(move || {
                let exchange = Exchange::new(input, answers, source, 64).unwrap();
                let _ = returned.send(exchange.ask(request, Duration::from_millis(50)));
            });
            assert_eq!(
                pulled.recv_timeout(Duration::from_secs(10)),
                Ok(Err(Unanswered::OutOfTime)),
                "the pull was held past its wait"
            );
            drop((unread, answering));
        }
    }

    #[test]
    fn a_child_is_routed_to_the_task_it_was_started_for_alone() {
        let tasks = [Task::new("first", answered), Task::new("second", answered)];
        let started = |arguments: &[&str]| routed(arguments.iter().map(OsString::from), &tasks);
        assert_eq!(started(&[]), Routed::NotChild);
        assert_eq!(started(&["second"]), Routed::NotChild);
        assert_eq!(started(&["--pamba-bounded"]), Routed::Unknown);
        assert_eq!(started(&["--pamba-bounded", "third"]), Routed::Unknown);
        assert_eq!(
            started(&["--pamba-bounded", "second"]),
            Routed::Task(&tasks[1])
        );
    }

    #[test]
    fn the_starters_handle_is_read_only_with_its_number() {
        let written = waits_on_argument(1234, 5678);
        assert_eq!(waits_on(&written), Some((1234, 5678)));
        for argument in [
            "--pamba-waits-on=1234",
            "--pamba-waits-on=1234:",
            "--pamba-waits-on=:5678",
            "--pamba-waits-on=0:5678",
            "--pamba-waits-on=1234:0",
            "--pamba-waits-on=12a:5678",
            "--other=1234:5678",
        ] {
            assert_eq!(waits_on(OsStr::new(argument)), None, "{argument} was read");
        }
    }

    #[test]
    fn an_argument_is_quoted_as_the_c_runtime_reads_it_back() {
        assert_eq!(quoted(units("plain")), units("\"plain\""));
        assert_eq!(quoted(units("two words")), units("\"two words\""));
        assert_eq!(quoted(units(r"C:\dir\a.exe")), units(r#""C:\dir\a.exe""#));
        assert_eq!(quoted(units(r#"say "hi""#)), units(r#""say \"hi\"""#));
        assert_eq!(quoted(units(r#"a\"b"#)), units(r#""a\\\"b""#));
        assert_eq!(quoted(units(r"ends\")), units(r#""ends\\""#));
        assert_eq!(quoted(units("")), units("\"\""));
    }

    /// A pipe that gives one byte at each read.
    struct Trickle<'a>(&'a [u8]);

    impl std::io::Read for Trickle<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let Some((first, rest)) = self.0.split_first() else {
                return Ok(0);
            };
            let Some(slot) = buffer.first_mut() else {
                return Ok(0);
            };
            *slot = *first;
            self.0 = rest;
            Ok(1)
        }
    }

    /// A source that answers each pull with as many of its bytes as the request's one byte asks,
    /// and has ended once none are left.
    struct Chunks(Vec<u8>);

    impl Source for Chunks {
        fn pull(&mut self, request: Vec<u8>) -> Option<Vec<u8>> {
            if self.0.is_empty() {
                return None;
            }
            let wanted = usize::from(request.first().copied().unwrap_or(1)).min(self.0.len());
            Some(self.0.drain(..wanted).collect())
        }
    }

    fn chunks(input: Vec<u8>) -> Box<dyn Source> {
        Box::new(Chunks(input))
    }

    /// What a child's frames say, read back in order until its pipe closes.
    fn frames(mut written: &[u8]) -> Vec<Frame> {
        let mut read = Vec::new();
        loop {
            match read_frame(&mut written, 64).unwrap() {
                Frame::Closed => return read,
                frame => read.push(frame),
            }
        }
    }

    #[test]
    fn a_pulled_child_answers_each_request_from_its_source_then_says_it_has_ended() {
        let mut given = framed(b"abcde");
        for request in [[2_u8], [2], [2], [2]] {
            given.extend(framed(&request));
        }
        let mut written = Vec::new();
        assert_eq!(serve_pulls(given.as_slice(), &mut written, chunks), 0);
        assert_eq!(
            frames(&written),
            [
                Frame::Body(b"ab".to_vec()),
                Frame::Body(b"cd".to_vec()),
                Frame::Body(b"e".to_vec()),
                Frame::Ended,
            ]
        );
    }

    #[test]
    fn a_pulled_child_given_no_whole_frame_answers_nothing_and_ends_with_three() {
        let mut cut = framed(b"abcde");
        cut.extend(&framed(&[2])[..5]);
        for given in [Vec::new(), framed(b"abcde")[..6].to_vec(), cut] {
            let mut written = Vec::new();
            let code = serve_pulls(given.as_slice(), &mut written, chunks);
            assert_eq!(code, 3, "{given:?}");
            assert!(written.is_empty(), "{written:?}");
        }
    }

    #[test]
    fn the_ended_mark_is_a_source_s_end_and_never_an_answer() {
        let ended = ENDED.to_le_bytes();
        assert_eq!(read_frame(&ended[..], 64), Ok(Frame::Ended));
        assert_eq!(read_answer(&ended[..], usize::MAX), Err(Unanswered::Torn));
        assert_eq!(read_answer(&[][..], 64), Err(Unanswered::Torn));
    }

    #[test]
    fn a_pipe_that_closes_between_frames_is_closed_and_inside_a_length_is_torn() {
        assert_eq!(read_frame(&[][..], 64), Ok(Frame::Closed));
        assert_eq!(read_frame(&[3, 0, 0][..], 64), Err(Unanswered::Torn));
        let body = [7_u8; 300];
        let whole = framed(&body);
        assert_eq!(
            read_frame(Trickle(&whole[..]), 300),
            Ok(Frame::Body(body.to_vec()))
        );
    }

    #[test]
    fn every_slot_is_forgotten_past_a_refusal_and_the_first_refusal_answered() {
        let refused = |slot: usize| Unforgotten {
            step: ForgetStep::Deleted,
            code: i32::try_from(slot).unwrap_or(-1) + 1,
        };
        let mut tried = Vec::new();
        let answer = each_forgotten(|slot| {
            tried.push(slot);
            Err(refused(slot))
        });
        assert_eq!(tried, (0..MOST_CHILDREN).collect::<Vec<_>>());
        assert_eq!(answer, Err(refused(0)));
        let mut tried = 0;
        let answer = each_forgotten(|_| {
            tried += 1;
            Ok(())
        });
        assert_eq!((tried, answer), (MOST_CHILDREN, Ok(())));
    }

    #[test]
    fn a_watched_start_holds_each_set_variable_once_with_its_value_in_windows_order() {
        let own = [("zeta", "z"), ("Azkaban_Started", "7"), ("PATH", "p")]
            .map(|(name, value)| (OsString::from(name), OsString::from(value)));
        let block = watched_environment(
            own,
            &[
                (OsStr::new("AZKABAN_STARTED"), OsStr::new("42")),
                (OsStr::new("AZKABAN_FELL_BACK"), OsStr::new("press")),
            ],
        );
        let block: Vec<(&str, &str)> = block
            .iter()
            .filter_map(|(name, value)| Some((name.to_str()?, value.to_str()?)))
            .collect();
        assert_eq!(
            block,
            [
                ("AZKABAN_FELL_BACK", "press"),
                ("AZKABAN_STARTED", "42"),
                ("PATH", "p"),
                ("zeta", "z"),
            ]
        );
    }
}
