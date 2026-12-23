//! A window read as a screen reader reads it, by UI Automation's client.

#![allow(
    unsafe_code,
    reason = "UI Automation's client is reached through COM, and nothing safe beneath this tool offers it"
)]

use pamba_windows::Role;
use windows_core::{BSTR, HSTRING, Interface as _, Result};

use self::bindings::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CUIAutomation8, CoCreateInstance, CoInitializeEx,
    ExpandCollapseState_Expanded, FindWindowW, HeadingLevel_None, IUIAutomation,
    IUIAutomationElement, IUIAutomationElement8, IUIAutomationExpandCollapsePattern,
    IUIAutomationGridPattern, IUIAutomationRangeValuePattern, IUIAutomationSelectionItemPattern,
    IUIAutomationSelectionPattern, IUIAutomationTogglePattern, IUIAutomationTreeWalker,
    IUIAutomationValuePattern, ToggleState_On, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_DataGridControlTypeId, UIA_EditControlTypeId,
    UIA_ExpandCollapsePatternId, UIA_GridPatternId, UIA_GroupControlTypeId,
    UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId, UIA_ListControlTypeId,
    UIA_ListItemControlTypeId, UIA_PaneControlTypeId, UIA_ProgressBarControlTypeId,
    UIA_RadioButtonControlTypeId, UIA_RangeValuePatternId, UIA_SelectionItemPatternId,
    UIA_SelectionPatternId, UIA_SliderControlTypeId, UIA_SpinnerControlTypeId,
    UIA_StatusBarControlTypeId, UIA_TabControlTypeId, UIA_TabItemControlTypeId,
    UIA_TableControlTypeId, UIA_TextControlTypeId, UIA_TitleBarControlTypeId, UIA_TogglePatternId,
    UIA_ValuePatternId,
};
use crate::compared::Thing;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;

/// UI Automation's client, on a thread that draws no window: a client that asks a window's own
/// thread about that window waits for itself.
pub(crate) struct Reader {
    client: IUIAutomation,
    walker: IUIAutomationTreeWalker,
}

impl Reader {
    /// The client, for the calling thread, which joins COM's many-threaded part for its life.
    pub(crate) fn new() -> Result<Self> {
        // SAFETY: called on a thread of this tool's own, which has joined no other part and
        // stays joined until the process ends.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED.cast_unsigned()) }.ok()?;
        // SAFETY: COM is joined above, and the class is made as the interface it implements.
        let client: IUIAutomation = unsafe {
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER.cast_unsigned())
        }?;
        // SAFETY: a call on a live interface, on the thread that made it.
        let walker = unsafe { client.ControlViewWalker() }?;
        Ok(Self { client, walker })
    }

    /// Each thing in the window titled `title` that an outline speaks of, in the order read; none
    /// where no such window stands.
    pub(crate) fn window(&self, title: &str) -> Result<Vec<Thing>> {
        // SAFETY: the title is a string that lives through the call.
        let window = unsafe { FindWindowW(None, &HSTRING::from(title)) };
        let mut things = Vec::new();
        if window.is_null() {
            return Ok(things);
        }
        // SAFETY: a call on a live interface; a window that has gone since is refused as an error.
        let root = unsafe { self.client.ElementFromHandle(window.cast()) }?;
        self.inside(&root, &mut things)?;
        Ok(things)
    }

    /// Adds to `things` each thing under `element`, in the order read.
    fn inside(&self, element: &IUIAutomationElement, things: &mut Vec<Thing>) -> Result<()> {
        for child in self.children(element)? {
            // SAFETY: a call on a live interface.
            // The window's own title and buttons are Windows'.
            if unsafe { child.CurrentControlType() }? == UIA_TitleBarControlTypeId {
                continue;
            }
            let thing = self.thing(&child)?;
            // The options of a choice, the words and the close of a notice, and the box and the marks of a number are
            // its own.
            let whole = thing.as_ref().is_some_and(|thing| {
                matches!(
                    thing.role,
                    Role::Choice | Role::Notice | Role::Tabs | Role::NumberField
                )
            });
            things.extend(thing);
            if !whole {
                self.inside(&child, things)?;
            }
        }
        Ok(())
    }

    /// What stands directly in `element`, in the order read.
    fn children(&self, element: &IUIAutomationElement) -> Result<Vec<IUIAutomationElement>> {
        let mut children = Vec::new();
        // SAFETY: calls on live interfaces, here and for each sibling below. A walk that has come
        // to its end gives no element, which reads as an error whose code is success.
        let mut next = unsafe { self.walker.GetFirstChildElement(element) };
        loop {
            let child = match next {
                Ok(child) => child,
                Err(end) if end.code().is_ok() => return Ok(children),
                Err(refused) => return Err(refused),
            };
            next = unsafe { self.walker.GetNextSiblingElement(&child) };
            children.push(child);
        }
    }

    /// The names of what stands directly in `element` and is of `kind`, each with its element.
    fn named(
        &self,
        element: &IUIAutomationElement,
        kind: i32,
    ) -> Result<Vec<(String, IUIAutomationElement)>> {
        let mut named = Vec::new();
        for child in self.children(element)? {
            // SAFETY: calls on a live interface.
            if unsafe { child.CurrentControlType() }? == kind {
                named.push((words(&unsafe { child.CurrentName() }?), child));
            }
        }
        Ok(named)
    }

    /// The tabs of a strip, each by its words: Windows stands them in a list of its own inside it.
    fn tabs(&self, element: &IUIAutomationElement) -> Result<Vec<(String, IUIAutomationElement)>> {
        let mut tabs = self.named(element, UIA_TabItemControlTypeId)?;
        for child in self.children(element)? {
            tabs.extend(self.tabs(&child)?);
        }
        Ok(tabs)
    }

    /// `element` as a thing of an outline, where an outline speaks of its kind.
    #[allow(
        non_upper_case_globals,
        reason = "Windows' own names for the kinds of element, matched on"
    )]
    fn thing(&self, element: &IUIAutomationElement) -> Result<Option<Thing>> {
        // SAFETY: calls on a live interface, here and below.
        let kind = unsafe { element.CurrentControlType() }?;
        let mut usable = unsafe { element.CurrentIsEnabled() }?.as_bool();
        let name = words(&unsafe { element.CurrentName() }?);
        let mut options = None;
        let (role, value) = match kind {
            UIA_TextControlTypeId => (heading(element)?.map_or(Role::Text, Role::Heading), None),
            UIA_HyperlinkControlTypeId => (Role::Link, None),
            UIA_ImageControlTypeId => (Role::Picture, None),
            UIA_ListControlTypeId => (Role::List, None),
            UIA_ListItemControlTypeId => (Role::Row, picked(element).then(|| "chosen".to_owned())),
            UIA_CheckBoxControlTypeId => (Role::Checkbox, turned(element)),
            // Windows makes a button of a switch, of what stays pressed, of what opens and of a day, and tells them by
            // what they do and what they are.
            UIA_ButtonControlTypeId => {
                // SAFETY: a call on a live interface.
                let class = words(&unsafe { element.CurrentClassName() }?);
                match (class.as_str(), turned(element), opened(element)) {
                    ("CalendarDatePicker", ..) => {
                        (Role::DateField, Some(typed(element)?.0.unwrap_or_default()))
                    }
                    ("ToggleSwitch", turned @ Some(_), _) => (Role::Switch, turned),
                    (_, turned @ Some(_), _) => (Role::ToggleButton, turned),
                    (_, None, opened @ Some(_)) => (Role::Expander, opened),
                    (_, None, None) => (Role::Button, None),
                }
            }
            UIA_SpinnerControlTypeId => {
                let held = figure(element)
                    .map(|(at, _)| at)
                    .filter(|at| at.is_finite());
                (
                    Role::NumberField,
                    Some(held.map_or_default(|at| at.to_string())),
                )
            }
            UIA_TabControlTypeId => {
                let tabs = self.tabs(element)?;
                let front = tabs.iter().find(|(_, tab)| picked(tab));
                let front = front.map(|(words, _)| words.clone());
                options = Some(tabs.into_iter().map(|(words, _)| words).collect());
                (Role::Tabs, front)
            }
            UIA_TableControlTypeId | UIA_DataGridControlTypeId => (Role::Table, grid(element)),
            UIA_EditControlTypeId => {
                let (text, fixed) = typed(element)?;
                usable &= !fixed;
                (Role::TextField, text)
            }
            UIA_SliderControlTypeId => {
                (Role::Slider, figure(element).map(|(at, _)| at.to_string()))
            }
            UIA_ProgressBarControlTypeId => (
                Role::Progress,
                figure(element).map(|(at, most)| format!("{:.0}%", at / most * 100.0)),
            ),
            // Its words follow its title inside it.
            UIA_StatusBarControlTypeId => (
                Role::Notice,
                self.named(element, UIA_TextControlTypeId)?
                    .pop()
                    .map(|(words, _)| words),
            ),
            UIA_ComboBoxControlTypeId => (Role::Choice, chosen(element)),
            UIA_GroupControlTypeId | UIA_PaneControlTypeId => {
                let radios = self.named(element, UIA_RadioButtonControlTypeId)?;
                if radios.is_empty() {
                    // What holds others and is called by nothing is not met.
                    if name.is_empty() {
                        return Ok(None);
                    }
                    (Role::Group, None)
                } else {
                    let chosen = radios.iter().find(|(_, radio)| picked(radio));
                    let chosen = chosen.map(|(words, _)| words.clone());
                    options = Some(radios.into_iter().map(|(words, _)| words).collect());
                    (Role::Choice, chosen)
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(Thing {
            role,
            name,
            value,
            options,
            more: words(&unsafe { element.CurrentHelpText() }?),
            usable,
        }))
    }
}

/// What `element` gives of the pattern `id`, where it has it.
fn pattern<T: windows_core::Interface>(element: &IUIAutomationElement, id: i32) -> Option<T> {
    // SAFETY: a call on a live interface, whose answer is asked for as the interface wanted.
    unsafe { element.GetCurrentPatternAs(id) }.ok()
}

/// Whether what is turned on and off stands on, as an outline says it.
fn turned(element: &IUIAutomationElement) -> Option<String> {
    let toggle: IUIAutomationTogglePattern = pattern(element, UIA_TogglePatternId)?;
    // SAFETY: a call on a live interface.
    let on = unsafe { toggle.CurrentToggleState() }.ok()? == ToggleState_On;
    Some(if on { "on" } else { "off" }.to_owned())
}

/// Whether what opens and shuts stands open, as an outline says it.
fn opened(element: &IUIAutomationElement) -> Option<String> {
    let opens: IUIAutomationExpandCollapsePattern = pattern(element, UIA_ExpandCollapsePatternId)?;
    // SAFETY: a call on a live interface.
    let open = unsafe { opens.CurrentExpandCollapseState() }.ok()? == ExpandCollapseState_Expanded;
    Some(if open { "open" } else { "shut" }.to_owned())
}

/// Where a figure stands, and the most it may be.
fn figure(element: &IUIAutomationElement) -> Option<(f64, f64)> {
    let range: IUIAutomationRangeValuePattern = pattern(element, UIA_RangeValuePatternId)?;
    // SAFETY: calls on a live interface.
    unsafe { Some((range.CurrentValue().ok()?, range.CurrentMaximum().ok()?)) }
}

/// How many rows and columns a table says it has, as an outline says it.
fn grid(element: &IUIAutomationElement) -> Option<String> {
    let grid: IUIAutomationGridPattern = pattern(element, UIA_GridPatternId)?;
    // SAFETY: calls on a live interface.
    let (rows, columns) = unsafe {
        (
            grid.CurrentRowCount().ok()?,
            grid.CurrentColumnCount().ok()?,
        )
    };
    Some(format!("{rows} rows, {columns} columns"))
}

/// Whether an option is the one chosen.
fn picked(element: &IUIAutomationElement) -> bool {
    pattern::<IUIAutomationSelectionItemPattern>(element, UIA_SelectionItemPatternId)
        // SAFETY: a call on a live interface.
        .and_then(|item| unsafe { item.CurrentIsSelected() }.ok())
        .is_some_and(windows_core::BOOL::as_bool)
}

/// The words of what is chosen in a list that is shut, where anything is.
fn chosen(element: &IUIAutomationElement) -> Option<String> {
    let list: IUIAutomationSelectionPattern = pattern(element, UIA_SelectionPatternId)?;
    // SAFETY: calls on live interfaces; the first is asked for only where there is one.
    unsafe {
        let chosen = list.GetCurrentSelection().ok()?;
        if chosen.Length().ok()? == 0 {
            return None;
        }
        let words_of = chosen.GetElement(0).ok()?.CurrentName().ok()?;
        Some(words(&words_of))
    }
}

/// The text of a field, none where it hides it, and whether it is fixed.
fn typed(element: &IUIAutomationElement) -> Result<(Option<String>, bool)> {
    // SAFETY: calls on live interfaces.
    unsafe {
        let text: IUIAutomationValuePattern = element.GetCurrentPatternAs(UIA_ValuePatternId)?;
        let read = words(&text.CurrentValue()?);
        // A field that hides its text is read as the marks it shows for it.
        let hides = element.CurrentIsPassword()?.as_bool();
        let shown = Some(read).filter(|read| !hides || read.chars().any(|mark| mark != '\u{25cf}'));
        Ok((shown, text.CurrentIsReadOnly()?.as_bool()))
    }
}

/// The level `element` heads what follows it at, where it heads anything.
fn heading(element: &IUIAutomationElement) -> Result<Option<u8>> {
    let element: IUIAutomationElement8 = element.cast()?;
    // SAFETY: a call on a live interface.
    let level = unsafe { element.CurrentHeadingLevel() }? - HeadingLevel_None;
    Ok(u8::try_from(level).ok().filter(|level| *level > 0))
}

fn words(read: &BSTR) -> String {
    String::from_utf16_lossy(read)
}
