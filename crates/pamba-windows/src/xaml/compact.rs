//! A row of acts on a table row's line: Windows' own buttons at the compact size, which a line 32 epx
//! high holds, built and written to by the layer inside the border its drawing gives. Windows'
//! command bar stands about 46 epx high whatever its resources say, since its acts' margins are its
//! template's own, so the layer keeps the acts in view itself: by Windows' measure of each button,
//! against the slot the row's parent gives it, again at each layout, the rest in the menu its mark
//! opens.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use pamba::{Folding, Mark, fold};
use windows_core::{HSTRING, IInspectable, Interface as _};
use windows_reactor::{Callback, ElementRef};

use super::act_row::{
    Holding, Kind, Shape, accent_keys, escaped, icon, landing, more_mark, orders, presses,
    resources, sign_xaml,
};
use super::bindings::{
    AutomationProperties, Border, Button, ButtonBase, CommandBar, Control, DependencyObject,
    FocusManager, FocusState, FrameworkElement, LayoutInformation, MenuFlyout, MenuFlyoutItem,
    MenuFlyoutItemBase, MenuFlyoutSeparator, MenuFlyoutSubItem, Panel, Size, ToggleButton,
    ToggleMenuFlyoutItem, ToolTipService, UIElement, Visibility, VisualTreeHelper, XamlReader,
};
use super::{lay_out, onward, root, seen, tagged, when_reached};
use crate::acts::{Act, Given, Item, Submenu, Target};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

/// A press at Windows' compact size: its words' padding lowered so that it stands 24 epx high at
/// Windows' 14 epx text with its 1 epx border, centred on the row's line.
const PRESS: &str = "Padding='8,1,8,2' MinHeight='24' VerticalAlignment='Center'";

/// The room between two presses, and between the last and the mark.
const SPACING: f32 = 4.0;

/// The name the panel of a compact row carries, by which the row's border is known to hold one.
const PANEL_NAME: &str = "PambaCompactActs";

/// The mark beneath an open act, standing just beneath its press inside the row's line: the bar
/// the full row draws (`act_row::MARK`), moved below the press, which a 24 epx press has no room
/// within.
const OPEN_MARK: &str = "<Rectangle xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' \
    xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' x:Name='PambaOpenMark' \
    Width='16' Height='3' RadiusX='2' RadiusY='2' HorizontalAlignment='Center' \
    VerticalAlignment='Bottom' Margin='0,0,0,-3' IsHitTestVisible='False' Visibility='Collapsed' \
    Fill='{ThemeResource NavigationViewSelectionIndicatorForeground}'/>";

/// What the layer keeps of a compact row standing in the window.
#[derive(Default)]
struct Held {
    /// The row's panel, while its drawing stands.
    panel: Option<Panel>,
    acts: Vec<Shape>,
    /// The act each element was drawn for, as the drawing gave it.
    given: Rc<[Act]>,
    /// The name each act was given, by the reference it stands for.
    names: Vec<Option<ElementRef>>,
    menu: Rc<[Item]>,
    presses: HashMap<Rc<str>, Callback<()>>,
    open: HashMap<Rc<str>, bool>,
    orders: Vec<i32>,
    /// Each act's width as Windows last measured its press, not a number before it has.
    widths: Vec<f32>,
    mark_width: f32,
    /// Which acts stand in the row, the rest folded into the menu.
    kept: Vec<bool>,
}

thread_local! {
    static ROWS: RefCell<HashMap<Rc<str>, Held>> = RefCell::new(HashMap::new());
    /// Whether a row's acts are being made, folded or put back: Windows' move off an act taken
    /// away is held back, and the row lands the keyboard itself.
    static PATCHING: Cell<bool> = const { Cell::new(false) };
    /// The names Windows gives its own row's menu mark on this thread: where its row has no name,
    /// and where it has one, as the words before and after that name.
    static MARK_NAMES: RefCell<Option<MarkNames>> = const { RefCell::new(None) };
}

/// A name no row is given, standing for a row's name in the mark's name Windows writes.
const STAND_IN: &str = "\u{E000}";

#[derive(Clone)]
struct MarkNames {
    alone: String,
    before: String,
    after: String,
}

/// Whether a compact row's acts are being made, folded or put back.
pub(super) fn patching() -> bool {
    PATCHING.get()
}

/// The panel of the compact row in `border`, where it holds one.
fn panel_of(border: &Border) -> Option<Panel> {
    let panel = border.Child().ok()?.cast::<Panel>().ok()?;
    let name = panel.cast::<FrameworkElement>().ok()?.Name().ok()?;
    (name.to_string_lossy() == PANEL_NAME).then_some(panel)
}

fn row_panel(tag: &str) -> Option<Panel> {
    ROWS.with_borrow(|rows| rows.get(tag)?.panel.clone())
}

/// Writes the compact row tagged `tag` as `given` draws it, making its panel in its border the first
/// time: once the window's root is known, since the border is found from it.
pub(super) fn draw(tag: &str, given: &Given) {
    if root().is_none() {
        let (tag, given) = (tag.to_owned(), given.clone());
        when_reached(move || draw(&tag, &given));
        return;
    }
    let Some(border) = tagged(tag).and_then(|border| border.cast::<Border>().ok()) else {
        return;
    };
    let tag: Rc<str> = Rc::from(tag);
    let Some(panel) = panel_in(&tag, &border) else {
        return;
    };
    let acts: Vec<Shape> = given.acts.iter().map(Shape::of_act).collect();
    let orders = orders(&given.acts);
    let names: Vec<Option<ElementRef>> =
        given.acts.iter().map(|act| act.reference.clone()).collect();
    let (held_acts, held_names) = ROWS.with_borrow_mut(|rows| {
        let held = rows.entry(Rc::clone(&tag)).or_default();
        held.panel = Some(panel.clone());
        held.presses = presses(given);
        held.open = given
            .acts
            .iter()
            .filter_map(|act| act.open.map(|open| (Rc::clone(&act.words), open)))
            .collect();
        held.given = Rc::clone(&given.acts);
        held.menu = Rc::clone(&given.menu);
        held.orders = orders;
        // An act made anew is measured at the next layout; one kept keeps its measure.
        let widths: Vec<f32> = acts
            .iter()
            .enumerate()
            .map(|(index, shape)| {
                if held.acts.get(index) == Some(shape) {
                    held.widths.get(index).copied().unwrap_or(f32::NAN)
                } else {
                    f32::NAN
                }
            })
            .collect();
        held.widths = widths;
        held.kept = vec![true; acts.len()];
        (
            std::mem::replace(&mut held.acts, acts.clone()),
            std::mem::replace(&mut held.names, names),
        )
    });
    let Ok(children) = panel.Children() else {
        return;
    };
    let held = holding(&children, held_acts.len());
    PATCHING.set(true);
    patch(&tag, &children, &held_acts, &acts, given);
    for (index, act) in given.acts.iter().enumerate() {
        if let Ok(element) = children.GetAt(u32::try_from(index).unwrap_or(u32::MAX)) {
            write_act(&element, act);
        }
    }
    PATCHING.set(false);
    if let Some(mark) = mark_of(&panel) {
        name_mark(&mark, given.name.as_deref());
        let _ = mark.SetVisibility(Visibility::Visible);
    }
    write_menu(&tag, &panel);
    let made_anew = held.filter(|(index, element)| {
        children
            .GetAt(u32::try_from(*index).unwrap_or(u32::MAX))
            .is_ok_and(|now| now != *element)
            || *index >= acts.len()
    });
    if let Some((index, _)) = made_anew {
        land(&tag, index, &held_acts, &held_names, given);
    }
}

/// The panel in `border`, made there where it holds none, letting go of what a row drawn full
/// there before kept.
fn panel_in(tag: &Rc<str>, border: &Border) -> Option<Panel> {
    if let Some(panel) = panel_of(border) {
        return Some(panel);
    }
    ROWS.with_borrow_mut(|rows| rows.remove(tag));
    made_panel(tag, border).ok()
}

/// Brings the first elements of `children` from the acts `was` drew to those `now` draws: an
/// element whose shape stands at its place is kept and shown until the next layout folds it again,
/// and every other is made for `given`'s act at its place. The mark stands last.
fn patch(
    tag: &Rc<str>,
    children: &super::bindings::UIElementCollection,
    was: &[Shape],
    now: &[Shape],
    given: &Given,
) {
    for (index, shape) in now.iter().enumerate() {
        let at = u32::try_from(index).unwrap_or(u32::MAX);
        if was.get(index) == Some(shape) {
            if let Ok(element) = children.GetAt(at) {
                let _ = element.SetVisibility(Visibility::Visible);
            }
            continue;
        }
        let Some(made) = given
            .acts
            .get(index)
            .and_then(|act| act_element(tag, act).ok())
        else {
            continue;
        };
        if index < was.len() {
            let _ = children.SetAt(at, &made);
        } else {
            let _ = children.InsertAt(at, &made);
        }
    }
    while children
        .Size()
        .is_ok_and(|size| size as usize > now.len() + 1)
    {
        if children
            .RemoveAt(u32::try_from(now.len()).unwrap_or(u32::MAX))
            .is_err()
        {
            break;
        }
    }
}

/// The place among a row's first `acts` children of the one holding the keyboard, with its element.
fn holding(
    children: &super::bindings::UIElementCollection,
    acts: usize,
) -> Option<(usize, UIElement)> {
    let focused = root()
        .and_then(|window| FocusManager::GetFocusedElementWithRoot(&window).ok())
        .and_then(|focused| focused.cast::<DependencyObject>().ok())?;
    (0..acts).find_map(|index| {
        let element = children.GetAt(u32::try_from(index).ok()?).ok()?;
        let object = element.cast::<DependencyObject>().ok()?;
        let mut climbing = Some(focused.clone());
        while let Some(here) = climbing {
            if here == object {
                return Some((index, element));
            }
            climbing = VisualTreeHelper::GetParent(&here).ok();
        }
        None
    })
}

/// The act at `index` that held the keyboard was made anew by the drawing `given`: the keyboard
/// lands as the full row lands it (`act_row::land`).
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
        .is_some_and(|act| focus(tag, &Target::Act(Rc::clone(&act.words))) == Some(true));
    if !landed && let Some(content) = root().and_then(|window| window.Content().ok()) {
        onward(None, content)();
    }
    drop(asking);
}

/// Makes the row's panel in `border`: its acts across, one stop for the keyboard, which moves
/// among them by arrow as in Windows' own row, and its mark last.
fn made_panel(tag: &Rc<str>, border: &Border) -> windows_core::Result<Panel> {
    let panel: Panel = XamlReader::Load(&HSTRING::from(format!(
        "<StackPanel xmlns='{PRESENTATION}' xmlns:x='{XAML}' x:Name='{PANEL_NAME}' \
         Orientation='Horizontal' Spacing='{SPACING}' HorizontalAlignment='Left' \
         VerticalAlignment='Center' TabFocusNavigation='Once' XYFocusKeyboardNavigation='Enabled'/>"
    )))?
    .cast()?;
    let mark = made_mark()?;
    panel.Children()?.Append(&mark)?;
    border.SetChild(&panel)?;
    let watched = tag.to_string();
    // The panel lives as long as its border, and the handler with it.
    std::mem::forget(
        panel
            .cast::<FrameworkElement>()?
            .LayoutUpdated(move |_, _| laid_out(&watched))?,
    );
    Ok(panel)
}

/// The menu mark: a compact press of Windows' "More" sign, opening the row's menu beneath it.
fn made_mark() -> windows_core::Result<UIElement> {
    let mark: Button = XamlReader::Load(&HSTRING::from(format!(
        "<Button xmlns='{PRESENTATION}' {PRESS}><Viewbox Width='16' Height='16'>\
         <FontIcon Glyph='&#xE712;'/></Viewbox></Button>"
    )))?
    .cast()?;
    let menu: MenuFlyout = XamlReader::Load(&HSTRING::from(format!(
        "<MenuFlyout xmlns='{PRESENTATION}' Placement='BottomEdgeAlignedRight'/>"
    )))?
    .cast()?;
    mark.SetFlyout(&menu)?;
    mark.cast()
}

/// The mark of a compact row's panel: its last child.
fn mark_of(panel: &Panel) -> Option<UIElement> {
    let children = panel.Children().ok()?;
    let size = children.Size().ok()?;
    children.GetAt(size.checked_sub(1)?).ok()
}

/// Gives `mark` the name Windows gives its own row's mark for a row called `row`, and the same
/// words as its tip, as the full row does.
fn name_mark(mark: &UIElement, row: Option<&str>) {
    let Some(names) = mark_names(mark) else {
        return;
    };
    let name = match row.filter(|row| !row.is_empty()) {
        Some(row) => format!("{}{row}{}", names.before, names.after),
        None => names.alone,
    };
    if name.is_empty() {
        return;
    }
    if let Ok(object) = mark.cast::<DependencyObject>() {
        let _ = AutomationProperties::SetName(&object, &HSTRING::from(&name));
        let tip: IInspectable = windows_reference::IReference::from(HSTRING::from(&name)).into();
        let _ = ToolTipService::SetToolTip(&object, &tip);
    }
}

/// The names Windows gives its own row's menu mark, in the language it speaks: read once a thread
/// from two of its command bars, one called by a stand-in name and one by none, given their
/// template beside `mark` and taken out again (`AppBar_Partial.cpp` 364-378 and 1548-1590 at
/// `microsoft-ui-xaml` 7cc6dcc name the mark as the template is applied).
fn mark_names(mark: &UIElement) -> Option<MarkNames> {
    if let Some(names) = MARK_NAMES.with_borrow(Clone::clone) {
        return Some(names);
    }
    let panel = VisualTreeHelper::GetParent(&mark.cast::<DependencyObject>().ok()?)
        .ok()?
        .cast::<Panel>()
        .ok()?;
    let read = |called: &str| -> Option<String> {
        let bar = CommandBar::new().ok()?;
        let element = bar.cast::<UIElement>().ok()?;
        let _ = element.SetVisibility(Visibility::Collapsed);
        let _ = AutomationProperties::SetName(
            &bar.cast::<DependencyObject>().ok()?,
            &HSTRING::from(called),
        );
        let children = panel.Children().ok()?;
        children.Append(&element).ok()?;
        let _ = bar.cast::<Control>().ok()?.ApplyTemplate();
        let name = more_mark(&bar)
            .and_then(|more| {
                AutomationProperties::GetName(&more.cast::<DependencyObject>().ok()?).ok()
            })
            .map(|name| name.to_string_lossy());
        let mut at = 0;
        if children.IndexOf(&element, &mut at).unwrap_or(false) {
            let _ = children.RemoveAt(at);
        }
        name
    };
    let alone = read("")?;
    let owned = read(STAND_IN)?;
    let (before, after) = owned.split_once(STAND_IN)?;
    let names = MarkNames {
        alone,
        before: before.to_owned(),
        after: after.to_owned(),
    };
    MARK_NAMES.set(Some(names.clone()));
    Some(names)
}

/// A press's handler hands it to the program, found by the row's tag and the act's words, and sets
/// a toggle, which Windows flips at its press, back to the open state the program last drew.
fn handed(button: &ButtonBase, tag: &Rc<str>, words: &Rc<str>) -> windows_core::Result<()> {
    let (tag, words) = (tag.to_string(), words.to_string());
    // The element lives as long as the row, and the handler with it.
    std::mem::forget(button.Click(move |sender, _| pressed(&tag, &words, sender.as_ref()))?);
    Ok(())
}

fn pressed(tag: &str, words: &str, sender: Option<&IInspectable>) {
    let open =
        ROWS.with_borrow(|rows| rows.get(tag).and_then(|held| held.open.get(words).copied()));
    if let (Some(open), Some(sender)) = (open, sender) {
        if let Ok(toggle) = sender.cast::<ToggleButton>() {
            let _ = toggle.SetIsChecked(Some(open));
        } else if let Ok(item) = sender.cast::<ToggleMenuFlyoutItem>() {
            let _ = item.SetIsChecked(open);
        }
    }
    // At the dispatcher's next turn, as the full row runs a press (`act_row::pressed`).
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

/// The words and sign of a press, the sign at the size Windows draws an act's.
fn content(act: &Act) -> String {
    let sign = act.sign.map_or_default(|sign| {
        format!(
            "<Viewbox Width='16' Height='16'>{}</Viewbox>",
            sign_xaml(sign)
        )
    });
    format!(
        "<StackPanel Orientation='Horizontal' Spacing='8'>{sign}\
         <TextBlock Text='{}' VerticalAlignment='Center'/></StackPanel>",
        escaped(&act.words)
    )
}

/// An open act's toggle keeps its unchecked fill when checked, so that the accent marks the
/// foremost act alone.
fn plain_toggle_keys() -> Vec<(String, String)> {
    ["Background", "Foreground", "BorderBrush"]
        .iter()
        .flat_map(|part| {
            ["", "PointerOver", "Pressed", "Disabled"]
                .iter()
                .map(move |state| {
                    (
                        format!("ToggleButton{part}Checked{state}"),
                        format!("ToggleButton{part}{state}"),
                    )
                })
        })
        .collect()
}

/// The element an act of a compact row is drawn with.
fn act_element(tag: &Rc<str>, act: &Act) -> windows_core::Result<UIElement> {
    let content = content(act);
    let xaml = match Shape::of_act(act).kind {
        Kind::Foremost => format!(
            "<Button xmlns='{PRESENTATION}' {PRESS} \
             Style='{{StaticResource AccentButtonStyle}}'>{content}</Button>"
        ),
        kind @ (Kind::Toggle | Kind::ForemostToggle) => {
            let keys = if kind == Kind::Toggle {
                plain_toggle_keys()
            } else {
                accent_keys()
            };
            format!(
                "<Grid xmlns='{PRESENTATION}' xmlns:x='{XAML}' VerticalAlignment='Center'>\
                 <ToggleButton {PRESS}>{}{content}</ToggleButton>{OPEN_MARK}</Grid>",
                resources("ToggleButton", &keys)
            )
        }
        _ => format!("<Button xmlns='{PRESENTATION}' {PRESS}>{content}</Button>"),
    };
    let made: UIElement = XamlReader::Load(&HSTRING::from(xaml))?.cast()?;
    handed(&press_of(&made)?, tag, &act.words)?;
    Ok(made)
}

/// The press an act's element is or holds first.
fn press_of(made: &UIElement) -> windows_core::Result<ButtonBase> {
    made.cast::<ButtonBase>().or_else(|_| {
        made.cast::<Panel>()?
            .Children()?
            .GetAt(0)?
            .cast::<ButtonBase>()
    })
}

/// Writes on an act's element what may change while its shape stands: whether it takes a press,
/// whether its form stands open, and what a screen reader calls it.
fn write_act(element: &UIElement, act: &Act) {
    let Ok(press) = press_of(element) else {
        return;
    };
    let Ok(control) = press.cast::<Control>() else {
        return;
    };
    let _ = control.SetIsEnabled(act.enabled);
    if let (Some(open), Ok(toggle)) = (act.open, press.cast::<ToggleButton>()) {
        let _ = toggle.SetIsChecked(Some(open));
    }
    // A press holds its sign and its words in a panel, which gives Windows no name to say for it.
    if let Ok(object) = press.cast::<DependencyObject>() {
        let name = act.name.as_deref().filter(|name| !name.is_empty());
        let _ = AutomationProperties::SetName(&object, &HSTRING::from(name.unwrap_or(&act.words)));
    }
}

/// The open mark of an act's element, where it opens a form.
fn open_mark(element: &UIElement) -> Option<UIElement> {
    element.cast::<Panel>().ok()?.Children().ok()?.GetAt(1).ok()
}

/// A compact row's layout changed: its acts are measured again where Windows laid them out, and
/// those its slot holds are kept in view, the rest folded into its menu.
fn laid_out(tag: &str) {
    let Some(panel) = ROWS.with_borrow(|rows| rows.get(tag)?.panel.clone()) else {
        return;
    };
    let panel = &panel;
    let Some(slot) = panel
        .cast::<DependencyObject>()
        .ok()
        .and_then(|panel| VisualTreeHelper::GetParent(&panel).ok())
        .and_then(|border| border.cast::<FrameworkElement>().ok())
        .and_then(|border| LayoutInformation::GetLayoutSlot(&border).ok())
    else {
        return;
    };
    let Ok(children) = panel.Children() else {
        return;
    };
    let Some(mark) = mark_of(panel) else {
        return;
    };
    let decided =
        ROWS.with_borrow_mut(|rows| decide(rows.get_mut(tag)?, &children, &mark, slot.Width));
    let Some((kept, shown_mark)) = decided else {
        return;
    };
    let holder = holding(&children, kept.len()).map(|(index, _)| index);
    PATCHING.set(true);
    for (index, kept) in kept.iter().enumerate() {
        if let Ok(element) = children.GetAt(u32::try_from(index).unwrap_or(u32::MAX)) {
            let _ = element.SetVisibility(if *kept {
                Visibility::Visible
            } else {
                Visibility::Collapsed
            });
        }
    }
    let _ = mark.SetVisibility(if shown_mark {
        Visibility::Visible
    } else {
        Visibility::Collapsed
    });
    marks(tag, &children, &kept);
    PATCHING.set(false);
    write_menu(tag, panel);
    // The act holding the keyboard folded: it lands on the mark, which offers it.
    if let Some(index) = holder
        && !kept.get(index).copied().unwrap_or(true)
        && !super::ask_waits()
    {
        let asking = seen::asking();
        let _ = mark.Focus(FocusState::Programmatic);
        drop(asking);
    }
}

/// Measures again the acts of `held` that Windows laid out in `children`, and those folded where
/// her text size changed the others, and gives which acts a slot `across` wide keeps in view and
/// whether the mark stands, where that differs from what the row shows. Gives nothing while an act
/// is not yet measured.
fn decide(
    held: &mut Held,
    children: &super::bindings::UIElementCollection,
    mark: &UIElement,
    across: f32,
) -> Option<(Vec<bool>, bool)> {
    let measured = |element: &UIElement| element.DesiredSize().ok().map(|size| size.Width);
    let mut changed = false;
    let mut folded = Vec::new();
    for (index, width) in held.widths.iter_mut().enumerate() {
        let element = children.GetAt(u32::try_from(index).ok()?).ok()?;
        if element.Visibility().ok()? == Visibility::Visible {
            if let Some(now) = measured(&element)
                && (width.is_nan() || (now - *width).abs() > 0.5)
            {
                changed = changed || !width.is_nan();
                *width = now;
            }
        } else {
            folded.push((index, element));
        }
    }
    if mark.Visibility().ok()? == Visibility::Visible
        && let Some(now) = measured(mark)
    {
        held.mark_width = now;
    }
    // Her text size changed what the presses in view measure: the folded are measured again.
    if changed && !folded.is_empty() {
        for (index, element) in &folded {
            let _ = element.SetVisibility(Visibility::Visible);
            let _ = element.Measure(Size {
                Width: f32::INFINITY,
                Height: f32::INFINITY,
            });
            if let (Some(now), Some(width)) = (measured(element), held.widths.get_mut(*index)) {
                *width = now;
            }
            let _ = element.SetVisibility(Visibility::Collapsed);
        }
    }
    if held.widths.iter().any(|width| width.is_nan()) {
        return None;
    }
    let acts: Vec<Folding> = held
        .widths
        .iter()
        .zip(&held.orders)
        .map(|(width, order)| Folding::new(width + SPACING, u32::try_from(*order).unwrap_or(0)))
        .collect();
    let own_menu = !held.menu.is_empty();
    let mark_width = held.mark_width + SPACING;
    let kept = fold(
        &acts,
        across + SPACING,
        if own_menu {
            Mark::always(mark_width)
        } else {
            Mark::when_folding(mark_width)
        },
    );
    let shown_mark = own_menu || kept.iter().any(|kept| !kept);
    let mark_now = mark.Visibility().ok()? == Visibility::Visible;
    (kept != held.kept || shown_mark != mark_now).then(|| {
        held.kept.clone_from(&kept);
        (kept, shown_mark)
    })
}

/// Each open act's mark stands beneath it while it stands in the row, and not while folded.
fn marks(tag: &str, children: &super::bindings::UIElementCollection, kept: &[bool]) {
    let open: Vec<(usize, bool)> = ROWS.with_borrow(|rows| {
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
    for (index, open) in open {
        let Some(mark) = children
            .GetAt(u32::try_from(index).unwrap_or(u32::MAX))
            .ok()
            .and_then(|element| open_mark(&element))
        else {
            continue;
        };
        let shown = open && kept.get(index).copied().unwrap_or(true);
        let _ = mark.SetVisibility(if shown {
            Visibility::Visible
        } else {
            Visibility::Collapsed
        });
    }
}

/// Writes the menu the row's mark opens: the acts the row folds, in the row's order, then a line,
/// then the row's own items.
fn write_menu(tag: &str, panel: &Panel) {
    let Some(menu) = mark_of(panel)
        .and_then(|mark| mark.cast::<Button>().ok())
        .and_then(|mark| mark.Flyout().ok())
        .and_then(|menu| menu.cast::<MenuFlyout>().ok())
    else {
        return;
    };
    let Some((folded, own)) = ROWS.with_borrow(|rows| {
        let held = rows.get(tag)?;
        let folded: Vec<Act> = held
            .given
            .iter()
            .zip(&held.kept)
            .filter(|(_, kept)| !**kept)
            .map(|(act, _)| act.clone())
            .collect();
        Some((folded, Rc::clone(&held.menu)))
    }) else {
        return;
    };
    let Ok(items) = menu.Items() else {
        return;
    };
    let _ = items.Clear();
    let tag: Rc<str> = Rc::from(tag);
    for act in &folded {
        if let Ok(item) = menu_act(&tag, act) {
            let _ = items.Append(&item);
        }
    }
    if !folded.is_empty()
        && !own.is_empty()
        && let Ok(line) =
            MenuFlyoutSeparator::new().and_then(|line| line.cast::<MenuFlyoutItemBase>())
    {
        let _ = items.Append(&line);
    }
    for item in own.iter() {
        let made = match item {
            Item::Act(act) => menu_act(&tag, act),
            Item::Separator => {
                MenuFlyoutSeparator::new().and_then(|line| line.cast::<MenuFlyoutItemBase>())
            }
            Item::Submenu(submenu) => menu_submenu(&tag, submenu),
        };
        if let Ok(made) = made {
            let _ = items.Append(&made);
        }
    }
}

/// A menu of acts in the row's menu.
fn menu_submenu(tag: &Rc<str>, submenu: &Submenu) -> windows_core::Result<MenuFlyoutItemBase> {
    let made = MenuFlyoutSubItem::new()?;
    made.SetText(&HSTRING::from(&*submenu.words))?;
    if let Some(sign) = submenu.sign {
        made.SetIcon(&icon(sign)?)?;
    }
    let beneath = made.Items()?;
    for act in submenu.acts.iter() {
        beneath.Append(&menu_act(tag, act)?)?;
    }
    made.cast()
}

/// An act of the row's menu: checked where its form stands open.
fn menu_act(tag: &Rc<str>, act: &Act) -> windows_core::Result<MenuFlyoutItemBase> {
    let item: MenuFlyoutItem = match act.open {
        Some(open) => {
            let toggle = ToggleMenuFlyoutItem::new()?;
            toggle.SetIsChecked(open)?;
            toggle.cast()?
        }
        None => MenuFlyoutItem::new()?,
    };
    item.SetText(&HSTRING::from(&*act.words))?;
    if let Some(sign) = act.sign {
        item.SetIcon(&icon(sign)?)?;
    }
    item.cast::<Control>()?.SetIsEnabled(act.enabled)?;
    if let Some(name) = act.name.as_deref().filter(|name| !name.is_empty()) {
        AutomationProperties::SetName(&item.cast::<DependencyObject>()?, &HSTRING::from(name))?;
    }
    let (tag, words) = (tag.to_string(), act.words.to_string());
    // The item lives as long as its menu, and the handler with it.
    std::mem::forget(item.Click(move |sender, _| pressed(&tag, &words, sender.as_ref()))?);
    item.cast()
}

/// Asks the keyboard of the act or the mark `target` names in the row tagged `tag`, where it is a
/// compact row: an act in view takes it, and the mark takes it for an act folded or of the menu.
/// Gives whether it was taken, and nothing where the row is not compact.
pub(super) fn focus(tag: &str, target: &Target) -> Option<bool> {
    if !ROWS.with_borrow(|rows| rows.contains_key(tag)) {
        return None;
    }
    let Some(panel) = row_panel(tag) else {
        return Some(false);
    };
    if let Target::Act(words) = target {
        let index = ROWS.with_borrow(|rows| {
            rows.get(tag)
                .and_then(|held| held.acts.iter().position(|shape| shape.words == *words))
        });
        let element = index.and_then(|index| {
            panel
                .Children()
                .ok()?
                .GetAt(u32::try_from(index).ok()?)
                .ok()
        });
        if let Some(element) = element
            && element.Visibility().ok() == Some(Visibility::Visible)
            && let Some(press) = press_of(&element)
                .ok()
                .and_then(|press| press.cast::<UIElement>().ok())
        {
            return Some(press.Focus(FocusState::Programmatic).unwrap_or(false));
        }
    }
    Some(mark_of(&panel).is_some_and(|mark| {
        mark.Visibility().ok() == Some(Visibility::Visible)
            && mark.Focus(FocusState::Programmatic).unwrap_or(false)
    }))
}

/// The row tagged `tag` has gone with its drawing, or is drawn full now.
pub(super) fn gone(tag: &str) {
    ROWS.with_borrow_mut(|rows| {
        rows.remove(tag);
    });
}

#[cfg(test)]
mod tests {
    use super::{content, plain_toggle_keys};
    use crate::acts::act;
    use windows_reactor::{Callback, Symbol};

    #[test]
    fn a_press_holds_its_sign_at_an_acts_size_before_its_words() {
        let given = act("Pay & go", Callback::new(|()| {})).sign(Symbol::Accept);
        assert_eq!(
            content(&given),
            "<StackPanel Orientation='Horizontal' Spacing='8'>\
             <Viewbox Width='16' Height='16'><SymbolIcon Symbol='Accept'/></Viewbox>\
             <TextBlock Text='Pay &amp; go' VerticalAlignment='Center'/></StackPanel>"
        );
    }

    #[test]
    fn an_open_acts_toggle_keeps_its_unchecked_fill_in_every_state() {
        let keys = plain_toggle_keys();
        assert_eq!(keys.len(), 12);
        assert!(keys.contains(&(
            "ToggleButtonBackgroundCheckedPointerOver".to_owned(),
            "ToggleButtonBackgroundPointerOver".to_owned()
        )));
    }
}
