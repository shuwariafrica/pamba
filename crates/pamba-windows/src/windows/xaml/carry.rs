//! Windows' own drag and drop, begun from a press on what she can carry and answered by the places
//! that take it.
//!
//! WinUI begins a drag itself only from an element whose press nothing inside it takes, and a
//! button takes its press. So the root hears the press and the pointer's moves whether or not
//! something took them, and begins the drag once the pointer is past Windows' distance: whatever
//! holds the pointer lets it go first, as WinUI's own beginning does, and a button let go of so
//! raises no click.
//!
//! A list whose rows she puts in order, a tab strip among them, begins a drag of the row itself,
//! and Windows runs one drag at a time. What she carries inside such a row goes with that drag: it
//! is taken up as the row's drag starts, and put down as the list says the drag is over.

#![allow(
    unsafe_code,
    reason = "Windows' drag distance, its hover time and a timer of the window's thread are its C interface's, and nothing safe beneath this crate offers them"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{from_mut, null_mut};
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows_core::{EventRevoker, HSTRING, IInspectable, Interface as _, Ref};

use super::agile::boxed;
use super::bindings::{
    AutomationProperties, DataPackageOperation, DependencyObject, DragEventArgs, DragEventHandler,
    DragStartingEventArgs, FrameworkElement, HtmlFormatHelper, ListViewBase, ListViewItem, Point,
    PointerDeviceType, PointerPoint, PointerRoutedEventArgs, RoutedEvent, ScrollViewer, Thickness,
    UIElement, VisualTreeHelper,
};
use super::{source, tagged, walk};
use crate::windows::carry::{
    Answer, Area, CARRIES, Given, Place, Spot, TAKES, drawn_away, scrolled,
};

/// Windows' numbers for how far, either way, a pressed pointer moves before it drags, and for how
/// long a pointer stands still to be hovering.
const DRAG_WIDE: i32 = 68;
const DRAG_HIGH: i32 = 69;
const HOVER_TIME: u32 = 0x0066;
/// How many times Windows' distance WinUI takes before it begins a drag of its own.
const WINUI_TAKES: f64 = 2.0;
/// How long a finger rests before Windows takes it to be holding.
const HOLDING: Duration = Duration::from_millis(500);
/// How often a held thing is looked at while her pointer is still.
const TICK: u32 = 16;
/// How often places drawn while she carries are looked for.
const LOOKS: Duration = Duration::from_millis(200);
/// How wide the outline's line is.
const LINE: f64 = 2.0;

/// Windows' flag for a mouse that moves.
const MOUSE_MOVES: u32 = 0x0001;

type Ticked = unsafe extern "system" fn(*mut c_void, u32, usize, u32);

#[link(name = "user32")]
unsafe extern "system" {
    fn GetSystemMetrics(index: i32) -> i32;
    fn SystemParametersInfoW(action: u32, parameter: u32, data: *mut c_void, update: u32) -> i32;
    fn SetTimer(window: *mut c_void, event: usize, elapse: u32, call: *const c_void) -> usize;
    fn KillTimer(window: *mut c_void, event: usize) -> i32;
    fn mouse_event(flags: u32, across: i32, down: i32, data: u32, extra: usize);
}

/// A place that takes: what it answers, the tag of its outline, and the handlers XAML holds.
struct Taker {
    outline: Rc<str>,
    place: Place,
    element: Option<UIElement>,
    handlers: Vec<(RoutedEvent, IInspectable)>,
}

impl Drop for Taker {
    fn drop(&mut self) {
        if let Some(element) = self.element.take() {
            for (event, handler) in self.handlers.drain(..) {
                let _ = element.RemoveHandler(&event, &handler);
            }
        }
    }
}

/// A press that may carry.
struct Pressed {
    pointer: u32,
    tag: Rc<str>,
    element: UIElement,
    /// What the press fell on, which may hold the pointer.
    on: Option<UIElement>,
    at: Spot,
    /// A finger's press, with its point: it carries once held, and scrolls once moved.
    finger: Option<(PointerPoint, Instant)>,
    /// Whether a mouse pressed.
    mouse: bool,
    /// Where a list drags the row it fell in, the hearing of that drag, which carries it.
    rides: Option<Vec<EventRevoker>>,
}

/// What she carries.
struct Hand {
    given: Given,
    /// Where in the thing's drawing she took hold, and that drawing's size.
    held: Spot,
    size: (f64, f64),
    /// Whether a place has taken it.
    landed: bool,
    over: Option<Overed>,
    /// Whether a mouse carries it, and no finger or pen.
    mouse: bool,
    _heard: Vec<EventRevoker>,
}

/// The place she last carried it over, her pointer there from the window's corner, and since when.
struct Overed {
    tag: Rc<str>,
    at: Point,
    since: Instant,
    rested: bool,
}

thread_local! {
    static CARRIED: RefCell<HashMap<Rc<str>, Given>> = RefCell::new(HashMap::new());
    static TAKERS: RefCell<HashMap<Rc<str>, Taker>> = RefCell::new(HashMap::new());
    static PRESSED: RefCell<Option<Pressed>> = const { RefCell::new(None) };
    static HAND: RefCell<Option<Hand>> = const { RefCell::new(None) };
    /// The outline shown, by its tag.
    static SHOWN: RefCell<Option<Rc<str>>> = const { RefCell::new(None) };
    static TIMER: Cell<usize> = const { Cell::new(0) };
    /// When the places drawn since she took hold were last looked for.
    static LOOKED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The element tagged `tag` carries `given`.
pub(crate) fn carried(tag: Rc<str>, given: Given) {
    let before = CARRIED.with_borrow_mut(|carried| carried.insert(tag, given));
    drop(before);
}

pub(crate) fn uncarried(tag: &str) {
    let gone = CARRIED.with_borrow_mut(|carried| carried.remove(tag));
    drop(gone);
}

/// The element tagged `tag` takes what `place` answers for, its outline tagged `outline`. A tag
/// that takes already has only its answers changed.
pub(crate) fn taken(tag: Rc<str>, outline: Rc<str>, place: Place) {
    let mut place = Some(place);
    let before = TAKERS.with_borrow_mut(|takers| {
        let taker = takers.get_mut(&tag)?;
        Some(std::mem::replace(&mut taker.place, place.take()?))
    });
    drop(before);
    if let Some(place) = place {
        let taker = Taker {
            outline,
            place,
            element: None,
            handlers: Vec::new(),
        };
        TAKERS.with_borrow_mut(|takers| takers.insert(tag, taker));
    }
}

pub(crate) fn untaken(tag: &str) {
    // Dropped outside the borrow: removing XAML's handlers may run code that reaches here.
    let gone = TAKERS.with_borrow_mut(|takers| takers.remove(tag));
    drop(gone);
}

/// The window has gone: every element held goes before it does.
pub(super) fn gone() {
    drop(PRESSED.take());
    drop(HAND.take());
    drop(SHOWN.take());
    drop(TAKERS.take());
    drop(CARRIED.take());
    still();
}

/// Finds each place not found yet and hears it. Looked for as she begins to carry and as she goes
/// on, not as the place is drawn: what a scrolling area holds is in no tree until Windows has laid
/// the area out.
fn find() {
    let wanted: Vec<Rc<str>> = TAKERS.with_borrow(|takers| {
        let wanted = takers.iter().filter(|(_, taker)| taker.element.is_none());
        wanted.map(|(tag, _)| Rc::clone(tag)).collect()
    });
    if wanted.is_empty() {
        return;
    }
    let mut found = Vec::new();
    walk(|element| {
        let id = AutomationProperties::GetAutomationId(element).ok()?;
        let id = id.to_string_lossy();
        if id.starts_with(TAKES)
            && let Some(tag) = wanted.iter().find(|tag| ***tag == *id)
            && let Ok(element) = element.cast::<UIElement>()
        {
            found.push((Rc::clone(tag), element));
        }
        (found.len() == wanted.len()).then_some(())
    });
    for (tag, element) in found {
        attach(&tag, element);
    }
}

fn attach(tag: &Rc<str>, element: UIElement) {
    let Ok(handlers) = hearing(tag) else {
        return;
    };
    if element.SetAllowDrop(true).is_err() {
        return;
    }
    let mut heard = Vec::new();
    for (event, handler) in handlers {
        if element.AddHandler(&event, &handler, false).is_ok() {
            heard.push((event, handler));
        }
    }
    TAKERS.with_borrow_mut(|takers| {
        if let Some(taker) = takers.get_mut(tag) {
            taker.element = Some(element);
            taker.handlers = heard;
        } else {
            for (event, handler) in heard {
                let _ = element.RemoveHandler(&event, &handler);
            }
        }
    });
}

/// The handlers of the place tagged `tag`: a thing over it, one that leaves it, and one let go. One
/// it does not take goes on to a place around it.
fn hearing(tag: &Rc<str>) -> windows_core::Result<Vec<(RoutedEvent, IInspectable)>> {
    // Held as text: XAML asks a handler that may be sent between threads.
    let heard = |act: fn(&str, &DragEventArgs)| {
        let tag = tag.to_string();
        boxed(DragEventHandler::new(
            move |_, args: Ref<'_, DragEventArgs>| {
                if let Some(args) = args.as_ref() {
                    act(&tag, args);
                }
                Ok(())
            },
        ))
    };
    Ok(vec![
        (UIElement::DragOverEvent()?, heard(over)?),
        (UIElement::DragLeaveEvent()?, heard(left)?),
        (UIElement::DropEvent()?, heard(dropped)?),
    ])
}

fn spot(point: Point) -> Spot {
    Spot {
        x: point.X.into(),
        y: point.Y.into(),
    }
}

/// How large `element` is laid out.
fn size_of(element: &UIElement) -> (f64, f64) {
    element
        .cast::<FrameworkElement>()
        .and_then(|element| Ok((element.ActualWidth()?, element.ActualHeight()?)))
        .unwrap_or_default()
}

/// A pointer went down, as the root hears it: kept where it fell on something she can carry, by a
/// mouse's or a pen's main button or a finger.
pub(super) fn pressed(args: &PointerRoutedEventArgs) {
    drop(PRESSED.take());
    // A drag its list ended without a word leaves nothing in her hand.
    finished(DataPackageOperation::None);
    let Some(on) = source(args) else {
        return;
    };
    let row = row(&on);
    let within = || {
        let (item, _) = row.as_ref()?;
        super::walk_from(item.cast().ok()?, |inside| {
            Some((carries(inside)?, inside.cast().ok()?))
        })
    };
    // A row's sign and its edges are the row's too, and a press there drags it.
    let Some((tag, element)) = carrying(&on).or_else(within) else {
        return;
    };
    let Ok(point) = args.GetCurrentPoint(None::<&UIElement>) else {
        return;
    };
    let main = point
        .Properties()
        .and_then(|properties| properties.IsLeftButtonPressed())
        .unwrap_or(false);
    let (Ok(pointer), Ok(at), Ok(kind)) = (
        args.Pointer().and_then(|pointer| pointer.PointerId()),
        point.Position(),
        point.PointerDeviceType(),
    ) else {
        return;
    };
    if !main {
        return;
    }
    let rides = row.and_then(|(item, list)| riding(&item, &list).ok());
    let finger = (kind == PointerDeviceType::Touch && rides.is_none())
        .then(|| args.GetCurrentPoint(&element).ok())
        .flatten()
        .map(|point| (point, Instant::now()));
    if finger.is_some() {
        ticking();
    }
    PRESSED.set(Some(Pressed {
        pointer,
        tag,
        element,
        on: on.cast().ok(),
        at: spot(at),
        finger,
        mouse: kind == PointerDeviceType::Mouse,
        rides,
    }));
}

/// The row `on` is in, of a list whose rows she puts in order, and the list.
fn row(on: &IInspectable) -> Option<(UIElement, ListViewBase)> {
    let mut row = None;
    let mut at = on.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if row.is_none() {
            row = element
                .cast::<ListViewItem>()
                .and_then(|row| row.cast())
                .ok();
        } else if let Ok(list) = element.cast::<ListViewBase>() {
            return list
                .CanReorderItems()
                .unwrap_or(false)
                .then_some((row?, list));
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// Hears the drag `list` begins of `row`, which carries what she pressed there.
fn riding(row: &UIElement, list: &ListViewBase) -> windows_core::Result<Vec<EventRevoker>> {
    // A list tells its drag's end only where its rows may be dragged out of it.
    list.SetCanDragItems(true)?;
    let starting = row.DragStarting(|_, args| {
        if let (Some(args), Some(mut pressed)) = (args.as_ref(), PRESSED.take()) {
            let heard = pressed.rides.take().unwrap_or_default();
            let held = args
                .GetPosition(&pressed.element)
                .map_or(Spot::default(), spot);
            if taken_up(&pressed, held, heard) {
                // The list puts the row down among the others as a move.
                let _ = filled(
                    args,
                    DataPackageOperation::Copy | DataPackageOperation::Move,
                );
            }
        }
    })?;
    let completed = list.DragItemsCompleted(|_, args| {
        let result = args.as_ref().and_then(|args| args.DropResult().ok());
        finished(result.unwrap_or(DataPackageOperation::None));
    })?;
    Ok(vec![starting, completed])
}

/// The tag `element` holds where she can carry it now.
fn carries(element: &DependencyObject) -> Option<Rc<str>> {
    let tag = AutomationProperties::GetAutomationId(element).ok()?;
    let tag = tag.to_string_lossy();
    let held = || CARRIED.with_borrow(|carried| carried.get(&*tag).is_some_and(Given::held));
    (tag.starts_with(CARRIES) && held()).then(|| Rc::from(&*tag))
}

/// The nearest element she can carry at or above `on`, with its tag.
fn carrying(on: &IInspectable) -> Option<(Rc<str>, UIElement)> {
    let mut at = on.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if let Some(tag) = carries(&element) {
            return Some((tag, element.cast().ok()?));
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// A pointer moved, as the root hears it: a press drawn past Windows' distance carries, and a
/// finger's scrolls instead. A list drags its own row.
pub(super) fn moved(args: &PointerRoutedEventArgs) {
    if PRESSED.with_borrow(|pressed| {
        pressed
            .as_ref()
            .is_none_or(|pressed| pressed.rides.is_some())
    }) {
        return;
    }
    let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId()) else {
        return;
    };
    let Some(to) = args
        .GetCurrentPoint(None::<&UIElement>)
        .and_then(|point| point.Position())
        .ok()
    else {
        return;
    };
    // SAFETY: the call takes a number and gives one.
    let least = |index| f64::from(unsafe { GetSystemMetrics(index) }) * WINUI_TAKES;
    let away = PRESSED.with_borrow(|pressed| {
        pressed.as_ref().is_some_and(|pressed| {
            pressed.pointer == pointer
                && drawn_away(pressed.at, spot(to), (least(DRAG_WIDE), least(DRAG_HIGH)))
        })
    });
    if !away {
        return;
    }
    let Some(pressed) = PRESSED.take() else {
        return;
    };
    if pressed.finger.is_some() {
        return;
    }
    if let Ok(point) = args.GetCurrentPoint(&pressed.element) {
        begin(&pressed, &point);
    }
}

/// A pointer went up or was cancelled, as `let_go` says, or a control lost hold of it: its press
/// carries nothing. A list lets go of the pointer before it drags its row
/// (`AutomaticDragHelper.cpp`), so a press that goes with that drag outlasts the loss.
pub(super) fn ended(pointer: u32, let_go: bool) {
    let its = PRESSED.with_borrow(|pressed| {
        pressed.as_ref().is_some_and(|pressed| {
            pressed.pointer == pointer && (let_go || pressed.rides.is_none())
        })
    });
    if its {
        drop(PRESSED.take());
    }
}

/// Carries what `pressed` fell on, from `point` of it.
fn begin(pressed: &Pressed, point: &PointerPoint) {
    let held = point.Position().map_or(Spot::default(), spot);
    // The control the press fell in holds the pointer until it is let go of.
    let mut at = pressed.on.clone();
    while let Some(element) = at {
        let _ = element.ReleasePointerCaptures();
        if element == pressed.element {
            break;
        }
        at = element
            .cast::<DependencyObject>()
            .and_then(|element| VisualTreeHelper::GetParent(&element))
            .and_then(|parent| parent.cast())
            .ok();
    }
    let starting = pressed.element.DragStarting(|_, args| {
        if let Some(args) = args.as_ref() {
            let _ = filled(args, DataPackageOperation::Copy);
        }
    });
    let completed = pressed.element.DropCompleted(|_, args| {
        let result = args.as_ref().and_then(|args| args.DropResult().ok());
        finished(result.unwrap_or(DataPackageOperation::None));
    });
    let heard = starting.into_iter().chain(completed).collect();
    if taken_up(pressed, held, heard) && pressed.element.StartDragAsync(point).is_err() {
        finished(DataPackageOperation::None);
    }
}

/// What `pressed` fell on is in her hand, held at `held` of it, until what `heard` hears ends it;
/// and whether it is one she can still carry.
fn taken_up(pressed: &Pressed, held: Spot, heard: Vec<EventRevoker>) -> bool {
    let Some(given) = CARRIED.with_borrow(|carried| carried.get(&pressed.tag).cloned()) else {
        return false;
    };
    find();
    let began = given.began().cloned();
    HAND.set(Some(Hand {
        given,
        held,
        size: size_of(&pressed.element),
        landed: false,
        over: None,
        mouse: pressed.mouse,
        _heard: heard,
    }));
    ticking();
    if let Some(began) = began {
        began.call(());
    }
    true
}

/// What another program is given of what she carries, as Windows begins the drag, which may end as
/// any of `allowed`.
fn filled(args: &DragStartingEventArgs, allowed: DataPackageOperation) -> windows_core::Result<()> {
    args.SetAllowedOperations(allowed)?;
    let data = args.Data()?;
    data.SetRequestedOperation(DataPackageOperation::Copy)?;
    let out = HAND.with_borrow(|hand| {
        let copied = hand.as_ref()?.given.out()?;
        Some((
            HSTRING::from(copied.words()),
            copied.table().map(HSTRING::from),
        ))
    });
    if let Some((words, table)) = out {
        data.SetText(&words)?;
        if let Some(table) = table {
            data.SetHtmlFormat(&HtmlFormatHelper::CreateHtmlFormat(&table)?)?;
        }
    }
    Ok(())
}

/// She let go, or gave up: whether anything took it, the program's own places, its own list or
/// another program.
fn finished(result: DataPackageOperation) {
    let Some(hand) = HAND.take() else {
        return;
    };
    unshown(None);
    if let Some(ended) = hand.given.ended() {
        ended
            .clone()
            .call(hand.landed || result != DataPackageOperation::None);
    }
}

/// What the place tagged `tag` answers of what she carries, her pointer at `at` of it.
fn answer(tag: &str, element: &UIElement, at: Spot) -> Option<Answer> {
    let place = TAKERS.with_borrow(|takers| takers.get(tag).map(|taker| taker.place.clone()))?;
    let (given, stands) = HAND.with_borrow(|hand| {
        let hand = hand.as_ref()?;
        let stands = Area {
            x: at.x - hand.held.x,
            y: at.y - hand.held.y,
            width: hand.size.0,
            height: hand.size.1,
        };
        Some((hand.given.clone(), stands))
    })?;
    place.ask(given.thing(), at, stands, size_of(element))
}

fn element_of(tag: &str) -> Option<UIElement> {
    TAKERS.with_borrow(|takers| takers.get(tag).and_then(|taker| taker.element.clone()))
}

fn over(tag: &str, args: &DragEventArgs) {
    if HAND.with_borrow(Option::is_none) {
        return;
    }
    let Some(element) = element_of(tag) else {
        return;
    };
    let (Ok(at), Ok(from_corner)) = (
        args.GetPosition(&element),
        args.GetPosition(None::<&UIElement>),
    ) else {
        return;
    };
    let answered = answer(tag, &element, spot(at));
    let rests = TAKERS.with_borrow(|takers| {
        takers
            .get(tag)
            .is_some_and(|taker| taker.place.rested().is_some())
    });
    if answered.is_some() || rests {
        stood(tag, from_corner);
    }
    let Some(answer) = answered else {
        unshown(Some(tag));
        return;
    };
    let taken = answer.does.is_some();
    let _ = args.SetAcceptedOperation(if taken {
        DataPackageOperation::Copy
    } else {
        DataPackageOperation::None
    });
    if let Ok(shows) = args.DragUIOverride() {
        let _ = shows.SetCaption(&HSTRING::from(&answer.caption));
        let _ = shows.SetIsCaptionVisible(!answer.caption.is_empty());
        // Windows' sign for a copy would say a second one is made; its sign for a refusal stands.
        let _ = shows.SetIsGlyphVisible(!taken);
    }
    let _ = args.SetHandled(true);
    show(tag, answer.outline);
}

/// She is over the place tagged `tag`, her pointer at `at` from the window's corner.
fn stood(tag: &str, at: Point) {
    HAND.with_borrow_mut(|hand| {
        let Some(hand) = hand.as_mut() else {
            return;
        };
        if let Some(over) = hand.over.as_mut().filter(|over| &*over.tag == tag) {
            over.at = at;
        } else {
            hand.over = Some(Overed {
                tag: Rc::from(tag),
                at,
                since: Instant::now(),
                rested: false,
            });
        }
    });
    ticking();
}

fn left(tag: &str, _args: &DragEventArgs) {
    unshown(Some(tag));
    HAND.with_borrow_mut(|hand| {
        if let Some(hand) = hand.as_mut()
            && hand.over.as_ref().is_some_and(|over| &*over.tag == tag)
        {
            hand.over = None;
        }
    });
}

fn dropped(tag: &str, args: &DragEventArgs) {
    let Some(element) = element_of(tag) else {
        return;
    };
    let Ok(at) = args.GetPosition(&element) else {
        return;
    };
    let Some(answer) = answer(tag, &element, spot(at)) else {
        return;
    };
    let _ = args.SetHandled(true);
    unshown(None);
    let Some(does) = answer.does else {
        return;
    };
    let _ = args.SetAcceptedOperation(DataPackageOperation::Copy);
    HAND.with_borrow_mut(|hand| {
        if let Some(hand) = hand.as_mut() {
            hand.landed = true;
        }
    });
    does();
}

/// Shows the outline of the place tagged `tag` at `area` of it, and no other place's.
fn show(tag: &str, area: Option<Area>) {
    let outline =
        TAKERS.with_borrow(|takers| takers.get(tag).map(|taker| Rc::clone(&taker.outline)));
    let shown = SHOWN.with_borrow(Clone::clone);
    if shown != outline || area.is_none() {
        unshown(None);
    }
    let (Some(outline), Some(area)) = (outline, area) else {
        return;
    };
    if place(&outline, area, LINE).is_ok() {
        SHOWN.set(Some(outline));
    }
}

/// Hides the outline shown, or only that of the place tagged `tag`.
fn unshown(tag: Option<&str>) {
    let its = tag.and_then(|tag| {
        TAKERS.with_borrow(|takers| takers.get(tag).map(|taker| Rc::clone(&taker.outline)))
    });
    if tag.is_some() && SHOWN.with_borrow(|shown| *shown != its) {
        return;
    }
    if let Some(outline) = SHOWN.take() {
        let _ = place(&outline, Area::default(), 0.0);
    }
}

/// Stands the outline tagged `tag` at `area`, its line `line` wide.
fn place(tag: &str, area: Area, line: f64) -> windows_core::Result<()> {
    let Some(outline) = tagged(tag) else {
        return Ok(());
    };
    let border = outline.cast::<super::bindings::Border>()?;
    border.SetBorderThickness(thickness(line, line, line, line))?;
    let outline = outline.cast::<FrameworkElement>()?;
    outline.SetMargin(thickness(area.x, area.y, 0.0, 0.0))?;
    outline.SetWidth(area.width.max(0.0))?;
    outline.SetHeight(area.height.max(0.0))
}

const fn thickness(left: f64, top: f64, right: f64, bottom: f64) -> Thickness {
    Thickness {
        Left: left,
        Top: top,
        Right: right,
        Bottom: bottom,
    }
}

/// Looks again each tick, until nothing she holds needs it.
fn ticking() {
    if TIMER.get() == 0 {
        let ticked: Ticked = ticked;
        // SAFETY: a timer of the thread's own, with no window, that calls a function of this
        // module's on the thread that sets it.
        TIMER.set(unsafe { SetTimer(null_mut(), 0, TICK, ticked as *const c_void) });
    }
}

fn still() {
    let timer = TIMER.replace(0);
    if timer != 0 {
        // SAFETY: the timer this thread set, ended once.
        unsafe { KillTimer(null_mut(), timer) };
    }
}

unsafe extern "system" fn ticked(_window: *mut c_void, _message: u32, _event: usize, _now: u32) {
    let holding = PRESSED.with_borrow(|pressed| {
        pressed
            .as_ref()
            .and_then(|pressed| pressed.finger.as_ref())
            .map(|(_, since)| since.elapsed() >= HOLDING)
    });
    if holding == Some(true)
        && let Some(pressed) = PRESSED.take()
        && let Some((point, _)) = &pressed.finger
    {
        begin(&pressed, point);
    }
    let over = HAND.with_borrow(|hand| {
        hand.as_ref()
            .and_then(|hand| hand.over.as_ref())
            .map(|over| (Rc::clone(&over.tag), over.at))
    });
    let carrying = HAND.with_borrow(Option::is_some);
    if carrying && LOOKED.get().is_none_or(|looked| looked.elapsed() >= LOOKS) {
        // What turned beneath her hand may hold places drawn since.
        LOOKED.set(Some(Instant::now()));
        find();
    }
    let Some((tag, at)) = over else {
        if !carrying && holding != Some(false) {
            still();
        }
        return;
    };
    rest(&tag);
    if let Some(element) = element_of(&tag)
        && scroll(&element, at)
        && let Ok(within) = element
            .TransformToVisual(None::<&UIElement>)
            .and_then(|to| to.Inverse())
            .and_then(|from| from.TransformPoint(at))
        && let Some(answer) = answer(&tag, &element, spot(within))
    {
        // What stands beneath her pointer has moved.
        show(&tag, answer.outline);
        // Windows asks a place again only as the pointer moves, and takes the words beside it only then. A finger or a
        // pen is never still, and a mouse is moved by nothing, which is asked as any move is.
        if HAND.with_borrow(|hand| hand.as_ref().is_some_and(|hand| hand.mouse)) {
            // SAFETY: the call takes numbers and gives nothing.
            unsafe { mouse_event(MOUSE_MOVES, 0, 0, 0, 0) };
        }
    }
}

/// Tells the place tagged `tag` once she has held the thing over it for Windows' hover time.
fn rest(tag: &str) {
    let mut hover: u32 = 400;
    // SAFETY: the call writes one number into the one it is given, which outlives it.
    unsafe { SystemParametersInfoW(HOVER_TIME, 0, from_mut(&mut hover).cast(), 0) };
    let due = HAND.with_borrow_mut(|hand| {
        let over = hand.as_mut().and_then(|hand| hand.over.as_mut())?;
        let due = !over.rested && over.since.elapsed() >= Duration::from_millis(hover.into());
        over.rested |= due;
        due.then_some(())
    });
    if due.is_none() {
        return;
    }
    let told = TAKERS.with_borrow(|takers| {
        takers
            .get(tag)
            .and_then(|taker| taker.place.rested().cloned())
    });
    if let Some(told) = told {
        told.call(());
    }
}

/// Scrolls the nearest area around or inside `element` that her pointer, `at` from the window's
/// corner, is near an edge of; and whether it did.
fn scroll(element: &UIElement, at: Point) -> bool {
    let mut around = element.cast::<DependencyObject>().ok();
    while let Some(one) = around {
        if let Ok(area) = one.cast::<ScrollViewer>()
            && scrolls(&area, at).unwrap_or(false)
        {
            return true;
        }
        around = VisualTreeHelper::GetParent(&one).ok();
    }
    let Ok(start) = element.cast::<DependencyObject>() else {
        return false;
    };
    super::walk_from(start, |one| {
        let area = one.cast::<ScrollViewer>().ok()?;
        scrolls(&area, at).unwrap_or(false).then_some(())
    })
    .is_some()
}

fn scrolls(area: &ScrollViewer, at: Point) -> windows_core::Result<bool> {
    let element = area.cast::<UIElement>()?;
    let within = spot(
        element
            .TransformToVisual(None::<&UIElement>)?
            .Inverse()?
            .TransformPoint(at)?,
    );
    let (wide, high) = (area.ViewportWidth()?, area.ViewportHeight()?);
    if within.x < 0.0 || within.y < 0.0 || within.x > wide || within.y > high {
        return Ok(false);
    }
    let moved = |at: f64, long: f64, now: f64, most: f64| {
        let to = (now + scrolled(at, long)).clamp(0.0, most.max(0.0));
        ((to - now).abs() > 0.1).then_some(to)
    };
    let across = moved(
        within.x,
        wide,
        area.HorizontalOffset()?,
        area.ScrollableWidth()?,
    );
    let down = moved(
        within.y,
        high,
        area.VerticalOffset()?,
        area.ScrollableHeight()?,
    );
    if across.is_none() && down.is_none() {
        return Ok(false);
    }
    area.ChangeView(across, down, None)
}
