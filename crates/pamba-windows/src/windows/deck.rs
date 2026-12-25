//! A deck: parts of the program's, each kept in the window while its key is given, one of them
//! shown.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::mem;
use std::panic::Location;
use std::rc::Rc;

use crate::logic::FrontNotGiven;
use windows_reactor::{Border, Component, ComponentContext, Grid, Key, View, ViewContext, keyed};

use crate::windows::Messages;
use crate::windows::again::{self, Again};
use crate::windows::begins::Begins;
use crate::windows::keys;
use crate::windows::xaml::deck::{Shown, coming, part_tag, show, taken_out};

/// One part of a [`deck`]: its key, what it shows, and where the keyboard begins in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    key: Rc<str>,
    view: Made,
    begin: Option<Begins>,
}

/// What a part shows: a view the program made, or its input and what draws the part from it.
#[derive(Clone)]
enum Made {
    View(View),
    Of(Rc<dyn Of>),
}

impl PartialEq for Made {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::View(this), Self::View(that)) => this == that,
            (Self::Of(this), Self::Of(that)) => Rc::ptr_eq(this, that),
            _ => false,
        }
    }
}

impl Debug for Made {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::View(view) => view.fmt(formatter),
            Self::Of(_) => formatter.write_str("Of(..)"),
        }
    }
}

/// A part's input and what draws the part from it.
trait Of {
    fn input(&self) -> &dyn Any;
    /// Whether `input`, another part's, equals this one's.
    fn same(&self, input: &dyn Any) -> bool;
    fn view(&self) -> View;
}

struct Drawer<I, M> {
    input: I,
    messages: Messages<M>,
    view: fn(&I, &Messages<M>) -> View,
}

impl<I: PartialEq + 'static, M: 'static> Of for Drawer<I, M> {
    fn input(&self) -> &dyn Any {
        &self.input
    }

    fn same(&self, input: &dyn Any) -> bool {
        input.downcast_ref::<I>() == Some(&self.input)
    }

    fn view(&self) -> View {
        (self.view)(&self.input, &self.messages)
    }
}

impl Part {
    /// The part `key`, showing `view`.
    #[must_use]
    pub fn new(key: impl AsRef<str>, view: impl Into<View>) -> Self {
        Self {
            key: Rc::from(key.as_ref()),
            view: Made::View(view.into()),
            begin: None,
        }
    }

    /// The part `key`, drawn by `view` from `input` alone: what keeps a part out of sight from
    /// being drawn again at every drawing of the window.
    ///
    /// The part in front is drawn at each drawing. A part out of sight is drawn at its first
    /// drawing out of sight and wherever its `input` differs from the input it was last drawn
    /// with; otherwise the deck keeps the view it drew, and the names, places, keys, copies and
    /// documents that drawing gave stand as given again, so the window and
    /// [`slips`](crate::windows::slips) are told of them what drawing the part would tell. A part that is
    /// kept is still compared by Windows' layer at each drawing, at a cost that grows with the
    /// controls it holds. [`slips`](crate::windows::slips) draws every part.
    ///
    /// `view` draws from `input` and `messages` and nothing else, so a part kept is the part it
    /// would draw: what it reads beside them goes into `input`. A function that takes a small
    /// `Copy` input by value is given as a closure that holds nothing, which is such a function:
    /// `|&count, messages| visit(count, messages)`.
    #[must_use]
    pub fn of<I: PartialEq + 'static, M: 'static>(
        key: impl AsRef<str>,
        input: I,
        messages: &Messages<M>,
        view: fn(&I, &Messages<M>) -> View,
    ) -> Self {
        Self {
            key: Rc::from(key.as_ref()),
            view: Made::Of(Rc::new(Drawer {
                input,
                messages: messages.again(),
                view,
            })),
            begin: None,
        }
    }

    /// Where the keyboard begins when the part comes to the front holding no place of its own: the
    /// program's foremost act in it, or its mark for more, by the name its drawing gives that
    /// control with [`named`](crate::windows::Nameable::named) or that place with [`place`](crate::windows::place).
    /// Where the drawing gives the name to nothing inside the part, the keyboard begins on the
    /// part's first stop and the program is told, at that moment, of a
    /// [`BeginningNotDrawn`](crate::logic::BeginningNotDrawn).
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
    parts: Rc<[Placed]>,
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
/// drawing, and the names, places, keys and documents it gives are kept by none. A part given with
/// [`Part::of`] is drawn out of sight only where its input changed.
///
/// When a part comes to the front, it is laid out and the keyboard taken into it before the part
/// that leaves is put out of sight, so a screen reader hears one move: to the last place the
/// keyboard held in that part, where it still stands, else to where the part
/// [begins](Part::begins_at), else to the part's first stop. The keyboard is taken there where it
/// stood in the part that leaves, and where the program's count of her acts
/// [moved](Deck::brought) in the drawing. Windows' own move off a control the same drawing takes
/// out is held back until then, so a part taken out with the keyboard in it is heard once, at the
/// part that comes forward. Otherwise the keyboard stays where it stands. A step that asks for the
/// keyboard at a place with [`focus`](crate::windows::focus) in the drawing that brings a part forward has
/// its ask win: the keyboard goes once, to the place asked, and the parts that leave stay in sight
/// until it has; where the ask comes to nothing, the carry is made as above.
///
/// The first part given a key keeps it, and each later part of that key is left out. A key in
/// front that no part is given shows nothing of the deck. Each is a slip, told to the program
/// through [`Window::on_told`](crate::windows::Window::on_told) at the first drawing of a run of drawings
/// that make it.
#[track_caller]
#[must_use]
pub fn deck(front: impl AsRef<str>, parts: impl IntoIterator<Item = Part>) -> Deck {
    let at = Location::caller();
    let nth = DRAWINGS.with_borrow_mut(|drawings| drawings.made(at));
    let (parts, twice) =
        keys::first_kept(parts.into_iter().map(|part| (Key::from(&*part.key), part)));
    keys::tell_parts(at, twice);
    let front = front.as_ref();
    if again::kept() {
        // A part this deck stands in, kept, keeps this deck's own kept parts.
        let kept: Rc<[Rc<str>]> = parts
            .iter()
            .filter(|(_, part)| matches!(part.view, Made::Of(_)))
            .map(|(_, part)| Rc::clone(&part.key))
            .collect();
        let given = parts.iter().any(|(_, part)| &*part.key == front);
        let front: Rc<str> = Rc::from(front);
        again::keep(move || {
            DRAWINGS.with_borrow_mut(|drawings| {
                if let Some(nth) = drawings.made(at) {
                    drawings.seen(at, nth, &kept);
                }
            });
            if !given {
                not_given(at, &front);
            }
        });
    }
    let parts: Rc<[Placed]> = parts
        .into_iter()
        .map(|(_, part)| drawn(at, nth, front, part))
        .collect();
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

/// A part a drawing drew from its input, as the drawings know it: where the drawing made its
/// deck, which of the decks made there in the drawing that deck is, and the part's key.
type PartAt = (&'static Location<'static>, u32, Rc<str>);

/// A part drawn from its input, as last drawn.
struct Kept {
    of: Rc<dyn Of>,
    view: View,
    /// What drawing it gave, where it was drawn out of sight: in front, it is drawn at each
    /// drawing and nothing is kept.
    given: Option<Rc<[Again]>>,
    /// The last drawing that drew it or kept it.
    seen: u64,
}

/// A part of a deck as drawn: its key, its view and where the keyboard begins in it.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    key: Rc<str>,
    view: View,
    begin: Option<Begins>,
}

/// Draws `part` of the deck made at `at`, the `nth` there in the drawing being made, whose front
/// is `front`: a part the program drew is as given; one drawn from its input is drawn, or kept
/// from the drawing before where it is out of sight and its input is that drawing's.
fn drawn(at: &'static Location<'static>, nth: Option<u32>, front: &str, part: Part) -> Placed {
    let view = match part.view {
        Made::View(view) => view,
        Made::Of(of) => match nth {
            Some(nth) => kept_or_drawn((at, nth, Rc::clone(&part.key)), &*part.key == front, of),
            // No drawing is being made, whose next drawing could keep the part.
            None => of.view(),
        },
    };
    crate::windows::refusal::inside(
        || format!("Deck part {:?}", part.key),
        &view,
        &*part.key == front,
    );
    Placed {
        key: part.key,
        view,
        begin: part.begin,
    }
}

fn kept_or_drawn(part: PartAt, front: bool, of: Rc<dyn Of>) -> View {
    let kept = DRAWINGS.with_borrow_mut(|drawings| {
        let now = drawings.drawing;
        let kept = drawings.kept.get_mut(&part)?;
        kept.seen = now;
        if front || !of.same(kept.of.input()) {
            return None;
        }
        Some((kept.view.clone(), Rc::clone(kept.given.as_ref()?)))
    });
    if let Some((view, given)) = kept {
        again::give_again(&given);
        return view;
    }
    // Not borrowed while the part is drawn: its drawing may make a deck.
    let (view, given) = if front {
        (of.view(), None)
    } else {
        let (view, given) = again::making(|| of.view());
        (view, Some(given))
    };
    DRAWINGS.with_borrow_mut(|drawings| {
        let seen = drawings.drawing;
        drawings.kept.insert(
            part,
            Kept {
                of,
                view: view.clone(),
                given,
                seen,
            },
        );
    });
    view
}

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
    /// The drawing being made, or the last one made.
    drawing: u64,
    /// How many decks the drawing being made has made at each place.
    made: HashMap<&'static Location<'static>, u32>,
    /// The parts drawn from their input that the newest drawing drew or kept.
    kept: HashMap<PartAt, Kept>,
}

impl Drawings {
    /// A deck is made at `at`: which of those made there in the drawing being made it is, where
    /// a drawing is being made.
    fn made(&mut self, at: &'static Location<'static>) -> Option<u32> {
        if !self.making {
            return None;
        }
        let made = self.made.entry(at).or_default();
        let nth = *made;
        *made += 1;
        Some(nth)
    }

    /// The deck made at `at`, the `nth` there, keeps its parts `kept` in the drawing being made.
    fn seen(&mut self, at: &'static Location<'static>, nth: u32, kept: &[Rc<str>]) {
        let now = self.drawing;
        for key in kept {
            if let Some(kept) = self.kept.get_mut(&(at, nth, Rc::clone(key))) {
                kept.seen = now;
            }
        }
    }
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
        drawings.drawing += 1;
        drawings.made.clear();
    });
    // Not borrowed while the program draws: its drawing calls `deck`.
    let drawn = draw();
    let told = DRAWINGS.with_borrow_mut(|drawings| {
        drawings.making = false;
        mem::swap(&mut drawings.before, &mut drawings.now);
        let now = drawings.drawing;
        drawings.kept.retain(|_, kept| kept.seen == now);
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
    crate::windows::xaml::deck::gone();
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::panic::Location;

    use crate::logic::{GivenTo, GivenTwice, Slip};
    use windows_reactor::{Button, StackPanel, TextBlock, View};

    use super::{Deck, Part, deck, drawing};
    use crate::windows::host::{apart, drawn};
    use crate::windows::{Messages, Nameable as _, Window, keys, named, slips};

    thread_local! {
        /// How many times this thread's cases have drawn the visit.
        static VISITS: Cell<u32> = const { Cell::new(0) };
        /// How many times this thread's cases have drawn the part inside the visit.
        static INSIDE: Cell<u32> = const { Cell::new(0) };
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Spot {
        Words,
        Mark,
        Nowhere,
    }

    /// A visit, drawn from what she wrote in it.
    fn visit(words: u32, _: &Messages<()>) -> View {
        VISITS.set(VISITS.get() + 1);
        StackPanel::new()
            .children(vec![
                Button::new().content(words.to_string()).named(Spot::Words),
                Button::new().content("Mark finished").named(Spot::Mark),
            ])
            .into()
    }

    /// The day and a visit kept from its input, `front` in front.
    fn day(front: &str, words: u32, messages: &Messages<()>) -> Deck {
        deck(
            front,
            [
                Part::new("day", TextBlock::new().text("day")),
                Part::of("visit", words, messages, |&words, messages| {
                    visit(words, messages)
                }),
            ],
        )
    }

    /// How many times the visit is drawn in one drawing of `day`.
    fn visits(front: &str, words: u32, messages: &Messages<()>) -> u32 {
        let before = VISITS.get();
        let _ = drawn(|| day(front, words, messages));
        VISITS.get() - before
    }

    #[test]
    fn a_part_out_of_sight_is_drawn_again_only_where_its_input_changed() {
        let messages = Messages::windowless();
        apart(|| {
            assert_eq!(
                visits("day", 1, &messages),
                1,
                "not drawn at its first drawing"
            );
            assert_eq!(
                visits("day", 1, &messages),
                0,
                "drawn again out of sight with its input unchanged"
            );
            assert_eq!(
                visits("day", 2, &messages),
                1,
                "kept out of sight with its input changed"
            );
            assert_eq!(visits("visit", 2, &messages), 1, "not drawn in front");
            assert_eq!(
                visits("visit", 2, &messages),
                1,
                "kept in front with its input unchanged"
            );
            assert_eq!(
                visits("day", 2, &messages),
                1,
                "kept from its drawing in front at its first drawing out of sight"
            );
            assert_eq!(
                visits("day", 2, &messages),
                0,
                "drawn again out of sight after its first drawing there"
            );
        });
    }

    /// The window: the day in front and the visit out of sight, kept from its input or drawn by
    /// the program, then a press given the name `outside` where there is one.
    fn window(kept: bool, outside: Option<Spot>, messages: &Messages<()>) -> View {
        let visit = if kept {
            Part::of("visit", 1, messages, |&words, messages| {
                visit(words, messages)
            })
        } else {
            Part::new("visit", visit(1, messages))
        };
        let deck = deck(
            "day",
            [Part::new("day", TextBlock::new().text("day")), visit],
        );
        let press = Button::new().content("Outside");
        let press = match outside {
            Some(name) => press.named(name),
            None => press.into(),
        };
        StackPanel::new().children(vec![deck.into(), press]).into()
    }

    #[test]
    fn a_part_kept_out_of_sight_is_told_what_drawing_it_tells() {
        let messages = Messages::windowless();
        let asked = Location::caller();
        // Each drawing: the name given outside the deck, and the ask the drawing follows.
        let walk = [
            (None, None),
            (Some(Spot::Mark), Some(Spot::Words)),
            (Some(Spot::Mark), Some(Spot::Nowhere)),
        ];
        let told = |kept: bool| -> Vec<Vec<Slip>> {
            apart(|| {
                walk.iter()
                    .map(|&(outside, ask)| {
                        if let Some(ask) = ask {
                            named::ask_at(ask, asked);
                        }
                        drawn(|| window(kept, outside, &messages)).slips
                    })
                    .collect()
            })
        };
        let before = VISITS.get();
        let kept = told(true);
        assert_eq!(
            VISITS.get() - before,
            1,
            "the visit was drawn again: the case kept nothing"
        );
        let made = told(false);
        assert!(
            made[1]
                .iter()
                .any(|slip| matches!(slip, Slip::GivenTwice(_)))
                && made[2]
                    .iter()
                    .any(|slip| matches!(slip, Slip::AskedNotDrawn(_))),
            "the drawn walk tells no name twice and no ask drawn nowhere: {made:?}"
        );
        assert_eq!(
            kept, made,
            "the kept visit is told otherwise than the drawn one"
        );
    }

    /// What the visit holds: the part in front, and one kept from an input that never changes.
    fn inside(messages: &Messages<()>) -> View {
        deck(
            "words",
            [
                Part::new("words", TextBlock::new().text("words")),
                Part::of("history", (), messages, |(), messages| history(messages)),
            ],
        )
        .into()
    }

    fn history(_: &Messages<()>) -> View {
        INSIDE.set(INSIDE.get() + 1);
        TextBlock::new().text("history").into()
    }

    #[test]
    fn a_deck_inside_a_part_kept_keeps_its_own_parts() {
        let messages = Messages::windowless();
        apart(|| {
            let draw = |visit: u32| {
                let _ = drawn(|| {
                    deck(
                        "day",
                        [
                            Part::new("day", TextBlock::new().text("day")),
                            Part::of("visit", visit, &messages, |_, messages| inside(messages)),
                        ],
                    )
                });
            };
            let before = INSIDE.get();
            draw(1);
            // The visit is kept, and with it the history inside it.
            draw(1);
            // The visit is drawn again; the history inside it, unchanged, is kept.
            draw(2);
            assert_eq!(
                INSIDE.get() - before,
                1,
                "a part kept inside a part kept was drawn again"
            );
        });
    }

    #[test]
    fn slips_draws_every_part() {
        let view = |(): &(), messages: &Messages<()>| Window::new(day("day", 1, messages));
        let before = VISITS.get();
        let _ = slips(&(), view);
        let _ = slips(&(), view);
        assert_eq!(VISITS.get() - before, 2, "slips kept a part it drew before");
    }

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
        let kept: Vec<(&str, &View)> = shown
            .parts
            .iter()
            .map(|part| (&*part.key, &part.view))
            .collect();
        assert_eq!(kept.len(), 2, "the second part keyed day was not left out");
        assert_eq!(
            kept[0].1,
            &View::from(TextBlock::new().text("first")),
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
