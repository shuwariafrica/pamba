//! A list she chooses rows from: which rows stand chosen kept in step with Windows' own, a row
//! opened by Enter and by a double press, and the chosen rows copied by Ctrl+C.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows_core::{IInspectable, Interface as _, Result};
use windows_reactor::Setting;

use crate::view::Selection;
use crate::windows::clipboard::{Copied, copy};
use crate::windows::drawn::{Ui, bindings};

/// Windows' numbers of the keys a list answers itself.
const ENTER: i32 = 13;
const C: i32 = 67;
const CONTROL: i32 = 17;

/// What takes the rows she chose.
pub(crate) type Selected = Rc<dyn Fn(Selection)>;
/// What takes the place of a row.
pub(crate) type AtRow = Rc<dyn Fn(usize)>;
/// What gives the line Ctrl+C copies for a row.
pub(crate) type Line = Rc<dyn Fn(usize) -> String>;

/// What a list's drawing asks of its native list.
#[derive(Clone)]
pub(crate) struct Listed {
    pub(crate) chosen: Selection,
    pub(crate) select: Option<Selected>,
    pub(crate) open: Option<AtRow>,
    pub(crate) copy: Option<Line>,
}

fn same<T: ?Sized>(one: Option<&Rc<T>>, other: Option<&Rc<T>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Rc::ptr_eq(one, other),
        (None, None) => true,
        _ => false,
    }
}

impl PartialEq for Listed {
    fn eq(&self, other: &Self) -> bool {
        self.chosen == other.chosen
            && same(self.select.as_ref(), other.select.as_ref())
            && same(self.open.as_ref(), other.open.as_ref())
            && same(self.copy.as_ref(), other.copy.as_ref())
    }
}

/// What a list keeps with its native list: what its latest drawing asked, and what hears her.
pub(crate) struct Kept {
    asked: Rc<RefCell<Listed>>,
    /// Raised while the drawing's own choice is written, which Windows tells as a change too.
    writing: Rc<Cell<bool>>,
    list: bindings::ListViewBase,
    _heard: Vec<windows_core::EventRevoker>,
}

/// The rows Windows holds chosen in `list`.
fn chosen(list: &bindings::ListViewBase) -> Result<Selection> {
    let ranges = list.SelectedRanges()?;
    let mut read = Vec::new();
    for at in 0..ranges.Size()? {
        let range = ranges.GetAt(at)?;
        let first = usize::try_from(range.FirstIndex()?).unwrap_or(0);
        let length = usize::try_from(range.Length()?).unwrap_or(0);
        read.push(first..first.saturating_add(length));
    }
    Ok(Selection::from_ranges(read))
}

/// Has Windows hold exactly the rows of `wanted` chosen in `list`.
fn choose(list: &bindings::ListViewBase, wanted: &Selection) -> Result<()> {
    let held = chosen(list)?;
    if held == *wanted {
        return Ok(());
    }
    let range = |range: &std::ops::Range<usize>| {
        bindings::ItemIndexRange::CreateInstance(
            i32::try_from(range.start).unwrap_or(i32::MAX),
            u32::try_from(range.len()).unwrap_or(u32::MAX),
        )
    };
    for held in held.ranges() {
        list.DeselectRange(&range(held)?)?;
    }
    for wanted in wanted.ranges() {
        list.SelectRange(&range(wanted)?)?;
    }
    Ok(())
}

impl Kept {
    /// Writes what the latest drawing holds chosen, where Windows holds otherwise.
    fn write(&self) {
        let wanted = self.asked.borrow().chosen.clone();
        self.writing.set(true);
        let written = choose(&self.list, &wanted);
        self.writing.set(false);
        if let Err(refused) = written {
            crate::windows::told::refused("the rows a list holds chosen", &refused);
        }
    }
}

/// What each handler of a list holds: the list, what its latest drawing asked, and whether the
/// drawing's own choice is being written.
type Heard = Ui<(bindings::ListViewBase, Rc<RefCell<Listed>>, Rc<Cell<bool>>)>;

/// The handlers of what she does in `list`.
fn hear(
    list: &bindings::ListViewBase,
    asked: &Rc<RefCell<Listed>>,
    writing: &Rc<Cell<bool>>,
) -> Result<Vec<windows_core::EventRevoker>> {
    let held = || -> Heard { Ui::new((list.clone(), Rc::clone(asked), Rc::clone(writing))) };
    let changed = held();
    let selection = list
        .cast::<bindings::Selector>()?
        .SelectionChanged(move |_, _| {
            let Some((list, asked, writing)) = changed.get() else {
                return;
            };
            if writing.get() {
                return;
            }
            let Ok(now) = chosen(list) else {
                return;
            };
            let select = {
                let asked = asked.borrow();
                (asked.chosen != now)
                    .then(|| asked.select.clone())
                    .flatten()
            };
            if let Some(select) = select {
                select(now);
            }
        })?;
    let element: bindings::UIElement = list.cast()?;
    let opened = |held: &Heard| {
        let (list, asked, _) = held.get()?;
        let open = asked.borrow().open.clone()?;
        let first = chosen(list).ok()?.first()?;
        Some(move || open(first))
    };
    let tapped = held();
    let double = element.DoubleTapped(move |_, tap| {
        if !tap.as_ref().is_some_and(on_a_row) {
            return;
        }
        if let Some(open) = opened(&tapped) {
            if let Some(tap) = tap.as_ref() {
                let _ = tap.SetHandled(true);
            }
            open();
        }
    })?;
    let keyed = held();
    // Heard on its way down to the row: a row takes Enter as a press of its own, which would leave
    // it alone chosen, and no key it takes comes back up.
    let key = element.PreviewKeyDown(move |_, key| {
        let Some(key) = key.as_ref().filter(|key| on_a_row(*key)) else {
            return;
        };
        let Ok(code) = key.Key().map(|key| key.0) else {
            return;
        };
        if code == ENTER {
            if let Some(open) = opened(&keyed) {
                let _ = key.SetHandled(true);
                open();
            }
        } else if code == C && control_held() {
            let Some((list, asked, _)) = keyed.get() else {
                return;
            };
            let Some(line) = asked.borrow().copy.clone() else {
                return;
            };
            let Ok(rows) = chosen(list) else {
                return;
            };
            if rows.is_empty() {
                return;
            }
            let lines: Vec<String> = rows.iter().map(|at| line(at)).collect();
            let _ = key.SetHandled(true);
            // What came of the copy is Windows' own to show: the clipboard holds it or does not.
            copy(&Copied::plain(lines.join("\r\n")), |_| ());
        }
    })?;
    Ok(vec![selection, double, key])
}

/// Whether what `event` tells of fell on a row itself, and not on a control the row holds, which
/// answers its own keys and presses.
fn on_a_row(event: &impl windows_core::Interface) -> bool {
    let Ok(source) = event
        .cast::<bindings::RoutedEventArgs>()
        .and_then(|event| event.OriginalSource())
    else {
        return false;
    };
    let mut at = source.cast::<bindings::DependencyObject>().ok();
    while let Some(element) = at {
        // The engine stands each row in a plain content control, which answers nothing itself.
        let shell = element
            .cast::<IInspectable>()
            .and_then(|element| element.GetRuntimeClassName())
            .is_ok_and(|class| class == "Microsoft.UI.Xaml.Controls.ContentControl");
        if !shell && element.cast::<bindings::Control>().is_ok() {
            return element.cast::<bindings::ListViewItem>().is_ok();
        }
        at = bindings::VisualTreeHelper::GetParent(&element).ok();
    }
    false
}

/// Whether Ctrl is held now.
fn control_held() -> bool {
    bindings::InputKeyboardSource::GetKeyStateForCurrentThread(bindings::VirtualKey(CONTROL))
        .is_ok_and(|state| state.0 & bindings::CoreVirtualKeyStates::Down.0 != 0)
}

impl Setting for Listed {
    type Held = Option<Kept>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let list: bindings::ListViewBase = native.cast().ok()?;
        let asked = Rc::new(RefCell::new(self.clone()));
        let writing = Rc::new(Cell::new(false));
        let heard = match hear(&list, &asked, &writing) {
            Ok(heard) => heard,
            Err(refused) => {
                crate::windows::told::refused("a list's hearing of her choice", &refused);
                Vec::new()
            }
        };
        let kept = Kept {
            asked,
            writing,
            list,
            _heard: heard,
        };
        kept.write();
        Some(kept)
    }

    // The list goes on hearing her: only what its drawing asks is given anew.
    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        let Some(kept) = held else {
            return self.apply(native);
        };
        kept.asked.replace(self.clone());
        kept.write();
        Some(kept)
    }
}
