//! What the layer writes on a deck once its drawing stands: each part shown or put out of sight by
//! Windows' own `Visibility`, which the reactor does not carry, and the keyboard taken into the
//! part brought forward. Each part's border is found again by its tag at each write, and the
//! keyboard's last place in a part is held weakly, so that no native object outlives what holds it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _, Weak};

use super::bindings::{
    AutomationProperties, DependencyObject, FocusManager, FocusState, UIElement, Visibility,
    VisualTreeHelper,
};
use super::{lay_out, root, seen, tagged, when_reached};
use crate::windows::begins::Begins;

thread_local! {
    /// By a deck's tag, the program's count of her acts its last drawing stood with.
    static BROUGHT: RefCell<HashMap<Rc<str>, u64>> = RefCell::new(HashMap::new());
    /// The tag of each deck whose carry waits for the drawing being applied.
    static CARRY_WAITS: RefCell<HashSet<Rc<str>>> = RefCell::new(HashSet::new());
    /// The tag of each part of each deck the drawings give.
    static PARTS: RefCell<HashSet<Rc<str>>> = RefCell::new(HashSet::new());
    /// By a part's tag, the element that last held the keyboard inside it.
    static LAST: RefCell<HashMap<Rc<str>, Weak<UIElement>>> = RefCell::new(HashMap::new());
    /// Each deck's drawing whose parts are not all in the window's tree yet, with how many layouts
    /// it has waited for them.
    static UNREACHED: RefCell<Vec<(Shown, u8)>> = const { RefCell::new(Vec::new()) };
    /// By a deck's tag, its newest drawing shown.
    static NEWEST: RefCell<HashMap<Rc<str>, Shown>> = RefCell::new(HashMap::new());
}

/// The part of a deck that held `element` the last time the keyboard stood on it, the innermost
/// where decks stand inside one another, while the part still stands in the window.
pub(crate) fn part_of(element: &UIElement) -> Option<(Rc<str>, UIElement)> {
    let held: Vec<(Rc<str>, UIElement)> = LAST
        .with_borrow(|last| {
            last.iter()
                .filter(|(_, weak)| weak.upgrade().is_some_and(|held| held == *element))
                .map(|(tag, _)| Rc::clone(tag))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .filter_map(|tag| tagged(&tag).map(|part| (tag, part)))
        .collect();
    held.iter()
        .find(|(_, inner)| {
            held.iter().all(|(_, outer)| {
                inner
                    .cast::<DependencyObject>()
                    .ok()
                    .zip(outer.cast::<DependencyObject>().ok())
                    .is_some_and(|(inner, outer)| within(&inner, &outer))
            })
        })
        .cloned()
}

/// The tag of the deck part `element` is, where it is one.
pub(crate) fn part_tag_of(element: &DependencyObject) -> Option<Rc<str>> {
    let id = AutomationProperties::GetAutomationId(element).ok()?;
    PARTS.with_borrow(|parts| parts.get(&*id.to_string_lossy()).cloned())
}

/// Where the keyboard begins in the part tagged `part`, as the newest drawing of its deck says.
pub(crate) fn beginning_of(part: &str) -> Option<Begins> {
    NEWEST.with_borrow(|newest| {
        newest.values().find_map(|shown| {
            shown
                .parts
                .iter()
                .find(|(key, _)| *part_tag(&shown.deck, key) == *part)
                .and_then(|(_, begin)| begin.clone())
        })
    })
}

/// The part in front of the deck that holds the part tagged `part`, or of the window's one deck
/// where `part` is none, with its tag, while it stands in the window.
pub(crate) fn front(part: Option<&str>) -> Option<(Rc<str>, UIElement)> {
    let tag = NEWEST.with_borrow(|newest| {
        let shown = match part {
            Some(part) => newest
                .values()
                .find(|shown| part.starts_with(&format!("{}/", shown.deck)))?,
            None if newest.len() == 1 => newest.values().next()?,
            None => return None,
        };
        Some(part_tag(&shown.deck, shown.front.as_deref()?))
    })?;
    tagged(&tag).map(|front| (tag, front))
}

/// How many layouts a deck's drawing waits for parts not yet in the window's tree: a part inside a
/// control whose template is applied after the window first takes the keyboard, a navigation view's
/// content among them, comes in at the layout after. Past it, the parts found are shown and put
/// away as they stand.
const LAYOUTS: u8 = 8;

/// The keyboard has landed on `element`: it is the last place the keyboard held in each part it
/// stands in, however it came there and wherever it goes next.
pub(crate) fn landed(element: &IInspectable) {
    if PARTS.with_borrow(HashSet::is_empty) {
        return;
    }
    let Some(weak) = element
        .cast::<UIElement>()
        .ok()
        .and_then(|element| element.downgrade().ok())
    else {
        return;
    };
    let mut at = element.cast::<DependencyObject>().ok();
    while let Some(element) = at {
        let part = AutomationProperties::GetAutomationId(&element)
            .ok()
            .and_then(|id| PARTS.with_borrow(|parts| parts.get(&*id.to_string_lossy()).cloned()));
        if let Some(part) = part {
            LAST.with_borrow_mut(|last| last.insert(part, weak.clone()));
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
}

/// What a drawing of a deck gives the layer: its tag, the key in front, none where no part has
/// it, and each part's key with where the keyboard begins in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub(crate) deck: Rc<str>,
    pub(crate) front: Option<Rc<str>>,
    pub(crate) parts: Vec<(Rc<str>, Option<Begins>)>,
    pub(crate) brought: Option<u64>,
}

/// The tag of the part `key` of the deck tagged `deck`.
pub(crate) fn part_tag(deck: &str, key: &str) -> Rc<str> {
    Rc::from(format!("{deck}/{key}"))
}

/// Whether the keyboard is taken into the part in front: where it stood in a part that leaves, or
/// where the program's count of her acts moved. News, and her typing in a field outside the deck,
/// leave the keyboard where she has it.
fn carries(stood_in_leaving: bool, moved: bool) -> bool {
    stood_in_leaving || moved
}

/// Whether the program's count of her acts moved between the drawing before and this one. A deck's
/// first drawing, and a program that keeps no count, move nothing.
fn moved(before: Option<u64>, now: Option<u64>) -> bool {
    matches!((before, now), (Some(before), Some(now)) if before != now)
}

/// The drawing of the deck tagged `deck` is made with the program's count `brought`: where it moved,
/// the deck's carry waits for this drawing to stand, and Windows' move off what the drawing takes
/// out is held back until the keyboard lands.
pub(crate) fn coming(deck: &Rc<str>, brought: Option<u64>) {
    let before = BROUGHT.with_borrow(|counts| counts.get(deck).copied());
    if moved(before, brought) {
        CARRY_WAITS.with_borrow_mut(|waits| waits.insert(Rc::clone(deck)));
    }
}

/// Whether a deck's carry waits for the drawing being applied.
pub(crate) fn carry_waits() -> bool {
    CARRY_WAITS.with_borrow(|waits| !waits.is_empty())
}

/// Whether `element` is `part` or stands inside it in a window's tree.
pub(super) fn within(element: &DependencyObject, part: &DependencyObject) -> bool {
    let mut at = Some(element.clone());
    while let Some(element) = at {
        if element == *part {
            return true;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
    false
}

/// Shows the front of the deck `shown` and puts its other parts out of sight. The front is shown
/// and laid out first, the keyboard then taken into it where it [`carries`], and only once the
/// keyboard has landed are the others put out of sight, so that Windows never moves the keyboard
/// on by itself and a screen reader hears one move.
pub(crate) fn show(shown: &Shown) {
    reached(shown, 0);
}

/// Shows `shown` where its parts are in the window's tree, or once they come in, after `waited`
/// layouts of waiting for them.
fn reached(shown: &Shown, waited: u8) {
    let Some(window) = root() else {
        let shown = shown.clone();
        when_reached(move || reached(&shown, waited));
        return;
    };
    let given = |shown: &Shown| {
        shown
            .parts
            .iter()
            .all(|(key, _)| tagged(&part_tag(&shown.deck, key)).is_some())
    };
    let found = given(shown) || (lay_out() && given(shown));
    if UNREACHED.with_borrow_mut(|unreached| waits(unreached, shown, found, waited)) {
        return;
    }
    let focused = FocusManager::GetFocusedElementWithRoot(&window)
        .ok()
        .and_then(|focused| focused.cast::<DependencyObject>().ok());
    let mut front = None;
    let mut leaving = Vec::new();
    let mut stood_in_leaving = false;
    for (key, begin) in &shown.parts {
        let tag = part_tag(&shown.deck, key);
        let Some(part) = tagged(&tag) else { continue };
        if shown.front.as_deref() == Some(&**key) {
            front = Some((tag, part, begin.clone()));
            continue;
        }
        let visible = part
            .Visibility()
            .is_ok_and(|visibility| visibility == Visibility::Visible);
        if let (true, Some(focused), Ok(border)) =
            (visible, &focused, part.cast::<DependencyObject>())
            && within(focused, &border)
        {
            stood_in_leaving = true;
        }
        leaving.push(part);
    }
    forget_dropped(shown);
    NEWEST.with_borrow_mut(|newest| newest.insert(Rc::clone(&shown.deck), shown.clone()));
    let before = BROUGHT.with_borrow(|counts| counts.get(&shown.deck).copied());
    let moved = moved(before, shown.brought);
    if let Some(count) = shown.brought {
        BROUGHT.with_borrow_mut(|counts| counts.insert(Rc::clone(&shown.deck), count));
    }
    // Windows' move off what the drawing took out was held back for this carry: it is let go
    // once the keyboard has landed, or where it does not land, goes on as without the carry.
    let waited = CARRY_WAITS.with_borrow_mut(|waits| waits.remove(&shown.deck));
    let collapse = {
        let leaving = leaving.clone();
        move |landed: bool| {
            put_away(&leaving);
            if waited {
                super::ask_ended(landed);
            }
        }
    };
    let Some((tag, part, begin)) = front else {
        collapse(false);
        return;
    };
    let _ = part.SetVisibility(Visibility::Visible);
    // A part just shown is not laid out, and refuses the keyboard until it is.
    let _ = part.UpdateLayout();
    if !carries(stood_in_leaving, moved) {
        collapse(false);
        return;
    }
    let carrying = move || carry(&tag, &part, begin.as_ref(), collapse);
    if !super::ask_waits() {
        carrying();
        return;
    }
    // A step's ask that waits for this drawing takes the keyboard instead, and the parts that
    // leave stay in sight until it has, so that Windows never moves it off them by itself. Where
    // the ask comes to nothing, the deck carries as it would have, unless her own move has taken
    // the keyboard out of the parts that leave since.
    super::after_ask(move |arrived| {
        if arrived || !holds_any(&leaving) {
            put_away(&leaving);
        } else {
            carrying();
        }
    });
}

/// Whether the drawing `shown`, its parts `found` or not, waits for another layout among
/// `unreached`, having waited for `waited`. It ends the wait of any drawing of its deck before it:
/// shown later, that one would put out of sight what this one brought to the front.
fn waits(unreached: &mut Vec<(Shown, u8)>, shown: &Shown, found: bool, waited: u8) -> bool {
    unreached.retain(|(waiting, _)| waiting.deck != shown.deck);
    let waits = !found && waited < LAYOUTS;
    if waits {
        unreached.push((shown.clone(), waited + 1));
    }
    waits
}

/// The window's content has been laid out: each deck's drawing that waited for its parts to come
/// into the tree is shown again.
pub(crate) fn laid_out() {
    if UNREACHED.with_borrow(Vec::is_empty) {
        return;
    }
    // Not borrowed while a drawing is shown: it may wait again.
    for (shown, waited) in UNREACHED.with_borrow_mut(std::mem::take) {
        reached(&shown, waited);
    }
}

/// Puts `parts` out of sight. Where XAML refuses, a part stays in sight, and nothing else is lost.
fn put_away(parts: &[UIElement]) {
    for part in parts {
        let _ = part.SetVisibility(Visibility::Collapsed);
    }
}

/// Whether the keyboard stands in one of `parts`.
fn holds_any(parts: &[UIElement]) -> bool {
    let Some(focused) = root()
        .and_then(|window| FocusManager::GetFocusedElementWithRoot(&window).ok())
        .and_then(|focused| focused.cast::<DependencyObject>().ok())
    else {
        return false;
    };
    parts.iter().any(|part| {
        part.cast::<DependencyObject>()
            .is_ok_and(|border| within(&focused, &border))
    })
}

/// Takes the keyboard into the part `part` tagged `tag`: to the last place it held there, else
/// where the part begins, else to its first stop; `collapse` follows once it has landed.
fn carry(
    tag: &Rc<str>,
    part: &UIElement,
    begin: Option<&Begins>,
    collapse: impl FnOnce(bool) + 'static,
) {
    let asking = seen::asking();
    let remembered = LAST
        .with_borrow(|last| last.get(tag).and_then(Weak::upgrade))
        .filter(|element| {
            element
                .cast::<DependencyObject>()
                .ok()
                .zip(part.cast::<DependencyObject>().ok())
                .is_some_and(|(element, border)| within(&element, &border))
        });
    if let Some(element) = remembered {
        let _ = element.Focus(FocusState::Programmatic);
        drop(asking);
        collapse(true);
        return;
    }
    let first = {
        let part = part.clone();
        move || {
            let _ = FocusManager::FindFirstFocusableElement(&part)
                .ok()
                .and_then(|first| first.cast::<UIElement>().ok())
                .map(|first| first.Focus(FocusState::Programmatic));
        }
    };
    super::begin_at(begin, Some(part), asking, first, move || collapse(true));
}

/// Knows each part the drawing of the deck `shown` gives, and forgets each part, with the
/// keyboard's place in it, that the drawing no longer gives.
fn forget_dropped(shown: &Shown) {
    let prefix = format!("{}/", shown.deck);
    let given = |tag: &str| {
        !tag.starts_with(&prefix)
            || shown
                .parts
                .iter()
                .any(|(key, _)| tag.get(prefix.len()..) == Some(&**key))
    };
    PARTS.with_borrow_mut(|parts| {
        parts.retain(|tag| given(tag));
        parts.extend(
            shown
                .parts
                .iter()
                .map(|(key, _)| part_tag(&shown.deck, key)),
        );
    });
    LAST.with_borrow_mut(|last| last.retain(|tag, _| given(tag)));
}

/// The deck tagged `deck` has been taken out of the window: its parts and their places, its count
/// and its carry are forgotten. Where the thread is ending and has dropped them already, there is
/// nothing to forget.
pub(crate) fn taken_out(deck: &str) {
    let _ = BROUGHT.try_with(|counts| counts.borrow_mut().remove(deck));
    let _ = CARRY_WAITS.try_with(|waits| waits.borrow_mut().remove(deck));
    let _ = UNREACHED.try_with(|unreached| {
        unreached
            .borrow_mut()
            .retain(|(waiting, _)| &*waiting.deck != deck);
    });
    let _ = NEWEST.try_with(|newest| newest.borrow_mut().remove(deck));
    let prefix = format!("{deck}/");
    let _ = PARTS.try_with(|parts| parts.borrow_mut().retain(|tag| !tag.starts_with(&prefix)));
    let _ = LAST.try_with(|last| {
        last.borrow_mut().retain(|tag, _| !tag.starts_with(&prefix));
    });
}

/// The window has gone: no part is known, nor its place remembered.
pub(crate) fn gone() {
    BROUGHT.with_borrow_mut(HashMap::clear);
    CARRY_WAITS.with_borrow_mut(HashSet::clear);
    UNREACHED.with_borrow_mut(Vec::clear);
    NEWEST.with_borrow_mut(HashMap::clear);
    PARTS.with_borrow_mut(HashSet::clear);
    LAST.with_borrow_mut(HashMap::clear);
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{LAYOUTS, Shown, carries, moved, waits};

    /// A drawing of the deck `deck` with `front` in front.
    fn drawing(deck: &str, front: &str) -> Shown {
        Shown {
            deck: Rc::from(deck),
            front: Some(Rc::from(front)),
            parts: vec![(Rc::from("day"), None), (Rc::from("record"), None)],
            brought: None,
        }
    }

    #[test]
    fn a_drawing_that_is_shown_ends_the_wait_of_the_one_before_it_and_of_no_other_deck() {
        let mut unreached = Vec::new();
        assert!(waits(&mut unreached, &drawing("work", "day"), false, 0));
        assert!(waits(&mut unreached, &drawing("other", "day"), false, 0));
        assert!(!waits(&mut unreached, &drawing("work", "record"), true, 0));
        assert_eq!(unreached, [(drawing("other", "day"), 1)]);
    }

    #[test]
    fn a_drawing_waits_a_bounded_count_of_layouts_and_a_newer_one_waits_in_its_place() {
        let mut unreached = Vec::new();
        assert!(waits(&mut unreached, &drawing("work", "day"), false, 0));
        assert!(waits(&mut unreached, &drawing("work", "record"), false, 0));
        assert_eq!(unreached, [(drawing("work", "record"), 1)]);
        assert!(!waits(
            &mut unreached,
            &drawing("work", "record"),
            false,
            LAYOUTS
        ));
        assert_eq!(unreached, []);
    }

    #[test]
    fn the_keyboard_is_taken_into_the_front_where_it_stood_in_a_part_that_leaves() {
        assert!(carries(true, false));
        assert!(carries(true, true));
    }

    #[test]
    fn the_keyboard_is_taken_into_the_front_where_the_programs_count_of_her_acts_moved() {
        assert!(carries(false, true));
    }

    #[test]
    fn news_or_her_typing_elsewhere_that_brings_a_part_forward_leaves_the_keyboard_where_it_is() {
        assert!(!carries(false, false));
    }

    #[test]
    fn a_count_moves_where_it_differs_from_the_drawing_before() {
        assert!(moved(Some(3), Some(4)));
        assert!(moved(Some(4), Some(3)), "a count set back is a move too");
    }

    #[test]
    fn a_count_unchanged_a_decks_first_drawing_and_no_count_move_nothing() {
        assert!(!moved(Some(3), Some(3)));
        assert!(
            !moved(None, Some(1)),
            "a deck's first drawing carried the keyboard"
        );
        assert!(!moved(Some(1), None));
        assert!(!moved(None, None));
    }
}
