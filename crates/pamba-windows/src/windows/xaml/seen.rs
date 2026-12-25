//! What came under the person's hand, and when, so that no key of hers presses a control she
//! cannot have seen, by the rule of [`press::unseen`](crate::windows::press::unseen).
//!
//! The keyboard's coming is heard as Windows moves it, with its state and the kind of input behind
//! it: a key of hers that moved it, or her pointer, is her own move. A move from code is put there
//! by whatever made the drawing it stands in, a step of an input of hers or a turn of news, which
//! the window's host says before each, only where the layer stands behind it: the layer's own ask,
//! until Windows answers it. Every other move from code is hers: a screen reader, or any program
//! working through UI Automation, moves the keyboard on her behalf. A drawing that disables or
//! collapses what holds the keyboard has XAML move it on while the drawing is applied, with the
//! state of her input before, and one that takes it out has XAML move it with no getting at all,
//! found once the drawing is shown: either move is put by whatever made the drawing. A drawing can
//! also leave the keyboard where it was and make what holds it another thing: the reactor lays out
//! a list of views by place, so a control that held one press is given the next one's. Once each
//! drawing is shown, the name a screen reader says of what holds the keyboard is read, and one
//! other than it said before came there then, put by whatever made the drawing. Enter, and
//! Space where no field holds the keyboard, are taken from a control that came under the keyboard
//! by what made a drawing less than her double-press time before, at their going down and their
//! release, unless she has typed into it since and her own input made the drawing.
//!
//! Every pointer rests somewhere: a mouse and a hovering pen where the root last heard one move, a
//! finger and a pen that does not hover where they last touched. Each kind, mouse, pen and finger,
//! rests apart, so that a finger's tap leaves the mouse resting where it was. A pointer that has
//! not gone [`NEAR`](crate::logic::arrived::NEAR) from where it rested has not moved on purpose.
//! Once each drawing is shown, the control that stands at each resting place is read; one that is
//! not the control read there before came there then, put by whatever made the drawing, and has
//! come to stand once whatever travels with it has ended its travel. A control is the same thing
//! whatever a drawing writes in it. A press of that pointer, still at rest there, on that control,
//! before it has stood for [`guard`](crate::logic::arrived::guard) of her double-press time, is
//! one she cannot have aimed at it ([`too_soon`]): it is stopped at the root of the control's
//! template, before the control hears it, so that the control takes neither the keyboard nor the
//! press, and nothing comes of its release. A ring is drawn where it fell, and the program's log
//! is told. A pointer that moved on to the control was aimed at it, and its press is hers; so is
//! a press on what her own wheel brought under the pointer.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows_core::{HSTRING, Interface as _};

use super::bindings::{
    ButtonBase, CompositionTarget, Control as XamlControl, DependencyObject, FocusInputDeviceKind,
    FocusManager, FocusState, FrameworkElement, GettingFocusEventArgs, MenuFlyoutItemBase, Point,
    PointerDeviceType, PointerEventHandler, PointerPoint, PointerRoutedEventArgs, Rect, UIElement,
    Visibility, VisualTreeHelper,
};
use super::{Control, control_of, peer, root};
use crate::logic::arrived::{Under, near, opened_under, too_soon};
use crate::windows::clock;
use crate::windows::press::{At, Came, Put, came_at_read, rest_as_left};

#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is its own fact of the window's, which no one state joins"
)]
struct Seen {
    /// What made the newest drawing.
    making: Put,
    /// The layer's asks of the keyboard that Windows has not answered yet.
    asking: u32,
    /// A drawing is being applied: from its making until it stands.
    applying: bool,
    /// The control the last getting of the keyboard named.
    holding: Option<Control>,
    /// When the keyboard came to the control that holds it, and what put it there.
    keyboard: Option<Came>,
    /// The name a screen reader says of that control, as the keyboard's coming or the last drawing
    /// shown left it; none where it could not be read.
    named: Option<HSTRING>,
    /// A key of hers typed into that control since.
    typed: bool,
    /// Where each kind of pointer rests.
    rests: Rests,
    /// When she last turned a wheel over the window: what comes under her pointer just after
    /// came there by her own doing.
    wheeled: Option<At>,
    /// The handler of the frame asked for after a drawing, until it comes.
    asked: Option<windows_core::EventRevoker>,
    /// Each control that takes a press in a popup Windows opened, with when it opened.
    opened: HashMap<Control, At>,
}

/// A kind of pointer: each rests where it alone left it.
#[derive(Clone, Copy)]
enum Kind {
    Mouse,
    Pen,
    Touch,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Mouse, Self::Pen, Self::Touch];

    /// The kind of pointer at `point`; none where Windows does not say.
    fn of(point: &PointerPoint) -> Option<Self> {
        let kind = point.PointerDeviceType().ok()?;
        if kind == PointerDeviceType::Mouse {
            Some(Self::Mouse)
        } else if kind == PointerDeviceType::Pen {
            Some(Self::Pen)
        } else if kind == PointerDeviceType::Touch {
            Some(Self::Touch)
        } else {
            None
        }
    }
}

/// Where one kind of pointer rests, and what stands there.
#[derive(Default)]
struct Rest {
    /// Where it was last heard; none where it never was.
    at: Option<Point>,
    /// Where it stood as it came to rest, or as what stands under it came: no further than
    /// [`NEAR`](crate::logic::arrived::NEAR) from there, it has not moved on purpose.
    anchor: Option<Point>,
    /// The control read under it once the last drawing was shown, with when it had come to
    /// stand there and what put it; none where the pointer has moved on purpose since.
    resting: Option<(Control, Came)>,
    /// When the pointer last came to rest somewhere new.
    rested: Option<At>,
    /// The resting place was read since the pointer came to rest there.
    read: bool,
    /// When a drawing stood that the resting place has not been read since: a pointer's going
    /// down before the frame that reads it reads it itself.
    unread: Option<At>,
}

fn place(point: Point) -> (f64, f64) {
    (f64::from(point.X), f64::from(point.Y))
}

impl Rest {
    /// The pointer is heard at `at`, at `now`. Where that is further than a resting hand strays
    /// from where it rested, it has moved on purpose and rests there now: what stood under it
    /// where it was is no longer its.
    fn moved(&mut self, at: Option<Point>, now: At) {
        let at_rest = self
            .anchor
            .zip(at)
            .is_some_and(|(rested, at)| near(place(rested), place(at)));
        self.at = at;
        if !at_rest {
            self.anchor = at;
            self.resting = None;
            self.rested = Some(now);
            self.read = false;
        }
    }

    /// What her own doing brings under the pointer where it stands, as a wheel does, is hers:
    /// it is read as her move left it.
    fn brought(&mut self, now: At) {
        self.resting = None;
        self.rested = Some(now);
        self.read = false;
    }
}

/// Where each kind of pointer rests.
#[derive(Default)]
struct Rests {
    mouse: Rest,
    pen: Rest,
    touch: Rest,
}

impl Rests {
    fn of(&self, kind: Kind) -> &Rest {
        match kind {
            Kind::Mouse => &self.mouse,
            Kind::Pen => &self.pen,
            Kind::Touch => &self.touch,
        }
    }

    fn of_mut(&mut self, kind: Kind) -> &mut Rest {
        match kind {
            Kind::Mouse => &mut self.mouse,
            Kind::Pen => &mut self.pen,
            Kind::Touch => &mut self.touch,
        }
    }
}

/// A control heard at its template's root, and the root it was heard at, held weakly: neither is
/// kept past the control's going.
struct Hooked {
    control: windows_core::Weak<UIElement>,
    root: windows_core::Weak<UIElement>,
}

thread_local! {
    /// Each control whose template's root the layer hears a press at before the control does.
    static HOOKED: RefCell<HashMap<Control, Hooked>> = RefCell::new(HashMap::new());
    /// The pointer whose down a control's template root stopped, until the root hears that down.
    static STOPPED_DOWN: Cell<Option<u32>> = const { Cell::new(None) };
    /// What each popup open at the last layout pass shows.
    static OPEN: RefCell<Vec<DependencyObject>> = const { RefCell::new(Vec::new()) };
    static SEEN: RefCell<Seen> = RefCell::new(Seen {
        making: Put::Step,
        asking: 0,
        applying: false,
        holding: None,
        keyboard: None,
        named: None,
        typed: false,
        rests: Rests::default(),
        wheeled: None,
        asked: None,
        opened: HashMap::new(),
    });
}

/// An ask of the layer's that the keyboard come to a control, outstanding until answered: the
/// reactor carries the ask out on a later turn of the window's queue, and answers it, or gives it
/// up, once Windows has made the move. Dropped unanswered, it is answered then.
pub(crate) struct Asking {
    open: Cell<bool>,
}

impl Asking {
    /// Windows has answered the ask, or it was given up.
    pub(crate) fn answered(&self) {
        if self.open.replace(false) {
            // The answer can be dropped as the thread ends, after its state has gone.
            let _ = SEEN.try_with(|seen| {
                let mut seen = seen.borrow_mut();
                seen.asking = seen.asking.saturating_sub(1);
            });
        }
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.answered();
    }
}

/// The layer is about to ask that the keyboard come to a control: until the ask is answered, a
/// move from code is the drawing's maker's.
pub(crate) fn asking() -> Asking {
    SEEN.with_borrow_mut(|seen| seen.asking = seen.asking.saturating_add(1));
    Asking {
        open: Cell::new(true),
    }
}

/// Whether an ask of the layer's own for the keyboard is being carried out.
pub(crate) fn carrying_out() -> bool {
    SEEN.with_borrow(|seen| seen.asking > 0)
}

/// Whether the keyboard, come to `element`, came there by a move the layer did not ask for, into
/// what an open popup shows: a dialog, flyout, menu, tip or list opened over the window.
pub(crate) fn came_into_popup_unasked(element: &windows_core::IInspectable) -> bool {
    SEEN.with_borrow(|seen| seen.asking == 0) && in_popup(element.cast::<DependencyObject>().ok())
}

/// What put the keyboard where it stands, where a move of it has been heard.
pub(crate) fn keyboard_put() -> Option<Put> {
    SEEN.with_borrow(|seen| seen.keyboard.map(|came| came.by))
}

/// Whether a drawing is being applied: begun, and not yet standing.
pub(crate) fn applying() -> bool {
    SEEN.with_borrow(|seen| seen.applying)
}

/// A drawing is being made: until it stands, a move away from what it disabled or collapsed is
/// the drawing's maker's. The layout XAML holds is still the one she sees, so what stands at a
/// resting place not read since she came to rest is read now, before the drawing can change it.
pub(crate) fn drawing() {
    SEEN.with_borrow_mut(|seen| seen.applying = true);
    for kind in Kind::ALL {
        if left_unread(kind) {
            read_rest(kind, false, Read::AsLeft);
        }
    }
}

/// Whether `kind`'s resting place is to be read as her move left it ([`rest_as_left`]).
fn left_unread(kind: Kind) -> bool {
    SEEN.with_borrow(|seen| {
        let rest = seen.rests.of(kind);
        rest_as_left(rest.rested, rest.read, rest.unread)
    })
}

/// The window's host is about to step what `put` names: the drawings that follow are its.
pub(crate) fn making(put: Put) {
    SEEN.with_borrow_mut(|seen| seen.making = put);
}

/// The window has gone.
pub(crate) fn gone() {
    let asked = SEEN.with_borrow_mut(|seen| {
        seen.making = Put::Step;
        seen.asking = 0;
        seen.applying = false;
        seen.holding = None;
        seen.keyboard = None;
        seen.named = None;
        seen.typed = false;
        seen.rests = Rests::default();
        seen.wheeled = None;
        seen.opened.clear();
        seen.asked.take()
    });
    HOOKED.with_borrow_mut(HashMap::clear);
    // Dropped outside the borrow: removing the handler calls into XAML.
    drop(asked);
}

/// A drawing stands: each control that takes a press is heard at its template's root now, before
/// any input after it, and at the next frame XAML renders, what stands at each pointer's resting
/// place is read. Where XAML refuses the frame, nothing is read, and the control there is taken as
/// one that stood: the rule errs to taking a press there. A drawing that stands before the
/// window's root is known is walked once it is, before any input reaches the window, since input
/// is heard only from there.
pub(crate) fn drawn() {
    SEEN.with_borrow_mut(|seen| {
        seen.applying = false;
        let now = clock::now();
        for kind in Kind::ALL {
            seen.rests.of_mut(kind).unread = Some(now);
        }
    });
    crate::windows::drawn::moved::drawn();
    super::when_reached(walk_drawn);
}

/// The walk of the drawing that stands, and its reads at the frame after.
fn walk_drawn() {
    find_presses();
    let asked = CompositionTarget::Rendering(|_, _| {
        read_keyboard();
        // What a drawing changed is read once laid out: a string a control shows is made its
        // text only then, and what layout moves sets out on its way from where it stood,
        // before the frame that would show it there is drawn.
        if let Some(content) = root().and_then(|root| root.Content().ok()) {
            let _ = content.UpdateLayout();
        }
        crate::windows::drawn::moved::laid(clock::now().0);
        for kind in Kind::ALL {
            // She may have come to rest since the drawing stood and before this frame.
            let read = if left_unread(kind) {
                Read::AsLeft
            } else {
                Read::Drawn
            };
            read_rest(kind, true, read);
        }
        let asked = SEEN.with_borrow_mut(|seen| seen.asked.take());
        drop(asked);
    })
    .ok();
    let replaced = SEEN.with_borrow_mut(|seen| std::mem::replace(&mut seen.asked, asked));
    drop(replaced);
}

/// How what a read of the resting place finds came there, where it is not the control read there
/// before.
#[derive(Clone, Copy)]
enum Read {
    /// By her move, when she came to rest: nothing has been drawn there since.
    AsLeft,
    /// By the drawing that stood last, now.
    Drawn,
}

/// How long after her wheel what comes under her pointer still came by it, in microseconds:
/// Windows goes on scrolling for about that long after each turn.
const WHEEL_BRINGS: u64 = 400_000;

/// How much longer, from `now`, `element` is on its way to where it will stand, in microseconds:
/// the longest way that it, or anything it stands in, is on.
fn on_its_way(element: &UIElement, now: At) -> u64 {
    let mut longest = 0;
    let mut at = element.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        let known = element
            .cast::<windows_core::IUnknown>()
            .map_or(0, |unknown| unknown.as_raw() as usize);
        longest = longest.max(crate::windows::drawn::moved::on_its_way(known, now.0));
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    longest
}

/// What stands at `kind`'s resting place now: a control other than the one read there before came
/// there as `read` says, and has come to stand once whatever travels with it has ended its travel.
/// Read ahead of the frame, `layout` lays the drawing out first, since what a drawing applied has
/// no place to be found at until it is laid out.
fn read_rest(kind: Kind, layout: bool, read: Read) {
    let Some(at) = SEEN.with_borrow_mut(|seen| {
        let rest = seen.rests.of_mut(kind);
        rest.unread = None;
        rest.read = true;
        rest.at
    }) else {
        return;
    };
    let content = root().and_then(|root| root.Content().ok());
    let Some(content) = content else {
        return;
    };
    if layout {
        // Where XAML refuses, the read finds what the last layout placed.
        let _ = content.UpdateLayout();
    }
    let now = clock::now();
    // After the layout: what layout has just moved sets out on its way now.
    crate::windows::drawn::moved::laid(now.0);
    let found = VisualTreeHelper::FindAllElementsInHostCoordinatesPoint(at, &content, false)
        .ok()
        .and_then(|found| {
            found.into_iter().find_map(|element| {
                let control = control_of(element.cast::<XamlControl>().ok()?.cast().ok())?;
                hook(control, &element);
                Some((control, on_its_way(&element, now)))
            })
        });
    SEEN.with_borrow_mut(|seen| {
        let making = seen.making;
        let wheeled = seen
            .wheeled
            .is_some_and(|wheeled| now.0 <= wheeled.0.saturating_add(WHEEL_BRINGS));
        let rest = seen.rests.of_mut(kind);
        let Some((control, travels)) = found else {
            rest.resting = None;
            return;
        };
        let came = match read {
            Read::AsLeft => Came {
                at: rest.rested.unwrap_or(now),
                by: Put::Her,
            },
            Read::Drawn if wheeled => Came {
                at: now,
                by: Put::Her,
            },
            Read::Drawn => Came {
                at: At(now.0.saturating_add(travels)),
                by: making,
            },
        };
        let was = rest.resting.as_ref().map(|(was, came)| (was, *came));
        let stands = came_at_read(was, &control, came);
        if stands == came && matches!(read, Read::Drawn) {
            // It came now: the pointer has not moved on purpose while it stays near here.
            rest.anchor = rest.at;
        }
        rest.resting = Some((control, stands));
    });
}

/// Walks the window's content, as a drawing stands, for every control that takes a press, and hears
/// each at its template's root. A control the drawing just made has no template until its first
/// layout, which input waiting on the window's thread can come before: its template is applied
/// now, so that a press of it is stopped as any other.
fn find_presses() {
    super::walk(|element| {
        if element.cast::<ButtonBase>().is_ok()
            && let Some(control) = control_of(element.cast().ok())
        {
            if VisualTreeHelper::GetChildrenCount(element).unwrap_or(0) == 0
                && let Ok(templated) = element.cast::<XamlControl>()
            {
                // Where XAML refuses, the control is heard once its first layout applies it.
                let _ = templated.ApplyTemplate();
            }
            if let Ok(hooked) = element.cast::<UIElement>() {
                hook(control, &hooked);
            }
        }
        None::<()>
    });
    HOOKED.with_borrow_mut(|hooked| hooked.retain(|_, held| held.control.upgrade().is_some()));
}

/// Where `element` stands on the window's content.
fn bounds(element: &DependencyObject, content: &UIElement) -> Option<Rect> {
    let sized = element.cast::<FrameworkElement>().ok()?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a size on the screen is far inside an `f32`'s range"
    )]
    let own = Rect {
        X: 0.0,
        Y: 0.0,
        Width: sized.ActualWidth().ok()? as f32,
        Height: sized.ActualHeight().ok()? as f32,
    };
    element
        .cast::<UIElement>()
        .ok()?
        .TransformToVisual(content)
        .and_then(|transform| transform.TransformBounds(own))
        .ok()
}

/// The room the control that `source` stands in takes in the window now: its left, top, width
/// and height.
pub(super) fn room_of(source: Option<windows_core::IInspectable>) -> Option<(f64, f64, f64, f64)> {
    let control = control_element(source)?;
    let content = root().and_then(|root| root.Content().ok())?;
    let stands = bounds(&control.cast().ok()?, &content)?;
    Some((
        f64::from(stands.X),
        f64::from(stands.Y),
        f64::from(stands.Width),
        f64::from(stands.Height),
    ))
}

/// A pointer moved: a mouse or a pen is where it moved to, and rests there once it has gone
/// further than a resting hand strays; what stands there is read at the next drawing shown. A
/// finger moved rests where it next touches.
pub(super) fn moved(args: &PointerRoutedEventArgs) {
    let Ok(point) = args.GetCurrentPoint(None::<&UIElement>) else {
        return;
    };
    let Some(kind @ (Kind::Mouse | Kind::Pen)) = Kind::of(&point) else {
        return;
    };
    let at = point.Position().ok();
    SEEN.with_borrow_mut(|seen| seen.rests.of_mut(kind).moved(at, clock::now()));
}

/// She turned a wheel over the window: what it brings under her pointers is hers.
pub(super) fn wheeled() {
    let now = clock::now();
    SEEN.with_borrow_mut(|seen| {
        seen.wheeled = Some(now);
        for kind in Kind::ALL {
            seen.rests.of_mut(kind).brought(now);
        }
    });
}

/// What a pointer's going down comes to, where it fell on what she cannot have seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Down {
    /// She can have aimed at what it fell on.
    Seen,
    /// It fell on what had just come under her resting pointer: its click, where one comes for
    /// all that, is not taken.
    Unseen,
}

/// Whether `control`, which a pointer of `kind` went down on at `made`, at `at`, is the control
/// that came under that kind's resting place by no move of hers and has not yet stood there her
/// time, the pointer not having moved on purpose since: [`too_soon`]. With it, for how long the
/// control had stood, in microseconds; nought where it was still on its way.
fn resting_too_soon(kind: Kind, control: Control, made: At, at: Option<Point>) -> Option<u64> {
    SEEN.with_borrow(|seen| {
        let rest = seen.rests.of(kind);
        let (thing, came) = rest.resting?;
        let rested = rest.anchor.or(rest.at)?;
        let under = Under {
            thing,
            stood: came.at.0,
            hers: came.by == Put::Her,
            rested: place(rested),
        };
        let at = at.map_or(under.rested, place);
        too_soon(&under, &control, made.0, at, clock::double_press())
            .then(|| made.0.saturating_sub(came.at.0))
    })
}

/// A pointer of `kind` is going down: its resting place not read since she came to rest, with
/// nothing drawn since, is read as her move left it; one a drawing stood on that no frame has read
/// since is read as that drawing's, since what it put there came too late for her to have seen it.
fn read_unread(kind: Kind) {
    let unread = SEEN.with_borrow(|seen| seen.rests.of(kind).unread.is_some());
    if left_unread(kind) {
        read_rest(kind, unread, Read::AsLeft);
    } else if unread {
        read_rest(kind, true, Read::Drawn);
    }
}

/// A pointer of any kind went down at `made`, as the root hears it: what it fell on, and when its
/// pointer last came to rest somewhere new before this down, which its click is judged against.
/// It rests from now where this contact is, where that is further than a resting hand strays from
/// where it rested: a mouse and a hovering pen moved here before it, and a finger, and a pen that
/// does not hover, rest where they touch.
pub(super) fn pressed(args: &PointerRoutedEventArgs, made: At) -> (Down, Option<At>) {
    let point = args.GetCurrentPoint(None::<&UIElement>).ok();
    let Some(kind) = point.as_ref().and_then(Kind::of) else {
        return (Down::Seen, None);
    };
    read_unread(kind);
    let at = point.and_then(|point| point.Position().ok());
    let unseen_here = control_of(super::source(args))
        .is_some_and(|control| resting_too_soon(kind, control, made, at).is_some());
    let rested = SEEN.with_borrow_mut(|seen| {
        let rest = seen.rests.of_mut(kind);
        let rested = rest.rested;
        if at.is_some() {
            rest.moved(at, made);
        }
        rested
    });
    let down = if unseen_here {
        Down::Unseen
    } else {
        Down::Seen
    };
    (down, rested)
}

/// Hears, at the root of `element`'s template, each press of `control` before `control` does, once
/// for each root it holds: a control given another template is heard at its new root from the
/// drawing that shows it. Nothing is held of the root, so that it goes when the control lets it
/// go.
fn hook(control: Control, element: &UIElement) {
    let Some(template) = VisualTreeHelper::GetChild(element, 0)
        .ok()
        .and_then(|root| root.cast::<UIElement>().ok())
    else {
        return;
    };
    let heard = HOOKED.with_borrow(|hooked| {
        hooked
            .get(&control)
            .and_then(|hooked| hooked.root.upgrade())
            .is_some_and(|root| root.as_raw() == template.as_raw())
    });
    if heard {
        return;
    }
    let pressed = PointerEventHandler::new(
        move |_, args: windows_core::Ref<'_, PointerRoutedEventArgs>| {
            if let Some(args) = args.as_ref() {
                stop(args, control);
            }
            Ok(())
        },
    );
    let added = UIElement::PointerPressedEvent()
        .and_then(|event| template.AddHandler(&event, &super::agile::boxed(pressed)?, true))
        .is_ok();
    let (Ok(root), Ok(owner)) = (template.downgrade(), element.downgrade()) else {
        return;
    };
    if added {
        HOOKED.with_borrow_mut(|hooked| {
            hooked.insert(
                control,
                Hooked {
                    control: owner,
                    root,
                },
            );
        });
    }
}

/// A layout pass ended: a popup opened since the last is drawn (`popups_drawn`), and a control
/// that can be judged now, at the pointer's resting place or in a popup opened less than her
/// double-press time ago, and that holds another template's root than the one it was heard at, is
/// heard at the new root. A new template is laid out before any press can fall on it, so a press is
/// heard at the root its control holds when it is made.
pub(super) fn laid_out() {
    let now = clock::now();
    crate::windows::drawn::moved::laid_out();
    popups_drawn(now);
    let double = clock::double_press();
    let recent = |at: At| now.0 <= at.0.saturating_add(double);
    let judged: Vec<(Control, UIElement)> = SEEN.with_borrow(|seen| {
        let resting = Kind::ALL.into_iter().filter_map(|kind| {
            seen.rests
                .of(kind)
                .resting
                .filter(|(_, came)| recent(came.at))
                .map(|(control, _)| control)
        });
        let opened = seen
            .opened
            .iter()
            .filter(|(_, opened)| recent(**opened))
            .map(|(control, _)| *control);
        let candidates: Vec<Control> = resting.chain(opened).collect();
        HOOKED.with_borrow(|hooked| {
            candidates
                .into_iter()
                .filter_map(|control| {
                    let element = hooked.get(&control)?.control.upgrade()?;
                    Some((control, element))
                })
                .collect()
        })
    });
    for (control, element) in judged {
        hook(control, &element);
    }
}

/// A popup Windows opened, a menu or a submenu, is drawn as a drawing of the layer's is: each
/// pointer's resting place stands unread from its opening, and each control it shows that takes a
/// press is heard at its template's root and kept with when it opened. A press on one before it
/// has stood her time, her pointer resting where it was as the popup opened, is one she cannot
/// have aimed ([`opened_under`]), wherever the popup stands: a flyout's popup is a window of its
/// own, where no point of the window's is read.
///
/// A popup that shows nothing that takes a press is no such drawing: a tip that comes up beside
/// the button her pointer rests on puts nothing under her hand, and the button is the one she
/// brought her pointer to. Its opening leaves every resting place as it was. (Until this was so,
/// a click made with a tip standing was not taken wherever nothing had been drawn since her
/// pointer came to rest: the button was read at her press as come there that instant. Most
/// people bring the pointer to a button, read, and press.)
fn popups_drawn(now: At) {
    let Some(root) = root() else {
        return;
    };
    let shown: Vec<DependencyObject> = super::open_popups(&root)
        .into_iter()
        .map(|(shown, _)| shown)
        .collect();
    let opened: Vec<DependencyObject> = OPEN.with_borrow_mut(|open| {
        let opened = shown
            .iter()
            .filter(|shown| !open.contains(shown))
            .cloned()
            .collect();
        *open = shown;
        opened
    });
    if opened.is_empty() {
        return;
    }
    SEEN.with_borrow_mut(|seen| {
        // What stood in a popup that has closed is forgotten.
        let double = clock::double_press();
        seen.opened
            .retain(|_, opened| now.0 <= opened.0.saturating_add(double));
    });
    let mut takes = false;
    for shown in opened {
        takes |= place_popup(shown, now);
    }
    if takes {
        SEEN.with_borrow_mut(|seen| {
            for kind in Kind::ALL {
                seen.rests.of_mut(kind).unread = Some(now);
            }
        });
    }
}

/// Hears each control `shown` holds that takes a press, as a popup has just opened it, and places
/// it there at `now`. Says whether it holds any.
fn place_popup(shown: DependencyObject, now: At) -> bool {
    let mut any = false;
    let _ = super::walk_from(shown, |element| {
        let takes =
            element.cast::<ButtonBase>().is_ok() || element.cast::<MenuFlyoutItemBase>().is_ok();
        if takes && let Some(control) = control_of(element.cast().ok()) {
            if VisualTreeHelper::GetChildrenCount(element).unwrap_or(0) == 0
                && let Ok(templated) = element.cast::<XamlControl>()
            {
                // Where XAML refuses, the control is heard once its first layout applies it.
                let _ = templated.ApplyTemplate();
            }
            if let Ok(hooked) = element.cast::<UIElement>() {
                hook(control, &hooked);
                SEEN.with_borrow_mut(|seen| {
                    seen.opened.insert(control, now);
                });
                any = true;
            }
        }
        None::<()>
    });
    any
}

/// A pointer went down inside `control`'s template, before `control` hears it. Where it comes too
/// soon to be hers ([`too_soon`], [`opened_under`]), the press is marked handled, so that
/// `control` takes neither the keyboard nor the press (`microsoft-ui-xaml` 7cc6dcc,
/// `ButtonBase_Partial.cpp` 677-681, `MenuFlyoutItem_Partial.cpp` 77-80), and nothing comes of its
/// release. She is shown that it was not taken, by a ring where it fell, and the program's log is
/// told.
fn stop(args: &PointerRoutedEventArgs, control: Control) {
    let point = args.GetCurrentPoint(None::<&UIElement>).ok();
    let Some(kind) = point.as_ref().and_then(Kind::of) else {
        return;
    };
    let made = point
        .as_ref()
        .and_then(|point| point.Timestamp().ok())
        .map_or_else(clock::now, At);
    let at = point.as_ref().and_then(|point| point.Position().ok());
    read_unread(kind);
    // Heard before the root hears this down, so the rest is as it stood before it.
    let (rested, opened) = SEEN.with_borrow(|seen| {
        (
            seen.rests.of(kind).rested,
            seen.opened.get(&control).copied(),
        )
    });
    let stood = resting_too_soon(kind, control, made, at).or_else(|| {
        let opened = opened?;
        let rested = rested.map(|rested| rested.0);
        opened_under(opened.0, made.0, clock::double_press(), rested)
            .then(|| made.0.saturating_sub(opened.0))
    });
    let Some(stood) = stood else {
        return;
    };
    // Where XAML refuses, the control takes the press, as it would have.
    if args.SetHandled(true).is_err() {
        return;
    }
    if let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId()) {
        STOPPED_DOWN.set(Some(pointer));
    }
    let named = super::source(args)
        .and_then(|source| name_of(Some(source)))
        .map(|name| name.to_string_lossy());
    not_taken(at.map(place), named, stood);
}

/// A pointer's press at `at` in the window, on what a screen reader calls `named`, was not taken,
/// since what it fell on had stood under the pointer for `stood` microseconds only: she is shown
/// so where it fell, and the program's log is told.
pub(crate) fn not_taken(at: Option<(f64, f64)>, named: Option<String>, stood: u64) {
    if let Some(at) = at
        && let Some(content) = root().and_then(|root| root.Content().ok())
        && let Err(refused) = crate::windows::composed::refused::ring(&content, at)
    {
        crate::windows::told::refused("the mark of a press not taken", &refused);
    }
    crate::windows::told::now(crate::windows::Told::TooSoon(
        crate::windows::told::TooSoon {
            on: named,
            stood: std::time::Duration::from_micros(stood),
        },
    ));
}

/// Whether `element` stands in what an open popup shows.
fn in_popup(element: Option<DependencyObject>) -> bool {
    let Some(root) = root() else {
        return false;
    };
    let popups = super::open_popups(&root);
    let mut at = element;
    while let Some(element) = at {
        if popups.iter().any(|(shown, _)| *shown == element) {
            return true;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    false
}

/// Whether a control's template root stopped the down of `pointer` the root is hearing now; asked
/// once for each down the root hears.
pub(super) fn stopped_down(pointer: u32) -> bool {
    STOPPED_DOWN.take() == Some(pointer)
}

/// The control `element` stands in, itself included, as an element.
fn control_element(element: Option<windows_core::IInspectable>) -> Option<UIElement> {
    let mut at = element?.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        if element.cast::<XamlControl>().is_ok() {
            return element.cast::<UIElement>().ok();
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    None
}

/// The keyboard is getting a control.
pub(super) fn getting(getting: &GettingFocusEventArgs) {
    let Ok(state) = getting.FocusState() else {
        return;
    };
    let device = getting.InputDevice().unwrap_or(FocusInputDeviceKind::None);
    let left = leaving(getting.OldFocusedElement().ok());
    let element = getting
        .NewFocusedElement()
        .ok()
        .and_then(|element| element.cast().ok());
    let (to, named) = (control_of(element.clone()), name_of(element));
    let at = clock::now();
    SEEN.with_borrow_mut(|seen| {
        let Some(by) = put(state, device, behind(seen, left)) else {
            return;
        };
        seen.keyboard = Some(Came { at, by });
        seen.holding = to;
        seen.named = named;
        seen.typed = false;
    });
}

/// What became of the element the keyboard leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Left {
    /// It can hold the keyboard still.
    Standing,
    /// It is disabled, or stands in a collapsed element: XAML moves the keyboard on from it, with
    /// the state of the input before.
    Unable,
}

/// What the layer stands behind a move of the keyboard with, and what made the drawing it stands
/// in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behind {
    Nothing,
    /// The layer's own ask, not yet answered.
    Ask(Put),
    /// A drawing being applied that left the keyboard where it can no longer stand.
    Drawing(Put),
}

fn behind(seen: &Seen, left: Left) -> Behind {
    if seen.applying && left == Left::Unable {
        Behind::Drawing(seen.making)
    } else if seen.asking > 0 {
        Behind::Ask(seen.making)
    } else {
        Behind::Nothing
    }
}

/// What put the keyboard where a move of `state`, from `device`, brought it: none where the move
/// leaves the keyboard nowhere.
fn put(state: FocusState, device: FocusInputDeviceKind, behind: Behind) -> Option<Put> {
    if state == FocusState::Unfocused {
        return None;
    }
    let her_hand = state == FocusState::Pointer
        || (state == FocusState::Keyboard && device == FocusInputDeviceKind::Keyboard);
    Some(match behind {
        Behind::Drawing(maker) => maker,
        _ if her_hand => Put::Her,
        Behind::Ask(maker) => maker,
        Behind::Nothing => Put::Her,
    })
}

/// Whether `element`, which the keyboard leaves, can still hold it.
fn leaving(element: Option<DependencyObject>) -> Left {
    let Some(element) = element else {
        return Left::Standing;
    };
    // A control is disabled by a disabled control above it as well.
    if element
        .cast::<XamlControl>()
        .and_then(|control| control.IsEnabled())
        .is_ok_and(|enabled| !enabled)
    {
        return Left::Unable;
    }
    let mut at = Some(element);
    while let Some(element) = at {
        if element
            .cast::<UIElement>()
            .and_then(|element| element.Visibility())
            .is_ok_and(|shown| shown == Visibility::Collapsed)
        {
            return Left::Unable;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    Left::Standing
}

/// What holds the keyboard as a drawing is shown. XAML moves the keyboard from a control a drawing
/// took out without telling of a getting, so a control other than the one the last getting named
/// came there now, put by whatever made the drawing; and so did the same control named otherwise.
fn read_keyboard() {
    let element = root().and_then(|root| FocusManager::GetFocusedElementWithRoot(&root).ok());
    let (now, named) = (control_of(element.clone()), name_of(element));
    let at = clock::now();
    SEEN.with_borrow_mut(|seen| shown(seen, now, named, at));
}

/// The keyboard stands at `now`, named `named`, as a drawing is shown at `at`.
fn shown(seen: &mut Seen, now: Option<Control>, named: Option<HSTRING>, at: At) {
    let moved = moved_unheard(seen.holding, now);
    if moved || renamed(seen.holding, now, seen.named.as_ref(), named.as_ref()) {
        seen.keyboard = Some(Came {
            at,
            by: seen.making,
        });
        seen.holding = now;
        seen.typed = false;
    }
    if moved || (now.is_some() && now == seen.holding) {
        seen.named = named;
    }
}

/// Whether the keyboard stands at a control other than the one its last getting named.
fn moved_unheard(holding: Option<Control>, now: Option<Control>) -> bool {
    holding.is_some() && now.is_some() && holding != now
}

/// Whether the control the last getting named still holds the keyboard under another name. A name
/// that could not be read either time changes nothing: the rule errs to taking a press there.
fn renamed(
    holding: Option<Control>,
    now: Option<Control>,
    was: Option<&HSTRING>,
    named: Option<&HSTRING>,
) -> bool {
    holding.is_some() && holding == now && was.zip(named).is_some_and(|(was, named)| was != named)
}

/// The name a screen reader says of the control `element` stands in.
fn name_of(element: Option<windows_core::IInspectable>) -> Option<HSTRING> {
    peer(&control_element(element)?)?.GetName().ok()
}

/// A field holding the keyboard took a character of hers.
pub(super) fn typed() {
    SEEN.with_borrow_mut(|seen| seen.typed = true);
}

#[cfg(test)]
mod tests {
    use windows_core::HSTRING;

    use super::{
        Behind, Control, FocusInputDeviceKind, FocusState, Left, Put, SEEN, asking, behind,
        drawing, making, moved_unheard, put, renamed,
    };

    fn now(left: Left) -> Behind {
        SEEN.with_borrow(|seen| behind(seen, left))
    }

    #[test]
    fn a_move_by_her_pointer_or_a_key_of_hers_is_hers_unless_a_drawing_left_it_nowhere() {
        for behind in [
            Behind::Nothing,
            Behind::Ask(Put::Step),
            Behind::Ask(Put::News),
        ] {
            let pointer = put(FocusState::Pointer, FocusInputDeviceKind::Mouse, behind);
            assert_eq!(pointer, Some(Put::Her));
            let key = put(FocusState::Keyboard, FocusInputDeviceKind::Keyboard, behind);
            assert_eq!(key, Some(Put::Her));
        }
    }

    #[test]
    fn a_move_from_what_a_drawing_disabled_is_the_drawings_whatever_its_state() {
        for maker in [Put::Step, Put::News] {
            let key = put(
                FocusState::Keyboard,
                FocusInputDeviceKind::Keyboard,
                Behind::Drawing(maker),
            );
            assert_eq!(key, Some(maker));
            let code = put(
                FocusState::Programmatic,
                FocusInputDeviceKind::None,
                Behind::Drawing(maker),
            );
            assert_eq!(code, Some(maker));
        }
    }

    #[test]
    fn a_move_from_code_the_layer_asked_for_is_the_drawings_maker() {
        for maker in [Put::Step, Put::News] {
            let asked = put(
                FocusState::Programmatic,
                FocusInputDeviceKind::None,
                Behind::Ask(maker),
            );
            assert_eq!(asked, Some(maker));
            let keyless = put(
                FocusState::Keyboard,
                FocusInputDeviceKind::None,
                Behind::Ask(maker),
            );
            assert_eq!(keyless, Some(maker));
        }
    }

    #[test]
    fn a_move_from_code_the_layer_does_not_stand_behind_is_hers() {
        let reader = put(
            FocusState::Programmatic,
            FocusInputDeviceKind::None,
            Behind::Nothing,
        );
        assert_eq!(reader, Some(Put::Her));
        let keyless = put(
            FocusState::Keyboard,
            FocusInputDeviceKind::None,
            Behind::Nothing,
        );
        assert_eq!(keyless, Some(Put::Her));
    }

    #[test]
    fn a_move_that_leaves_the_keyboard_nowhere_puts_nothing() {
        let gone = put(
            FocusState::Unfocused,
            FocusInputDeviceKind::None,
            Behind::Drawing(Put::Step),
        );
        assert_eq!(gone, None);
    }

    #[test]
    fn the_layer_stands_behind_moves_while_an_ask_of_its_own_waits_for_its_answer() {
        making(Put::News);
        assert_eq!(now(Left::Standing), Behind::Nothing);
        let first = asking();
        let second = asking();
        assert_eq!(now(Left::Standing), Behind::Ask(Put::News));
        first.answered();
        drop(first);
        assert_eq!(now(Left::Standing), Behind::Ask(Put::News));
        second.answered();
        assert_eq!(now(Left::Standing), Behind::Nothing);
    }

    #[test]
    fn an_ask_dropped_unanswered_stands_behind_nothing_more() {
        let dropped = asking();
        assert_eq!(now(Left::Standing), Behind::Ask(Put::Step));
        drop(dropped);
        assert_eq!(now(Left::Standing), Behind::Nothing);
    }

    #[test]
    fn a_drawing_stands_behind_a_move_only_from_what_it_left_unable() {
        making(Put::Step);
        assert_eq!(now(Left::Unable), Behind::Nothing);
        drawing();
        assert_eq!(now(Left::Standing), Behind::Nothing);
        assert_eq!(now(Left::Unable), Behind::Drawing(Put::Step));
        let _asked = asking();
        assert_eq!(now(Left::Unable), Behind::Drawing(Put::Step));
    }

    const HELD: Control = Control(7);

    #[test]
    fn a_name_that_could_not_be_read_moves_nothing() {
        let (name, other) = (HSTRING::from("Pay"), HSTRING::from("Cancel"));
        assert!(renamed(Some(HELD), Some(HELD), Some(&name), Some(&other)));
        assert!(!renamed(Some(HELD), Some(HELD), None, Some(&other)));
        assert!(!renamed(Some(HELD), Some(HELD), Some(&name), None));
        assert!(!renamed(
            Some(HELD),
            Some(Control(8)),
            Some(&name),
            Some(&other)
        ));
        assert!(!renamed(None, None, Some(&name), Some(&other)));
    }

    #[test]
    fn the_keyboard_found_elsewhere_than_its_last_getting_moved_unheard() {
        let (one, other) = (Some(Control(1)), Some(Control(2)));
        assert!(moved_unheard(one, other));
        assert!(!moved_unheard(one, one));
        assert!(!moved_unheard(None, other));
        assert!(!moved_unheard(one, None));
    }
}
