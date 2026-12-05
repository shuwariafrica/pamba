//! What the layer writes on a deck once its drawing stands: each part shown or put out of sight by
//! Windows' own `Visibility`, which the reactor does not carry, and the keyboard taken into the
//! part brought forward. Each part's border is found again by its tag at each write, and the
//! keyboard's last place in a part is held weakly, so that no native object outlives what holds it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _, Weak};
use windows_reactor::ElementRef;

use super::bindings::{
    AutomationProperties, DependencyObject, FocusManager, FocusState, UIElement, Visibility,
    VisualTreeHelper,
};
use super::{root, seen, tagged, when_reached};

thread_local! {
    /// The tag of each part of each deck the drawings give.
    static PARTS: RefCell<HashSet<Rc<str>>> = RefCell::new(HashSet::new());
    /// By a part's tag, the element that last held the keyboard inside it.
    static LAST: RefCell<HashMap<Rc<str>, Weak<UIElement>>> = RefCell::new(HashMap::new());
}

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
    pub(crate) parts: Vec<(Rc<str>, Option<ElementRef>)>,
}

/// The tag of the part `key` of the deck tagged `deck`.
pub(crate) fn part_tag(deck: &str, key: &str) -> Rc<str> {
    Rc::from(format!("{deck}/{key}"))
}

/// Whether the keyboard is taken into the part brought forward: where it stood in a part that
/// leaves, or where her own input brought the part forward. News that brings a part forward
/// leaves the keyboard where she has it.
fn carries(stood_in_leaving: bool, made_by_her: bool) -> bool {
    stood_in_leaving || made_by_her
}

fn within(element: &DependencyObject, part: &DependencyObject) -> bool {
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
    let Some(window) = root() else {
        let shown = shown.clone();
        when_reached(move || show(&shown));
        return;
    };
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
    let collapse = move || {
        for part in &leaving {
            // Where XAML refuses, the part stays in sight, and nothing else is lost.
            let _ = part.SetVisibility(Visibility::Collapsed);
        }
    };
    let Some((tag, part, begin)) = front else {
        collapse();
        return;
    };
    let _ = part.SetVisibility(Visibility::Visible);
    // A part just shown is not laid out, and refuses the keyboard until it is.
    let _ = part.UpdateLayout();
    if !carries(stood_in_leaving, seen::made_by_her()) {
        collapse();
        return;
    }
    let asking = seen::asking();
    let remembered = LAST
        .with_borrow(|last| last.get(&tag).and_then(Weak::upgrade))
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
        collapse();
        return;
    }
    let first = |part: &UIElement| {
        let _ = FocusManager::FindFirstFocusableElement(part)
            .ok()
            .and_then(|first| first.cast::<UIElement>().ok())
            .map(|first| first.Focus(FocusState::Programmatic));
    };
    let Some(begin) = begin else {
        first(&part);
        drop(asking);
        collapse();
        return;
    };
    // The reactor answers the ask for the beginning, later or never: the part that leaves stays
    // in sight until it does, and the answer is taken once.
    let pending = Rc::new(RefCell::new(Some((part.clone(), asking, collapse))));
    let answered = Rc::clone(&pending);
    let queued = begin.request_focus_result(move |result| {
        let Some((part, asking, collapse)) = answered.borrow_mut().take() else {
            return;
        };
        if !matches!(result, Ok(true)) {
            first(&part);
        }
        drop(asking);
        collapse();
    });
    if !queued && let Some((part, asking, collapse)) = pending.borrow_mut().take() {
        first(&part);
        drop(asking);
        collapse();
    }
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

/// The deck tagged `deck` has been taken out of the window: its parts and their places are
/// forgotten. Where the thread is ending and has dropped them already, there is nothing to forget.
pub(crate) fn taken_out(deck: &str) {
    let prefix = format!("{deck}/");
    let _ = PARTS.try_with(|parts| parts.borrow_mut().retain(|tag| !tag.starts_with(&prefix)));
    let _ = LAST.try_with(|last| {
        last.borrow_mut().retain(|tag, _| !tag.starts_with(&prefix));
    });
}

/// The window has gone: no part is known, nor its place remembered.
pub(crate) fn gone() {
    PARTS.with_borrow_mut(HashSet::clear);
    LAST.with_borrow_mut(HashMap::clear);
}

#[cfg(test)]
mod tests {
    use super::carries;

    #[test]
    fn the_keyboard_is_taken_into_the_front_where_it_stood_in_a_part_that_leaves() {
        assert!(carries(true, false));
        assert!(carries(true, true));
    }

    #[test]
    fn the_keyboard_is_taken_into_the_front_her_own_input_brought_forward() {
        assert!(carries(false, true));
    }

    #[test]
    fn news_that_brings_a_part_forward_leaves_the_keyboard_where_she_has_it() {
        assert!(!carries(false, false));
    }
}
