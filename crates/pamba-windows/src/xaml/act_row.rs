//! A row of acts as Windows' own command bar, built and written to by the layer inside the border
//! its drawing gives, once the drawing stands. The reactor makes no toggle press, no press in
//! Windows' accent standing in a command bar, and no act with a menu of its own, which a row holds.
//! The bar is found again by its border's tag at each write.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use windows_core::{HSTRING, IInspectable, IUnknown, Interface as _};
use windows_reactor::{Brush, Callback, ElementRef};

use super::bindings::{
    AppBar, AppBarButton, AppBarElementContainer, AppBarSeparator, AppBarToggleButton,
    AutomationProperties, Border, ButtonBase, CommandBar, CommandBarDefaultLabelPosition,
    ContentControl, Control, DependencyObject, FocusManager, FocusState, FrameworkElement,
    HorizontalAlignment, ICommandBarElement, IconElement, MenuFlyout, MenuFlyoutItem,
    MenuFlyoutItemBase, Panel, ToggleButton, ToolTipService, UIElement, VerticalAlignment,
    Visibility, VisualTreeHelper, XamlReader,
};
use super::{lay_out, onward, root, seen, tagged, when_reached};
use crate::acts::{Act, Given, Item, Sign, SignValue, Submenu, Target};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

/// How an act stands in the row or its menu, which decides the element Windows draws it with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Plain,
    Toggle,
    Foremost,
    ForemostToggle,
    Separator,
    Submenu,
}

/// What of an item its element is made with: an element is written to in place while its shape
/// stands, and made again where it changes.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shape {
    pub(super) kind: Kind,
    pub(super) words: Rc<str>,
    sign: Option<Sign>,
    /// A submenu's acts, by their words and signs.
    beneath: Vec<(Rc<str>, Option<Sign>)>,
}

impl Shape {
    pub(super) fn of_act(act: &Act) -> Self {
        let kind = match (act.foremost, act.open.is_some()) {
            (false, false) => Kind::Plain,
            (false, true) => Kind::Toggle,
            (true, false) => Kind::Foremost,
            (true, true) => Kind::ForemostToggle,
        };
        Self {
            kind,
            words: Rc::clone(&act.words),
            sign: act.sign,
            beneath: Vec::new(),
        }
    }

    fn of_item(item: &Item) -> Self {
        match item {
            Item::Act(act) => Self::of_act(act),
            Item::Separator => Self {
                kind: Kind::Separator,
                words: Rc::from(""),
                sign: None,
                beneath: Vec::new(),
            },
            Item::Submenu(submenu) => Self {
                kind: Kind::Submenu,
                words: Rc::clone(&submenu.words),
                sign: submenu.sign,
                beneath: submenu
                    .acts
                    .iter()
                    .map(|act| (Rc::clone(&act.words), act.sign))
                    .collect(),
            },
        }
    }
}

/// What the layer keeps of a row standing in the window: the shapes its elements were made with,
/// the presses and open states its acts hand back and show, by their words, and the orders written.
#[derive(Default)]
struct Held {
    acts: Vec<Shape>,
    /// The name each act was given, by the reference it stands for.
    names: Vec<Option<ElementRef>>,
    menu: Vec<Shape>,
    presses: HashMap<Rc<str>, Callback<()>>,
    open: HashMap<Rc<str>, bool>,
    orders: Vec<i32>,
    /// Whether the menu mark's tip has been written since Windows applied the bar's template.
    tipped: bool,
}

thread_local! {
    static ROWS: RefCell<HashMap<Rc<str>, Held>> = RefCell::new(HashMap::new());
    /// Whether a row's acts are being made: Windows' move off an act made anew is held back, and
    /// the row lands the keyboard itself.
    static PATCHING: Cell<bool> = const { Cell::new(false) };
    /// The act that held the keyboard as Windows began to fold a row's acts or put them back, by
    /// its row's tag and its words: Windows' move off it is held back until the row is laid out,
    /// and the row lands the keyboard on it then.
    static REFOLDING: RefCell<Option<(Rc<str>, Rc<str>)>> = const { RefCell::new(None) };
    /// The act Windows will give the keyboard back to as a row is next laid out, by the row's tag,
    /// kept where a step's ask was coming as the row's acts changed under the keyboard.
    static GIVING_BACK: RefCell<Option<(Rc<str>, IUnknown)>> = const { RefCell::new(None) };
}

/// The act holding the keyboard in the row tagged `tag` as its acts change: Windows keeps an act
/// that is its own item and focuses it again as the bar is next arranged
/// (`CommandBar_Partial.cpp` 445-457, 1840-1844, 3263-3268 and 4020-4089 at `microsoft-ui-xaml`
/// main of 2026-11-21), after a step's ask may already have taken the keyboard elsewhere. Where
/// such an ask is coming, that move is kept from it ([`gives_back_against_ask`]) until the row has
/// been laid out.
fn giving_back(tag: &str, held: Option<&ICommandBarElement>) {
    if !super::ask_waits() {
        return;
    }
    if let Some(held) = held.and_then(|held| held.cast::<IUnknown>().ok()) {
        GIVING_BACK.set(Some((Rc::from(tag), held)));
    }
}

/// Whether the keyboard leaving `from` for `to` is Windows giving it back to a row's act after a
/// step's ask took it from there ([`giving_back`]): the act it gives back to is not the one it
/// leaves.
pub(crate) fn gives_back_against_ask(from: Option<&IUnknown>, to: Option<&IUnknown>) -> bool {
    GIVING_BACK.with_borrow(|giving| {
        giving
            .as_ref()
            .is_some_and(|(_, act)| to == Some(act) && from != Some(act))
    })
}

/// Whether a row's acts are being made, or folded or put back by Windows.
pub(crate) fn patching() -> bool {
    PATCHING.get() || REFOLDING.with_borrow(Option::is_some) || super::compact::patching()
}

/// The act of a row that held the keyboard before a drawing made it anew: its place, its words and
/// its name, as the drawing before gave them.
pub(super) struct Holding<'a> {
    pub(super) index: usize,
    pub(super) words: &'a str,
    pub(super) name: Option<&'a ElementRef>,
}

/// Which of the acts `now`, each by its words and its name, the keyboard goes to when a drawing
/// made anew the act `held` that held it: the narrowest name first, so the act the drawing gives
/// that act's name, else the act of its words, else the act now in its place, else the one before.
pub(super) fn landing(held: &Holding<'_>, now: &[(&str, Option<&ElementRef>)]) -> Option<usize> {
    held.name
        .and_then(|name| now.iter().position(|(_, given)| *given == Some(name)))
        .or_else(|| now.iter().position(|(words, _)| *words == held.words))
        .or_else(|| (held.index < now.len()).then_some(held.index))
        .or_else(|| now.len().checked_sub(1))
}

/// The place in `row` of the act holding the keyboard, with its element.
fn holding(
    row: &windows_collections::IObservableVector<ICommandBarElement>,
) -> Option<(usize, ICommandBarElement)> {
    let focused = root()
        .and_then(|window| FocusManager::GetFocusedElementWithRoot(&window).ok())
        .and_then(|focused| focused.cast::<DependencyObject>().ok())?;
    let size = row.Size().ok()?;
    (0..size).find_map(|at| {
        let element = row.GetAt(at).ok()?;
        let object = element.cast::<DependencyObject>().ok()?;
        let mut climbing = Some(focused.clone());
        while let Some(here) = climbing {
            if here == object {
                return Some((usize::try_from(at).ok()?, element));
            }
            climbing = VisualTreeHelper::GetParent(&here).ok();
        }
        None
    })
}

/// The orders Windows folds the acts by: each act's own, except that where an act is foremost,
/// every other act folds before it. Windows folds acts given an order before acts given none, and
/// those from the row's end (`CommandBar_Partial.cpp`, `microsoft-ui-xaml` 7cc6dcc), so the acts
/// given none are given orders past every given one, the last act the lowest, and the foremost act
/// keeps none.
pub(super) fn orders(acts: &[Act]) -> Vec<i32> {
    let own = |act: &Act| i32::from(act.fold_order);
    if !acts.iter().any(|act| act.foremost) {
        return acts.iter().map(own).collect();
    }
    let past = acts.iter().map(own).max().unwrap_or(0) + 1;
    let mut from_end = 0;
    let mut given: Vec<i32> = acts
        .iter()
        .rev()
        .map(|act| {
            if act.foremost {
                0
            } else if act.fold_order == 0 {
                from_end += 1;
                past + from_end - 1
            } else {
                own(act)
            }
        })
        .collect();
    given.reverse();
    given
}

/// Writes the row tagged `tag` as `given` draws it, making Windows' command bar in its border the
/// first time: once the window's root is known, since the border is found from it. Does nothing
/// where the border is not in the window's content.
pub(crate) fn draw(tag: &str, given: &Given) {
    if given.compact {
        super::compact::draw(tag, given);
        return;
    }
    if root().is_none() {
        let (tag, given) = (tag.to_owned(), given.clone());
        when_reached(move || draw(&tag, &given));
        return;
    }
    let Some(border) = tagged(tag).and_then(|border| border.cast::<Border>().ok()) else {
        return;
    };
    let tag: Rc<str> = Rc::from(tag);
    let Some(bar) = bar_in(&tag, &border) else {
        return;
    };
    if let Ok(object) = bar.cast::<DependencyObject>() {
        let _ = AutomationProperties::SetName(
            &object,
            &HSTRING::from(given.name.as_deref().unwrap_or("")),
        );
    }
    let acts: Vec<Shape> = given.acts.iter().map(Shape::of_act).collect();
    let menu: Vec<Shape> = given.menu.iter().map(Shape::of_item).collect();
    let orders = orders(&given.acts);
    let names: Vec<Option<ElementRef>> =
        given.acts.iter().map(|act| act.reference.clone()).collect();
    let (held_acts, held_names, held_menu, held_orders) = ROWS.with_borrow_mut(|rows| {
        let held = rows.entry(Rc::clone(&tag)).or_default();
        held.presses = presses(given);
        held.open = given
            .acts
            .iter()
            .filter_map(|act| act.open.map(|open| (Rc::clone(&act.words), open)))
            .collect();
        (
            std::mem::replace(&mut held.acts, acts.clone()),
            std::mem::replace(&mut held.names, names),
            std::mem::replace(&mut held.menu, menu.clone()),
            std::mem::replace(&mut held.orders, orders.clone()),
        )
    });
    let mut made_anew = None;
    if let Ok(row) = bar.PrimaryCommands() {
        let made = |index: usize| {
            given
                .acts
                .get(index)
                .and_then(|act| act_element(&tag, act).ok())
        };
        let held = holding(&row);
        if held_acts != acts {
            giving_back(&tag, held.as_ref().map(|(_, element)| element));
        }
        PATCHING.set(true);
        patch(&row, &held_acts, &acts, made);
        PATCHING.set(false);
        for (index, act) in given.acts.iter().enumerate() {
            if let Ok(element) = row.GetAt(u32::try_from(index).unwrap_or(u32::MAX)) {
                write_act(&element, act, orders.get(index).copied().unwrap_or(0));
            }
        }
        made_anew = held.filter(|(index, element)| {
            row.GetAt(u32::try_from(*index).unwrap_or(u32::MAX))
                .is_ok_and(|now| now != *element)
                || row
                    .Size()
                    .is_ok_and(|size| usize::try_from(size).is_ok_and(|size| size <= *index))
        });
    }
    if let Ok(menu_row) = bar.SecondaryCommands() {
        let made = |index: usize| {
            given
                .menu
                .get(index)
                .and_then(|item| item_element(&tag, item).ok())
        };
        patch(&menu_row, &held_menu, &menu, made);
        for (index, item) in given.menu.iter().enumerate() {
            if let Ok(element) = menu_row.GetAt(u32::try_from(index).unwrap_or(u32::MAX)) {
                write_item(&element, item);
            }
        }
    }
    // An act kept whose order changed is not folded again by Windows by itself; turning the fold
    // off and on has Windows put every act back and fold again (`CommandBar_Partial.cpp` 214-221 at
    // `microsoft-ui-xaml` 7cc6dcc).
    let kept = held_acts.len().min(acts.len());
    if held_acts.get(..kept) == acts.get(..kept) && held_orders.get(..kept) != orders.get(..kept) {
        let _ = bar.SetIsDynamicOverflowEnabled(false);
        let _ = bar.SetIsDynamicOverflowEnabled(true);
    }
    marks(&tag, &bar);
    if let Some((index, _)) = made_anew {
        land(&tag, index, &held_acts, &held_names, given);
    }
}

/// The bar in `border`, made there where it holds none, letting go of what a row drawn compact
/// there before kept.
fn bar_in(tag: &Rc<str>, border: &Border) -> Option<CommandBar> {
    if let Some(bar) = border
        .Child()
        .ok()
        .and_then(|child| child.cast::<CommandBar>().ok())
    {
        return Some(bar);
    }
    super::compact::gone(tag);
    ROWS.with_borrow_mut(|rows| rows.remove(tag));
    made_bar(tag, border).ok()
}

/// The act at `index` that held the keyboard was made anew by the drawing `given`, which drew
/// `held_acts` named `held_names` before: the keyboard lands on the act [`landing`] chooses, else
/// where Windows would take it. A step's ask that waits takes the keyboard instead, from the move
/// held back for it.
fn land(
    tag: &Rc<str>,
    index: usize,
    held_acts: &[Shape],
    held_names: &[Option<ElementRef>],
    given: &Given,
) {
    if super::ask_waits() {
        return;
    }
    let held = Holding {
        index,
        words: held_acts.get(index).map_or("", |shape| &shape.words),
        name: held_names.get(index).and_then(Option::as_ref),
    };
    let now: Vec<(&str, Option<&ElementRef>)> = given
        .acts
        .iter()
        .map(|act| (&*act.words, act.reference.as_ref()))
        .collect();
    let asking = seen::asking();
    // An act just made has no place yet, and refuses the keyboard until laid out.
    let _ = lay_out();
    let landed = landing(&held, &now)
        .and_then(|at| given.acts.get(at))
        .is_some_and(|act| focus(tag, &Target::Act(Rc::clone(&act.words))));
    if !landed && let Some(content) = root().and_then(|window| window.Content().ok()) {
        onward(None, content)();
    }
    drop(asking);
}

/// Makes Windows' command bar in `border`, its words beside its signs, its open acts' marks kept
/// right at each layout.
fn made_bar(tag: &Rc<str>, border: &Border) -> windows_core::Result<CommandBar> {
    let bar = CommandBar::new()?;
    bar.SetDefaultLabelPosition(CommandBarDefaultLabelPosition::Right)?;
    // Stretched, the bar keeps its acts at its trailing edge, its template's first column taking
    // the room left. At the leading edge it is laid out as wide as its acts and still folds them
    // by the width its border offers, since alignment acts only as the bar is arranged.
    bar.cast::<FrameworkElement>()?
        .SetHorizontalAlignment(HorizontalAlignment::Left)?;
    border.SetChild(&bar)?;
    let watched = tag.to_string();
    // The row lives as long as its border, and the handler with it.
    std::mem::forget(bar.cast::<FrameworkElement>()?.LayoutUpdated(move |_, _| {
        laid_out(&watched);
    })?);
    let refolded = tag.to_string();
    std::mem::forget(bar.DynamicOverflowItemsChanging(move |bar, _| {
        refolding(&refolded, bar.as_ref());
    })?);
    let opening = tag.to_string();
    std::mem::forget(bar.cast::<AppBar>()?.Opening(move |_, _| {
        if let Some(bar) = bar_of(&opening) {
            tip_as_named(&opening, &bar);
        }
    })?);
    let closing = tag.to_string();
    std::mem::forget(bar.cast::<AppBar>()?.Closing(move |_, _| {
        if let Some(bar) = bar_of(&closing) {
            tip_as_named(&closing, &bar);
        }
    })?);
    Ok(bar)
}

/// Writes the name Windows gives the menu mark of the row tagged `tag` as the mark's tip. Windows
/// writes its own tip, "See more" or "See less", as it applies the bar's template, and as the menu
/// opens or closes just before it raises the opening or closing (`AppBar_Partial.cpp` 364,
/// 624-639 and 687-702 at `microsoft-ui-xaml` 7cc6dcc): a person reading the tip would meet
/// another name than the one a screen reader says.
fn tip_as_named(tag: &str, bar: &CommandBar) {
    let Some(mark) = more_mark(bar) else {
        return;
    };
    let Ok(name) = AutomationProperties::GetName(&mark) else {
        return;
    };
    if name.is_empty() {
        return;
    }
    let tip: IInspectable = windows_reference::IReference::from(name).into();
    if ToolTipService::SetToolTip(&mark, &tip).is_ok() {
        ROWS.with_borrow_mut(|rows| {
            if let Some(held) = rows.get_mut(tag) {
                held.tipped = true;
            }
        });
    }
}

/// The bar of the row tagged `tag`.
fn bar_of(tag: &str) -> Option<CommandBar> {
    tagged(tag)
        .and_then(|border| border.cast::<Border>().ok())
        .and_then(|border| border.Child().ok())
        .and_then(|child| child.cast::<CommandBar>().ok())
}

/// Windows begins to fold the acts of the row tagged `tag` or to put them back, which takes each
/// act out of the row and puts it back (`CommandBar_Partial.cpp` 556-560 and 3263-3305 at
/// `microsoft-ui-xaml` 7cc6dcc); it gives the keyboard back only to an act that is its own item
/// (4020-4089), so never to a foremost act, whose press stands inside its container. The act
/// holding the keyboard is kept, for the row to land on as it is laid out.
fn refolding(tag: &str, bar: Option<&CommandBar>) {
    let Some((index, _)) = bar
        .and_then(|bar| bar.PrimaryCommands().ok())
        .and_then(|row| holding(&row))
    else {
        return;
    };
    let words = ROWS.with_borrow(|rows| {
        rows.get(tag)
            .and_then(|held| held.acts.get(index))
            .map(|shape| Rc::clone(&shape.words))
    });
    if let Some(words) = words {
        REFOLDING.set(Some((Rc::from(tag), words)));
    }
}

/// Each act's press, by its words, in the row and its menus.
pub(super) fn presses(given: &Given) -> HashMap<Rc<str>, Callback<()>> {
    let mut presses: HashMap<Rc<str>, Callback<()>> = given
        .acts
        .iter()
        .map(|act| (Rc::clone(&act.words), act.press.clone()))
        .collect();
    for item in given.menu.iter() {
        match item {
            Item::Act(act) => {
                presses.insert(Rc::clone(&act.words), act.press.clone());
            }
            Item::Submenu(submenu) => {
                for act in submenu.acts.iter() {
                    presses.insert(Rc::clone(&act.words), act.press.clone());
                }
            }
            Item::Separator => {}
        }
    }
    presses
}

/// Brings the elements of `row` from what `was` drew to what `now` draws: an element whose shape
/// stands at its place is kept, and every other is made by `made` at its place.
fn patch(
    row: &windows_collections::IObservableVector<ICommandBarElement>,
    was: &[Shape],
    now: &[Shape],
    made: impl Fn(usize) -> Option<ICommandBarElement>,
) {
    for (index, shape) in now.iter().enumerate() {
        let at = u32::try_from(index).unwrap_or(u32::MAX);
        if was.get(index) == Some(shape) {
            continue;
        }
        let Some(element) = made(index) else {
            continue;
        };
        if index < was.len() {
            let _ = row.SetAt(at, &element);
        } else {
            let _ = row.Append(&element);
        }
    }
    while row.Size().is_ok_and(|size| size as usize > now.len()) {
        if row.RemoveAtEnd().is_err() {
            break;
        }
    }
}

/// A press's handler hands it to the program, found by the row's tag and the act's words, and sets
/// a toggle, which Windows flips at its press, back to the open state the program last drew: a
/// press need not be followed by a drawing.
fn handed(button: &ButtonBase, tag: &Rc<str>, words: &Rc<str>) -> windows_core::Result<()> {
    super::letters::made_here(button);
    let (tag, words) = (tag.to_string(), words.to_string());
    // The element lives as long as the row, and the handler with it.
    std::mem::forget(button.Click(move |sender, _| pressed(&tag, &words, sender.as_ref()))?);
    Ok(())
}

fn pressed(tag: &str, words: &str, sender: Option<&IInspectable>) {
    let open =
        ROWS.with_borrow(|rows| rows.get(tag).and_then(|held| held.open.get(words).copied()));
    if let (Some(open), Some(toggle)) = (
        open,
        sender.and_then(|sender| sender.cast::<ToggleButton>().ok()),
    ) {
        let _ = toggle.SetIsChecked(Some(open));
    }
    // At the dispatcher's next turn, as the reactor runs a control's click: XAML raises the click
    // before the root hears the pointer's release or the key's own going down, and a press run
    // inside it is paired with an older key or none, by whose instant her own press reads as a
    // move after it and gives up the press's ask.
    let (tag, words) = (tag.to_owned(), words.to_owned());
    super::put(move || {
        let press = ROWS.with_borrow(|rows| {
            rows.get(tag.as_str())
                .and_then(|held| held.presses.get(words.as_str()).cloned())
        });
        if let Some(press) = press {
            press.call(());
        }
    });
}

/// The element an act of the row is drawn with.
fn act_element(tag: &Rc<str>, act: &Act) -> windows_core::Result<ICommandBarElement> {
    match Shape::of_act(act).kind {
        Kind::Foremost | Kind::ForemostToggle => foremost(tag, act),
        Kind::Toggle => {
            let toggle =
                XamlReader::Load(&HSTRING::from(open_toggle()))?.cast::<AppBarToggleButton>()?;
            toggle.SetLabel(&HSTRING::from(&*act.words))?;
            if let Some(sign) = act.sign {
                toggle.SetIcon(&icon(sign)?)?;
            }
            handed(&toggle.cast()?, tag, &act.words)?;
            toggle.cast()
        }
        _ => plain(tag, act),
    }
}

fn plain(tag: &Rc<str>, act: &Act) -> windows_core::Result<ICommandBarElement> {
    let button = AppBarButton::new()?;
    button.SetLabel(&HSTRING::from(&*act.words))?;
    if let Some(sign) = act.sign {
        button.SetIcon(&icon(sign)?)?;
    }
    handed(&button.cast()?, tag, &act.words)?;
    button.cast()
}

/// The foremost act: Windows' accent press, standing in the row in an element container, which the
/// bar folds as it folds its own acts (`CommandBar::HasNonLabeledDynamicPrimaryCommand`,
/// `CommandBar_Partial.cpp` 2519-2520 at `microsoft-ui-xaml` 7cc6dcc). Where it opens a form, a
/// toggle drawn in the accent's colours, with the open mark beneath its words.
fn foremost(tag: &Rc<str>, act: &Act) -> windows_core::Result<ICommandBarElement> {
    let content = format!(
        "<StackPanel Orientation='Horizontal' Spacing='8'>{}<TextBlock Text='{}'/></StackPanel>",
        act.sign.map_or_default(sign_xaml),
        escaped(&act.words)
    );
    let xaml = if act.open.is_some() {
        format!(
            "<Grid xmlns='{PRESENTATION}' xmlns:x='{XAML}'>\
             <ToggleButton>{}{content}</ToggleButton>{}</Grid>",
            resources("ToggleButton", &accent_keys()),
            MARK
        )
    } else {
        format!(
            "<Button xmlns='{PRESENTATION}' Style='{{StaticResource AccentButtonStyle}}'>\
             {content}</Button>"
        )
    };
    let made: UIElement = XamlReader::Load(&HSTRING::from(xaml))?.cast()?;
    handed(&press_of(&made)?, tag, &act.words)?;
    let container = AppBarElementContainer::new()?;
    container
        .cast::<FrameworkElement>()?
        .SetVerticalAlignment(VerticalAlignment::Center)?;
    container.cast::<ContentControl>()?.SetContent(&made)?;
    container.cast()
}

/// The press inside a foremost act's container: the button itself, or the toggle first in its grid.
fn press_of(made: &UIElement) -> windows_core::Result<ButtonBase> {
    made.cast::<ButtonBase>().or_else(|_| {
        made.cast::<Panel>()?
            .Children()?
            .GetAt(0)?
            .cast::<ButtonBase>()
    })
}

/// The element an item of the row's menu is drawn with.
fn item_element(tag: &Rc<str>, item: &Item) -> windows_core::Result<ICommandBarElement> {
    match item {
        Item::Act(act) => plain(tag, act),
        Item::Separator => AppBarSeparator::new()?.cast(),
        Item::Submenu(submenu) => submenu_element(tag, submenu),
    }
}

/// An act of the row's menu that opens a menu of acts, marked so by Windows' chevron. A command bar
/// hides that chevron for every act it holds (`CommandBar_themeresources.xaml` 95,
/// `microsoft-ui-xaml` 7cc6dcc), and an act shows it again by its own resources, as Windows' own
/// command bar page does (`TestUI/CommandBarPage.xaml`).
fn submenu_element(tag: &Rc<str>, submenu: &Submenu) -> windows_core::Result<ICommandBarElement> {
    let button = XamlReader::Load(&HSTRING::from(format!(
        "<AppBarButton xmlns='{PRESENTATION}' xmlns:x='{XAML}'><AppBarButton.Resources>\
         <Visibility x:Key='AppBarButtonHasFlyoutChevronVisibility'>Visible</Visibility>\
         </AppBarButton.Resources></AppBarButton>"
    )))?
    .cast::<AppBarButton>()?;
    button.SetLabel(&HSTRING::from(&*submenu.words))?;
    if let Some(sign) = submenu.sign {
        button.SetIcon(&icon(sign)?)?;
    }
    let menu = MenuFlyout::new()?;
    let items = menu.Items()?;
    for act in submenu.acts.iter() {
        let item = MenuFlyoutItem::new()?;
        super::letters::made_here(&item);
        item.SetText(&HSTRING::from(&*act.words))?;
        if let Some(sign) = act.sign {
            item.SetIcon(&icon(sign)?)?;
        }
        let (tag, words) = (tag.to_string(), act.words.to_string());
        // The item lives as long as its menu, and the handler with it.
        std::mem::forget(item.Click(move |sender, _| pressed(&tag, &words, sender.as_ref()))?);
        items.Append(&item.cast::<MenuFlyoutItemBase>()?)?;
    }
    // Given before the act is shown, so that Windows draws it as an act with a menu.
    button.SetFlyout(&menu)?;
    button.cast()
}

/// Writes on an act's element what may change while its shape stands: whether it takes a press,
/// whether its form stands open, what a screen reader calls it, and its fold order.
fn write_act(element: &ICommandBarElement, act: &Act, order: i32) {
    if let Ok(container) = element.cast::<AppBarElementContainer>() {
        let _ = container.SetDynamicOverflowOrder(order);
        if let Some(press) = foremost_press(&container) {
            write_press(press.cast().ok(), act);
        }
        return;
    }
    if let Ok(toggle) = element.cast::<AppBarToggleButton>() {
        let _ = toggle.SetDynamicOverflowOrder(order);
    } else if let Ok(button) = element.cast::<AppBarButton>() {
        let _ = button.SetDynamicOverflowOrder(order);
    }
    write_press(element.cast().ok(), act);
}

/// The press a foremost act's container holds.
fn foremost_press(container: &AppBarElementContainer) -> Option<ButtonBase> {
    let content: UIElement = container
        .cast::<ContentControl>()
        .ok()?
        .Content()
        .ok()?
        .cast()
        .ok()?;
    press_of(&content).ok()
}

fn write_press(press: Option<Control>, act: &Act) {
    let Some(press) = press else {
        return;
    };
    let _ = press.SetIsEnabled(act.enabled);
    if let (Some(open), Ok(toggle)) = (act.open, press.cast::<ToggleButton>()) {
        let _ = toggle.SetIsChecked(Some(open));
    }
    // A foremost act's press holds its sign and its words in a panel, which gives Windows no name
    // to say for it: the act's words are its name where the program gives none, or an empty one.
    if let Ok(object) = press.cast::<DependencyObject>() {
        let name = act.name.as_deref().filter(|name| !name.is_empty());
        let _ = AutomationProperties::SetName(&object, &HSTRING::from(name.unwrap_or(&act.words)));
    }
}

fn write_item(element: &ICommandBarElement, item: &Item) {
    match item {
        Item::Act(act) => write_press(element.cast().ok(), act),
        Item::Submenu(_) | Item::Separator => {}
    }
}

/// Each open act's mark stands beneath it while it stands in the row, and not while the row has
/// folded it.
fn marks(tag: &str, bar: &CommandBar) {
    let toggles: Vec<(usize, bool)> = ROWS.with_borrow(|rows| {
        rows.get(tag).map_or_else(Vec::new, |held| {
            held.acts
                .iter()
                .enumerate()
                .filter(|(_, shape)| matches!(shape.kind, Kind::Toggle | Kind::ForemostToggle))
                .map(|(index, shape)| {
                    (index, held.open.get(&shape.words).copied().unwrap_or(false))
                })
                .collect()
        })
    });
    if toggles.is_empty() {
        return;
    }
    let Ok(row) = bar.PrimaryCommands() else {
        return;
    };
    for (index, open) in toggles {
        let Ok(element) = row.GetAt(u32::try_from(index).unwrap_or(u32::MAX)) else {
            continue;
        };
        let (folded, mark) = if let Ok(toggle) = element.cast::<AppBarToggleButton>() {
            (toggle.IsInOverflow().unwrap_or(false), toggle_mark(&toggle))
        } else if let Ok(container) = element.cast::<AppBarElementContainer>() {
            let mark = container
                .cast::<ContentControl>()
                .ok()
                .and_then(|container| container.Content().ok())
                .and_then(|content| content.cast::<Panel>().ok())
                .and_then(|grid| grid.Children().ok()?.GetAt(1).ok());
            (container.IsInOverflow().unwrap_or(false), mark)
        } else {
            continue;
        };
        if let Some(mark) = mark {
            let shown = open && !folded;
            let _ = mark.SetVisibility(if shown {
                Visibility::Visible
            } else {
                Visibility::Collapsed
            });
        }
    }
}

/// The mark beneath an open toggle of the row, put on its template's root the first time Windows
/// has applied the template.
fn toggle_mark(toggle: &AppBarToggleButton) -> Option<UIElement> {
    let object = toggle.cast::<DependencyObject>().ok()?;
    if VisualTreeHelper::GetChildrenCount(&object).ok()? == 0 {
        let _ = toggle.cast::<Control>().ok()?.ApplyTemplate();
    }
    let root = VisualTreeHelper::GetChild(&object, 0)
        .ok()?
        .cast::<Panel>()
        .ok()?;
    let children = root.Children().ok()?;
    let held = children.into_iter().find(|child| {
        child
            .cast::<FrameworkElement>()
            .and_then(|child| child.Name())
            .is_ok_and(|name| name.to_string_lossy() == MARK_NAME)
    });
    if held.is_some() {
        return held;
    }
    let mark: UIElement = XamlReader::Load(&HSTRING::from(MARK)).ok()?.cast().ok()?;
    root.Children().ok()?.Append(&mark).ok()?;
    Some(mark)
}

/// A row's layout changed: its acts may have folded or come back, and their marks with them.
fn laid_out(tag: &str) {
    let Some(bar) = bar_of(tag) else {
        return;
    };
    marks(tag, &bar);
    // Windows has arranged the row, giving back what it kept.
    GIVING_BACK.with_borrow_mut(|giving| {
        if giving.as_ref().is_some_and(|(row, _)| &**row == tag) {
            *giving = None;
        }
    });
    if !ROWS.with_borrow(|rows| rows.get(tag).is_some_and(|held| held.tipped)) {
        tip_as_named(tag, &bar);
    }
    let refolded = REFOLDING.with_borrow(|held| {
        held.as_ref()
            .filter(|(row, _)| &**row == tag)
            .map(|(_, words)| Rc::clone(words))
    });
    if let Some(words) = refolded {
        REFOLDING.set(None);
        land_again(tag, &bar, words);
    }
}

/// Lands the keyboard on the act of `words` in the row tagged `tag`, which held it as Windows
/// folded the row's acts or put them back, or on the row's menu mark where the act is folded: a
/// step's ask that waits takes it instead, and an act that kept it keeps it.
fn land_again(tag: &str, bar: &CommandBar, words: Rc<str>) {
    if super::ask_waits() {
        return;
    }
    let at = ROWS.with_borrow(|rows| {
        rows.get(tag)
            .and_then(|held| held.acts.iter().position(|shape| shape.words == words))
    });
    let held = bar
        .PrimaryCommands()
        .ok()
        .and_then(|row| holding(&row))
        .map(|(index, _)| index);
    if at.is_some() && held == at {
        return;
    }
    let asking = seen::asking();
    let landed = focus(tag, &Target::Act(words));
    if !landed && let Some(content) = root().and_then(|window| window.Content().ok()) {
        onward(None, content)();
    }
    drop(asking);
}

/// Asks the keyboard of the act or the menu mark `target` names in the row tagged `tag`: an act the
/// row shows takes it, and the mark takes it for an act the row has folded. Gives whether it was
/// taken.
pub(crate) fn focus(tag: &str, target: &Target) -> bool {
    if let Some(taken) = super::compact::focus(tag, target) {
        return taken;
    }
    let Some(bar) = tagged(tag)
        .and_then(|border| border.cast::<Border>().ok())
        .and_then(|border| border.Child().ok())
        .and_then(|child| child.cast::<CommandBar>().ok())
    else {
        return false;
    };
    if let Target::Act(words) = target {
        let index = ROWS.with_borrow(|rows| {
            rows.get(tag)
                .and_then(|held| held.acts.iter().position(|shape| shape.words == *words))
        });
        let element = index.and_then(|index| {
            bar.PrimaryCommands()
                .ok()?
                .GetAt(u32::try_from(index).ok()?)
                .ok()
        });
        if let Some(element) = element {
            let folded = element
                .cast::<AppBarButton>()
                .and_then(|act| act.IsInOverflow())
                .or_else(|_| {
                    element
                        .cast::<AppBarToggleButton>()
                        .and_then(|act| act.IsInOverflow())
                })
                .or_else(|_| {
                    element
                        .cast::<AppBarElementContainer>()
                        .and_then(|act| act.IsInOverflow())
                })
                .unwrap_or(false);
            if !folded {
                let press = element
                    .cast::<AppBarElementContainer>()
                    .ok()
                    .and_then(|container| foremost_press(&container))
                    .and_then(|press| press.cast::<UIElement>().ok())
                    .or_else(|| element.cast::<UIElement>().ok());
                return press
                    .is_some_and(|press| press.Focus(FocusState::Programmatic).unwrap_or(false));
            }
        }
    }
    more_mark(&bar).is_some_and(|mark| mark.Focus(FocusState::Programmatic).unwrap_or(false))
}

/// The bar's menu mark: the part of Windows' template named `MoreButton`.
pub(super) fn more_mark(bar: &CommandBar) -> Option<UIElement> {
    named_under(&bar.cast().ok()?, "MoreButton", 0)?.cast().ok()
}

/// The first element under `element` whose name is `name`, depth first, to the depth of a template.
fn named_under(element: &DependencyObject, name: &str, depth: u32) -> Option<DependencyObject> {
    if depth > 32 {
        return None;
    }
    let count = VisualTreeHelper::GetChildrenCount(element).ok()?;
    (0..count).find_map(|index| {
        let child = VisualTreeHelper::GetChild(element, index).ok()?;
        let found = child
            .cast::<FrameworkElement>()
            .and_then(|child| child.Name())
            .is_ok_and(|held| held.to_string_lossy() == name);
        if found {
            Some(child)
        } else {
            named_under(&child, name, depth + 1)
        }
    })
}

/// The row tagged `tag` has gone with its drawing.
pub(crate) fn gone(tag: &str) {
    super::compact::gone(tag);
    ROWS.with_borrow_mut(|rows| {
        rows.remove(tag);
    });
    REFOLDING.with_borrow_mut(|held| {
        if held.as_ref().is_some_and(|(row, _)| &**row == tag) {
            *held = None;
        }
    });
    GIVING_BACK.with_borrow_mut(|giving| {
        if giving.as_ref().is_some_and(|(row, _)| &**row == tag) {
            *giving = None;
        }
    });
}

pub(super) const MARK_NAME: &str = "PambaOpenMark";

/// The mark beneath an open act: the bar Windows draws beneath the item in use of a row of peers,
/// its top navigation's selection bar, in that bar's measure and colour
/// (`NavigationView_themeresources.xaml` 903-904, `microsoft-ui-xaml` 905a4f6).
const MARK: &str = "<Rectangle xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' \
    xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' x:Name='PambaOpenMark' \
    Width='16' Height='3' RadiusX='2' RadiusY='2' HorizontalAlignment='Center' \
    VerticalAlignment='Bottom' Margin='0,0,0,4' IsHitTestVisible='False' Visibility='Collapsed' \
    Fill='{ThemeResource NavigationViewSelectionIndicatorForeground}'/>";

/// An act that opens a form: Windows' toggle of a command bar, whose checked state keeps the fill
/// of its unchecked one, so that the accent marks the foremost act alone.
fn open_toggle() -> String {
    let keys: Vec<(String, String)> = [
        "Background",
        "Foreground",
        "BorderBrush",
        "CheckGlyphForeground",
    ]
    .iter()
    .flat_map(|part| {
        ["", "PointerOver", "Pressed", "Disabled"]
            .iter()
            .map(move |state| {
                (
                    format!("AppBarToggleButton{part}Checked{state}"),
                    format!("AppBarToggleButton{part}{state}"),
                )
            })
    })
    .collect();
    format!(
        "<AppBarToggleButton xmlns='{PRESENTATION}' xmlns:x='{XAML}'>{}</AppBarToggleButton>",
        resources("AppBarToggleButton", &keys)
    )
}

/// A toggle in the accent's colours, checked or not.
pub(super) fn accent_keys() -> Vec<(String, String)> {
    ["Background", "Foreground", "BorderBrush"]
        .iter()
        .flat_map(|part| {
            ["", "PointerOver", "Pressed", "Disabled"]
                .iter()
                .flat_map(move |state| {
                    ["", "Checked"].iter().map(move |checked| {
                        (
                            format!("ToggleButton{part}{checked}{state}"),
                            format!("AccentButton{part}{state}"),
                        )
                    })
                })
        })
        .collect()
}

/// An element's resources that draw each of `keys`' first brush as its second, in each of Windows'
/// themes, so that a change of theme changes them with it.
pub(super) fn resources(element: &str, keys: &[(String, String)]) -> String {
    let given = keys.iter().fold(String::new(), |mut given, (key, from)| {
        let _ = write!(
            given,
            "<StaticResource x:Key='{key}' ResourceKey='{from}'/>"
        );
        given
    });
    let themes =
        ["Default", "Light", "HighContrast"]
            .iter()
            .fold(String::new(), |mut themes, theme| {
                let _ = write!(
                    themes,
                    "<ResourceDictionary x:Key='{theme}'>{given}</ResourceDictionary>"
                );
                themes
            });
    format!(
        "<{element}.Resources><ResourceDictionary><ResourceDictionary.ThemeDictionaries>{themes}\
         </ResourceDictionary.ThemeDictionaries></ResourceDictionary></{element}.Resources>"
    )
}

/// A sign's element.
pub(super) fn icon(sign: Sign) -> windows_core::Result<IconElement> {
    let xaml = format!("<Grid xmlns='{PRESENTATION}'>{}</Grid>", sign_xaml(sign));
    let grid: Panel = XamlReader::Load(&HSTRING::from(xaml))?.cast()?;
    let children = grid.Children()?;
    let element = children.GetAt(0)?;
    // An element stands in one parent at a time.
    children.Clear()?;
    element.cast()
}

/// A sign in XAML. A named sign is given by its name, which the reactor's `Symbol` writes as the
/// name WinUI's own `Symbol` has (the reactor makes both from WinUI's metadata) and keeps its
/// mapping to WinUI's to itself; a name of other than letters and digits is not written.
pub(super) fn sign_xaml(sign: Sign) -> String {
    let tone = sign.tone.map_or_default(|tone| match tone {
        Brush::Theme(brush) => format!(" Foreground='{{ThemeResource {}}}'", brush.resource_key()),
        Brush::Solid(colour) => format!(
            " Foreground='#{:02X}{:02X}{:02X}{:02X}'",
            colour.a, colour.r, colour.g, colour.b
        ),
    });
    match sign.value {
        SignValue::Named(symbol) => {
            let name = format!("{symbol:?}");
            if name
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
            {
                format!("<SymbolIcon Symbol='{name}'{tone}/>")
            } else {
                String::new()
            }
        }
        SignValue::Glyph(glyph) => {
            format!("<FontIcon Glyph='&#x{:X};'{tone}/>", u32::from(glyph))
        }
    }
}

/// `words` as the value of an attribute of XAML.
pub(super) fn escaped(words: &str) -> String {
    let mut written = String::with_capacity(words.len());
    for character in words.chars() {
        match character {
            '&' => written.push_str("&amp;"),
            '<' => written.push_str("&lt;"),
            '>' => written.push_str("&gt;"),
            '\'' => written.push_str("&apos;"),
            '"' => written.push_str("&quot;"),
            other => written.push(other),
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use windows_reactor::Callback;

    use windows_reactor::ElementRef;

    use windows_reactor::{Brush, Color, Symbol, ThemeBrush};

    use super::{Holding, escaped, landing, orders, sign_xaml};
    use crate::acts::{Act, Sign, act};

    #[test]
    fn a_toned_sign_is_drawn_in_its_tone_and_one_given_none_in_its_words_colour() {
        assert_eq!(
            sign_xaml(Sign::glyph('\u{E7BA}').tone(Brush::Theme(ThemeBrush::SystemCritical))),
            "<FontIcon Glyph='&#xE7BA;' Foreground='{ThemeResource SystemFillColorCriticalBrush}'/>"
        );
        assert_eq!(
            sign_xaml(
                Sign::from(Symbol::Accept).tone(Brush::Solid(Color::argb(0xFF, 0x9D, 0x5D, 0x00)))
            ),
            "<SymbolIcon Symbol='Accept' Foreground='#FF9D5D00'/>"
        );
        assert_eq!(
            sign_xaml(Sign::glyph('\u{E7BA}')),
            "<FontIcon Glyph='&#xE7BA;'/>"
        );
    }

    #[test]
    fn a_named_act_made_anew_keeps_the_keyboard_where_its_name_stands_now() {
        let (first, second) = (ElementRef::new(), ElementRef::new());
        let held = Holding {
            index: 1,
            words: "Issue receipt",
            name: Some(&second),
        };
        let now = [
            ("Pay", Some(&first)),
            ("Hold", None),
            ("Issue receipt KES 500", Some(&second)),
        ];
        assert_eq!(
            landing(&held, &now),
            Some(2),
            "the keyboard left the act whose name it held"
        );
    }

    #[test]
    fn an_unnamed_act_made_anew_keeps_the_keyboard_on_the_act_of_its_words() {
        let named = ElementRef::new();
        let held = Holding {
            index: 0,
            words: "Hold",
            name: None,
        };
        let now = [("Pay", Some(&named)), ("Hold", None)];
        assert_eq!(landing(&held, &now), Some(1));
    }

    #[test]
    fn an_act_gone_from_the_row_leaves_the_keyboard_on_the_act_in_its_place_else_the_one_before() {
        let held = Holding {
            index: 1,
            words: "Void",
            name: None,
        };
        assert_eq!(
            landing(&held, &[("Pay", None), ("Print", None)]),
            Some(1),
            "the act now in its place"
        );
        assert_eq!(
            landing(&held, &[("Pay", None)]),
            Some(0),
            "the act before, where none stands in its place"
        );
        assert_eq!(landing(&held, &[]), None, "a row with no act lands nothing");
    }

    #[test]
    fn a_name_the_drawing_no_longer_gives_lands_by_the_act_s_words() {
        let gone = ElementRef::new();
        let held = Holding {
            index: 0,
            words: "Print",
            name: Some(&gone),
        };
        assert_eq!(landing(&held, &[("Pay", None), ("Print", None)]), Some(1));
    }

    fn row(given: &[(&str, u16, bool)]) -> Vec<Act> {
        given
            .iter()
            .map(|(words, order, foremost)| {
                act(*words, Callback::new(|()| {}))
                    .fold_order(*order)
                    .foremost(*foremost)
            })
            .collect()
    }

    #[test]
    fn a_row_with_no_foremost_act_keeps_every_order_given() {
        assert_eq!(
            orders(&row(&[("A", 0, false), ("B", 2, false), ("C", 0, false)])),
            [0, 2, 0]
        );
    }

    #[test]
    fn the_foremost_act_folds_after_every_other_act() {
        // Windows folds the lowest order first, then the acts given none from the row's end.
        let given = orders(&row(&[
            ("Pay", 0, true),
            ("Note", 0, false),
            ("Print", 1, false),
            ("Hold", 0, false),
        ]));
        assert_eq!(given, [0, 3, 1, 2]);
        let foremost_at_end = orders(&row(&[
            ("Note", 0, false),
            ("Hold", 0, false),
            ("Pay", 0, true),
        ]));
        assert_eq!(
            foremost_at_end,
            [2, 1, 0],
            "the acts before it fold from the row's end, as Windows folds them"
        );
    }

    #[test]
    fn words_are_written_as_xaml_reads_them() {
        assert_eq!(
            escaped("Sale's <A&B> \"1\""),
            "Sale&apos;s &lt;A&amp;B&gt; &quot;1&quot;"
        );
    }
}
