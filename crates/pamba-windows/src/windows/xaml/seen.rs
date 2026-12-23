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
//! rests apart, so that a finger's tap leaves the mouse resting where it was. Once each drawing is
//! shown, the control that stands at each resting place is read; one that is not the control read there before
//! came there then, put by whatever made the drawing. A press of any pointer at the resting place,
//! on that control, less than her double-press time after it came, is one she cannot have seen; so
//! is one on a control whose press fires a click that a drawing made or moved under the press in
//! that time. Such a press is stopped at the root of the control's template, before the control
//! hears it, so that the control takes neither the keyboard nor the press: the keyboard stays
//! where it stood. Letting the control's capture go instead stops a mouse's press alone: Windows
//! tells a control nothing when a finger's or a pen's capture is let go, so the control clicks at
//! the release (`InputSiteAdapter.cpp` 777-790, `PointerInputProcessor.cpp` 1563-1625). A stopped
//! press of a control whose press fires a click, released on that control, is its click, made
//! through the control's own invoke, which hands it to the program's `unseen` where the control is
//! wired with `press`. A pointer that moved since the control came was aimed at it, and its press
//! is hers.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows_core::{HSTRING, Interface as _};

use super::bindings::{
    Button, ButtonBase, CompositionTarget, Control as XamlControl, DependencyObject,
    FocusInputDeviceKind, FocusManager, FocusState, FontIcon, FrameworkElement,
    GettingFocusEventArgs, HyperlinkButton, IInvokeProvider, MenuFlyoutItemBase, PatternInterface,
    Point, PointerDeviceType, PointerEventHandler, PointerPoint, PointerRoutedEventArgs, Rect,
    RepeatButton, ScrollView, ScrollViewer, SymbolIcon, TextBlock, ToggleButton, ToggleSwitch,
    UIElement, Visibility, VisualTreeHelper,
};
use super::{Control, control_of, peer, root};
use crate::windows::clock;
use crate::windows::press::{
    At, Came, Look, Put, Shows, Sign, Since, Stopped, came_at_read, drawn_under, rest_as_left,
    unseen,
};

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
    /// The layer brought something into view or moved the keyboard since the last drawing shown:
    /// a scroll seen at it is the layer's, not hers.
    scrolled: bool,
    /// The handler of the frame asked for after a drawing, until it comes.
    asked: Option<windows_core::EventRevoker>,
    /// Each control that takes a press, as the last drawing shown placed it.
    placed: HashMap<Control, Placed>,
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
    /// Where it last rested; none where it never has.
    at: Option<Point>,
    /// The control read there once the last drawing was shown, with when it came there and what
    /// put it; none where the pointer has moved since.
    resting: Option<(Control, Came)>,
    /// What she reads of that control, as the read that found it there left it.
    look: Option<Look>,
    /// When the pointer last came to rest somewhere new.
    rested: Option<At>,
    /// The resting place was read since the pointer came to rest there.
    read: bool,
    /// When a drawing stood that the resting place has not been read since: a pointer's going
    /// down before the frame that reads it reads it itself.
    unread: Option<At>,
}

impl Rest {
    /// The pointer comes to rest at `at`, at `now`, where it rested elsewhere: what stood where it
    /// was is no longer its.
    fn moved(&mut self, at: Option<Point>, now: At) {
        if self.at != at {
            self.at = at;
            self.resting = None;
            self.rested = Some(now);
            self.read = false;
        }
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

/// What she reads of `element` now. Where XAML refuses a reading, it reads as nothing, which a
/// reading that answers then differs from.
fn look(element: &DependencyObject) -> Look {
    let name = element
        .cast::<UIElement>()
        .ok()
        .and_then(|element| peer(&element))
        .and_then(|peer| peer.GetName().ok())
        .map(|name| name.to_string_lossy());
    let (mut words, mut signs) = (Vec::new(), Vec::new());
    super::walk_from(element.clone(), |part| {
        if let Ok(text) = part.cast::<TextBlock>() {
            words.extend(text.Text().ok().map(|text| text.to_string_lossy()));
        } else if let Ok(icon) = part.cast::<FontIcon>() {
            signs.extend(
                icon.Glyph()
                    .ok()
                    .map(|glyph| Sign::Glyph(glyph.to_string_lossy())),
            );
        } else if let Ok(icon) = part.cast::<SymbolIcon>() {
            signs.extend(icon.Symbol().ok().map(|symbol| Sign::Symbol(symbol.0)));
        }
        None::<()>
    });
    let enabled = element
        .cast::<XamlControl>()
        .and_then(|control| control.IsEnabled())
        .unwrap_or(true);
    let shows = if let Ok(toggle) = element.cast::<ToggleButton>() {
        Some(Shows::Checked(toggle.IsChecked().ok()))
    } else {
        element
            .cast::<ToggleSwitch>()
            .ok()
            .and_then(|switch| switch.IsOn().ok())
            .map(Shows::On)
    };
    Look {
        name,
        words,
        signs,
        enabled,
        shows,
    }
}

/// Where a control that takes a press stands, and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    /// Where it stands on the window.
    window: Rect,
    /// Where it stands in the content of the nearest area that scrolls it, where one does.
    scrolled: Option<Rect>,
    /// When a drawing made it, or moved it where it stands by anything but a scroll of hers.
    since: At,
}

thread_local! {
    /// Each control whose template's root the layer hears a press at before the control does.
    static HOOKED: RefCell<HashMap<Control, Hooked>> = RefCell::new(HashMap::new());
    /// The presses stopped on a control whose press fires a click, until each ends.
    static STOPPED: RefCell<Stopped<Control>> = RefCell::new(Stopped::default());
    /// The pointer whose down a control's template root stopped, until the root hears that down.
    static STOPPED_DOWN: Cell<Option<u32>> = const { Cell::new(None) };
    /// What each popup open at the last layout pass shows.
    static OPEN: RefCell<Vec<DependencyObject>> = const { RefCell::new(Vec::new()) };
    /// Each control that takes a press as the last drawing stood, which the frame after it places.
    static FOUND: RefCell<Vec<(Control, DependencyObject)>> = const { RefCell::new(Vec::new()) };
    static SEEN: RefCell<Seen> = RefCell::new(Seen {
        making: Put::Step,
        asking: 0,
        applying: false,
        holding: None,
        keyboard: None,
        named: None,
        typed: false,
        rests: Rests::default(),
        scrolled: false,
        asked: None,
        placed: HashMap::new(),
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
        seen.scrolled = false;
        seen.placed.clear();
        seen.asked.take()
    });
    HOOKED.with_borrow_mut(HashMap::clear);
    STOPPED.with_borrow_mut(Stopped::forget);
    // Dropped outside the borrow: removing the handler calls into XAML.
    drop(asked);
}

/// A drawing stands: each control that takes a press is heard at its template's root now, before
/// any input after it, and at the next frame XAML renders, what stands at the pointer's resting
/// place is read and each control placed. Where XAML refuses the frame, nothing is read, and the
/// control there is taken as one that stood: the rule errs to taking a press there. A drawing that
/// stands before the window's root is known is walked once it is, before any input reaches the
/// window, since input is heard only from there.
pub(crate) fn drawn() {
    SEEN.with_borrow_mut(|seen| {
        seen.applying = false;
        let now = clock::now();
        for kind in Kind::ALL {
            seen.rests.of_mut(kind).unread = Some(now);
        }
    });
    super::when_reached(walk_drawn);
}

/// The walk of the drawing that stands, and its reads at the frame after.
fn walk_drawn() {
    find_presses();
    let asked = CompositionTarget::Rendering(|_, _| {
        read_keyboard();
        // What a drawing changed is read once laid out: a string a control shows is made its
        // text only then.
        for kind in Kind::ALL {
            // She may have come to rest since the drawing stood and before this frame.
            let read = if left_unread(kind) {
                Read::AsLeft
            } else {
                Read::Drawn
            };
            read_rest(kind, true, read);
        }
        place_presses();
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

/// What stands at `kind`'s resting place now: a control other than the one read there before, or
/// the same one read otherwise than she read it then, came there as `read` says. Read ahead of the
/// frame, `layout` lays the drawing out first, since what a drawing applied has no place to be
/// found at until it is laid out.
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
    let found = VisualTreeHelper::FindAllElementsInHostCoordinatesPoint(at, &content, false)
        .ok()
        .and_then(|found| {
            found.into_iter().find_map(|element| {
                let control = control_of(element.cast::<XamlControl>().ok()?.cast().ok())?;
                hook(control, &element);
                Some((control, look(&element.cast().ok()?)))
            })
        });
    let now = clock::now();
    SEEN.with_borrow_mut(|seen| {
        let making = seen.making;
        let rest = seen.rests.of_mut(kind);
        let came = match read {
            Read::AsLeft => Came {
                at: rest.rested.unwrap_or(now),
                by: Put::Her,
            },
            Read::Drawn => Came {
                at: now,
                by: making,
            },
        };
        let Some((control, look)) = found else {
            rest.resting = None;
            rest.look = None;
            return;
        };
        let was = rest
            .resting
            .as_ref()
            .zip(rest.look.as_ref())
            .map(|((was, came), read)| (was, read, *came));
        let came = came_at_read(was, (&control, &look), came);
        rest.resting = Some((control, came));
        rest.look = Some(look);
    });
}

/// Walks the window's content, as a drawing stands, for every control that takes a press, and hears
/// each at its template's root. A control the drawing just made has no template until its first
/// layout, which input waiting on the window's thread can come before: its template is applied
/// now, so that a press of it is stopped as any other. The frame after places what this finds.
fn find_presses() {
    let mut found = Vec::new();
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
            found.push((control, element.clone()));
        }
        None::<()>
    });
    FOUND.with_borrow_mut(|kept| *kept = found);
    HOOKED.with_borrow_mut(|hooked| hooked.retain(|_, held| held.control.upgrade().is_some()));
}

/// Keeps where each control the last drawing's walk found stands: one that is new, or stands
/// elsewhere than the last drawing placed it, was made or moved now, unless a scroll of hers alone
/// moved it. One gone from the window since is not placed.
fn place_presses() {
    let Some(content) = root().and_then(|root| root.Content().ok()) else {
        return;
    };
    let found: Vec<(Control, DependencyObject, Rect)> = FOUND
        .with_borrow_mut(std::mem::take)
        .into_iter()
        .filter_map(|(control, element)| {
            let window = bounds(&element, &content)?;
            Some((control, element, window))
        })
        .collect();
    let now = clock::now();
    let (before, hers) = SEEN.with_borrow_mut(|seen| {
        let hers = !seen.scrolled && seen.making != Put::News;
        seen.scrolled = false;
        (std::mem::take(&mut seen.placed), hers)
    });
    // Where a control stands in what scrolls it is read only where it moved on the window.
    let placed = found
        .into_iter()
        .map(|(control, element, window)| {
            let was = before.get(&control).copied();
            let scrolled = match was {
                Some(was) if same(&was.window, &window) => was.scrolled,
                _ => in_scroll(&element),
            };
            (control, since(was, window, scrolled, hers, now))
        })
        .collect();
    SEEN.with_borrow_mut(|seen| seen.placed = placed);
}

/// Where a control now at `window`, and at `scrolled` in what scrolls it, stands since: as it was
/// where it has not moved, or where a scroll of hers alone moved it, `hers`; else `now`.
fn since(was: Option<Placed>, window: Rect, scrolled: Option<Rect>, hers: bool, now: At) -> Placed {
    let stood = was.is_some_and(|was| {
        same(&was.window, &window)
            || (hers
                && was
                    .scrolled
                    .zip(scrolled)
                    .is_some_and(|(was, now)| same(&was, &now)))
    });
    Placed {
        window,
        scrolled,
        since: match was {
            Some(was) if stood => was.since,
            _ => now,
        },
    }
}

/// Where `element` stands in the content of the nearest area that scrolls it: where it stands in
/// the area, moved by how far the area is scrolled.
fn in_scroll(element: &DependencyObject) -> Option<Rect> {
    let mut at = VisualTreeHelper::GetParent(element).ok();
    while let Some(area) = at {
        let offset = area
            .cast::<ScrollViewer>()
            .and_then(|area| Ok((area.HorizontalOffset()?, area.VerticalOffset()?)))
            .or_else(|_| {
                area.cast::<ScrollView>()
                    .and_then(|area| Ok((area.HorizontalOffset()?, area.VerticalOffset()?)))
            });
        if let Ok((across, down)) = offset {
            let shown = bounds(element, &area.cast::<UIElement>().ok()?)?;
            #[allow(
                clippy::cast_possible_truncation,
                reason = "an offset on the screen is far inside an `f32`'s range"
            )]
            return Some(Rect {
                X: shown.X + across as f32,
                Y: shown.Y + down as f32,
                ..shown
            });
        }
        at = VisualTreeHelper::GetParent(&area).ok();
    }
    None
}

/// The layer brings something into view or moves the keyboard: a scroll seen at the next drawing
/// is the layer's.
pub(crate) fn scrolling() {
    SEEN.with_borrow_mut(|seen| seen.scrolled = true);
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

/// Whether two places are one, to the pixel: a layout pass may move a control by less.
fn same(one: &Rect, other: &Rect) -> bool {
    (one.X - other.X).abs() < 1.0
        && (one.Y - other.Y).abs() < 1.0
        && (one.Width - other.Width).abs() < 1.0
        && (one.Height - other.Height).abs() < 1.0
}

/// When a drawing made `control`, or moved it where it stands, where the last drawing shown placed
/// it; none where no walk has found it.
pub(crate) fn placed(control: Control) -> Option<At> {
    SEEN.with_borrow(|seen| seen.placed.get(&control).map(|placed| placed.since))
}

/// A pointer moved: where a mouse or a pen moved, it rests there now, and what stands there is
/// read at the next drawing shown. A finger moved rests where it next touches.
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

/// What a pointer's going down comes to, where it fell on what she cannot have seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Down {
    /// She can have seen what it fell on, or it fell on a control whose press fires no click.
    Seen,
    /// It fell on a control whose press fires a click, which she cannot have seen: its click,
    /// where it comes, is judged as such.
    Unseen,
}

/// Whether `control`, which a pointer of `kind` went down on at `made`, is the control at that
/// kind's resting place and came there by no input of hers less than her double-press time before.
/// A mouse and a hovering pen rest where they last moved; a finger, and a pen that does not hover,
/// where they last touched.
fn resting_unseen(kind: Kind, control: Control, made: At) -> bool {
    SEEN.with_borrow(|seen| {
        seen.rests.of(kind).resting.is_some_and(|(rested, came)| {
            rested == control
                && unseen(
                    came,
                    made,
                    0,
                    clock::double_press(),
                    Since::Pointer { rested: true },
                )
        })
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
/// It rests from now where this contact is: a mouse and a hovering pen moved here before it, and a
/// finger, and a pen that does not hover, rest where they touch.
pub(super) fn pressed(args: &PointerRoutedEventArgs, made: At) -> (Down, Option<At>) {
    let point = args.GetCurrentPoint(None::<&UIElement>).ok();
    let Some(kind) = point.as_ref().and_then(Kind::of) else {
        return (Down::Seen, None);
    };
    read_unread(kind);
    let at = point.and_then(|point| point.Position().ok());
    let source = super::source(args);
    let unseen_here =
        control_of(source.clone()).is_some_and(|control| resting_unseen(kind, control, made));
    let rested = SEEN.with_borrow_mut(|seen| {
        let rest = seen.rests.of_mut(kind);
        let rested = rest.rested;
        if at.is_some() {
            rest.moved(at, made);
        }
        rested
    });
    let down =
        if unseen_here && control_element(source).is_some_and(|element| fires_click(&element)) {
            Down::Unseen
        } else {
            Down::Seen
        };
    (down, rested)
}

/// Hears, at the root of `element`'s template, each press of `control` before `control` does, and
/// each release, once for each root it holds: a control given another template is heard at its
/// new root from the drawing that shows it. Nothing is held of the root, so that it goes when the
/// control lets it go.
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
    let clicks = fires_click(element);
    let pressed = PointerEventHandler::new(
        move |_, args: windows_core::Ref<'_, PointerRoutedEventArgs>| {
            if let Some(args) = args.as_ref() {
                stop(args, control, clicks);
            }
            Ok(())
        },
    );
    let released = PointerEventHandler::new(
        move |root: windows_core::Ref<'_, windows_core::IInspectable>,
              args: windows_core::Ref<'_, PointerRoutedEventArgs>| {
            if clicks && let Some(args) = args.as_ref() {
                release(root.as_ref(), args, control);
            }
            Ok(())
        },
    );
    let added = [
        (
            UIElement::PointerPressedEvent(),
            super::agile::boxed(pressed),
        ),
        (
            UIElement::PointerReleasedEvent(),
            super::agile::boxed(released),
        ),
    ]
    .into_iter()
    .all(|(event, handler)| {
        event
            .and_then(|event| template.AddHandler(&event, &handler?, true))
            .is_ok()
    });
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
/// that can be judged now, at the pointer's resting place or placed by a drawing less than her
/// double-press time ago, and that holds another template's root than the one it was heard at, is
/// heard at the new root. A new template is laid out before any press can fall on it, so a press is
/// heard at the root its control holds when it is made.
pub(super) fn laid_out() {
    let now = clock::now();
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
        let placed = seen
            .placed
            .iter()
            .filter(|(_, placed)| recent(placed.since))
            .map(|(control, _)| *control);
        let candidates: Vec<Control> = resting.chain(placed).collect();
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
/// press is heard at its template's root and placed at the opening. A press on one within her
/// double-press time, her pointer resting where it was as the popup opened, is one she cannot have
/// seen (`drawn_under`), wherever the popup stands: a flyout's popup is a window of its own, where
/// no point of the window's is read.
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
        for kind in Kind::ALL {
            seen.rests.of_mut(kind).unread = Some(now);
        }
    });
    for shown in opened {
        place_popup(shown, now);
    }
}

/// Hears each control `shown` holds that takes a press, as a popup has just opened it, and places
/// it there at `now`.
fn place_popup(shown: DependencyObject, now: At) {
    let Ok(within) = shown.cast::<UIElement>() else {
        return;
    };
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
                let window = bounds(element, &within).unwrap_or_default();
                SEEN.with_borrow_mut(|seen| {
                    seen.placed.insert(
                        control,
                        Placed {
                            window,
                            scrolled: None,
                            since: now,
                        },
                    );
                });
            }
        }
        None::<()>
    });
}

/// Every press reaches its control.
const NO_PRESS_IS_STOPPED: bool = true;

/// A pointer went down inside `control`'s template, before `control` hears it. Where she cannot
/// have seen `control`, the press is marked handled, so that `control` takes neither the keyboard
/// nor the press (`microsoft-ui-xaml` 7cc6dcc, `ButtonBase_Partial.cpp` 677-681,
/// `MenuFlyoutItem_Partial.cpp` 77-80); a control whose press fires a click keeps it, to be its
/// click at its release on it. Of a control whose press fires a click, a press a drawing made or
/// moved under within her double-press time is stopped too.
fn stop(args: &PointerRoutedEventArgs, control: Control, clicks: bool) {
    // No press is taken for having come soon after a drawing: every press of hers is hers, and
    // what it means is the program's to say. What follows is no longer reached, and goes with
    // the rest of the judgement of presses.
    if NO_PRESS_IS_STOPPED {
        return;
    }
    let point = args.GetCurrentPoint(None::<&UIElement>).ok();
    let Some(kind) = point.as_ref().and_then(Kind::of) else {
        return;
    };
    let made = point
        .as_ref()
        .and_then(|point| point.Timestamp().ok())
        .map_or_else(clock::now, At);
    read_unread(kind);
    // Heard before the root hears this down, so the rest is as it stood before it.
    let rested = SEEN.with_borrow(|seen| seen.rests.of(kind).rested);
    let unseen = resting_unseen(kind, control, made)
        || (clicks
            && placed(control)
                .is_some_and(|drawn| drawn_under(drawn, made, clock::double_press(), rested)));
    if !unseen {
        return;
    }
    // Where XAML refuses, the control takes the press, as it would have.
    let _ = args.SetHandled(true);
    if let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId()) {
        STOPPED_DOWN.set(Some(pointer));
        if clicks {
            STOPPED.with_borrow_mut(|stopped| stopped.stopped(pointer, control));
        }
    }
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

/// A pointer was released inside `control`'s template, at `root`: where it ends a press stopped on
/// `control`, `control` is clicked through its own invoke, which takes no keyboard
/// (`ButtonAutomationPeer_Partial.cpp` 93-108), and the reactor queues the click, which pairs with
/// the press as one that went down here; where `control` stands in an open popup, nothing is.
fn release(
    root: Option<&windows_core::IInspectable>,
    args: &PointerRoutedEventArgs,
    control: Control,
) {
    let Ok(pointer) = args.Pointer().and_then(|pointer| pointer.PointerId()) else {
        return;
    };
    if !STOPPED.with_borrow_mut(|stopped| stopped.released(pointer, &control)) {
        return;
    }
    // In an open popup, a menu she opened and has not read, the press comes to nothing: the menu
    // stays open, and her press after a move is taken.
    if in_popup(root.and_then(|root| root.cast().ok())) {
        return;
    }
    let invoker = root
        .and_then(|root| root.cast::<DependencyObject>().ok())
        .and_then(|root| VisualTreeHelper::GetParent(&root).ok())
        .and_then(|owner| owner.cast::<UIElement>().ok())
        .and_then(|owner| peer(&owner))
        .and_then(|peer| peer.GetPattern(PatternInterface::Invoke).ok())
        .and_then(|pattern| pattern.cast::<IInvokeProvider>().ok());
    if let Some(invoker) = invoker {
        // Where XAML refuses, the press comes to nothing, as a press released off its control does.
        let _ = invoker.Invoke();
    }
}

/// A pointer ended off the control a press of it was stopped on, or was cancelled: that press is
/// no click.
pub(super) fn ended(pointer: u32) {
    STOPPED.with_borrow_mut(|stopped| stopped.ended(pointer));
}

/// Whether `control` is of a kind whose press fires a click: a button, a hyperlink, a repeating
/// button or a menu's item of any kind, a submenu's among them. Every other kind, a kind added
/// later among them, changes itself at its release.
fn fires_click(control: &UIElement) -> bool {
    control.cast::<Button>().is_ok()
        || control.cast::<HyperlinkButton>().is_ok()
        || control.cast::<RepeatButton>().is_ok()
        || control.cast::<MenuFlyoutItemBase>().is_ok()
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

/// Whether a key's press on `control` follows her typing into it: the step of an input of hers
/// brought the keyboard to it, and a key of hers typed into it since.
pub(crate) fn typed_into(control: Control) -> bool {
    SEEN.with_borrow(|seen| {
        seen.typed
            && seen.holding == Some(control)
            && seen.keyboard.is_some_and(|came| came.by == Put::Step)
    })
}

/// A key going down, `code`, made at `made`, with a field holding the keyboard or not: whether it
/// is taken from what holds the keyboard as a press on what she cannot have seen.
pub(super) fn key(code: i32, in_field: bool, made: crate::windows::press::At) -> bool {
    if !super::typing::presses(code, in_field) {
        return false;
    }
    SEEN.with_borrow(|seen| {
        seen.keyboard.is_some_and(|came| {
            unseen(
                came,
                made,
                clock::KEY_GRAIN,
                clock::double_press(),
                Since::Keys { typed: seen.typed },
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::typing::{ENTER, given};
    use windows_core::HSTRING;

    use super::{
        Behind, Came, Control, FocusInputDeviceKind, FocusState, Left, Placed, Put, Rect, SEEN,
        asking, behind, drawing, key, making, moved_unheard, put, renamed, shown, since,
        typed_into,
    };
    use crate::windows::ahead::{Arrival, Struck, Window};
    use crate::windows::clock;
    use crate::windows::press::At;

    const CAME: At = At(1_000_000);

    /// The keyboard came to a field at `CAME` by the layer's ask in a step, and what she typed
    /// ahead, "1234", is set there, reading back as `read_back` says.
    fn typed_ahead_given(read_back: bool) {
        SEEN.with_borrow_mut(|seen| {
            seen.keyboard = Some(Came {
                at: CAME,
                by: Put::Step,
            });
            seen.typed = false;
        });
        let mut window = Window::opened(CAME, []);
        "1234"
            .chars()
            .for_each(|typed| window.struck(CAME, Struck::Typed(typed)));
        let Arrival::Give(giving) = window.arrived(true) else {
            panic!("a window holding only typing is given");
        };
        given(giving, read_back);
    }

    #[test]
    fn an_enter_after_her_typing_given_in_a_field_presses_what_she_has_seen() {
        typed_ahead_given(true);
        assert!(!key(ENTER, true, At(CAME.0 + 1)));
    }

    #[test]
    fn typing_that_did_not_stand_in_the_field_leaves_the_door_shut_to_an_enter() {
        typed_ahead_given(false);
        assert!(key(ENTER, true, At(CAME.0 + 1)));
    }

    /// The keyboard came to `HELD` at `CAME`, put there as `by` says, with a key of hers typed into
    /// it since or not.
    fn came_to_held(by: Put, typed: bool) {
        SEEN.with_borrow_mut(|seen| {
            seen.keyboard = Some(Came { at: CAME, by });
            seen.holding = Some(HELD);
            seen.typed = typed;
        });
    }

    #[test]
    fn a_key_follows_her_typing_only_in_the_field_her_own_step_brought_the_keyboard_to() {
        came_to_held(Put::Step, true);
        assert!(typed_into(HELD));
        assert!(
            !typed_into(Control(8)),
            "another control than the one typed into"
        );
        came_to_held(Put::Step, false);
        assert!(!typed_into(HELD), "nothing typed");
        came_to_held(Put::News, true);
        assert!(!typed_into(HELD), "news brought the keyboard");
        came_to_held(Put::Her, true);
        assert!(!typed_into(HELD), "her own move brought the keyboard");
    }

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

    /// Her own move brought the keyboard at `CAME` to `HELD`, named `name`; then a drawing that
    /// `maker` made is shown at `CAME` plus `after`, the keyboard still at `HELD`, named `then`.
    /// Says whether an Enter half her double-press time after that drawing is taken from `HELD`.
    fn shown_then_entered(maker: Put, name: &str, then: &str, after: u64) -> bool {
        SEEN.with_borrow_mut(|seen| {
            seen.keyboard = Some(Came {
                at: CAME,
                by: Put::Her,
            });
            seen.holding = Some(HELD);
            seen.named = Some(HSTRING::from(name));
            seen.typed = false;
        });
        making(maker);
        let drawn = At(CAME.0 + after);
        SEEN.with_borrow_mut(|seen| shown(seen, Some(HELD), Some(HSTRING::from(then)), drawn));
        key(ENTER, false, At(drawn.0 + clock::double_press() / 2))
    }

    #[test]
    fn a_press_her_step_gives_the_control_she_pressed_is_another_she_has_not_seen() {
        assert!(shown_then_entered(
            Put::Step,
            "Gone on press",
            "Unable on press",
            1
        ));
    }

    #[test]
    fn news_that_lays_another_press_under_her_keyboard_is_unseen_however_she_came() {
        assert!(shown_then_entered(
            Put::News,
            "Remove, Consultation",
            "Remove, Massage",
            1
        ));
    }

    #[test]
    fn a_drawing_that_leaves_her_press_as_it_was_takes_nothing_from_her_enter() {
        assert!(!shown_then_entered(Put::Step, "Pay", "Pay", 1));
        assert!(!shown_then_entered(Put::News, "Pay", "Pay", 1));
    }

    #[test]
    fn the_press_under_her_keyboard_is_known_by_its_new_name_once_shown() {
        let double = clock::double_press();
        assert!(shown_then_entered(
            Put::News,
            "Gone on press",
            "Unable on press",
            1
        ));
        // Past her double-press time the press is hers to have seen; a later drawing that leaves
        // it as shown holds nothing.
        let later = At(CAME.0 + 2 * double);
        SEEN.with_borrow_mut(|seen| {
            shown(
                seen,
                Some(HELD),
                Some(HSTRING::from("Unable on press")),
                later,
            );
        });
        assert!(!key(ENTER, false, At(later.0 + double / 2)));
    }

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

    fn at(x: f32, y: f32) -> Rect {
        Rect {
            X: x,
            Y: y,
            Width: 80.0,
            Height: 32.0,
        }
    }

    #[test]
    fn a_control_her_own_scroll_alone_moved_stands_since_it_came() {
        let was = Placed {
            window: at(10.0, 200.0),
            scrolled: Some(at(10.0, 600.0)),
            since: At(5),
        };
        let scrolled = Some(at(10.0, 600.0));
        assert_eq!(
            since(Some(was), at(10.0, 120.0), scrolled, true, At(90)).since,
            At(5),
            "her scroll was taken as a drawing that moved the control under her"
        );
        assert_eq!(
            since(Some(was), at(10.0, 120.0), scrolled, false, At(90)).since,
            At(90),
            "the layer's scroll, or news in the same frame, left the control as it stood"
        );
        assert_eq!(
            since(
                Some(was),
                at(10.0, 120.0),
                Some(at(10.0, 520.0)),
                true,
                At(90)
            )
            .since,
            At(90),
            "a control the drawing moved inside what scrolls it was kept as it stood"
        );
        assert_eq!(
            since(None, at(10.0, 120.0), scrolled, true, At(90)).since,
            At(90)
        );
        assert_eq!(
            since(Some(was), at(10.0, 200.0), None, false, At(90)).since,
            At(5),
            "a control that did not move was taken as moved"
        );
    }
}
