//! Pamba's addition: what the window has been sent, taken before the native event that sent it
//! ends. Windows' queue gives the window her next key ahead of work the engine puts behind it, so
//! a step that must be taken before that key is taken inside the event of the key before it.
//!
//! What a drawing takes out is let go a second later ([`keep`]).

use super::*;

/// How many times over the window's work is taken at one asking: a step's drawing may ask for the
/// keyboard, and the answer may send a message. A program that always sends itself another is left
/// to the queue after that.
const ROUNDS: usize = 8;

/// An open window's work, and where its host stands.
#[derive(Clone)]
pub(super) struct Open {
    pub(super) window: u64,
    pub(super) dispatch: Rc<WindowDispatch>,
    pub(super) drain: Rc<dyn Fn()>,
    pub(super) state: Weak<RefCell<Option<ComponentWindowState>>>,
}

thread_local! {
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
    static RESTING: RefCell<Resting> = const {
        RefCell::new(Resting {
            elements: VecDeque::new(),
            timer: None,
            runs: false,
        })
    };
}

/// How long an element a drawing has taken out is kept: far longer than an event or a movement
/// that still names it.
const REST: Duration = Duration::from_secs(1);

/// The elements taken out in the last second, in the order taken, and the timer that lets them go.
struct Resting {
    elements: VecDeque<(Instant, IInspectable)>,
    timer: Option<(DispatcherQueueTimer, windows_core::EventRevoker)>,
    /// Whether the timer has been started and has not ticked since.
    runs: bool,
}

/// `element` is being taken out of the window: it is kept for [`REST`] and then let go.
///
/// Windows still speaks of an element after it has left the tree, and ends the program where its
/// last reference went first. XAML holds the element an event is at by a bare pointer and reads it
/// after the handler (`eventmgr.cpp`, `CEventManager::RaiseRoutedEventBubbling`, at
/// `microsoft-ui-xaml` ce8220b). Its composition sends a visual news of its own movement, and
/// takes news that finds none for a broken protocol: pages of check boxes turned while their ticks
/// were drawn ended so nine times in ten. A garbage-collected program lets elements go late by
/// itself.
pub(crate) fn keep(element: IInspectable) {
    let let_go = RESTING.with_borrow_mut(|resting| {
        resting.elements.push_back((Instant::now(), element));
        resting.rested()
    });
    drop(let_go);
    start();
}

impl Resting {
    /// The elements that have rested, taken from those that rest.
    fn rested(&mut self) -> Vec<IInspectable> {
        let rested = self
            .elements
            .iter()
            .take_while(|(since, _)| since.elapsed() >= REST)
            .count();
        self.elements
            .drain(..rested)
            .map(|(_, element)| element)
            .collect()
    }
}

/// Starts the timer that lets go of what rests, where it does not already run.
fn start() {
    let started = RESTING.with_borrow_mut(|resting| -> windows_core::Result<()> {
        if resting.timer.is_none() {
            let timer = DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
            timer.SetInterval(TimeSpan::try_from(REST).unwrap())?;
            timer.SetIsRepeating(false)?;
            let tick = timer.Tick(|_, _| tick())?;
            resting.timer = Some((timer, tick));
        }
        if let (Some((timer, _)), false) = (&resting.timer, resting.runs) {
            timer.Start()?;
            resting.runs = true;
        }
        Ok(())
    });
    // The dispatcher refuses a timer only once it is shutting down.
    _ = started;
}

fn tick() {
    let (let_go, more) = RESTING.with_borrow_mut(|resting| {
        resting.runs = false;
        let rested = resting.rested();
        (rested, !resting.elements.is_empty())
    });
    // Dropped outside the borrow: an element's going calls into XAML.
    drop(let_go);
    if more {
        start();
    }
}

impl Open {
    pub(super) fn stands(self) {
        OPEN.with_borrow_mut(|open| open.push(self));
    }

    fn host<R>(&self, read: impl FnOnce(&ComponentHost) -> R) -> Option<R> {
        let state = self.state.upgrade()?;
        let state = state.try_borrow().ok()?;
        state.as_ref().map(|state| read(&state.host))
    }

    fn take(&self) -> bool {
        self.dispatch
            .run(|| {
                for _ in 0..ROUNDS {
                    (self.drain)();
                    if !self.host(ComponentHost::has_work).unwrap_or(false) {
                        break;
                    }
                }
            })
            .is_some()
    }
}

/// The window numbered `window` has closed.
pub(super) fn closed(window: u64) {
    let gone = OPEN.with_borrow_mut(|open| {
        let at = open.iter().position(|open| open.window == window)?;
        Some(open.remove(at))
    });
    // Dropped outside the borrow.
    drop(gone);
}

/// Every window has gone.
pub(super) fn clear() {
    drop(OPEN.take());
    let resting = RESTING
        .with_borrow_mut(|resting| (resting.timer.take(), std::mem::take(&mut resting.elements)));
    drop(resting);
}

/// Takes what this thread's windows have been sent, drawings and asks for the keyboard included,
/// before returning. Gives whether it was taken: inside a window's own drawing or callback nothing
/// is, and it is taken once that ends.
pub fn take_now() -> bool {
    let open = OPEN.with_borrow(Vec::clone);
    let mut taken = true;
    for open in &open {
        taken &= open.take();
    }
    taken
}

/// Has the field `element`, a text box, a password box or a box that suggests, report the text it
/// holds now, as it reports a change of it: Windows raises the change itself only later. Gives
/// whether the field is one of a window's.
pub fn report_text(element: &IInspectable) -> bool {
    let open = OPEN.with_borrow(Vec::clone);
    open.iter().any(|open| {
        open.host(|host| host.runtime().adapter().report_text(element))
            .unwrap_or(false)
    })
}
