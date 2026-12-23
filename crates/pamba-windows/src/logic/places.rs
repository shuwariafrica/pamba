use std::any::{Any, TypeId};
use std::borrow::Borrow;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::panic::Location;
use std::rc::Rc;

/// A name of any type, compared and hashed with its type.
trait Name: Any {
    fn is(&self, other: &dyn Any) -> bool;
    fn hashed(&self, state: &mut dyn Hasher);
    fn as_any(&self) -> &dyn Any;
}

impl<K: Hash + Eq + 'static> Name for K {
    fn is(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>().is_some_and(|other| self == other)
    }

    fn hashed(&self, mut state: &mut dyn Hasher) {
        TypeId::of::<K>().hash(&mut state);
        self.hash(&mut state);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A name an ask is made with: one that can also be written out for a developer.
trait Written: Name {
    fn write(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl<K: Hash + Eq + fmt::Debug + 'static> Written for K {
    fn write(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, formatter)
    }
}

/// A kept name, written as its `Debug` writes it.
struct Shown<'a>(&'a dyn Written);

impl fmt::Debug for Shown<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write(formatter)
    }
}

/// The name a program asked a place by, kept for whoever is told how the ask ended.
///
/// It is the program's own value, read back in its own type with [`name`](Self::name), and its
/// `Debug` writes what the name's own `Debug` writes, for a log. A clone is the same ask's name:
/// [`is`](Self::is) tells it from another ask made with an equal name.
///
/// ```
/// use pamba_windows::logic::Places;
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     HandedOver,
/// }
///
/// let mut places = Places::<()>::new();
/// places.ask(Place::HandedOver);
/// let Some(asked) = places.asked().cloned() else {
///     unreachable!("an ask waits for its drawing");
/// };
/// assert_eq!(asked.name::<Place>(), Some(&Place::HandedOver));
/// assert_eq!(asked.name::<&str>(), None);
/// assert_eq!(format!("{asked:?}"), "HandedOver");
/// ```
#[derive(Clone)]
pub struct Asked(Rc<dyn Written>);

impl Asked {
    /// The name, where it is of type `K`; none where the ask was made with a name of another type.
    #[must_use]
    pub fn name<K: 'static>(&self) -> Option<&K> {
        let name: &dyn Name = &*self.0;
        name.as_any().downcast_ref::<K>()
    }

    /// Whether `other` is this same ask's name, and not another ask's.
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    fn found(&self) -> &dyn Name {
        &*self.0
    }
}

impl fmt::Debug for Asked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write(formatter)
    }
}

impl PartialEq for dyn Name {
    fn eq(&self, other: &Self) -> bool {
        self.is(other.as_any())
    }
}

impl Eq for dyn Name {}

impl Hash for dyn Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hashed(state);
    }
}

/// A name that is kept. It is compared and hashed as the name inside it, so that a name is found
/// by a borrow of it, with nothing allocated.
struct Kept(Rc<dyn Name>);

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        let (this, that): (&dyn Name, &dyn Name) = (&*self.0, &*other.0);
        this == that
    }
}

impl Eq for Kept {}

impl Hash for Kept {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (*self.0).hash(state);
    }
}

impl Borrow<dyn Name> for Kept {
    fn borrow(&self) -> &dyn Name {
        &*self.0
    }
}

/// What the drawings give one name: a control, a place, or both.
struct Held<R> {
    /// The name, to be written where a slip says which control or place it is about.
    name: Rc<dyn Written>,
    control: Option<Given<R>>,
    place: Option<Given<R>>,
}

struct Given<R> {
    reference: R,
    /// The drawing that last gave the name to this kind of thing.
    drawn: u64,
    /// Where that drawing first gave it.
    at: &'static Location<'static>,
    /// How many things of this kind that drawing gave it to.
    times: u32,
    /// The last drawing that gave it to more than one.
    twice: Option<u64>,
    /// Where, among what the drawing being made tells, this name's telling stands.
    told: Option<usize>,
}

impl<R> Given<R> {
    /// A name's first giving, by the drawing `drawn`.
    fn first(reference: R, drawn: u64, at: &'static Location<'static>) -> Self {
        Self {
            reference,
            drawn,
            at,
            times: 1,
            twice: None,
            told: None,
        }
    }
}

/// A name a drawing gave a control or a place, with the reference it gave: what a drawer keeps of
/// a part of its drawing it does not make anew, to give the part's names again in a later drawing
/// with [`give_again`](Places::give_again), as if the part had been made.
#[derive(Clone)]
pub struct Giving<R> {
    name: Rc<dyn Written>,
    kind: Kind,
    at: &'static Location<'static>,
    reference: R,
}

impl<R> fmt::Debug for Giving<R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Giving")
            .field("name", &Shown(&*self.name))
            .field("to", &self.kind.given_to())
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

/// A name being given: the program's own value, or one a [`Giving`] kept.
enum Source<K> {
    Owned(K),
    Shared(Rc<dyn Written>),
}

impl<K: Hash + Eq + fmt::Debug + 'static> Source<K> {
    fn borrowed(&self) -> &dyn Name {
        match self {
            Self::Owned(name) => name,
            Self::Shared(name) => &**name,
        }
    }

    fn written(&self) -> String {
        match self {
            Self::Owned(name) => format!("{name:?}"),
            Self::Shared(name) => format!("{:?}", Shown(&**name)),
        }
    }

    fn kept(self) -> Rc<dyn Written> {
        match self {
            Self::Owned(name) => Rc::new(name),
            Self::Shared(name) => name,
        }
    }
}

/// What `Places` keeps a name for.
#[derive(Clone, Copy)]
enum Kind {
    Control,
    Place,
}

impl Kind {
    const fn given_to(self) -> GivenTo {
        match self {
            Self::Control => GivenTo::Control,
            Self::Place => GivenTo::Place,
        }
    }
}

impl<R> Held<R> {
    fn kind(&mut self, kind: Kind) -> &mut Option<Given<R>> {
        match kind {
            Kind::Control => &mut self.control,
            Kind::Place => &mut self.place,
        }
    }
}

/// What a drawing gives a name or a key to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GivenTo {
    /// A control, which an ask reaches itself.
    Control,
    /// A place round a part of what is drawn, which the platform passes an ask on from.
    Place,
    /// A child of an element, among its other children: each is drawn, the later ones under a
    /// key of the drawer's making.
    Child,
    /// An item of a menu, its submenus' items included: the later ones are left out, with
    /// whatever stands beneath them.
    MenuItem,
    /// A part of a deck, among its other parts: the later ones are left out.
    Part,
    /// An act of a row of acts, its menu's acts included, known by its words: the later ones are
    /// left out.
    Act,
    /// The foremost mark, given to more than one act of one row: the later ones are drawn plain.
    Foremost,
}

/// A name one drawing gave to more than one control or place, a key it gave to more than one
/// child of an element or item of a menu, words it gave to more than one act of a row, or the
/// foremost mark it gave to more than one act of a row.
///
/// The first of them keeps the name, the key, the words or the mark, and nothing asked of a name
/// reaches the others.
/// A drawer gets one of these from [`Places::end`], or makes one for a key, and tells its
/// program, since the program's drawing is what gave it twice.
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::{GivenTo, Places, Slip};
///
/// let mut places = Places::new();
/// places.begin();
/// let (first, again) = (Location::caller(), Location::caller());
/// let pay = places.named("pay", first, || "the press that pays");
/// let other = places.named("pay", again, || "a second press");
/// let told = places.end();
/// // Each takes a reference of its own, and an ask of the name reaches the first.
/// assert_eq!((pay, other), ("the press that pays", "a second press"));
/// let [Slip::GivenTwice(told)] = told.as_slice() else {
///     unreachable!("one name was given twice, and nothing else slipped");
/// };
/// assert_eq!((told.name.as_str(), told.to, told.times), ("\"pay\"", GivenTo::Control, 2));
/// assert_eq!((told.first, told.again), (first, again));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenTwice {
    /// The name, as its `Debug` writes it; for a key, as the drawer says.
    pub name: String,
    /// What the drawing gave it to.
    pub to: GivenTo,
    /// How many of them the drawing gave it to.
    pub times: u32,
    /// Where the drawing first gave it: what was given it there keeps the name.
    pub first: &'static Location<'static>,
    /// Where the drawing gave it the second time: for a key, where it gave them all, as
    /// `first` is.
    pub again: &'static Location<'static>,
}

impl fmt::Display for GivenTwice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (given, things, others) = match self.to {
            GivenTo::Control => ("name", "controls", ""),
            GivenTo::Place => ("name", "places", ""),
            GivenTo::Child => (
                "key",
                "children of one element",
                ", and the others are drawn",
            ),
            GivenTo::MenuItem => ("key", "items of one menu", ", and the others are left out"),
            GivenTo::Part => ("key", "parts of one deck", ", and the others are left out"),
            GivenTo::Act => ("words", "acts of one row", ", and the others are left out"),
            GivenTo::Foremost => (
                "mark",
                "acts of one row",
                ", and the others are drawn plain",
            ),
        };
        write!(
            formatter,
            "one drawing gave the {given} {} to {} {things}",
            self.name, self.times
        )?;
        if self.first == self.again {
            write!(formatter, " at {}", self.first)?;
        } else {
            write!(
                formatter,
                ", first at {} and again at {}",
                self.first, self.again
            )?;
        }
        write!(formatter, ": the first keeps it{others}")
    }
}

/// A key a drawing put in front of a deck that none of the deck's parts was given. Nothing of the
/// deck is shown, rather than a part the program did not name: a tab or a list beside the deck,
/// drawn from the same data, would name one part while the deck showed another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontNotGiven {
    /// The key put in front, as the drawer says it.
    pub front: String,
    /// Where the drawing made the deck.
    pub at: &'static Location<'static>,
}

impl fmt::Display for FrontNotGiven {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "one drawing put the key {} in front of a deck at {}, and none of its parts was given it: nothing of the deck is shown",
            self.front, self.at
        )
    }
}

/// A place a step asked for that the drawing following the ask gave to no control and no place:
/// the ask comes to nothing. The drawer still does what it does for an ask that comes to nothing,
/// and the program is told, since its step asked for what its drawing does not draw.
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::{Places, Slip};
///
/// let mut places = Places::new();
/// let asked = Location::caller();
/// places.ask_at("receipt", asked);
/// places.begin();
/// let _ = places.named("pay", Location::caller(), || "the press that pays");
/// let told = places.end();
/// let [Slip::AskedNotDrawn(missed)] = told.as_slice() else {
///     unreachable!("the ask's name was given to nothing");
/// };
/// assert_eq!((missed.name.as_str(), missed.at), ("\"receipt\"", asked));
/// assert_eq!(places.take_asked(), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedNotDrawn {
    /// The name asked for, as its `Debug` writes it.
    pub name: String,
    /// Where the program asked for it.
    pub at: &'static Location<'static>,
}

impl fmt::Display for AskedNotDrawn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a step asked at {} for {}, and the drawing that followed gave that name to no control and no place: the ask came to nothing",
            self.at, self.name
        )
    }
}

/// A place a step asked for that the drawing following the ask draws so that it cannot take the
/// keyboard: the drawing, not the moment, is at fault, and a person's keys would wait on it. The
/// drawer still carries the ask out, and the program is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedCannotTake {
    /// The name asked for, as its `Debug` writes it.
    pub name: String,
    /// Where the program asked for it.
    pub at: &'static Location<'static>,
    /// Why what the drawing gave the name cannot take the keyboard.
    pub why: CannotTake,
}

/// Why what a drawing gives an asked name cannot take the keyboard, as the drawing declares it.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CannotTake {
    /// It is declared not enabled, or stands inside a control that is, where `at` says.
    Disabled {
        /// Where in the drawing the control declared not enabled stands.
        at: String,
    },
    /// It stands where nothing is in sight, inside what `at` says: a collapsed or closed thing,
    /// or an item not shown.
    OutOfSight {
        /// Where in the drawing the thing that keeps it out of sight stands.
        at: String,
    },
    /// It takes the keyboard only through what it holds, as a place does, and nothing inside it
    /// takes the keyboard.
    NothingInside,
}

impl fmt::Display for AskedCannotTake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a step asked at {} for {}, and the drawing that followed draws it so that it cannot take the keyboard: ",
            self.at, self.name
        )?;
        match &self.why {
            CannotTake::Disabled { at } => write!(formatter, "it is not enabled, by {at}"),
            CannotTake::OutOfSight { at } => write!(formatter, "it is out of sight inside {at}"),
            CannotTake::NothingInside => {
                formatter.write_str("nothing inside it takes the keyboard")
            }
        }
    }
}

/// A beginning a window or a part of one was given by a name, taken at a moment when no drawing
/// gives that name where it may begin: to no control and no place, or, for a part, to none inside
/// that part. The keyboard goes where it goes without a beginning, and the program is told, since
/// its drawing names a beginning it does not draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeginningNotDrawn {
    /// The name the beginning was given, as its `Debug` writes it.
    pub name: String,
    /// Where the program's drawing gave it.
    pub at: &'static Location<'static>,
}

impl fmt::Display for BeginningNotDrawn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the beginning given at {} names {}, which nothing drawn where it may begin holds: the keyboard went where it goes without one",
            self.at, self.name
        )
    }
}

/// A value a drawing gave that the platform takes no such value for: outside the range its
/// property takes, or refused by the platform when written. It is not drawn, and the property
/// keeps what it held before, its default where nothing was given to it.
///
/// ```
/// use pamba_windows::logic::Refused;
///
/// let refused = Refused {
///     element: "Grid".to_owned(),
///     property: "Width".to_owned(),
///     value: "-8".to_owned(),
///     why: "it must be finite and at least 0, or NaN for Auto".to_owned(),
///     at: "Border.Content / Grid".to_owned(),
/// };
/// assert_eq!(
///     refused.to_string(),
///     "the drawing gave Grid Width -8 (at Border.Content / Grid), which is not drawn: it must be finite and at least 0, or NaN for Auto"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// What the value was given to: an element's kind, such as `Grid`, or `Window`.
    pub element: String,
    /// The property, such as `Width`.
    pub property: String,
    /// The value as given, such as `-8`.
    pub value: String,
    /// The platform's reason, as a clause.
    pub why: String,
    /// Where in the drawing the element stands, from the drawing's root; empty where the platform
    /// told it while writing the drawing, which knows the element and not its place.
    pub at: String,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the drawing gave {} {} {}",
            self.element, self.property, self.value
        )?;
        if !self.at.is_empty() {
            write!(formatter, " (at {})", self.at)?;
        }
        write!(formatter, ", which is not drawn: {}", self.why)
    }
}

/// A control drawn with no name a screen reader can say, where a person reaches it: one she acts
/// on or reads as an item, or one that takes the keyboard, standing in sight or scrolled out of it,
/// enabled or not. A screen reader says only its kind, as "button" or "edit", and she cannot tell
/// what it is for. A name made only of spaces, or only of the private-use characters an icon font
/// draws its glyphs with, is no name.
///
/// ```
/// use pamba_windows::logic::{Nameless, Within};
///
/// let nameless = Nameless {
///     control: "TextBox".to_owned(),
///     at: "Border.Content / TextBox".to_owned(),
///     within: Some(Within::Said("Count the drawer".to_owned())),
/// };
/// assert_eq!(
///     nameless.to_string(),
///     "the drawing draws a TextBox inside \"Count the drawer\" (at Border.Content / TextBox) with no name a screen reader can say: she hears only its kind"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nameless {
    /// The control's kind, such as `TextBox`, and the name the program gave it, as its `Debug`
    /// writes it, where it gave one: `TextBox Amount`.
    pub control: String,
    /// Where in the drawing the control stands, from the drawing's root.
    pub at: String,
    /// The nearest control or region around it that has a name; none where nothing around it has.
    pub within: Option<Within>,
}

/// What the control a [`Nameless`] is about stands within: the nearest control or region around it
/// that has a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Within {
    /// The name a screen reader says for it.
    Said(String),
    /// The name the program gave it, as its `Debug` writes it, where a screen reader says none.
    Named(String),
}

impl fmt::Display for Nameless {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the drawing draws a {}", self.control)?;
        match &self.within {
            Some(Within::Said(said)) => write!(formatter, " inside {said:?}")?,
            Some(Within::Named(named)) => write!(formatter, " inside the control named {named}")?,
            None => {}
        }
        write!(
            formatter,
            " (at {}) with no name a screen reader can say: she hears only its kind",
            self.at
        )
    }
}

/// A letter the program named for a control's access key that another control of its scope
/// holds: the first in reading order, or one that stood with it before. The control takes another
/// letter, from its words, and a person who acts on the letter without looking reaches the first.
///
/// ```
/// use pamba_windows::logic::AccessKeyTaken;
///
/// let taken = AccessKeyTaken {
///     letter: 'K',
///     control: "Button".to_owned(),
///     at: "StackPanel / StackPanel.Children[3] / Button".to_owned(),
/// };
/// assert_eq!(
///     taken.to_string(),
///     "the drawing names the access key K for a Button (at StackPanel / StackPanel.Children[3] / Button), which another control there names first"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessKeyTaken {
    /// The letter the program named, in upper case.
    pub letter: char,
    /// The control: its words where a window tells it, its kind where a drawing is read.
    pub control: String,
    /// Where in the drawing the control stands, from the drawing's root; empty where a window
    /// tells it, which knows the control and not its place.
    pub at: String,
}

impl fmt::Display for AccessKeyTaken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.at.is_empty() {
            write!(
                formatter,
                "the drawing names the access key {} for {:?}",
                self.letter, self.control
            )?;
        } else {
            write!(
                formatter,
                "the drawing names the access key {} for a {} (at {})",
                self.letter, self.control, self.at
            )?;
        }
        write!(formatter, ", which another control there names first")
    }
}

/// A slip in a program's drawing, which the places found and did not let end the program.
///
/// A drawer gets these from [`Places::end`] and tells its program of each once the drawing
/// stands. `Display` gives the line for a program's log: the kind's own sentence.
///
/// More kinds are added as the loop learns to find them. A program that treats one kind apart
/// names it in a `match` and takes every other kind together, so a kind a later release finds
/// reaches the program's log with no change to the program.
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::{Places, Slip};
///
/// let mut places = Places::new();
/// places.begin();
/// let _ = places.named("pay", Location::caller(), || 1);
/// let _ = places.named("pay", Location::caller(), || 2);
/// let slips = places.end();
///
/// // Every slip goes to the log.
/// let mut log = Vec::new();
/// for slip in &slips {
///     log.push(format!("the window: {slip}"));
/// }
/// assert!(log[0].starts_with("the window: one drawing gave the name \"pay\" to 2 controls"));
///
/// // Names given twice are kept apart; every other slip goes to the log.
/// let (mut twice, mut log) = (Vec::new(), Vec::<String>::new());
/// for slip in slips {
///     match slip {
///         Slip::GivenTwice(given) => twice.push(given.name),
///         other => log.push(other.to_string()),
///     }
/// }
/// assert_eq!(twice, ["\"pay\""]);
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slip {
    /// One name given twice in a drawing: to two controls or two places, or as the key of two
    /// children of one element or two items of one menu.
    GivenTwice(GivenTwice),
    /// A key put in front of a deck that none of its parts was given.
    FrontNotGiven(FrontNotGiven),
    /// A place a step asked for that the drawing following the ask gave to nothing.
    AskedNotDrawn(AskedNotDrawn),
    /// A place a step asked for that the drawing following the ask draws unable to take the
    /// keyboard.
    AskedCannotTake(AskedCannotTake),
    /// A beginning by a name that nothing drawn where it may begin holds, when it was taken.
    BeginningNotDrawn(BeginningNotDrawn),
    /// A value the platform takes no such value for, not drawn.
    Refused(Refused),
    /// A control a person reaches drawn with no name a screen reader can say.
    Nameless(Nameless),
    /// A letter named for a control's access key that another control of its scope holds.
    AccessKeyTaken(AccessKeyTaken),
}

impl fmt::Display for Slip {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GivenTwice(twice) => twice.fmt(formatter),
            Self::FrontNotGiven(front) => front.fmt(formatter),
            Self::AskedNotDrawn(missed) => missed.fmt(formatter),
            Self::AskedCannotTake(unable) => unable.fmt(formatter),
            Self::BeginningNotDrawn(missed) => missed.fmt(formatter),
            Self::Refused(refused) => refused.fmt(formatter),
            Self::Nameless(nameless) => nameless.fmt(formatter),
            Self::AccessKeyTaken(taken) => taken.fmt(formatter),
        }
    }
}

impl From<FrontNotGiven> for Slip {
    fn from(front: FrontNotGiven) -> Self {
        Self::FrontNotGiven(front)
    }
}

impl From<BeginningNotDrawn> for Slip {
    fn from(missed: BeginningNotDrawn) -> Self {
        Self::BeginningNotDrawn(missed)
    }
}

impl From<Refused> for Slip {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

impl From<Nameless> for Slip {
    fn from(nameless: Nameless) -> Self {
        Self::Nameless(nameless)
    }
}

impl From<AccessKeyTaken> for Slip {
    fn from(taken: AccessKeyTaken) -> Self {
        Self::AccessKeyTaken(taken)
    }
}

impl From<AskedNotDrawn> for Slip {
    fn from(missed: AskedNotDrawn) -> Self {
        Self::AskedNotDrawn(missed)
    }
}

impl From<AskedCannotTake> for Slip {
    fn from(unable: AskedCannotTake) -> Self {
        Self::AskedCannotTake(unable)
    }
}

impl From<GivenTwice> for Slip {
    fn from(twice: GivenTwice) -> Self {
        Self::GivenTwice(twice)
    }
}

impl<R: Clone> Held<R> {
    /// What an ask of this name goes to: the control, the more exact of the two, else the place.
    fn asked(&self) -> Option<R> {
        self.control
            .as_ref()
            .or(self.place.as_ref())
            .map(|given| given.reference.clone())
    }
}

/// The places a program names, as one platform's drawer keeps them for a window.
///
/// A program's logic names nothing that is drawn. Where it wants something of a place on the
/// screen - the keyboard to stand there - it asks as an effect, by a name of its own, and the
/// drawing gives that name to what it draws. A drawer keeps here, by name, its platform's
/// reference `R` to each thing a drawing names, the same reference for as long as each drawing
/// names it, and the newest ask until the drawing that follows it stands: that drawing may be the
/// one that first shows the place.
///
/// A drawing gives a name to a control, which an ask reaches itself, or to a place round a part of
/// what is drawn, which the platform passes an ask on from to something inside it. A name may be
/// given to both: each kind keeps its own reference, and an ask goes to the control where the
/// newest drawing gives the name to one, else to the place.
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::Places;
///
/// let mut places = Places::new();
/// places.ask("expiry");
/// places.begin();
/// // The day's control takes no name of its own: the part of the window round it does.
/// let expiry = places.place("expiry", Location::caller(), || "the border");
/// assert!(places.end().is_empty());
/// assert_eq!(places.take_asked(), Some(expiry));
/// ```
///
/// A name is any value that can be compared, hashed and written out for a developer, such as a
/// case of the program's own enum of places. Names of different types are different names.
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::Places;
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     Pay,
/// }
///
/// let mut places = Places::new();
/// // A step's effect asks for the keyboard at the press that pays.
/// places.ask(Place::Pay);
/// // The drawing that follows gives the name to a control, by the platform's reference to it,
/// // and says where the program's drawing gave it.
/// places.begin();
/// let pay = places.named(Place::Pay, Location::caller(), || "the control");
/// // It gave no name twice.
/// assert!(places.end().is_empty());
/// // Once that drawing stands, the ask is carried out on the reference, once.
/// assert_eq!(places.take_asked(), Some(pay));
/// assert_eq!(places.take_asked(), None);
/// ```
///
/// A platform may be unable to carry an ask out at once: the place is drawn, and the platform
/// shows it later, as it shows what a person has just opened, however long that takes on her
/// computer. A drawer on such a platform makes its places [retrying](Self::retrying), and where
/// the platform cannot carry out the ask it took, it retries whenever the platform may have
/// changed what it shows:
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::Places;
///
/// let mut places = Places::retrying();
/// places.ask("the field in what she opened");
/// places.begin();
/// let field = places.named("the field in what she opened", Location::caller(), || "the control");
/// assert!(places.end().is_empty());
/// assert_eq!(places.take_asked(), Some(field));
/// // The platform cannot stand the keyboard there yet: the ask is kept, and once the platform has
/// // laid out what it shows anew it is taken again, by its name in the newest drawing.
/// assert!(places.retry_later());
/// assert_eq!(places.take_retry(), Some(field));
/// ```
pub struct Places<R> {
    held: HashMap<Kept, Held<R>>,
    /// The drawing being made, or the last one made.
    drawing: u64,
    asked: Option<Asked>,
    /// Where the program made the waiting ask, and whether a drawing has judged it yet.
    asked_at: &'static Location<'static>,
    judged: bool,
    asks: u64,
    /// Whether an ask the platform cannot carry out yet is kept to be retried.
    retrying: bool,
    /// The ask last taken, while it may still be retried.
    taken: Option<Taken>,
    /// The names the drawing being made has given twice, where that is news.
    twice: Vec<GivenTwice>,
}

/// An ask that was taken and may still be retried.
struct Taken {
    name: Asked,
    /// Whether a retry waits to be taken.
    waits: bool,
}

impl<R> Places<R> {
    /// No place named, and nothing asked. An ask is carried out once: for a platform whose
    /// places can always take what is asked of them.
    #[must_use]
    pub fn new() -> Self {
        Self::made(false)
    }

    /// No place named, and nothing asked, for a platform that cannot always carry an ask out at
    /// once: an ask it cannot carry out yet is [retried](Self::retry_later) for as long as it
    /// takes. It is done with only once it is carried out, the program asks for another place,
    /// the drawer [gives it up](Self::give_up), or the newest drawing gives its name to nothing.
    #[must_use]
    pub fn retrying() -> Self {
        Self::made(true)
    }

    fn made(retrying: bool) -> Self {
        Self {
            held: HashMap::new(),
            drawing: 0,
            asked: None,
            asked_at: Location::caller(),
            judged: true,
            asks: 0,
            retrying,
            taken: None,
            twice: Vec::new(),
        }
    }

    /// A drawing starts: the names given from here to [`end`](Self::end) are this drawing's.
    pub fn begin(&mut self) {
        self.drawing += 1;
        // A drawing that was begun and never ended tells nothing.
        self.twice.clear();
    }

    /// The reference for the control this drawing calls `name`: the one the drawing before had
    /// for it, or `new`'s where that drawing gave the name to no control. `at` is where the
    /// program's drawing gives the name, which a drawer takes from its own caller.
    ///
    /// A drawing gives one name to one control. Given to a second, the first keeps the name: the
    /// second takes `new`'s reference, which is kept nowhere and which no ask reaches, and
    /// [`end`](Self::end) tells of it.
    pub fn named<K>(
        &mut self,
        name: K,
        at: &'static Location<'static>,
        new: impl FnOnce() -> R,
    ) -> R
    where
        K: Hash + Eq + fmt::Debug + 'static,
        R: Clone,
    {
        self.give(Source::Owned(name), Kind::Control, at, new)
    }

    /// The reference for the place this drawing calls `name`: the one the drawing before had for
    /// it, or `new`'s where that drawing gave the name to no place. `at` is where the program's
    /// drawing gives the name, which a drawer takes from its own caller.
    ///
    /// A drawing gives one name to one place. Given to a second, the first keeps the name: the
    /// second takes `new`'s reference, which is kept nowhere and which no ask reaches, and
    /// [`end`](Self::end) tells of it.
    pub fn place<K>(
        &mut self,
        name: K,
        at: &'static Location<'static>,
        new: impl FnOnce() -> R,
    ) -> R
    where
        K: Hash + Eq + fmt::Debug + 'static,
        R: Clone,
    {
        self.give(Source::Owned(name), Kind::Place, at, new)
    }

    /// As [`named`](Self::named), and what is given, for a drawer to give again with
    /// [`give_again`](Self::give_again) in a drawing that does not make it anew.
    pub fn named_giving<K>(
        &mut self,
        name: K,
        at: &'static Location<'static>,
        new: impl FnOnce() -> R,
    ) -> (R, Giving<R>)
    where
        K: Hash + Eq + fmt::Debug + 'static,
        R: Clone,
    {
        self.giving(Rc::new(name), Kind::Control, at, new)
    }

    /// As [`place`](Self::place), and what is given, for a drawer to give again with
    /// [`give_again`](Self::give_again) in a drawing that does not make it anew.
    pub fn place_giving<K>(
        &mut self,
        name: K,
        at: &'static Location<'static>,
        new: impl FnOnce() -> R,
    ) -> (R, Giving<R>)
    where
        K: Hash + Eq + fmt::Debug + 'static,
        R: Clone,
    {
        self.giving(Rc::new(name), Kind::Place, at, new)
    }

    /// Gives this drawing what `giving` gave in a drawing before, where the program gave it: the
    /// name and its reference stand, and the drawing is told of whatever it would be told of had
    /// the program given the name here, a name given twice among them. Gives the reference the
    /// name stands for in this drawing.
    pub fn give_again(&mut self, giving: &Giving<R>) -> R
    where
        R: Clone,
    {
        self.give::<()>(
            Source::Shared(Rc::clone(&giving.name)),
            giving.kind,
            giving.at,
            || giving.reference.clone(),
        )
    }

    fn giving(
        &mut self,
        name: Rc<dyn Written>,
        kind: Kind,
        at: &'static Location<'static>,
        new: impl FnOnce() -> R,
    ) -> (R, Giving<R>)
    where
        R: Clone,
    {
        let reference = self.give::<()>(Source::Shared(Rc::clone(&name)), kind, at, new);
        let giving = Giving {
            name,
            kind,
            at,
            reference: reference.clone(),
        };
        (reference, giving)
    }

    /// The reference this drawing gives the control or the place called `name`: the drawing
    /// before's, else `new`'s, and `new`'s unkept where this drawing has given it to one already.
    fn give<K>(
        &mut self,
        name: Source<K>,
        kind: Kind,
        at: &'static Location<'static>,
        new: impl FnOnce() -> R,
    ) -> R
    where
        K: Hash + Eq + fmt::Debug + 'static,
        R: Clone,
    {
        let drawing = self.drawing;
        let Some(held) = self.held.get_mut(name.borrowed()) else {
            let reference = new();
            let name = name.kept();
            let mut held = Held {
                name: Rc::clone(&name),
                control: None,
                place: None,
            };
            *held.kind(kind) = Some(Given::first(reference.clone(), drawing, at));
            self.held.insert(Kept(name), held);
            return reference;
        };
        match held.kind(kind) {
            // This drawing has given the name to one such thing already, and that one keeps it.
            Some(given) if given.drawn == drawing => {
                given.times = given.times.saturating_add(1);
                if given.times == 2 {
                    // Told at the first of a run of drawings that give the name twice: a program
                    // that answers the telling draws again, and is not told again for that.
                    let goes_on = given.twice.is_some_and(|last| last + 1 == drawing);
                    given.twice = Some(drawing);
                    if !goes_on {
                        given.told = Some(self.twice.len());
                        self.twice.push(GivenTwice {
                            name: name.written(),
                            to: kind.given_to(),
                            times: 2,
                            first: given.at,
                            again: at,
                        });
                    }
                } else if let Some(told) = given.told.and_then(|told| self.twice.get_mut(told)) {
                    told.times = given.times;
                }
                new()
            }
            Some(given) => {
                given.drawn = drawing;
                given.at = at;
                given.times = 1;
                given.told = None;
                given.reference.clone()
            }
            none => {
                let reference = new();
                *none = Some(Given::first(reference.clone(), drawing, at));
                reference
            }
        }
    }

    /// The reference the drawing being made gives the waiting ask's name, its control's else its
    /// place's, where it is the first drawing to follow the ask: a drawer reads, before it
    /// [ends](Self::end) the drawing, whether what the reference stands for can take the keyboard as
    /// drawn, and tells the program [`cannot_take`](Self::cannot_take)'s slip where it cannot.
    #[must_use]
    pub fn judging(&self) -> Option<R>
    where
        R: Clone,
    {
        if self.judged {
            return None;
        }
        let held = self.held.get(self.asked.as_ref()?.found())?;
        let drawn = |given: &&Given<R>| given.drawn == self.drawing;
        held.control
            .as_ref()
            .filter(drawn)
            .or_else(|| held.place.as_ref().filter(drawn))
            .map(|given| given.reference.clone())
    }

    /// The slip for the waiting ask, whose drawing draws what it names so that it cannot take the
    /// keyboard, for the reason `why`.
    #[must_use]
    pub fn cannot_take(&self, why: CannotTake) -> Option<AskedCannotTake> {
        let asked = self.asked.as_ref()?;
        Some(AskedCannotTake {
            name: format!("{asked:?}"),
            at: self.asked_at,
            why,
        })
    }

    /// The drawing is made: of each name's control and place, the one it did not give is dropped
    /// with its reference, and a name it gave to neither is dropped.
    ///
    /// Gives this drawing's slips: the names it gave to more than one control, or to more than
    /// one place, and the drawing before did not, one for each name and kind at the first drawing
    /// of a run of drawings that do so; and the waiting ask, where this is the first drawing to
    /// follow it and it gave the ask's name to nothing. A drawer tells its program of each.
    #[must_use = "a slip in the drawing is the program's to be told of"]
    pub fn end(&mut self) -> Vec<Slip> {
        let drawing = self.drawing;
        self.held.retain(|_, held| {
            held.control.take_if(|given| given.drawn != drawing);
            held.place.take_if(|given| given.drawn != drawing);
            held.control.is_some() || held.place.is_some()
        });
        let mut slips: Vec<Slip> = std::mem::take(&mut self.twice)
            .into_iter()
            .map(Slip::GivenTwice)
            .collect();
        if !std::mem::replace(&mut self.judged, true)
            && let Some(asked) = &self.asked
            && !self.held.contains_key(asked.found())
        {
            slips.push(Slip::AskedNotDrawn(AskedNotDrawn {
                name: format!("{asked:?}"),
                at: self.asked_at,
            }));
        }
        slips
    }

    /// The program asks for the place called `name`, here. It replaces an ask not yet taken, and
    /// ends the retrying of the ask before it.
    #[track_caller]
    pub fn ask<K: Hash + Eq + fmt::Debug + 'static>(&mut self, name: K) {
        self.ask_at(name, Location::caller());
    }

    /// The program asks for the place called `name` at `at`, which a drawer takes from its own
    /// caller, as for [`named`](Self::named).
    pub fn ask_at<K: Hash + Eq + fmt::Debug + 'static>(
        &mut self,
        name: K,
        at: &'static Location<'static>,
    ) {
        self.asked = Some(Asked(Rc::new(name)));
        self.asked_at = at;
        self.judged = false;
        self.asks += 1;
        self.taken = None;
    }

    /// The name of the ask that waits for the drawing that follows it.
    #[must_use]
    pub fn asked(&self) -> Option<&Asked> {
        self.asked.as_ref()
    }

    /// The name of the ask last taken, while it is not done with: the platform may still retry
    /// it, or has carried it out and been asked nothing since.
    #[must_use]
    pub fn taken(&self) -> Option<&Asked> {
        self.taken.as_ref().map(|taken| &taken.name)
    }

    /// How many asks have been made: it changes exactly when there is a new ask to carry out, so
    /// a drawer that acts once a drawing stands compares it with the count it last acted on.
    #[must_use]
    pub fn asks(&self) -> u64 {
        self.asks
    }

    /// Whether an ask waits for the drawing that follows it.
    #[must_use]
    pub fn is_asked(&self) -> bool {
        self.asked.is_some()
    }

    /// The reference the newest drawing has for `name`: its control's, else its place's; none
    /// where that drawing gave the name to nothing. What a drawer takes a name to, where the name
    /// is not an ask's.
    ///
    /// ```
    /// use std::panic::Location;
    ///
    /// use pamba_windows::logic::Places;
    ///
    /// let mut places = Places::new();
    /// places.begin();
    /// let till = places.place("till", Location::caller(), || "the border");
    /// let pay = places.named("pay", Location::caller(), || "the press");
    /// assert!(places.end().is_empty());
    /// assert_eq!(places.reference(&"pay"), Some(pay));
    /// assert_eq!(places.reference(&"till"), Some(till));
    /// assert_eq!(places.reference(&"receipt"), None);
    /// ```
    #[must_use]
    pub fn reference<K: Hash + Eq + 'static>(&self, name: &K) -> Option<R>
    where
        R: Clone,
    {
        let name: &dyn Name = name;
        self.held.get(name).and_then(Held::asked)
    }

    /// The name, as its `Debug` writes it, that the newest drawing gives the control whose
    /// reference `is` picks; none where it gives that control no name. A drawer reading its
    /// drawing for slips says by it which of the program's controls a slip is about.
    ///
    /// ```
    /// use std::panic::Location;
    ///
    /// use pamba_windows::logic::Places;
    ///
    /// #[derive(Debug, PartialEq, Eq, Hash)]
    /// enum Place {
    ///     Amount,
    /// }
    ///
    /// let mut places = Places::new();
    /// places.begin();
    /// let _ = places.named(Place::Amount, Location::caller(), || 7);
    /// assert!(places.end().is_empty());
    /// assert_eq!(places.name_of(|control| *control == 7).as_deref(), Some("Amount"));
    /// assert_eq!(places.name_of(|control| *control == 8), None);
    /// ```
    #[must_use]
    pub fn name_of(&self, is: impl Fn(&R) -> bool) -> Option<String> {
        self.held
            .values()
            .find(|held| {
                held.control
                    .as_ref()
                    .is_some_and(|given| given.drawn == self.drawing && is(&given.reference))
            })
            .map(|held| format!("{:?}", Shown(&*held.name)))
    }

    /// Takes the newest ask, once the drawing that follows it stands, and gives the reference
    /// that drawing had for its name: its control's, else its place's. Where the drawing gave no
    /// such name the ask comes to nothing: it is taken all the same, and a later drawing does not
    /// bring it back.
    pub fn take_asked(&mut self) -> Option<R>
    where
        R: Clone,
    {
        let asked = self.asked.take()?;
        let reference = self.held.get(asked.found()).and_then(Held::asked);
        self.taken = reference.is_some().then_some(Taken {
            name: asked,
            waits: false,
        });
        reference
    }

    /// The platform could not carry out the ask last taken: what the ask names is drawn, and
    /// cannot take what is asked of it yet. Keeps the ask to be retried and gives `true`; the
    /// drawer [takes it](Self::take_retry) once its platform may have changed what it shows.
    ///
    /// Gives `false` where the ask is done with: these places carry an ask out once, the program
    /// has asked for another place since, or the drawer [gave it up](Self::give_up).
    pub fn retry_later(&mut self) -> bool {
        match &mut self.taken {
            Some(taken) if self.retrying => {
                taken.waits = true;
                true
            }
            _ => {
                self.taken = None;
                false
            }
        }
    }

    /// Takes the retry that waits, once, and gives the reference the newest drawing has for the
    /// ask's name: a drawing made since may have given the name to another thing. Where the
    /// newest drawing gives no such name the ask comes to nothing and is done with.
    pub fn take_retry(&mut self) -> Option<R>
    where
        R: Clone,
    {
        let taken = self.taken.as_mut().filter(|taken| taken.waits)?;
        taken.waits = false;
        let reference = self.held.get(taken.name.found()).and_then(Held::asked);
        if reference.is_none() {
            self.taken = None;
        }
        reference
    }

    /// The drawer gives up the ask that waits for its drawing and the ask last taken: neither is
    /// carried out or retried, and a retry that waits is dropped. A drawer does so where the person
    /// has gone elsewhere by her own hand, since she is no longer where the step left her. Gives
    /// the name of the newest ask given up.
    pub fn give_up(&mut self) -> Option<Asked> {
        let taken = self.taken.take().map(|taken| taken.name);
        self.asked.take().or(taken)
    }
}

impl<R> Default for Places<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R> fmt::Debug for Places<R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Places")
            .field("named", &self.held.len())
            .field("asked", &self.asked.is_some())
            .finish_non_exhaustive()
    }
}

/// What a program asks of the things it names, where every ask is owed an answer.
///
/// [`Places`] keeps the newest ask alone, which is the rule for the keyboard: it stands in one
/// place, and an ask for another replaces it. An act that has an outcome is another kind of ask:
/// a document sent to a printer is printed, or its asker is told that it was not. A drawer keeps
/// such asks here, in the order they were made, until the drawing that follows them stands, since
/// that drawing may be the one that first shows the thing asked of. It then takes each once, with
/// the reference that drawing has for its name, and with none where the drawing gave no such name:
/// the drawer carries the first kind out and tells the asker of the second.
///
/// ```
/// use std::panic::Location;
///
/// use pamba_windows::logic::{Asks, Places};
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// enum Paper {
///     Receipt,
/// }
///
/// let (mut places, mut asks) = (Places::new(), Asks::new());
/// // A step shows the receipt and asks for it to be printed.
/// asks.ask(Paper::Receipt, "print");
/// // The drawing that follows gives the name to what it draws.
/// places.begin();
/// let receipt = places.named(Paper::Receipt, Location::caller(), || "the document");
/// assert!(places.end().is_empty());
/// // Once that drawing stands, the ask is taken with the document it is for, once.
/// assert_eq!(asks.take(&places), [(Some(receipt), "print")]);
/// assert_eq!(asks.take(&places), []);
/// ```
pub struct Asks<A> {
    waiting: Vec<(Kept, A)>,
    made: u64,
}

impl<A> Asks<A> {
    /// Nothing asked.
    #[must_use]
    pub fn new() -> Self {
        Self {
            waiting: Vec::new(),
            made: 0,
        }
    }

    /// The program asks `what` of the thing called `name`. It is kept behind the asks already
    /// waiting, and replaces none of them.
    pub fn ask<K: Hash + Eq + 'static>(&mut self, name: K, what: A) {
        self.waiting.push((Kept(Rc::new(name)), what));
        self.made += 1;
    }

    /// How many asks have been made: it changes exactly when there is a new ask to take, so a
    /// drawer that acts once a drawing stands compares it with the count it last acted on.
    #[must_use]
    pub fn made(&self) -> u64 {
        self.made
    }

    /// Takes every ask that waits, in the order they were made, once the drawing that follows them
    /// stands: each with the reference `places` has for its name, its control's where the drawing
    /// gave the name to a control and to a place, and with none where that drawing gave no such
    /// name. An ask is taken once, whichever it is: a later drawing that gives the name does not
    /// bring it back.
    pub fn take<R: Clone>(&mut self, places: &Places<R>) -> Vec<(Option<R>, A)> {
        std::mem::take(&mut self.waiting)
            .into_iter()
            .map(|(name, what)| (places.held.get(&*name.0).and_then(Held::asked), what))
            .collect()
    }
}

impl<A> Default for Asks<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A> fmt::Debug for Asks<A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Asks")
            .field("waiting", &self.waiting.len())
            .field("made", &self.made)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::Name;

    #[test]
    fn names_that_are_equal_values_of_different_types_are_different_names() {
        let (narrow, wide, again): (&dyn Name, &dyn Name, &dyn Name) = (&1_u32, &1_u64, &1_u32);

        assert!(
            narrow != wide,
            "a u32 and a u64 that are both 1 are one name"
        );
        assert!(
            narrow == again,
            "the same value of the same type is two names"
        );
    }
}
