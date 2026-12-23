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
    /// Things that belong together under one name.
    Group,
    /// Something drawn that tells what its name says: a shape, a chart, a picture.
    Picture,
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
            Self::Group => "group",
            Self::Picture => "picture",
        }
    }
}

/// One thing in a window as a person meets it.
pub struct Thing<'a, M> {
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
    /// Whether it can be used now.
    pub enabled: bool,
    /// The program's own name for it, where it has one.
    pub id: Option<Id>,
    /// How many named groups it stands inside.
    pub depth: usize,
    /// The ids of what it stands inside, the nearest first.
    within: Option<Rc<Within>>,
    press: Option<Sent<'a, (), M>>,
    change: Option<Sent<'a, String, M>>,
    submit: Option<Sent<'a, (), M>>,
    choose: Option<Sent<'a, usize, M>>,
    slide: Option<Sent<'a, f64, M>>,
    /// What each act of `menu` sends, in the same order; none for one that cannot be taken now.
    acts: Vec<Option<Sent<'a, (), M>>>,
}

/// What an act on a thing sends.
type Sent<'a, T, M> = Rc<dyn Fn(T) -> M + 'a>;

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

impl<M> Thing<'_, M> {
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
            .map(|choose| choose(at))
    }

    /// The message it sends where she moves it to `value`, where it is a number along a range.
    #[must_use]
    pub fn slide(&self, value: f64) -> Option<M> {
        self.slide
            .as_ref()
            .filter(|_| self.enabled)
            .map(|slide| slide(value))
    }

    /// The message the act of its menu called `act` sends, where the menu offers it now.
    #[must_use]
    pub fn take(&self, act: &str) -> Option<M> {
        let at = self.menu.iter().position(|words| words == act)?;
        self.acts.get(at)?.as_ref().map(|press| press(()))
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
        ) && (self.enabled || self.change.is_some())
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

impl<M> fmt::Debug for Thing<'_, M> {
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
pub struct Outline<'a, M> {
    title: &'a str,
    things: Vec<Thing<'a, M>>,
}

impl<'a, M: 'a> Outline<'a, M> {
    /// The outline of `window`.
    #[must_use]
    pub fn of(window: &'a Window<M>) -> Self {
        let mut outline = Self::of_view(&window.content);
        outline.title = &window.title;
        outline
    }

    /// The outline of one view, as it would stand in a window with no title.
    #[must_use]
    pub fn of_view(view: &'a View<M>) -> Self {
        let mut things = Vec::new();
        walk(view, &At::default(), &mut |thing| things.push(thing));
        Self { title: "", things }
    }

    /// What the window is called.
    #[must_use]
    pub const fn title(&self) -> &str {
        self.title
    }

    /// Each thing in the window, in the order it is read.
    #[must_use]
    pub fn things(&self) -> &[Thing<'a, M>] {
        &self.things
    }

    /// The first thing called exactly `name` that a person can act on, or else the first thing
    /// of any kind called so.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Thing<'a, M>> {
        let called = || self.things.iter().filter(|thing| thing.name == name);
        called()
            .find(|thing| thing.takes_keyboard_kind())
            .or_else(|| called().next())
    }

    /// The thing the program calls `id`.
    #[must_use]
    pub fn find_id<T: std::hash::Hash + Eq + fmt::Debug + 'static>(
        &self,
        id: &T,
    ) -> Option<&Thing<'a, M>> {
        self.things.iter().find(|thing| thing.is(id))
    }

    /// Where the keyboard goes when it is asked to `id`: the thing called so where it takes the
    /// keyboard, and else the first thing inside what is called so that does.
    #[must_use]
    pub fn keyboard_at(&self, id: &Id) -> Option<&Thing<'a, M>> {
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
        })
    }

    /// What in the drawing a person could not use: see [`Problem`]. A case that draws each state
    /// a program can be in and finds this empty holds that every control it draws has a name.
    #[must_use]
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut ids: Vec<&Id> = Vec::new();
        for (at, thing) in self.things.iter().enumerate() {
            // A picture and a bar of progress are met only by their names, too.
            let reached = thing.takes_keyboard_kind() || matches!(thing.role, Role::Progress);
            if reached && thing.name.trim().is_empty() {
                problems.push(Problem::Nameless {
                    role: thing.role,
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

impl<M> fmt::Display for Outline<'_, M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "window {:?}", self.title)?;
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
            if thing.slide.is_some() {
                acts.push("slide".to_owned());
            }
            if !thing.enabled {
                write!(formatter, " (not available)")?;
            } else if !acts.is_empty() {
                write!(formatter, " ({})", acts.join(", "))?;
            }
            if let Some(wrong) = &thing.wrong {
                write!(formatter, " wrong: {wrong:?}")?;
            }
            writeln!(formatter)?;
            for (act, press) in thing.menu.iter().zip(&thing.acts) {
                write!(formatter, "{:width$}", "", width = 4 + 2 * thing.depth)?;
                writeln!(
                    formatter,
                    "menu {act:?}{}",
                    if press.is_some() {
                        ""
                    } else {
                        " (not available)"
                    }
                )?;
            }
        }
        Ok(())
    }
}

/// Every word `view` shows, in the order read, joined by spaces: what a control is called by
/// where nothing else names it.
fn words<M>(view: &View<M>, into: &mut String) {
    let mut add = |said: &str| {
        if !said.is_empty() {
            if !into.is_empty() {
                into.push(' ');
            }
            into.push_str(said);
        }
    };
    match &view.kind {
        Kind::Text(text) => add(&text.words),
        Kind::Button(button) => words(&button.content, into),
        Kind::TextField(_)
        | Kind::Empty
        | Kind::Spacer(_)
        | Kind::Shape(_)
        | Kind::Choice(_)
        | Kind::Slider(_)
        | Kind::Progress(_)
        | Kind::Icon(_)
        | Kind::Divider => {}
        Kind::Toggle(toggle) => add(&toggle.words),
        Kind::Notice(notice) => {
            add(&notice.title);
            add(&notice.words);
        }
        Kind::Expander(expander) => {
            words(&expander.header, into);
            if expander.open {
                words(&expander.content, into);
            }
        }
        Kind::Line(line) => line.children.iter().for_each(|child| words(child, into)),
        Kind::Layers(children) => children.iter().for_each(|child| words(child, into)),
        Kind::Grid(grid) => grid.children.iter().for_each(|child| words(child, into)),
        Kind::Plan(plan) => plan.children.iter().for_each(|child| words(child, into)),
        Kind::Scroll(scroll) => words(&scroll.content, into),
        Kind::Surface(surface) => words(&surface.content, into),
        Kind::Mapped(mapped) => mapped.words(into),
        #[cfg(windows)]
        Kind::Old(_) => {}
    }
}

/// The words of a view of any message, for a view that holds it.
pub(crate) fn words_of<M>(view: &View<M>, into: &mut String) {
    words(view, into);
}

/// Each thing a person meets in `view`, in the order read, given to `each`.
#[allow(
    clippy::too_many_lines,
    reason = "one arm for each kind of view, in one match that is whole, so that a kind added is a kind read"
)]
pub(crate) fn walk<'a, M: 'a>(view: &'a View<M>, at: &At, each: &mut dyn FnMut(Thing<'a, M>)) {
    let said: Option<&AttrSet<M>> = view.attrs.get();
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
        id: id.clone(),
        depth,
        within: at.within.clone(),
        options: Vec::new(),
        menu: menu.iter().map(|(words, _)| words.clone()).collect(),
        press: None,
        change: None,
        submit: None,
        choose: None,
        slide: None,
        acts: menu.iter().map(|(_, press)| press.clone()).collect(),
    };
    // A container a program names is a group a screen reader says; one it does not is only its
    // children. What it holds stands inside it, by its id where it has one.
    let group = |each: &mut dyn FnMut(Thing<'a, M>)| -> At {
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
        // A shape is met only where the program names what it tells.
        Kind::Shape(_) => {
            if let Some(name) = name {
                each(thing(Role::Picture, name.to_owned()));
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
            };
            let mut met = thing(role, name.unwrap_or(&toggle.words).to_owned());
            met.value = Some(if toggle.on { "on" } else { "off" }.to_owned());
            met.enabled = toggle.change.is_some();
            let on = toggle.on;
            met.press = toggle
                .change
                .as_ref()
                .map(|change| -> Sent<'a, (), M> { Rc::new(move |()| change(!on)) });
            each(met);
        }
        Kind::Choice(choice) => {
            let called = name.or(choice.label.as_deref()).unwrap_or_default();
            let mut met = thing(Role::Choice, called.to_owned());
            met.options = choice.options.iter().map(ToString::to_string).collect();
            met.value = choice
                .chosen
                .and_then(|chosen| choice.options.get(chosen))
                .map(ToString::to_string);
            met.enabled = choice.choose.is_some();
            met.choose = choice
                .choose
                .as_ref()
                .map(|choose| -> Sent<'a, usize, M> { Rc::new(move |at| choose(at)) });
            each(met);
        }
        Kind::Slider(slider) => {
            let called = name.or(slider.label.as_deref()).unwrap_or_default();
            let mut met = thing(Role::Slider, called.to_owned());
            met.value = Some(slider.value.to_string());
            met.enabled = slider.change.is_some();
            met.slide = slider
                .change
                .as_ref()
                .map(|change| -> Sent<'a, f64, M> { Rc::new(move |value| change(value)) });
            each(met);
        }
        Kind::Progress(progress) => {
            let mut met = thing(Role::Progress, name.unwrap_or_default().to_owned());
            met.value = progress
                .done
                .map(|done| format!("{:.0}%", done.clamp(0.0, 1.0) * 100.0));
            each(met);
        }
        Kind::Notice(notice) => {
            let mut met = thing(Role::Notice, name.unwrap_or(&notice.title).to_owned());
            met.value = Some(notice.words.to_string());
            met.press = notice
                .close
                .as_ref()
                .map(|close| -> Sent<'a, (), M> { Rc::new(move |()| close()) });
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
                .as_ref()
                .map(|toggle| -> Sent<'a, (), M> { Rc::new(move |()| toggle(!open)) });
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
        Kind::Scroll(scroll) => {
            let at = group(each);
            walk(&scroll.content, &at, each);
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

/// What a menu offers, each act by its words with what it sends, an act inside another's list
/// written after it.
fn offered<'a, M: 'a>(
    lines: &'a [crate::view::menu::MenuLine<M>],
    under: &str,
    into: &mut Vec<(String, Option<Sent<'a, (), M>>)>,
) {
    use crate::view::menu::MenuLine;
    for line in lines {
        match line {
            MenuLine::Item { words, press } => into.push((
                format!("{under}{words}"),
                press
                    .as_ref()
                    .map(|press| -> Sent<'a, (), M> { Rc::new(move |()| press()) }),
            )),
            MenuLine::Separator => {}
            MenuLine::Submenu { words, lines } => {
                offered(lines, &format!("{under}{words} > "), into);
            }
        }
    }
}

/// A button as a person meets it: called by the name it was given, or else by its words.
fn pressed<'a, M: 'a>(
    button: &'a crate::view::control::ButtonSpec<M>,
    name: Option<&str>,
    mut met: Thing<'a, M>,
) -> Thing<'a, M> {
    met.name = name.map_or_else(
        || {
            let mut said = String::new();
            words(&button.content, &mut said);
            said
        },
        str::to_owned,
    );
    // A button that opens a menu is used by its menu.
    met.enabled = button.press.is_some() || !met.menu.is_empty();
    met.press = button
        .press
        .as_ref()
        .map(|press| -> Sent<'a, (), M> { Rc::new(move |()| press()) });
    met
}

/// A field as a person meets it: called by the name it was given, or else by its label.
fn typed_in<'a, M: 'a>(
    field: &'a crate::view::control::TextFieldSpec<M>,
    name: Option<&str>,
    mut met: Thing<'a, M>,
) -> Thing<'a, M> {
    met.name = name
        .or(field.label.as_deref())
        .map_or_else(String::new, str::to_owned);
    met.value = (!field.secret).then(|| field.value.to_string());
    met.wrong = field.error.as_deref().map(str::to_owned);
    met.enabled = !field.read_only;
    met.change = field
        .change
        .as_ref()
        .map(|change| -> Sent<'a, String, M> { Rc::new(move |text| change(text)) });
    met.submit = field
        .submit
        .as_ref()
        .filter(|_| !field.lines)
        .map(|submit| -> Sent<'a, (), M> { Rc::new(move |()| submit()) });
    met
}

/// A thing of a part's own messages, as a thing of the whole's.
pub(crate) fn wrapped<'a, N: 'a, M: 'a>(
    thing: Thing<'a, N>,
    wrap: &'a Rc<dyn Fn(N) -> M>,
) -> Thing<'a, M> {
    fn through<'a, T: 'a, N: 'a, M: 'a>(
        sent: Option<Sent<'a, T, N>>,
        wrap: &'a Rc<dyn Fn(N) -> M>,
    ) -> Option<Sent<'a, T, M>> {
        sent.map(|sent| -> Sent<'a, T, M> { Rc::new(move |value| wrap(sent(value))) })
    }
    Thing {
        role: thing.role,
        name: thing.name,
        value: thing.value,
        wrong: thing.wrong,
        enabled: thing.enabled,
        id: thing.id,
        depth: thing.depth,
        within: thing.within,
        options: thing.options,
        menu: thing.menu,
        press: through(thing.press, wrap),
        change: through(thing.change, wrap),
        submit: through(thing.submit, wrap),
        choose: through(thing.choose, wrap),
        slide: through(thing.slide, wrap),
        acts: thing
            .acts
            .into_iter()
            .map(|press| through(press, wrap))
            .collect(),
    }
}
