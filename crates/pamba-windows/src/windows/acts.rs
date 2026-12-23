//! A row of acts that keeps in view as many as its width holds and folds the rest into its own
//! menu, by Windows' measure of the words at the font, scale and text size she has.

use std::cell::{Cell, RefCell};
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;

use windows_reactor::{
    AppBarButton, Border, Brush, Button, Callback, CommandBar, Component, ComponentContext,
    ElementRef, Key, Orientation, StackPanel, Symbol, View, ViewContext,
};

use crate::windows::keys::{self, Twice};
use crate::windows::named;
use crate::windows::xaml::act_row;

/// The sign shown before an act's words: one of Windows' named signs, or one glyph of Windows'
/// icon font, in the colour of the words or a tone of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sign {
    pub(crate) value: SignValue,
    pub(crate) tone: Option<Brush>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SignValue {
    Named(Symbol),
    Glyph(char),
}

impl Sign {
    /// The glyph `glyph` of Windows' icon font, Segoe Fluent Icons where Windows has it.
    #[must_use]
    pub const fn glyph(glyph: char) -> Self {
        Self {
            value: SignValue::Glyph(glyph),
            tone: None,
        }
    }

    /// The sign drawn in `tone`, the act's words keeping theirs: a colour of Windows' theme as
    /// [`Appearance::brush`](crate::windows::ui::Appearance::brush) gives it, which under a contrast theme is
    /// the theme's own.
    #[must_use]
    pub const fn tone(mut self, tone: Brush) -> Self {
        self.tone = Some(tone);
        self
    }
}

impl From<Symbol> for Sign {
    fn from(symbol: Symbol) -> Self {
        Self {
            value: SignValue::Named(symbol),
            tone: None,
        }
    }
}

/// One act of a row: the words that name it, the press it hands back, and what else the row shows
/// of it.
#[derive(Clone, PartialEq)]
pub struct Act {
    pub(crate) words: Rc<str>,
    pub(crate) press: Callback<()>,
    pub(crate) sign: Option<Sign>,
    pub(crate) fold_order: u16,
    pub(crate) enabled: bool,
    pub(crate) foremost: bool,
    pub(crate) open: Option<bool>,
    pub(crate) name: Option<Rc<str>>,
    pub(crate) reference: Option<ElementRef>,
}

/// An act named by `words`, whose press is handed to `press` as a button's is.
#[must_use]
pub fn act(words: impl AsRef<str>, press: Callback<()>) -> Act {
    Act {
        words: Rc::from(words.as_ref()),
        press,
        sign: None,
        fold_order: 0,
        enabled: true,
        foremost: false,
        open: None,
        name: None,
        reference: None,
    }
}

impl Act {
    /// The sign shown before its words.
    #[must_use]
    pub fn sign(mut self, sign: impl Into<Sign>) -> Self {
        self.sign = Some(sign.into());
        self
    }

    /// When it folds into the row's menu where the row is short of room. Acts given an order fold
    /// before every act given none, the lowest order first, all acts of one order together; then
    /// those given none fold from the row's end. 0 is the order of an act given none. The
    /// foremost act folds after all of them.
    #[must_use]
    pub const fn fold_order(mut self, order: u16) -> Self {
        self.fold_order = order;
        self
    }

    /// Whether it takes a press: one that does not is shown greyed, in the row or its menu alike.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Whether it is the act she came to the row for: drawn as Windows' accent press, and folded
    /// after every other act of the row. One act of a row is foremost; where a drawing marks more,
    /// the first keeps the mark, the others are drawn plain, and the program is told.
    #[must_use]
    pub const fn foremost(mut self, foremost: bool) -> Self {
        self.foremost = foremost;
        self
    }

    /// Whether the form this act opens stands open. Given to an act that opens a form, and to no
    /// other: such an act is a toggle to a screen reader, on while its form stands open and off
    /// while it is closed, and an act given no `open` is a plain press. An open act keeps its own
    /// fill and is marked by the bar Windows draws beneath the item in use of a row of peers; in
    /// the row's menu it is checked. A press does not change it: the press is handed back, and the
    /// act shows open only once a drawing says so.
    #[must_use]
    pub const fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// What a screen reader calls it, where its words alone do not say which act it is, as where
    /// several rows in view offer acts of one name.
    #[must_use]
    pub fn automation_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = Some(Rc::from(name.as_ref()));
        self
    }

    /// The act as the one this drawing calls `name`, as [`Nameable::named`](crate::windows::Nameable::named)
    /// names a control. The keyboard asked of it stands on the act where it stands in the row, and
    /// on the row's menu mark where the row has folded it or it is an act of the row's menu.
    #[must_use]
    #[track_caller]
    pub fn named<K: Hash + Eq + Debug + 'static>(mut self, name: K) -> Self {
        self.reference = Some(named::component(name, Location::caller()));
        self
    }
}

impl fmt::Debug for Act {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Act")
            .field("words", &self.words)
            .field("fold_order", &self.fold_order)
            .field("enabled", &self.enabled)
            .field("foremost", &self.foremost)
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

/// An item of a row's own menu: an act, a line between items, or a menu of acts of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct RowItem(pub(crate) Item);

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Act(Act),
    Separator,
    Submenu(Submenu),
}

impl From<Act> for RowItem {
    fn from(act: Act) -> Self {
        Self(Item::Act(act))
    }
}

impl From<Submenu> for RowItem {
    fn from(submenu: Submenu) -> Self {
        Self(Item::Submenu(submenu))
    }
}

/// A line between the items of a row's menu. It is drawn only between two items the menu shows:
/// first or last in the menu, or beside another line, it is not drawn.
#[must_use]
pub fn separator() -> RowItem {
    RowItem(Item::Separator)
}

/// An item of a row's menu that opens a menu of `acts`, named by `words`.
#[derive(Clone, Debug, PartialEq)]
pub struct Submenu {
    pub(crate) words: Rc<str>,
    pub(crate) sign: Option<Sign>,
    pub(crate) acts: Rc<[Act]>,
}

/// A menu of `acts` in a row's menu, named by `words`.
#[must_use]
pub fn submenu(words: impl AsRef<str>, acts: impl IntoIterator<Item = Act>) -> Submenu {
    Submenu {
        words: Rc::from(words.as_ref()),
        sign: None,
        acts: acts.into_iter().collect(),
    }
}

impl Submenu {
    /// The sign shown before its words.
    #[must_use]
    pub fn sign(mut self, sign: impl Into<Sign>) -> Self {
        self.sign = Some(sign.into());
        self
    }
}

/// A row of acts, each its words beside its sign, in the order given from the row's leading edge.
/// The row keeps as many acts in view as its width holds and folds the rest into its own menu, by
/// Windows' measure, again at each change of its width, her scale or her text size; the menu holds
/// the folded acts in their order, then the row's own items. Her keyboard stops once at the row and moves among its acts by
/// arrow, as Windows' row has it. A press of an act is handed back as a button's is.
///
/// An act is known by its words, in the row and its menus alike: an act given words that an
/// earlier act has is not shown, and the program is told.
///
/// ```no_run
/// use pamba_windows::old::ui::{Symbol, View, act, act_row, separator, submenu};
///
/// #[derive(Clone, Debug)]
/// enum Message {
///     Charge,
///     Note,
///     Print,
///     Void,
///     CopyNumber,
/// }
///
/// // In the drawing: Charge stays longest, Print folds first, and Void and Copy are always in
/// // the menu.
/// fn acts(note_open: bool, messages: &pamba_windows::old::Messages<Message>) -> View {
///     act_row([
///         act("Charge", messages.press(Message::Charge)).sign(Symbol::Accept).foremost(true),
///         act("Add a note", messages.press(Message::Note)).sign(Symbol::Edit).open(note_open),
///         act("Print", messages.press(Message::Print)).sign(Symbol::Print).fold_order(1),
///     ])
///     .menu([
///         act("Void", messages.press(Message::Void)).into(),
///         separator(),
///         submenu("Copy", [act("Sale's number", messages.press(Message::CopyNumber))])
///             .sign(Symbol::Copy)
///             .into(),
///     ])
///     .automation_name("Sale")
///     .into()
/// }
/// ```
pub struct ActRow {
    acts: Vec<Act>,
    menu: Vec<Item>,
    compact: bool,
    name: Option<Rc<str>>,
    reference: Option<ElementRef>,
    mark: Option<ElementRef>,
    at: &'static Location<'static>,
}

/// A row of `acts`, in the order given, with nothing in its menu but what it folds.
#[must_use]
#[track_caller]
pub fn act_row(acts: impl IntoIterator<Item = Act>) -> ActRow {
    ActRow {
        acts: acts.into_iter().collect(),
        menu: Vec::new(),
        compact: false,
        name: None,
        reference: None,
        mark: None,
        at: Location::caller(),
    }
}

impl ActRow {
    /// The row's own items, after the acts it folds, in its menu.
    #[must_use]
    pub fn menu(mut self, items: impl IntoIterator<Item = RowItem>) -> Self {
        self.menu = items.into_iter().map(|item| item.0).collect();
        self
    }

    /// The row as the one this drawing calls `name`, as [`Nameable::named`](crate::windows::Nameable::named)
    /// names a control: the keyboard asked of it stands on the first act the row shows.
    #[must_use]
    #[track_caller]
    pub fn named<K: Hash + Eq + Debug + 'static>(mut self, name: K) -> Self {
        self.reference = Some(named::component(name, Location::caller()));
        self
    }

    /// The row's menu mark as what this drawing calls `name`, as
    /// [`Nameable::named`](crate::windows::Nameable::named) names a control.
    #[must_use]
    #[track_caller]
    pub fn menu_mark<K: Hash + Eq + Debug + 'static>(mut self, name: K) -> Self {
        self.mark = Some(named::component(name, Location::caller()));
        self
    }

    /// The row on a table row's line: each act Windows' own button at its compact size, 24 epx
    /// high and centred on the line, and the menu mark a button opening the same menu, so that a
    /// line 32 epx high holds the row whole. Everything else is as the row draws it.
    #[must_use]
    pub const fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// What a screen reader calls the row.
    #[must_use]
    pub fn automation_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = Some(Rc::from(name.as_ref()));
        self
    }
}

impl fmt::Debug for ActRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ActRow")
            .field("acts", &self.acts)
            .field("menu", &self.menu)
            .finish_non_exhaustive()
    }
}

/// What a drawing gives the row as drawn: the input its component compares from one drawing to
/// the next.
#[derive(Clone, PartialEq)]
pub(crate) struct Given {
    /// What the row's places know it by, where any act or its mark has a place.
    pub(crate) stand: Option<Stand>,
    pub(crate) acts: Rc<[Act]>,
    pub(crate) menu: Rc<[Item]>,
    pub(crate) compact: bool,
    pub(crate) name: Option<Rc<str>>,
}

/// What a row given `acts` and `menu` draws: each act whose words no earlier act of the row, its
/// menu or a submenu has, the foremost mark on the first act given it alone, and the menu's lines
/// between two items only. Gives the words given more than once and how many acts were marked
/// foremost.
pub(crate) fn drawn(acts: Vec<Act>, menu: Vec<Item>) -> (Vec<Act>, Vec<Item>, Vec<Twice>, u32) {
    let mut taken: Vec<Rc<str>> = Vec::new();
    let mut twice: Vec<Twice> = Vec::new();
    let mut known = |words: &Rc<str>| {
        if taken.contains(words) {
            let key = Key::from(words.to_string());
            match twice.iter_mut().find(|told| told.key == key) {
                Some(told) => told.times += 1,
                None => twice.push(Twice { key, times: 2 }),
            }
            false
        } else {
            taken.push(Rc::clone(words));
            true
        }
    };
    let mut foremost = 0_u32;
    let acts: Vec<Act> = acts
        .into_iter()
        .filter(|act| known(&act.words))
        .map(|mut act| {
            if act.foremost {
                foremost += 1;
                act.foremost = foremost == 1;
            }
            act
        })
        .collect();
    let mut items: Vec<Item> = Vec::new();
    for item in menu {
        let kept = match item {
            Item::Act(act) => known(&act.words).then(|| Item::Act(plain(act))),
            Item::Separator => Some(Item::Separator),
            Item::Submenu(submenu) => known(&submenu.words).then(|| {
                let acts: Vec<Act> = submenu
                    .acts
                    .iter()
                    .filter(|act| known(&act.words))
                    .cloned()
                    .map(plain)
                    .collect();
                Item::Submenu(Submenu {
                    acts: acts.into(),
                    ..submenu
                })
            }),
        };
        if let Some(kept) = kept {
            let line = matches!(kept, Item::Separator);
            let after_line = matches!(items.last(), None | Some(Item::Separator));
            if !(line && after_line) {
                items.push(kept);
            }
        }
    }
    if matches!(items.last(), Some(Item::Separator)) {
        items.pop();
    }
    (acts, items, twice, foremost)
}

/// An act of a menu: no menu item is foremost or open.
fn plain(mut act: Act) -> Act {
    act.foremost = false;
    act.open = None;
    act
}

impl From<ActRow> for View {
    fn from(row: ActRow) -> Self {
        let (acts, menu, twice, foremost) = drawn(row.acts, row.menu);
        keys::tell_acts(row.at, twice);
        if foremost > 1 {
            keys::tell_foremost(row.at, foremost);
        }
        if crate::windows::refusal::reading() {
            crate::windows::refusal::inside(
                || "Act row".to_owned(),
                &read(&acts, row.compact),
                true,
            );
        }
        let stand = routes(&acts, &menu, row.mark.as_ref());
        let shown = Self::component::<Shown>(Given {
            stand,
            acts: acts.into(),
            menu: menu.into(),
            compact: row.compact,
            name: row.name,
        });
        match row.reference {
            // A place's border passes the keyboard asked of it to the row's first act in view.
            Some(reference) => Border::new().element_ref(&reference).content(shown).into(),
            None => shown,
        }
    }
}

/// The bar Windows draws of `acts`, or the buttons where the row is `compact`, each by the name a
/// screen reader says for it, for a reading of the drawing: the row draws its own once it is
/// applied. The menu's items stand in a menu closed until she opens it.
fn read(acts: &[Act], compact: bool) -> View {
    if compact {
        let presses: Vec<View> = acts
            .iter()
            .map(|act| {
                let press = Button::new().content(&*act.words);
                match act.name.as_deref().filter(|name| !name.is_empty()) {
                    Some(name) => press.automation_name(name).into(),
                    None => press.into(),
                }
            })
            .collect();
        return StackPanel::new()
            .orientation(Orientation::Horizontal)
            .children(presses)
            .into();
    }
    let commands: Vec<View> = acts
        .iter()
        .map(|act| {
            let command = AppBarButton::new().label(&*act.words);
            // The row writes an empty name, which Windows takes as none.
            match act.name.as_deref().filter(|name| !name.is_empty()) {
                Some(name) => command.automation_name(name).into(),
                None => command.into(),
            }
        })
        .collect();
    CommandBar::new().primary_commands(commands).into()
}

/// What the keyboard asked of an act's place stands on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The act of these words where it stands in the row, else the row's menu mark.
    Act(Rc<str>),
    /// The row's menu mark.
    Mark,
}

/// Where the places of a row's acts find it: the tag of the row that gives them, which the row writes
/// as it is made and whenever a drawing changes what it holds. A row's tag never follows its places,
/// which may move from one row to another between drawings.
#[derive(Clone, Default)]
pub(crate) struct Stand(Rc<RefCell<Option<Rc<str>>>>);

impl PartialEq for Stand {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A place an act row's drawing gave, where its row is found, what the place is, and whether the
/// newest drawing gave it.
struct Route {
    reference: ElementRef,
    row: Stand,
    target: Target,
    drawn: bool,
}

thread_local! {
    static ROUTES: RefCell<Vec<Route>> = const { RefCell::new(Vec::new()) };
}

/// Keeps the places of a row's acts and its menu mark, and gives where they find the row: the stand
/// any of them had at the drawing before, where no other row of this drawing has taken it, else a
/// new one. Gives none where the row gives no place.
fn routes(acts: &[Act], menu: &[Item], mark: Option<&ElementRef>) -> Option<Stand> {
    let mut given: Vec<(ElementRef, Target)> = acts
        .iter()
        .filter_map(|act| {
            let reference = act.reference.clone()?;
            Some((reference, Target::Act(Rc::clone(&act.words))))
        })
        .collect();
    for item in menu {
        match item {
            Item::Act(act) => given.extend(act.reference.clone().map(|held| (held, Target::Mark))),
            Item::Submenu(submenu) => given.extend(
                submenu
                    .acts
                    .iter()
                    .filter_map(|act| act.reference.clone().map(|held| (held, Target::Mark))),
            ),
            Item::Separator => {}
        }
    }
    given.extend(mark.map(|held| (held.clone(), Target::Mark)));
    if given.is_empty() {
        return None;
    }
    Some(ROUTES.with_borrow_mut(|routes| {
        let row = routes
            .iter()
            .filter(|route| given.iter().any(|(held, _)| held == &route.reference))
            .find(|route| {
                !routes
                    .iter()
                    .any(|taken| taken.drawn && taken.row == route.row)
            })
            .map_or_default(|route| route.row.clone());
        for (reference, target) in given {
            match routes.iter_mut().find(|route| route.reference == reference) {
                Some(route) => {
                    route.row = row.clone();
                    route.target = target;
                    route.drawn = true;
                }
                None => routes.push(Route {
                    reference,
                    row: row.clone(),
                    target,
                    drawn: true,
                }),
            }
        }
        row
    }))
}

/// The tag of the row and what of it the place `reference` is, where a recent drawing gave that
/// place to an act or a row's menu mark, and the row has been made.
pub(crate) fn route_of(reference: &ElementRef) -> Option<(Rc<str>, Target)> {
    ROUTES.with_borrow(|routes| {
        routes
            .iter()
            .find(|route| &route.reference == reference)
            .and_then(|route| Some((route.row.0.borrow().clone()?, route.target.clone())))
    })
}

/// A drawing begins: the places the drawing before it did not give are let go, so the places kept
/// are those of the two newest drawings at most.
pub(crate) fn drawing() {
    ROUTES.with_borrow_mut(|routes| {
        routes.retain(|route| route.drawn);
        for route in routes.iter_mut() {
            route.drawn = false;
        }
    });
}

/// The window has gone.
pub(crate) fn gone() {
    ROUTES.with_borrow_mut(Vec::clear);
}

/// The row as drawn: Windows' command bar, which the layer builds inside a border of the drawing
/// and writes to once each drawing of it stands.
struct Shown {
    /// The tag the layer finds the row by, its own for its life.
    tag: Rc<str>,
}

impl Shown {
    /// The places `input` gives find this row from now on.
    fn stands(&self, input: &Given) {
        if let Some(stand) = &input.stand {
            stand.0.replace(Some(Rc::clone(&self.tag)));
        }
    }
}

thread_local! {
    static ROWS: Cell<u64> = const { Cell::new(0) };
}

impl Drop for Shown {
    fn drop(&mut self) {
        act_row::gone(&self.tag);
    }
}

impl Component for Shown {
    type Input = Given;
    type Message = ();

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let row = ROWS.get();
        ROWS.set(row.wrapping_add(1));
        let shown = Self {
            tag: Rc::from(format!("pamba-windows-row-{row}")),
        };
        shown.stands(input);
        shown
    }

    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        self.stands(input);
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, given) = (Rc::clone(&self.tag), input.clone());
        // Once the drawing stands; again whenever a drawing changes what the row holds.
        context.use_effect("pamba-windows: a row of acts", input.clone(), move || {
            act_row::draw(&tag, given);
            None
        });
        Border::new().automation_id(&*self.tag).into()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use windows_reactor::{Callback, ElementRef, Key, Symbol};

    use super::{
        Act, Given, Item, Shown, Target, act, drawing, drawn, route_of, routes, separator, submenu,
    };

    fn named(words: &str) -> Act {
        act(words, Callback::new(|()| {}))
    }

    fn words(acts: &[Act]) -> Vec<&str> {
        acts.iter().map(|act| &*act.words).collect()
    }

    fn menu_words(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                Item::Act(act) => act.words.to_string(),
                Item::Separator => "|".to_owned(),
                Item::Submenu(submenu) => {
                    format!("{}>{}", submenu.words, words(&submenu.acts).join(","))
                }
            })
            .collect()
    }

    #[test]
    fn an_act_whose_words_an_earlier_one_has_is_left_out_and_told() {
        let (acts, menu, twice, _) = drawn(
            vec![
                named("Charge"),
                named("Charge").fold_order(4),
                named("Refund"),
            ],
            vec![named("Refund").into(), named("Void").into()]
                .into_iter()
                .map(|item: super::RowItem| item.0)
                .collect(),
        );
        assert_eq!(words(&acts), ["Charge", "Refund"]);
        assert_eq!(
            acts.first().map(|act| act.fold_order),
            Some(0),
            "the first given stands"
        );
        assert_eq!(
            menu_words(&menu),
            ["Void"],
            "a menu item named as an act of the row"
        );
        let told: Vec<(Key, u32)> = twice
            .iter()
            .map(|told| (told.key.clone(), told.times))
            .collect();
        assert_eq!(
            told,
            [
                (Key::from("Charge".to_owned()), 2),
                (Key::from("Refund".to_owned()), 2)
            ]
        );
    }

    #[test]
    fn an_act_of_a_submenu_is_known_by_its_words_across_the_row() {
        let (_, menu, twice, _) = drawn(
            vec![named("Print")],
            vec![submenu("Copy", [named("Number"), named("Print"), named("Number")]).into()]
                .into_iter()
                .map(|item: super::RowItem| item.0)
                .collect(),
        );
        assert_eq!(menu_words(&menu), ["Copy>Number"]);
        assert_eq!(twice.len(), 2, "Print and Number each told once");
        assert!(twice.iter().all(|told| told.times == 2));
    }

    #[test]
    fn the_foremost_mark_stays_on_the_first_act_given_it_and_the_count_is_told() {
        let (acts, _, _, foremost) = drawn(
            vec![
                named("Charge").foremost(true),
                named("Refund"),
                named("Void").foremost(true),
                named("Print").foremost(true),
            ],
            Vec::new(),
        );
        let marked: Vec<bool> = acts.iter().map(|act| act.foremost).collect();
        assert_eq!(marked, [true, false, false, false]);
        assert_eq!(foremost, 3);
        let (acts, _, _, foremost) = drawn(
            vec![named("Refund"), named("Charge").foremost(true)],
            Vec::new(),
        );
        assert_eq!(foremost, 1);
        assert!(
            acts.get(1).is_some_and(|act| act.foremost),
            "a mark given once stands"
        );
    }

    #[test]
    fn a_line_is_drawn_only_between_two_items() {
        let items = |given: Vec<super::RowItem>| {
            drawn(Vec::new(), given.into_iter().map(|item| item.0).collect()).1
        };
        assert_eq!(
            menu_words(&items(vec![separator(), named("Void").into(), separator()])),
            ["Void"],
            "first and last"
        );
        assert_eq!(
            menu_words(&items(vec![
                named("Void").into(),
                separator(),
                separator(),
                submenu("Copy", [named("Number")]).sign(Symbol::Copy).into(),
            ])),
            ["Void", "|", "Copy>Number"],
            "beside another"
        );
        assert_eq!(
            menu_words(&items(vec![
                named("Void").into(),
                separator(),
                named("Void").into()
            ])),
            ["Void"],
            "beside an item left out, so last"
        );
        assert_eq!(items(vec![separator(), separator()]), Vec::<Item>::new());
    }

    /// An act of `words` whose place is `place`.
    fn placed(words: &str, place: &ElementRef) -> Act {
        Act {
            reference: Some(place.clone()),
            ..named(words)
        }
    }

    /// The row `row` drawn with `acts`.
    fn draws(row: &Shown, acts: Vec<Act>) {
        row.stands(&Given {
            stand: routes(&acts, &[], None),
            acts: acts.into(),
            menu: Rc::new([]),
            compact: false,
            name: None,
        });
    }

    fn row(tag: &str) -> Shown {
        Shown { tag: Rc::from(tag) }
    }

    fn found(place: &ElementRef) -> Option<(String, Target)> {
        route_of(place).map(|(row, target)| (row.to_string(), target))
    }

    fn at(row: &str, words: &str) -> (String, Target) {
        (row.to_owned(), Target::Act(Rc::from(words)))
    }

    #[test]
    fn a_place_that_moves_from_one_row_to_another_and_back_is_found_at_the_row_that_gives_it() {
        let (sale, client) = (row("sale"), row("client"));
        let begins = ElementRef::new();
        for _ in 0..2 {
            drawing();
            draws(&sale, vec![placed("Charge", &begins)]);
            draws(&client, vec![named("Call")]);
            assert_eq!(found(&begins), Some(at("sale", "Charge")));
            drawing();
            draws(&sale, vec![named("Charge")]);
            draws(&client, vec![placed("Call", &begins)]);
            assert_eq!(found(&begins), Some(at("client", "Call")));
        }
    }

    #[test]
    fn a_row_given_other_acts_at_other_places_is_found_by_them() {
        let sale = row("sale");
        let (charge, refund) = (ElementRef::new(), ElementRef::new());
        drawing();
        draws(&sale, vec![placed("Charge", &charge)]);
        drawing();
        draws(&sale, vec![placed("Refund", &refund)]);
        assert_eq!(found(&refund), Some(at("sale", "Refund")));
    }

    #[test]
    fn places_one_row_gave_are_found_apart_once_two_rows_give_them() {
        let (sale, client) = (row("sale"), row("client"));
        let (charge, call) = (ElementRef::new(), ElementRef::new());
        drawing();
        draws(
            &sale,
            vec![placed("Charge", &charge), placed("Call", &call)],
        );
        for _ in 0..2 {
            drawing();
            draws(&client, vec![placed("Call", &call)]);
            draws(&sale, vec![placed("Charge", &charge)]);
            assert_eq!(found(&charge), Some(at("sale", "Charge")));
            assert_eq!(found(&call), Some(at("client", "Call")));
        }
    }

    #[test]
    fn a_menu_act_is_never_foremost_or_open() {
        let (_, menu, _, foremost) = drawn(
            Vec::new(),
            vec![named("Void").foremost(true).open(true).into()]
                .into_iter()
                .map(|item: super::RowItem| item.0)
                .collect(),
        );
        assert_eq!(foremost, 0);
        let Some(Item::Act(void)) = menu.first() else {
            panic!("Void is drawn in the menu");
        };
        assert!(!void.foremost);
        assert_eq!(void.open, None);
    }
}
