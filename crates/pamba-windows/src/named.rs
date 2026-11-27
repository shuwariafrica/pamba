//! The controls and places a drawing names, and the keyboard stood at one of them.
//!
//! A program's logic names no control: it asks, as an effect, for the keyboard to stand at a place
//! of its own naming. The drawing gives that name to a control, or to a place round a part of the
//! window, and the ask is carried out once the drawing that follows the step stands, since that
//! drawing may be the one that first shows it. Which of a control and a place is asked is the
//! loop's rule, kept by [`Places`]. Asked the keyboard, a place's border passes the ask to the
//! first control inside it that can take it (`microsoft-ui-xaml`, `focusmgr.cpp`,
//! `SetFocusedElement`), so a place reaches a control the reactor gives no reference, such as its
//! date picker. The names are kept for the window that stands on this thread.
//!
//! Windows does not always show a control in the drawing that holds it. What an expander holds
//! stays collapsed until the expander's opening begins, and that is after the expander has
//! told of being opened (`microsoft-ui-xaml`, `Expander.cpp`, `OnIsExpandedPropertyChanged`,
//! and the state `ExpandDown` of `Expander.xaml`). A control that is not shown cannot take the
//! keyboard, and Windows refuses the ask. So an ask Windows refuses is made again after a
//! [`PAUSE`], [`RETRIES`] times at most, and is given up when the person's own hand acts in the
//! window, by a pointer's press or a key going down, or the program asks for another place. A
//! control taking the keyboard gives nothing up: Windows moves the keyboard by itself too, as it
//! puts it back on a menu's button while the menu closes.

use std::cell::RefCell;
use std::fmt::Debug;
use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;
use std::time::Duration;

use pamba::{Places, Slip};
use windows_reactor::ElementRef;

/// How many times an ask Windows refuses is made again, where the person's own hand has not given
/// it up first. With [`PAUSE`] it bounds the wait at about a quarter of a second: Windows shows
/// what was opened within a frame or two, and a slow computer takes several.
const RETRIES: u8 = 6;

/// How long after Windows refuses an ask it is made again: two or three frames, in which a press or
/// a key of the person's gives it up.
pub(crate) const PAUSE: Duration = Duration::from_millis(40);

struct Named {
    places: Places<ElementRef>,
    /// Whether a control of the window has held the keyboard yet. Until one has, the window's
    /// content may not be on the screen, and no control of it can take the keyboard.
    taken: bool,
    /// The control of an ask Windows refused before any control had held the keyboard: asked once
    /// more when one first does.
    waits: Option<ElementRef>,
    /// Asks the window to call [`retry`] after a [`PAUSE`].
    pause: Rc<dyn Fn()>,
}

/// What follows Windows' answer to the keyboard's ask once a drawing stands: taken once.
type Then = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

/// What follows Windows' answer to an ask.
enum Next {
    /// The control is asked once more, now.
    Now(ElementRef),
    /// The ask is made again after a pause.
    Pause(Rc<dyn Fn()>),
}

thread_local! {
    /// The names of the window that stands on this thread; none where no window does.
    static NAMED: RefCell<Option<Named>> = const { RefCell::new(None) };
}

/// The window stands on this thread. `pause` asks it to call [`retry`] after a [`PAUSE`].
pub(crate) fn stands(pause: impl Fn() + 'static) {
    NAMED.with_borrow_mut(|named| {
        *named = Some(Named {
            places: Places::with_retries(RETRIES),
            taken: false,
            waits: None,
            pause: Rc::new(pause),
        });
    });
}

/// The window has gone, and its names with it.
pub(crate) fn gone() {
    NAMED.with_borrow_mut(|named| *named = None);
}

/// Runs `make` with names of its own, which no window stands for and no ask of which is carried
/// out; the names of a window standing on this thread are as they were once it returns, or once
/// it unwinds.
pub(crate) fn apart<T>(make: impl FnOnce() -> T) -> T {
    struct Restore(Option<Named>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let standing = self.0.take();
            NAMED.with_borrow_mut(|named| *named = standing);
        }
    }
    let _restore = Restore(NAMED.with_borrow_mut(|named| {
        named.replace(Named {
            places: Places::with_retries(RETRIES),
            taken: false,
            waits: None,
            pause: Rc::new(|| ()),
        })
    }));
    make()
}

/// Makes one drawing: the names `draw` gives are kept, and those the drawing before gave and this
/// one did not are dropped. Gives what `draw` made, the count of asks made so far, and the slips
/// of the drawing that are news.
pub(crate) fn drawing<T>(draw: impl FnOnce() -> T) -> (T, u64, Vec<Slip>) {
    NAMED.with_borrow_mut(|named| {
        if let Some(named) = named {
            named.places.begin();
        }
    });
    // Not borrowed while the program draws: its drawing calls `named` and `place`.
    let drawn = draw();
    let (asks, told) = NAMED.with_borrow_mut(|named| {
        named.as_mut().map_or((0, Vec::new()), |named| {
            let told = named.places.end();
            (named.places.asks(), told)
        })
    });
    (drawn, asks, told)
}

/// Carries out the newest ask, where one waits for this drawing: the control the drawing gave that
/// name is asked to take the keyboard, else the place. `then` follows Windows' answer to the ask,
/// whichever it is, and follows at once where no ask is made.
pub(crate) fn carry_out(then: impl FnOnce() + 'static) {
    let asked = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        let control = named.places.take_asked()?;
        Some((control, named.taken))
    });
    let Some((control, taken)) = asked else {
        then();
        return;
    };
    // Shared with the answer, which the reactor may call more than once and may never call.
    let then: Then = Rc::new(RefCell::new(Some(Box::new(then))));
    let after = Rc::clone(&then);
    let again = control.clone();
    let queued = control.request_focus_result(move |answer| {
        answered(&again, taken, matches!(answer, Ok(true)));
        let then = after.borrow_mut().take();
        if let Some(then) = then {
            then();
        }
    });
    // Where the control is not on the screen the ask is not even queued, and there is no answer
    // to follow.
    if !queued {
        let then = then.borrow_mut().take();
        if let Some(then) = then {
            then();
        }
    }
}

/// Windows has answered an ask: the control took the keyboard, or it did not. An ask refused
/// before any control of the window had held the keyboard was made before the window's content
/// could take it: it is made once more when the content can. An ask refused after that names a
/// control Windows does not show yet: it is made again after a pause, [`RETRIES`] times at most.
fn answered(control: &ElementRef, taken_when_asked: bool, took: bool) {
    let next = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        if took {
            named.taken = true;
            return None;
        }
        if taken_when_asked {
            return named
                .places
                .retry_later()
                .then(|| Next::Pause(Rc::clone(&named.pause)));
        }
        if named.places.is_asked() {
            // The program has asked for another place since.
            return None;
        }
        if named.taken {
            return Some(Next::Now(control.clone()));
        }
        named.waits = Some(control.clone());
        None
    });
    match next {
        Some(Next::Now(control)) => {
            let _ = control.request_focus();
        }
        // Not borrowed while the window is told: it is told through the reactor.
        Some(Next::Pause(pause)) => pause(),
        None => {}
    }
}

/// The pause after a refused ask is over: the ask is made again, of the control the newest
/// drawing gives its name, else the place.
pub(crate) fn retry() {
    let control = NAMED.with_borrow_mut(|named| named.as_mut()?.places.take_retry());
    if let Some(control) = control {
        let again = control.clone();
        let _ = control.request_focus_result(move |answer| {
            answered(&again, true, matches!(answer, Ok(true)));
        });
    }
}

/// A control of the window holds the keyboard. The first time, an ask that waited for the
/// window's content is carried out. An ask that is to be made again stays: Windows also moves the
/// keyboard by itself, and only [`by_hand`] gives the ask up.
pub(crate) fn took() {
    let waited = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        named.taken = true;
        named.waits.take()
    });
    if let Some(control) = waited {
        let _ = control.request_focus();
    }
}

/// The person's own hand has acted in the window's content: a pointer went down, or a key that was
/// not already held. An ask that was to be made again is given up, since she has gone on from
/// where the step left her.
pub(crate) fn by_hand() {
    NAMED.with_borrow_mut(|named| {
        if let Some(named) = named {
            named.places.give_up();
        }
    });
}

/// A reference for the control this drawing calls `name`, to give the control with
/// `element_ref`.
///
/// The name is the program's own: any value that can be compared and hashed, such as a case of an
/// enum of the places its logic speaks of. The control keeps the name for as long as each drawing
/// gives it. Where one drawing gives a name to more than one control, the first in the drawing's
/// order keeps it and an ask of the name reaches it; each later one has a reference of its own,
/// which no ask reaches. The drawing's end tells of it once, through the window's
/// [`on_told`](crate::Window::on_told), and [`slips`](crate::slips) reads it in a case with no
/// window. The place told is the line of the program's code that called this, so a function of
/// the program's that calls it for the drawing is `#[track_caller]`, for the place told to be the
/// drawing's. The same name may also be given to a [`place`](crate::place), and [`focus`] then
/// asks the control.
///
/// Called while no window of the program is being drawn, it gives a reference that stands for no
/// control.
///
/// ```no_run
/// use pamba_windows::ui::Button;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     Pay,
/// }
///
/// // In the drawing: the press the keyboard is asked to stand at.
/// let pay = Button::new().content("Pay").element_ref(&pamba_windows::named(Place::Pay));
///
/// // Where the program's effect is performed.
/// pamba_windows::focus(Place::Pay);
/// ```
#[must_use]
#[track_caller]
pub fn named<K: Hash + Eq + Debug + 'static>(name: K) -> ElementRef {
    let at = Location::caller();
    NAMED.with_borrow_mut(|named| match named {
        Some(named) => named.places.named(name, at, ElementRef::new),
        None => ElementRef::new(),
    })
}

/// The reference a place's border carries for the place this drawing calls `name`; one that
/// stands for nothing while no window of the program is being drawn.
#[track_caller]
pub(crate) fn place<K: Hash + Eq + Debug + 'static>(name: K) -> ElementRef {
    let at = Location::caller();
    NAMED.with_borrow_mut(|named| match named {
        Some(named) => named.places.place(name, at, ElementRef::new),
        None => ElementRef::new(),
    })
}

/// Asks for the keyboard to stand at what the drawing calls `name`: what a program's effect comes
/// to where its logic, having answered something the person did, says where she goes on from.
///
/// Where the drawing gives the name to a control with [`named`], that control is asked. Where it
/// gives the name to no control and to a [`place`](crate::place), the keyboard goes to the first
/// control inside the place that takes it, in Windows' own order: a place reaches a control the
/// layer gives no reference, such as [`CalendarDatePicker`](crate::ui::CalendarDatePicker), and a
/// part of the window whose first control is the drawing's to decide.
///
/// Called while an effect is performed, on the window's thread. It is carried out once the
/// drawing that follows the step stands, so the control or the place may be one that drawing
/// shows for the first time. An ask made as the program starts, by an effect of its
/// construction, is carried out when the window's content first takes the keyboard. Of several
/// asks in one step the last is carried out. An ask of a place whose control already holds the
/// keyboard leaves it there.
///
/// The control may also be one Windows shows a moment after the step, as it shows what an
/// expander holds once the expander's opening begins. Windows refuses the keyboard to a control
/// it does not show, so a refused ask is made again 40 milliseconds later, six times at most, of
/// what the newest drawing then gives the name. It is given up when the person presses a pointer
/// or a key in the window, since she has then gone on by her own hand, and when the program asks
/// for another place.
///
/// The keyboard stays where it is where no window of the program stands on this thread, where the
/// drawing gives the name to nothing, where a place holds nothing that takes the keyboard, and
/// where nothing asked can take it within that time.
///
/// ```no_run
/// use pamba_windows::ui::CalendarDatePicker;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     Expiry,
/// }
///
/// // In the drawing: a day's control, which takes no name of its own, in a place.
/// let expiry = pamba_windows::place(Place::Expiry, CalendarDatePicker::new());
///
/// // Where the program's effect is performed: the keyboard goes to the day's control.
/// pamba_windows::focus(Place::Expiry);
/// ```
pub fn focus<K: Hash + Eq + 'static>(name: K) {
    NAMED.with_borrow_mut(|named| {
        if let Some(named) = named {
            named.places.ask(name);
            named.waits = None;
        }
    });
}
