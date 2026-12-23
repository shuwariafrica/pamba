//! A window read as a screen reader reads it, by UI Automation's client.

#![allow(
    unsafe_code,
    reason = "UI Automation's client is reached through COM, and nothing safe beneath this tool offers it"
)]

use pamba_windows::Role;
use windows_core::{BSTR, HSTRING, Interface as _, Result};

use self::bindings::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CUIAutomation8, CoCreateInstance, CoInitializeEx,
    FindWindowW, HeadingLevel_None, IUIAutomation, IUIAutomationElement, IUIAutomationElement8,
    IUIAutomationTreeWalker, IUIAutomationValuePattern, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_GroupControlTypeId, UIA_ImageControlTypeId, UIA_PaneControlTypeId,
    UIA_TextControlTypeId, UIA_TitleBarControlTypeId, UIA_ValuePatternId,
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

    fn inside(&self, element: &IUIAutomationElement, things: &mut Vec<Thing>) -> Result<()> {
        // SAFETY: calls on live interfaces, here and for each sibling below. A walk that has come
        // to its end gives no element, which reads as an error whose code is success.
        let mut next = unsafe { self.walker.GetFirstChildElement(element) };
        loop {
            let child = match next {
                Ok(child) => child,
                Err(end) if end.code().is_ok() => return Ok(()),
                Err(refused) => return Err(refused),
            };
            // The window's own title and buttons are Windows'.
            if unsafe { child.CurrentControlType() }? != UIA_TitleBarControlTypeId {
                things.extend(thing(&child)?);
                self.inside(&child, things)?;
            }
            next = unsafe { self.walker.GetNextSiblingElement(&child) };
        }
    }
}

/// `element` as a thing of an outline, where an outline speaks of its kind.
#[allow(
    non_upper_case_globals,
    reason = "Windows' own names for the kinds of element, matched on"
)]
fn thing(element: &IUIAutomationElement) -> Result<Option<Thing>> {
    // SAFETY: calls on a live interface, here and below.
    let kind = unsafe { element.CurrentControlType() }?;
    let role = match kind {
        UIA_TextControlTypeId => heading(element)?.map_or(Role::Text, Role::Heading),
        UIA_ButtonControlTypeId => Role::Button,
        UIA_EditControlTypeId => Role::TextField,
        UIA_GroupControlTypeId => Role::Group,
        // What scrolls is a pane, said by its name where it has one.
        UIA_PaneControlTypeId if !unsafe { element.CurrentName() }?.is_empty() => Role::Group,
        UIA_ImageControlTypeId => Role::Picture,
        _ => return Ok(None),
    };
    let mut usable = unsafe { element.CurrentIsEnabled() }?.as_bool();
    let mut value = None;
    if role == Role::TextField {
        let text: IUIAutomationValuePattern =
            unsafe { element.GetCurrentPatternAs(UIA_ValuePatternId) }?;
        usable &= !unsafe { text.CurrentIsReadOnly() }?.as_bool();
        let read = words(&unsafe { text.CurrentValue() }?);
        // A field that hides its text is read as the marks it shows for it.
        let hides = unsafe { element.CurrentIsPassword() }?.as_bool();
        value = Some(read).filter(|read| !hides || read.chars().any(|mark| mark != '\u{25cf}'));
    }
    Ok(Some(Thing {
        role,
        name: words(&unsafe { element.CurrentName() }?),
        value,
        more: words(&unsafe { element.CurrentHelpText() }?),
        usable,
    }))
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
