//! XAML itself, reached beside the reactor through bindings of Pamba's own.
//!
//! The reactor offers no call that brings an element into view. XAML has one, and what Pamba
//! calls of XAML for it, and to say words to a screen reader, is bound by `tools/bind` from the
//! metadata the reactor's own bindings are written from. This module is the only one that names
//! those bindings.
//!
//! It adds no child to anything the reactor draws, and keeps no reference that holds one alive from
//! one call to the next. Of what the reactor draws it changes only what a rule of the person's input
//! asks: the keyboard's mark on each element that takes the keyboard, outside its edge as Windows
//! marks a button; a one-line field's selection as the keyboard comes to it; what she typed ahead of
//! a field, typed into it when it comes; a control's capture of a press she did not see, let go; the
//! rectangle a stop is brought into view by, widened by the mark's room; and selectable text she
//! reaches inside a border whose copies are protected, made unselectable (`copies`). Besides, it
//! calls what her own input or her screen reader could have caused, a scroll and words said, with
//! the layout XAML would make on its next pass before a scroll; refuses the keyboard's leaving a
//! control where [`keep`](crate::windows::keep) says the keyboard stays; and hears at the root, for handled
//! events too, what each press is made of: a pointer going down and ending, a key's preview, and
//! each frame drawn; and a key going down, which it takes where the key copies. What it keeps of
//! XAML, the window's root and the registrations of its handlers, is kept for the thread the window
//! stands on, and let go with the window; of a control it keeps only an identity to compare, and of
//! text it made unselectable a weak reference.

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread::LocalKey;

use windows_core::{EventRevoker, HSTRING, IInspectable, IUnknown, Interface as _, Ref, Weak};
use windows_reactor::ElementRef;

use crate::windows::begins::Begins;

use self::agile::boxed;
use self::bindings::{
    AutomationNotificationKind, AutomationNotificationProcessing, AutomationPeer,
    AutomationProperties, Border, BringIntoViewOptions, Button, CharacterReceivedRoutedEventArgs,
    CompositionTarget, Control as XamlControl, DependencyObject, DispatcherQueue,
    DispatcherQueueHandler, DispatcherQueuePriority, FlyoutBase, FocusManager,
    FocusManagerGotFocusEventArgs, FocusState, FrameworkElement, FrameworkElementAutomationPeer,
    GettingFocusEventArgs, KeyEventHandler, KeyRoutedEventArgs, LosingFocusEventArgs, PasswordBox,
    PointerEventHandler, PointerRoutedEventArgs, Popup, RadioButtons, Rect, RichEditBox,
    RichTextBlock, RoutedEvent, RoutedEventArgs, ScrollView, ScrollViewer, TextBlock, TextBox,
    TypedEventHandler, UIElement, Visibility, VisualTreeHelper, XamlRoot,
};
use crate::windows::clock;
use crate::windows::copies::{Around, Struck};
use crate::windows::keep::{self, Moved, Place};
use crate::windows::press::Put;
use crate::windows::press::{Asking, At, Code, Key, Paired, Pairing, Shown};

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
mod bindings;

pub(crate) mod act_row;
pub(crate) mod agile;
mod arrival;
mod calendar;
pub(crate) mod carry;
mod compact;
pub(crate) mod deck;
pub(crate) mod fields;
pub(crate) mod flow;
pub(crate) mod letters;
pub(crate) mod lines;
pub(crate) mod onward;
pub(crate) mod pasting;
pub(crate) mod pictures;
pub(crate) mod seen;
pub(crate) mod table;
pub(crate) mod things;
pub(crate) mod tips;
pub(crate) mod turning;
pub(crate) mod typing;
pub(crate) mod unheld;
pub(crate) mod voice;
pub(crate) mod wheel;

/// How far outside a stop's edge Windows' own button styles draw the keyboard's mark, in view
/// pixels: the mark the layer gives what is no control.
pub(crate) const MARK_OUTSET: f64 = 3.0;

/// The room the widest mark of Windows' own controls takes outside a stop's edge, across and down,
/// in view pixels: a check box's, a radio button's and a toggle switch's, whose styles draw it at
/// `-7,-3,-7,-3`. A scrolling area keeps it around its content, so that no mark is cut at its edge.
pub(crate) const MARK_ROOM: (f64, f64) = (7.0, 3.0);

/// The activity every word said is raised under, so that a screen reader or a listener can tell
/// them from what other programs say.
const ACTIVITY: &str = "pamba.announce";

/// What this thread's window has of XAML.
struct Held {
    /// The window's root, once a control of it has first taken the keyboard.
    root: Option<XamlRoot>,
    /// The root's handlers of what a press is made of, once the root is known; none where XAML
    /// refused one, and every click is then an invoke.
    hearing: Option<Hearing>,
    /// The handler of XAML's static event, removed when this is dropped.
    _listening: EventRevoker,
    /// The handler that refuses the keyboard's leaving, removed when this is dropped; none where
    /// XAML refused the registration, and the keyboard then moves as XAML moves it.
    _keeping: Option<EventRevoker>,
    /// The handler of the keyboard's getting a control, removed when this is dropped; none where
    /// XAML refused the registration, and a field is then heard from the keyboard's arrival.
    _getting: Option<EventRevoker>,
    /// Called the first time the root is known.
    reached: fn(),
    /// What needs the root and came before it was known, in the order it came: carried out once
    /// it is known, after `reached`.
    waiting: Vec<Box<dyn FnOnce()>>,
}

thread_local! {
    /// What the window that stands on this thread has of XAML; nothing where no window does.
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
    /// What the open popup shows that the keyboard stands in, where it stands in one.
    static ENTERED: RefCell<Option<Weak<DependencyObject>>> = const { RefCell::new(None) };
    /// Whether a refused ask or beginning waits for the window to change what it shows.
    static RETRY_DUE: Cell<bool> = const { Cell::new(false) };
}

/// A refused ask or beginning is to be made again once the window's content is next laid out or a
/// drawing next stands, whichever comes first.
pub(crate) fn retry_when_changed() {
    RETRY_DUE.set(true);
}

/// The window may show what it did not: a refused ask or beginning that waits is made again, at the
/// dispatcher's next turn, outside the layout or the drawing that changed it.
fn retry_due() {
    if RETRY_DUE.replace(false) {
        put(crate::windows::named::retry);
    }
}

/// The window stands on this thread: the root of its content is learnt the first time a control
/// of it takes the keyboard, and `reached` is called then, once, and what waited for the root
/// ([`when_reached`]) carried out after it; and from now the keyboard stays where [`keep::keeps`]
/// says.
///
/// The argument-free read of the focused element gives nothing in a desktop program
/// (`microsoft-ui-xaml`, `FocusManager.cpp`, `GetFocusedElement`), so the root is learnt from the
/// static event XAML's core raises for the thread when a control takes the keyboard
/// (`DXamlCore.cpp`, `OnFocusManagerGotFocusEvent`).
pub(crate) fn stands(reached: fn()) {
    // XAML raises the event on this thread, and the handler reaches what is held through it alone.
    let listening = FocusManager::GotFocus(|_, focused| took(focused.as_ref()));
    // Raised on this thread before the keyboard leaves a control, and refused inside the handler.
    let keeping = FocusManager::LosingFocus(|_, losing| leaving(losing.as_ref())).ok();
    // Raised on this thread as the keyboard moves, before the input that follows the move.
    let getting = FocusManager::GettingFocus(|_, getting| {
        if getting.as_ref().is_some_and(first_showing) {
            return;
        }
        if let Some(getting) = getting.as_ref() {
            kept_inside(getting);
            passes_over(getting);
        }
        // First, so that what follows hears the element the keyboard now gets.
        if let Some(getting) = getting.as_ref() {
            calendar::getting(getting);
        }
        let element = getting
            .as_ref()
            .and_then(|getting| getting.NewFocusedElement().ok())
            .map(IInspectable::from);
        // Before the keyboard lands, so that no key of hers selects what she may not copy.
        text_reached(element.clone());
        pasting::reached(element.as_ref());
        fields::heard(element);
        if let Some(getting) = getting.as_ref() {
            arrival::getting(getting);
            letters::getting(getting);
            typing::got();
            seen::getting(getting);
            typing::getting(getting);
        }
    })
    .ok();
    HELD.with_borrow_mut(|held| {
        *held = listening.ok().map(|listening| Held {
            root: None,
            hearing: None,
            _listening: listening,
            _keeping: keeping,
            _getting: getting,
            reached,
            waiting: Vec::new(),
        });
    });
}

/// The window has gone: the handlers are removed, the root let go, and the fields heard let go
/// with every press held for them.
pub(crate) fn gone() {
    let held = HELD.with_borrow_mut(Option::take);
    // Dropped outside the borrow: removing the handler calls into XAML.
    drop(held);
    // A held-back move holds a native element strongly: it goes before the window does.
    drop(HELD_BACK.take());
    BEGIN.set(None);
    SPOKEN.set(Spoken::Never);
    CONTENT_MOVED.set(false);
    OPENING.set(false);
    drop(ENTERED.take());
    drop(OPENED_ON.take());
    drop(LATER.take());
    ASK_COMING.set(false);
    drop(AFTER_ASK.take());
    INSIDE.set(None);
    fields::gone();
    typing::gone();
    seen::gone();
    arrival::gone();
    carry::gone();
    unheld::gone();
    PAIRING.with_borrow_mut(Pairing::forget);
    AWAITED.with_borrow_mut(Vec::clear);
    MADE.with_borrow_mut(Vec::clear);
    MOVED_OVER.set(0);
    for wait in [Wait::Press, Wait::News] {
        wait.set(Shown::Unwatched);
        wait.let_go();
    }
}

fn took(focused: Option<&FocusManagerGotFocusEventArgs>) {
    let element = focused
        .and_then(|focused| focused.NewFocusedElement().ok())
        .map(IInspectable::from);
    if let Some(element) = &element {
        // A popup opened over the window has taken the keyboard: an ask still waiting, and the
        // keys held for it, end as they do at her own move, so no key of hers is kept from what
        // she sees holding the keyboard.
        if crate::windows::named::pending() && seen::came_into_popup_unasked(element) {
            typing::moved(clock::now());
        }
        arrival::arrived(element);
        deck::landed(element);
    }
    // The keyboard can come with no getting raised, so its arrival is heard too.
    fields::heard(element);
    if let Some(root) = focused
        .and_then(|focused| focused.NewFocusedElement().ok())
        .and_then(|element| element.cast::<UIElement>().ok())
        .and_then(|element| element.XamlRoot().ok())
    {
        learnt(root);
    }
}

/// The window's root is known: where it was not known before, it is held, the root's hearing made,
/// `reached` called and what waited for the root carried out, in the order it waited.
fn learnt(root: XamlRoot) {
    let first = HELD.with_borrow_mut(|held| {
        let held = held.as_mut().filter(|held| held.root.is_none())?;
        held.hearing = root.Content().and_then(Hearing::new).ok();
        held.root = Some(root);
        Some((held.reached, std::mem::take(&mut held.waiting)))
    });
    // Not borrowed while the layer carries out what waited: it reaches the root through here.
    if let Some((reached, waiting)) = first {
        reached();
        for work in waiting {
            work();
        }
    }
}

/// Keeps the handler `made` gives on its element for as long as the element lives. A revoker holds
/// the element itself, so one forgotten would keep the element, and all it holds, for good.
fn kept(made: windows_core::EventRevoker) {
    let _ = made.into_token();
}

/// Carries out `work`, which needs the window's root, now where the root is known, and once it is
/// known where it is not yet; not at all where no window stands.
pub(crate) fn when_reached(work: impl FnOnce() + 'static) {
    let now = HELD.with_borrow_mut(|held| {
        let held = held.as_mut()?;
        if held.root.is_some() {
            return Some(work);
        }
        held.waiting.push(Box::new(work));
        None
    });
    // Not borrowed while it runs: it reaches the root through here.
    if let Some(work) = now {
        work();
    }
}

/// The keyboard is about to leave a control: the leaving is refused where the keyboard stays.
///
/// The content each place is judged against is the window's own, read from the element itself,
/// since the keyboard can move before the root is learnt.
fn leaving(losing: Option<&LosingFocusEventArgs>) {
    let Some(losing) = losing else { return };
    // Windows giving the keyboard back to a row's act it held as the row's acts changed would
    // undo the step's ask that took it from there.
    let unknown = |element: windows_core::Result<DependencyObject>| {
        element
            .ok()
            .and_then(|element| element.cast::<IUnknown>().ok())
    };
    if act_row::gives_back_against_ask(
        unknown(losing.OldFocusedElement()).as_ref(),
        unknown(losing.NewFocusedElement()).as_ref(),
    ) {
        let _ = losing.TryCancel();
        return;
    }
    // While a row makes its acts anew, Windows' move off one it replaces is held back, and the
    // row lands the keyboard itself, unless a step's ask waits to.
    if act_row::patching() && !ASK_COMING.get() {
        let _ = losing.TryCancel();
        return;
    }
    // While a drawing is applied, Windows' own move off what it takes out is held back: a step's
    // ask, else a deck's carry, else the rule for what the drawing took out ([`drawing_stood`])
    // brings the keyboard where it goes, and a screen reader hears that move alone.
    if seen::applying() || act_row::patching() {
        if losing.TryCancel().unwrap_or(false) {
            let element = |element: windows_core::Result<DependencyObject>| {
                element
                    .ok()
                    .and_then(|element| element.cast::<UIElement>().ok())
            };
            let from = element(losing.OldFocusedElement());
            let to = element(losing.NewFocusedElement()).and_then(|to| to.downgrade().ok());
            // XAML may raise the leaving more than once for one removal, the later without a
            // target: the first holder and the last target Windows named are kept.
            HELD_BACK.with_borrow_mut(|held| {
                let held = held.get_or_insert(HeldBack {
                    from: None,
                    to: None,
                });
                held.from = held.from.take().or(from);
                held.to = to.or_else(|| held.to.take());
            });
        }
        return;
    }
    let from = losing.OldFocusedElement().ok();
    let to = losing.NewFocusedElement().ok();
    let Some(content) = [to.as_ref(), from.as_ref()]
        .into_iter()
        .flatten()
        .find_map(content_of)
    else {
        return;
    };
    let moved = match losing.FocusState() {
        Ok(FocusState::Pointer) => Moved::Pointer,
        Ok(FocusState::Keyboard) => Moved::Keys,
        Ok(FocusState::Programmatic) => Moved::Program,
        _ => Moved::Released,
    };
    if keep::keeps(
        moved,
        place(from.as_ref(), &content),
        place(to.as_ref(), &content),
    ) {
        // Where XAML will not cancel this leaving, the keyboard moves as it would have.
        let _ = losing.TryCancel();
    }
}

/// A drawing's move held back for a waiting ask: what held the keyboard as the drawing took it
/// out, and where Windows was taking the keyboard.
struct HeldBack {
    /// Held strongly until the ask ends: the drawing has let go of it, and XAML still names it as
    /// what holds the keyboard.
    from: Option<UIElement>,
    to: Option<Weak<UIElement>>,
}

/// Where the control holding the keyboard stands: the tag of the innermost deck part it stands in,
/// or none where it stands in none and its place is told from the window's content; and the place
/// of each element on the way down from there to the control among its parent's children.
struct Spot {
    part: Option<Rc<str>>,
    path: Vec<i32>,
}

/// What held the keyboard as a drawing began: the mark of the layer's that names it, and where it
/// stood.
#[derive(Default)]
struct Began {
    mark: Option<String>,
    spot: Option<Spot>,
}

thread_local! {
    /// What held the keyboard as the drawing being applied began.
    static BEGAN: RefCell<Began> = RefCell::new(Began::default());
}

/// A drawing begins: what holds the keyboard is read now, before the drawing changes the window,
/// for a drawing that takes the holder out. By the time Windows tells of the holder's leaving, the
/// drawing has taken it from its parent's children, and a list it stood in has closed with its
/// control. Costs the holder's depth, and the places before it among its parent's children at each
/// step.
pub(crate) fn drawing_begins() {
    let began = root()
        .and_then(|window| {
            let focused = FocusManager::GetFocusedElementWithRoot(&window)
                .ok()?
                .cast::<DependencyObject>()
                .ok()?;
            Some(Began {
                mark: mark_of(&window, &focused),
                spot: spot_of(focused, &window.Content().ok()?.cast().ok()?),
            })
        })
        .unwrap_or_default();
    BEGAN.set(began);
}

/// The first mark of the layer's met walking up from `holder` that the drawing standing now gives a
/// control, where that mark holds the holder: from a list's item to the list that opened it.
fn mark_of(window: &XamlRoot, holder: &DependencyObject) -> Option<String> {
    let popups = open_popups(window);
    let start = holder.clone();
    let found = climb(start, &popups, |element| {
        let id = AutomationProperties::GetAutomationId(element)
            .ok()?
            .to_string_lossy();
        let (_, holds) = crate::windows::named::marked(&id)?;
        Some((holds == crate::windows::named::Holds::Own || element == holder).then_some(id))
    });
    match found {
        Climbed::Found(mark) => mark,
        Climbed::Outside | Climbed::Flyout => None,
    }
}

/// Where `holder` stands in the innermost deck part it stands in, else in `content`, the window's:
/// none where it stands in neither, as in a flyout. The climb reads one identifier a step.
fn spot_of(holder: DependencyObject, content: &DependencyObject) -> Option<Spot> {
    let mut chain = vec![holder];
    let part = loop {
        let at = chain.last()?;
        if let Some(part) = deck::part_tag_of(at) {
            break Some(part);
        }
        if at == content {
            break None;
        }
        let parent = VisualTreeHelper::GetParent(at).ok()?;
        chain.push(parent);
    };
    let path = chain
        .windows(2)
        .rev()
        .map(|pair| {
            let [child, parent] = pair else { return None };
            let count = VisualTreeHelper::GetChildrenCount(parent).ok()?;
            (0..count).find(|&index| {
                VisualTreeHelper::GetChild(parent, index).is_ok_and(|found| found == *child)
            })
        })
        .collect::<Option<Vec<i32>>>()?;
    Some(Spot { part, path })
}

/// Which of `stops`, each by its place in the part and in the part's tree order, the keyboard goes
/// to from a holder that stood at `spot` and was taken out: the first at or after it, where
/// `after`, else the last before it. A place compares by its path down the tree, so a stop that
/// holds the spot comes before it.
fn nearest(stops: &[Vec<i32>], spot: &[i32], after: bool) -> Option<usize> {
    if after {
        stops.iter().position(|stop| stop.as_slice() >= spot)
    } else {
        stops.iter().rposition(|stop| stop.as_slice() < spot)
    }
}

/// The stops of the deck part tagged `part`, or of `content`, the window's, where there is none,
/// each with its place, in the tree's order: the controls that are Tab stops, take input and are
/// shown.
fn stops_in(part: Option<&str>, content: &UIElement) -> Vec<(Vec<i32>, UIElement)> {
    let top = part.map_or_else(|| Some(content.clone()), tagged);
    top.and_then(|top| top.cast::<DependencyObject>().ok())
        .map_or_else(Vec::new, stops_under)
}

/// The stops under `top`, as [`stops_in`] gives them.
fn stops_under(top: DependencyObject) -> Vec<(Vec<i32>, UIElement)> {
    let mut stops = Vec::new();
    let mut ahead = vec![(top, Vec::new())];
    while let Some((element, path)) = ahead.pop() {
        let stop = element.cast::<XamlControl>().ok().filter(|control| {
            control.IsTabStop().unwrap_or(false)
                && control.IsEnabled().unwrap_or(false)
                && control
                    .cast::<UIElement>()
                    .and_then(|element| element.Visibility())
                    .is_ok_and(|shown| shown == Visibility::Visible)
        });
        if let Some(stop) = stop.and_then(|stop| stop.cast::<UIElement>().ok()) {
            stops.push((path.clone(), stop));
        }
        let count = VisualTreeHelper::GetChildrenCount(&element).unwrap_or(0);
        // Pushed last child first, so that the first child is the next taken.
        for index in (0..count).rev() {
            if let Ok(child) = VisualTreeHelper::GetChild(&element, index) {
                let mut down = path.clone();
                down.push(index);
                ahead.push((child, down));
            }
        }
    }
    stops
}
thread_local! {
    static HELD_BACK: RefCell<Option<HeldBack>> = const { RefCell::new(None) };
    /// Whether a drawing has followed a step's ask that has not ended yet.
    static ASK_COMING: Cell<bool> = const { Cell::new(false) };
    /// What waits for that ask's end: the part of a deck that leaves, put out of sight once the
    /// ask has taken the keyboard, or the deck's own carry where the ask came to nothing.
    static AFTER_ASK: RefCell<Vec<AfterAsk>> = const { RefCell::new(Vec::new()) };
    /// Where the window's newest drawing says the keyboard begins.
    static BEGIN: RefCell<Option<Begins>> = const { RefCell::new(None) };
    /// Whether the keyboard has moved into what the window's program drew.
    static CONTENT_MOVED: Cell<bool> = const { Cell::new(false) };
    /// Whether the window opens and its first stop has not taken the keyboard yet.
    static OPENING: Cell<bool> = const { Cell::new(false) };
    /// The stop a window opened with the keyboard on, until what holds it has heard of that.
    static OPENED_ON: RefCell<Option<Weak<UIElement>>> = const { RefCell::new(None) };
    /// The part a part's beginning is asked for inside, and the beginning.
    static INSIDE: RefCell<Option<(Weak<UIElement>, Begins)>> = const { RefCell::new(None) };
    /// Beginnings asked again at the dispatcher's next turn, once the reactor holds what they name.
    static LATER: RefCell<Vec<(Beginning, ElementRef)>> = const { RefCell::new(Vec::new()) };
    /// The beginning Windows refused, waiting for the pause after which it is asked again.
    static WAITING: RefCell<Option<(Beginning, ElementRef)>> = const { RefCell::new(None) };
}

/// The window's first move of the keyboard, to Windows' own first stop, is held back: what the
/// program asked for, else where the drawing says the window begins, else the first stop beneath
/// the title bar takes the keyboard, and a screen reader hears that move first ([`ask_ended`]).
/// Windows chooses before a list has its rows, and would pass one over for what stands after it.
/// Gives whether the move was held back.
fn first_showing(getting: &GettingFocusEventArgs) -> bool {
    if CONTENT_MOVED.get() {
        // Refused its first choice, Windows tries another.
        return OPENING.get()
            && getting.FocusState().ok() == Some(FocusState::Programmatic)
            && getting.TryCancel().unwrap_or(false);
    }
    let Some(to) = getting.NewFocusedElement().ok() else {
        return false;
    };
    // Windows gives its own chrome above the content the keyboard first, and that move cannot be
    // refused: the first move that counts is the first into what the program drew.
    let Some(content) = content_of(&to) else {
        return false;
    };
    if place(Some(&to), &content) != Place::Drawn {
        return false;
    }
    CONTENT_MOVED.set(true);
    // The ask itself moves it where Windows never did, as in a window whose content all stands in
    // a scrolling area.
    if seen::carrying_out() {
        return false;
    }
    let asked = crate::windows::named::pending();
    let Some(to) = to.cast::<UIElement>().ok() else {
        return false;
    };
    let Ok(window) = to.XamlRoot() else {
        return false;
    };
    if !getting.TryCancel().unwrap_or(false) {
        return false;
    }
    HELD_BACK.set(Some(HeldBack {
        from: None,
        to: to.downgrade().ok(),
    }));
    learnt(window);
    if asked {
        // The ask that waited for the window's content to take the keyboard is made now.
        crate::windows::named::took();
    } else {
        OPENING.set(BEGIN.with_borrow(Option::is_none));
        // At the dispatcher's next turn: a beginning that holds nothing ends at once, and Windows
        // refuses every move of the keyboard made inside its getting (0x802B0020), which would
        // leave it resting on nothing.
        put(|| ask_ended(false));
    }
    true
}

/// A drawing follows a step's ask, which has not ended yet.
pub(crate) fn ask_coming() {
    ASK_COMING.set(true);
}

/// What waits for a step's ask to end, told whether the ask took the keyboard.
type AfterAsk = Box<dyn FnOnce(bool)>;

/// Whether a step's ask waits to end.
pub(crate) fn ask_waits() -> bool {
    ASK_COMING.get()
}

/// Gives `after` to be done when the step's ask that waits ends, told whether it took the
/// keyboard.
pub(crate) fn after_ask(after: impl FnOnce(bool) + 'static) {
    AFTER_ASK.with_borrow_mut(|waiting| waiting.push(Box::new(after)));
}

/// The newest drawing says where the window's keyboard begins, or says nothing of it.
pub(crate) fn begins_at(begin: Option<Begins>) {
    BEGIN.set(begin);
}

/// Takes the keyboard to the beginning `begin` names, else by `otherwise`, under `asking`; `after`
/// follows once the keyboard has landed either way. Where the beginning is a part's, `inside` is
/// the part, and a name the drawing gives outside it counts as given to nothing. A name given to
/// nothing is told to the program as it is taken. The reactor answers the ask later, more than
/// once or never: what follows waits for the answer, and takes it once.
pub(crate) fn begin_at(
    begin: Option<&Begins>,
    inside: Option<&UIElement>,
    asking: seen::Asking,
    otherwise: impl FnOnce() + 'static,
    after: impl FnOnce() + 'static,
) {
    let beginning = Beginning {
        asking,
        otherwise: Box::new(otherwise),
        after: Box::new(after),
        again: true,
        refused_able: false,
    };
    let Some(begin) = begin else {
        beginning.end(false);
        return;
    };
    let Some(reference) = begin.reference() else {
        begin.not_drawn();
        beginning.end(false);
        return;
    };
    if let Some(part) = inside.and_then(|part| part.downgrade().ok()) {
        INSIDE.set(Some((part, begin.clone())));
    }
    beginning.ask(&reference);
}

/// A beginning being asked for: what follows it, whether it may be asked once more at once, and
/// whether Windows has refused it while it stood able to take the keyboard.
struct Beginning {
    asking: seen::Asking,
    otherwise: Box<dyn FnOnce()>,
    after: Box<dyn FnOnce()>,
    again: bool,
    refused_able: bool,
}

impl Beginning {
    /// Asks the control or the place `begin` refers to for the keyboard. A control the same
    /// drawing mounted may not be held by the reactor yet, and is asked again at the dispatcher's
    /// next turn; one not yet laid out refuses, and is asked again once the content is laid out.
    /// Refused after that, as an act of a row whose bar was just made is until the bar lays it out,
    /// it is asked again once the window has changed what it shows, as an ask is, however long
    /// that takes.
    fn ask(self, begin: &ElementRef) {
        let pending = Rc::new(RefCell::new(Some((self, begin.clone()))));
        let answered = Rc::clone(&pending);
        let queued = crate::windows::named::request(begin, move |took| {
            let Some((mut beginning, begin)) = answered.borrow_mut().take() else {
                return;
            };
            if took {
                beginning.end(true);
            } else if std::mem::replace(&mut beginning.again, false) {
                lay_out();
                beginning.ask(&begin);
            } else if crate::windows::named::stands_able(&begin)
                && std::mem::replace(&mut beginning.refused_able, true)
            {
                // Refused while it stood able, and again after the layout that followed.
                beginning.end(false);
            } else {
                beginning.wait(begin);
            }
        });
        if !queued && let Some((mut beginning, begin)) = pending.borrow_mut().take() {
            if std::mem::replace(&mut beginning.again, false) {
                LATER.with_borrow_mut(|later| later.push((beginning, begin)));
                put(ask_later);
            } else {
                beginning.end(false);
            }
        }
    }

    /// Waits for the window to change what it shows, after which `begin` is asked again. A
    /// beginning that waited before is replaced: the newer drawing says where the keyboard begins,
    /// and the older moves nothing.
    fn wait(self, begin: ElementRef) {
        let replaced = WAITING.replace(Some((self, begin)));
        crate::windows::named::pause();
        if let Some((replaced, _)) = replaced {
            replaced.quit();
        }
    }

    fn end(self, landed: bool) {
        INSIDE.set(None);
        let Self {
            asking,
            otherwise,
            after,
            ..
        } = self;
        if !landed {
            otherwise();
        }
        drop(asking);
        after();
    }

    /// What follows the beginning, with the keyboard left where it is.
    fn quit(self) {
        let Self { asking, after, .. } = self;
        drop(asking);
        after();
    }
}

/// The window has changed what it shows since a beginning was refused: it is asked again.
pub(crate) fn beginning_paused() {
    if let Some((beginning, begin)) = WAITING.take() {
        beginning.ask(&begin);
    }
}

/// The person has moved on by her own hand: a beginning that waits is given up, and the keyboard
/// stays where she took it.
pub(crate) fn beginning_by_hand() {
    if let Some((beginning, _)) = WAITING.take() {
        beginning.end(true);
    }
}

/// While a part's beginning is asked for, the keyboard is kept inside the part: a move to the
/// control of its name drawn outside the part goes instead to the part's first stop, and the
/// program is told, as of a name given to nothing.
fn kept_inside(getting: &GettingFocusEventArgs) {
    let Some((part, begin)) = INSIDE.with_borrow(Clone::clone) else {
        return;
    };
    let (Some(part), Ok(to)) = (part.upgrade(), getting.NewFocusedElement()) else {
        return;
    };
    let Ok(border) = part.cast::<DependencyObject>() else {
        return;
    };
    if to == border || beneath(&to, &border) {
        return;
    }
    INSIDE.set(None);
    begin.not_drawn();
    if let Some(first) = FocusManager::FindFirstFocusableElement(&part)
        .ok()
        .and_then(|first| first.cast::<DependencyObject>().ok())
    {
        let _ = getting.TrySetNewFocusedElement(&first);
    }
}

/// The dispatcher's next turn: each beginning put off is asked again.
fn ask_later() {
    for (beginning, begin) in LATER.take() {
        beginning.ask(&begin);
    }
}

/// The ask a held-back move waited for has ended: arrived, where the keyboard is where the step
/// asked; or given up, where it goes where the newest drawing says the window begins, else where
/// Windows would have taken it, else to the window's first stop, so that it never rests on
/// nothing. An ask made since keeps the move held back for itself, and a keyboard her own move has
/// taken somewhere is left there.
pub(crate) fn ask_ended(arrived: bool) {
    ASK_COMING.set(false);
    OPENING.set(false);
    if crate::windows::named::asked().is_none() {
        ENDED_ASKS.set(PROGRAM_ASKS.get());
    }
    // Not borrowed while it runs: it reaches the keyboard and the root.
    for after in AFTER_ASK.take() {
        after(arrived);
    }
    // Landings this ask stopped: let go where it arrived; kept for an ask made since; and tried
    // on where it came to nothing, as though it had never been made.
    if let Some((left, rest)) = STOPPED.take()
        && !arrived
    {
        if crate::windows::named::asked().is_some() {
            STOPPED.set(Some((left, rest)));
        } else {
            left.asked.set(PROGRAM_ASKS.get());
            land(&left, rest);
            return;
        }
    }
    let Some(held) = HELD_BACK.take() else {
        return;
    };
    if arrived {
        return;
    }
    if crate::windows::named::asked().is_some() {
        HELD_BACK.set(Some(held));
        return;
    }
    let Some(window) = root() else { return };
    let Some(content) = window.Content().ok() else {
        return;
    };
    if !holds_nothing(&window, &content, held.from.as_ref()) {
        return;
    }
    let asking = seen::asking();
    let begin = BEGIN.with_borrow(Clone::clone);
    // Nothing was held before: the window opens, and stands laid out before its first stop is read.
    let to = if held.from.is_none() && begin.is_none() {
        lay_out();
        let first = first_stop(&content).or(held.to);
        OPENED_ON.set(first.clone());
        first
    } else {
        held.to
    };
    let onward = onward(to, content);
    begin_at(begin.as_ref(), None, asking, onward, || {});
}

/// Whether the keyboard holds nothing in the window: XAML names nothing as focused, or still names
/// `from`, the holder a drawing took out, since its leaving was held back.
fn holds_nothing(window: &XamlRoot, content: &UIElement, from: Option<&UIElement>) -> bool {
    let focused = FocusManager::GetFocusedElementWithRoot(window)
        .ok()
        .and_then(|focused| focused.cast::<DependencyObject>().ok());
    focused.is_none_or(|focused| {
        from.and_then(|from| from.cast::<DependencyObject>().ok())
            .zip(content.cast::<DependencyObject>().ok())
            .is_some_and(|(from, content)| from == focused && !still_drawn(&from, &content))
    })
}

/// Whether `stop` is a press that cannot be undone, by the words said of it, which nothing else in
/// the layer is described by: the keyboard is brought to none that she has not gone to, so that
/// Enter alone never presses one.
fn cannot_be_undone(stop: &UIElement) -> bool {
    stop.cast::<DependencyObject>()
        .and_then(|stop| AutomationProperties::GetFullDescription(&stop))
        .is_ok_and(|said| !said.is_empty())
}

/// The keyboard comes into a flyout or a dialog that opened, which XAML gives it to its first stop:
/// where that is a press that cannot be undone, the first stop there that is none takes it, and
/// where there is none, the flyout itself, from which Tab goes to the press.
fn passes_over(getting: &GettingFocusEventArgs) {
    let Some(to) = getting.NewFocusedElement().ok() else {
        return;
    };
    let shown = root().and_then(|root| {
        open_popups(&root)
            .into_iter()
            .map(|(shown, _)| shown)
            .find(|shown| to == *shown || beneath(&to, shown))
    });
    let entered = shown.as_ref().and_then(|shown| shown.downgrade().ok());
    let before = ENTERED.replace(entered).and_then(|before| before.upgrade());
    // One the keyboard was in already is hers to move about in, and to come back to from another
    // program.
    let Some(shown) = shown.filter(|shown| before.as_ref() != Some(shown)) else {
        return;
    };
    let asked = seen::carrying_out();
    if asked || !to.cast::<UIElement>().is_ok_and(|to| cannot_be_undone(&to)) {
        return;
    }
    let other = stops_under(shown)
        .into_iter()
        .find(|(_, stop)| !cannot_be_undone(stop))
        .and_then(|(_, stop)| stop.cast::<DependencyObject>().ok());
    let _ = match other {
        Some(other) => getting.TrySetNewFocusedElement(&other),
        // XAML then gives the keyboard to the popup.
        None => getting.TryCancel(),
    };
}

/// Whether the keyboard has come to `source` because the window opened, which nobody asked for:
/// what holds it stands where the program drew it. Answers so once.
pub(crate) fn opened_on(source: &IInspectable) -> bool {
    let first = OPENED_ON.take().and_then(|first| first.upgrade());
    first.is_some_and(|first| {
        source
            .cast::<UIElement>()
            .is_ok_and(|source| source == first)
    })
}

/// The first stop of what is drawn beneath the title bar, in the tree's order, else the first of
/// what stands in the bar.
fn first_stop(content: &UIElement) -> Option<Weak<UIElement>> {
    let in_bar = |stop: &UIElement| {
        let mut at = stop.cast::<DependencyObject>().ok();
        while let Some(element) = at {
            if element
                .cast::<IInspectable>()
                .and_then(|element| element.GetRuntimeClassName())
                .is_ok_and(|name| name == "Microsoft.UI.Xaml.Controls.TitleBar")
            {
                return true;
            }
            at = VisualTreeHelper::GetParent(&element).ok();
        }
        false
    };
    let mut stops = stops_in(None, content);
    stops.retain(|(_, stop)| !cannot_be_undone(stop));
    let first = stops.iter().find(|(_, stop)| !in_bar(stop));
    let (_, first) = first.or_else(|| stops.first())?;
    first.downgrade().ok()
}

/// Windows' own move: to where it was taking the keyboard, else to the window's first stop, so
/// that the keyboard never rests on nothing.
fn onward(to: Option<Weak<UIElement>>, content: UIElement) -> impl FnOnce() + 'static {
    move || {
        let took = to
            .and_then(|to| to.upgrade())
            .is_some_and(|to| to.Focus(FocusState::Programmatic).unwrap_or(false));
        if !took {
            let _ = FocusManager::FindFirstFocusableElement(&content)
                .ok()
                .and_then(|first| first.cast::<UIElement>().ok())
                .map(|first| first.Focus(FocusState::Programmatic));
        }
    }
}

/// Where the keyboard goes when a drawing takes out what holds it and nothing else asks for it, in
/// the order each is tried, each where the newest drawing holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Landing {
    /// The control the drawing gives the name the holder had.
    Named,
    /// Where the window begins.
    WindowBegins,
    /// Where the part in front of the holder's deck begins, else its first stop.
    FrontPart,
    /// The first stop after the holder in the part it stood in that still stands there, or in the
    /// window where it stood in none: what has come into the place of a line taken away.
    NextInPart,
    /// The nearest stop before the holder there.
    PreviousInPart,
    /// Where the part the holder stood in begins, else its first stop.
    HolderPart,
    /// Where Windows was taking it.
    Windows,
}

/// The landings tried, in order, for a holder the keyboard came to as `put` says: one the program
/// put it on goes where the program begins her again, where it says; one she brought it to herself
/// stays in the part she works in. Either goes to what stands beside the holder's place before it
/// goes to the window's first stop.
fn landings(put: Option<Put>) -> &'static [Landing] {
    match put {
        Some(Put::Her) => &[
            Landing::Named,
            Landing::NextInPart,
            Landing::PreviousInPart,
            Landing::HolderPart,
            Landing::WindowBegins,
            Landing::Windows,
        ],
        Some(Put::Step | Put::News) | None => &[
            Landing::Named,
            Landing::WindowBegins,
            Landing::FrontPart,
            Landing::NextInPart,
            Landing::PreviousInPart,
            Landing::Windows,
        ],
    }
}

/// What a drawing took out of what held the keyboard, for its landings.
struct Left {
    content: UIElement,
    from: Option<UIElement>,
    to: Option<Weak<UIElement>>,
    began: Began,
    /// How many asks the program had made as the drawing stood, or as its landings were last
    /// taken up again ([`program_asked`]).
    asked: Cell<u64>,
}

thread_local! {
    /// How many times the program has asked for the keyboard at a place of its own.
    static PROGRAM_ASKS: Cell<u64> = const { Cell::new(0) };
    /// How many asks the program had made as one of them last ended with no newer one waiting.
    static ENDED_ASKS: Cell<u64> = const { Cell::new(0) };
    /// The landings an ask of the program's stopped, with what they are for, until that ask
    /// ends: where it comes to nothing they are tried on, so that the keyboard never rests on
    /// nothing; where it arrives they are let go.
    static STOPPED: RefCell<Option<(Rc<Left>, &'static [Landing])>> = const { RefCell::new(None) };
}

/// The program asks for the keyboard at a place of its own. A landing that is still being tried
/// for what an earlier drawing took out lands nowhere while that ask stands: the keyboard goes
/// where the program asks.
pub(crate) fn program_asked() {
    PROGRAM_ASKS.set(PROGRAM_ASKS.get().wrapping_add(1));
}

/// Whether the newest ask the program has made has still to end.
fn ask_under_way() -> bool {
    PROGRAM_ASKS.get() != ENDED_ASKS.get()
}

/// A drawing stands. Where it took out what held the keyboard, and no step's ask or deck's carry
/// waits to take the keyboard, the keyboard lands by the [`landings`] for how it came there:
/// Windows' move off the holder was held back while the drawing was applied, so a screen reader
/// hears this move alone.
pub(crate) fn drawing_stood() {
    retry_due();
    unheld::watch();
    if ASK_COMING.get() || deck::carry_waits() {
        return;
    }
    // The window opens: what begins its keyboard is under way ([`first_showing`]).
    if HELD_BACK.with_borrow(|held| held.as_ref().is_some_and(|held| held.from.is_none())) {
        return;
    }
    let Some(held) = HELD_BACK.take() else {
        return;
    };
    let Some(window) = root() else { return };
    let Some(content) = window.Content().ok() else {
        return;
    };
    if !holds_nothing(&window, &content, held.from.as_ref()) {
        return;
    }
    let left = Rc::new(Left {
        content,
        from: held.from,
        to: held.to,
        began: BEGAN.take(),
        asked: Cell::new(PROGRAM_ASKS.get()),
    });
    // A newer drawing's landings stand in place of any that an ask had stopped.
    drop(STOPPED.take());
    land(&left, landings(seen::keyboard_put()));
}

/// Tries the first of `landings`, and the rest in order where it does not land.
fn land(left: &Rc<Left>, landings: &'static [Landing]) {
    // The program has asked for the keyboard since the drawing stood: its ask has it. A landing
    // may wait for the window to change what it shows, and the step that follows the drawing asks
    // meanwhile. (Until this was so, the first landing waited for a name the drawing no longer
    // gave, the next step's ask arrived, and the landing after it then took the keyboard to where
    // the window begins: after a press that took its own button out, what she typed next went
    // nowhere.)
    if PROGRAM_ASKS.get() != left.asked.get() {
        if ask_under_way() {
            STOPPED.set(Some((Rc::clone(left), landings)));
            return;
        }
        // That ask has ended already, so nothing would take the landings up again: where it
        // brought the keyboard somewhere it stays there, and where it came to nothing they are
        // tried afresh, since the drawing it waited for says anew where the window begins.
        left.asked.set(PROGRAM_ASKS.get());
        if root().is_some_and(|window| holds_nothing(&window, &left.content, left.from.as_ref())) {
            land(left, self::landings(seen::keyboard_put()));
        }
        return;
    }
    let Some((landing, rest)) = landings.split_first() else {
        return;
    };
    let next = {
        let left = Rc::clone(left);
        move || land(&left, rest)
    };
    let holder_part = || left.from.as_ref().and_then(deck::part_of);
    match landing {
        Landing::Named => match left
            .began
            .mark
            .as_deref()
            .and_then(crate::windows::named::marked)
            .map(|(reference, _)| reference)
        {
            Some(reference) => Beginning {
                asking: seen::asking(),
                otherwise: Box::new(next),
                after: Box::new(|| {}),
                again: true,
                refused_able: false,
            }
            .ask(&reference),
            None => next(),
        },
        Landing::WindowBegins => {
            let begin = BEGIN.with_borrow(Clone::clone);
            match begin {
                Some(begin) => begin_at(Some(&begin), None, seen::asking(), next, || {}),
                None => next(),
            }
        }
        Landing::FrontPart => {
            let part = holder_part().map(|(tag, _)| tag);
            match deck::front(part.as_deref()) {
                Some(front) => part_begins(&front, next),
                None => next(),
            }
        }
        Landing::NextInPart | Landing::PreviousInPart => {
            let took = left.began.spot.as_ref().is_some_and(|spot| {
                let mut stops = stops_in(spot.part.as_deref(), &left.content);
                stops.retain(|(_, stop)| !cannot_be_undone(stop));
                let places: Vec<Vec<i32>> = stops.iter().map(|(place, _)| place.clone()).collect();
                let asking = seen::asking();
                let took = nearest(&places, &spot.path, *landing == Landing::NextInPart)
                    .and_then(|at| stops.get(at))
                    .is_some_and(|(_, stop)| stop.Focus(FocusState::Programmatic).unwrap_or(false));
                drop(asking);
                took
            });
            if !took {
                next();
            }
        }
        Landing::HolderPart => match holder_part() {
            Some(part) => part_begins(&part, next),
            None => next(),
        },
        Landing::Windows => onward(left.to.clone(), left.content.clone())(),
    }
}

/// Takes the keyboard to where the part `part` begins, else to its first stop, else by `otherwise`.
fn part_begins((tag, part): &(Rc<str>, UIElement), otherwise: impl FnOnce() + 'static) {
    let begin = deck::beginning_of(tag);
    let first = {
        let part = part.clone();
        move || {
            let took = FocusManager::FindFirstFocusableElement(&part)
                .ok()
                .and_then(|first| first.cast::<UIElement>().ok())
                .is_some_and(|first| first.Focus(FocusState::Programmatic).unwrap_or(false));
            if !took {
                otherwise();
            }
        }
    };
    begin_at(begin.as_ref(), Some(part), seen::asking(), first, || {});
}

/// Whether `element` still stands in the window `content` is drawn in: both reach the same top of
/// the visual tree, which an element taken out of it no longer does.
fn still_drawn(element: &DependencyObject, content: &DependencyObject) -> bool {
    let top = |element: &DependencyObject| {
        let mut at = element.clone();
        while let Ok(parent) = VisualTreeHelper::GetParent(&at) {
            at = parent;
        }
        at
    };
    top(element) == top(content)
}

/// The root of what the program drew in the window an element stands in.
fn content_of(element: &DependencyObject) -> Option<DependencyObject> {
    element
        .cast::<UIElement>()
        .and_then(|element| element.XamlRoot())
        .and_then(|root| root.Content())
        .and_then(|content| content.cast::<DependencyObject>())
        .ok()
}

/// Where an element stands against the window's content.
fn place(element: Option<&DependencyObject>, content: &DependencyObject) -> Place {
    match element {
        None => Place::Nothing,
        Some(element) if element == content => Place::Content,
        Some(element) if beneath(content, element) => Place::Holder,
        Some(element) if beneath(element, content) => Place::Drawn,
        Some(_) => Place::Apart,
    }
}

/// Whether `upper` stands somewhere above `lower` in the visual tree.
fn beneath(lower: &DependencyObject, upper: &DependencyObject) -> bool {
    let mut at = VisualTreeHelper::GetParent(lower).ok();
    while let Some(here) = at {
        if here == *upper {
            return true;
        }
        at = VisualTreeHelper::GetParent(&here).ok();
    }
    false
}

/// Text she can select, where its drawing lets her: a text block or a rich text block.
enum Text {
    Block(TextBlock),
    Rich(RichTextBlock),
}

impl Text {
    fn of(element: &IInspectable) -> Option<Self> {
        element
            .cast::<TextBlock>()
            .map(Self::Block)
            .or_else(|_| element.cast::<RichTextBlock>().map(Self::Rich))
            .ok()
    }

    /// Whether anything is selected in it. Where XAML refuses the read, something is taken to be,
    /// so that no copy goes over a selection of hers.
    fn selected(&self) -> bool {
        match self {
            Self::Block(text) => text.SelectedText(),
            Self::Rich(text) => text.SelectedText(),
        }
        .map_or(true, |text| !text.is_empty())
    }

    /// The words of a text block, which alone a bar draws its own as.
    fn words(&self) -> Option<String> {
        match self {
            Self::Block(text) => text.Text().ok().map(|words| words.to_string_lossy()),
            Self::Rich(_) => None,
        }
    }

    fn selectable(&self) -> bool {
        match self {
            Self::Block(text) => text.IsTextSelectionEnabled(),
            Self::Rich(text) => text.IsTextSelectionEnabled(),
        }
        .unwrap_or(false)
    }

    fn make_selectable(&self, selectable: bool) -> windows_core::Result<()> {
        match self {
            Self::Block(text) => text.SetIsTextSelectionEnabled(selectable),
            Self::Rich(text) => text.SetIsTextSelectionEnabled(selectable),
        }
    }
}

thread_local! {
    /// The text this layer made unselectable, which it makes selectable again where she reaches it
    /// outside a protected border.
    static MADE: RefCell<Vec<Weak<IUnknown>>> = const { RefCell::new(Vec::new()) };
    /// The identity of what the pointer last moved over.
    static MOVED_OVER: Cell<usize> = const { Cell::new(0) };
}

/// An element's identity, for comparison while it lives: the address of its `IUnknown`, which COM
/// holds one for an object.
fn identity(element: &IInspectable) -> usize {
    element
        .cast::<IUnknown>()
        .map_or(0, |unknown| unknown.as_raw() as usize)
}

/// Where a key went down: on text she can select, with whether anything is selected in it, or
/// elsewhere, with whether anything nearer the root took it.
fn struck(args: &KeyRoutedEventArgs) -> Struck {
    match source(args).as_ref().and_then(Text::of) {
        Some(text) => Struck::text(text.selectable(), || text.selected()),
        None => Struck::Other {
            took: args.Handled().unwrap_or(true),
        },
    }
}

/// Whether `element` is drawn by an information bar itself: the nearest control around it is one.
fn in_bar(element: &IInspectable) -> bool {
    let mut at = element
        .cast::<DependencyObject>()
        .and_then(|element| VisualTreeHelper::GetParent(&element))
        .ok();
    while let Some(element) = at {
        if element.cast::<XamlControl>().is_ok() {
            return element
                .cast::<IInspectable>()
                .and_then(|element| element.GetRuntimeClassName())
                .is_ok_and(|name| name == "Microsoft.UI.Xaml.Controls.InfoBar");
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    false
}

/// She reached `element`, by her pointer, the keyboard's coming or a key: where it is text, it is
/// made selectable or not as [`copies::selectable`](crate::windows::copies::selectable) says, by whether it
/// stands inside a protected border, or is a bar's own words and stated plain. Costs the tree's
/// depth where it is text whose selection may change, and the way to its control otherwise.
fn text_reached(element: Option<IInspectable>) {
    let Some(element) = element else {
        return;
    };
    let Some(text) = Text::of(&element) else {
        return;
    };
    let identity = identity(&element);
    let made = MADE.with_borrow(|made| {
        made.iter()
            .filter_map(Weak::upgrade)
            .any(|unknown| unknown.as_raw() as usize == identity)
    });
    let selectable = text.selectable();
    let bars = !selectable && !made && in_bar(&element);
    if !selectable && !made && !bars {
        return;
    }
    let (Some(root), Ok(from)) = (root(), element.cast::<DependencyObject>()) else {
        return;
    };
    let around = if from_element(&root, from.clone(), |id| {
        crate::windows::copies::protects(id).then_some(())
    })
    .is_some()
    {
        Around::Protected
    } else if bars
        && text.words().is_some_and(|words| {
            from_element(&root, from, |id| crate::windows::copies::states(id, &words)) == Some(true)
        })
    {
        Around::Stated
    } else {
        Around::Nothing
    };
    let Some(now) = crate::windows::copies::selectable(selectable, made, around) else {
        return;
    };
    if text.make_selectable(now).is_err() {
        return;
    }
    let weak = (!now)
        .then(|| element.cast::<IUnknown>().ok()?.downgrade().ok())
        .flatten();
    MADE.with_borrow_mut(|made| {
        made.retain(|weak| {
            weak.upgrade()
                .is_some_and(|unknown| unknown.as_raw() as usize != identity)
        });
        made.extend(weak);
    });
}

pub(super) fn root() -> Option<XamlRoot> {
    HELD.with_borrow(|held| held.as_ref()?.root.clone())
}

/// What was last said of the language of the window's content.
#[derive(PartialEq, Eq)]
enum Spoken {
    /// Nothing yet.
    Never,
    /// This language, or that the drawing names none.
    Said(Option<Box<str>>),
}

thread_local! {
    /// What was last said of the window's content, so that it is said once.
    static SPOKEN: RefCell<Spoken> = const { RefCell::new(Spoken::Never) };
}

/// Says of the window's content the language its words are in, where the drawing says one: a
/// screen reader reads them by it, and where it is written from the right the whole content is
/// laid out from the right. Said again only where it changed.
pub(crate) fn speaks(language: Option<&str>) {
    let said = Spoken::Said(language.map(Box::from));
    if SPOKEN.with_borrow(|spoken| *spoken == said) {
        return;
    }
    let language = language.map(str::to_owned);
    when_reached(move || {
        let Some(content) =
            root().and_then(|root| root.Content().ok()?.cast::<FrameworkElement>().ok())
        else {
            return;
        };
        let from_right = language
            .as_deref()
            .is_some_and(crate::logic::language::reads_from_right);
        let _ = content.SetFlowDirection(if from_right {
            bindings::FlowDirection::RightToLeft
        } else {
            bindings::FlowDirection::LeftToRight
        });
        if let Some(language) = &language {
            // A tag Windows does not know is refused, and the words are read as before.
            let _ = content.SetLanguage(&windows_core::HSTRING::from(language.as_str()));
        }
        SPOKEN.set(Spoken::Said(language.map(Box::from)));
    });
}

/// Walks the window's content and everything under it, in the tree's order, until `found` gives
/// an answer.
fn walk<T>(found: impl FnMut(&DependencyObject) -> Option<T>) -> Option<T> {
    let content = root()?.Content().ok()?.cast::<DependencyObject>().ok()?;
    walk_from(content, found)
}

/// Walks `start` and everything under it, in the tree's order, until `found` gives an answer.
fn walk_from<T>(
    start: DependencyObject,
    mut found: impl FnMut(&DependencyObject) -> Option<T>,
) -> Option<T> {
    let mut ahead = vec![start];
    while let Some(element) = ahead.pop() {
        if let Some(answer) = found(&element) {
            return Some(answer);
        }
        let count = VisualTreeHelper::GetChildrenCount(&element).unwrap_or(0);
        // Pushed last child first, so that the first child is the next taken.
        ahead.extend(
            (0..count)
                .rev()
                .filter_map(|index| VisualTreeHelper::GetChild(&element, index).ok()),
        );
    }
    None
}

/// A document's web view in the window, found by the automation identifier its drawing gave it.
pub(crate) struct WebView(bindings::WebView2);

impl WebView {
    /// The web view of the window's content that holds the automation identifier `tag`.
    pub(crate) fn tagged(tag: &str) -> Option<Self> {
        tagged(tag)?.cast::<bindings::WebView2>().ok().map(Self)
    }

    /// Where the web view stands on the window's content, in effective pixels: its left and top
    /// edges, its width and its height.
    pub(crate) fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let content = root()?.Content().ok()?;
        let sized = self.0.cast::<FrameworkElement>().ok()?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a size on the screen is far inside an `f32`'s range"
        )]
        let (width, height) = (
            sized.ActualWidth().ok()? as f32,
            sized.ActualHeight().ok()? as f32,
        );
        let own = Rect {
            X: 0.0,
            Y: 0.0,
            Width: width,
            Height: height,
        };
        let placed = self
            .0
            .cast::<UIElement>()
            .ok()?
            .TransformToVisual(&content)
            .and_then(|transform| transform.TransformBounds(own))
            .ok()?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a place in effective pixels is far inside an `i32`'s range"
        )]
        Some((
            placed.X.round() as i32,
            placed.Y.round() as i32,
            placed.Width.round() as i32,
            placed.Height.round() as i32,
        ))
    }

    /// Closes the web view and its engine. Once its control has left the drawing, an engine left
    /// open keeps the next web view of the process from the window it is drawn in.
    pub(crate) fn close(&self) {
        // Nothing is left to tell of a document that has left the drawing.
        let _ = self.0.Close();
    }
}

/// The width the element tagged `tag` is laid out at, in effective pixels, where it stands in the
/// window's content.
pub(crate) fn laid_width(tag: &str) -> Option<f64> {
    tagged(tag)?
        .cast::<FrameworkElement>()
        .ok()?
        .ActualWidth()
        .ok()
}

/// The width and height the element tagged `tag` is laid out at, in effective pixels, where it
/// stands in the window's content.
pub(crate) fn laid_size(tag: &str) -> Option<(f64, f64)> {
    let element = tagged(tag)?.cast::<FrameworkElement>().ok()?;
    Some((element.ActualWidth().ok()?, element.ActualHeight().ok()?))
}

/// What is done to an element, by its tag, once it stands.
type Work = Box<dyn FnOnce(&Rc<str>, UIElement)>;

/// Work on an element that is not in the window's tree yet, let go with the component that holds the
/// element's tag.
struct Awaited {
    tag: std::rc::Weak<str>,
    /// Which work it is, by the type of its closure: one element may wait for several.
    kind: TypeId,
    work: Work,
}

thread_local! {
    static AWAITED: RefCell<Vec<Awaited>> = const { RefCell::new(Vec::new()) };
}

/// Carries out `work` on the element tagged `tag` once it stands in the window's tree, which it may
/// not as the drawing that made it is applied: a scrolling area takes its content in at its first
/// layout, and one out of sight only once it is shown. It is looked for at each layout, before what
/// was laid out is drawn, for as long as the tag is held elsewhere: `work` is handed the tag and
/// keeps none of its own. The same work asked again takes the place of work that waits.
fn once_in_tree<W: FnOnce(&Rc<str>, UIElement) + 'static>(tag: &Rc<str>, work: W) {
    let tag = Rc::downgrade(tag);
    when_reached(move || {
        let Some(held) = tag.upgrade() else {
            return;
        };
        let kind = TypeId::of::<W>();
        AWAITED.with_borrow_mut(|waiting| {
            waiting.retain(|older| older.kind != kind || !older.tag.ptr_eq(&tag));
        });
        // Not borrowed while the work runs: it changes the tree.
        if let Some(element) = tagged(&held) {
            work(&held, element);
        } else {
            let work = Box::new(work);
            AWAITED.with_borrow_mut(|waiting| waiting.push(Awaited { tag, kind, work }));
        }
    });
}

/// Stands what the border tagged `tag` holds `above` effective pixels above what is beneath it, with
/// Windows' own shadow where it stands above at all, once the border is in the window's tree. The
/// border itself is not raised: its shadow would take in the margin of what it holds and square its
/// corners. A shadow Windows refuses leaves the element as it is drawn, at its place.
pub(crate) fn raise(tag: &Rc<str>, above: f32) {
    once_in_tree(tag, move |_, border| {
        let Ok(held) = border.cast::<Border>().and_then(|border| border.Child()) else {
            return;
        };
        // The program may have moved it sideways by the same property.
        let moved = held.Translation().unwrap_or_default();
        let _ = held.SetTranslation(bindings::Vector3 { Z: above, ..moved });
        if above > 0.0 {
            if let Ok(shadow) = bindings::ThemeShadow::new() {
                let _ = held.SetShadow(&shadow);
            }
        } else {
            let _ = held.SetShadow(None::<&bindings::Shadow>);
        }
    });
}

/// The window's content has been laid out: what waits for an element looks for it again.
fn find_awaited() {
    // Not borrowed while the work runs: it changes the tree.
    for awaited in AWAITED.take() {
        let Some(tag) = awaited.tag.upgrade() else {
            continue;
        };
        if let Some(element) = tagged(&tag) {
            (awaited.work)(&tag, element);
        } else {
            AWAITED.with_borrow_mut(|waiting| waiting.push(awaited));
        }
    }
}

/// The element of the window's content that holds the automation identifier `tag`, which its drawing
/// gives it: the first in the tree's order, where several do. Costs the tree's depth there, and a
/// walk of the tree only where several stand.
fn tagged(tag: &str) -> Option<UIElement> {
    let content = root()?.Content().ok()?.cast::<DependencyObject>().ok()?;
    let mut standing = windows_reactor::identified(tag)
        .into_iter()
        .filter_map(|element| element.cast::<DependencyObject>().ok())
        .filter(|element| deck::within(element, &content));
    let only = standing.next()?;
    if standing.next().is_none() {
        return only.cast().ok();
    }
    walk_from(content, |element| {
        if AutomationProperties::GetAutomationId(element).is_ok_and(|id| id == tag) {
            element.cast::<UIElement>().ok()
        } else {
            None
        }
    })
}

/// Whether what is tagged `tag` stands where it can take the keyboard, as the person would see it:
/// its window the active one, the element in the window's content, laid out with a size, shown
/// with every element round it, and, where it is a control, enabled and a tab stop, or where it is
/// a place, holding a control that is. Windows refusing the keyboard to such an element is no
/// matter of time.
pub(crate) fn stands_able(tag: &str) -> bool {
    if !crate::windows::beside::active() {
        return false;
    }
    let (Some(element), Some(content)) = (tagged(tag), root().and_then(|root| root.Content().ok()))
    else {
        return false;
    };
    let Ok(content) = content.cast::<DependencyObject>() else {
        return false;
    };
    let laid_out = element.cast::<FrameworkElement>().is_ok_and(|sized| {
        sized.ActualWidth().is_ok_and(|width| width > 0.0)
            && sized.ActualHeight().is_ok_and(|height| height > 0.0)
    });
    if !laid_out {
        return false;
    }
    // Shown with everything round it, up to the window's content.
    let mut at = element.cast::<DependencyObject>().ok();
    let mut inside = false;
    while let Some(here) = at {
        if here == content {
            inside = true;
            break;
        }
        let shown = here.cast::<UIElement>().is_ok_and(|shown| {
            shown
                .Visibility()
                .is_ok_and(|seen| seen == Visibility::Visible)
        });
        if !shown {
            return false;
        }
        at = VisualTreeHelper::GetParent(&here).ok();
    }
    if !inside {
        return false;
    }
    let takes = |control: &XamlControl| {
        control.IsEnabled().unwrap_or(false) && control.IsTabStop().unwrap_or(false)
    };
    match element.cast::<XamlControl>() {
        Ok(control) => takes(&control),
        Err(_) => FocusManager::FindFirstFocusableElement(&element)
            .ok()
            .and_then(|first| first.cast::<XamlControl>().ok())
            .is_some_and(|first| takes(&first)),
    }
}

/// Stands the keyboard on the element tagged `tag`, where it is drawn and can take it.
pub(crate) fn focus_tagged(tag: &str) {
    if let Some(element) = tagged(tag) {
        let _ = element.Focus(FocusState::Programmatic);
    }
}

/// Whether what holds the keyboard is a field she types in: a text box, a password box or a rich
/// edit box. A suggesting box, a number box and an editable list each hand the keyboard to a text
/// box of their own.
pub(crate) fn keyboard_in_entry() -> bool {
    root()
        .and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok())
        .is_some_and(|focused| {
            focused.cast::<TextBox>().is_ok()
                || focused.cast::<PasswordBox>().is_ok()
                || focused.cast::<RichEditBox>().is_ok()
        })
}

/// Whether the keyboard stands on the element that holds the automation identifier `tag`, or on
/// anything inside it. Walks up from what holds the keyboard, so it costs the tree's depth there;
/// where the keyboard stands in a flyout, it walks the place as well.
///
/// It stands on nothing a drawing has taken out, though XAML still names that as what holds it: a
/// place made anew gives its tag to another element, and what is asked of the place is asked of
/// that one.
pub(crate) fn keyboard_within(tag: &str) -> bool {
    let Some(root) = root() else {
        return false;
    };
    let Some(focused) = FocusManager::GetFocusedElementWithRoot(&root)
        .ok()
        .and_then(|focused| focused.cast::<DependencyObject>().ok())
    else {
        return false;
    };
    let popups = open_popups(&root);
    let content = root
        .Content()
        .and_then(|content| content.cast::<DependencyObject>());
    if !content.is_ok_and(|content| stands_in_sight(&focused, &content, &popups)) {
        return false;
    }
    match reach(focused, tag, &popups) {
        Climbed::Found(()) => true,
        Climbed::Outside => false,
        Climbed::Flyout => holds_open_flyout(tag, &popups),
    }
}

/// The first answer `found` gives for an automation identifier met walking up from what holds the
/// keyboard. The walk goes on from an open list to the control that opened it, and from an open
/// flyout to the element it is shown at. Windows keeps one flyout of a window open at a time,
/// beside those opened from inside it, so a flyout's content, whose popup names neither its flyout
/// nor where it is shown, is taken to be that of the open flyout attached in the window. Costs the
/// tree's depth, and a walk of the window where the keyboard stands in a flyout.
pub(crate) fn from_keyboard<T>(found: impl FnMut(&str) -> Option<T>) -> Option<T> {
    let root = root()?;
    let from = FocusManager::GetFocusedElementWithRoot(&root)
        .ok()?
        .cast::<DependencyObject>()
        .ok()?;
    from_element(&root, from, found)
}

/// As [`from_keyboard`], walking up from `from`.
fn from_element<T>(
    root: &XamlRoot,
    mut from: DependencyObject,
    mut found: impl FnMut(&str) -> Option<T>,
) -> Option<T> {
    let popups = open_popups(root);
    // Each step out of a flyout lands outside it, so the steps are bounded by the popups open.
    for _ in 0..=popups.len() {
        let identified = |element: &DependencyObject| {
            AutomationProperties::GetAutomationId(element)
                .ok()
                .and_then(|id| found(&id.to_string_lossy()))
        };
        match climb(from, &popups, identified) {
            Climbed::Found(answer) => return Some(answer),
            Climbed::Outside => return None,
            Climbed::Flyout => from = open_flyout_target()?,
        }
    }
    None
}

/// Whether `element` stands in the window `content` is drawn in: in the content itself, or in what
/// one of the open `popups` shows.
fn stands_in_sight(
    element: &DependencyObject,
    content: &DependencyObject,
    popups: &[(DependencyObject, Popup)],
) -> bool {
    match place(Some(element), content) {
        Place::Drawn | Place::Content => true,
        Place::Nothing | Place::Holder => false,
        Place::Apart => popups
            .iter()
            .any(|(shown, _)| element == shown || beneath(element, shown)),
    }
}

/// The element the open flyout attached in the window's content is shown at.
fn open_flyout_target() -> Option<DependencyObject> {
    walk(|element| {
        attached(element).into_iter().flatten().find_map(|flyout| {
            flyout
                .IsOpen()
                .unwrap_or(false)
                .then(|| {
                    flyout
                        .Target()
                        .and_then(|target| target.cast::<DependencyObject>())
                        .ok()
                })
                .flatten()
        })
    })
}

/// Where the walk up from an element ends.
enum Climbed<T> {
    /// At an element the walk was looking for, with what it found there.
    Found(T),
    /// At the top of the window.
    Outside,
    /// At what an open popup that stands under no element shows: a flyout's.
    Flyout,
}

/// The window's open popups, each with what it shows.
fn open_popups(root: &XamlRoot) -> Vec<(DependencyObject, Popup)> {
    let Ok(popups) = VisualTreeHelper::GetOpenPopupsForXamlRoot(root) else {
        return Vec::new();
    };
    (0..popups.Size().unwrap_or(0))
        .filter_map(|index| popups.GetAt(index).ok())
        .filter_map(|popup| {
            let shown = popup.Child().ok()?.cast::<DependencyObject>().ok()?;
            Some((shown, popup))
        })
        .collect()
}

/// Walks up from `element` towards the element that holds the automation identifier `tag`.
fn reach(
    element: DependencyObject,
    tag: &str,
    popups: &[(DependencyObject, Popup)],
) -> Climbed<()> {
    climb(element, popups, |element| {
        AutomationProperties::GetAutomationId(element)
            .is_ok_and(|id| id == tag)
            .then_some(())
    })
}

/// Walks up from `element` until `found` gives an answer. What an open popup shows stands under the
/// window's popup root, not under the popup, so where the walk reaches it, it goes on from the
/// popup, which stands where the control that holds it put it.
fn climb<T>(
    element: DependencyObject,
    popups: &[(DependencyObject, Popup)],
    mut found: impl FnMut(&DependencyObject) -> Option<T>,
) -> Climbed<T> {
    let mut at = Some(element);
    while let Some(element) = at {
        if let Some(answer) = found(&element) {
            return Climbed::Found(answer);
        }
        at = match popups.iter().find(|(shown, _)| *shown == element) {
            Some((_, popup)) => {
                let Some(above) = popup
                    .cast::<DependencyObject>()
                    .and_then(|popup| VisualTreeHelper::GetParent(&popup))
                    .ok()
                else {
                    return Climbed::Flyout;
                };
                Some(above)
            }
            None => VisualTreeHelper::GetParent(&element).ok(),
        };
    }
    Climbed::Outside
}

/// Whether a flyout attached to an element of the place that holds `tag` is open and shown at an
/// element of the place. A flyout's popup names neither its flyout nor where it is shown, and
/// Windows keeps one flyout of a window open at a time, beside those opened from inside it, so the
/// open flyout attached in the place is the one whose content holds the keyboard.
fn holds_open_flyout(tag: &str, popups: &[(DependencyObject, Popup)]) -> bool {
    let Some(place) = tagged(tag).and_then(|place| place.cast::<DependencyObject>().ok()) else {
        return false;
    };
    walk_from(place, |element| {
        attached(element)
            .into_iter()
            .flatten()
            .any(|flyout| {
                flyout.IsOpen().unwrap_or(false)
                    && flyout
                        .Target()
                        .and_then(|target| target.cast::<DependencyObject>())
                        .is_ok_and(|target| {
                            matches!(reach(target, tag, popups), Climbed::Found(()))
                        })
            })
            .then_some(())
    })
    .is_some()
}

/// The flyouts `element` holds: attached to it, as a button's, as its context flyout, and as a
/// text control's flyout for what is selected.
fn attached(element: &DependencyObject) -> [Option<FlyoutBase>; 4] {
    let selection = element
        .cast::<TextBox>()
        .and_then(|text| text.SelectionFlyout())
        .or_else(|_| element.cast::<PasswordBox>()?.SelectionFlyout())
        .or_else(|_| element.cast::<RichEditBox>()?.SelectionFlyout())
        .or_else(|_| element.cast::<TextBlock>()?.SelectionFlyout())
        .or_else(|_| element.cast::<RichTextBlock>()?.SelectionFlyout());
    [
        element
            .cast::<FrameworkElement>()
            .and_then(|element| FlyoutBase::GetAttachedFlyout(&element))
            .ok(),
        element
            .cast::<Button>()
            .and_then(|button| button.Flyout())
            .ok(),
        element
            .cast::<UIElement>()
            .and_then(|element| element.ContextFlyout())
            .ok(),
        selection.ok(),
    ]
}

/// Gives the keyboard to the choice group whose border holds `tag`. Where the keyboard already
/// stands in the group it stays there; otherwise it goes to the choice the group holds, else to
/// its first. Windows' own pass into the group from outside lands on the first choice whatever is
/// held, and a pass from inside it chooses where it lands. Gives whether the keyboard stands in
/// the group; false where the group is not in the window yet.
pub(crate) fn focus_choice(tag: &str) -> bool {
    if keyboard_within(tag) {
        return true;
    }
    let Some(border) = tagged(tag).and_then(|border| border.cast::<DependencyObject>().ok()) else {
        return false;
    };
    let Some(group) = walk_from(border, |element| element.cast::<RadioButtons>().ok()) else {
        return false;
    };
    let index = group.SelectedIndex().unwrap_or(-1).max(0);
    group
        .ContainerFromIndex(index)
        .and_then(|item| item.Focus(FocusState::Programmatic))
        .unwrap_or(false)
}

/// The smallest viewport, across and down, of the scrolling areas `element` stands in. An area
/// whose viewport reads as nothing is not yet laid out, and is left out.
fn viewport(element: &UIElement) -> (f64, f64) {
    let mut least = (f64::INFINITY, f64::INFINITY);
    let mut at = element
        .cast::<DependencyObject>()
        .and_then(|element| VisualTreeHelper::GetParent(&element))
        .ok();
    while let Some(element) = at {
        let seen = element
            .cast::<ScrollViewer>()
            .and_then(|area| Ok((area.ViewportWidth()?, area.ViewportHeight()?)))
            .or_else(|_| {
                element
                    .cast::<ScrollView>()
                    .and_then(|area| Ok((area.ViewportWidth()?, area.ViewportHeight()?)))
            });
        if let Ok((width, height)) = seen {
            if width > 0.0 {
                least.0 = least.0.min(width);
            }
            if height > 0.0 {
                least.1 = least.1.min(height);
            }
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    least
}

/// Lays the window's content out now. A scrolling area a drawing mounted has no template applied
/// until then, so nothing it holds is in the tree to be found or to take the keyboard. Gives
/// whether it was laid out.
pub(crate) fn lay_out() -> bool {
    root()
        .and_then(|root| root.Content().ok())
        .is_some_and(|content| content.UpdateLayout().is_ok())
}

/// Brings the element tagged `tag` into view, where the window's content holds one. The rule is
/// stated for the scrolling area the layer's `ui` draws, XAML's `ScrollViewer`.
pub(crate) fn bring_into_view(tag: &str) {
    let place = tagged(tag).or_else(|| lay_out().then(|| tagged(tag)).flatten());
    let Some(place) = place else {
        return;
    };
    // A place the drawing shows for the first time is in the tree but not yet laid out when the
    // ask is carried out: its size reads as nothing, and a rectangle of nothing moves no area.
    let _ = place.UpdateLayout();
    let size = place
        .cast::<FrameworkElement>()
        .and_then(|place| Ok((place.ActualWidth()?, place.ActualHeight()?)));
    let (width, height) = size.unwrap_or_default();
    let (across, down) = viewport(&place);
    // XAML moves each scrolling area as little as shows the rectangle it is given, and where the
    // rectangle is taller than the area it shows the head only of one below the area: one above
    // it is aligned at its foot, and one that spans it is not moved
    // (`ScrollContentPresenter_Partial.cpp:2521-2565`). An alignment ratio of 0 would show the
    // head, but it gives the rectangle the area's height (`ScrollContentPresenter_Partial.cpp:
    // 1324-1330`), so a small place below the area would be moved to its top. So the rectangle
    // is the place's own, each side clipped to the smallest viewport it stands in: the whole
    // place where it fits, and its head where it does not. The move is animated, and XAML leaves
    // the animation out where Windows' setting for animations is off
    // (`ScrollViewer_Partial.cpp:3662-3665`).
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a size on the screen is far inside an `f32`'s range"
    )]
    let shown = Rect {
        X: 0.0,
        Y: 0.0,
        Width: width.min(across) as f32,
        Height: height.min(down) as f32,
    };
    if let Ok(options) = BringIntoViewOptions::new() {
        // Where Windows refuses, nothing moves, and there is nothing the program could do.
        let _ = options
            .SetTargetRect(Some(shown))
            .and_then(|()| arrival::bringing(|| place.StartBringIntoViewWithOptions(&options)));
    }
}

/// Brings what stands from the head of the element tagged `from` down to the foot of the one
/// tagged `to` into view, where the area holds it whole; and else the first of them alone, by as
/// little as shows it, so that nothing she looks at moves for what could not be shown beside it.
pub(crate) fn bring_stretch_into_view(from: &str, to: &str) {
    let found = |tag: &str| tagged(tag).or_else(|| lay_out().then(|| tagged(tag)).flatten());
    let (Some(head), Some(foot)) = (found(from), found(to)) else {
        return;
    };
    let _ = foot.UpdateLayout();
    let stretch = || -> windows_core::Result<Option<Rect>> {
        let size = foot.cast::<FrameworkElement>()?;
        let (width, height) = (size.ActualWidth()?, size.ActualHeight()?);
        let its_head = Rect {
            X: 0.0,
            Y: 0.0,
            Width: 1.0,
            Height: 1.0,
        };
        let top = head
            .TransformToVisual(&foot)?
            .TransformBounds(its_head)?
            .Y
            .min(0.0);
        let (across, down) = viewport(&foot);
        let tall = height - f64::from(top);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a size on the screen is far inside an `f32`'s range"
        )]
        let whole = Rect {
            X: 0.0,
            Y: top,
            Width: width.min(across) as f32,
            Height: tall as f32,
        };
        Ok((tall <= down).then_some(whole))
    };
    let (Ok(stretch), Ok(options)) = (stretch(), BringIntoViewOptions::new()) else {
        return;
    };
    let Some(stretch) = stretch else {
        return bring_into_view(from);
    };
    let _ = options
        .SetTargetRect(Some(stretch))
        .and_then(|()| arrival::bringing(|| foot.StartBringIntoViewWithOptions(&options)));
}

/// The automation peer of `element`, where its kind has one.
fn peer(element: &UIElement) -> Option<AutomationPeer> {
    FrameworkElementAutomationPeer::CreatePeerForElement(element).ok()
}

/// Says `words` to a screen reader with no move of the keyboard, from the control that holds the
/// keyboard, or, where none does or it has no automation peer, from the first element of the
/// window's content in the tree's order that has one.
pub(crate) fn announce(words: &str) {
    let Some(root) = root() else {
        return;
    };
    let from = FocusManager::GetFocusedElementWithRoot(&root)
        .and_then(|element| element.cast::<UIElement>())
        .ok()
        .and_then(|element| peer(&element))
        .or_else(|| walk(|element| peer(&element.cast::<UIElement>().ok()?)));
    if let Some(peer) = from {
        // Where Windows refuses, nothing is said, and there is nothing the program could do.
        let _ = peer.RaiseNotificationEvent(
            AutomationNotificationKind::Other,
            AutomationNotificationProcessing::All,
            &HSTRING::from(words),
            &HSTRING::from(ACTIVITY),
        );
    }
}

/// A control, by the address of its object: an identity to compare and nothing to call, so that
/// nothing of the reactor's is kept alive from one drawing to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Control(usize);

/// The control `element` stands in, itself included.
fn control_of(element: Option<IInspectable>) -> Option<Control> {
    let mut at = element?.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if element.cast::<XamlControl>().is_ok() {
            // The object's identity is its `IUnknown`, whichever interface reached it.
            let identity = element.cast::<IUnknown>().ok()?;
            return Some(Control(identity.as_raw() as usize));
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// Whether what `event` tells of fell on a control inside `around`, which has taken it as its own:
/// a tap on a button goes on, untaken, to all that holds the button.
pub(crate) fn on_a_control_within(
    event: &impl windows_core::Interface,
    around: &impl windows_core::Interface,
) -> bool {
    let Ok(source) = event
        .cast::<RoutedEventArgs>()
        .and_then(|event| event.OriginalSource())
    else {
        return false;
    };
    let around = around.cast::<IUnknown>().ok();
    let mut at = source.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if element.cast::<IUnknown>().ok() == around {
            return false;
        }
        if element.cast::<XamlControl>().is_ok() {
            return true;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    false
}

/// The one of `panel`'s own children that is `inside`, or holds it.
pub(crate) fn child_holding(
    inside: &impl windows_core::Interface,
    panel: &impl windows_core::Interface,
) -> Option<IUnknown> {
    let panel = panel.cast::<IUnknown>().ok()?;
    let mut child = inside.cast::<DependencyObject>().ok()?;
    loop {
        let parent = VisualTreeHelper::GetParent(&child).ok()?;
        if parent.cast::<IUnknown>().ok()? == panel {
            return child.cast().ok();
        }
        child = parent;
    }
}

thread_local! {
    /// What the root has heard that a click may be the press of.
    static PAIRING: RefCell<Pairing<Control>> = RefCell::new(Pairing::default());
    /// How far what the last press taken came to has been shown.
    static SHOWN: Cell<Shown> = const { Cell::new(Shown::Unwatched) };
    /// How far the drawing that followed the last news has been shown.
    static NEWS: Cell<Shown> = const { Cell::new(Shown::Unwatched) };
    /// The next frame asked for, after a press or after news. It is never given twice on a thread,
    /// so that a mark left on the queue by a window gone ends no wait of the next.
    static ASKINGS: Cell<u64> = const { Cell::new(0) };
    /// The handler of the frame asked for after a press, until it comes.
    static ASKED: RefCell<Option<EventRevoker>> = const { RefCell::new(None) };
    /// The handler of the frame asked for after news, until it comes.
    static NEWS_ASKED: RefCell<Option<EventRevoker>> = const { RefCell::new(None) };
}

/// What a frame is asked for, each with its own [`Shown`] and its own frame asked.
#[derive(Clone, Copy)]
enum Wait {
    /// What the last press taken came to.
    Press,
    /// The drawing that followed the last news.
    News,
}

impl Wait {
    fn shown(self) -> &'static LocalKey<Cell<Shown>> {
        match self {
            Self::Press => &SHOWN,
            Self::News => &NEWS,
        }
    }

    fn get(self) -> Shown {
        self.shown().get()
    }

    fn set(self, shown: Shown) {
        self.shown().set(shown);
    }

    fn asked(self) -> &'static LocalKey<RefCell<Option<EventRevoker>>> {
        match self {
            Self::Press => &ASKED,
            Self::News => &NEWS_ASKED,
        }
    }

    /// The frame asked for is let go, where one is.
    fn let_go(self) {
        let asked = self.asked().with_borrow_mut(Option::take);
        // Dropped outside the borrow: removing the handler calls into XAML.
        drop(asked);
    }

    /// Asks XAML for its next frame, once, for this wait, which now awaits `asking`; and when it
    /// comes a mark is put on the window's queue, which ends the wait where no frame was drawn
    /// before it ran.
    fn ask(self, asking: Asking) {
        let asked = CompositionTarget::Rendering(move |_, _| {
            self.set(self.get().frame());
            put(move || self.set(self.get().marked(asking, clock::now())));
            // Let go once this handler has returned: the revoker is taken out of its cell first.
            self.let_go();
        });
        // Where XAML refuses, no frame is asked and the wait ends at the next frame drawn for
        // another reason: until then a press is early, which is the side the rule errs to.
        let asked = asked.ok();
        let replaced = self
            .asked()
            .with_borrow_mut(|held| std::mem::replace(held, asked));
        drop(replaced);
    }
}

/// The next frame asked for on this thread.
fn asking() -> Asking {
    let asking = Asking(ASKINGS.get());
    ASKINGS.set(asking.0.wrapping_add(1));
    asking
}

/// The root's handlers, for the window's life: each routed event with the handler XAML was given,
/// boxed as `AddHandler` takes it, and the handler of each frame drawn.
struct Hearing {
    content: UIElement,
    handlers: Vec<(RoutedEvent, IInspectable)>,
    _rendered: EventRevoker,
    _laid_out: Option<EventRevoker>,
}

/// When what `args` tells of a pointer was made.
fn made(args: &PointerRoutedEventArgs) -> At {
    args.GetCurrentPoint(None::<&UIElement>)
        .and_then(|point| point.Timestamp())
        .map_or_else(|_| clock::now(), At)
}

/// A room of the window: its left, top, width and height, in effective pixels.
type Room = (f64, f64, f64, f64);

/// A pointer's going down: when it was made, where in the window, and the room the control it
/// fell on stood in.
type Down = (At, (f64, f64), Option<Room>);

thread_local! {
    /// Where each of the last pointers went down in the window, by when it was made, with the
    /// room the control it fell on stood in then: what the press after it is judged against.
    static DOWNS: RefCell<Vec<Down>> = const { RefCell::new(Vec::new()) };
}

/// Where the pointer that went down at `made` did so, and the room the control it fell on stood
/// in then; none where no such going down is kept.
pub(crate) fn went_down_at(made: At) -> Option<((f64, f64), Option<Room>)> {
    DOWNS.with_borrow(|downs| {
        downs
            .iter()
            .rev()
            .find(|(at, ..)| *at == made)
            .map(|(_, at, stood)| (*at, *stood))
    })
}

/// A pointer went down, as the root hears it: what it fell on is judged, and its press kept for the
/// click it may raise.
fn went_down(args: &PointerRoutedEventArgs) {
    let point = args.GetCurrentPoint(None::<&UIElement>).ok();
    let made = made(args);
    if let Some(at) = point.as_ref().and_then(|point| point.Position().ok()) {
        let stood = seen::room_of(source(args));
        DOWNS.with_borrow_mut(|downs| {
            // A handful is kept: a press is judged against the one before it alone.
            if downs.len() >= 8 {
                downs.remove(0);
            }
            downs.push((made, (f64::from(at.X), f64::from(at.Y)), stood));
        });
    }
    things::went_down(made, source(args));
    typing::moved(made);
    let (down, rested) = seen::pressed(args, made);
    let stopped = args
        .Pointer()
        .and_then(|pointer| pointer.PointerId())
        .is_ok_and(seen::stopped_down);
    calendar::pressed(args, source(args), stopped);
    carry::pressed(args);
    if !stopped && let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId()) {
        typing::pointer_down(pointer, source(args), made);
    }
    // Heard after the text began a selection, which making it unselectable ends.
    text_reached(source(args));
    if let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId())
        && point.is_some()
        && let Some(control) = control_of(source(args))
    {
        let unseen = down == seen::Down::Unseen;
        PAIRING.with_borrow_mut(|pairing| pairing.pressed(pointer, made, control, unseen, rested));
    }
}

impl Hearing {
    fn new(content: UIElement) -> windows_core::Result<Self> {
        let pressed = PointerEventHandler::new(|_, args: Ref<'_, PointerRoutedEventArgs>| {
            if let Some(args) = args.as_ref() {
                went_down(args);
            }
            Ok(())
        });
        let ended = |let_go: bool| {
            PointerEventHandler::new(move |_, args: Ref<'_, PointerRoutedEventArgs>| {
                if let Some(args) = args.as_ref()
                    && let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId())
                {
                    carry::ended(pointer, let_go);
                    typing::pointer_ended(pointer);
                }
                if let Some(args) = args.as_ref()
                    && let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId())
                    && let Some(mark) = PAIRING.with_borrow_mut(|pairing| pairing.ended(pointer))
                {
                    // Put from inside the handler, so that it runs after the click this release
                    // raised, which the reactor queues on the same queue.
                    put(move || PAIRING.with_borrow_mut(|pairing| pairing.marked(mark)));
                }
                Ok(())
            })
        };
        let released = PointerEventHandler::new(|_, args: Ref<'_, PointerRoutedEventArgs>| {
            if let Some(args) = args.as_ref()
                && let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId())
            {
                typing::pointer_up(pointer, made(args));
            }
            Ok(())
        });
        // The preview travels from the root down, so the root hears a key before the control
        // acts on it.
        let key = KeyEventHandler::new(|_, args: Ref<'_, KeyRoutedEventArgs>| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let first = args.KeyStatus().is_ok_and(|status| !status.WasKeyDown);
            if first {
                // Before the text hears the key: its place may have become protected while the
                // keyboard stood in it, with no reach since, and a key selects, copies or opens
                // its menu.
                text_reached(source(args));
            }
            let taken = if first {
                typing::down(args)
            } else {
                typing::held(args)
            };
            if taken {
                // Where XAML refuses, the key reaches what holds the keyboard, as it would have.
                let _ = args.SetHandled(true);
            }
            if first
                && let Ok(key) = args.Key()
                && let Some(control) = control_of(source(args))
            {
                let made = clock::key_made();
                PAIRING.with_borrow_mut(|pairing| {
                    pairing.keyed(Key {
                        made,
                        control,
                        code: Code(key.0),
                    });
                });
            }
            Ok(())
        });
        let mut handlers = vec![
            (UIElement::PointerPressedEvent()?, boxed(pressed)?),
            (UIElement::PointerReleasedEvent()?, boxed(released)?),
            (UIElement::PointerReleasedEvent()?, boxed(ended(true))?),
            (UIElement::PointerCanceledEvent()?, boxed(ended(true))?),
            (UIElement::PointerCaptureLostEvent()?, boxed(ended(false))?),
            (UIElement::PreviewKeyDownEvent()?, boxed(key)?),
        ];
        handlers.extend(Self::typing_and_resting()?);
        handlers.push(Self::copying()?);
        for (event, handler) in &handlers {
            content.AddHandler(event, handler, true)?;
        }
        // Of the frame asked for alone: a frame the window draws for its own reasons before then
        // drew before the press's step, or the news, was shown.
        let rendered = CompositionTarget::Rendered(|_, _| {
            let now = clock::now();
            for wait in [Wait::Press, Wait::News] {
                wait.set(wait.get().drawn(now));
            }
        })?;
        // Where XAML refuses, a control given another template between drawings is heard at its
        // new root from the next drawing.
        let laid_out = content
            .cast::<FrameworkElement>()
            .and_then(|content| {
                content.LayoutUpdated(|_, _| {
                    seen::laid_out();
                    deck::laid_out();
                    find_awaited();
                    retry_due();
                })
            })
            .ok();
        Ok(Self {
            content,
            handlers,
            _rendered: rendered,
            _laid_out: laid_out,
        })
    }
}

impl Hearing {
    /// The handler of a key going down, heard taken too, since selectable text takes Ctrl+C with
    /// nothing selected in it. A key the layer itself took in its preview is held for later, and
    /// copies nothing now.
    fn copying() -> windows_core::Result<(RoutedEvent, IInspectable)> {
        let copying = KeyEventHandler::new(|_, args: Ref<'_, KeyRoutedEventArgs>| {
            if let Some(args) = args.as_ref()
                && args.KeyStatus().is_ok_and(|status| !status.WasKeyDown)
                && !typing::held(args)
                && let Ok(key) = args.Key()
                && crate::windows::copies::key(key.0, struck(args))
            {
                let _ = args.SetHandled(true);
            }
            Ok(())
        });
        Ok((UIElement::KeyDownEvent()?, boxed(copying)?))
    }

    /// The handlers of what she types and of where her pointer rests: each key's release, each
    /// character, and each move of a pointer.
    fn typing_and_resting() -> windows_core::Result<Vec<(RoutedEvent, IInspectable)>> {
        let up = KeyEventHandler::new(|_, args: Ref<'_, KeyRoutedEventArgs>| {
            if let Some(args) = args.as_ref()
                && typing::up(args)
            {
                let _ = args.SetHandled(true);
            }
            Ok(())
        });
        let character = TypedEventHandler::<UIElement, CharacterReceivedRoutedEventArgs>::new(
            |_, args: Ref<'_, CharacterReceivedRoutedEventArgs>| {
                if let Some(args) = args.as_ref() {
                    typing::character(args);
                }
                Ok(())
            },
        );
        let resting = PointerEventHandler::new(|_, args: Ref<'_, PointerRoutedEventArgs>| {
            if let Some(args) = args.as_ref() {
                seen::moved(args);
                carry::moved(args);
                // Before she presses, so that the pointer over text she may not select is not the
                // text cursor. Once for each element the pointer comes over.
                let over = source(args);
                let identity = over.as_ref().map_or(0, identity);
                if MOVED_OVER.replace(identity) != identity {
                    text_reached(over);
                }
            }
            Ok(())
        });
        // Heard taken too: what scrolls takes its wheel.
        let wheeled = PointerEventHandler::new(|_, _| {
            seen::wheeled();
            Ok(())
        });
        Ok(vec![
            (UIElement::PreviewKeyUpEvent()?, boxed(up)?),
            (UIElement::CharacterReceivedEvent()?, boxed(character)?),
            (UIElement::PointerMovedEvent()?, boxed(resting)?),
            (UIElement::PointerWheelChangedEvent()?, boxed(wheeled)?),
        ])
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        for (event, handler) in &self.handlers {
            // Where XAML refuses, the window is going and its handlers with it.
            let _ = self.content.RemoveHandler(event, handler);
        }
    }
}

/// The element a routed event was raised on, which the generator binds on `RoutedEventArgs` alone.
fn source(args: &impl windows_core::Interface) -> Option<IInspectable> {
    args.cast::<RoutedEventArgs>()
        .and_then(|args| args.OriginalSource())
        .ok()
}

/// Whether a click now running is of a press that went down on what she cannot have seen.
pub(crate) fn unseen_click() -> bool {
    PAIRING.with_borrow(Pairing::unseen_click)
}

thread_local! {
    /// A press of a pointer on a thing that is drawn and is no control, as a solid of a scene
    /// or a plan's own ground, told just before its message is sent: what the click that runs
    /// next is the press of.
    static DRAWN: Cell<Option<(At, Control)>> = const { Cell::new(None) };
}

/// Her pointer pressed a thing that is drawn and is no control, at `at` in the window: the
/// thing is told apart from every other by `thing`. `press` sends the press's message, which
/// is judged as any pointer's press is, against the press before it and for the one after.
pub(crate) fn pressed_drawn(thing: u64, at: (f64, f64), press: impl FnOnce()) {
    let made = clock::now();
    // No object of Windows' stands at an odd address: a thing drawn is taken for no control.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "what tells a drawn thing apart, cut to a pointer's width"
    )]
    let control = Control(thing as usize | 1);
    // It stood about where she pressed: what comes there by this press stands in its place.
    let about = crate::logic::arrived::NEAR;
    let stood = (at.0 - about, at.1 - about, 2.0 * about, 2.0 * about);
    DOWNS.with_borrow_mut(|downs| {
        if downs.len() >= 8 {
            downs.remove(0);
        }
        downs.push((made, at, Some(stood)));
    });
    DRAWN.set(Some((made, control)));
    press();
    // A press that sent nothing by the way presses go leaves nothing for the next click.
    DRAWN.set(None);
}

/// What a click that runs now is the press of.
pub(crate) fn clicked() -> Paired<Control> {
    if let Some((made, control)) = DRAWN.take() {
        return Paired::Pointer {
            made,
            control: Some(control),
            between: false,
            unseen: false,
            rested: None,
        };
    }
    let holding = root()
        .and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok())
        .and_then(|element| control_of(Some(element)));
    PAIRING.with_borrow_mut(|pairing| pairing.click(holding.as_ref()))
}

/// Puts `work` on the window's dispatcher queue at normal priority. It goes on that queue itself
/// and not through the reactor's `run_window`, whose own queue's wake may already stand ahead of
/// a click's. Where the queue refuses, the work never runs, and what waits on it stays as it is:
/// a press stays released, and the wait for a frame ends only at a frame drawn, both of which err
/// to early.
pub(crate) fn put(work: impl Fn() + Send + Sync + 'static) {
    put_at(DispatcherQueuePriority::Normal, work);
}

/// Puts `work` on the window's dispatcher queue behind everything else, input included.
pub(crate) fn put_last(work: impl Fn() + Send + Sync + 'static) {
    put_at(DispatcherQueuePriority::Low, work);
}

fn put_at(priority: DispatcherQueuePriority, work: impl Fn() + Send + Sync + 'static) {
    let handler = DispatcherQueueHandler::new(move || {
        work();
        Ok(())
    });
    let _ = DispatcherQueue::GetForCurrentThread()
        .and_then(|queue| queue.TryEnqueueWithPriority(priority, &handler));
}

/// A press has been taken and its step has ended: until a step leaves the program answered, no
/// frame is asked for and every press is early. A frame asked for the press before is let go.
pub(crate) fn taken() {
    Wait::Press.let_go();
    Wait::Press.set(Shown::Unanswered);
}

/// A step has ended with the program answered. Where a press taken waits on that, XAML is asked
/// for its next frame, once, which shows what the press came to, or comes with nothing to draw
/// where the state shows nothing new; and when it comes a mark is put on the window's queue,
/// which ends the wait where no frame was drawn before it ran.
pub(crate) fn answered() {
    let shown = Wait::Press.get();
    if shown != Shown::Unanswered {
        return;
    }
    let asking = asking();
    Wait::Press.set(shown.answered(asking));
    Wait::Press.ask(asking);
}

/// What waits for the next frame drawn, in the order asked.
type Due = Vec<Box<dyn FnOnce()>>;

thread_local! {
    /// What waits for the next frame drawn, and the handler that hears it while anything waits.
    static AFTER_FRAME: RefCell<(Due, Option<EventRevoker>)> = RefCell::new((Vec::new(), None));
}

/// Runs what waits for the next frame, in the order asked.
fn run_due() {
    let (due, heard) =
        AFTER_FRAME.with_borrow_mut(|(due, heard)| (std::mem::take(due), heard.take()));
    // Dropped before what was due runs: removing the handler calls into XAML.
    drop(heard);
    for then in due {
        then();
    }
}

/// Runs `then` once the next frame XAML draws has been drawn, from a mark put on the window's
/// queue then: what a drawing shows is on the screen by the time it runs. Where XAML refuses the
/// frame's handler, `then` runs now.
pub(crate) fn after_frame(then: impl FnOnce() + 'static) {
    let asking = AFTER_FRAME.with_borrow_mut(|(due, heard)| {
        due.push(Box::new(then));
        heard.is_none()
    });
    if !asking {
        return;
    }
    if let Ok(heard) = CompositionTarget::Rendered(|_, _| put(run_due)) {
        AFTER_FRAME.with_borrow_mut(|(_, held)| *held = Some(heard));
    } else {
        run_due();
    }
}

/// A turn has taken news from the loop's mailbox and stepped it: XAML is asked for its next frame,
/// once, which shows the drawing that followed it, and a frame asked for earlier news is let go.
pub(crate) fn news() {
    Wait::News.let_go();
    let asking = asking();
    Wait::News.set(Shown::Awaiting(asking));
    Wait::News.ask(asking);
}

#[cfg(test)]
mod tests {
    use super::{Landing, Put, landings, nearest};

    #[test]
    fn a_holder_taken_out_lands_on_the_first_stop_at_its_place_else_the_last_before_it() {
        // Card 1, card 2 and card 4 of a list, card 3 having stood at [0, 2] and gone; a
        // control holding the list stands before them all.
        let stops = [vec![], vec![0, 0], vec![0, 1], vec![0, 2], vec![1]];
        let spot = [0, 2];
        assert_eq!(
            nearest(&stops, &spot, true),
            Some(3),
            "the stop now at its place"
        );
        assert_eq!(
            nearest(&stops, &spot, false),
            Some(2),
            "the last stop before it"
        );
        assert_eq!(
            nearest(&stops[..3], &spot, true),
            None,
            "nothing stands at or after the last stop's place"
        );
        assert_eq!(
            nearest(&[vec![0, 2, 1]], &[0, 2], true),
            Some(0),
            "a stop inside what stands at its place comes at or after it"
        );
        assert_eq!(
            nearest(&[vec![0]], &[0, 2], false),
            Some(0),
            "a stop holding its place comes before it"
        );
    }

    #[test]
    fn a_holder_the_program_put_the_keyboard_on_lands_on_its_name_else_where_the_program_begins_else_beside_it()
     {
        let program = [
            Landing::Named,
            Landing::WindowBegins,
            Landing::FrontPart,
            Landing::NextInPart,
            Landing::PreviousInPart,
            Landing::Windows,
        ];
        assert_eq!(landings(Some(Put::Step)), program);
        assert_eq!(landings(Some(Put::News)), program);
        assert_eq!(
            landings(None),
            program,
            "a keyboard no move of which was heard is where the window put it"
        );
    }

    #[test]
    fn a_holder_she_brought_the_keyboard_to_lands_on_its_name_else_in_the_part_she_works_in() {
        assert_eq!(
            landings(Some(Put::Her)),
            [
                Landing::Named,
                Landing::NextInPart,
                Landing::PreviousInPart,
                Landing::HolderPart,
                Landing::WindowBegins,
                Landing::Windows,
            ]
        );
    }
}
