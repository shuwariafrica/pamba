//! Pamba's addition: what the window has been sent, taken before the native event that sent it
//! ends. Windows' queue gives the window her next key ahead of work the engine puts behind it, so
//! a step that must be taken before that key is taken inside the event of the key before it.
//!
//! XAML holds the element an event is at by a bare pointer while its handler runs, and reads it
//! after (`eventmgr.cpp`, `CEventManager::RaiseRoutedEventBubbling`, at `microsoft-ui-xaml`
//! ce8220b). So an element taken out inside an event is kept until the event has ended.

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
    /// The elements taken out inside the event Windows is raising; none outside one.
    static KEPT: RefCell<Option<Vec<IInspectable>>> = const { RefCell::new(None) };
}

/// `element` is being taken out: inside an event, it is kept until the event has ended.
pub(crate) fn keep(element: impl FnOnce() -> Option<IInspectable>) {
    if KEPT.with_borrow(Option::is_some)
        && let Some(element) = element()
    {
        KEPT.with_borrow_mut(|kept| kept.as_mut().map(|kept| kept.push(element)));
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
                KEPT.set(Some(Vec::new()));
                for _ in 0..ROUNDS {
                    (self.drain)();
                    if !self.host(ComponentHost::has_work).unwrap_or(false) {
                        break;
                    }
                }
                let kept = KEPT.take().unwrap_or_default();
                if !kept.is_empty() {
                    // Run from the window's queue, and so once the event has ended.
                    UiCallback::once(move || drop(kept)).unwrap().wake();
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
    drop(KEPT.take());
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
