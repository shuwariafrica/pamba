//! The controls and places a drawing names, and the keyboard stood at one of them.
//!
//! A program's logic names no control: it asks, as an effect, for the keyboard to stand at a place
//! of its own naming. The drawing gives that name to a control, or to a place round a part of the
//! window, and the ask is carried out once the drawing that follows the step stands, since that
//! drawing may be the one that first shows it. Which of a control and a place is asked is the
//! loop's rule, kept by [`Places`]. Asked the keyboard, a place's border passes the ask to the
//! first control inside it that can take it (`microsoft-ui-xaml`, `focusmgr.cpp`,
//! `SetFocusedElement`), so a place reaches a control the reactor gives no reference, such as its
//! date picker. The names are kept for the window that stands on this thread.
//!
//! Windows does not always show a control in the drawing that holds it. What an expander holds
//! stays collapsed until the expander's opening begins, and that is after the expander has
//! told of being opened (`microsoft-ui-xaml`, `Expander.cpp`, `OnIsExpandedPropertyChanged`,
//! and the state `ExpandDown` of `Expander.xaml`). A control that is not shown cannot take the
//! keyboard, and Windows refuses the ask; a slow computer can take seconds to show what she opened.
//! So an ask Windows refuses is made again each time the window's content is laid out anew or a
//! drawing stands, however long that takes, and is given up only when the person moves on by her
//! own hand, by a pointer's press or a key that moves the keyboard, when the program asks for
//! another place, or when the newest drawing gives its name to nothing. A
//! key that types, a key that presses and a key that is nothing by itself give nothing up, since
//! what she types before the keyboard comes is given to the place when it does. A control taking
//! the keyboard gives nothing up either: Windows moves the keyboard by itself too, as it puts it
//! back on a menu's button while the menu closes. How each ask ends is told to whoever the window
//! names, which gives the place what she typed ahead of it.

use std::cell::RefCell;
use std::fmt::Debug;
use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;

use crate::logic::{Asked, AskedCannotTake, CannotTake, Giving, Places, Slip};
use windows_reactor::{ElementRef, View};

use crate::windows::again;

struct Named {
    places: Places<Holder>,
    /// The number of the last mark made.
    last: u64,
    /// Each mark the drawing being made, or the last one made, gives a control, with the
    /// control's reference and what of it the mark holds.
    marked: Vec<Marked>,
    /// Whether a control of the window has held the keyboard yet. Until one has, the window's
    /// content may not be on the screen, and no control of it can take the keyboard.
    taken: bool,
    /// The control of an ask Windows refused before any control had held the keyboard, with the
    /// ask: asked once more when one first does, or when the content has first been shown.
    waits: Option<(ElementRef, Asked)>,
    /// Told how each ask ended.
    ended: Ended,
    /// How many asks had been made at the last drawing.
    drawn_asks: u64,
    /// Where the caret stands once the newest ask brings the keyboard to a field, with that ask.
    caret: Option<(Asked, Caret)>,
    /// Whether Windows has refused the ask last taken while what it names stood able to take the
    /// keyboard.
    refused_able: bool,
}

/// Where the caret stands in a field the program's ask brings the keyboard to, counted in the
/// characters of the field's text: before them all, after them all, or about the characters from
/// `from` to `to`, selected. A count past the text's end is its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caret {
    /// Before the first character.
    Start,
    /// After the last character.
    End,
    /// About the characters from `from` up to `to`, selected, the caret at `to`.
    Selected {
        /// The first character selected.
        from: usize,
        /// The character after the last one selected.
        to: usize,
    },
}

/// What a name stands for: the reference of its control or its place, and the mark the layer
/// gives a control in its automation identifier, the same for a name from drawing to drawing. A
/// place's border carries the place's own.
#[derive(Clone)]
struct Holder {
    reference: ElementRef,
    mark: Option<Rc<str>>,
}

impl Holder {
    /// A control's: a reference, and a mark the layer makes, unlike anything a program writes and
    /// telling nothing of the name, since any process on the desktop reads it.
    fn control(last: &mut u64) -> Self {
        *last += 1;
        Self {
            reference: ElementRef::new(),
            mark: Some(Rc::from(format!("pamba.named.{last}"))),
        }
    }

    /// A place's, or a component's of the layer's own, which carries a tag of its own.
    fn unmarked() -> Self {
        Self {
            reference: ElementRef::new(),
            mark: None,
        }
    }
}

pub(crate) use sealed::Holds;

/// A mark a drawing gives a control.
struct Marked {
    mark: Rc<str>,
    reference: ElementRef,
    holds: Holds,
}

impl Named {
    fn new(ended: Ended) -> Self {
        Self {
            places: Places::retrying(),
            last: 0,
            marked: Vec::new(),
            taken: false,
            waits: None,
            drawn_asks: 0,
            caret: None,
            refused_able: false,
            ended,
        }
    }

    /// The drawing being made gives `holder` to a control that `holds` what its mark says.
    fn marks(&mut self, holder: &Holder, holds: Holds) {
        if let Some(mark) = &holder.mark {
            self.marked.push(Marked {
                mark: Rc::clone(mark),
                reference: holder.reference.clone(),
                holds,
            });
        }
    }
}

/// How an ask ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Came {
    /// It is being carried out now: Windows is asked.
    Carried,
    /// The keyboard came where it sent it.
    Arrived,
    /// It will not be carried out: it was given up, it came to nothing in the drawing that
    /// followed it, or the program asked for another place.
    GivenUp,
    /// It will not be carried out: Windows refused it while what it names stood where it can take
    /// the keyboard ([`crate::windows::xaml::stands_able`]), and again after the next layout.
    Unreached,
}

/// Told how an ask ended.
type Ended = Rc<dyn Fn(&Asked, Came)>;

/// What follows Windows' answer to the keyboard's ask once a drawing stands: taken once.
type Then = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

/// What follows Windows' answer to an ask.
enum Next {
    /// The control is asked once more, now.
    Now(ElementRef, Asked),
    /// The ask is made again once the window has changed what it shows.
    Later,
    /// The window's content is laid out, and the control asked once more, now.
    LaidOut(ElementRef, Asked),
    /// The ask is made again once the window's content has been shown, or a control of it has held
    /// the keyboard, whichever comes first.
    Shown,
}

thread_local! {
    /// The names of the window that stands on this thread; none where no window does.
    static NAMED: RefCell<Option<Named>> = const { RefCell::new(None) };
    /// Of the last drawing made, where it was the first to follow an ask and gave the ask's name:
    /// the reference it gave it, and the slip to tell where what it stands for cannot take the
    /// keyboard as drawn.
    static JUDGED: RefCell<Option<(ElementRef, AskedCannotTake)>> = const { RefCell::new(None) };
}

/// Takes, once, the reference the last drawing gave the ask it was the first to follow, with the
/// slip to tell, its reason given, where what the reference stands for cannot take the keyboard.
pub(crate) fn judged() -> Option<(ElementRef, AskedCannotTake)> {
    JUDGED.take()
}

/// The window stands on this thread, and `ended` is told how each ask ended.
pub(crate) fn stands(ended: impl Fn(&Asked, Came) + 'static) {
    NAMED.with_borrow_mut(|named| {
        *named = Some(Named::new(Rc::new(ended)));
    });
}

/// Tells `asked`'s end, outside any borrow: whoever is told reaches back into the names.
fn tell(ended: Option<(Ended, Asked)>, came: Came) {
    let given_up = matches!(came, Came::GivenUp) && ended.is_some();
    if let Some((ended, asked)) = ended {
        ended(&asked, came);
    }
    if given_up {
        crate::windows::xaml::ask_ended(false);
    }
}

/// The window has gone, and its names with it.
pub(crate) fn gone() {
    NAMED.with_borrow_mut(|named| *named = None);
    crate::windows::choice::gone();
    crate::windows::acts::gone();
}

/// Runs `make` with names of its own, which no window stands for and no ask of which is carried
/// out; the names of a window standing on this thread are as they were once it returns, or once
/// it unwinds.
pub(crate) fn apart<T>(make: impl FnOnce() -> T) -> T {
    struct Restore(Option<Named>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let standing = self.0.take();
            NAMED.with_borrow_mut(|named| *named = standing);
        }
    }
    let _restore = Restore(
        NAMED.with_borrow_mut(|named| named.replace(Named::new(Rc::new(|_: &Asked, _| ())))),
    );
    make()
}

/// Makes one drawing: the names `draw` gives are kept, and those the drawing before gave and this
/// one did not are dropped. Gives what `draw` made, the count of asks made so far, and the slips
/// of the drawing that are news.
pub(crate) fn drawing<T>(draw: impl FnOnce() -> T) -> (T, u64, Vec<Slip>) {
    crate::windows::choice::drawing();
    crate::windows::acts::drawing();
    crate::windows::copies::drawing();
    NAMED.with_borrow_mut(|named| {
        if let Some(named) = named {
            named.places.begin();
            named.marked.clear();
        }
    });
    // Not borrowed while the program draws: its drawing calls `named` and `place`.
    let drawn = draw();
    let (asks, told, asked) = NAMED.with_borrow_mut(|named| {
        named.as_mut().map_or((0, Vec::new(), false), |named| {
            let judging = named.places.judging().map(|holder| holder.reference);
            // The reason is the reader's to give: the slip is made with one in its place.
            let slip = named.places.cannot_take(CannotTake::NothingInside);
            JUDGED.set(judging.zip(slip));
            let told = named.places.end();
            let asks = named.places.asks();
            // An ask given up since it was made, by her own move, has ended: no drawing follows
            // it, and what the drawing takes out of the keyboard's way lands by its own rule.
            let asked =
                asks != std::mem::replace(&mut named.drawn_asks, asks) && named.places.is_asked();
            (asks, told, asked)
        })
    });
    if asked {
        crate::windows::xaml::ask_coming();
    }
    (drawn, asks, told)
}

/// Carries out the newest ask, where one waits for this drawing: the control the drawing gave that
/// name is asked to take the keyboard, else the place. `then` follows Windows' answer to the ask,
/// whichever it is, and follows at once where no ask is made.
pub(crate) fn carry_out(then: impl FnOnce() + 'static) {
    let mut nothing = None;
    let asked = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        let asked = named.places.asked().cloned();
        let Some(control) = named.places.take_asked().map(|holder| holder.reference) else {
            // The drawing gave the name to nothing: the ask came to nothing.
            nothing = asked.map(|asked| (Rc::clone(&named.ended), asked));
            return None;
        };
        let asked = named.places.taken().cloned()?;
        named.refused_able = false;
        Some((control, named.taken, asked, Rc::clone(&named.ended)))
    });
    tell(nothing, Came::GivenUp);
    if let Some((_, _, asked, ended)) = &asked {
        ended(asked, Came::Carried);
    }
    let Some((control, taken, asked, ended)) = asked else {
        then();
        return;
    };
    // Shared with the answer, which the reactor may call more than once and may never call.
    let then: Then = Rc::new(RefCell::new(Some(Box::new(then))));
    let after = Rc::clone(&then);
    let again = control.clone();
    let answering = asked.clone();
    let asking = crate::windows::xaml::seen::asking();
    let queued = request(&control, move |took| {
        asking.answered();
        answered(&again, &answering, taken, took, false);
        let then = after.borrow_mut().take();
        if let Some(then) = then {
            then();
        }
    });
    // Where the control is not on the screen the ask is not even queued, and there is no answer
    // to follow: it will not be carried out.
    if !queued {
        tell(Some((ended, asked)), Came::GivenUp);
        let then = then.borrow_mut().take();
        if let Some(then) = then {
            then();
        }
    }
}

/// Asks `control` for the keyboard, and gives `answer` whether it took it. The keyboard asked of a
/// choice group's place is given by the layer itself, at once ([`crate::windows::xaml::focus_choice`]), as
/// is the keyboard asked of an act's place or a row's menu mark ([`crate::windows::xaml::act_row::focus`]),
/// and so is an ask of a place where the keyboard already stands, which leaves it there; any other
/// ask is the reactor's, whose answer may come later, more than once, or never. Gives whether the
/// ask was made.
pub(crate) fn request(control: &ElementRef, answer: impl Fn(bool) + 'static) -> bool {
    if let Some(tag) = crate::windows::choice::tag_of(control) {
        answer(crate::windows::xaml::focus_choice(&tag));
        return true;
    }
    if let Some((row, target)) = crate::windows::acts::route_of(control) {
        answer(crate::windows::xaml::act_row::focus(&row, &target));
        return true;
    }
    if crate::windows::arrive::tag_of(control)
        .is_some_and(|tag| crate::windows::xaml::keyboard_within(&tag))
    {
        answer(true);
        return true;
    }
    control.request_focus_result(move |result| answer(matches!(result, Ok(true))))
}

/// Windows has answered an ask: the control took the keyboard, or it did not. An ask refused
/// before any control of the window had held the keyboard was made before the window's content
/// could take it: it is made once more when the content can. An ask refused after that names a
/// control Windows does not show yet. Where the content was not `laid` out for the ask, it may be
/// one the drawing mounted with a scrolling area, which holds nothing until laid out: the content
/// is laid out and the ask made again at once, before any frame shows the keyboard elsewhere.
/// Refused after that, it is made again once the window has changed what it shows ([`pause`]).
fn answered(control: &ElementRef, asked: &Asked, taken_when_asked: bool, took: bool, laid: bool) {
    let mut came = None;
    let next = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        // An ask the program has replaced since, or given up, is not this answer's to end.
        let current = named.places.taken().is_some_and(|taken| taken.is(asked));
        if took {
            named.taken = true;
            came = current.then(|| (Rc::clone(&named.ended), Came::Arrived));
            return None;
        }
        if taken_when_asked && !laid {
            return current.then(|| Next::LaidOut(control.clone(), asked.clone()));
        }
        if taken_when_asked {
            // Refused while it stood able, and again after the layout that followed: no wait
            // brings it, and her keys held for it are dropped as the ask is given up.
            if current
                && target_of(named, control)
                    .is_some_and(|tag| crate::windows::xaml::stands_able(&tag))
                && std::mem::replace(&mut named.refused_able, true)
            {
                named.places.give_up();
                came = Some((Rc::clone(&named.ended), Came::Unreached));
                return None;
            }
            let again = named.places.retry_later();
            if !again && current {
                came = Some((Rc::clone(&named.ended), Came::GivenUp));
            }
            return again.then_some(Next::Later);
        }
        if named.places.is_asked() {
            // The program has asked for another place since.
            return None;
        }
        if named.taken {
            return Some(Next::Now(control.clone(), asked.clone()));
        }
        named.waits = Some((control.clone(), asked.clone()));
        Some(Next::Shown)
    });
    if let Some((ended, came)) = came {
        let arrived = matches!(came, Came::Arrived);
        ended(asked, came);
        crate::windows::xaml::ask_ended(arrived);
    }
    match next {
        Some(Next::Now(control, asked)) => ask_again(&control, asked, false),
        Some(Next::LaidOut(control, asked)) => {
            crate::windows::xaml::lay_out();
            ask_again(&control, asked, true);
        }
        Some(Next::Later) => pause(),
        Some(Next::Shown) => crate::windows::xaml::after_frame(shown),
        None => {}
    }
}

/// The window has changed what it shows since an ask or a beginning was refused: the beginning that
/// waits is asked again, and the ask is made again, of the control the newest drawing gives its
/// name, else the place.
pub(crate) fn retry() {
    crate::windows::xaml::beginning_paused();
    let mut nothing = None;
    let retried = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        let asked = named.places.taken().cloned()?;
        let Some(control) = named.places.take_retry().map(|holder| holder.reference) else {
            // The newest drawing gives the name to nothing: the ask came to nothing.
            if named.places.taken().is_none() {
                nothing = Some((Rc::clone(&named.ended), asked));
            }
            return None;
        };
        Some((control, asked))
    });
    tell(nothing, Came::GivenUp);
    if let Some((control, asked)) = retried {
        ask_again(&control, asked, true);
    }
}

/// A control of the window holds the keyboard. The first time, an ask that waited for the
/// window's content is carried out. An ask that is to be made again stays: Windows also moves the
/// keyboard by itself, and only [`by_hand`] gives the ask up.
pub(crate) fn took() {
    NAMED.with_borrow_mut(|named| {
        if let Some(named) = named {
            named.taken = true;
        }
    });
    shown();
}

/// The window's content can take the keyboard: an ask that waited for that is carried out. It may
/// be shown with no control of it holding the keyboard, as where all of it stands in a scrolling
/// area.
fn shown() {
    let waited = NAMED.with_borrow_mut(|named| named.as_mut()?.waits.take());
    if let Some((control, asked)) = waited {
        ask_again(&control, asked, false);
    }
}

/// Asks `control` once more for the ask `asked`, after the window's content could first take the
/// keyboard: a refusal now is of a control Windows does not show yet, and is retried. `laid` says
/// whether the content has been laid out for this ask.
fn ask_again(control: &ElementRef, asked: Asked, laid: bool) {
    let again = control.clone();
    let answering = asked.clone();
    let asking = crate::windows::xaml::seen::asking();
    let queued = request(control, move |took| {
        asking.answered();
        answered(&again, &answering, true, took, laid);
    });
    // Not queued, it is never answered: it will not be carried out.
    if !queued {
        let ended = NAMED.with_borrow(|named| named.as_ref().map(|named| Rc::clone(&named.ended)));
        tell(ended.map(|ended| (ended, asked)), Came::GivenUp);
    }
}

/// The person has moved on by her own hand: a pointer went down, or a key of hers moved the
/// keyboard. The ask that waits for its drawing, and one that was to be made again, are given up,
/// since she has gone on from where the step left her. Gives the name of the newest given up.
pub(crate) fn by_hand() -> Option<Asked> {
    crate::windows::xaml::beginning_by_hand();
    NAMED.with_borrow_mut(|named| named.as_mut()?.places.give_up())
}

/// The tag the window's content finds what `control` refers to by: a named control's mark, else a
/// place's tag.
fn target_of(named: &Named, control: &ElementRef) -> Option<Rc<str>> {
    named
        .marked
        .iter()
        .find(|marked| &marked.reference == control)
        .map(|marked| Rc::clone(&marked.mark))
        .or_else(|| crate::windows::arrive::tag_of(control))
}

/// Whether what `control` refers to stands where it can take the keyboard
/// ([`crate::windows::xaml::stands_able`]).
pub(crate) fn stands_able(control: &ElementRef) -> bool {
    let tag = NAMED.with_borrow(|named| named.as_ref().and_then(|named| target_of(named, control)));
    tag.is_some_and(|tag| crate::windows::xaml::stands_able(&tag))
}

/// Has [`retry`] called once the window's content is next laid out or a drawing next stands,
/// whichever comes first: what Windows did not show yet shows only after one or the other, and a
/// window that changes nothing does no work meanwhile.
pub(crate) fn pause() {
    crate::windows::xaml::retry_when_changed();
}

/// How many asks have been made.
pub(crate) fn asks() -> u64 {
    NAMED.with_borrow(|named| named.as_ref().map_or(0, |named| named.places.asks()))
}

/// The reference the newest drawing has for `name`: its control's, else its place's.
pub(crate) fn reference<K: Hash + Eq + 'static>(name: &K) -> Option<ElementRef> {
    NAMED.with_borrow(|named| {
        named
            .as_ref()?
            .places
            .reference(name)
            .map(|holder| holder.reference)
    })
}

/// The reference of the control the newest drawing gives the mark `mark`, where it gives one, and
/// what of the control the mark holds.
pub(crate) fn marked(mark: &str) -> Option<(ElementRef, Holds)> {
    NAMED.with_borrow(|named| {
        named
            .as_ref()?
            .marked
            .iter()
            .find(|marked| *marked.mark == *mark)
            .map(|marked| (marked.reference.clone(), marked.holds))
    })
}

/// The program's name, as its `Debug` writes it, for the control the newest drawing gives the mark
/// `mark`, where it gives one.
pub(crate) fn name_of(mark: &str) -> Option<String> {
    NAMED.with_borrow(|named| {
        named
            .as_ref()?
            .places
            .name_of(|holder| holder.mark.as_deref() == Some(mark))
    })
}

/// Whether an ask is yet to be carried out: waiting for its drawing, for the window's content to
/// take the keyboard, or for Windows' answer.
pub(crate) fn pending() -> bool {
    NAMED.with_borrow(|named| {
        named.as_ref().is_some_and(|named| {
            named.waits.is_some() || named.places.is_asked() || named.places.taken().is_some()
        })
    })
}

/// The name of the ask that waits for the drawing that follows it.
pub(crate) fn asked() -> Option<Asked> {
    NAMED.with_borrow(|named| named.as_ref()?.places.asked().cloned())
}

/// `control` as the control this drawing calls `name`, named where the program's code says `at`.
pub(crate) fn named_at<K: Hash + Eq + Debug + 'static, C: Nameable>(
    name: K,
    control: C,
    at: &'static Location<'static>,
) -> View {
    let holder = if again::kept() {
        given(
            NAMED.with_borrow_mut(|named| {
                named.as_mut().map(|named| {
                    let last = &mut named.last;
                    let given = named
                        .places
                        .named_giving(name, at, || Holder::control(last));
                    named.marks(&given.0, C::HOLDS);
                    given
                })
            }),
            C::HOLDS,
        )
    } else {
        NAMED.with_borrow_mut(|named| {
            named.as_mut().map(|named| {
                let last = &mut named.last;
                let holder = named.places.named(name, at, || Holder::control(last));
                named.marks(&holder, C::HOLDS);
                holder
            })
        })
    };
    match holder {
        Some(holder) => control.marked(holder.mark.as_deref(), &holder.reference),
        None => control.marked(None, &ElementRef::new()),
    }
}

/// What a name given while a window is being drawn stands for, with what gives it again kept for
/// the part being made, where a mark it carries `holds` what it says.
fn given(given: Option<(Holder, Giving<Holder>)>, holds: Holds) -> Option<Holder> {
    let (holder, giving) = given?;
    again::keep(move || {
        NAMED.with_borrow_mut(|named| {
            if let Some(named) = named {
                let holder = named.places.give_again(&giving);
                named.marks(&holder, holds);
            }
        });
    });
    Some(holder)
}

/// The reference a component of the layer's own carries for the control this drawing calls
/// `name`, given where the program's code says `at`; one that stands for nothing while no window
/// of the program is being drawn.
pub(crate) fn component<K: Hash + Eq + Debug + 'static>(
    name: K,
    at: &'static Location<'static>,
) -> ElementRef {
    let holder = if again::kept() {
        given(
            NAMED.with_borrow_mut(|named| {
                named
                    .as_mut()
                    .map(|named| named.places.named_giving(name, at, Holder::unmarked))
            }),
            Holds::Own,
        )
    } else {
        NAMED.with_borrow_mut(|named| {
            named
                .as_mut()
                .map(|named| named.places.named(name, at, Holder::unmarked))
        })
    };
    holder.map_or_else(ElementRef::new, |holder| holder.reference)
}

/// The reference a place's border carries for the place this drawing calls `name`; one that
/// stands for nothing while no window of the program is being drawn.
#[track_caller]
pub(crate) fn place<K: Hash + Eq + Debug + 'static>(name: K) -> ElementRef {
    place_at(name, Location::caller())
}

/// As [`place`], named where the program's code says `at`.
pub(crate) fn place_at<K: Hash + Eq + Debug + 'static>(
    name: K,
    at: &'static Location<'static>,
) -> ElementRef {
    let holder = if again::kept() {
        given(
            NAMED.with_borrow_mut(|named| {
                named
                    .as_mut()
                    .map(|named| named.places.place_giving(name, at, Holder::unmarked))
            }),
            Holds::Content,
        )
    } else {
        NAMED.with_borrow_mut(|named| {
            named
                .as_mut()
                .map(|named| named.places.place(name, at, Holder::unmarked))
        })
    };
    holder.map_or_else(ElementRef::new, |holder| holder.reference)
}

mod sealed {
    use windows_reactor::{ElementRef, View};

    /// What a marked element holds, which says where the keyboard stands for its mark to count.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Holds {
        /// Its own: what its template draws, a list it opens among them. Its mark counts with the
        /// keyboard anywhere inside it.
        Own,
        /// The program's content, as a border's child or a press's words. Its mark counts with the
        /// keyboard on the element itself alone: a stop the program drew inside it is that stop.
        Content,
    }

    pub trait Sealed {
        /// What of the kind's element its mark holds.
        const HOLDS: Holds;

        /// The control holding `mark` in its automation identifier, where one is given, and
        /// `reference`: the last that is written of it.
        fn marked(self, mark: Option<&str>, reference: &ElementRef) -> View;
    }
}

/// A control a drawing can give a name: each kind the layer beneath gives a reference.
pub trait Nameable: sealed::Sealed + Sized {
    /// The control as the one this drawing calls `name`, for an effect to ask the keyboard of with
    /// [`focus`], drawn where the view given back is placed.
    ///
    /// The name is the program's own: any value that can be compared and hashed, such as a case of
    /// an enum of the places its logic speaks of. The control keeps the name for as long as each
    /// drawing gives it, and where the keyboard stands on it as a drawing makes it anew under the
    /// name, as news that draws its part again does, the keyboard stays on the control the drawing
    /// gives the name.
    ///
    /// This is the last thing written of the control: the view given back takes nothing more, so
    /// the control is made whole first. The layer holds the name in the control's reference and in
    /// its automation identifier, so one the drawing gave the control before is replaced. The
    /// identifier tells nothing of the name, since any program on the desktop can read it.
    ///
    /// Where one drawing gives a name to more than one control, the first in the drawing's order
    /// keeps it and an ask of the name reaches it; each later one has a reference of its own, which
    /// no ask reaches. The drawing's end tells of it once, through the window's
    /// [`on_told`](crate::windows::Window::on_told), and [`slips`](crate::windows::slips) reads it in a case with no
    /// window. The place told is the line of the program's code that called this, so a function of
    /// the program's that calls it for the drawing is `#[track_caller]`, for the place told to be
    /// the drawing's. The same name may also be given to a [`place`](crate::windows::place), and [`focus`]
    /// then asks the control.
    ///
    /// Called while no window of the program is being drawn, it gives the control a reference that
    /// stands for no control, and leaves its automation identifier as it was.
    ///
    /// ```no_run
    /// use pamba_windows::old::Nameable as _;
    /// use pamba_windows::old::ui::Button;
    ///
    /// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    /// enum Place {
    ///     Pay,
    /// }
    ///
    /// // In the drawing: the press the keyboard is asked to stand at.
    /// let pay = Button::new().content("Pay").named(Place::Pay);
    ///
    /// // Where the program's effect is performed.
    /// pamba_windows::old::focus(Place::Pay);
    /// ```
    #[must_use]
    #[track_caller]
    fn named<K: Hash + Eq + Debug + 'static>(self, name: K) -> View {
        named_at(name, self, Location::caller())
    }
}

macro_rules! nameable {
    ($holds:ident: $($kind:ident),+ $(,)?) => {
        $(
            impl sealed::Sealed for windows_reactor::$kind {
                const HOLDS: Holds = Holds::$holds;

                fn marked(self, mark: Option<&str>, reference: &ElementRef) -> View {
                    let control = match mark {
                        Some(mark) => self.automation_id(mark),
                        None => self,
                    };
                    control.element_ref(reference).into()
                }
            }

            impl Nameable for windows_reactor::$kind {}
        )+
    };
}

nameable!(
    Own: AutoSuggestBox,
    ComboBox,
    NumberBox,
    PasswordBox,
    RatingControl,
    RichEditBox,
    Slider,
    TextBox,
    ToggleSwitch,
    WebView2,
);

nameable!(
    Content: Border,
    Button,
    CheckBox,
    Grid,
    HyperlinkButton,
    Image,
    RadioButton,
    ScrollView,
    SwapChainPanel,
    ToggleButton,
);

/// Asks for the keyboard to stand at what the drawing calls `name`: what a program's effect comes
/// to where its logic, having answered something the person did, says where she goes on from.
///
/// Where the drawing gives the name to a control with [`named`](Nameable::named), that control is
/// asked. Where it gives the name to no control and to a [`place`](crate::windows::place), the keyboard goes
/// to the first control inside the place that takes it, in Windows' own order: a place reaches a
/// control the layer gives no reference, such as
/// [`CalendarDatePicker`](crate::windows::ui::CalendarDatePicker), and a part of the window whose first
/// control is the drawing's to decide.
///
/// Called while an effect is performed, on the window's thread. It is carried out once the
/// drawing that follows the step stands, so the control or the place may be one that drawing
/// shows for the first time. An ask made as the program starts, by an effect of its
/// construction, is carried out when the window's content first takes the keyboard. Of several
/// asks in one step the last is carried out. An ask of a place where the keyboard already stands,
/// on whatever inside the place holds it, leaves it there. What a control of the place opens over
/// the window is inside it: a combo box's list, a date picker's calendar, and a flyout attached to
/// a control of the place, as a button's flyout or a context flyout is, while it is open at a
/// control of the place. A flyout shown with no attachment (`ShowAt` alone) holds the keyboard
/// outside every place.
///
/// The control may also be one Windows shows after the step, as it shows what an expander holds
/// once the expander's opening begins, however long that takes on her computer. Windows refuses
/// the keyboard to a control it does not show, so a refused ask is made again each time the
/// window's content is laid out anew or a drawing stands, of what the newest drawing then gives
/// the name. No time gives it up: only the person moving on by her own hand, by a pointer's press
/// or a key that moves the keyboard, as Tab does, a dialog, flyout, menu, tip or list opened over
/// the window taking the keyboard, the program asking for another place, or the newest drawing
/// giving the name to nothing. Windows moving the keyboard between controls of the window by
/// itself gives nothing up. Her move also gives up the ask a press she made before it has yet to
/// make. The window's [`on_told`](crate::windows::Window::on_told) is told
/// [`Waiting`](crate::windows::Told::Waiting) once where the ask still waits two seconds after it was
/// carried out.
///
/// Where what the name stands for is drawn so that it cannot take the keyboard, not enabled, out
/// of sight, or a place holding nothing that takes it, the drawing's slips say so
/// ([`AskedCannotTake`](crate::logic::AskedCannotTake)). Where it stands in the active window, laid out,
/// shown, enabled and a tab stop, and Windows refuses it the keyboard there and again after the
/// next layout, the ask is given up and the window is told
/// [`Unreached`](crate::windows::Told::Unreached).
///
/// What she types after her press and before the keyboard comes where its step asked it reaches no
/// control: the window keeps it, and once the keyboard comes to a text box of one line, or the box
/// of an `AutoSuggestBox`, gives it there at the box's selection, as her typing would. It gives all
/// of it or none. None is given where another field took a character of hers, where a key that
/// edits (Backspace, Delete, a caret key, Escape) stands among what she typed, where what the
/// keyboard came to takes no typing, a `PasswordBox` included, or where the ask is given up. In
/// that time no key of hers presses what holds the keyboard: her Enter waits for the keyboard's
/// coming, and a Space where no field holds the keyboard is kept as typing. An Enter that waited
/// presses nothing. The window's [`on_told`](crate::windows::Window::on_told) is told of it and of
/// every key that did not arrive, as [`Told::Lost`](crate::windows::Told::Lost).
///
/// Where the keyboard comes to a field of one line by this ask, the field's text is selected
/// before anything she typed ahead is given there, and an ask of the field that already holds the
/// keyboard changes nothing. The keyboard's state the layer beneath tells a drawing for such an
/// ask is the program's, whatever state Windows gave the element, so a drawing that draws a mark
/// of its own from that state shows none where Windows shows its own: Windows' mark, which every
/// window of Pamba's shows, is the one to rely on.
///
/// A program moves the keyboard by this function. A move it makes by asking the layer beneath
/// directly, by `ElementRef::request_focus_result`, is one the layer cannot tell from the person's
/// own, so Enter after it within her double-press time presses what it brought under her hand.
///
/// The keyboard stays where it is where no window of the program stands on this thread, where a
/// place holds nothing that takes the keyboard, and while what was asked cannot take it yet. Where the drawing that follows gives the name to nothing, the program is told of it as a
/// slip, [`AskedNotDrawn`](crate::logic::AskedNotDrawn), and the keyboard stays where it is; where that
/// drawing also took out the control that held the keyboard, the keyboard goes where the window
/// [begins](crate::windows::Window::begins_at).
///
/// ```no_run
/// use pamba_windows::old::ui::CalendarDatePicker;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     Expiry,
/// }
///
/// // In the drawing: a day's control, which takes no name of its own, in a place.
/// let expiry = pamba_windows::old::place(Place::Expiry, CalendarDatePicker::new());
///
/// // Where the program's effect is performed: the keyboard goes to the day's control.
/// pamba_windows::old::focus(Place::Expiry);
/// ```
#[track_caller]
pub fn focus<K: Hash + Eq + Debug + 'static>(name: K) {
    ask_at(name, Location::caller());
}

/// The program asks at `at` for the keyboard at the place called `name`.
pub(crate) fn ask_at<K: Hash + Eq + Debug + 'static>(name: K, at: &'static Location<'static>) {
    let replaced = NAMED.with_borrow_mut(|named| {
        let named = named.as_mut()?;
        let before = named
            .places
            .asked()
            .or(named.places.taken())
            .cloned()
            .map(|before| (Rc::clone(&named.ended), before));
        named.places.ask_at(name, at);
        named.waits = None;
        named.caret = None;
        before
    });
    tell(replaced, Came::GivenUp);
}

/// The program asks for the keyboard at the place called `name`, as [`focus`] does, and for the
/// caret to stand at `caret` once the keyboard comes to a field there. A field of one line is
/// then not selected whole. Where the keyboard stands in the field already, or the place holds no
/// field of text, the caret is left where it is.
#[track_caller]
pub fn focus_with<K: Hash + Eq + Debug + 'static>(name: K, caret: Caret) {
    ask_at(name, Location::caller());
    NAMED.with_borrow_mut(|named| {
        if let Some(named) = named.as_mut() {
            named.caret = named.places.asked().cloned().map(|asked| (asked, caret));
        }
    });
}

/// The size a part of the window is drawn at, in device-independent pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnSize {
    /// From its left edge to its right.
    pub width: f64,
    /// From its top edge to its foot.
    pub height: f64,
}

/// The size the [`place`](crate::windows::place) or the [`named`](Nameable::named) control the drawing calls
/// `name` is drawn at now, such as a column's as she takes the line beside it, whose drag goes on
/// from there. A field's size holds its header.
///
/// `None` where no drawing on this thread gives the name, where what it names is not on the
/// screen yet, or until a control of the window first takes the keyboard. Read in a pointer's or a
/// key's handler while the event is given, it is the size she sees.
///
/// ```no_run
/// use pamba_windows::old::ui::{Border, PointerEventInfo, RoutedCallback, TextBlock};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     Notes,
/// }
///
/// // In the drawing: the notes, and the line at their foot.
/// let notes = pamba_windows::old::place(Place::Notes, TextBlock::new().text("Allergic to nuts"));
/// let foot = Border::new().on_pointer_pressed(RoutedCallback::new(|_: PointerEventInfo| {
///     let from = pamba_windows::old::drawn_size(&Place::Notes);
///     from.is_some()
/// }));
/// ```
#[must_use]
pub fn drawn_size<K: Hash + Eq + 'static>(name: &K) -> Option<DrawnSize> {
    let control = reference(name)?;
    let tag = NAMED.with_borrow(|named| target_of(named.as_ref()?, &control))?;
    let (width, height) = crate::windows::xaml::laid_size(&tag)?;
    Some(DrawnSize { width, height })
}

/// Where the caret stands once `asked` brings the keyboard to a field, where the program said.
pub(crate) fn caret_for(asked: &Asked) -> Option<Caret> {
    NAMED.with_borrow(|named| {
        named
            .as_ref()?
            .caret
            .as_ref()
            .filter(|(of, _)| of.is(asked))
            .map(|&(_, caret)| caret)
    })
}

#[cfg(test)]
mod tests {
    use std::panic::Location;

    use super::{Caret, ask_at, asked, by_hand, caret_for, drawing, focus_with, gone, stands};

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct Form;

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct Reply;

    #[test]
    fn a_caret_asked_with_the_keyboard_stands_for_that_ask_alone() {
        stands(|_, _| ());
        focus_with(Reply, Caret::End);
        let reply = asked().expect("the ask with a caret was not made");
        assert_eq!(caret_for(&reply), Some(Caret::End));
        ask_at(Form, Location::caller());
        let form = asked().expect("the plain ask was not made");
        assert_eq!(
            caret_for(&form),
            None,
            "a plain ask took the caret of the ask before it"
        );
        assert_eq!(caret_for(&reply), None, "a replaced ask kept its caret");
        gone();
    }

    #[test]
    fn a_drawing_after_an_ask_waits_for_it() {
        stands(|_, _| ());
        ask_at(Form, Location::caller());
        let _ = drawing(|| ());
        assert!(
            crate::windows::xaml::ask_waits(),
            "the drawing after the ask did not wait for it"
        );
        gone();
    }

    #[test]
    fn a_drawing_after_an_ask_given_up_by_her_move_waits_for_nothing() {
        stands(|_, _| ());
        ask_at(Form, Location::caller());
        assert!(by_hand().is_some(), "her move gave up no ask");
        let _ = drawing(|| ());
        assert!(
            !crate::windows::xaml::ask_waits(),
            "the drawing waited for an ask her move had given up"
        );
        gone();
    }
}
