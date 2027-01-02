//! What stands in a window, as a value.
//!
//! A [`View`] is plain data made by a function of the program's state. It names nothing of
//! Windows', so it is built, read and tested wherever the program's rules are. What a person can
//! do to a view is carried in it as the program's own messages: a button holds the message its
//! press sends, a text field the function that makes a message of what she typed.
//!
//! ```
//! use pamba_windows::view::{View, button, column, text};
//!
//! #[derive(Clone, Debug, PartialEq)]
//! enum Message {
//!     Add,
//! }
//!
//! fn counter(count: u32) -> View<Message> {
//!     column((
//!         text(format!("Pressed {count} times")),
//!         button("Press").on_press(Message::Add),
//!     ))
//!     .into()
//! }
//! # let _ = counter(2);
//! ```
//!
//! **Every view takes the same things**, said once in [`Element`]: its size and the room around
//! it, where it stands in the room it is given, the name a screen reader says, a tooltip, a key
//! that tells it from its neighbours between two drawings, and an id by which the program asks
//! the keyboard to it.
//!
//! **Children** are given as one view, a tuple of views, an array, a `Vec`, an `Option`, or any
//! of these inside another: see [`Views`].

use std::any::Any;
use std::fmt::{self, Debug};
use std::hash::{Hash, Hasher};
use std::panic::Location;
use std::rc::Rc;

pub(crate) mod control;
pub(crate) mod flyout;
pub(crate) mod input;
mod keys;
pub(crate) mod layout;
pub(crate) mod list;
pub(crate) mod live;
pub(crate) mod menu;
mod motion;
mod paint;
mod path;
pub(crate) mod plan;
pub(crate) mod scene;
pub(crate) mod shape;
pub(crate) mod show;
mod split;
pub(crate) mod surface;
pub(crate) mod table;
pub(crate) mod text;

pub use crate::logic::marks::GivesWay;
pub use control::{
    Button, ButtonStyle, SecretField, TextField, button, link, secret_field, text_field,
};
pub use flyout::Flyout;
pub use input::{
    Choice, Date, DateField, NumberField, Slider, Toggle, checkbox, choice, date_field,
    number_field, picker, slider, switch, tabs, toggle_button,
};
pub use keys::{KeyboardKey, Shortcut};
pub use layout::{
    Grid, Layers, Line, Scroll, Spacer, Track, column, grid, layers, row, scroll, spacer,
};
pub use list::{List, Selection, list};
pub use live::{Level, Share, dial, elapsed, figure, level, remaining};
pub use menu::Menu;
pub use motion::{Axis, Ease, Motion, Passage, Transform};
pub use paint::{Color, Gradient, Paint, ThemeColor};
pub use path::{Angle, Path, Sweep};
pub use plan::{Plan, PlanView, plan};
pub use scene::{
    Camera, Framing, Group, Lamp, Lift, Light, Mesh, Scene, SceneView, Solid, Span, Stance, arc,
    ball, block, cone, cylinder, group, lamp, prism, ring, scene, solid,
};
pub use shape::{Cap, Fit, Join, Shape, shape};
pub use show::{
    Badge, Divider, Document, Expander, Icon, Notice, Picture, Progress, Severity, Sign, badge,
    divider, document, expander, icon, notice, picture, progress,
};
pub use split::{Split, split};
pub use surface::{Shadow, Surface, SurfaceView, card, surface};
pub use table::{Column, Sorted, Table, table};
pub use text::{Text, TextStyle, Weight, text};

/// What stands in a window, or in a part of one: see the [module](self).
pub struct View<M> {
    pub(crate) attrs: Attrs<M>,
    pub(crate) kind: Kind<M>,
    pub(crate) place: Place,
    /// Whether it is one of many that a list of views gave, as [`each`] does: its number
    /// among them may be another at the next drawing.
    pub(crate) listed: bool,
}

/// Where a program's drawing wrote a view among the children it was given with: its number at
/// each level it was given in, as `[2, 0]` for the first of a list that is third in a tuple. It
/// is what a child with no [`Key`] is known by from one drawing to the next, so what is absent
/// in one drawing, or a list that grows, moves none of the children written after it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Place(pub(crate) Vec<u32>);

/// Each kind of view, with what only that kind holds.
pub(crate) enum Kind<M> {
    /// Nothing: it is drawn as nothing and takes no room.
    Empty,
    Text(Box<text::TextSpec>),
    Button(Box<control::ButtonSpec<M>>),
    TextField(Box<control::TextFieldSpec<M>>),
    Toggle(Box<input::ToggleSpec<M>>),
    Choice(Box<input::ChoiceSpec<M>>),
    Slider(Box<input::SliderSpec<M>>),
    Date(Box<input::DateSpec<M>>),
    Number(Box<input::NumberSpec<M>>),
    Progress(show::ProgressSpec),
    Level(Box<live::LevelSpec<M>>),
    Icon(Box<show::IconSpec>),
    Divider,
    Badge(u32),
    Picture(Box<show::PictureSpec>),
    Document(Box<show::DocumentSpec<M>>),
    Notice(Box<show::NoticeSpec<M>>),
    Expander(Box<show::ExpanderSpec<M>>),
    Line(Box<layout::LineSpec<M>>),
    Layers(Vec<View<M>>),
    Grid(Box<layout::GridSpec<M>>),
    Scroll(Box<layout::ScrollSpec<M>>),
    List(Box<list::ListSpec<M>>),
    Table(Box<table::TableSpec<M>>),
    Spacer(layout::SpacerSpec),
    Plan(Box<plan::PlanSpec<M>>),
    Scene(Box<scene::SceneSpec<M>>),
    Solid(Box<scene::SolidSpec<M>>),
    Group(Box<scene::GroupSpec<M>>),
    Lamp(Box<scene::LampSpec>),
    Shape(Box<shape::ShapeSpec>),
    Surface(Box<surface::SurfaceSpec<M>>),
    /// A view of a part's own messages, each made a message of the whole's.
    Mapped(Box<dyn Mapped<M>>),
    /// A drawing in the vocabulary this crate had before its own.
    #[cfg(windows)]
    Old(Box<crate::windows::ui::View>),
}

impl<M> View<M> {
    /// A view of `kind` with nothing said of it yet.
    pub(crate) fn of(kind: Kind<M>) -> Self {
        Self {
            attrs: Attrs::default(),
            kind,
            place: Place::default(),
            listed: false,
        }
    }

    /// Nothing: drawn as nothing, taking no room. What a branch of a drawing gives where it has
    /// nothing to show.
    #[must_use]
    pub fn empty() -> Self {
        Self::of(Kind::Empty)
    }

    /// Whether anything of this view answers a pointer: a press, a field, a list, a tip, a
    /// menu, something taken hold of or let go on it. Words, a picture, a shape and a plain
    /// surface answer nothing, and neither does a line or a surface that holds only such.
    ///
    /// What answers nothing stands in nobody's way. Words that lie on a solid of a
    /// [`scene`] let a press through to the solid: the name written on a thing is where a
    /// hand lands first. A view whose inside cannot be seen from here (a part with messages
    /// of its own, a drawing in the older vocabulary) is taken to answer.
    pub(crate) fn answers_a_pointer(&self) -> bool {
        let said = self.attrs.get().is_some_and(|said| {
            said.tooltip.is_some()
                || said.menu.is_some()
                || said.flyout.is_some()
                || said.drag.is_some()
                || said.carried.is_some()
                || said.accepts.is_some()
                || said.files.is_some()
                || said.words_in.is_some()
                || said.pointed.is_some()
        });
        said || match &self.kind {
            Kind::Empty
            | Kind::Icon(_)
            | Kind::Divider
            | Kind::Badge(_)
            | Kind::Picture(_)
            | Kind::Progress(_)
            | Kind::Spacer(_)
            | Kind::Lamp(_)
            | Kind::Shape(_) => false,
            Kind::Text(text) => text.selectable == Some(true),
            Kind::Line(line) => line.children.iter().any(Self::answers_a_pointer),
            Kind::Grid(grid) => grid.children.iter().any(Self::answers_a_pointer),
            Kind::Layers(layers) => layers.iter().any(Self::answers_a_pointer),
            Kind::Surface(surface) => surface.content.answers_a_pointer(),
            _ => true,
        }
    }

    /// This view, with each message it sends made a message of a larger program by `wrap`.
    ///
    /// A part written with messages of its own is drawn by a function that returns
    /// `View<PartMessage>`, and the program that holds the part maps it:
    ///
    /// ```
    /// use pamba_windows::view::{View, button};
    ///
    /// #[derive(Clone)]
    /// enum Clock {
    ///     Reset,
    /// }
    ///
    /// enum Message {
    ///     Clock(Clock),
    /// }
    ///
    /// fn clock() -> View<Clock> {
    ///     button("Reset").on_press(Clock::Reset).into()
    /// }
    ///
    /// fn whole() -> View<Message> {
    ///     clock().map(Message::Clock)
    /// }
    /// # let _ = whole();
    /// ```
    #[must_use]
    pub fn map<N: 'static>(self, wrap: impl Fn(M) -> N + 'static) -> View<N>
    where
        M: 'static,
    {
        View::of(Kind::Mapped(Box::new(Map {
            view: self,
            wrap: Rc::new(wrap),
        })))
    }
}

impl<M> Default for View<M> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<M> Debug for View<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match &self.kind {
            Kind::Empty => "Empty",
            Kind::Text(_) => "Text",
            Kind::Button(_) => "Button",
            Kind::TextField(_) => "TextField",
            Kind::Toggle(_) => "Toggle",
            Kind::Choice(_) => "Choice",
            Kind::Slider(_) => "Slider",
            Kind::Date(_) => "Date",
            Kind::Number(_) => "Number",
            Kind::Progress(_) => "Progress",
            Kind::Level(_) => "Level",
            Kind::Icon(_) => "Icon",
            Kind::Divider => "Divider",
            Kind::Badge(_) => "Badge",
            Kind::Picture(_) => "Picture",
            Kind::Document(_) => "Document",
            Kind::Notice(_) => "Notice",
            Kind::Expander(_) => "Expander",
            Kind::Line(_) => "Line",
            Kind::Layers(_) => "Layers",
            Kind::Grid(_) => "Grid",
            Kind::Scroll(_) => "Scroll",
            Kind::List(_) => "List",
            Kind::Table(_) => "Table",
            Kind::Spacer(_) => "Spacer",
            Kind::Plan(_) => "Plan",
            Kind::Scene(_) => "Scene",
            Kind::Solid(_) => "Solid",
            Kind::Group(_) => "Group",
            Kind::Lamp(_) => "Lamp",
            Kind::Shape(_) => "Shape",
            Kind::Surface(_) => "Surface",
            Kind::Mapped(_) => "Mapped",
            #[cfg(windows)]
            Kind::Old(_) => "Old",
        };
        formatter
            .debug_struct("View")
            .field("kind", &kind)
            .finish_non_exhaustive()
    }
}

/// Words alone are a view: text as [`text`] draws it.
impl<M> From<&str> for View<M> {
    fn from(words: &str) -> Self {
        text(words).into()
    }
}

/// Words alone are a view: text as [`text`] draws it.
impl<M> From<String> for View<M> {
    fn from(words: String) -> Self {
        text(words).into()
    }
}

/// Words alone are a view: text as [`text`] draws it.
impl<M> From<&String> for View<M> {
    fn from(words: &String) -> Self {
        text(words).into()
    }
}

/// A view of a part's messages inside a view of the whole's.
pub(crate) trait Mapped<M> {
    /// Every word the part shows, added to `into`.
    fn words(&self, into: &mut String);

    /// Each thing a person meets in the part, as a thing of the whole's.
    fn walk(&self, at: &crate::outline::At, each: &mut dyn FnMut(crate::outline::Thing<M>))
    where
        M: 'static;

    /// How far forward the part is painted among its neighbours.
    #[cfg(windows)]
    fn forward(&self) -> i32;

    /// The part's view made the engine's, its messages wrapped on their way to `sink`.
    #[cfg(windows)]
    fn lower(
        self: Box<Self>,
        lowering: &crate::windows::lower::Lowering<M>,
    ) -> crate::windows::ui::View;
}

struct Map<N, M> {
    view: View<N>,
    wrap: Rc<dyn Fn(N) -> M>,
}

impl<N: 'static, M: 'static> Mapped<M> for Map<N, M> {
    fn words(&self, into: &mut String) {
        crate::outline::words_of(&self.view, into);
    }

    fn walk(&self, at: &crate::outline::At, each: &mut dyn FnMut(crate::outline::Thing<M>))
    where
        M: 'static,
    {
        crate::outline::walk(&self.view, at, &mut |thing| {
            each(crate::outline::wrapped(thing, &self.wrap));
        });
    }

    #[cfg(windows)]
    fn forward(&self) -> i32 {
        crate::windows::lower::forward(&self.view)
    }

    #[cfg(windows)]
    fn lower(
        self: Box<Self>,
        lowering: &crate::windows::lower::Lowering<M>,
    ) -> crate::windows::ui::View {
        let wrap = self.wrap;
        crate::windows::lower::view(self.view, &lowering.part(move |message| wrap(message)))
    }
}

/// What tells a view from its neighbours between one drawing and the next.
///
/// A child is known by where the drawing writes it among its siblings: an `Option` that is `None`
/// and a list that grows move none of the children written after them. Inside a list the members
/// are told apart by their order, so a list whose members come, go or change order gives each a
/// key, and the control a person is typing in stays the one she is typing in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub(crate) KeyValue);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum KeyValue {
    Number(u64),
    Words(Rc<str>),
}

impl From<u64> for Key {
    fn from(number: u64) -> Self {
        Self(KeyValue::Number(number))
    }
}

impl From<u32> for Key {
    fn from(number: u32) -> Self {
        Self(KeyValue::Number(u64::from(number)))
    }
}

impl From<usize> for Key {
    fn from(number: usize) -> Self {
        Self(KeyValue::Number(number as u64))
    }
}

impl From<&str> for Key {
    fn from(words: &str) -> Self {
        Self(KeyValue::Words(Rc::from(words)))
    }
}

impl From<String> for Key {
    fn from(words: String) -> Self {
        Self(KeyValue::Words(Rc::from(words)))
    }
}

/// The program's own name for a view: any value of the program's that can be compared and
/// hashed. A step asks the keyboard to it, or asks that it be scrolled into sight, and a test
/// finds the view by it.
#[derive(Clone)]
pub struct Id {
    name: Rc<dyn Named>,
    /// Where the program's code gives the name: what the window's log says of a name given twice.
    #[cfg_attr(not(windows), allow(dead_code, reason = "read by the window alone"))]
    at: &'static Location<'static>,
}

trait Named: Debug {
    fn same(&self, other: &dyn Any) -> bool;
    fn hashed(&self, state: &mut dyn Hasher);
    fn any(&self) -> &dyn Any;
}

impl<T: Hash + Eq + Debug + 'static> Named for T {
    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<T>() == Some(self)
    }

    fn hashed(&self, mut state: &mut dyn Hasher) {
        std::any::TypeId::of::<T>().hash(&mut state);
        self.hash(&mut state);
    }

    fn any(&self) -> &dyn Any {
        self
    }
}

impl Id {
    /// The id that is `name`. The id of an id is that id.
    #[track_caller]
    pub fn new<T: Hash + Eq + Debug + 'static>(name: T) -> Self {
        let any: &dyn Any = &name;
        match any.downcast_ref::<Self>() {
            Some(id) => id.clone(),
            None => Self {
                name: Rc::new(name),
                at: Location::caller(),
            },
        }
    }

    /// Whether this is the id made of `name`.
    pub fn is<T: Hash + Eq + Debug + 'static>(&self, name: &T) -> bool {
        self.name.same(name)
    }

    /// Where the program's code gives the name.
    #[cfg(windows)]
    pub(crate) const fn at(&self) -> &'static Location<'static> {
        self.at
    }
}

impl PartialEq for Id {
    fn eq(&self, other: &Self) -> bool {
        self.name.same(other.name.any())
    }
}

impl Eq for Id {}

impl Hash for Id {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hashed(state);
    }
}

impl Debug for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

/// How far a drag has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DragPhase {
    /// She has taken hold.
    Began,
    /// She has moved.
    Moved,
    /// She has let go: what she moved stands where she left it.
    Ended,
    /// Windows took the pointer away before she let go, as when another program came in front:
    /// what she moved goes back where it stood.
    Cancelled,
}

/// A view moved by her hand, as [`on_drag`](Element::on_drag) tells it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    /// How far the drag has come.
    pub phase: DragPhase,
    /// Where in the view she took hold, in effective pixels from its top left corner.
    pub from: (f64, f64),
    /// How far she has moved since she took hold, to the right and down, in effective pixels.
    pub by: (f64, f64),
}

/// Where she let go of what she carried, over a view that [accepts](Element::accepts_at) it.
///
/// Each place is told in the accepting view's own measure, from its top left corner: effective
/// pixels to the right and down for every view, and for a [`plan`] its own units, so an hour
/// and a lane, as the plan stands in view at that moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Landed {
    /// Where the top left corner of what she carried stood as she let go: where a visit that
    /// is carried to another hour now begins.
    pub corner: (f64, f64),
    /// Where her pointer stood as she let go.
    pub pointer: (f64, f64),
}

impl Landed {
    /// She let go with the carried thing's corner at `(across, down)` and her pointer on that
    /// corner: what a case gives [`Tester::carry_to`](crate::test::Tester::carry_to).
    #[must_use]
    pub const fn at(across: f64, down: f64) -> Self {
        Self {
            corner: (across, down),
            pointer: (across, down),
        }
    }
}

/// What a place answers of a thing she carries over it, and again as she lets go of it there.
///
/// A view that [accepts](Element::accepts_at) is asked at every move of her hand while she
/// carries something over it, so that she sees what letting go would do before she does it:
/// where the thing would stand, what that means in the program's own words, or that it
/// cannot stand here and why. The same function is asked once more as she lets go, and only
/// then is the message sent. So it only reckons: it changes nothing and reads no clock.
///
/// `Some(message)` is the plain answer that the place takes the thing, and `None` that the
/// thing is none of its business, which leaves it to whatever accepting view stands around.
///
/// ```
/// use pamba_windows::view::{Answer, Landed};
///
/// #[derive(Clone, Debug, PartialEq)]
/// enum Message {
///     Move { visit: usize, hour: f64, lane: usize },
/// }
///
/// // A day: a visit stands on the quarter of an hour nearest to where its corner is, in the
/// // lane it is over, unless whoever works that lane is away then.
/// fn day(visit: usize, landed: Landed, away: &[(usize, f64, f64)]) -> Answer<Message> {
///     let hour = (landed.corner.0 * 4.0).round() / 4.0;
///     let lane = landed.corner.1.max(0.0) as usize;
///     if away.iter().any(|(who, from, to)| *who == lane && hour >= *from && hour < *to) {
///         return Answer::not_here("Rama is away until 14:00");
///     }
///     Answer::takes(Message::Move { visit, hour, lane })
///         .stands(hour, lane as f64, 1.0, 1.0)
///         .says(format!("{:02}:{:02} with Rama", hour as u32, (hour.fract() * 60.0) as u32))
/// }
///
/// let answer = day(3, Landed::at(10.8, 0.2), &[(0, 12.0, 14.0)]);
/// assert_eq!(answer.said(), Some("10:45 with Rama"));
/// assert_eq!(answer.message(), Some(&Message::Move { visit: 3, hour: 10.75, lane: 0 }));
/// assert!(day(3, Landed::at(12.4, 0.0), &[(0, 12.0, 14.0)]).refuses());
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Answer<M> {
    pub(crate) message: Option<M>,
    pub(crate) stands: Option<(f64, f64, f64, f64)>,
    pub(crate) says: Option<Box<str>>,
    pub(crate) refused: bool,
}

impl<M> Answer<M> {
    /// The place takes the thing: where she lets go, the program is sent `message`. While she
    /// carries, the place is outlined; say [where in it](Self::stands) the thing would stand
    /// to outline that instead.
    #[must_use]
    pub const fn takes(message: M) -> Self {
        Self {
            message: Some(message),
            stands: None,
            says: None,
            refused: false,
        }
    }

    /// The thing cannot stand here, and `why`, in words she reads beside her hand: "Rama is
    /// away until 14:00", "The table seats four". Let go here, it goes back where it came
    /// from, and nothing is sent. No accepting view around this one is asked: it is this
    /// place's to say.
    #[must_use]
    pub fn not_here(why: impl AsRef<str>) -> Self {
        Self {
            message: None,
            stands: None,
            says: Some(why.as_ref().into()),
            refused: true,
        }
    }

    /// The thing is none of this place's business: whatever accepting view stands around it
    /// is asked instead. It is what `None` answers.
    #[must_use]
    pub const fn passes() -> Self {
        Self {
            message: None,
            stands: None,
            says: None,
            refused: false,
        }
    }

    /// Where in the place the thing would stand, in the place's own measure as
    /// [`Landed`] tells it: its top left corner so far across and down, and how wide and high.
    /// That room is outlined while she carries the thing over the place, and the thing
    /// travels into it as she lets go.
    #[must_use]
    pub const fn stands(mut self, across: f64, down: f64, width: f64, height: f64) -> Self {
        self.stands = Some((across, down, width, height));
        self
    }

    /// What letting go here would mean, in words she reads beside her hand: the hour and
    /// with whom, the lane's name, the price it would have.
    #[must_use]
    pub fn says(mut self, words: impl AsRef<str>) -> Self {
        self.says = Some(words.as_ref().into());
        self
    }

    /// The message she would send by letting go here, where the place takes the thing.
    #[must_use]
    pub const fn message(&self) -> Option<&M> {
        self.message.as_ref()
    }

    /// What is said beside her hand: what letting go would mean, or why not here.
    #[must_use]
    pub fn said(&self) -> Option<&str> {
        self.says.as_deref()
    }

    /// Whether the place says that the thing cannot stand here.
    #[must_use]
    pub const fn refuses(&self) -> bool {
        self.refused
    }

    /// Where in the place the thing would stand, where the answer says.
    #[must_use]
    pub const fn room(&self) -> Option<(f64, f64, f64, f64)> {
        self.stands
    }

    /// This answer, with the message it sends made a message of a larger program by `wrap`.
    #[must_use]
    pub fn map<N>(self, wrap: impl FnOnce(M) -> N) -> Answer<N> {
        Answer {
            message: self.message.map(wrap),
            stands: self.stands,
            says: self.says,
            refused: self.refused,
        }
    }
}

impl<M> From<Option<M>> for Answer<M> {
    fn from(message: Option<M>) -> Self {
        message.map_or_else(Self::passes, Self::takes)
    }
}

/// Where a view stands along one direction of the room it is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// At the start: the left where her language reads from the left, the top.
    Start,
    /// In the middle.
    Center,
    /// At the end: the right where her language reads from the left, the bottom.
    End,
    /// Across all of it.
    #[default]
    Fill,
}

/// Lengths at a view's four sides, in effective pixels.
///
/// A number alone is that length on every side, and a pair is the length across and the length
/// down:
///
/// ```
/// use pamba_windows::view::Edges;
///
/// assert_eq!(Edges::from(8.0), Edges { left: 8.0, top: 8.0, right: 8.0, bottom: 8.0 });
/// assert_eq!(Edges::from((16.0, 8.0)), Edges { left: 16.0, top: 8.0, right: 16.0, bottom: 8.0 });
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    /// At the left.
    pub left: f64,
    /// At the top.
    pub top: f64,
    /// At the right.
    pub right: f64,
    /// At the bottom.
    pub bottom: f64,
}

impl Edges {
    /// No length at any side.
    pub const NONE: Self = Self::all(0.0);

    /// `length` at every side.
    #[must_use]
    pub const fn all(length: f64) -> Self {
        Self {
            left: length,
            top: length,
            right: length,
            bottom: length,
        }
    }

    /// `across` at the left and the right, `down` at the top and the bottom.
    #[must_use]
    pub const fn xy(across: f64, down: f64) -> Self {
        Self {
            left: across,
            top: down,
            right: across,
            bottom: down,
        }
    }
}

impl From<f64> for Edges {
    fn from(length: f64) -> Self {
        Self::all(length)
    }
}

impl From<(f64, f64)> for Edges {
    fn from((across, down): (f64, f64)) -> Self {
        Self::xy(across, down)
    }
}

impl From<(f64, f64, f64, f64)> for Edges {
    fn from((left, top, right, bottom): (f64, f64, f64, f64)) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// How a screen reader is told of a view whose words change while it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Live {
    /// Said when the reader is next idle.
    Polite,
    /// Said at once, over what is being read.
    Assertive,
}

/// One of the two modes Windows draws in where no contrast theme is on: what
/// [`Element::mode`] asks for a view and all it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Dark words on light grounds.
    Light,
    /// Light words on dark grounds.
    Dark,
}

/// What every view takes, kept apart from what its kind holds. Nothing is allocated for a view
/// of which none of it is said.
#[doc(hidden)]
pub struct Attrs<M>(pub(crate) Option<Box<AttrSet<M>>>);

impl<M> Default for Attrs<M> {
    fn default() -> Self {
        Self(None)
    }
}

impl<M> Attrs<M> {
    fn set(&mut self) -> &mut AttrSet<M> {
        self.0.get_or_insert_with(Box::default)
    }

    /// What was said, where anything was.
    pub(crate) fn get(&self) -> Option<&AttrSet<M>> {
        self.0.as_deref()
    }
}

/// What a program says of the key that presses a view with Alt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AltKey {
    /// This key.
    Named(char),
    /// None, and no letter from its words either.
    Withheld,
}

/// See [`Element`], whose methods set these.
pub(crate) struct AttrSet<M> {
    pub(crate) key: Option<Key>,
    pub(crate) id: Option<Id>,
    pub(crate) width: Option<f64>,
    pub(crate) height: Option<f64>,
    pub(crate) min_width: Option<f64>,
    pub(crate) max_width: Option<f64>,
    pub(crate) min_height: Option<f64>,
    pub(crate) max_height: Option<f64>,
    pub(crate) margin: Option<Edges>,
    pub(crate) align_x: Option<Align>,
    pub(crate) align_y: Option<Align>,
    pub(crate) grow: Option<f64>,
    pub(crate) cell: Option<(u16, u16)>,
    pub(crate) span: Option<(u16, u16)>,
    pub(crate) at: Option<(f64, f64)>,
    pub(crate) extent: Option<(f64, f64)>,
    pub(crate) pinned: (bool, bool),
    pub(crate) spot: Option<(f64, f64, f64)>,
    pub(crate) stance: Stance,
    pub(crate) gives: Option<GivesWay>,
    pub(crate) opacity: Option<f64>,
    pub(crate) hidden: bool,
    pub(crate) name: Option<Box<str>>,
    pub(crate) description: Option<Box<str>>,
    pub(crate) heading: Option<u8>,
    pub(crate) live: Option<Live>,
    pub(crate) mode: Option<Mode>,
    pub(crate) tooltip: Option<Box<str>>,
    /// The key that presses the view with Alt, where a program says something of it.
    pub(crate) access_key: Option<AltKey>,
    pub(crate) menu: Option<Menu<M>>,
    pub(crate) flyout: Option<Box<Flyout<M>>>,
    pub(crate) drag: Option<SendsOf<Drag, M>>,
    pub(crate) carried: Option<Rc<dyn Any>>,
    pub(crate) accepts: Option<Accepts<M>>,
    pub(crate) files: Option<SendsOf<Vec<std::path::PathBuf>, M>>,
    pub(crate) words_in: Option<SendsOf<String, M>>,
    pub(crate) keys: Vec<(Shortcut, Sends<M>)>,
    pub(crate) focus_in: Option<Sends<M>>,
    pub(crate) sized: Option<SendsOf<(f64, f64), M>>,
    pub(crate) pointed: Option<SendsOf<bool, M>>,
    pub(crate) walked: bool,
    pub(crate) transform: Option<Transform>,
    pub(crate) motion: Option<Motion>,
    pub(crate) perspective: Option<f64>,
    /// Each length said of the view that is no length: not drawn, and told where it was said.
    pub(crate) wrong: Vec<Wrong>,
}

/// A number said of a view that it cannot be drawn by: a length below nought, or no number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wrong {
    /// What it was said of: `width`, `min_height`.
    pub(crate) what: &'static str,
    pub(crate) value: f64,
    /// Where the program said it.
    pub(crate) at: &'static Location<'static>,
}

impl<M> AttrSet<M> {
    /// `length` where it is one, and nothing, with a note of where it was said, where it is
    /// below nought or no number.
    fn length(
        &mut self,
        what: &'static str,
        length: f64,
        at: &'static Location<'static>,
    ) -> Option<f64> {
        if length.is_finite() && length >= 0.0 {
            Some(length)
        } else {
            self.wrong.push(Wrong {
                what,
                value: length,
                at,
            });
            None
        }
    }
}

impl<M> Default for AttrSet<M> {
    fn default() -> Self {
        Self {
            key: None,
            id: None,
            width: None,
            height: None,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            margin: None,
            align_x: None,
            align_y: None,
            grow: None,
            cell: None,
            span: None,
            at: None,
            extent: None,
            pinned: (false, false),
            spot: None,
            stance: Stance::Facing,
            gives: None,
            opacity: None,
            hidden: false,
            name: None,
            description: None,
            heading: None,
            live: None,
            mode: None,
            tooltip: None,
            access_key: None,
            menu: None,
            flyout: None,
            drag: None,
            carried: None,
            accepts: None,
            files: None,
            words_in: None,
            keys: Vec::new(),
            focus_in: None,
            sized: None,
            pointed: None,
            walked: false,
            transform: None,
            motion: None,
            perspective: None,
            wrong: Vec::new(),
        }
    }
}

/// What every view takes, whatever its kind.
///
/// Each method returns the view it was called on, so what is said of a button's size reads beside
/// what is said of its press:
///
/// ```
/// use pamba_windows::view::{Align, Element as _, View, button};
///
/// fn pay() -> View<()> {
///     button("Pay").width(120.0).on_press(()).align_x(Align::End).into()
/// }
/// # let _ = pay();
/// ```
///
/// Lengths are effective pixels: the unit Windows lays a window out in, which is one pixel of the
/// screen at a scale of 100 per cent and more at a larger one.
pub trait Element<M>: Sized {
    #[doc(hidden)]
    fn attrs(&mut self) -> &mut Attrs<M>;

    /// What tells this view from its neighbours between one drawing and the next: see [`Key`].
    ///
    /// **A view with a key is seen to go where a drawing moves it.** The window knows that it
    /// is the same thing, so where a later drawing stands it elsewhere, as a ticket that moves
    /// up a rail when the one before it leaves, or a job that goes to another lane, it travels
    /// there from where it stood, in a little over a quarter of a second, with nothing said. One
    /// that goes to another line of a row that wraps comes into sight where it now stands,
    /// since nothing is followed that flies slantwise across all that lies between. A
    /// [`motion`](Self::motion) says another way, and [`Motion::still`] that it stands there
    /// at once. Nothing travels for whoever has turned Windows' animations off.
    ///
    /// **A press belongs to the keyed thing it began on.** Her finger comes down on a thing,
    /// the thing leaves before the finger lifts, and another comes to stand where it stood:
    /// nothing is pressed, and that is shown where the press fell as any press not taken is.
    /// Most views take their place in the window with them as they leave; a row of a
    /// [`list`] or a [`table`] is built where it is in sight and is known by its place, so
    /// such a row says its key for this to hold.
    #[must_use]
    fn key(mut self, key: impl Into<Key>) -> Self {
        self.attrs().set().key = Some(key.into());
        self
    }

    /// The program's own name for this view: see [`Id`].
    ///
    /// A view with an id is the same view wherever a drawing stands it. So it keeps the
    /// keyboard when the program moves it: a job she moves to another lane by a key still
    /// holds the keyboard there, and her next key is for the same job. A view with no id that
    /// is drawn under another parent is another view to Windows: give an id to whatever she
    /// moves by keys.
    ///
    /// Where the view that holds the keyboard is taken away and the program asks for nothing,
    /// the keyboard goes to what comes into its place, as to the next line where she takes a
    /// line away, else to what stands before it.
    #[must_use]
    #[track_caller]
    fn id(mut self, id: impl Hash + Eq + Debug + 'static) -> Self {
        self.attrs().set().id = Some(Id::new(id));
        self
    }

    /// How wide the view is. A length below nought, or one that is no number, is not drawn:
    /// the view is as wide as it needs, and [`Outline::problems`](crate::Outline::problems)
    /// and the window's log say where it was said. The same holds of each length here.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, text};
    /// use pamba_windows::{Outline, Problem};
    ///
    /// // A width reckoned from a window too narrow for it.
    /// let total: View<()> = text("Total").width(120.0 - 200.0).into();
    /// let problems = Outline::of_view(&total).problems();
    /// assert!(matches!(
    ///     problems.as_slice(),
    ///     [Problem::NoLength { what: "width", .. }]
    /// ));
    /// ```
    #[must_use]
    #[track_caller]
    fn width(mut self, width: f64) -> Self {
        let said = self.attrs().set();
        said.width = said.length("width", width, Location::caller());
        self
    }

    /// How high the view is.
    #[must_use]
    #[track_caller]
    fn height(mut self, height: f64) -> Self {
        let said = self.attrs().set();
        said.height = said.length("height", height, Location::caller());
        self
    }

    /// The least the view is wide.
    #[must_use]
    #[track_caller]
    fn min_width(mut self, width: f64) -> Self {
        let said = self.attrs().set();
        said.min_width = said.length("min_width", width, Location::caller());
        self
    }

    /// The most the view is wide.
    #[must_use]
    #[track_caller]
    fn max_width(mut self, width: f64) -> Self {
        let said = self.attrs().set();
        said.max_width = said.length("max_width", width, Location::caller());
        self
    }

    /// The least the view is high.
    #[must_use]
    #[track_caller]
    fn min_height(mut self, height: f64) -> Self {
        let said = self.attrs().set();
        said.min_height = said.length("min_height", height, Location::caller());
        self
    }

    /// The most the view is high.
    #[must_use]
    #[track_caller]
    fn max_height(mut self, height: f64) -> Self {
        let said = self.attrs().set();
        said.max_height = said.length("max_height", height, Location::caller());
        self
    }

    /// The room kept clear around the view.
    #[must_use]
    #[track_caller]
    fn margin(mut self, margin: impl Into<Edges>) -> Self {
        let (margin, at) = (margin.into(), Location::caller());
        let said = self.attrs().set();
        // Room may be less than none, which draws a view over its neighbour; it may not be
        // no number.
        let sides = [margin.left, margin.top, margin.right, margin.bottom];
        match sides.into_iter().find(|side| !side.is_finite()) {
            Some(side) => said.wrong.push(Wrong {
                what: "margin",
                value: side,
                at,
            }),
            None => said.margin = Some(margin),
        }
        self
    }

    /// Where the view stands across the room it is given.
    #[must_use]
    fn align_x(mut self, align: Align) -> Self {
        self.attrs().set().align_x = Some(align);
        self
    }

    /// Where the view stands down the room it is given.
    #[must_use]
    fn align_y(mut self, align: Align) -> Self {
        self.attrs().set().align_y = Some(align);
        self
    }

    /// The view in the middle of the room it is given, both ways.
    #[must_use]
    fn centered(self) -> Self {
        self.align_x(Align::Center).align_y(Align::Center)
    }

    /// In a [`row`] or a [`column`](fn@column), the view takes this share of the room the others leave: two
    /// views that grow by 1 and 2 take a third and two thirds of it.
    #[must_use]
    #[track_caller]
    fn grow(mut self, share: f64) -> Self {
        let said = self.attrs().set();
        said.grow = said.length("grow", share, Location::caller());
        self
    }

    /// In a [`grid`], the row and the column the view stands in, the first of each being 0. A
    /// view given none takes the next free cell.
    #[must_use]
    fn cell(mut self, row: u16, column: u16) -> Self {
        self.attrs().set().cell = Some((row, column));
        self
    }

    /// In a [`grid`], how many rows and columns the view takes.
    #[must_use]
    fn span(mut self, rows: u16, columns: u16) -> Self {
        self.attrs().set().span = Some((rows, columns));
        self
    }

    /// In a [`plan`], where the view's top left corner stands, in the plan's units. The view is
    /// as large as it needs.
    #[must_use]
    fn at(mut self, across: f64, down: f64) -> Self {
        self.attrs().set().at = Some((across, down));
        self
    }

    /// In a [`plan`], where the view's top left corner stands and how far it reaches, in the
    /// plan's units.
    #[must_use]
    fn frame(mut self, across: f64, down: f64, width: f64, height: f64) -> Self {
        let said = self.attrs().set();
        said.at = Some((across, down));
        said.extent = Some((width, height));
        self
    }

    /// In a [`plan`], the view keeps its place across whatever is in view: the name of a lane
    /// that stays at the plan's left edge while the hours move. Its place and its length across
    /// are then effective pixels from that edge.
    #[must_use]
    fn pinned_across(mut self) -> Self {
        self.attrs().set().pinned.0 = true;
        self
    }

    /// In a [`plan`], the view keeps its place down whatever is in view: an axis of hours that
    /// stays at the plan's top edge while the lanes move. Its place and its length down are then
    /// effective pixels from that edge.
    #[must_use]
    fn pinned_down(mut self) -> Self {
        self.attrs().set().pinned.1 = true;
        self
    }

    /// In a [`scene`], where the view's centre stands, in the scene's units from its centre: so
    /// far to her right, so far up, and so far towards her, at no turn of the scene.
    #[must_use]
    fn place(mut self, right: f64, up: f64, towards: f64) -> Self {
        self.attrs().set().spot = Some((right, up, towards));
        self
    }

    /// In a [`scene`], how the view stands at its place: see [`Stance`].
    #[must_use]
    fn stance(mut self, stance: Stance) -> Self {
        self.attrs().set().stance = stance;
        self
    }

    /// In a [`scene`], how the view gives way where it would lie over another flat thing once
    /// her eye rests: it moves up its own post, or steps out, as [`GivesWay`] says. A view
    /// that says nothing stands where it is drawn, and whatever gives way gives way to it.
    ///
    /// The things of a place stand where they stand, and what is written about them is laid
    /// on a glass where two neighbours' words would meet. Say which words are most pressing
    /// and the scene lays them: a table's number never moves, the flag that calls keeps its
    /// place, the next flag stands clear above it with a hair down to its table, and a small
    /// figure that finds no room is not seen until there is some. While the eye travels,
    /// every thing keeps to its place as it was laid.
    ///
    /// It holds where Pamba's own renderer draws the scene's words (see [`Scene::light`]).
    /// Where Windows draws them, each stands where it is drawn.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, GivesWay, View, block, each, scene, text};
    ///
    /// // Tables close together: each number stands on its table; a flag over a table that
    /// // waits moves clear of its neighbour's, and how long each has sat is said where there
    /// // is room for it.
    /// fn floor(tables: &[(u32, f64, Option<&str>, &str)]) -> View<()> {
    ///     scene((
    ///         each(tables.iter().map(|(number, right, _, _)| {
    ///             block(1.2, 0.75, 1.2).place(*right, 0.375, 0.0).key(*number)
    ///         })),
    ///         each(tables.iter().map(|(number, right, _, _)| {
    ///             text(number.to_string()).strong().place(*right, 0.76, 0.0)
    ///         })),
    ///         each(tables.iter().filter_map(|(_, right, waits, _)| {
    ///             waits.map(|waits| text(waits).place(*right, 1.6, 0.0).gives_way(GivesWay::Up(1)))
    ///         })),
    ///         each(tables.iter().map(|(_, right, _, sat)| {
    ///             text(*sat).caption().place(*right, 0.0, 0.9).gives_way(GivesWay::Out(2))
    ///         })),
    ///     ))
    ///     .into()
    /// }
    /// # let _ = floor(&[(1, 0.0, Some("2 ready"), "40 min"), (2, 1.6, Some("bill asked"), "1 h 10")]);
    /// ```
    #[must_use]
    fn gives_way(mut self, how: GivesWay) -> Self {
        self.attrs().set().gives = Some(how);
        self
    }

    /// How much of the view is seen, from 0 to 1.
    #[must_use]
    #[track_caller]
    fn opacity(mut self, opacity: f64) -> Self {
        let said = self.attrs().set();
        // More than all of it is all of it.
        said.opacity = said
            .length("opacity", opacity, Location::caller())
            .map(|seen| seen.min(1.0));
        self
    }

    /// Whether the view is drawn and takes room. A hidden view keeps what it holds, such as the
    /// text typed in it.
    #[must_use]
    fn shown(mut self, shown: bool) -> Self {
        self.attrs().set().hidden = !shown;
        self
    }

    /// What a screen reader calls the view. A view that shows words is called by them unless
    /// this says otherwise; a control that shows none needs this. A button or a row with no name
    /// is called by all that stands in it, the names of its signs and pictures too, so a sign
    /// that means something is given one: `icon(Sign::WARNING).name("Allergy: nuts")`. A button
    /// that is given a name still says what stands in it, after its name: the name says what a
    /// press does, as "Beef ribs is up, table 4", and the words what is on the plate.
    #[must_use]
    fn name(mut self, name: impl AsRef<str>) -> Self {
        self.attrs().set().name = Some(name.as_ref().into());
        self
    }

    /// What a screen reader says more of the view when asked.
    #[must_use]
    fn description(mut self, description: impl AsRef<str>) -> Self {
        self.attrs().set().description = Some(description.as_ref().into());
        self
    }

    /// The view is a heading of this level, 1 the highest and 9 the lowest: a screen reader
    /// moves among headings by their level.
    #[must_use]
    fn heading(mut self, level: u8) -> Self {
        self.attrs().set().heading = Some(level.clamp(1, 9));
        self
    }

    /// A screen reader says the view's words whenever they change.
    #[must_use]
    fn live(mut self, live: Live) -> Self {
        self.attrs().set().live = Some(live);
        self
    }

    /// The view and all it holds are drawn in Windows' light mode, or in its dark one, whatever
    /// mode the window is in: a sheet of paper on a dark ground, a dark console in a light
    /// window. Every control of Windows' own inside it, every [`ThemeColor`] and every colour of
    /// the program's [`Theme`](crate::Theme) follows, as if she had chosen that mode in Windows'
    /// settings for this part alone. A view inside it may ask for the other mode again.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, Mode, Surface, ThemeColor, View, column, surface, text, text_field};
    ///
    /// // A note on paper: its field and its words are light's, in a dark window too.
    /// fn note<M: 'static>(words: &str) -> View<M> {
    ///     surface(
    ///         Surface::new().ground(ThemeColor::Card).padding(12.0),
    ///         column((text("In her own words").caption(), text_field(words))),
    ///     )
    ///     .mode(Mode::Light)
    ///     .into()
    /// }
    /// # let _ = note::<()>("no onion");
    /// ```
    ///
    /// Under a contrast theme Windows draws that theme everywhere, and nothing asked here
    /// changes it. A flyout or a menu opened from inside the view stands in the window's own
    /// mode, since Windows opens those apart from what they were opened from. A `scene` takes
    /// the paints it was given: it has no mode of its own.
    #[must_use]
    fn mode(mut self, mode: Mode) -> Self {
        self.attrs().set().mode = Some(mode);
        self
    }

    /// Words shown beside the view while a pointer rests on it or the keyboard stands on it.
    #[must_use]
    fn tooltip(mut self, words: impl AsRef<str>) -> Self {
        self.attrs().set().tooltip = Some(words.as_ref().into());
        self
    }

    /// The key that presses the view while Alt is held: Windows shows it over the view as soon
    /// as Alt goes down, takes the press by it, and tells a screen reader of it. It is how her
    /// hands press, in any Windows program, what they can see.
    ///
    /// A press, a menu's item and a tab take a letter from their own words by themselves, so
    /// most programs say nothing. Say a key where its place means more than its word: the
    /// three things done most with whatever is in hand, on 1, 2 and 3 wherever she is, so that
    /// the key is the same when the words are not.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, button, row};
    ///
    /// # #[derive(Clone)]
    /// enum Did { Weighed, Labelled, Moved }
    ///
    /// fn acts() -> View<Did> {
    ///     row((
    ///         button("Weigh").on_press(Did::Weighed).access_key('1'),
    ///         button("Print its label").on_press(Did::Labelled).access_key('2'),
    ///         button("Move to the cold room").on_press(Did::Moved).access_key('3'),
    ///     ))
    ///     .spacing(8.0)
    ///     .into()
    /// }
    /// # let _ = acts();
    /// ```
    ///
    /// Where two views of one window, or of one open menu, flyout or dialog, name the same
    /// key, the first keeps it and the other is given another.
    #[must_use]
    fn access_key(mut self, key: char) -> Self {
        self.attrs().set().access_key = Some(AltKey::Named(key));
        self
    }

    /// No key presses the view with Alt, and it takes no letter from its words: for a press
    /// that must be meant, which a hand resting on Alt should not reach by one more key.
    #[must_use]
    fn no_access_key(mut self) -> Self {
        self.attrs().set().access_key = Some(AltKey::Withheld);
        self
    }

    /// What can be done with the view, in a list that opens beside it: see [`Menu`]. An empty
    /// menu is none.
    #[must_use]
    fn menu(mut self, menu: Menu<M>) -> Self {
        self.attrs().set().menu = (!menu.is_empty()).then_some(menu);
        self
    }

    /// A small panel that stands beside the view, over the window, while the program gives
    /// one: see [`Flyout`]. The program's state says whether it stands, as it does of a
    /// [dialog](crate::Window::dialog).
    #[must_use]
    fn flyout(mut self, flyout: Option<Flyout<M>>) -> Self {
        self.attrs().set().flyout = flyout.map(Box::new);
        self
    }

    /// She takes hold of the view and moves it, by a pointer, a pen or a finger: the program is
    /// sent what `message` makes of each [`Drag`], as it begins, as it moves and as it ends. A
    /// mouse and a pen take the view at once. A finger takes it once it has rested on it for a
    /// moment, as on every screen she touches; a finger that moves at once moves what the view
    /// stands in, so a plan full of things she can move is still moved through by a finger.
    /// The view itself does not move: the program keeps where the thing stands and draws it
    /// there. Whoever uses keys alone is given the same by [`on_key`](Self::on_key).
    ///
    /// The view takes the pointer where something of it is drawn: a [`surface`] with a ground
    /// does over its whole room.
    #[must_use]
    fn on_drag(mut self, message: impl Fn(Drag) -> M + 'static) -> Self {
        self.attrs().set().drag = Some(Rc::new(message));
        self
    }

    /// She takes hold of the view and carries it onto another, by a pointer, a pen or a finger:
    /// `what` is what she carries, a value of the program's own, such as the number of a bill's
    /// line. Where she lets go, the view there that [accepts](Self::accepts) such a value is
    /// given it. Let go anywhere else, nothing happens.
    ///
    /// **In her hand.** As she takes it, the view lifts off the glass: a picture of it stands
    /// a little larger over a shadow, over everything else in the window, and the view dims
    /// where it stood, so she sees where it came from. The picture is moved by Windows'
    /// compositor from where her pointer stands, and the program is sent nothing while she
    /// carries: what she holds keeps up with a mouse and a pen however busy the program is,
    /// once it has heard her take hold. Let go where nothing takes it, it travels back by
    /// itself. Where she has turned Windows' animations off it neither lifts nor travels, and
    /// stands where it lands at once.
    ///
    /// A thing that stands in a [`scene`] is carried the same way, and takes what is carried
    /// onto it: the top of a table carried onto another table's.
    ///
    /// Whoever uses keys alone cannot carry: give the same act another way, as a
    /// [menu](Self::menu) or a [key](Self::on_key). [`Outline::problems`](crate::Outline::problems)
    /// tells of a view that is carried and offers neither.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, Menu, View, card, column, each, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Move { visit: u32, lane: usize },
    /// }
    ///
    /// // A board: each lane takes a visit dropped on it.
    /// fn board(lanes: &[(&str, Vec<u32>)]) -> View<Message> {
    ///     column(each(lanes.iter().enumerate().map(|(lane, (name, visits))| {
    ///         card(column((
    ///             text(*name).strong(),
    ///             each(visits.iter().map(|visit| {
    ///                 text(format!("Visit {visit}")).carries(*visit).menu(
    ///                     Menu::new().item("Move to the next lane", Message::Move {
    ///                         visit: *visit,
    ///                         lane: lane + 1,
    ///                     }),
    ///                 )
    ///             })),
    ///         )))
    ///         .accepts(move |visit: &u32| Some(Message::Move { visit: *visit, lane }))
    ///     })))
    ///     .into()
    /// }
    /// # let _ = board(&[("Waiting", vec![1])]);
    /// ```
    #[must_use]
    fn carries<T: 'static>(mut self, what: T) -> Self {
        self.attrs().set().carried = Some(Rc::new(what));
        self
    }

    /// The view takes what she carries onto it: where she lets go of a view that
    /// [carries](Self::carries) a `T` over this one, the program is sent what `message` makes
    /// of it, or nothing where `message` gives none, as for a thing dropped on itself. What is
    /// carried as another type is not taken. Of two accepting views one inside the other, the
    /// inner is asked first.
    ///
    /// **The place answers before she lets go.** `message` is asked at every move of her hand
    /// while she carries a `T` over the view, and the view is outlined in her accent where it
    /// would take the thing, so she sees which place has it. An [`Answer`] says more: what
    /// letting go would mean, in words beside her hand, or that the thing cannot stand here
    /// and why. So `message` only reckons, and is sent nothing until she lets go.
    #[must_use]
    fn accepts<T: 'static, A: Into<Answer<M>>>(
        mut self,
        message: impl Fn(&T) -> A + 'static,
    ) -> Self {
        self.attrs().set().accepts = Some(Rc::new(move |carried: &dyn Any, _: Landed| {
            carried
                .downcast_ref::<T>()
                .map_or_else(Answer::passes, |carried| message(carried).into())
        }));
        self
    }

    /// The view takes what she carries onto it, and is told where on it she let go: as
    /// [`accepts`](Self::accepts), with the [place](Landed) in the view's own measure. It is how
    /// a visit is carried to another hour of a day, a table to another place on a floor, a
    /// line to another place in a list.
    ///
    /// As she carries the thing over the view, `message` is asked at every move with where
    /// the thing stands now, and its [`Answer`] is shown: the room the thing
    /// [would stand in](Answer::stands) is outlined and follows her from one place it may
    /// stand to the next, and what the answer [says](Answer::says) stands beside her hand. A
    /// place that answers [`not_here`](Answer::not_here) says why, and the thing goes back if
    /// she lets go there.
    ///
    /// ```
    /// use pamba_windows::test::Tester;
    /// use pamba_windows::view::{Element as _, Landed, View, button, each, plan};
    /// use pamba_windows::{Program, Window};
    ///
    /// struct Day {
    ///     /// Each visit's hour and its lane.
    ///     visits: Vec<(f64, f64)>,
    /// }
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Move { visit: usize, hour: f64, lane: f64 },
    /// }
    ///
    /// impl Program for Day {
    ///     type Message = Message;
    ///     type Effect = !;
    ///     type Subscription = !;
    ///     fn update(&mut self, Message::Move { visit, hour, lane }: Message) -> Vec<!> {
    ///         self.visits[visit] = (hour, lane);
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// // Hours across and lanes down. A visit let go anywhere on the day begins at the quarter
    /// // of an hour nearest to where its own left edge stood, in the lane its top stood in.
    /// fn day(day: &Day) -> Window<Message> {
    ///     let visits = day.visits.iter().enumerate().map(|(visit, (hour, lane))| {
    ///         button(format!("Visit {visit}")).carries(visit).frame(*hour, *lane, 1.0, 1.0).key(visit)
    ///     });
    ///     let hours = plan(each(visits))
    ///         .scale(120.0, 48.0)
    ///         .origin(8.0, 0.0)
    ///         .accepts_at(|visit: &usize, landed: Landed| {
    ///             Some(Message::Move {
    ///                 visit: *visit,
    ///                 hour: (landed.corner.0 * 4.0).round() / 4.0,
    ///                 lane: landed.corner.1.round().max(0.0),
    ///             })
    ///         })
    ///         .name("The day");
    ///     Window::new("Day", hours)
    /// }
    ///
    /// let mut tester = Tester::new(Day { visits: vec![(9.0, 0.0)] }, day);
    /// tester.carry_to("Visit 0", "The day", Landed::at(11.2, 1.1))?;
    /// assert_eq!(tester.program().visits, [(11.25, 1.0)]);
    /// # Ok::<(), pamba_windows::test::Missed>(())
    /// ```
    #[must_use]
    fn accepts_at<T: 'static, A: Into<Answer<M>>>(
        mut self,
        message: impl Fn(&T, Landed) -> A + 'static,
    ) -> Self {
        self.attrs().set().accepts = Some(Rc::new(move |carried: &dyn Any, landed: Landed| {
            carried
                .downcast_ref::<T>()
                .map_or_else(Answer::passes, |carried| message(carried, landed).into())
        }));
        self
    }

    /// The view takes files brought to it from outside the program: the program is sent what
    /// `message` makes of their paths when she drops files on the view from another program,
    /// and when she pastes files or a picture while the keyboard stands in the view, by
    /// Ctrl+V or by a field's own Paste. Whoever uses keys alone is so given the same as a
    /// hand that drags.
    ///
    /// A file is told by where it stands, and nothing of it is read: the program reads what it
    /// needs of it, as much as it is ready to hold. A picture pasted, and a file dragged from
    /// a program that keeps it nowhere of its own, as a browser does, are written among her
    /// temporary files, kept to her, and told by their paths there until the program ends.
    ///
    /// The view takes a drop where something of it is drawn: a [`surface`] with a ground does
    /// over its whole room.
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// use pamba_windows::view::{Element as _, View, card, column, each, text, text_field};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Said(String),
    ///     Attach(Vec<PathBuf>),
    /// }
    ///
    /// // A message with what is attached to it: files dropped anywhere on the card are
    /// // attached, and so is a picture pasted while she types.
    /// fn draft(said: &str, attached: &[PathBuf]) -> View<Message> {
    ///     card(column((
    ///         text_field(said).label("Message").multiline().on_change(Message::Said),
    ///         each(attached.iter().map(|file| text(file.display().to_string()).caption())),
    ///     )))
    ///     .accepts_files(Message::Attach)
    ///     .into()
    /// }
    /// # let _ = draft("", &[]);
    /// ```
    #[must_use]
    fn accepts_files(mut self, message: impl Fn(Vec<std::path::PathBuf>) -> M + 'static) -> Self {
        self.attrs().set().files = Some(Rc::new(message));
        self
    }

    /// The view takes words brought to it from outside the program: the program is sent what
    /// `message` makes of them when she drops words on the view from another program, and
    /// when she pastes words while the keyboard stands in the view on something that is not
    /// itself a field. A field takes what is pasted into it by itself. No more than four
    /// million bytes of words are taken at once.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, button, column, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Open,
    ///     Rows(String),
    /// }
    ///
    /// // A supplier's list, taken as rows copied out of a spreadsheet.
    /// fn list(rows: usize) -> View<Message> {
    ///     column((
    ///         text(format!("{rows} rows")),
    ///         button("Open a list").on_press(Message::Open),
    ///     ))
    ///     .accepts_text(Message::Rows)
    ///     .name("The supplier's list")
    ///     .into()
    /// }
    /// # let _ = list(0);
    /// ```
    #[must_use]
    fn accepts_text(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.attrs().set().words_in = Some(Rc::new(message));
        self
    }

    /// A key the view answers while the keyboard stands on it or on something inside it: what
    /// the program is sent when she strikes `shortcut` there.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, KeyboardKey, Shortcut, View, button};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Open,
    ///     Earlier,
    ///     Later,
    /// }
    ///
    /// // A visit she moves by Alt with an arrow, as a pointer moves it by a drag.
    /// fn visit(who: &str) -> View<Message> {
    ///     button(who)
    ///         .on_press(Message::Open)
    ///         .on_key(Shortcut::alt(KeyboardKey::Left), Message::Earlier)
    ///         .on_key(Shortcut::alt(KeyboardKey::Right), Message::Later)
    ///         .into()
    /// }
    /// # let _ = visit("Asha");
    /// ```
    #[must_use]
    fn on_key(mut self, shortcut: Shortcut, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.attrs()
            .set()
            .keys
            .push((shortcut, Rc::new(move || message.clone())));
        self
    }

    /// What the program is sent when the keyboard comes into the view from outside it: by Tab,
    /// by a press on something inside, or by the program's own asking. A move from one thing to
    /// another inside the view sends nothing. It is how a program knows which of its panes she
    /// works in, to mark that pane and to give its keys their meaning.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, column, split, text_field};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Works(Pane),
    ///     Width(f64),
    /// }
    ///
    /// #[derive(Clone, Copy)]
    /// enum Pane {
    ///     List,
    ///     Detail,
    /// }
    ///
    /// fn panes(width: f64) -> View<Message> {
    ///     split(
    ///         column(text_field("")).on_focus_in(Message::Works(Pane::List)).name("The list"),
    ///         column(text_field("")).on_focus_in(Message::Works(Pane::Detail)).name("The detail"),
    ///     )
    ///     .size(width)
    ///     .on_resize(Message::Width)
    ///     .name("Width of the list")
    ///     .into()
    /// }
    /// # let _ = panes(280.0);
    /// ```
    #[must_use]
    fn on_focus_in(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.attrs().set().focus_in = Some(Rc::new(move || message.clone()));
        self
    }

    /// What the program is sent when Windows has laid the view out at a size it did not have
    /// before: its width and its height, in effective pixels. The first time it is laid out is
    /// among them.
    ///
    /// It is for a program that places other things by how large one of them came out, where
    /// no layout of the library does that by itself: what stands beneath a thing of a
    /// [`plan`] that is as tall as its words, a line drawn to a card's
    /// foot. The program keeps what it is told and draws with it. Until it is told, it draws
    /// by its own reckoning: the message comes after the drawing that first shows the view,
    /// and a size the view already had is not told again.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, plan, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Tall(f64),
    /// }
    ///
    /// // A note as tall as its words, and a mark a hair beneath it, wherever that comes to be.
    /// fn noted(words: &str, tall: Option<f64>) -> View<Message> {
    ///     plan((
    ///         text(words).width(240.0).on_size(|_, high| Message::Tall(high)).at(0.0, 0.0).key("note"),
    ///         text("*").at(0.0, tall.unwrap_or(40.0) + 2.0).key("mark"),
    ///     ))
    ///     .into()
    /// }
    /// # let _ = noted("Light pressure on the left shoulder.", None);
    /// ```
    #[must_use]
    fn on_size(mut self, message: impl Fn(f64, f64) -> M + 'static) -> Self {
        self.attrs().set().sized = Some(Rc::new(move |(wide, high)| message(wide, high)));
        self
    }

    /// The view and all it holds as one stop of the keyboard: Tab comes into it once, to the
    /// thing in it that last had the keyboard (the first, the first time), and the next Tab
    /// goes on past all of it; an arrow goes to the nearest thing in it that way, by where each
    /// stands on the screen.
    ///
    /// It is for many like things that stand together and are each a press: the marks of a
    /// chart, the days of a month, the keys of a pad, the visits of a day laid on a
    /// [`plan`]. Reached one by one, forty of them are forty presses of Tab
    /// between her and whatever comes after; as one stop they are one, and she walks them as
    /// they lie. A [`scene`] is walked so by itself, and so are a
    /// [`list`] and a [`table`]: this is for everything
    /// else a program lays out by hand. A box she types in keeps its arrows to itself, as
    /// Windows gives them to it.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, button, each, plan, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Day(u32),
    /// }
    ///
    /// // A month as seven columns of days: one stop of Tab, walked by the arrows.
    /// fn month(days: u32) -> View<Message> {
    ///     plan(each((0..days).map(|day| {
    ///         button(text((day + 1).to_string()))
    ///             .on_press(Message::Day(day + 1))
    ///             .frame(f64::from(day % 7), f64::from(day / 7), 1.0, 1.0)
    ///             .key(day)
    ///     })))
    ///     .scale(44.0, 36.0)
    ///     .walked_by_arrows()
    ///     .name("January")
    ///     .into()
    /// }
    /// # let _ = month(31);
    /// ```
    #[must_use]
    fn walked_by_arrows(mut self) -> Self {
        self.attrs().set().walked = true;
        self
    }

    /// What the program is sent when a mouse or a pen comes over the view, and when it has
    /// left: `true` as it comes over the view or anything the view holds, `false` once it is
    /// over none of it any more. Each is said once, however the pointer moves inside.
    ///
    /// It is for what a program shows of a thing while she points at it and has not pressed:
    /// the place on a map that a row of a list is about, the line a figure of a chart belongs
    /// to. The program keeps what it is told and draws with it. A [tip](Self::tooltip) needs
    /// none of this: Windows raises it by itself.
    ///
    /// A solid or a group of a [`scene`](super::scene) that takes a press is told it too, by any
    /// part of it the pointer is over, once the pointer has rested there a moment: one on its
    /// way across a room of tables tells of none of them.
    ///
    /// A finger tells nothing here: it has no rest over a thing, only a press. So nothing a
    /// program shows this way may be the only way to it; what is shown to a pointer at rest
    /// should also come with the keyboard ([`on_focus_in`](Self::on_focus_in)) or on a press.
    /// A view that goes while the pointer is over it says nothing more: what the program
    /// draws next no longer holds it, which is how the program knows.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, button, column, each, text};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Open(usize),
    ///     Points(Option<usize>),
    /// }
    ///
    /// // Each town of a list; the map beside it rings the one she points at.
    /// fn towns(names: &[&str], pointed: Option<usize>) -> View<Message> {
    ///     column(each(names.iter().enumerate().map(|(at, name)| {
    ///         let words = if pointed == Some(at) { text(*name).strong() } else { text(*name) };
    ///         button(words)
    ///             .on_press(Message::Open(at))
    ///             .on_pointer_over(move |over| Message::Points(over.then_some(at)))
    ///             .key(*name)
    ///     })))
    ///     .into()
    /// }
    /// # let _ = towns(&["Lamu", "Malindi"], Some(1));
    /// ```
    #[must_use]
    fn on_pointer_over(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.attrs().set().pointed = Some(Rc::new(message));
        self
    }

    /// The view drawn moved, scaled and turned from where layout put it: see [`Transform`].
    #[must_use]
    fn transform(mut self, transform: Transform) -> Self {
        self.attrs().set().transform = Some(transform);
        self
    }

    /// What a drawing changes of the view is travelled to, and the view is seen to come and to
    /// go: see [`Motion`].
    #[must_use]
    fn motion(mut self, motion: Motion) -> Self {
        self.attrs().set().motion = Some(motion);
        self
    }

    /// One perspective over everything inside the view, as seen by an eye `eye` effective pixels
    /// in front of the screen: what is [nearer](Transform::nearer) is drawn larger, and what is
    /// turned away from her narrows as it recedes. A nearer eye deepens it; 1,000 is a calm
    /// depth for something the size of a card.
    #[must_use]
    fn perspective(mut self, eye: f64) -> Self {
        self.attrs().set().perspective = Some(eye);
        self
    }
}

impl<M> Element<M> for View<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

/// Declares a kind of view: the value a function such as [`button`] returns, which takes what
/// every view takes and becomes a [`View`].
macro_rules! element {
    ($(#[$doc:meta])* $name:ident<$message:ident>($spec:ty) => $variant:ident) => {
        $(#[$doc])*
        #[must_use = "a view is drawn only where it is given to a window or to another view"]
        pub struct $name<$message> {
            pub(crate) attrs: $crate::view::Attrs<$message>,
            pub(crate) spec: $spec,
        }

        impl<$message> $crate::view::Element<$message> for $name<$message> {
            fn attrs(&mut self) -> &mut $crate::view::Attrs<$message> {
                &mut self.attrs
            }
        }

        impl<$message> From<$name<$message>> for $crate::view::View<$message> {
            fn from(element: $name<$message>) -> Self {
                Self {
                    attrs: element.attrs,
                    kind: $crate::view::Kind::$variant(Box::new(element.spec)),
                    place: $crate::view::Place::default(),
                    listed: false,
                }
            }
        }
    };
}
pub(crate) use element;

/// Views given as the children of another: one view, a tuple of them, an array, a `Vec`, an
/// `Option`, the unit for none, or any of these inside another.
///
/// ```
/// use pamba_windows::view::{View, column, row, text};
///
/// fn lines(warning: Option<&str>, more: Vec<String>) -> View<()> {
///     column((
///         text("Always here"),
///         warning.map(text),
///         row(("One", "Two")),
///         more,
///     ))
///     .into()
/// }
/// # let _ = lines(None, Vec::new());
/// ```
///
/// What an iterator yields is given with [`each`].
pub trait Views<M> {
    #[doc(hidden)]
    fn add_to(self, views: &mut Gathered<M>);
}

/// The children a container is given, as they are gathered, each with its [`Place`].
#[doc(hidden)]
pub struct Gathered<M> {
    views: Vec<View<M>>,
    at: Vec<u32>,
    /// How many lists of views, one in the other, what is being gathered is given by.
    lists: u32,
}

impl<M> Gathered<M> {
    /// Gathers what `gather` adds as what stands at the number `at` of the level it is given in.
    fn within(&mut self, at: usize, gather: impl FnOnce(&mut Self)) {
        self.at.push(u32::try_from(at).unwrap_or(u32::MAX));
        gather(self);
        self.at.pop();
    }

    fn all<V: Views<M>>(&mut self, given: impl IntoIterator<Item = V>) {
        self.lists += 1;
        for (at, given) in given.into_iter().enumerate() {
            self.within(at, |views| given.add_to(views));
        }
        self.lists -= 1;
    }
}

impl<M, V: Into<View<M>>> Views<M> for V {
    fn add_to(self, views: &mut Gathered<M>) {
        let mut view = self.into();
        view.place = Place(views.at.clone());
        view.listed = views.lists > 0;
        views.views.push(view);
    }
}

impl<M> Views<M> for () {
    fn add_to(self, _views: &mut Gathered<M>) {}
}

impl<M, V: Views<M>> Views<M> for Option<V> {
    fn add_to(self, views: &mut Gathered<M>) {
        if let Some(given) = self {
            given.add_to(views);
        }
    }
}

impl<M, V: Views<M>> Views<M> for Vec<V> {
    fn add_to(self, views: &mut Gathered<M>) {
        views.all(self);
    }
}

impl<M, V: Views<M>, const N: usize> Views<M> for [V; N] {
    fn add_to(self, views: &mut Gathered<M>) {
        views.all(self);
    }
}

/// What [`each`] gives: the views an iterator yields.
pub struct Each<I>(I);

/// The views `views` yields, as children:
///
/// ```
/// use pamba_windows::view::{View, column, each, text};
///
/// fn names(names: &[String]) -> View<()> {
///     column(each(names.iter().map(|name| text(&name)))).into()
/// }
/// # let _ = names(&[]);
/// ```
pub fn each<I: IntoIterator>(views: I) -> Each<I::IntoIter> {
    Each(views.into_iter())
}

impl<M, V: Views<M>, I: Iterator<Item = V>> Views<M> for Each<I> {
    fn add_to(self, views: &mut Gathered<M>) {
        views.all(self.0);
    }
}

macro_rules! views_of_tuples {
    ($(($($name:ident $at:tt),+))+) => {
        $(
            impl<M, $($name: Views<M>),+> Views<M> for ($($name,)+) {
                fn add_to(self, views: &mut Gathered<M>) {
                    $(views.within($at, |views| self.$at.add_to(views));)+
                }
            }
        )+
    };
}

views_of_tuples! {
    (A 0, B 1)
    (A 0, B 1, C 2)
    (A 0, B 1, C 2, D 3)
    (A 0, B 1, C 2, D 3, E 4)
    (A 0, B 1, C 2, D 3, E 4, F 5)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11, N 12)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11, N 12, O 13)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11, N 12, O 13, P 14)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11, N 12, O 13, P 14, Q 15)
}

/// The views `children` gives, in order.
pub(crate) fn collected<M>(children: impl Views<M>) -> Vec<View<M>> {
    let mut views = Gathered {
        views: Vec::new(),
        at: Vec::new(),
        lists: 0,
    };
    children.add_to(&mut views);
    views.views
}

/// What a control sends when a person does the one thing it takes: made anew for each time she
/// does it.
pub(crate) type Sends<M> = Rc<dyn Fn() -> M>;

/// What a control sends of a value it reports.
pub(crate) type SendsOf<T, M> = Rc<dyn Fn(T) -> M>;

/// What a view answers of a thing carried over it, or dropped on it, at a place of it.
pub(crate) type Accepts<M> = Rc<dyn Fn(&dyn Any, Landed) -> Answer<M>>;

/// What a control sends when she takes one of several by its place among them: nothing for a
/// place it does not have.
pub(crate) type SendsAt<M> = Rc<dyn Fn(usize) -> Option<M>>;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{
        Element as _, Place, Surface, View, Views, button, collected, column, each, surface, text,
        text_field,
    };

    /// What answers no pointer stands in nobody's way: words, and a line or a surface that
    /// holds only words. A press among them, a tip on them, or words she can select, answer.
    #[test]
    fn words_answer_no_pointer_and_a_press_among_them_does() {
        let words: View<()> = text("Grill").into();
        assert!(!words.answers_a_pointer());
        let label: View<()> = column((text("Grill"), text("13 asked"))).into();
        assert!(!label.answers_a_pointer());
        let plate: View<()> =
            surface(Surface::new(), column((text("Grill"), text("13 asked")))).into();
        assert!(!plate.answers_a_pointer());
        let tipped: View<()> = text("Grill")
            .tooltip("Thirteen things are asked of it")
            .into();
        assert!(tipped.answers_a_pointer());
        let pressed: View<()> = column((text("Grill"), button("Open").on_press(()))).into();
        assert!(pressed.answers_a_pointer());
        let chosen: View<()> = text("0722 000 000").selectable(true).into();
        assert!(chosen.answers_a_pointer());
    }

    fn places(children: impl Views<()>) -> Vec<Place> {
        let children = collected(children).into_iter();
        children.map(|child| child.place).collect()
    }

    #[test]
    fn a_child_keeps_its_place_whatever_comes_and_goes_before_it() {
        let form = |notice: Option<&str>, lines: usize| {
            places((
                notice.map(text),
                each((0..lines).map(|line| (text(line.to_string()), text("each")))),
                vec![text("Total")],
                text_field(""),
            ))
        };
        let bare = form(None, 0);
        let full = form(Some("Saved"), 3);
        assert_eq!(bare, full[7..]);
        // No two children of one parent are taken for one another.
        assert_eq!(full.iter().collect::<HashSet<_>>().len(), full.len());
    }
}
