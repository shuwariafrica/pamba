//! What a person meets in a window, read from the value a drawing returns.

use std::fmt;
use std::rc::Rc;

use crate::view::{AttrSet, Id, Kind, View};
use crate::window::Window;

/// What kind of thing a person meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    /// Words.
    Text,
    /// Words that head what follows them, with their level, 1 the highest.
    Heading(u8),
    /// Something she presses.
    Button,
    /// Words she presses that take her somewhere.
    Link,
    /// A field she types in.
    TextField,
    /// A box that holds a tick or none.
    Checkbox,
    /// A switch that stands on or off.
    Switch,
    /// One of several.
    Choice,
    /// A number she sets along a range.
    Slider,
    /// How far something has come.
    Progress,
    /// Something that needs saying, in the place it concerns.
    Notice,
    /// A part that opens beneath its heading.
    Expander,
    /// Rows, as many as there are.
    List,
    /// One row of a list.
    Row,
    /// Things that belong together under one name.
    Group,
    /// Something drawn that tells what its name says: a shape, a chart, a picture.
    Picture,
    /// One of several as tabs in a strip.
    Tabs,
    /// A button that stays pressed.
    ToggleButton,
    /// A day she picks from a calendar.
    DateField,
    /// A number she types or steps.
    NumberField,
    /// A question the window asks over its content, which waits for her answer.
    Dialog,
    /// A small panel that stands beside a view while the program gives it. What it holds is
    /// met inside it, and everything else in the window stands behind it.
    Flyout,
    /// Rows she reads across, under heads.
    Table,
    /// A document shown as its author wrote it.
    Document,
}

impl Role {
    const fn words(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Heading(_) => "heading",
            Self::Button => "button",
            Self::Link => "link",
            Self::TextField => "text field",
            Self::Checkbox => "checkbox",
            Self::Switch => "switch",
            Self::Choice => "choice",
            Self::Slider => "slider",
            Self::Progress => "progress",
            Self::Notice => "notice",
            Self::Expander => "expander",
            Self::List => "list",
            Self::Row => "row",
            Self::Group => "group",
            Self::Picture => "picture",
            Self::Tabs => "tabs",
            Self::ToggleButton => "toggle button",
            Self::DateField => "date field",
            Self::NumberField => "number field",
            Self::Dialog => "dialog",
            Self::Flyout => "flyout",
            Self::Table => "table",
            Self::Document => "document",
        }
    }
}

/// A kind of thing by its plain words, as an outline prints it: `text field`, `toggle button`.
impl fmt::Display for Role {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.words())
    }
}

/// One thing in a window as a person meets it.
pub struct Thing<M> {
    /// What kind of thing it is.
    pub role: Role,
    /// What a screen reader calls it: empty where it has no name, which
    /// [`Outline::problems`] tells of where a person needs one.
    pub name: String,
    /// What it holds, where it holds anything: the text in a field. `None` for a field whose
    /// text is secret.
    pub value: Option<String>,
    /// What is said to be wrong with what it holds.
    pub wrong: Option<String>,
    /// The options she chooses among, where it is one of several, by the words of each.
    pub options: Vec<String>,
    /// What its menu offers, by the words of each act; an act inside another's list is written
    /// after it with ` > ` between.
    pub menu: Vec<String>,
    /// What is said of its press, where that cannot be undone.
    pub irreversible: Option<String>,
    /// Whether it can be used now.
    pub enabled: bool,
    /// Whether it stands behind a flyout: it is read, and nothing can be done to it until the
    /// flyout is put down.
    pub behind: bool,
    /// The program's own name for it, where it has one.
    pub id: Option<Id>,
    /// How many named groups it stands inside.
    pub depth: usize,
    /// The ids of what it stands inside, the nearest first.
    within: Option<Rc<Within>>,
    press: Option<Sent<(), M>>,
    change: Option<Sent<String, M>>,
    submit: Option<Sent<(), M>>,
    choose: Option<crate::view::SendsAt<M>>,
    close: Option<crate::view::SendsAt<M>>,
    date: Option<Sent<Option<crate::view::Date>, M>>,
    number: Option<Sent<Option<f64>, M>>,
    slide: Option<Sent<f64, M>>,
    /// What a scene is told of the room it stands in.
    viewed: Option<Sent<crate::view::SceneView, M>>,
    /// The keys it answers while the keyboard stands on it.
    pub keys: Vec<crate::view::Shortcut>,
    key_sends: Vec<crate::view::Sends<M>>,
    drag: Option<Sent<crate::view::Drag, M>>,
    carried: Option<Rc<dyn std::any::Any>>,
    accepts: Option<crate::view::Accepts<M>>,
    files: Option<Sent<Vec<std::path::PathBuf>, M>>,
    words_in: Option<Sent<String, M>>,
    focus_in: Option<Sent<(), M>>,
    sized: Option<Sent<(f64, f64), M>>,
    pointed: Option<Sent<bool, M>>,
    /// What her putting it down sends, where it is a flyout or a dialog.
    dismiss: Option<Sent<(), M>>,
    /// How many rows it has, where it is a list.
    pub rows: Option<usize>,
    /// Which of its rows stand chosen, where it is a list she chooses from.
    pub chosen: Option<crate::view::Selection>,
    press_row: Option<Sent<usize, M>>,
    select: Option<Sent<crate::view::Selection, M>>,
    open: Option<Sent<usize, M>>,
    copy: Option<Rc<dyn Fn(usize) -> String>>,
    /// What each act of `menu` sends, in the same order; none for one that cannot be taken now.
    acts: Vec<Option<Sent<(), M>>>,
    /// What is said of each act of `menu` that cannot be undone, in the same order.
    warned: Vec<Option<String>>,
}

/// What an act on a thing sends.
type Sent<T, M> = Rc<dyn Fn(T) -> M>;

/// The id of something a thing stands inside, and what that stands inside.
pub(crate) struct Within {
    id: Id,
    outer: Option<Rc<Self>>,
}

/// Where in a window a walk has come to.
#[derive(Clone, Default)]
pub(crate) struct At {
    depth: usize,
    within: Option<Rc<Within>>,
}

impl<M> Thing<M> {
    /// The message a press of it sends, where it can be pressed now.
    #[must_use]
    pub fn press(&self) -> Option<M> {
        self.press
            .as_ref()
            .filter(|_| self.enabled)
            .map(|press| press(()))
    }

    /// The message it sends where its text becomes `text`, where it tells of its text.
    #[must_use]
    pub fn type_text(&self, text: impl Into<String>) -> Option<M> {
        self.change
            .as_ref()
            .filter(|_| self.enabled)
            .map(|change| change(text.into()))
    }

    /// The message Enter sends in it, where it takes Enter.
    #[must_use]
    pub fn submit(&self) -> Option<M> {
        self.submit
            .as_ref()
            .filter(|_| self.enabled)
            .map(|submit| submit(()))
    }

    /// The message it sends where she chooses the option whose words are `option`.
    #[must_use]
    pub fn choose(&self, option: &str) -> Option<M> {
        let at = self.options.iter().position(|words| words == option)?;
        self.choose
            .as_ref()
            .filter(|_| self.enabled)
            .and_then(|choose| choose(at))
    }

    /// The message it sends where she closes the tab whose words are `option`, where its tabs
    /// can be closed.
    #[must_use]
    pub fn close(&self, option: &str) -> Option<M> {
        let at = self.options.iter().position(|words| words == option)?;
        self.close.as_ref().and_then(|close| close(at))
    }

    /// The message it sends where she picks `day`, or clears it with none, where it is a day
    /// she picks.
    #[must_use]
    pub fn set_date(&self, day: Option<crate::view::Date>) -> Option<M> {
        self.date
            .as_ref()
            .filter(|_| self.enabled)
            .map(|date| date(day))
    }

    /// The message it sends where its number becomes `number`, or none where she clears it,
    /// where it is a number she types.
    #[must_use]
    pub fn set_number(&self, number: Option<f64>) -> Option<M> {
        self.number
            .as_ref()
            .filter(|_| self.enabled)
            .map(|set| set(number))
    }

    /// The message it sends where it is told that it stands in the room `view`, where it is a
    /// scene that [asks](crate::view::Scene::on_view) to be told.
    #[must_use]
    pub fn stands_in(&self, view: crate::view::SceneView) -> Option<M> {
        self.viewed.as_ref().map(|viewed| viewed(view))
    }

    /// The message it sends where she moves it to `value`, where it is a number along a range.
    #[must_use]
    pub fn slide(&self, value: f64) -> Option<M> {
        self.slide
            .as_ref()
            .filter(|_| self.enabled)
            .map(|slide| slide(value))
    }

    /// The message it sends where she strikes `shortcut` with the keyboard on it.
    #[must_use]
    pub fn strike(&self, shortcut: crate::view::Shortcut) -> Option<M> {
        let at = self.keys.iter().position(|held| *held == shortcut)?;
        self.key_sends.get(at).map(|sends| sends())
    }

    /// The messages it sends where she takes hold of it, moves it `by` so far to the right and
    /// down, and lets go: one as the drag begins, one as it moves, one as it ends.
    #[must_use]
    pub fn drag(&self, by: (f64, f64)) -> Option<[M; 3]> {
        use crate::view::{Drag, DragPhase};
        let drag = self.drag.as_ref()?;
        let at = |phase, by| Drag {
            phase,
            from: (0.0, 0.0),
            by,
        };
        Some([
            drag(at(DragPhase::Began, (0.0, 0.0))),
            drag(at(DragPhase::Moved, by)),
            drag(at(DragPhase::Ended, by)),
        ])
    }

    /// The message it sends of files brought to it from outside the program, dropped on it or
    /// pasted with the keyboard in it, where it takes them.
    #[must_use]
    pub fn give_files(&self, files: Vec<std::path::PathBuf>) -> Option<M> {
        self.files.as_ref().map(|takes| takes(files))
    }

    /// The message it sends of words brought to it from outside the program, where it takes
    /// them.
    #[must_use]
    pub fn give_text(&self, words: impl Into<String>) -> Option<M> {
        self.words_in.as_ref().map(|takes| takes(words.into()))
    }

    /// The message her putting it down sends, by Escape or by a press outside it, where it is
    /// a flyout or a dialog.
    #[must_use]
    pub fn dismiss(&self) -> Option<M> {
        self.dismiss.as_ref().map(|dismiss| dismiss(()))
    }

    /// The message it sends where the keyboard comes into it from outside it, where it is told
    /// of that.
    #[must_use]
    pub fn focus_in(&self) -> Option<M> {
        self.focus_in.as_ref().map(|comes| comes(()))
    }

    /// The message it sends where Windows lays it out `wide` across and `high` down, where it
    /// is told the size it is drawn at.
    #[must_use]
    pub fn sized(&self, wide: f64, high: f64) -> Option<M> {
        self.sized.as_ref().map(|sized| sized((wide, high)))
    }

    /// The message it sends where a mouse or a pen comes over it (`over`) or has left it, where
    /// it is told of that.
    #[must_use]
    pub fn pointed(&self, over: bool) -> Option<M> {
        self.pointed.as_ref().map(|pointed| pointed(over))
    }

    /// Whether she can take hold of it and carry it onto another thing.
    #[must_use]
    pub const fn carried(&self) -> bool {
        self.carried.is_some()
    }

    /// The message `onto` sends where she carries this thing onto it and lets go: none where
    /// this is not carried, or `onto` does not take what it carries. Where `onto` is told
    /// [where](crate::view::Landed) she let go, it is told its own top left corner.
    #[must_use]
    pub fn carry_onto(&self, onto: &Self) -> Option<M> {
        self.carry_to(onto, crate::view::Landed::default())
    }

    /// The message `onto` sends where she carries this thing onto it and lets go at `landed`,
    /// in `onto`'s own measure: none where this is not carried, or `onto` does not take what it
    /// carries there.
    #[must_use]
    pub fn carry_to(&self, onto: &Self, landed: crate::view::Landed) -> Option<M> {
        self.carried_over(onto, landed)?.message
    }

    /// What `onto` answers while this is carried over it with its top left corner at `landed`,
    /// in `onto`'s own measure, before she lets go: where it would stand, what is said beside
    /// her hand, or why not here. None where this is not carried, or `onto` takes nothing.
    #[must_use]
    pub fn carried_over(
        &self,
        onto: &Self,
        landed: crate::view::Landed,
    ) -> Option<crate::view::Answer<M>> {
        let carried = self.carried.as_deref()?;
        onto.accepts
            .as_ref()
            .map(|accepts| accepts(carried, landed))
    }

    /// The message a press of its row at `at` sends, where it is a list whose rows are pressed
    /// and it has such a row.
    #[must_use]
    pub fn press_row(&self, at: usize) -> Option<M> {
        self.press_row
            .as_ref()
            .filter(|_| self.rows.is_some_and(|rows| at < rows))
            .map(|press| press(at))
    }

    /// The message it sends where she chooses the rows of `chosen` and no others, where it is a
    /// list she chooses from.
    #[must_use]
    pub fn select(&self, chosen: &crate::view::Selection) -> Option<M> {
        let rows = self.rows?;
        self.select
            .as_ref()
            .map(|select| select(chosen.within(rows)))
    }

    /// The message it sends where she opens its first chosen row, by Enter or a double press.
    #[must_use]
    pub fn open(&self) -> Option<M> {
        let first = self.chosen.as_ref()?.first()?;
        self.open.as_ref().map(|open| open(first))
    }

    /// What Ctrl+C copies from it: the lines of its chosen rows, where it gives lines.
    #[must_use]
    pub fn copied(&self) -> Option<String> {
        let (copy, chosen) = (self.copy.as_ref()?, self.chosen.as_ref()?);
        Some(
            chosen
                .iter()
                .map(|at| copy(at))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// The message the act of its menu called `act` sends, where the menu offers it now.
    #[must_use]
    pub fn take(&self, act: &str) -> Option<M> {
        let at = self.menu.iter().position(|words| words == act)?;
        self.acts.get(at)?.as_ref().map(|press| press(()))
    }

    /// What can be done to it now, each by the name of its [`Act`](crate::Act) as that act's
    /// JSON writes it: `press`, `type`, `choose` and so on. `accept` says that a thing carried
    /// may be let go on it.
    #[must_use]
    pub fn can(&self) -> Vec<&'static str> {
        let able = self.enabled;
        [
            (self.press.is_some() && able, "press"),
            (self.change.is_some() && able, "type"),
            (self.submit.is_some() && able, "enter"),
            (self.choose.is_some() && able, "choose"),
            (self.close.is_some(), "close"),
            (self.acts.iter().any(Option::is_some), "take"),
            (self.date.is_some() && able, "set date"),
            (self.number.is_some() && able, "set number"),
            (self.slide.is_some() && able, "slide"),
            (self.press_row.is_some(), "press row"),
            (self.select.is_some(), "select"),
            (self.open.is_some(), "open"),
            (!self.keys.is_empty(), "strike"),
            (self.drag.is_some(), "drag"),
            (self.carried.is_some(), "carry"),
            (self.accepts.is_some(), "accept"),
            (self.files.is_some(), "take files"),
            (self.words_in.is_some(), "take text"),
            (self.dismiss.is_some(), "dismiss"),
        ]
        .into_iter()
        .filter_map(|(can, act)| can.then_some(act))
        .collect()
    }

    /// What is said of the act of its menu called `act`, where that cannot be undone.
    #[must_use]
    pub fn irreversible_act(&self, act: &str) -> Option<&str> {
        let at = self.menu.iter().position(|words| words == act)?;
        self.warned.get(at)?.as_deref()
    }

    /// Whether a press does anything to it.
    #[must_use]
    pub const fn pressable(&self) -> bool {
        self.press.is_some() && self.enabled
    }

    /// Whether it is the thing the program calls `id`.
    #[must_use]
    pub fn is<T: std::hash::Hash + Eq + fmt::Debug + 'static>(&self, id: &T) -> bool {
        self.id.as_ref().is_some_and(|own| own.is(id))
    }

    /// Whether the keyboard can stand on it: something she presses or types in.
    #[must_use]
    pub const fn takes_keyboard(&self) -> bool {
        matches!(
            self.role,
            Role::Button
                | Role::Link
                | Role::TextField
                | Role::Checkbox
                | Role::Switch
                | Role::Choice
                | Role::Slider
                | Role::Expander
                | Role::List
                | Role::Tabs
                | Role::ToggleButton
                | Role::DateField
                | Role::NumberField
                | Role::Table
        ) && (self.enabled || self.change.is_some())
            && !self.behind
    }

    /// Whether it is of a kind the keyboard stands on, whether or not it can be used now.
    const fn takes_keyboard_kind(&self) -> bool {
        matches!(
            self.role,
            Role::Button
                | Role::Link
                | Role::TextField
                | Role::Checkbox
                | Role::Switch
                | Role::Choice
                | Role::Slider
                | Role::Expander
                | Role::List
                | Role::Tabs
                | Role::ToggleButton
                | Role::DateField
                | Role::NumberField
                | Role::Table
        )
    }

    /// Whether it stands inside what the program calls `id`.
    fn inside(&self, id: &Id) -> bool {
        let mut at = self.within.as_ref();
        while let Some(within) = at {
            if within.id == *id {
                return true;
            }
            at = within.outer.as_ref();
        }
        false
    }
}

impl<M> fmt::Debug for Thing<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Thing")
            .field("role", &self.role)
            .field("name", &self.name)
            .field("value", &self.value)
            .field("wrong", &self.wrong)
            .field("enabled", &self.enabled)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Something in a drawing that a person could not use, or that would not be drawn as written.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// A control a person reaches that has no name a screen reader can say: a button that shows
    /// no words, a field with no label. It is given one with `name`, or a field with `label`.
    Nameless {
        /// What kind of control it is.
        role: Role,
        /// How many things stand before it in the outline.
        at: usize,
    },
    /// The program calls two things by one id, so an ask of that id reaches only the first.
    IdTwice {
        /// The id, as it prints.
        id: String,
    },
    /// A length said of a view that is none: below nought, or no number. The view is drawn
    /// without it.
    NoLength {
        /// What it was said of: `width`, `min_height`.
        what: &'static str,
        /// The value, as it prints.
        value: String,
        /// Where the program said it: its file, line and column.
        said_at: String,
    },
    /// A thing she moves or carries by a pointer that answers no key and offers no menu, so
    /// that whoever uses keys alone cannot do what a hand does with it. It is given the same
    /// act with `on_key` or `menu`.
    PointerOnly {
        /// What the thing is called.
        name: String,
        /// How many things stand before it in the outline.
        at: usize,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nameless { role, at } => write!(
                formatter,
                "the {} that is thing {at} of the window has no name a screen reader can say",
                role.words()
            ),
            Self::IdTwice { id } => write!(formatter, "two things are called {id}"),
            Self::NoLength {
                what,
                value,
                said_at,
            } => write!(
                formatter,
                "{what}({value}) at {said_at} is no length: the view is drawn without it"
            ),
            Self::PointerOnly { name, at } => write!(
                formatter,
                "{name:?}, thing {at} of the window, is moved by a pointer and answers no key and offers no menu"
            ),
        }
    }
}

/// A window as a person meets it: each thing in it in the order it is read, with what it is
/// called, what it holds and what can be done to it.
///
/// It is read from the value a program's drawing returns, with no window and on any
/// system. It is what a test finds a control in to press it, what [`problems`](Self::problems) reads for
/// what a person could not use, and what a program hands a model that acts for somebody: the
/// outline printed is what stands before her, and each act a thing takes comes to the same
/// message her own hand would send.
///
/// ```
/// use pamba_windows::view::{button, column, text, text_field};
/// use pamba_windows::{Outline, Role, Window};
///
/// #[derive(Clone, Debug, PartialEq)]
/// enum Message {
///     Name(String),
///     Add,
/// }
///
/// let window = Window::new(
///     "Guests",
///     column((
///         text("2 guests"),
///         text_field("").label("Name").on_change(Message::Name),
///         button("Add").on_press(Message::Add),
///     )),
/// );
/// let outline = Outline::of(&window);
///
/// assert_eq!(outline.find("Add").map(|add| add.role), Some(Role::Button));
/// assert_eq!(outline.find("Add").and_then(|add| add.press()), Some(Message::Add));
/// assert_eq!(
///     outline.find("Name").and_then(|name| name.type_text("Asha")),
///     Some(Message::Name("Asha".into()))
/// );
/// assert_eq!(
///     outline.to_string(),
///     "window \"Guests\"\n  text \"2 guests\"\n  text field \"Name\" = \"\" (type)\n  button \"Add\" (press)\n"
/// );
/// ```
pub struct Outline<M> {
    title: String,
    language: Option<String>,
    /// The lengths said in the drawing that are none.
    wrong: Vec<crate::view::Wrong>,
    things: Vec<Thing<M>>,
    shortcuts: Vec<(crate::view::Shortcut, crate::view::Sends<M>)>,
}

impl<M> Outline<M> {
    /// The outline of `window`.
    #[must_use]
    pub fn of(window: &Window<M>) -> Self
    where
        M: 'static,
    {
        let (things, wrong) = noting(|| {
            let mut things = Vec::new();
            if let Some(dialog) = &window.dialog {
                // While a dialog stands, it is all of the window she can reach.
                asked(dialog, &mut things);
            } else {
                // What stands in the title bar is met first.
                if let Some((middle, end)) = &window.bar {
                    walk(middle, &At::default(), &mut |thing| things.push(thing));
                    walk(end, &At::default(), &mut |thing| things.push(thing));
                }
                walk(&window.content, &At::default(), &mut |thing| {
                    things.push(thing);
                });
            }
            behind_a_flyout(&mut things);
            things
        });
        // While a flyout or a dialog stands it holds the keyboard, outside what the window's
        // own keys are heard in: they answer again once it is put down.
        let in_front = things.iter().any(|thing| thing.dismiss.is_some());
        let shortcuts = if in_front {
            Vec::new()
        } else {
            window
                .shortcuts
                .iter()
                .map(|(shortcut, sends)| (*shortcut, Rc::clone(sends)))
                .collect()
        };
        Self {
            title: window.title.to_string(),
            language: window.language.as_deref().map(str::to_owned),
            wrong,
            things,
            shortcuts,
        }
    }

    /// The outline of one view, as it would stand in a window with no title.
    #[must_use]
    pub fn of_view(view: &View<M>) -> Self
    where
        M: 'static,
    {
        let (things, wrong) = noting(|| {
            let mut things = Vec::new();
            walk(view, &At::default(), &mut |thing| things.push(thing));
            behind_a_flyout(&mut things);
            things
        });
        Self {
            title: String::new(),
            language: None,
            wrong,
            things,
            shortcuts: Vec::new(),
        }
    }

    /// What the window is called.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The language the window says its words are in, by its tag, where it says one.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// The keys the window answers wherever the keyboard stands in it.
    pub fn shortcuts(&self) -> impl Iterator<Item = crate::view::Shortcut> + '_ {
        self.shortcuts.iter().map(|(shortcut, _)| *shortcut)
    }

    /// The message the window sends where she strikes `shortcut`, where it answers that key.
    #[must_use]
    pub fn strike(&self, shortcut: crate::view::Shortcut) -> Option<M> {
        self.shortcuts
            .iter()
            .find(|(held, _)| *held == shortcut)
            .map(|(_, sends)| sends())
    }

    /// Each thing in the window, in the order it is read.
    #[must_use]
    pub fn things(&self) -> &[Thing<M>] {
        &self.things
    }

    /// The first thing called exactly `name` that a person can act on, or else the first thing
    /// of any kind called so. Where a flyout stands, what is inside it is found before what is
    /// behind it.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Thing<M>> {
        let called = || self.things.iter().filter(|thing| thing.name == name);
        let reached = || called().filter(|thing| !thing.behind);
        reached()
            .find(|thing| thing.takes_keyboard_kind())
            .or_else(|| reached().next())
            .or_else(|| called().find(|thing| thing.takes_keyboard_kind()))
            .or_else(|| called().next())
    }

    /// How many things [`find`](Self::find) could mean by `name`: the things called exactly
    /// so that a person can act on and that stand behind no flyout, or where there is none
    /// such, the things of any kind called so. More than one, and a name alone does not say
    /// which.
    #[must_use]
    pub fn called(&self, name: &str) -> usize {
        let called = || self.things.iter().filter(|thing| thing.name == name);
        let reached = || called().filter(|thing| !thing.behind);
        [
            reached()
                .filter(|thing| thing.takes_keyboard_kind())
                .count(),
            reached().count(),
            called().filter(|thing| thing.takes_keyboard_kind()).count(),
            called().count(),
        ]
        .into_iter()
        .find(|&count| count > 0)
        .unwrap_or(0)
    }

    /// The flyout or the dialog that stands in front, where one does: what her Escape puts
    /// down.
    #[must_use]
    pub fn in_front(&self) -> Option<&Thing<M>> {
        self.things
            .iter()
            .rev()
            .find(|thing| thing.dismiss.is_some())
    }

    /// The first thing inside the flyout or the dialog that stands in front that the keyboard
    /// can stand on, passing over a press that cannot be undone: where the keyboard stands as it
    /// opens.
    pub(crate) fn first_in_front(&self) -> Option<&Thing<M>> {
        let at = self
            .things
            .iter()
            .rposition(|thing| thing.dismiss.is_some())?;
        let depth = self.things.get(at)?.depth;
        self.things
            .iter()
            .skip(at + 1)
            .take_while(|thing| thing.depth > depth)
            .find(|thing| thing.takes_keyboard() && thing.irreversible.is_none())
    }

    /// How many flyouts and dialogs stand, one in front of another.
    pub(crate) fn standing(&self) -> usize {
        self.things
            .iter()
            .filter(|thing| matches!(thing.role, Role::Flyout | Role::Dialog))
            .count()
    }

    /// The thing the program calls `id`.
    #[must_use]
    pub fn find_id<T: std::hash::Hash + Eq + fmt::Debug + 'static>(
        &self,
        id: &T,
    ) -> Option<&Thing<M>> {
        self.things.iter().find(|thing| thing.is(id))
    }

    /// Where the keyboard goes when it is asked to `id`: the thing called so where it takes the
    /// keyboard, and else the first thing inside what is called so that does.
    #[must_use]
    pub fn keyboard_at(&self, id: &Id) -> Option<&Thing<M>> {
        let takes = || self.things.iter().filter(|thing| thing.takes_keyboard());
        takes()
            .find(|thing| thing.id.as_ref() == Some(id))
            .or_else(|| takes().find(|thing| thing.inside(id)))
    }

    /// Whether any words in the window contain `words`.
    #[must_use]
    pub fn says(&self, words: &str) -> bool {
        self.things.iter().any(|thing| {
            thing.name.contains(words)
                || thing
                    .value
                    .as_deref()
                    .is_some_and(|value| value.contains(words))
                || thing
                    .wrong
                    .as_deref()
                    .is_some_and(|wrong| wrong.contains(words))
                || thing
                    .irreversible
                    .as_deref()
                    .is_some_and(|cannot| cannot.contains(words))
        })
    }

    /// What in the drawing a person could not use: see [`Problem`]. A case that draws each state
    /// a program can be in and finds this empty holds that every control it draws has a name.
    #[must_use]
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems: Vec<Problem> = self
            .wrong
            .iter()
            .map(|wrong| Problem::NoLength {
                what: wrong.what,
                value: wrong.value.to_string(),
                said_at: wrong.at.to_string(),
            })
            .collect();
        let mut ids: Vec<&Id> = Vec::new();
        for (at, thing) in self.things.iter().enumerate() {
            // A bar of progress and a document are met only by their names, too.
            let reached = thing.takes_keyboard_kind()
                || matches!(thing.role, Role::Progress | Role::Document);
            if reached && thing.name.trim().is_empty() {
                problems.push(Problem::Nameless {
                    role: thing.role,
                    at,
                });
            }
            let by_pointer = thing.drag.is_some() || thing.carried.is_some();
            if by_pointer && thing.keys.is_empty() && thing.menu.is_empty() {
                problems.push(Problem::PointerOnly {
                    name: thing.name.clone(),
                    at,
                });
            }
            if let Some(id) = &thing.id {
                if ids.contains(&id) {
                    problems.push(Problem::IdTwice {
                        id: format!("{id:?}"),
                    });
                } else {
                    ids.push(id);
                }
            }
        }
        problems
    }
}

impl<M> fmt::Display for Outline<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "window {:?}", self.title)?;
        for (shortcut, _) in &self.shortcuts {
            writeln!(formatter, "  key {shortcut}")?;
        }
        for thing in &self.things {
            write!(formatter, "{:width$}", "", width = 2 + 2 * thing.depth)?;
            match thing.role {
                Role::Heading(level) => write!(formatter, "heading {level} {:?}", thing.name)?,
                role => write!(formatter, "{} {:?}", role.words(), thing.name)?,
            }
            if let Some(value) = &thing.value {
                write!(formatter, " = {value:?}")?;
            }
            let mut acts: Vec<String> = Vec::new();
            if thing.press.is_some() {
                acts.push("press".to_owned());
            }
            if thing.change.is_some() {
                acts.push("type".to_owned());
            }
            if thing.submit.is_some() {
                acts.push("enter".to_owned());
            }
            if thing.choose.is_some() {
                acts.push(format!("choose: {}", thing.options.join(" | ")));
            }
            if thing.close.is_some() {
                acts.push("close a tab".to_owned());
            }
            if thing.date.is_some() {
                acts.push("pick a day".to_owned());
            }
            if thing.number.is_some() {
                acts.push("set a number".to_owned());
            }
            if thing.slide.is_some() {
                acts.push("slide".to_owned());
            }
            if thing.press_row.is_some() {
                acts.push("press a row".to_owned());
            }
            if thing.select.is_some() {
                acts.push("choose rows".to_owned());
            }
            if thing.open.is_some() {
                acts.push("open".to_owned());
            }
            if thing.drag.is_some() {
                acts.push("drag".to_owned());
            }
            if thing.carried.is_some() {
                acts.push("carry".to_owned());
            }
            if thing.accepts.is_some() {
                acts.push("take what is carried".to_owned());
            }
            if thing.files.is_some() {
                acts.push("take files".to_owned());
            }
            if thing.words_in.is_some() {
                acts.push("take words".to_owned());
            }
            if thing.dismiss.is_some() {
                acts.push("escape".to_owned());
            }
            acts.extend(thing.keys.iter().map(ToString::to_string));
            if thing.behind {
                write!(formatter, " (behind the flyout)")?;
            } else if !thing.enabled {
                write!(formatter, " (not available)")?;
            } else if !acts.is_empty() {
                write!(formatter, " ({})", acts.join(", "))?;
            }
            if let Some(wrong) = &thing.wrong {
                write!(formatter, " wrong: {wrong:?}")?;
            }
            if let Some(cannot) = &thing.irreversible {
                write!(formatter, " irreversible: {cannot:?}")?;
            }
            writeln!(formatter)?;
            for ((act, press), cannot) in thing.menu.iter().zip(&thing.acts).zip(&thing.warned) {
                write!(
                    formatter,
                    "{:width$}menu {act:?}",
                    "",
                    width = 4 + 2 * thing.depth
                )?;
                if press.is_none() {
                    write!(formatter, " (not available)")?;
                }
                if let Some(cannot) = cannot {
                    write!(formatter, " irreversible: {cannot:?}")?;
                }
                writeln!(formatter)?;
            }
        }
        Ok(())
    }
}

/// Every word `view` says, in the order read, joined by spaces: what a control or a row is called
/// by where nothing else names it. A sign, a picture and a drawn shape are said by the name the
/// program gave them. A name given to words or to what she presses is said in their place, and
/// one given to what holds other views is said before them. A view that is not shown says nothing.
fn words<M>(view: &View<M>, into: &mut String) {
    let mut add = |said: &str| {
        if !said.is_empty() {
            if !into.is_empty() {
                into.push(' ');
            }
            into.push_str(said);
        }
    };
    let said = view.attrs.get();
    if said.is_some_and(|said| said.hidden) {
        return;
    }
    let name = said.and_then(|said| said.name.as_deref());
    match &view.kind {
        Kind::Text(text) => add(name.unwrap_or(&text.words)),
        Kind::Toggle(toggle) => add(name.unwrap_or(&toggle.words)),
        Kind::Picture(picture) => add(name.unwrap_or(&picture.words)),
        Kind::Button(button) => match name {
            Some(name) => add(name),
            None => words(&button.content, into),
        },
        Kind::Badge(count) => {
            // A count alone says nothing of what is counted.
            if let Some(name) = name {
                add(name);
                add(&count.to_string());
            }
        }
        Kind::Notice(notice) => {
            add(name.unwrap_or(&notice.title));
            add(&notice.words);
        }
        Kind::Icon(_) | Kind::Shape(_) | Kind::Solid(_) | Kind::Lamp(_) | Kind::Progress(_) => {
            add(name.unwrap_or_default());
        }
        // How much there is, and what stands within a ring.
        Kind::Level(level) => {
            add(name.unwrap_or_default());
            add(&level.said());
            if let Some(content) = &level.content {
                words(content, into);
            }
        }
        // Each is a thing of its own, met apart from what it stands in.
        Kind::TextField(_)
        | Kind::Choice(_)
        | Kind::Slider(_)
        | Kind::Date(_)
        | Kind::Number(_)
        | Kind::List(_)
        | Kind::Table(_)
        | Kind::Document(_) => {}
        Kind::Empty | Kind::Spacer(_) | Kind::Divider => {}
        Kind::Expander(_)
        | Kind::Line(_)
        | Kind::Layers(_)
        | Kind::Grid(_)
        | Kind::Plan(_)
        | Kind::Scene(_)
        | Kind::Group(_)
        | Kind::Scroll(_)
        | Kind::Surface(_)
        | Kind::Mapped(_) => {
            add(name.unwrap_or_default());
            words_within(view, into);
        }
        #[cfg(windows)]
        Kind::Old(_) => {}
    }
}

/// Every word of what stands in `view`, where it holds other views.
fn words_within<M>(view: &View<M>, into: &mut String) {
    let mut each = |children: &[View<M>]| children.iter().for_each(|child| words(child, into));
    match &view.kind {
        Kind::Expander(expander) => {
            words(&expander.header, into);
            if expander.open {
                words(&expander.content, into);
            }
        }
        Kind::Line(line) => each(&line.children),
        Kind::Layers(children) => each(children),
        Kind::Grid(grid) => each(&grid.children),
        Kind::Plan(plan) => each(&plan.children),
        // What stands behind something else is not read.
        Kind::Scene(scene) if scene.backdrop => {}
        Kind::Scene(scene) => each(&scene.children),
        Kind::Group(group) => each(&group.children),
        Kind::Scroll(scroll) => words(&scroll.content, into),
        Kind::Surface(surface) => words(&surface.content, into),
        Kind::Mapped(mapped) => mapped.words(into),
        _ => {}
    }
}

/// The words of a view of any message, for a view that holds it.
pub(crate) fn words_of<M>(view: &View<M>, into: &mut String) {
    words(view, into);
}

/// What a row of a table is called: the words of each cell, a comma between two.
pub(crate) fn cells_said<M>(cells: &[View<M>]) -> String {
    let said: Vec<String> = cells
        .iter()
        .map(|cell| {
            let mut said = String::new();
            words(cell, &mut said);
            said
        })
        .collect();
    said.join(", ")
}

/// Each thing a person meets in `view`, in the order read, given to `each`.
pub(crate) fn walk<M: 'static>(view: &View<M>, at: &At, each: &mut dyn FnMut(Thing<M>)) {
    walk_itself(view, at, each);
    // What stands beside it while the program gives it is met after it, inside a thing of its
    // own that her Escape puts down.
    let Some(flyout) = view
        .attrs
        .get()
        .filter(|said| !said.hidden)
        .and_then(|said| said.flyout.as_deref())
    else {
        return;
    };
    let mut stands_at = view
        .attrs
        .get()
        .and_then(|said| said.name.as_deref())
        .map_or_else(String::new, str::to_owned);
    if stands_at.is_empty() {
        words(view, &mut stands_at);
    }
    let mut whole = blank(Role::Flyout, &stands_at, at.depth);
    let close = Rc::clone(&flyout.close);
    whole.dismiss = Some(Rc::new(move |()| close()));
    each(whole);
    let inside = At {
        depth: at.depth + 1,
        within: at.within.clone(),
    };
    walk(&flyout.content, &inside, each);
}

/// Each thing a person meets in `view` itself, apart from what stands beside it.
#[allow(
    clippy::too_many_lines,
    reason = "one arm for each kind of view, in one match that is whole, so that a kind added is a kind read"
)]
fn walk_itself<M: 'static>(view: &View<M>, at: &At, each: &mut dyn FnMut(Thing<M>)) {
    let said: Option<&AttrSet<M>> = view.attrs.get();
    // Every view is passed here, drawn or not: what it says wrongly is noted for the outline.
    if let Some(said) = said.filter(|said| !said.wrong.is_empty()) {
        WRONG.with_borrow_mut(|wrong| wrong.extend_from_slice(&said.wrong));
    }
    if said.is_some_and(|said| said.hidden) {
        return;
    }
    let name = said.and_then(|said| said.name.as_deref());
    let id = said.and_then(|said| said.id.clone());
    let depth = at.depth;
    let mut menu = Vec::new();
    if let Some(given) = said.and_then(|said| said.menu.as_ref()) {
        offered(&given.lines, "", &mut menu);
    }
    let thing = |role: Role, name: String| Thing {
        role,
        name,
        value: None,
        wrong: None,
        enabled: true,
        behind: false,
        id: id.clone(),
        depth,
        within: at.within.clone(),
        options: Vec::new(),
        menu: menu.iter().map(|(words, ..)| words.clone()).collect(),
        irreversible: None,
        press: None,
        change: None,
        submit: None,
        choose: None,
        close: None,
        date: None,
        number: None,
        slide: None,
        viewed: None,
        keys: said.map_or_default(|said| said.keys.iter().map(|(shortcut, _)| *shortcut).collect()),
        key_sends: said.map_or_default(|said| {
            said.keys
                .iter()
                .map(|(_, sends)| Rc::clone(sends))
                .collect()
        }),
        drag: said
            .and_then(|said| said.drag.clone())
            .map(|drag| -> Sent<crate::view::Drag, M> { Rc::new(move |moved| drag(moved)) }),
        carried: said.and_then(|said| said.carried.clone()),
        accepts: said.and_then(|said| said.accepts.clone()),
        files: said.and_then(|said| said.files.clone()),
        words_in: said.and_then(|said| said.words_in.clone()),
        focus_in: said
            .and_then(|said| said.focus_in.clone())
            .map(|comes| -> Sent<(), M> { Rc::new(move |()| comes()) }),
        sized: said.and_then(|said| said.sized.clone()),
        pointed: said.and_then(|said| said.pointed.clone()),
        dismiss: None,
        rows: None,
        chosen: None,
        press_row: None,
        select: None,
        open: None,
        copy: None,
        acts: menu.iter().map(|(_, press, _)| press.clone()).collect(),
        warned: menu.iter().map(|(.., cannot)| cannot.clone()).collect(),
    };
    // A container a program names is a group a screen reader says; one it does not is only its
    // children. What it holds stands inside it, by its id where it has one.
    let group = |each: &mut dyn FnMut(Thing<M>)| -> At {
        let depth = match name {
            Some(name) => {
                each(thing(Role::Group, name.to_owned()));
                depth + 1
            }
            None => depth,
        };
        At {
            depth,
            within: match &id {
                Some(id) => Some(Rc::new(Within {
                    id: id.clone(),
                    outer: at.within.clone(),
                })),
                None => at.within.clone(),
            },
        }
    };
    match &view.kind {
        Kind::Empty | Kind::Spacer(_) => {}
        // A shape, and a light on the ground, is met only where the program names what it
        // tells.
        Kind::Shape(_) | Kind::Lamp(_) => {
            if let Some(name) = name {
                each(thing(Role::Picture, name.to_owned()));
            }
        }
        // A solid that takes a press is something she presses, called by its name; one that
        // takes none is met only where the program names what it tells.
        Kind::Solid(solid) => match &solid.press {
            Some(press) => {
                let mut met = thing(Role::Button, name.unwrap_or_default().to_owned());
                let press = Rc::clone(press);
                met.press = Some(Rc::new(move |()| press()));
                each(met);
            }
            None => {
                if let Some(name) = name {
                    each(thing(Role::Picture, name.to_owned()));
                }
            }
        },
        // Several things as one: where it takes a press it is something she presses, called
        // by its name, and what stands in it with a press or a name of its own is met after it.
        Kind::Group(held) => {
            let at = match &held.press {
                Some(press) => {
                    let mut met = thing(Role::Button, name.unwrap_or_default().to_owned());
                    let press = Rc::clone(press);
                    met.press = Some(Rc::new(move |()| press()));
                    each(met);
                    At {
                        depth: depth + 1,
                        within: at.within.clone(),
                    }
                }
                None => group(each),
            };
            for child in &held.children {
                walk(child, &at, each);
            }
        }
        Kind::Text(text) => {
            let role = said
                .and_then(|said| said.heading)
                .map_or(Role::Text, Role::Heading);
            each(thing(
                role,
                name.map_or_else(|| text.words.to_string(), str::to_owned),
            ));
        }
        Kind::Button(button) => {
            let role = match button.style {
                crate::view::ButtonStyle::Link => Role::Link,
                _ => Role::Button,
            };
            each(pressed(button, name, thing(role, String::new())));
        }
        Kind::TextField(field) => {
            each(typed_in(field, name, thing(Role::TextField, String::new())));
        }
        Kind::Badge(count) => {
            // A count alone says nothing of what is counted: it is met where it is named.
            if let Some(name) = name {
                let mut met = thing(Role::Text, name.to_owned());
                met.value = Some(count.to_string());
                each(met);
            }
        }
        Kind::Picture(picture) => {
            each(thing(
                Role::Picture,
                name.unwrap_or(&picture.words).to_owned(),
            ));
        }
        Kind::Document(_) => {
            each(thing(Role::Document, name.unwrap_or_default().to_owned()));
        }
        Kind::Icon(_) | Kind::Divider => {
            // A sign is met only where the program names what it says.
            if let (Kind::Icon(_), Some(name)) = (&view.kind, name) {
                each(thing(Role::Picture, name.to_owned()));
            }
        }
        Kind::Toggle(toggle) => {
            let role = match toggle.look {
                crate::view::input::ToggleLook::Checkbox => Role::Checkbox,
                crate::view::input::ToggleLook::Switch => Role::Switch,
                crate::view::input::ToggleLook::Button => Role::ToggleButton,
            };
            let mut met = thing(role, name.unwrap_or(&toggle.words).to_owned());
            met.value = Some(if toggle.on { "on" } else { "off" }.to_owned());
            met.enabled = toggle.change.is_some();
            let on = toggle.on;
            met.press = toggle
                .change
                .clone()
                .map(|change| -> Sent<(), M> { Rc::new(move |()| change(!on)) });
            each(met);
        }
        Kind::Choice(choice) => {
            let called = name.or(choice.label.as_deref()).unwrap_or_default();
            let role = match choice.look {
                crate::view::input::ChoiceLook::Tabs => Role::Tabs,
                _ => Role::Choice,
            };
            let mut met = thing(role, called.to_owned());
            met.close.clone_from(&choice.close);
            met.options = choice.options.iter().map(ToString::to_string).collect();
            met.value = choice
                .chosen
                .and_then(|chosen| choice.options.get(chosen))
                .map(ToString::to_string);
            met.enabled = choice.choose.is_some();
            met.choose.clone_from(&choice.choose);
            each(met);
        }
        Kind::Slider(slider) => {
            let called = name.or(slider.label.as_deref()).unwrap_or_default();
            let mut met = thing(Role::Slider, called.to_owned());
            met.value = Some(slider.stands().to_string());
            met.enabled = slider.change.is_some();
            met.slide = slider
                .change
                .clone()
                .map(|change| -> Sent<f64, M> { Rc::new(move |value| change(value)) });
            each(met);
        }
        Kind::Date(field) => {
            let called = name.or(field.label.as_deref()).unwrap_or_default();
            let mut met = thing(Role::DateField, called.to_owned());
            // A day outside those she may pick is shown as no day.
            let held = field.value.filter(|day| {
                field.first.is_none_or(|first| *day >= first)
                    && field.last.is_none_or(|last| *day <= last)
            });
            met.value = Some(held.map_or_else(String::new, |day| day.to_string()));
            met.enabled = field.change.is_some();
            met.date = field
                .change
                .clone()
                .map(|change| -> Sent<_, M> { Rc::new(move |day| change(day)) });
            each(met);
        }
        Kind::Number(field) => {
            let called = name.or(field.label.as_deref()).unwrap_or_default();
            let mut met = thing(Role::NumberField, called.to_owned());
            met.value = Some(
                field
                    .value
                    .filter(|number| number.is_finite())
                    .map_or_else(String::new, |number| number.to_string()),
            );
            met.enabled = field.change.is_some();
            let (least, most) = (field.least, field.most);
            met.number = field.change.clone().map(|change| -> Sent<_, M> {
                // A number outside the least and the most is brought to the nearer.
                Rc::new(move |number: Option<f64>| {
                    change(number.filter(|number| number.is_finite()).map(|number| {
                        let number = least.map_or(number, |least| number.max(least));
                        most.map_or(number, |most| number.min(most))
                    }))
                })
            });
            each(met);
        }
        Kind::Progress(progress) => {
            let mut met = thing(Role::Progress, name.unwrap_or_default().to_owned());
            met.value = progress.share().map(|done| format!("{:.0}%", done * 100.0));
            each(met);
        }
        Kind::Level(level) => {
            let mut met = thing(Role::Progress, name.unwrap_or_default().to_owned());
            met.value = Some(level.said());
            each(met);
            if let Some(content) = &level.content {
                walk(content, at, each);
            }
        }
        Kind::Notice(notice) => {
            let mut met = thing(Role::Notice, name.unwrap_or(&notice.title).to_owned());
            met.value = Some(notice.words.to_string());
            met.press = notice
                .close
                .clone()
                .map(|close| -> Sent<(), M> { Rc::new(move |()| close()) });
            each(met);
        }
        Kind::Expander(expander) => {
            let called = name.map_or_else(
                || {
                    let mut said = String::new();
                    words(&expander.header, &mut said);
                    said
                },
                str::to_owned,
            );
            let mut met = thing(Role::Expander, called);
            met.value = Some(if expander.open { "open" } else { "shut" }.to_owned());
            let open = expander.open;
            met.press = expander
                .toggle
                .clone()
                .map(|toggle| -> Sent<(), M> { Rc::new(move |()| toggle(!open)) });
            each(met);
            if expander.open {
                let within = At {
                    depth: depth + 1,
                    within: at.within.clone(),
                };
                walk(&expander.content, &within, each);
            }
        }
        Kind::Line(line) => {
            let at = group(each);
            for child in &line.children {
                walk(child, &at, each);
            }
        }
        Kind::Layers(children) => {
            let at = group(each);
            for child in children {
                walk(child, &at, each);
            }
        }
        Kind::Grid(grid) => {
            let at = group(each);
            for child in &grid.children {
                walk(child, &at, each);
            }
        }
        Kind::Plan(plan) => {
            let at = group(each);
            for child in &plan.children {
                walk(child, &at, each);
            }
        }
        // A scene that stands behind something else is met by nobody: nothing of it is
        // pressed, reached by keys or read aloud.
        Kind::Scene(scene) if scene.backdrop => {}
        Kind::Scene(scene) => {
            // A scene the program names is a group that is told its room; one it does not
            // name is only what stands in it.
            let at = match (name, &scene.viewed) {
                (Some(name), Some(viewed)) => {
                    let mut met = thing(Role::Group, name.to_owned());
                    let viewed = Rc::clone(viewed);
                    met.viewed = Some(Rc::new(move |view| viewed(view)));
                    each(met);
                    At {
                        depth: depth + 1,
                        within: at.within.clone(),
                    }
                }
                _ => group(each),
            };
            for child in &scene.children {
                walk(child, &at, each);
            }
        }
        Kind::Scroll(scroll) => {
            let at = group(each);
            walk(&scroll.content, &at, each);
        }
        Kind::List(_) | Kind::Table(_) => {
            let (list, role, heads) = match &view.kind {
                Kind::Table(table) => (&table.list, Role::Table, table.columns.as_slice()),
                Kind::List(list) => (&**list, Role::List, [].as_slice()),
                _ => return,
            };
            let mut met = thing(role, name.unwrap_or_default().to_owned());
            met.value = Some(if heads.is_empty() {
                format!("{} rows", list.len)
            } else {
                format!("{} rows, {} columns", list.len, heads.len())
            });
            met.rows = Some(list.len);
            met.chosen.clone_from(&list.selection);
            met.press_row = list
                .press
                .clone()
                .map(|press| -> Sent<usize, M> { Rc::new(move |at| press(at)) });
            met.select = list
                .select
                .clone()
                .map(|select| -> Sent<crate::view::Selection, M> {
                    Rc::new(move |chosen| select(chosen))
                });
            met.open = list
                .open
                .clone()
                .map(|open| -> Sent<usize, M> { Rc::new(move |at| open(at)) });
            met.copy.clone_from(&list.copy);
            each(met);
            // The heads of a table are met before its rows, each a press where it orders.
            for head in heads {
                let called = head.name.as_deref().unwrap_or(&head.head);
                // A head that orders nothing is its words alone.
                let role = if head.press.is_some() {
                    Role::Button
                } else {
                    Role::Text
                };
                let mut met = thing(role, called.to_owned());
                met.depth = depth + 1;
                met.id = None;
                met.menu = Vec::new();
                met.acts = Vec::new();
                met.keys = Vec::new();
                met.key_sends = Vec::new();
                met.drag = None;
                met.press = head
                    .press
                    .clone()
                    .map(|press| -> Sent<(), M> { Rc::new(move |()| press()) });
                each(met);
            }
            // A person meets the rows in sight, and an outline the first of them.
            for row in 0..list.len.min(ROWS_READ) {
                let built = (list.row)(row);
                // The words of each cell are set apart as they are when the row is heard.
                let said = if let Kind::Table(table) = &view.kind {
                    cells_said(&(table.cells)(row))
                } else {
                    let mut said = String::new();
                    words(&built, &mut said);
                    said
                };
                let mut met = thing(Role::Row, said);
                met.depth = depth + 1;
                met.id = None;
                met.menu = Vec::new();
                met.acts = Vec::new();
                met.value = list
                    .selection
                    .as_ref()
                    .filter(|chosen| chosen.contains(row))
                    .map(|_| "chosen".to_owned());
                met.press = list
                    .press
                    .clone()
                    .map(|press| -> Sent<(), M> { Rc::new(move |()| press(row)) });
                each(met);
                let within = At {
                    depth: depth + 2,
                    within: at.within.clone(),
                };
                // What stands inside the row is met after it, apart from its plain words.
                walk_inside(&built, &within, each);
            }
        }
        Kind::Surface(surface) => {
            let at = group(each);
            walk(&surface.content, &at, each);
        }
        Kind::Mapped(mapped) => {
            let at = group(each);
            mapped.walk(&at, each);
        }
        #[cfg(windows)]
        Kind::Old(_) => {}
    }
}

/// Where a flyout stands, everything outside it is put behind it: read still, and taking no
/// act, as a press outside a flyout only puts the flyout down. Of several, the last met stands
/// in front, as one opened from inside another does.
fn behind_a_flyout<M>(things: &mut [Thing<M>]) {
    let Some(at) = things.iter().rposition(|thing| thing.role == Role::Flyout) else {
        return;
    };
    let depth = things.get(at).map_or(0, |flyout| flyout.depth);
    let inside = things
        .iter()
        .skip(at + 1)
        .take_while(|thing| thing.depth > depth)
        .count();
    for (place, thing) in things.iter_mut().enumerate() {
        if place < at || place > at + inside {
            thing.behind = true;
            thing.press = None;
            thing.change = None;
            thing.submit = None;
            thing.choose = None;
            thing.close = None;
            thing.date = None;
            thing.number = None;
            thing.slide = None;
            thing.viewed = None;
            thing.keys.clear();
            thing.key_sends.clear();
            thing.drag = None;
            thing.carried = None;
            thing.accepts = None;
            thing.files = None;
            thing.words_in = None;
            thing.focus_in = None;
            thing.sized = None;
            thing.pointed = None;
            thing.dismiss = None;
            thing.press_row = None;
            thing.select = None;
            thing.open = None;
            thing.acts.iter_mut().for_each(|act| *act = None);
        }
    }
}

/// A dialog as a person meets it: its title, what it holds, then its presses, the one that puts
/// it down last.
fn asked<M: 'static>(dialog: &crate::window::Dialog<M>, things: &mut Vec<Thing<M>>) {
    let mut whole = blank(Role::Dialog, &dialog.title, 0);
    // Escape is the press that puts it down.
    let close = Rc::clone(&dialog.close.1);
    whole.dismiss = Some(Rc::new(move |()| close()));
    things.push(whole);
    let inside = At {
        depth: 1,
        within: None,
    };
    walk(&dialog.content, &inside, &mut |thing| things.push(thing));
    let cannot = dialog.irreversible.as_deref();
    things.extend(cannot.map(|cannot| blank(Role::Text, cannot, 1)));
    let presses = [
        dialog
            .primary
            .as_ref()
            .map(|(words, press)| (words, press.clone(), cannot)),
        dialog
            .secondary
            .as_ref()
            .map(|(words, press)| (words, press.clone(), None)),
        Some((&dialog.close.0, Some(Rc::clone(&dialog.close.1)), None)),
    ];
    for (words, press, cannot) in presses.into_iter().flatten() {
        let mut met = blank(Role::Button, words, 1);
        met.irreversible = cannot.map(str::to_owned);
        met.enabled = press.is_some();
        met.press = press.map(|press| -> Sent<(), M> { Rc::new(move |()| press()) });
        things.push(met);
    }
}

/// A thing of `role` called `name`, `depth` deep, with nothing else said of it.
fn blank<M>(role: Role, name: &str, depth: usize) -> Thing<M> {
    Thing {
        role,
        name: name.to_owned(),
        value: None,
        wrong: None,
        options: Vec::new(),
        menu: Vec::new(),
        irreversible: None,
        enabled: true,
        behind: false,
        id: None,
        depth,
        within: None,
        press: None,
        change: None,
        submit: None,
        choose: None,
        close: None,
        date: None,
        number: None,
        slide: None,
        viewed: None,
        keys: Vec::new(),
        key_sends: Vec::new(),
        drag: None,
        carried: None,
        accepts: None,
        files: None,
        words_in: None,
        focus_in: None,
        sized: None,
        pointed: None,
        dismiss: None,
        rows: None,
        chosen: None,
        press_row: None,
        select: None,
        open: None,
        copy: None,
        acts: Vec::new(),
        warned: Vec::new(),
    }
}

thread_local! {
    /// The lengths that are none, met by the walk under way on this thread.
    static WRONG: std::cell::RefCell<Vec<crate::view::Wrong>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs `walked`, and gives with what it made the lengths that are none that it met.
fn noting<T>(walked: impl FnOnce() -> T) -> (T, Vec<crate::view::Wrong>) {
    let before = WRONG.take();
    let made = walked();
    (made, WRONG.replace(before))
}

/// How many rows of a list an outline reads: a person meets the rows in sight.
pub const ROWS_READ: usize = 40;

/// What stands inside a row that is more than words: each control, which a person reaches
/// inside the row.
fn walk_inside<M: 'static>(view: &View<M>, at: &At, each: &mut dyn FnMut(Thing<M>)) {
    walk(view, at, &mut |thing| {
        if !matches!(thing.role, Role::Text | Role::Heading(_)) {
            each(thing);
        }
    });
}

/// An act a menu offers: its words, what it sends where it can be taken now, and what is said of
/// it where it cannot be undone.
type Offered<M> = (String, Option<Sent<(), M>>, Option<String>);

/// What a menu offers, each act by its words with what it sends, an act inside another's list
/// written after it.
fn offered<M: 'static>(
    lines: &[crate::view::menu::MenuLine<M>],
    under: &str,
    into: &mut Vec<Offered<M>>,
) {
    use crate::view::menu::MenuLine;
    for line in lines {
        match line {
            MenuLine::Item {
                words,
                press,
                irreversible,
            } => into.push((
                format!("{under}{words}"),
                press
                    .clone()
                    .map(|press| -> Sent<(), M> { Rc::new(move |()| press()) }),
                irreversible.as_deref().map(str::to_owned),
            )),
            MenuLine::Separator => {}
            MenuLine::Submenu { words, lines } => {
                offered(lines, &format!("{under}{words} > "), into);
            }
        }
    }
}

/// A button as a person meets it: called by the name it was given, or else by its words. One
/// given a name still holds the words that stand in it, which are read after its name: a name
/// says what a press does, and must not hide what the thing pressed says.
fn pressed<M: 'static>(
    button: &crate::view::control::ButtonSpec<M>,
    name: Option<&str>,
    mut met: Thing<M>,
) -> Thing<M> {
    let mut shown = String::new();
    words(&button.content, &mut shown);
    match name {
        Some(name) => {
            name.clone_into(&mut met.name);
            if !shown.is_empty() && shown != name {
                met.value = Some(shown);
            }
        }
        None => met.name = shown,
    }
    met.irreversible = button.irreversible.as_deref().map(str::to_owned);
    // A button that opens a menu is used by its menu, and one she moves by her moving it.
    met.enabled = button.press.is_some()
        || !met.menu.is_empty()
        || met.drag.is_some()
        || met.carried.is_some()
        || !met.keys.is_empty();
    met.press = button
        .press
        .clone()
        .map(|press| -> Sent<(), M> { Rc::new(move |()| press()) });
    met
}

/// A field as a person meets it: called by the name it was given, or else by its label.
fn typed_in<M: 'static>(
    field: &crate::view::control::TextFieldSpec<M>,
    name: Option<&str>,
    mut met: Thing<M>,
) -> Thing<M> {
    met.name = name
        .or(field.label.as_deref())
        .map_or_else(String::new, str::to_owned);
    met.value = (!field.secret).then(|| field.value.to_string());
    met.wrong = field.error.as_deref().map(str::to_owned);
    met.enabled = !field.read_only;
    met.change = field
        .change
        .clone()
        .map(|change| -> Sent<String, M> { Rc::new(move |text| change(text)) });
    met.options = field
        .offers
        .iter()
        .flat_map(|offers| offers.iter())
        .map(ToString::to_string)
        .collect();
    met.choose.clone_from(&field.pick);
    met.submit = field
        .submit
        .clone()
        .filter(|_| !field.lines)
        .map(|submit| -> Sent<(), M> { Rc::new(move |()| submit()) });
    met
}

/// A thing of a part's own messages, as a thing of the whole's.
pub(crate) fn wrapped<N: 'static, M: 'static>(
    thing: Thing<N>,
    wrap: &Rc<dyn Fn(N) -> M>,
) -> Thing<M> {
    fn through<T: 'static, N: 'static, M: 'static>(
        sent: Option<Sent<T, N>>,
        wrap: &Rc<dyn Fn(N) -> M>,
    ) -> Option<Sent<T, M>> {
        sent.map(|sent| -> Sent<T, M> {
            let wrap = Rc::clone(wrap);
            Rc::new(move |value| wrap(sent(value)))
        })
    }
    Thing {
        role: thing.role,
        name: thing.name,
        value: thing.value,
        wrong: thing.wrong,
        enabled: thing.enabled,
        behind: thing.behind,
        id: thing.id,
        depth: thing.depth,
        within: thing.within,
        options: thing.options,
        menu: thing.menu,
        irreversible: thing.irreversible,
        warned: thing.warned,
        press: through(thing.press, wrap),
        change: through(thing.change, wrap),
        submit: through(thing.submit, wrap),
        choose: thing.choose.map(|choose| -> crate::view::SendsAt<M> {
            let wrap = Rc::clone(wrap);
            Rc::new(move |at| choose(at).map(|message| wrap(message)))
        }),
        close: thing.close.map(|close| -> crate::view::SendsAt<M> {
            let wrap = Rc::clone(wrap);
            Rc::new(move |at| close(at).map(|message| wrap(message)))
        }),
        date: through(thing.date, wrap),
        number: through(thing.number, wrap),
        slide: through(thing.slide, wrap),
        viewed: through(thing.viewed, wrap),
        keys: thing.keys,
        key_sends: thing
            .key_sends
            .into_iter()
            .map(|sends| -> crate::view::Sends<M> {
                let wrap = Rc::clone(wrap);
                Rc::new(move || wrap(sends()))
            })
            .collect(),
        drag: through(thing.drag, wrap),
        carried: thing.carried,
        accepts: thing.accepts.map(|accepts| -> crate::view::Accepts<M> {
            let wrap = Rc::clone(wrap);
            Rc::new(move |carried, landed| accepts(carried, landed).map(|message| wrap(message)))
        }),
        files: through(thing.files, wrap),
        words_in: through(thing.words_in, wrap),
        focus_in: through(thing.focus_in, wrap),
        sized: through(thing.sized, wrap),
        pointed: through(thing.pointed, wrap),
        dismiss: through(thing.dismiss, wrap),
        rows: thing.rows,
        chosen: thing.chosen,
        press_row: through(thing.press_row, wrap),
        select: through(thing.select, wrap),
        open: through(thing.open, wrap),
        copy: thing.copy,
        acts: thing
            .acts
            .into_iter()
            .map(|press| through(press, wrap))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::Outline;
    use crate::view::{
        Element as _, Menu, Sign, View, badge, button, card, column, icon, list, row, text,
    };
    use crate::{Dialog, Window};

    /// What the one thing of `view` is called and holds.
    fn met(view: impl Into<View<()>>) -> (String, Option<String>) {
        let outline = Outline::of_view(&view.into());
        let [thing] = outline.things() else {
            return (outline.to_string(), None);
        };
        (thing.name.clone(), thing.value.clone())
    }

    #[test]
    fn what_she_presses_is_called_by_every_name_that_stands_in_it() {
        let warned = row((icon(Sign::WARNING).name("Allergy: nuts"), text("Cake")));
        assert_eq!(met(button(warned)).0, "Allergy: nuts Cake");
        let priced = row((text("KES 1,200").name("1,200 shillings"), text("Pay")));
        assert_eq!(met(button(priced)).0, "1,200 shillings Pay");
        let counted = row((text("Orders"), badge(3).name("waiting")));
        assert_eq!(met(button(counted)).0, "Orders waiting 3");
        let held = card(text("10:00")).name("Asha's visit");
        assert_eq!(met(button(held)).0, "Asha's visit 10:00");
    }

    #[test]
    fn several_solids_as_one_thing_are_met_once_and_what_presses_by_itself_after_it() {
        use crate::view::{block, group, scene};
        // A rack she presses as one, with a lock on it that takes a press of its own; the
        // boards and what stands on them are not met by themselves.
        let rack = group((
            block(1.0, 0.1, 1.0).place(0.0, 0.5, 0.0),
            block(0.8, 0.3, 0.8).place(0.0, 0.7, 0.0),
            block(0.1, 0.1, 0.1)
                .on_press(2_u8)
                .name("The lock")
                .place(0.4, 1.0, 0.0),
        ))
        .on_press(1_u8)
        .name("Rack A");
        let view: View<u8> = scene((rack, block(1.0, 1.0, 1.0).name("A pillar"))).into();
        let outline = Outline::of_view(&view);
        let met: Vec<(&str, Option<u8>)> = outline
            .things()
            .iter()
            .map(|thing| (thing.name.as_str(), thing.press()))
            .collect();
        assert_eq!(
            met,
            [
                ("Rack A", Some(1)),
                ("The lock", Some(2)),
                ("A pillar", None)
            ]
        );
    }

    #[test]
    fn a_scene_that_stands_behind_her_work_is_met_by_nobody() {
        use crate::view::{block, layers, scene};
        let room = || {
            scene((
                block(1.2, 0.75, 0.8).on_press(4_u8).name("Table 4"),
                text("4").place(0.0, 0.8, 0.0),
            ))
            .name("The room")
        };
        // Worked in, its table is met and pressed.
        let worked: View<u8> = room().into();
        let outline = Outline::of_view(&worked);
        assert!(
            outline
                .things()
                .iter()
                .any(|thing| thing.name == "Table 4" && thing.press() == Some(4))
        );
        // Behind her tickets, only the tickets are.
        let ticket = button(text("Ready")).on_press(9_u8).name("Table 4: ready");
        let pass: View<u8> = layers((room().backdrop(), ticket)).into();
        let outline = Outline::of_view(&pass);
        let met: Vec<(&str, Option<u8>)> = outline
            .things()
            .iter()
            .map(|thing| (thing.name.as_str(), thing.press()))
            .collect();
        assert_eq!(met, [("Table 4: ready", Some(9))]);
    }

    #[test]
    fn a_view_told_of_a_pointer_over_it_says_when_it_comes_and_when_it_has_left() {
        let town = button(text("Lamu"))
            .on_pointer_over(|over| over)
            .on_press(false);
        let outline = Outline::of_view(&View::<bool>::from(town));
        let [thing] = outline.things() else {
            panic!("one thing: {outline}");
        };
        assert_eq!(thing.pointed(true), Some(true));
        assert_eq!(thing.pointed(false), Some(false));
        // A view that asked for nothing of the kind is told nothing.
        let plain = Outline::of_view(&View::<bool>::from(button(text("Malindi")).on_press(false)));
        assert_eq!(
            plain.things().first().and_then(|thing| thing.pointed(true)),
            None
        );
    }

    #[test]
    fn what_is_not_shown_is_not_said() {
        let chips = row((text("Chips"), text("Sold out").shown(false)));
        assert_eq!(met(button(chips)).0, "Chips");
    }

    #[test]
    fn a_name_given_to_a_press_leaves_what_stands_in_it_to_be_read() {
        let plate = row((icon(Sign::WARNING).name("Again"), text("No chilli")));
        assert_eq!(
            met(button(plate).name("Ribs are up")),
            ("Ribs are up".to_owned(), Some("Again No chilli".to_owned()))
        );
        assert_eq!(met(button("Pay").name("Pay")), ("Pay".to_owned(), None));
    }

    #[test]
    fn a_row_is_called_by_its_signs_too() {
        let rows = list(1, |_| {
            row((icon(Sign::WARNING).name("Late"), text("Table 4"))).into()
        });
        let outline = Outline::<()>::of_view(&rows.into());
        assert!(outline.to_string().contains("Late Table 4"), "{outline}");
    }

    #[test]
    fn what_cannot_be_undone_is_said_of_the_act_wherever_it_stands() {
        let clear = button::<()>("Clear")
            .on_press(())
            .irreversible("It all goes");
        let acts = Menu::new()
            .item("Print", ())
            .irreversible("Delete", "It cannot come back", ());
        let window: Window<()> = Window::new("Bill", column((clear, text("Asha").menu(acts))));
        let outline = Outline::of(&window);
        let clear = outline
            .find("Clear")
            .and_then(|clear| clear.irreversible.as_deref());
        assert_eq!(clear, Some("It all goes"));
        let asha = outline.find("Asha");
        let said = |act| asha.and_then(|asha| asha.irreversible_act(act));
        assert_eq!(
            (said("Print"), said("Delete")),
            (None, Some("It cannot come back"))
        );
        assert!(outline.says("It all goes"));
        let json = outline.to_json();
        assert!(json.contains(r#""irreversible":"It all goes""#), "{json}");
        assert!(
            json.contains(r#""irreversible_acts":{"Delete":"It cannot come back"}"#),
            "{json}"
        );
    }

    #[test]
    fn the_keyboard_begins_on_what_changes_nothing_where_the_act_cannot_be_undone() {
        let begins = |dialog: Dialog<()>| {
            let window = Window::new("Clients", "").dialog(Some(dialog));
            let outline = Outline::of(&window);
            outline.first_in_front().map(|first| first.name.clone())
        };
        let question = || Dialog::new("Delete Asha?", "Her visits go too.", "Keep", ());
        let deletes = question().irreversible("Delete", "It cannot be undone", ());
        assert_eq!(begins(deletes).as_deref(), Some("Keep"));
        // Of a press nothing is said of, the first has the keyboard.
        assert_eq!(
            begins(question().primary("Save", ())).as_deref(),
            Some("Save")
        );
    }
}
