//! A deck: parts of the program's, each kept in the window while its key is given, one of them
//! shown.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;
use std::mem;
use std::panic::Location;
use std::rc::Rc;

use pamba::FrontNotGiven;
use windows_reactor::{Border, Component, ComponentContext, Grid, Key, View, ViewContext, keyed};

use crate::begins::Begins;
use crate::keys;
use crate::xaml::deck::{Shown, coming, part_tag, show, taken_out};

/// One part of a [`deck`]: its key, what it shows, and where the keyboard begins in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    key: Rc<str>,
    view: View,
    begin: Option<Begins>,
}

impl Part {
    /// The part `key`, showing `view`.
    #[must_use]
    pub fn new(key: impl AsRef<str>, view: impl Into<View>) -> Self {
        Self {
            key: Rc::from(key.as_ref()),
            view: view.into(),
            begin: None,
        }
    }

    /// Where the keyboard begins when the part comes to the front holding no place of its own:
    /// the program's foremost act in it, or its mark for more, by the name its drawing gives
    /// that control with [`named`](crate::named) or that place with [`place`](crate::place).
    /// Where the drawing gives the name to nothing inside the part, the keyboard begins on the
    /// part's first stop and the program is told, at that moment, of a
    /// [`BeginningNotDrawn`](pamba::BeginningNotDrawn).
    #[track_caller]
    #[must_use]
    pub fn begins_at<K: Hash + Eq + Debug + 'static>(mut self, name: K) -> Self {
        self.begin = Some(Begins::new(name, Location::caller()));
        self
    }
}

/// Parts, each by its key, and the one in front: what [`deck`] makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    front: Option<Rc<str>>,
    parts: Rc<[Part]>,
    brought: Option<u64>,
}

impl Deck {
    /// How many times her own acts have brought a part of this deck forward, as the program
    /// counts them. A drawing in which the count has moved since the drawing before takes the
    /// keyboard into the part in front. The program moves it at each act of hers that brings a
    /// part forward, a press or a key, and not at news, nor at her typing elsewhere that changes
    /// what is in front: a field she types in keeps the keyboard.
    #[must_use]
    pub fn brought(mut self, count: u64) -> Self {
        self.brought = Some(count);
        self
    }
}

/// A deck of `parts` showing the part `front`: an open item in a pane, the day among them.
///
/// Every part given stays in the window, with all it holds, while its key is given: its scroll, a
/// field's text and caret and selection, the keyboard's place in it and a document's engine. The
/// part in front is shown; the others are out of sight, out of the keyboard's order and out of a
/// screen reader's tree, by Windows' own `Visibility`. A part whose key is not given again is
/// taken out. A part is given as plain views: a component's own view is drawn after the window's
/// drawing, and the names, places, keys and documents it gives are kept by none.
///
/// When a part comes to the front, it is laid out and the keyboard taken into it before the part
/// that leaves is put out of sight, so a screen reader hears one move: to the last place the
/// keyboard held in that part, where it still stands, else to where the part
/// [begins](Part::begins_at), else to the part's first stop. The keyboard is taken there where it
/// stood in the part that leaves, and where the program's count of her acts
/// [moved](Deck::brought) in the drawing. Windows' own move off a control the same drawing takes
/// out is held back until then, so a part taken out with the keyboard in it is heard once, at the
/// part that comes forward. Otherwise the keyboard stays where it stands. A step that asks for the
/// keyboard at a place with [`focus`](crate::focus) in the drawing that brings a part forward has
/// its ask win: the keyboard goes once, to the place asked, and the parts that leave stay in sight
/// until it has; where the ask comes to nothing, the carry is made as above.
///
/// The first part given a key keeps it, and each later part of that key is left out. A key in
/// front that no part is given shows nothing of the deck. Each is a slip, told to the program
/// through [`Window::on_told`](crate::Window::on_told) at the first drawing of a run of drawings
/// that make it.
#[track_caller]
#[must_use]
pub fn deck(front: impl AsRef<str>, parts: impl IntoIterator<Item = Part>) -> Deck {
    let at = Location::caller();
    let (parts, twice) =
        keys::first_kept(parts.into_iter().map(|part| (Key::from(&*part.key), part)));
    keys::tell_parts(at, twice);
    let parts: Rc<[Part]> = parts.into_iter().map(|(_, part)| part).collect();
    let front = front.as_ref();
    let front = if parts.iter().any(|part| &*part.key == front) {
        Some(Rc::from(front))
    } else {
        not_given(at, front);
        None
    };
    Deck {
        front,
        parts,
        brought: None,
    }
}

impl From<Deck> for View {
    fn from(deck: Deck) -> Self {
        Self::component::<Drawn>(deck)
    }
}

/// The deck as drawn: a grid holding each part, keyed, in a border the layer finds it by.
struct Drawn {
    /// The tag the layer finds the deck's parts by, its own for its life.
    tag: Rc<str>,
}

impl Drop for Drawn {
    fn drop(&mut self) {
        taken_out(&self.tag);
    }
}

thread_local! {
    static DECKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl Component for Drawn {
    type Input = Deck;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let deck = DECKS.get();
        DECKS.set(deck.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-deck-{deck}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let children: Vec<_> = input
            .parts
            .iter()
            .map(|part| {
                keyed(
                    &*part.key,
                    Border::new()
                        .automation_id(&*part_tag(&self.tag, &part.key))
                        .content(part.view.clone()),
                )
            })
            .collect();
        // Before the drawing is applied, so that Windows' move off what it takes out is held.
        coming(&self.tag, input.brought);
        let shown = Shown {
            deck: Rc::clone(&self.tag),
            front: input.front.clone(),
            brought: input.brought,
            parts: input
                .parts
                .iter()
                .map(|part| (Rc::clone(&part.key), part.begin.clone()))
                .collect(),
        };
        // Once the drawing stands, before Windows measures it: the reactor carries no
        // `Visibility`, and would leave a part's as it was.
        context.use_effect("pamba-windows: a deck's front", shown.clone(), move || {
            show(&shown);
            None
        });
        Grid::new().keyed_children(children).into()
    }
}

/// A key in front told of, as the run of drawings that put it there knows it: where the drawing
/// made the deck, and the key.
type Run = (&'static Location<'static>, Rc<str>);

/// What the drawings on this thread put in front of a deck with no part of that key.
#[derive(Default)]
struct Drawings {
    /// Whether a drawing is being made, outside which nothing is told.
    making: bool,
    /// What the drawing before put in front with no part.
    before: HashSet<Run>,
    /// What the drawing being made has.
    now: HashSet<Run>,
    /// What the drawing being made tells, in the order it made them.
    told: Vec<FrontNotGiven>,
}

thread_local! {
    static DRAWINGS: RefCell<Drawings> = RefCell::new(Drawings::default());
}

/// Tells the drawing being made that the deck made at `at` was given `front`, which no part has.
fn not_given(at: &'static Location<'static>, front: &str) {
    DRAWINGS.with_borrow_mut(|drawings| {
        if !drawings.making {
            return;
        }
        let run = (at, Rc::from(front));
        if !drawings.before.contains(&run) && !drawings.now.contains(&run) {
            drawings.told.push(FrontNotGiven {
                front: format!("{front:?}"),
                at,
            });
        }
        drawings.now.insert(run);
    });
}

/// Makes one drawing: gives what `draw` made and the fronts it gave no part of that the drawing
/// before did not, each at the first drawing of a run of drawings that give it.
pub(crate) fn drawing<T>(draw: impl FnOnce() -> T) -> (T, Vec<FrontNotGiven>) {
    DRAWINGS.with_borrow_mut(|drawings| {
        drawings.making = true;
        drawings.now.clear();
        drawings.told.clear();
    });
    // Not borrowed while the program draws: its drawing calls `deck`.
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

/// The window has gone: the drawings after it begin no run, and no part's place is remembered.
pub(crate) fn gone() {
    DRAWINGS.with_borrow_mut(|drawings| *drawings = Drawings::default());
    crate::xaml::deck::gone();
}

#[cfg(test)]
mod tests {
    use pamba::{GivenTo, GivenTwice};
    use windows_reactor::TextBlock;

    use super::{Part, deck, drawing};
    use crate::keys;

    fn part(key: &str, text: &str) -> Part {
        Part::new(key, TextBlock::new().text(text))
    }

    #[test]
    fn a_later_part_of_a_key_given_before_is_left_out_and_told() {
        let ((shown, told), _) = drawing(|| {
            keys::drawing(|| {
                deck(
                    "day",
                    [
                        part("day", "first"),
                        part("visit", "v"),
                        part("day", "again"),
                    ],
                )
            })
        });
        let kept: Vec<(&str, &Part)> = shown.parts.iter().map(|part| (&*part.key, part)).collect();
        assert_eq!(kept.len(), 2, "the second part keyed day was not left out");
        assert_eq!(
            kept[0].1,
            &part("day", "first"),
            "the first part keyed day did not keep it"
        );
        let [
            GivenTwice {
                name, to, times, ..
            },
        ] = told.as_slice()
        else {
            panic!("not one key told twice: {told:?}");
        };
        assert_eq!((name.as_str(), *to, *times), ("\"day\"", GivenTo::Part, 2));
    }

    #[test]
    fn a_front_no_part_is_given_shows_nothing_and_is_told_at_the_first_drawing_of_its_run() {
        // One site, as a program's drawing makes its deck at each drawing.
        let draw = |front: &str| deck(front, [part("day", "d")]);
        let (first, told) = drawing(|| draw("receipt"));
        assert_eq!(first.front, None, "a part was shown for a front none has");
        assert_eq!(told.len(), 1, "the front none has was not told: {told:?}");
        assert_eq!(told[0].front, "\"receipt\"");
        let (_, again) = drawing(|| draw("receipt"));
        assert!(again.is_empty(), "told again within its run: {again:?}");
        let (_, ended) = drawing(|| draw("day"));
        assert!(ended.is_empty(), "{ended:?}");
        let (_, anew) = drawing(|| draw("receipt"));
        assert_eq!(anew.len(), 1, "a new run was not told: {anew:?}");
    }

    #[test]
    fn a_front_a_part_is_given_is_shown_and_nothing_is_told() {
        let (shown, told) = drawing(|| deck("day", [part("day", "d"), part("visit", "v")]));
        assert_eq!(shown.front.as_deref(), Some("day"));
        assert!(told.is_empty(), "{told:?}");
    }
}
