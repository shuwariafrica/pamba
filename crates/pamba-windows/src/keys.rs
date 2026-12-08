//! The rule for a key given to more than one of the keyed things of one element, and the
//! function that draws them by it.
//!
//! The layer beneath ends the program on a key given to two children of one element, or to two
//! items of one menu, its submenus included. A program keys its children and its menus from its
//! data, and data can hold one key twice, so the layer draws such a drawing whole, or as nearly
//! whole as a menu allows, and tells the program of each key it found given twice.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt::{Debug, Write as _};
use std::mem;
use std::panic::Location;
use std::rc::Rc;

use pamba::{GivenTo, GivenTwice};
use windows_reactor::{Key, KeyedView, MenuItem, View};

/// A key given to more than one of the things of one element, and to how many.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Twice {
    pub(crate) key: Key,
    pub(crate) times: u32,
}

/// The key the `nth` of the things given `key` is drawn with, where `key` is taken: one made from
/// it, which a program is not likely to give.
fn made(key: &Key, nth: u32) -> Key {
    Key::from(format!("{key:?}\u{0}{nth}"))
}

/// Adds one to the count of `key` among `told`, which begins at two, and gives the count.
fn counted(told: &mut Vec<Twice>, key: &Key) -> u32 {
    if let Some(twice) = told.iter_mut().find(|twice| &twice.key == key) {
        twice.times += 1;
        return twice.times;
    }
    told.push(Twice {
        key: key.clone(),
        times: 2,
    });
    2
}

/// The keys the children of one element are drawn with, in their order: the first to be given a
/// key keeps it, and each later one takes a key made from it that no sibling was given and none
/// has taken. Every child is drawn. `every` is every key in `given`: a made key is held against
/// it, the later keys too, so that a child the program keyed never loses its key to one the rule
/// made.
pub(crate) fn children(given: &[Key], every: &HashSet<Key>) -> (Vec<Key>, Vec<Twice>) {
    let mut taken = HashSet::with_capacity(given.len());
    let mut drawn = Vec::with_capacity(given.len());
    let mut told = Vec::new();
    for key in given {
        if taken.insert(key.clone()) {
            drawn.push(key.clone());
            continue;
        }
        let mut nth = counted(&mut told, key);
        let own = loop {
            let own = made(key, nth);
            if !every.contains(&own) && taken.insert(own.clone()) {
                break own;
            }
            nth += 1;
        };
        drawn.push(own);
    }
    (drawn, told)
}

/// The parts of a deck, in their order: the first to be given a key keeps it, and each later one
/// is left out. A deck's front names a part by its key, so a second part of one key is one no
/// front could show.
pub(crate) fn first_kept<T>(
    given: impl IntoIterator<Item = (Key, T)>,
) -> (Vec<(Key, T)>, Vec<Twice>) {
    let mut taken = HashSet::new();
    let mut told = Vec::new();
    let mut kept = Vec::new();
    for (key, thing) in given {
        if taken.insert(key.clone()) {
            kept.push((key, thing));
        } else {
            counted(&mut told, &key);
        }
    }
    (kept, told)
}

/// The key an item of a menu is given.
fn key_of(item: &MenuItem) -> &Key {
    match item {
        MenuItem::Item { key, .. }
        | MenuItem::Separator { key }
        | MenuItem::Submenu { key, .. } => key,
    }
}

/// The items a menu is drawn with: over the whole menu, its submenus included, the first item to
/// be given a key keeps it, and each later one is left out with whatever stands beneath it. A
/// menu's key is what the program is told when the item is chosen, so a second item of one key is
/// one it could not answer.
pub(crate) fn items(menu: Vec<MenuItem>) -> (Vec<MenuItem>, Vec<Twice>) {
    fn kept(
        items: Vec<MenuItem>,
        taken: &mut HashSet<Key>,
        told: &mut Vec<Twice>,
    ) -> Vec<MenuItem> {
        let mut drawn = Vec::new();
        for item in items {
            if taken.insert(key_of(&item).clone()) {
                drawn.push(match item {
                    MenuItem::Submenu { key, label, items } => {
                        let beneath = kept(Rc::unwrap_or_clone(items), taken, told);
                        MenuItem::Submenu {
                            key,
                            label,
                            items: Rc::new(beneath),
                        }
                    }
                    other => other,
                });
            } else {
                counted(told, key_of(&item));
            }
        }
        drawn
    }
    let mut taken = HashSet::new();
    let mut told = Vec::new();
    let drawn = kept(menu, &mut taken, &mut told);
    (drawn, told)
}

/// A key told of, as the run of drawings that give it twice knows it: where the drawing keyed
/// it, what it keyed, and the key.
type Run = (&'static Location<'static>, GivenTo, Key);

/// What the drawings on this thread have keyed twice.
#[derive(Default)]
struct Drawings {
    /// Whether a drawing is being made, outside which nothing is told.
    making: bool,
    /// What the drawing before gave twice.
    before: HashSet<Run>,
    /// What the drawing being made has given twice.
    now: HashSet<Run>,
    /// What the drawing being made tells, in the order it keyed them.
    told: Vec<GivenTwice>,
}

thread_local! {
    static DRAWINGS: RefCell<Drawings> = RefCell::new(Drawings::default());
}

/// Makes one drawing: gives what `draw` made and the keys it gave twice that the drawing before
/// did not, each at the first drawing of a run of drawings that give it twice.
pub(crate) fn drawing<T>(draw: impl FnOnce() -> T) -> (T, Vec<GivenTwice>) {
    DRAWINGS.with_borrow_mut(|drawings| {
        drawings.making = true;
        drawings.now.clear();
        drawings.told.clear();
    });
    // Not borrowed while the program draws: its drawing calls `keyed`.
    let drawn = draw();
    let told = DRAWINGS.with_borrow_mut(|drawings| {
        drawings.making = false;
        mem::swap(&mut drawings.before, &mut drawings.now);
        mem::take(&mut drawings.told)
    });
    (drawn, told)
}

/// Runs `make` over drawings of its own, which begin with no run, and leaves the drawings standing
/// on this thread as they were, whether `make` returns or unwinds.
pub(crate) fn apart<T>(make: impl FnOnce() -> T) -> T {
    struct Restore(Drawings);
    impl Drop for Restore {
        fn drop(&mut self) {
            let standing = mem::take(&mut self.0);
            DRAWINGS.with_borrow_mut(|drawings| *drawings = standing);
        }
    }
    let _restore = Restore(DRAWINGS.with_borrow_mut(mem::take));
    make()
}

/// The window has gone: the drawings after it begin no run.
pub(crate) fn gone() {
    DRAWINGS.with_borrow_mut(|drawings| *drawings = Drawings::default());
}

/// Tells the drawing being made of what `keyed` at `at` gave twice, `name` saying each key as the
/// program gave it.
fn tell(
    at: &'static Location<'static>,
    to: GivenTo,
    told: Vec<Twice>,
    mut name: impl FnMut(&Key) -> String,
) {
    if told.is_empty() {
        return;
    }
    let runs: Rc<[(Run, GivenTwice)]> = told
        .into_iter()
        .map(|twice| {
            let telling = GivenTwice {
                name: name(&twice.key),
                to,
                times: twice.times,
                first: at,
                again: at,
            };
            ((at, to, twice.key), telling)
        })
        .collect();
    if crate::again::kept() {
        let runs = Rc::clone(&runs);
        crate::again::keep(move || given(&runs));
    }
    given(&runs);
}

/// Tells the drawing being made of each run of keys given twice that the drawing before did not
/// give.
fn given(runs: &[(Run, GivenTwice)]) {
    DRAWINGS.with_borrow_mut(|drawings| {
        if !drawings.making {
            return;
        }
        for (run, telling) in runs {
            // One `keyed` called more than once in a drawing tells a key once.
            if !drawings.before.contains(run) && !drawings.now.contains(run) {
                drawings.told.push(telling.clone());
            }
            drawings.now.insert(run.clone());
        }
    });
}

/// Tells the drawing being made of the parts of the deck made at `at` that were given a key twice.
pub(crate) fn tell_parts(at: &'static Location<'static>, told: Vec<Twice>) {
    tell(at, GivenTo::Part, told, |key| {
        key.as_str()
            .map_or_else(|| format!("{key:?}"), |text| format!("{text:?}"))
    });
}

/// Tells the drawing being made of the acts of the row made at `at` that were given words twice.
pub(crate) fn tell_acts(at: &'static Location<'static>, told: Vec<Twice>) {
    tell(at, GivenTo::Act, told, |key| {
        key.as_str()
            .map_or_else(|| format!("{key:?}"), |text| format!("{text:?}"))
    });
}

/// Tells the drawing being made that the row made at `at` marked `times` acts foremost.
pub(crate) fn tell_foremost(at: &'static Location<'static>, times: u32) {
    let told = vec![Twice {
        key: Key::from("foremost"),
        times,
    }];
    tell(at, GivenTo::Foremost, told, |_| "foremost".to_owned());
}

mod sealed {
    use std::panic::Location;

    pub trait Sealed: Sized {
        /// Draws `things` by the rule for their kind, telling the drawing being made of each key
        /// given twice at `at`.
        fn drawn(
            things: impl IntoIterator<Item = Self>,
            at: &'static Location<'static>,
        ) -> Vec<<Self as super::Keyed>::Drawn>
        where
            Self: super::Keyed;
    }
}

/// What [`keyed`] makes the keyed things of one element from: a pair of a key and a view, for an
/// element's children, or a menu's item.
pub trait Keyed: sealed::Sealed {
    /// What the element is given: a [`KeyedView`] for a child, and the item for a menu.
    type Drawn;
}

impl<K: Into<Key> + Debug, V: Into<View>> Keyed for (K, V) {
    type Drawn = KeyedView;
}

impl<K: Into<Key> + Debug, V: Into<View>> sealed::Sealed for (K, V) {
    fn drawn(
        things: impl IntoIterator<Item = Self>,
        at: &'static Location<'static>,
    ) -> Vec<<Self as Keyed>::Drawn> {
        let things = things.into_iter();
        let mut given = Vec::with_capacity(things.size_hint().0);
        let mut views = Vec::with_capacity(things.size_hint().0);
        let mut every = HashSet::with_capacity(things.size_hint().0);
        // The key as the program gave it, written for each child into one buffer and kept only
        // for a key given before.
        let mut written = String::new();
        let mut names: Vec<(Key, String)> = Vec::new();
        for (key, view) in things {
            written.clear();
            // Writing into a `String` does not fail.
            let _ = write!(written, "{key:?}");
            let key = key.into();
            if !every.insert(key.clone()) && !names.iter().any(|(named, _)| *named == key) {
                names.push((key.clone(), written.clone()));
            }
            given.push(key);
            views.push(view);
        }
        let (drawn, told) = children(&given, &every);
        tell(at, GivenTo::Child, told, |key| {
            names
                .iter()
                .find(|(named, _)| named == key)
                .map_or_else(|| format!("{key:?}"), |(_, name)| name.clone())
        });
        drawn
            .into_iter()
            .zip(views)
            .map(|(key, view)| KeyedView::new(key, view))
            .collect()
    }
}

impl Keyed for MenuItem {
    type Drawn = MenuItem;
}

impl sealed::Sealed for MenuItem {
    fn drawn(
        things: impl IntoIterator<Item = Self>,
        at: &'static Location<'static>,
    ) -> Vec<<Self as Keyed>::Drawn> {
        let (drawn, told) = items(things.into_iter().collect());
        tell(at, GivenTo::MenuItem, told, |key| {
            key.as_str()
                .map_or_else(|| format!("{key:?}"), |text| format!("{text:?}"))
        });
        drawn
    }
}

/// The keyed things of one element: from pairs of a key and a view, the children an element's
/// `keyed_children` takes; from a menu's items, the items [`Menu::new`](crate::ui::Menu::new)
/// takes. The layer beneath ends the program on a key given twice among them, which this draws by
/// a rule instead and tells the program of, through
/// [`Window::on_told`](crate::Window::on_told) as a [`Slip::GivenTwice`](pamba::Slip::GivenTwice),
/// at the first drawing of each run of drawings that give it twice.
///
/// Among children, the first given a key keeps it, and each later child of that key is drawn
/// under a key the layer makes from it, which no sibling was given and none has taken. Every
/// child is drawn:
///
/// ```
/// use pamba_windows::ui::{StackPanel, TextBlock, keyed};
///
/// // An office sent Ann's row twice.
/// let people = ["ann", "ben", "ann"];
/// let rows = keyed(people.map(|person| (person, TextBlock::new().text(person))));
/// assert_eq!(rows.len(), 3);
/// let column = StackPanel::new().keyed_children(rows);
/// # let _ = column;
/// ```
///
/// Among a menu's items, its submenus' items included, the first given a key keeps it, and each
/// later one is left out with whatever stands beneath it: the key is what the program is told
/// when an item is chosen, and a second item of one key is one it could not answer.
///
/// ```
/// use pamba_windows::ui::{MenuItem, keyed};
///
/// let acts = keyed([
///     MenuItem::item("copy", "Copy"),
///     MenuItem::submenu("more", "More", [MenuItem::item("copy", "Copy again")]),
/// ]);
/// assert_eq!(acts, [MenuItem::item("copy", "Copy"), MenuItem::submenu("more", "More", [])]);
/// ```
#[track_caller]
pub fn keyed<T: Keyed>(things: impl IntoIterator<Item = T>) -> Vec<T::Drawn> {
    T::drawn(things, Location::caller())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::panic::Location;

    use pamba::{GivenTo, GivenTwice};
    use windows_reactor::{Key, KeyedView, MenuItem, TextBlock};

    use super::{DRAWINGS, Keyed, Twice, drawing, gone, items, keyed, made};

    fn key(text: &str) -> Key {
        Key::from(text)
    }

    /// The rule over `keys`, with every key among them.
    fn children(keys: impl IntoIterator<Item = Key>) -> (Vec<Key>, Vec<Twice>) {
        let given: Vec<Key> = keys.into_iter().collect();
        let every = given.iter().cloned().collect();
        super::children(&given, &every)
    }

    fn leaf(text: &str) -> MenuItem {
        MenuItem::item(text, text)
    }

    fn submenu(text: &str, beneath: impl IntoIterator<Item = MenuItem>) -> MenuItem {
        MenuItem::submenu(text, text, beneath)
    }

    #[test]
    fn the_first_child_keeps_the_key_and_every_child_is_drawn_with_a_key_of_its_own() {
        let (drawn, told) = children([key("ann"), key("ben"), key("ann")]);
        assert_eq!(drawn.len(), 3, "a child was left out");
        assert_eq!(
            (&drawn[0], &drawn[1]),
            (&key("ann"), &key("ben")),
            "the first to be given a key did not keep it"
        );
        assert_ne!(drawn[2], drawn[0], "two children are drawn with one key");
        assert_eq!(
            told,
            [Twice {
                key: key("ann"),
                times: 2
            }]
        );
    }

    #[test]
    fn a_key_given_three_times_is_told_once_with_its_count() {
        let (drawn, told) = children([Key::from(7_u64), Key::from(7_u64), Key::from(7_u64)]);
        assert_eq!(
            drawn.iter().collect::<HashSet<_>>().len(),
            3,
            "two children are drawn with one key"
        );
        assert_eq!(
            told,
            [Twice {
                key: Key::from(7_u64),
                times: 3
            }]
        );
    }

    #[test]
    fn a_key_made_for_a_second_child_is_never_one_a_sibling_holds() {
        // The key the rule makes for the second "ann", given by the program to a child that comes
        // first.
        let made = made(&key("ann"), 2);
        let (drawn, _) = children([made.clone(), key("ann"), key("ann")]);
        assert_eq!(
            drawn[0], made,
            "the first to be given a key did not keep it"
        );
        assert_eq!(
            drawn.iter().collect::<HashSet<_>>().len(),
            3,
            "two children are drawn with one key"
        );
        // And where the program gives that key to a child that comes after the two.
        let (drawn, told) = children([key("ann"), key("ann"), made.clone()]);
        assert_eq!(
            drawn[2], made,
            "a child the program keyed lost its key to one the rule made"
        );
        assert_eq!(
            drawn.iter().collect::<HashSet<_>>().len(),
            3,
            "two children are drawn with one key"
        );
        assert_eq!(
            told,
            [Twice {
                key: key("ann"),
                times: 2
            }],
            "a key the program gave once was told as given twice"
        );
    }

    /// Every list of up to five children over three keys, one of them the key the rule makes for
    /// another's second.
    #[test]
    fn every_short_list_of_children_is_drawn_whole_with_no_key_twice() {
        let alphabet = [key("a"), key("b"), made(&key("a"), 2)];
        let mut walked = 0_u32;
        for length in 0..=5_u32 {
            for which in 0..3_u32.pow(length) {
                let given: Vec<Key> = (0..length)
                    .map(|place| alphabet[(which / 3_u32.pow(place) % 3) as usize].clone())
                    .collect();
                let (drawn, told) = children(given.clone());
                assert_eq!(drawn.len(), given.len(), "{given:?}: a child was left out");
                assert_eq!(
                    drawn.iter().collect::<HashSet<_>>().len(),
                    drawn.len(),
                    "{given:?}: two children are drawn with one key"
                );
                let mut first = HashSet::new();
                for (asked, got) in given.iter().zip(&drawn) {
                    if first.insert(asked) {
                        assert_eq!(
                            asked, got,
                            "{given:?}: the first to be given a key did not keep it"
                        );
                    }
                }
                for twice in &told {
                    let times = given.iter().filter(|asked| **asked == twice.key).count();
                    assert_eq!(
                        twice.times as usize, times,
                        "{given:?}: the count told of {:?}",
                        twice.key
                    );
                }
                let repeated = given
                    .iter()
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .filter(|asked| given.iter().filter(|other| other == asked).count() > 1)
                    .count();
                assert_eq!(told.len(), repeated, "{given:?}: how many keys were told");
                walked += 1;
            }
        }
        assert_eq!(walked, 1 + 3 + 9 + 27 + 81 + 243);
    }

    #[test]
    fn the_first_item_of_a_menu_keeps_the_key_and_a_later_one_is_left_out() {
        let (drawn, told) = items(vec![leaf("copy"), leaf("sign out"), leaf("copy")]);
        assert_eq!(drawn, [leaf("copy"), leaf("sign out")]);
        assert_eq!(
            told,
            [Twice {
                key: key("copy"),
                times: 2
            }]
        );
    }

    #[test]
    fn an_item_beneath_a_submenu_with_a_key_the_menu_holds_above_is_left_out() {
        let menu = vec![leaf("copy"), submenu("more", [leaf("copy"), leaf("paste")])];
        let (drawn, told) = items(menu);
        assert_eq!(drawn, [leaf("copy"), submenu("more", [leaf("paste")])]);
        assert_eq!(
            told,
            [Twice {
                key: key("copy"),
                times: 2
            }]
        );
    }

    #[test]
    fn a_submenu_left_out_takes_what_stands_beneath_it_and_gives_those_keys_to_no_one() {
        let menu = vec![
            leaf("more"),
            submenu("more", [leaf("paste")]),
            leaf("paste"),
        ];
        let (drawn, told) = items(menu);
        assert_eq!(
            drawn,
            [leaf("more"), leaf("paste")],
            "what stood beneath a submenu left out took a key"
        );
        assert_eq!(
            told,
            [Twice {
                key: key("more"),
                times: 2
            }]
        );
    }

    /// A drawing of a column whose rows are keyed by `keys`, made at one line, and what it tells.
    fn column(keys: &[u64]) -> (Vec<KeyedView>, Vec<GivenTwice>) {
        drawing(|| keyed(keys.iter().map(|key| (*key, TextBlock::new()))))
    }

    /// What `keyed` draws, and the place in the case's code it was keyed at.
    #[track_caller]
    fn keyed_here<T: Keyed>(
        things: impl IntoIterator<Item = T>,
    ) -> (Vec<T::Drawn>, &'static Location<'static>) {
        (keyed(things), Location::caller())
    }

    #[test]
    fn a_key_given_to_two_children_is_told_with_the_key_as_given_and_the_place_of_keyed() {
        gone();
        let ((rows, at), told) =
            drawing(|| keyed_here([(7_u64, TextBlock::new()), (7_u64, TextBlock::new())]));
        assert_eq!(rows.len(), 2, "a child was left out");
        assert_eq!(
            told,
            [GivenTwice {
                name: "7".to_owned(),
                to: GivenTo::Child,
                times: 2,
                first: at,
                again: at,
            }]
        );
    }

    #[test]
    fn a_key_given_to_two_items_of_a_menu_is_told_by_its_text() {
        gone();
        let ((acts, at), told) = drawing(|| keyed_here([leaf("copy"), leaf("copy"), leaf("copy")]));
        assert_eq!(acts, [leaf("copy")]);
        assert_eq!(
            told,
            [GivenTwice {
                name: "\"copy\"".to_owned(),
                to: GivenTo::MenuItem,
                times: 3,
                first: at,
                again: at,
            }]
        );
    }

    #[test]
    fn drawings_in_a_row_that_key_two_children_alike_tell_once_and_again_after_a_drawing_that_does_not()
     {
        gone();
        let told: Vec<usize> = [&[1, 1][..], &[1, 1], &[1, 2], &[1, 1]]
            .into_iter()
            .map(|keys| column(keys).1.len())
            .collect();
        assert_eq!(told, [1, 0, 0, 1]);
    }

    #[test]
    fn one_keyed_reached_twice_in_a_drawing_tells_a_key_once() {
        gone();
        let ((), told) = drawing(|| {
            for _ in 0..2 {
                let _ = keyed([leaf("copy"), leaf("copy")]);
            }
        });
        assert_eq!(told.len(), 1, "{told:?}");
    }

    #[test]
    fn a_key_given_twice_outside_a_drawing_is_drawn_by_the_rule_and_told_to_no_drawing() {
        gone();
        let acts = keyed([leaf("copy"), leaf("copy")]);
        assert_eq!(acts, [leaf("copy")]);
        DRAWINGS.with_borrow(|drawings| {
            assert!(
                drawings.told.is_empty() && drawings.now.is_empty(),
                "a key given outside a drawing was kept for one"
            );
        });
        let ((), told) = drawing(|| ());
        assert_eq!(
            told,
            [],
            "a key given outside a drawing was told by the next one"
        );
        // Nor does it begin a run: the drawing after it tells its own key given twice.
        let ((), told) = drawing(|| drop(keyed([leaf("copy"), leaf("copy")])));
        assert_eq!(told.len(), 1, "{told:?}");
    }

    #[test]
    fn a_window_gone_ends_the_run_so_the_next_window_s_drawing_tells_again() {
        gone();
        assert_eq!(column(&[1, 1]).1.len(), 1);
        gone();
        assert_eq!(
            column(&[1, 1]).1.len(),
            1,
            "the run of a window gone went on"
        );
    }
}
