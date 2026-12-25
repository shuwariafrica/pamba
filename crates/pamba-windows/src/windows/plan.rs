//! A plan: WinUI's panel composed from Rust, whose layout pass places each child by the plan's
//! own measure under a scale and an origin, and which follows her hand by laying its children
//! anew, with no property written and no drawing made.
#![allow(
    unsafe_code,
    clippy::inline_always,
    reason = "the vtables and casts `implement` writes for the panel's overrides, which Windows calls"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use windows_core::{IInspectable, IUnknownImpl as _, Interface as _, Ref, Result, implement};
use windows_reactor::{ElementKind, Setting};

use crate::logic::plan::{Clear, Fingers, Limits, Placed, Sight};
use crate::view::PlanView;
use crate::windows::drawn::{Ui, bindings, span};
use crate::windows::xaml::agile::boxed;
// The panel is composed, measured and arranged through the set that composes a flow's.
use crate::windows::xaml::flow::bindings::{
    IFrameworkElementOverrides, IFrameworkElementOverrides_Impl, Panel, Rect, Size,
};

/// How far one notch of a wheel moves a plan, in effective pixels: Windows' own for a list.
const NOTCH: f64 = 48.0;
/// How much nearer one notch of a wheel with Ctrl makes a plan.
const NEARER: f64 = 1.1;
/// How long after a wheel's last turn its gesture is taken to have ended.
const SETTLED: std::time::Duration = std::time::Duration::from_millis(160);

/// What takes a place of the plan she pressed, in its units.
pub(crate) type Pressed = Rc<dyn Fn((f64, f64))>;
/// What is told what of the plan is in view.
pub(crate) type Viewed = Rc<dyn Fn(PlanView)>;

/// What a plan's drawing gives its panel.
#[derive(Clone)]
pub(crate) struct Planned {
    pub(crate) placed: Rc<[Placed]>,
    pub(crate) sight: Sight,
    pub(crate) zoom_across: Limits,
    pub(crate) zoom_down: Limits,
    pub(crate) pans: (bool, bool),
    pub(crate) press: Option<Pressed>,
    pub(crate) viewed: Option<Viewed>,
}

/// Whether two of what a drawing may give are the same one.
fn same<T: ?Sized>(one: Option<&Rc<T>>, other: Option<&Rc<T>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Rc::ptr_eq(one, other),
        (None, None) => true,
        _ => false,
    }
}

impl PartialEq for Planned {
    fn eq(&self, other: &Self) -> bool {
        self.placed == other.placed
            && self.sight == other.sight
            && self.zoom_across == other.zoom_across
            && self.zoom_down == other.zoom_down
            && self.pans == other.pans
            && same(self.press.as_ref(), other.press.as_ref())
            && same(self.viewed.as_ref(), other.viewed.as_ref())
    }
}

/// What a plan's panel lays out by, shared between the panel, what hears her hand on it, and the
/// drawing's setting.
struct State {
    given: Planned,
    /// What her hand has made of the sight since the drawing last said it; none where it stands
    /// as drawn.
    live: Option<Sight>,
    /// The panel's size as last arranged, in effective pixels.
    size: (f64, f64),
    /// The size the program was last told.
    told: Option<(f64, f64)>,
    /// The panel, while her hand has placed its children without measuring them.
    unmeasured: Option<bindings::UIElement>,
    /// The fingers down on the plan and on what stands in it.
    fingers: Fingers,
}

impl State {
    fn sight(&self) -> Sight {
        self.live.unwrap_or(self.given.sight).sound()
    }
}

thread_local! {
    /// Each plan's state by the identity of its panel, from when the panel is made until the
    /// setting that holds it goes.
    static PLANS: RefCell<HashMap<usize, Weak<RefCell<State>>>> = RefCell::new(HashMap::new());
    /// The state of the panel being made, taken by the setting first applied to it.
    static MADE: RefCell<Vec<(usize, Rc<RefCell<State>>)>> = const { RefCell::new(Vec::new()) };
}

fn identity(object: &IInspectable) -> usize {
    object
        .cast::<windows_core::IUnknown>()
        .map_or(0, |unknown| unknown.as_raw() as usize)
}

/// The plan's own measure at `point` of the panel `panel`, in effective pixels from its top
/// left corner, as the plan stands in view now; none where `panel` is no plan's.
pub(crate) fn unit_at(panel: &IInspectable, point: (f64, f64)) -> Option<(f64, f64)> {
    let state = PLANS.with_borrow(|plans| plans.get(&identity(panel)).and_then(Weak::upgrade))?;
    let sight = state.try_borrow().ok()?.sight();
    Some(sight.unit_at(point))
}

/// Where a room of the plan of the panel `panel` lies in the panel, in effective pixels from
/// its top left corner, as the plan stands in view now; none where `panel` is no plan's.
pub(crate) fn room_of(
    panel: &IInspectable,
    room: (f64, f64, f64, f64),
) -> Option<(f64, f64, f64, f64)> {
    let state = PLANS.with_borrow(|plans| plans.get(&identity(panel)).and_then(Weak::upgrade))?;
    let sight = state.try_borrow().ok()?.sight();
    Some(sight.room_of(room))
}

pub(crate) const KIND: ElementKind = ElementKind {
    name: "pamba.plan",
    make: composed,
};

fn empty() -> Planned {
    Planned {
        placed: Rc::from([]),
        sight: Sight {
            scale: (1.0, 1.0),
            origin: (0.0, 0.0),
        },
        zoom_across: None,
        zoom_down: None,
        pans: (false, false),
        press: None,
        viewed: None,
    }
}

/// A panel for a plan.
fn composed() -> Result<IInspectable> {
    let state = Rc::new(RefCell::new(State {
        given: empty(),
        live: None,
        size: (0.0, 0.0),
        told: None,
        unmeasured: None,
        fingers: Fingers::default(),
    }));
    let panel: IInspectable = Panel::compose(Laying {
        state: Ui::new(Rc::clone(&state)),
    })?
    .cast()?;
    // A plan takes presses on its own ground, which a panel with no ground lets through.
    let ground = bindings::SolidColorBrush::new()?;
    ground.SetColor(bindings::Color {
        A: 0,
        R: 0,
        G: 0,
        B: 0,
    })?;
    panel.cast::<bindings::Panel>()?.SetBackground(&ground)?;
    let at = identity(&panel);
    PLANS.with_borrow_mut(|plans| plans.insert(at, Rc::downgrade(&state)));
    MADE.with_borrow_mut(|made| made.push((at, state)));
    Ok(panel)
}

#[implement(IFrameworkElementOverrides, Compose = true)]
struct Laying {
    state: Ui<Rc<RefCell<State>>>,
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a length on the screen is far inside an `f32`'s range"
)]
fn float(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}

impl Laying_Impl {
    fn panel(&self) -> Result<Panel> {
        self.to_object().cast()
    }
}

impl IFrameworkElementOverrides_Impl for Laying_Impl {
    fn MeasureOverride(&self, available: &Size) -> Result<Size> {
        let began = std::time::Instant::now();
        let panel = self.panel()?;
        let children = panel.Children()?;
        if let Some(state) = self.state.get() {
            let state = state.borrow();
            let sight = state.sight();
            for index in 0..children.Size()? {
                let child = children.GetAt(index)?;
                let placed = usize::try_from(index)
                    .ok()
                    .and_then(|index| state.given.placed.get(index));
                let room = match placed.and_then(|placed| Some((placed, placed.extent?))) {
                    Some((placed, extent)) => {
                        let (width, height) = sight.room(placed, extent);
                        Size {
                            width: float(width),
                            height: float(height),
                        }
                    }
                    None => Size {
                        width: f32::INFINITY,
                        height: f32::INFINITY,
                    },
                };
                child.Measure(room)?;
            }
        }
        // A plan is a view onto what it holds: it takes the room it is given and asks for none.
        let given = |length: f32| if length.is_finite() { length } else { 0.0 };
        crate::windows::times::laid_out(began.elapsed());
        Ok(Size {
            width: given(available.width),
            height: given(available.height),
        })
    }

    fn ArrangeOverride(&self, room: &Size) -> Result<Size> {
        let began = std::time::Instant::now();
        let panel = self.panel()?;
        let children = panel.Children()?;
        if let Some(state) = self.state.get() {
            let sized = (f64::from(room.width), f64::from(room.height));
            let changed = {
                let mut state = state.borrow_mut();
                let changed = state.size != sized;
                state.size = sized;
                changed
            };
            let state_ref = state.borrow();
            let sight = state_ref.sight();
            for index in 0..children.Size()? {
                let child = children.GetAt(index)?;
                let desired = child.DesiredSize()?;
                let placed = usize::try_from(index)
                    .ok()
                    .and_then(|index| state_ref.given.placed.get(index))
                    .copied()
                    .unwrap_or_default();
                let (x, y, width, height) = sight.rect(
                    &placed,
                    (f64::from(desired.width), f64::from(desired.height)),
                );
                child.Arrange(Rect {
                    x: float(x),
                    y: float(y),
                    width: float(width),
                    height: float(height),
                })?;
            }
            drop(state_ref);
            // What stands outside the plan's own edge is cut there.
            let clip = bindings::RectangleGeometry::new()?;
            clip.SetRect(bindings::Rect {
                X: 0.0,
                Y: 0.0,
                Width: room.width,
                Height: room.height,
            })?;
            panel.cast::<bindings::UIElement>()?.SetClip(&clip)?;
            if changed {
                settle_soon(state);
            }
        }
        crate::windows::times::laid_out(began.elapsed());
        Ok(*room)
    }

    fn OnApplyTemplate(&self) -> Result<()> {
        Ok(())
    }

    // A panel has no visual states to go to.
    fn GoToElementStateCore(
        &self,
        _state: &windows_core::HSTRING,
        _transitions: bool,
    ) -> Result<bool> {
        Ok(false)
    }
}

thread_local! {
    /// The one pause after which the plans whose view changed tell their programs.
    static PAUSE: RefCell<Option<Pause>> = const { RefCell::new(None) };
    /// The plans that wait on that pause.
    static WAITING: RefCell<Vec<Weak<RefCell<State>>>> = const { RefCell::new(Vec::new()) };
}

struct Pause {
    timer: bindings::DispatcherQueueTimer,
    _tick: windows_core::EventRevoker,
}

/// Tells the program what is in view of the plan of `state`, where it asks to be told and it
/// differs from what it was told.
fn tell(state: &Rc<RefCell<State>>) {
    let (viewed, view) = {
        let mut held = state.borrow_mut();
        // Her hand has rested: each child is measured in the room it now has.
        if let Some(panel) = held.unmeasured.take() {
            lay(&panel);
        }
        let sight = held.sight();
        held.told = Some(held.size);
        (
            held.given.viewed.clone(),
            PlanView {
                scale: sight.scale,
                origin: sight.origin,
                size: held.size,
            },
        )
    };
    // Called with nothing borrowed: the program's step may draw, which gives the plan anew.
    if let Some(viewed) = viewed {
        viewed(view);
    }
}

/// Has the plan of `state` tell its program what is in view once her hand has rested.
fn settle_soon(state: &Rc<RefCell<State>>) {
    WAITING.with_borrow_mut(|waiting| {
        if !waiting
            .iter()
            .any(|held| held.upgrade().is_some_and(|held| Rc::ptr_eq(&held, state)))
        {
            waiting.push(Rc::downgrade(state));
        }
    });
    let started = PAUSE.with_borrow_mut(|pause| -> Result<()> {
        if pause.is_none() {
            let timer = bindings::DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
            timer.SetInterval(span(SETTLED))?;
            timer.SetIsRepeating(false)?;
            let tick = timer.Tick(|_, _| {
                for state in WAITING.take().iter().filter_map(Weak::upgrade) {
                    tell(&state);
                }
            })?;
            *pause = Some(Pause { timer, _tick: tick });
        }
        if let Some(pause) = pause.as_ref() {
            // Started again, the pause runs whole from now.
            pause.timer.Stop()?;
            pause.timer.Start()?;
        }
        Ok(())
    });
    if let Err(refused) = started {
        crate::windows::told::refused("a plan's pause", &refused);
    }
}

/// Lays the panel anew by its state: each child measured in its new room, then placed.
fn lay(panel: &bindings::UIElement) {
    let _ = panel.InvalidateMeasure();
    let _ = panel.InvalidateArrange();
}

/// Places the panel's children anew by its state, each as it was last measured: what a child
/// holds is cut at its new length or stands in it, and is measured again once her hand rests.
/// Measuring is by far the dearer half of laying a plan, and her hand moves many times a second.
fn place(panel: &bindings::UIElement) {
    let _ = panel.InvalidateArrange();
}

/// What a plan keeps with its panel: its state, and what hears her hand on it.
pub(crate) struct Kept {
    state: Rc<RefCell<State>>,
    at: usize,
    _heard: Vec<windows_core::EventRevoker>,
    panel: bindings::UIElement,
    /// What hears the fingers, also where what stands in the plan takes them.
    fingers: Vec<(bindings::RoutedEvent, IInspectable)>,
}

impl Drop for Kept {
    fn drop(&mut self) {
        for (event, handler) in &self.fingers {
            let _ = self.panel.RemoveHandler(event, handler);
        }
        PLANS.with_borrow_mut(|plans| plans.remove(&self.at));
    }
}

/// Takes `sight` as what her hand has made of the plan of `state`, lays it and has the program
/// told once her hand has rested.
fn moved(state: &Rc<RefCell<State>>, panel: &bindings::UIElement, sight: Sight) {
    let changed = {
        let mut held = state.borrow_mut();
        let changed = held.sight() != sight;
        if changed {
            held.live = Some(sight);
        }
        changed
    };
    if changed {
        place(panel);
        state.borrow_mut().unmeasured = Some(panel.clone());
        settle_soon(state);
    }
}

/// What a pointer has done on the plan or on what stands in it.
#[derive(Clone, Copy)]
enum Touch {
    Down,
    Moved,
    Lifted,
}

/// Hears each finger on the plan, also where what stands in the plan takes it: Windows gives a
/// finger to what lies beneath it, and two that lie on two things are one gesture only here.
fn hear_fingers(
    panel: &bindings::UIElement,
    state: &Rc<RefCell<State>>,
) -> Result<Vec<(bindings::RoutedEvent, IInspectable)>> {
    let mut heard = Vec::new();
    for (event, touch) in [
        (bindings::UIElement::PointerPressedEvent()?, Touch::Down),
        (bindings::UIElement::PointerMovedEvent()?, Touch::Moved),
        (bindings::UIElement::PointerReleasedEvent()?, Touch::Lifted),
        (bindings::UIElement::PointerCanceledEvent()?, Touch::Lifted),
        (bindings::UIElement::PointerExitedEvent()?, Touch::Lifted),
    ] {
        let held = Ui::new((Rc::clone(state), panel.clone()));
        let handler = boxed(bindings::PointerEventHandler::new(
            move |_, args: Ref<'_, bindings::PointerRoutedEventArgs>| {
                if let (Some((state, panel)), Some(args)) = (held.get(), args.as_ref()) {
                    let _ = touched(state, panel, args, touch);
                }
                Ok(())
            },
        ))?;
        panel.AddHandler(&event, &handler, true)?;
        heard.push((event, handler));
    }
    Ok(heard)
}

fn touched(
    state: &Rc<RefCell<State>>,
    panel: &bindings::UIElement,
    args: &bindings::PointerRoutedEventArgs,
    touch: Touch,
) -> Result<()> {
    let pointer = args.Pointer()?;
    if pointer.PointerDeviceType()? != bindings::PointerDeviceType::Touch {
        return Ok(());
    }
    let finger = pointer.PointerId()?;
    let at = args.GetCurrentPoint(panel)?.Position()?;
    let at = (f64::from(at.X), f64::from(at.Y));
    let pinch = match touch {
        Touch::Down => {
            state.borrow_mut().fingers.went_down(finger, at);
            None
        }
        Touch::Lifted => {
            state.borrow_mut().fingers.lifted(finger);
            None
        }
        Touch::Moved => state.borrow_mut().fingers.moved(finger, at),
    };
    if let Some(pinch) = pinch {
        let made = {
            let held = state.borrow();
            let given = &held.given;
            held.sight()
                .zoomed(pinch.by, pinch.about, given.zoom_across, given.zoom_down)
                .panned(pinch.then, given.pans.0, given.pans.1)
        };
        moved(state, panel, made);
    }
    Ok(())
}

/// Whether two fingers are down on the plan `element` stands in, so that neither of them is
/// taking hold of `element`.
pub(crate) fn pinched(element: &IInspectable) -> bool {
    let mut above = element.cast::<bindings::DependencyObject>().ok();
    while let Some(now) = above {
        let at = now.cast().map_or(0, |now| identity(&now));
        let plan = PLANS.with_borrow(|plans| plans.get(&at).and_then(Weak::upgrade));
        if let Some(plan) = plan {
            return plan.borrow().fingers.pinching();
        }
        above = bindings::VisualTreeHelper::GetParent(&now).ok();
    }
    false
}

fn hear(
    panel: &bindings::UIElement,
    state: &Rc<RefCell<State>>,
) -> Result<Vec<windows_core::EventRevoker>> {
    let held = |state: &Rc<RefCell<State>>, panel: &bindings::UIElement| {
        Ui::new((Rc::clone(state), panel.clone()))
    };
    let wheel = held(state, panel);
    let wheeled = panel.PointerWheelChanged(move |_, turned| {
        let (Some((state, panel)), Some(turned)) = (wheel.get(), turned.as_ref()) else {
            return;
        };
        let Ok(point) = turned.GetCurrentPoint(panel) else {
            return;
        };
        let (Ok(at), Ok(properties)) = (point.Position(), point.Properties()) else {
            return;
        };
        let delta = f64::from(properties.MouseWheelDelta().unwrap_or(0)) / 120.0;
        let sideways = properties.IsHorizontalMouseWheel().unwrap_or(false);
        let keys = turned.KeyModifiers().map_or(0, |keys| keys.0);
        let (control, shift) = (keys & 1 != 0, keys & 4 != 0);
        let (sight, given) = {
            let held = state.borrow();
            (held.sight(), held.given.clone())
        };
        let made = if control {
            if given.zoom_across.is_none() && given.zoom_down.is_none() {
                return;
            }
            sight.zoomed(
                NEARER.powf(delta),
                (f64::from(at.X), f64::from(at.Y)),
                given.zoom_across,
                given.zoom_down,
            )
        } else {
            let across = sideways || shift;
            if (across && !given.pans.0) || (!across && !given.pans.1) {
                return;
            }
            let by = if across {
                (if sideways { -delta } else { delta } * NOTCH, 0.0)
            } else {
                (0.0, delta * NOTCH)
            };
            sight.panned(by, given.pans.0, given.pans.1)
        };
        let _ = turned.SetHandled(true);
        moved(state, panel, made);
    })?;
    let finger = held(state, panel);
    let dragged = panel.ManipulationDelta(move |_, moving| {
        let (Some((state, panel)), Some(moving)) = (finger.get(), moving.as_ref()) else {
            return;
        };
        let Ok(delta) = moving.Delta() else {
            return;
        };
        let _ = moving.SetHandled(true);
        let (sight, pans, pinching) = {
            let held = state.borrow();
            (held.sight(), held.given.pans, held.fingers.pinching())
        };
        // Two fingers are followed as fingers, whatever each of them lies on.
        if pinching {
            return;
        }
        let by = (
            f64::from(delta.Translation.X),
            f64::from(delta.Translation.Y),
        );
        let made = sight.panned(by, pans.0, pans.1);
        moved(state, panel, made);
    })?;
    let tapped = held(state, panel);
    let pressed = panel.Tapped(move |_, tap| {
        let (Some((state, panel)), Some(tap)) = (tapped.get(), tap.as_ref()) else {
            return;
        };
        if crate::windows::xaml::on_a_control_within(tap, panel) {
            return;
        }
        let Ok(at) = tap.GetPosition(panel) else {
            return;
        };
        let (press, sight) = {
            let held = state.borrow();
            (held.given.press.clone(), held.sight())
        };
        if let Some(press) = press {
            let _ = tap.SetHandled(true);
            // The plan's own ground is a thing she pressed, as a control is: what the press
            // brings where she pressed takes no press of hers before she can have seen it.
            let known = panel.cast::<IInspectable>().map(|panel| identity(&panel));
            let unit = sight.unit_at((f64::from(at.X), f64::from(at.Y)));
            match (tap.GetPosition(None::<&bindings::UIElement>), known) {
                (Ok(in_window), Ok(known)) => crate::windows::xaml::pressed_drawn(
                    known as u64,
                    (f64::from(in_window.X), f64::from(in_window.Y)),
                    || press(unit),
                ),
                _ => press(unit),
            }
        }
    })?;
    Ok(vec![wheeled, dragged, pressed, followed(panel, state)?])
}

/// Hears the keyboard come to what stands in `panel`, to bring it into sight.
fn followed(
    panel: &bindings::UIElement,
    state: &Rc<RefCell<State>>,
) -> Result<windows_core::EventRevoker> {
    let held = Ui::new((Rc::clone(state), panel.clone()));
    panel.GotFocus(move |_, came| {
        let (Some((state, panel)), Some(came)) = (held.get(), came.as_ref()) else {
            return;
        };
        let sight = came
            .OriginalSource()
            .ok()
            .filter(|source| !crate::windows::xaml::opened_on(source))
            .and_then(|source| shown(state, panel, &source));
        if let Some(sight) = sight {
            moved(state, panel, sight);
        }
    })
}

/// The sight that shows whole the child of `panel` in which `source` has taken the keyboard; none
/// where a pointer gave it: a plan that moved under a press would take the press from its child.
fn shown(
    state: &Rc<RefCell<State>>,
    panel: &bindings::UIElement,
    source: &IInspectable,
) -> Option<Sight> {
    let focused: bindings::UIElement = source.cast().ok()?;
    if focused.FocusState().ok()? == bindings::FocusState::Pointer {
        return None;
    }
    let children = panel.cast::<Panel>().ok()?.Children().ok()?;
    let child = crate::windows::xaml::child_holding(&focused, panel)?;
    let mut at = None;
    let mut rects = Vec::new();
    let held = state.borrow();
    let sight = held.sight();
    for index in 0..children.Size().ok()? {
        let one = children.GetAt(index).ok()?;
        if one.cast::<windows_core::IUnknown>().ok()? == child {
            at = usize::try_from(index).ok();
        }
        let desired = one.DesiredSize().ok()?;
        let placed = held.given.placed.get(usize::try_from(index).ok()?)?;
        let desired = (f64::from(desired.width), f64::from(desired.height));
        rects.push((*placed, sight.rect(placed, desired)));
    }
    let at = at?;
    let (placed, rect) = *rects.get(at)?;
    // What is painted after it, and pinned, stands over it.
    let over = rects.get(at.saturating_add(1)..)?;
    let across: Vec<(f64, f64)> = over
        .iter()
        .filter(|(placed, _)| placed.pinned.0)
        .map(|(_, rect)| (rect.0, rect.0 + rect.2))
        .collect();
    let down: Vec<(f64, f64)> = over
        .iter()
        .filter(|(placed, _)| placed.pinned.1)
        .map(|(_, rect)| (rect.1, rect.1 + rect.3))
        .collect();
    let clear = Clear::under(held.size, &across, &down);
    Some(sight.revealing(
        rect,
        clear,
        held.given.pans.0 && !placed.pinned.0,
        held.given.pans.1 && !placed.pinned.1,
    ))
}

impl Planned {
    /// Gives the panel of `state` this drawing, and lays it where what it lays by has changed.
    fn give(&self, state: &Rc<RefCell<State>>, panel: &bindings::UIElement) {
        use bindings::ManipulationModes as Modes;

        let relaid = {
            let mut held = state.borrow_mut();
            let laid = held.given.placed != self.placed;
            // The drawing's own word stands over her hand's once the drawing says something
            // new, or says what her hand made.
            let said = held.given.sight != self.sight || held.live == Some(self.sight);
            let before = held.sight();
            if said {
                held.live = None;
            }
            held.given = self.clone();
            laid || before != held.sight()
        };
        // A finger moves the plan only the ways it may, and a plan she moves glides on as she lets
        // go, as whatever Windows scrolls does. The way it may not move is left to Windows: a
        // plan that moves across, inside a page that scrolls down, lets the page scroll under a
        // finger drawn down it, as it does under the wheel. Without this a finger drawn the way
        // the plan does not move moved nothing at all.
        let modes = [
            (self.pans.0, Modes::TranslateX.0),
            (self.pans.1, Modes::TranslateY.0),
            (self.pans.0 || self.pans.1, Modes::TranslateInertia.0),
            (!(self.pans.0 && self.pans.1), Modes::System.0),
        ];
        let modes = modes.into_iter().filter(|(may, _)| *may);
        let modes = modes.fold(Modes::None.0, |modes, (_, mode)| modes | mode);
        let _ = panel.SetManipulationMode(Modes(modes));
        if relaid {
            lay(panel);
        }
    }
}

impl Setting for Planned {
    type Held = Option<Kept>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let at = identity(native);
        let made = MADE.with_borrow_mut(|made| {
            made.iter()
                .position(|(identity, _)| *identity == at)
                .map(|found| made.swap_remove(found).1)
        });
        let state =
            made.or_else(|| PLANS.with_borrow(|plans| plans.get(&at).and_then(Weak::upgrade)))?;
        let panel: bindings::UIElement = native.cast().ok()?;
        self.give(&state, &panel);
        let heard = match hear(&panel, &state) {
            Ok(heard) => heard,
            Err(refused) => {
                crate::windows::told::refused("a plan's hearing of her hand", &refused);
                Vec::new()
            }
        };
        let fingers = hear_fingers(&panel, &state).unwrap_or_else(|refused| {
            crate::windows::told::refused("a plan's hearing of her fingers", &refused);
            Vec::new()
        });
        Some(Kept {
            state,
            at,
            _heard: heard,
            panel,
            fingers,
        })
    }

    // The panel goes on hearing her hand: only what it lays by is given anew.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(kept) = held else {
            return self.apply(native);
        };
        if let Ok(panel) = native.cast::<bindings::UIElement>() {
            self.give(&kept.state, &panel);
        }
        Some(kept)
    }
}
