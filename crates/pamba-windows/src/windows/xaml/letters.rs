//! The letters of a window's access keys, which Windows shows on Alt, takes a control by, and tells
//! a screen reader: given to each control the program draws that takes a press, a menu's item and a
//! tab, in the window's content and in each open popup apart, at the first frame laid out after a
//! drawing stands, and as the keyboard comes into a popup.
//!
//! No letter is held back for a key of the window's own: the reactor declares no accelerator of
//! Alt and a letter (its modifiers are none and Control), and the layer binds none.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::logic::letters::{Choice, Control, Scope};
use crate::logic::{AccessKeyTaken, Slip};
use windows_core::{EventRevoker, HSTRING, IInspectable, IUnknown, Interface, Weak};
use windows_reactor::{DeclaredAccessKey, declared_access_key};

use super::bindings::{
    AppBarButton, AppBarToggleButton, ButtonBase, CompositionTarget, ContentControl,
    DependencyObject, GettingFocusEventArgs, IPropertyValue, MenuFlyoutItem, MenuFlyoutSubItem,
    SelectorItem, TabViewItem, TextBlock, UIElement, Visibility, VisualTreeHelper,
};
use super::{open_popups, peer, root};
use crate::windows::told::{self, Told};

thread_local! {
    static LETTERING: RefCell<Lettering> = RefCell::new(Lettering::default());
    /// Letters taken that the program has not yet been told of.
    static UNTOLD: RefCell<Vec<Slip>> = const { RefCell::new(Vec::new()) };
    /// The handler of the frame asked for after a drawing, until it comes.
    static FRAME: RefCell<Option<EventRevoker>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct Lettering {
    /// The letters each scope holds, by the identity of what holds it: the window's content, or
    /// what an open popup shows.
    scopes: HashMap<usize, Scope>,
    /// The controls the layer made itself, by identity, held weakly so that an address used again
    /// by another object is not taken for one of them.
    made: HashMap<usize, Weak<IUnknown>>,
    /// The letters told taken, by scope, control and letter, while they stay taken: each is told
    /// once.
    told: HashSet<(usize, usize, char)>,
}

/// The layer made `control` itself: it is lettered as a control the program draws.
pub(crate) fn made_here(control: &impl Interface) {
    let Ok(unknown) = control.cast::<IUnknown>() else {
        return;
    };
    let Ok(weak) = unknown.downgrade() else {
        return;
    };
    LETTERING.with_borrow_mut(|lettering| {
        lettering.made.insert(identity(&unknown), weak);
    });
}

/// A drawing stands: the window's content and each open popup are lettered at the next frame, laid
/// out first, since what a list or a tab strip shows has no element of its own until its layout
/// makes one.
pub(crate) fn drawn() {
    super::when_reached(|| {
        let asked = CompositionTarget::Rendering(|_, _| {
            let asked = FRAME.take();
            drop(asked);
            letter_window();
        })
        .ok();
        let replaced = FRAME.replace(asked);
        drop(replaced);
    });
}

/// The keyboard is coming to an element: where it stands in what an open popup shows, the popup is
/// lettered before the keyboard lands, so that a screen reader tells the letter of what it lands on.
pub(crate) fn getting(getting: &GettingFocusEventArgs) {
    let Some(element) = getting
        .NewFocusedElement()
        .ok()
        .and_then(|element| element.cast::<DependencyObject>().ok())
    else {
        return;
    };
    let Some(root) = root() else {
        return;
    };
    let popups = open_popups(&root);
    let mut at = Some(element);
    while let Some(element) = at {
        if let Some((shown, _)) = popups.iter().find(|(shown, _)| *shown == element) {
            letter_scope(shown);
            tell_soon();
            return;
        }
        at = VisualTreeHelper::GetParent(&element).ok();
    }
}

fn letter_window() {
    let Some(root) = root() else {
        return;
    };
    let mut standing = HashSet::new();
    if let Ok(content) = root.Content() {
        // Where XAML refuses, the walk finds what the last layout made.
        let _ = content.UpdateLayout();
        if let Ok(content) = content.cast::<DependencyObject>() {
            standing.extend(letter_scope(&content));
        }
    }
    for (shown, _) in open_popups(&root) {
        standing.extend(letter_scope(&shown));
    }
    // A popup closed since takes its letters anew when it opens again.
    LETTERING.with_borrow_mut(|lettering| {
        lettering.scopes.retain(|scope, _| standing.contains(scope));
        lettering
            .told
            .retain(|(scope, _, _)| standing.contains(scope));
    });
    tell_soon();
}

/// A control of a scope as the walk found it.
struct Found {
    element: UIElement,
    identity: usize,
    words: String,
    choice: Choice,
}

/// Letters the scope `holder` holds and writes each control's letter; gives the scope's identity.
fn letter_scope(holder: &DependencyObject) -> Option<usize> {
    let scope = holder
        .cast::<IUnknown>()
        .ok()
        .map(|holder| identity(&holder))?;
    let found = controls_of(holder.clone());
    let controls: Vec<Control<usize>> = found
        .iter()
        .map(|found| Control::new(found.identity, found.words.as_str(), found.choice))
        .collect();
    let lettered = LETTERING.with_borrow_mut(|lettering| {
        lettering
            .scopes
            .entry(scope)
            .or_default()
            .letter(&controls, &[])
    });
    for (found, (_, letter)) in found.iter().zip(&lettered.letters) {
        let letter = letter.map_or_default(String::from);
        // Where Windows refuses, the control keeps the letter it held, and the scope's next
        // lettering writes it again.
        let _ = found.element.SetAccessKey(&HSTRING::from(letter));
    }
    let taken: Vec<(usize, char, Slip)> = lettered
        .taken
        .iter()
        .filter_map(|control| {
            let found = found.iter().find(|found| found.identity == *control)?;
            let Choice::Named(named) = found.choice else {
                return None;
            };
            let letter = named.to_uppercase().next().unwrap_or(named);
            Some((
                found.identity,
                letter,
                Slip::AccessKeyTaken(AccessKeyTaken {
                    letter,
                    control: found.words.clone(),
                    at: String::new(),
                }),
            ))
        })
        .collect();
    LETTERING.with_borrow_mut(|lettering| {
        let now: HashSet<(usize, usize, char)> = taken
            .iter()
            .map(|(control, letter, _)| (scope, *control, *letter))
            .collect();
        lettering
            .told
            .retain(|told| told.0 != scope || now.contains(told));
        UNTOLD.with_borrow_mut(|untold| {
            for (control, letter, slip) in taken {
                if lettering.told.insert((scope, control, letter)) {
                    untold.push(slip);
                }
            }
        });
    });
    Some(scope)
}

/// The program is told of the letters taken from the window's queue: a lettering runs inside the
/// reactor's effect or XAML's focus event, and the program's callback may send.
fn tell_soon() {
    if UNTOLD.with_borrow(|untold| !untold.is_empty()) {
        super::put(tell);
    }
}

fn tell() {
    for slip in UNTOLD.take() {
        told::now(Told::Slip(slip));
    }
}

/// The controls of a scope that take a letter, in the tree's order, which is Windows' own order for
/// Tab: what the program draws or the layer made that takes a press, a menu's item or a tab, and
/// any other element the program named a letter for. A press inside a list's item, or inside an
/// element that is no press and whose letter the program withheld (Pamba's `content` region),
/// stands for the work's items, whose words change with the data, so it takes a letter only where
/// the program names one. A collapsed element and what it holds take no part.
fn controls_of(holder: DependencyObject) -> Vec<Found> {
    let mut found = Vec::new();
    let mut ahead = vec![(holder, false)];
    while let Some((element, in_content)) = ahead.pop() {
        if element
            .cast::<UIElement>()
            .and_then(|element| element.Visibility())
            .is_ok_and(|visibility| visibility == Visibility::Collapsed)
        {
            continue;
        }
        if let Some(control) = found_at(&element, in_content) {
            found.push(control);
        }
        let in_content = in_content || holds_content(&element);
        let count = VisualTreeHelper::GetChildrenCount(&element).unwrap_or(0);
        // Pushed last child first, so that the first child is the next taken.
        ahead.extend(
            (0..count)
                .rev()
                .filter_map(|index| VisualTreeHelper::GetChild(&element, index).ok())
                .map(|child| (child, in_content)),
        );
    }
    found
}

/// Whether what `element` holds stands for the work's items: a list's item, or an element that is
/// no press and whose letter the program withheld.
fn holds_content(element: &DependencyObject) -> bool {
    element.cast::<SelectorItem>().is_ok()
        || (!lettered_kind(element)
            && element.cast::<IUnknown>().is_ok_and(|unknown| {
                matches!(
                    declared_access_key(&unknown),
                    Some(DeclaredAccessKey::Withheld)
                )
            }))
}

/// Whether `element` takes a letter of its own words: a press, a menu's item or a tab.
fn lettered_kind(element: &DependencyObject) -> bool {
    element.cast::<ButtonBase>().is_ok()
        || element.cast::<MenuFlyoutItem>().is_ok()
        || element.cast::<MenuFlyoutSubItem>().is_ok()
        || element.cast::<TabViewItem>().is_ok()
}

fn found_at(element: &DependencyObject, in_content: bool) -> Option<Found> {
    let unknown = element.cast::<IUnknown>().ok()?;
    let identity = identity(&unknown);
    let derived = if in_content {
        Choice::Withheld
    } else {
        Choice::Derived
    };
    let choice = match declared_access_key(&unknown) {
        Some(DeclaredAccessKey::Letter(letter)) => Choice::Named(letter),
        Some(DeclaredAccessKey::Withheld) => Choice::Withheld,
        Some(DeclaredAccessKey::Unset) => derived,
        None if made_here_is(identity, &unknown) => derived,
        None => return None,
    };
    if !lettered_kind(element) && !matches!(choice, Choice::Named(_)) {
        return None;
    }
    let element = element.cast::<UIElement>().ok()?;
    Some(Found {
        words: words_of(&element),
        element,
        identity,
        choice,
    })
}

fn made_here_is(identity: usize, unknown: &IUnknown) -> bool {
    LETTERING.with_borrow_mut(|lettering| {
        lettering.made.retain(|_, weak| weak.upgrade().is_some());
        lettering
            .made
            .get(&identity)
            .and_then(Weak::upgrade)
            .is_some_and(|made| made == *unknown)
    })
}

/// The words a control shows: a menu item's text, an act's label, a tab's header and a control's
/// content where each is text; else the name its automation peer gives it.
fn words_of(element: &UIElement) -> String {
    let shown = if let Ok(item) = element.cast::<MenuFlyoutItem>() {
        item.Text().ok().map(|text| text.to_string_lossy())
    } else if let Ok(item) = element.cast::<MenuFlyoutSubItem>() {
        item.Text().ok().map(|text| text.to_string_lossy())
    } else if let Ok(act) = element.cast::<AppBarButton>() {
        act.Label().ok().map(|text| text.to_string_lossy())
    } else if let Ok(act) = element.cast::<AppBarToggleButton>() {
        act.Label().ok().map(|text| text.to_string_lossy())
    } else if let Ok(tab) = element.cast::<TabViewItem>() {
        tab.Header().ok().and_then(|header| text_of(&header))
    } else if let Ok(content) = element.cast::<ContentControl>() {
        content.Content().ok().and_then(|content| text_of(&content))
    } else {
        None
    };
    shown
        .filter(|shown| !shown.trim().is_empty())
        .or_else(|| {
            peer(element)
                .and_then(|peer| peer.GetName().ok())
                .map(|name| name.to_string_lossy())
        })
        .unwrap_or_default()
}

/// The text `value` is: a string, or a text block's text.
fn text_of(value: &IInspectable) -> Option<String> {
    if let Ok(text) = value
        .cast::<IPropertyValue>()
        .and_then(|value| value.GetString())
    {
        return Some(text.to_string_lossy());
    }
    value
        .cast::<TextBlock>()
        .and_then(|block| block.Text())
        .ok()
        .map(|text| text.to_string_lossy())
}

fn identity(unknown: &IUnknown) -> usize {
    unknown.as_raw() as usize
}
