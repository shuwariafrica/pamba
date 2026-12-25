//! A table Windows reads as one: XAML's grid, composed here so that its peer says it is a table and
//! gives the grid and table patterns, and each cell, composed the same way, says it is a data item
//! with the grid item and table item patterns and its column's head. Narrator then reads the
//! table's rows and columns, each head as she moves across, and each cell's words.
//!
//! XAML lets an element choose its peer only through the element's `OnCreateAutomationPeer` and the
//! peer's own overrides, so both are composed over XAML's classes. Every override not taken is
//! handed to the class's own: Windows' factory keeps that inner object in a slot of the composed
//! object, which [`Keeping`] reads once the factory has written it, as C++/WinRT keeps its own.

#![allow(
    unsafe_code,
    reason = "a composed object reaches XAML's own overrides only through the inner object Windows' factory writes into its slot"
)]
#![allow(
    clippy::inline_always,
    reason = "windows-core's `implement` writes the conversions of `Element` and `Peer` `#[inline(always)]`, beside them, where no narrower allowance reaches"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::thread::{self, ThreadId};

use windows_core::{
    Array, Compose, Error, HRESULT, IInspectable, IUnknownImpl as _, Interface, Result, implement,
};

use super::bindings::{Border, UIElement as DrawnElement};
use super::{once_in_tree, tagged};
use crate::windows::table::Given;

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
    reason = "written by Microsoft's generator from XAML's own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;
#[allow(
    non_snake_case,
    reason = "each method is named as XAML's override it implements"
)]
mod forward;

use self::bindings::{
    AutomationControlType, AutomationPeer, AutomationProperties, ColumnDefinition,
    DependencyObject, FrameworkElement, FrameworkElementAutomationPeer, Grid, GridLength,
    GridUnitType, IAutomationPeerOverrides, IAutomationPeerProtected, IGridItemProvider,
    IGridItemProvider_Impl, IGridProvider, IGridProvider_Impl, IItemContainerMapping,
    IItemsControl, IListViewBase, IRangeValueProvider, IRangeValueProvider_Impl,
    IRawElementProviderSimple, ITableItemProvider, ITableItemProvider_Impl, ITableProvider,
    ITableProvider_Impl, IUIElement, IUIElementOverrides, KeyboardNavigationMode, ListView,
    ListViewAutomationPeer, Panel, PatternInterface, RowDefinition, RowOrColumnMajor, Selector,
    TextBlock, UIElement, VisualTreeHelper,
};

/// Windows' code for a call made where what it needs is not there.
const UNEXPECTED: HRESULT = HRESULT(0x8000_FFFF_u32.cast_signed());
/// Windows' code for a call made from a thread other than the object's.
const WRONG_THREAD: HRESULT = HRESULT(0x8001_010E_u32.cast_signed());

thread_local! {
    /// What the table's objects keep of XAML's, by number: XAML's objects stand on the window's
    /// thread alone, and a composed object must be `Send` and `Sync`.
    static KEPT: RefCell<HashMap<u64, Box<dyn Any>>> = RefCell::new(HashMap::new());
}

static NUMBERS: AtomicU64 = AtomicU64::new(0);

/// A value of XAML's kept on the thread it was made on, reached there alone.
struct Kept<T> {
    number: u64,
    owner: ThreadId,
    kind: PhantomData<fn() -> T>,
}

impl<T: Clone + 'static> Kept<T> {
    fn new(value: T) -> Self {
        let number = NUMBERS.fetch_add(1, Ordering::Relaxed);
        KEPT.with_borrow_mut(|kept| kept.insert(number, Box::new(value)));
        Self {
            number,
            owner: thread::current().id(),
            kind: PhantomData,
        }
    }

    fn get(&self) -> Result<T> {
        if thread::current().id() != self.owner {
            return Err(Error::from_hresult(WRONG_THREAD));
        }
        KEPT.with_borrow(|kept| {
            kept.get(&self.number)
                .and_then(|value| value.downcast_ref::<T>())
                .cloned()
        })
        .ok_or_else(|| Error::from_hresult(UNEXPECTED))
    }
}

impl<T> Drop for Kept<T> {
    fn drop(&mut self) {
        // Dropped elsewhere, the value goes with the window's thread.
        if thread::current().id() == self.owner {
            let _ = KEPT.try_with(|kept| kept.borrow_mut().remove(&self.number));
        }
    }
}

/// The inner object a composed object stands over: XAML's own, whose overrides are the class's.
#[derive(Default)]
struct Base(OnceLock<Kept<IInspectable>>);

impl Base {
    /// The inner object as `I`.
    fn get<I: Interface>(&self) -> Result<I> {
        self.0
            .get()
            .ok_or_else(|| Error::from_hresult(UNEXPECTED))?
            .get()?
            .cast()
    }
}

/// An object to compose that records where Windows' factory writes the inner object.
struct Keeping<'s, T> {
    implementation: T,
    slot: &'s Cell<*const Option<IInspectable>>,
}

impl<T: Compose> Compose for Keeping<'_, T> {
    unsafe fn compose<'a>(keeping: Self) -> (IInspectable, &'a mut Option<IInspectable>) {
        // SAFETY: the caller keeps `Compose::compose`'s contract, which is passed on unchanged;
        // the slot's address is only recorded.
        let (outer, slot) = unsafe { T::compose(keeping.implementation) };
        keeping.slot.set(ptr::from_mut(&mut *slot).cast_const());
        (outer, slot)
    }
}

/// `implementation` composed by `make`, a composable factory, its inner object kept in `base`.
fn composed<T: Compose, R>(
    implementation: T,
    base: &Base,
    make: impl FnOnce(Keeping<'_, T>) -> Result<R>,
) -> Result<R> {
    let slot = Cell::new(ptr::null());
    let object = make(Keeping {
        implementation,
        slot: &slot,
    })?;
    // SAFETY: the slot lies inside the composed object, which `object` holds; Windows' factory wrote
    // it once before returning, and nothing writes it again (`ComposeBase`'s contract), so it is
    // read here while the object stands and no mutable reference to it is alive.
    let inner = unsafe { slot.get().as_ref() }
        .and_then(Option::clone)
        .ok_or_else(|| Error::from_hresult(UNEXPECTED))?;
    let _ = base.0.set(Kept::new(inner));
    Ok(object)
}

/// What the table knows of itself, for its peer and its cells' peers.
#[derive(Default)]
struct Layout {
    rows: i32,
    columns: i32,
    /// Each head, in order.
    heads: OnceLock<Vec<FrameworkElement>>,
    /// Each row's cells, in order.
    cells: OnceLock<Vec<Vec<FrameworkElement>>>,
    /// The table's own element, held weakly: the table holds the layout.
    table: OnceLock<Kept<windows_core::Weak<FrameworkElement>>>,
}

/// What an element of the table is, which decides what its peer says.
#[derive(Clone)]
enum Role {
    Table(Arc<Layout>),
    Head {
        column: i32,
        layout: Weak<Layout>,
    },
    Cell {
        row: i32,
        column: i32,
        layout: Weak<Layout>,
    },
    /// A list view, read as a table where a table names it.
    List,
    /// A list view a table names: its peer.
    Listed(Arc<Listed>),
    /// A region a screen reader finds as a landmark: a grid of one child, whose name, kind and
    /// word of kind XAML's own peer reads from the properties the drawing sets on it.
    Landmark,
    /// Something drawn that tells what its name says: a grid of one child, read as an image.
    Picture,
    /// How much of a whole there is: a grid read as a bar of progress, whose value is told by the
    /// share its drawing gave it, as it is at the moment it is asked for.
    Level,
}

thread_local! {
    /// The share each level's element shows, by the element.
    static SHARES: RefCell<HashMap<usize, crate::view::Share>> = RefCell::new(HashMap::new());
}

/// The element's own number for as long as it stands.
fn number(element: &impl Interface) -> Result<usize> {
    Ok(element.cast::<windows_core::IUnknown>()?.as_raw() as usize)
}

/// How much of a whole an element shows, told to whoever reads it: asked of a level's element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shows(pub(crate) crate::view::Share);

/// A share told of an element, forgotten when the element goes.
pub(crate) struct Shown(usize);

impl Drop for Shown {
    fn drop(&mut self) {
        let _ = SHARES.try_with(|shares| shares.borrow_mut().remove(&self.0));
    }
}

impl windows_reactor::Setting for Shows {
    type Held = Option<Shown>;

    fn apply(&self, native: &IInspectable) -> Self::Held {
        let number = number(native).ok()?;
        SHARES.with_borrow_mut(|shares| shares.insert(number, self.0));
        Some(Shown(number))
    }

    fn change(&self, native: &IInspectable, held: Self::Held) -> Self::Held {
        match held {
            // The element is the one it was: its share is written over.
            Some(shown) => {
                SHARES.with_borrow_mut(|shares| shares.insert(shown.0, self.0));
                Some(shown)
            }
            None => self.apply(native),
        }
    }
}

/// What a list read as a table knows of itself: the table that names it, how many rows and columns
/// it holds, and the list, held weakly, for a row to be brought into view.
struct Listed {
    tag: String,
    rows: i32,
    columns: i32,
    list: Kept<windows_core::Weak<ListView>>,
}

impl Listed {
    fn list(&self) -> Result<ListView> {
        self.list
            .get()?
            .upgrade()
            .ok_or_else(|| Error::from_hresult(UNEXPECTED))
    }

    /// The cell at `row` and `column`, its row brought into view first where Windows has not shown
    /// it, since a row is built only as it is shown.
    fn cell(&self, row: i32, column: i32) -> Result<DependencyObject> {
        let list = self.list()?;
        let mapping = list.cast::<IItemContainerMapping>()?;
        let container = match mapping.ContainerFromIndex(row) {
            Ok(container) => container,
            Err(error) if error.code() == HRESULT(0) => {
                let item = list
                    .cast::<IItemsControl>()?
                    .Items()?
                    .cast::<windows_collections::IVector<IInspectable>>()?
                    .GetAt(u32::try_from(row).map_err(|_| Error::from_hresult(UNEXPECTED))?)?;
                list.cast::<IListViewBase>()?.ScrollIntoView(&item)?;
                list.cast::<IUIElement>()?.UpdateLayout()?;
                mapping.ContainerFromIndex(row)?
            }
            Err(error) => return Err(error),
        };
        found(&container, &cell_tag(&self.tag, column))
    }

    /// Each column's head, in order, wherever it stands in the window.
    fn heads(&self) -> Result<Vec<DependencyObject>> {
        (0..self.columns)
            .map(|column| {
                tagged(&head_tag(&self.tag, column))
                    .ok_or_else(|| Error::from_hresult(UNEXPECTED))?
                    .cast::<DependencyObject>()
            })
            .collect()
    }
}

/// The automation id of a list's cell in `column`, under the table tagged `tag`.
pub(crate) fn cell_tag(tag: &str, column: i32) -> String {
    format!("{tag}-cell-{column}")
}

/// The automation id of the head of `column`, under the table tagged `tag`.
pub(crate) fn head_tag(tag: &str, column: i32) -> String {
    format!("{tag}-head-{column}")
}

/// The automation id of the row of heads, under the table tagged `tag`.
pub(crate) fn heads_tag(tag: &str) -> String {
    format!("{tag}-heads")
}

/// Makes the row of heads tagged `tag` one stop for Tab. Does nothing where the row is not in the
/// window's content.
pub(crate) fn one_stop(tag: &str) {
    let Some(row) = tagged(tag).and_then(|row| row.cast::<UIElement>().ok()) else {
        return;
    };
    // A row that refuses keeps a stop at each head, which she still reaches by Tab.
    let _ = row.SetTabFocusNavigation(KeyboardNavigationMode::Once);
}

/// The row she has chosen in the list tagged `tag`, as the list holds it, or none where she has
/// chosen none.
pub(crate) fn chosen(tag: &str) -> Option<IInspectable> {
    let list = tagged(tag)?.cast::<Selector>().ok()?;
    (list.SelectedIndex().ok()? >= 0)
        .then(|| list.SelectedItem().ok())
        .flatten()
}

/// Chooses `row` again in the list tagged `tag` where the list let go of it: Windows keeps the
/// choice of a row that a new order leaves in sight, and drops that of any other. Does nothing
/// where a row is chosen by now, or where `row` is in the list no longer.
pub(crate) fn choose_again(tag: &str, row: &IInspectable) {
    let Some(list) = tagged(tag) else { return };
    let again = || {
        let chooser = list.cast::<Selector>()?;
        if chooser.SelectedIndex()? >= 0 {
            return Ok(());
        }
        let mut at = 0;
        let stands = list
            .cast::<IItemsControl>()?
            .Items()?
            .cast::<windows_collections::IVector<IInspectable>>()?
            .IndexOf(row, &mut at)?;
        match i32::try_from(at) {
            Ok(at) if stands => chooser.SetSelectedIndex(at),
            _ => Ok(()),
        }
    };
    // A list that refuses leaves her to choose the row again.
    let _: Result<()> = again();
}

/// Scrolls the list tagged `tag` to its first row. Does nothing where the list is not in the
/// window's content or holds no row.
pub(crate) fn to_top(tag: &str) {
    let Some(list) = tagged(tag) else { return };
    let first = || {
        let rows = list.cast::<IItemsControl>()?.Items()?;
        let first = rows
            .cast::<windows_collections::IVector<IInspectable>>()?
            .GetAt(0)?;
        list.cast::<IListViewBase>()?.ScrollIntoView(&first)
    };
    // A list that refuses stands where it stood, in her order all the same.
    let _ = first();
}

/// The element under `from` whose automation id is `tag`, `from` itself included; the search goes
/// no deeper than a row's view does.
fn found(from: &DependencyObject, tag: &str) -> Result<DependencyObject> {
    const DEEPEST: usize = 16;
    let mut level = vec![from.clone()];
    for _ in 0..DEEPEST {
        let mut next = Vec::new();
        for at in level {
            if AutomationProperties::GetAutomationId(&at)? == tag {
                return Ok(at);
            }
            for child in 0..VisualTreeHelper::GetChildrenCount(&at)? {
                next.push(VisualTreeHelper::GetChild(&at, child)?);
            }
        }
        level = next;
    }
    Err(Error::from_hresult(UNEXPECTED))
}

thread_local! {
    /// Each list a table names, by its automation id: its rows and columns.
    static LISTED: RefCell<HashMap<String, (i32, i32)>> = RefCell::new(HashMap::new());
}

/// Names the list view tagged `tag` a table of `rows` and `columns`, so its peer is a table's.
pub(crate) fn name_list_table(tag: &str, rows: i32, columns: i32) {
    LISTED.with_borrow_mut(|listed| listed.insert(tag.to_owned(), (rows, columns)));
}

/// A landmark of Pamba's own, which the reactor makes each landmark as.
pub(crate) fn composed_landmark() -> Result<IInspectable> {
    element(Role::Landmark)?.cast()
}

/// What a drawn thing stands in to be read as an image by its name: XAML gives a drawn path no peer.
pub(crate) fn composed_picture() -> Result<IInspectable> {
    element(Role::Picture)?.cast()
}

/// What a bar or a ring stands in to be read as a bar of progress with its value.
pub(crate) fn composed_level() -> Result<IInspectable> {
    element(Role::Level)?.cast()
}

/// A list view of Pamba's own, which the reactor makes each list view as.
pub(crate) fn composed_list() -> Result<IInspectable> {
    let base = Arc::new(Base::default());
    let element = Element {
        base: Arc::clone(&base),
        role: Role::List,
    };
    composed(element, &base, |element| ListView::compose(element))?.cast()
}

impl Role {
    fn layout(&self) -> Result<Arc<Layout>> {
        match self {
            Self::Table(layout) => Ok(Arc::clone(layout)),
            Self::Head { layout, .. } | Self::Cell { layout, .. } => layout
                .upgrade()
                .ok_or_else(|| Error::from_hresult(UNEXPECTED)),
            Self::List | Self::Listed(_) | Self::Landmark | Self::Picture | Self::Level => {
                Err(Error::from_hresult(UNEXPECTED))
            }
        }
    }
}

/// The table's grid, or one of its heads or cells, composed over XAML's grid for its peer.
#[implement(IUIElementOverrides, Compose = true)]
struct Element {
    base: Arc<Base>,
    role: Role,
}

impl Element {
    fn base<I: Interface>(&self) -> Result<I> {
        self.base.get()
    }
}

impl Element_Impl {
    /// The peer the element is read by, composed over XAML's own for an element.
    fn peer(&self) -> Result<AutomationPeer> {
        let owner: FrameworkElement = self.to_interface::<IUIElementOverrides>().cast()?;
        if let Role::List = self.role {
            let tag = AutomationProperties::GetAutomationId(&owner)?;
            let Some((rows, columns)) = LISTED.with_borrow(|listed| listed.get(&tag).copied())
            else {
                // A list no table names keeps XAML's own peer.
                return self.base::<IUIElementOverrides>()?.OnCreateAutomationPeer();
            };
            let list: ListView = owner.cast()?;
            let listed = Listed {
                tag,
                rows,
                columns,
                list: Kept::new(list.downgrade()?),
            };
            let base = Arc::new(Base::default());
            let peer = Peer {
                base: Arc::clone(&base),
                role: Role::Listed(Arc::new(listed)),
                of: 0,
            };
            return composed(peer, &base, |peer| {
                ListViewAutomationPeer::CreateInstanceWithOwner_compose(&list, peer)
            })?
            .cast();
        }
        let base = Arc::new(Base::default());
        let peer = Peer {
            base: Arc::clone(&base),
            role: self.role.clone(),
            of: number(&owner)?,
        };
        composed(peer, &base, |peer| {
            FrameworkElementAutomationPeer::CreateInstanceWithOwner_compose(&owner, peer)
        })?
        .cast()
    }
}

/// The peer of the table, a head or a cell.
#[implement(
    IAutomationPeerOverrides,
    IGridProvider,
    ITableProvider,
    IGridItemProvider,
    ITableItemProvider,
    IRangeValueProvider,
    Compose = true
)]
struct Peer {
    base: Arc<Base>,
    role: Role,
    /// The number of the element the peer reads.
    of: usize,
}

impl Peer {
    fn base<I: Interface>(&self) -> Result<I> {
        self.base.get()
    }

    fn control_type(&self) -> AutomationControlType {
        match self.role {
            Role::Table(_) | Role::Listed(_) => AutomationControlType::Table,
            Role::Head { .. } => AutomationControlType::HeaderItem,
            Role::Cell { .. } => AutomationControlType::DataItem,
            Role::List => AutomationControlType::List,
            Role::Landmark => AutomationControlType::Group,
            Role::Picture => AutomationControlType::Image,
            Role::Level => AutomationControlType::ProgressBar,
        }
    }

    fn class_name(&self) -> windows_core::HSTRING {
        windows_core::HSTRING::from(match self.role {
            Role::Table(_) | Role::Listed(_) => "PambaTable",
            Role::Head { .. } => "PambaTableHead",
            Role::Cell { .. } => "PambaTableCell",
            Role::List => "ListView",
            Role::Landmark => "PambaLandmark",
            Role::Picture => "PambaPicture",
            Role::Level => "PambaLevel",
        })
    }

    /// What a screen reader reaches `element` through.
    fn provider(&self, element: &FrameworkElement) -> Result<IRawElementProviderSimple> {
        let peer = FrameworkElementAutomationPeer::CreatePeerForElement(element)?;
        self.base::<IAutomationPeerProtected>()?
            .ProviderFromPeer(&peer)
    }

    /// What a screen reader reaches an element of a listed table through.
    fn listed_provider(&self, element: &DependencyObject) -> Result<IRawElementProviderSimple> {
        let peer = FrameworkElementAutomationPeer::CreatePeerForElement(
            &element.cast::<FrameworkElement>()?,
        )?;
        self.base::<IAutomationPeerProtected>()?
            .ProviderFromPeer(&peer)
    }

    fn providers<'a>(
        &self,
        elements: impl IntoIterator<Item = &'a FrameworkElement>,
    ) -> Result<Array<IRawElementProviderSimple>> {
        let providers = elements
            .into_iter()
            .map(|element| self.provider(element).map(Some))
            .collect::<Result<Vec<_>>>()?;
        Ok(Array::from_slice(&providers))
    }
}

impl Peer_Impl {
    /// The pattern asked for: the table's and its items' own, else XAML's.
    fn pattern(&self, pattern: PatternInterface) -> Result<IInspectable> {
        let own = match (&self.role, pattern) {
            (Role::Table(_) | Role::Listed(_), PatternInterface::Grid) => {
                Some(self.to_interface::<IGridProvider>().cast()?)
            }
            (Role::Table(_) | Role::Listed(_), PatternInterface::Table) => {
                Some(self.to_interface::<ITableProvider>().cast()?)
            }
            (Role::Cell { .. }, PatternInterface::GridItem) => {
                Some(self.to_interface::<IGridItemProvider>().cast()?)
            }
            (Role::Level, PatternInterface::RangeValue) => {
                Some(self.to_interface::<IRangeValueProvider>().cast()?)
            }
            (Role::Cell { .. }, PatternInterface::TableItem) => {
                Some(self.to_interface::<ITableItemProvider>().cast()?)
            }
            _ => None,
        };
        match own {
            Some(own) => Ok(own),
            None => self
                .base::<IAutomationPeerOverrides>()?
                .GetPatternCore(pattern),
        }
    }
}

impl IGridProvider_Impl for Peer_Impl {
    fn RowCount(&self) -> Result<i32> {
        match &self.role {
            Role::Listed(listed) => Ok(listed.rows),
            role => Ok(role.layout()?.rows),
        }
    }

    fn ColumnCount(&self) -> Result<i32> {
        match &self.role {
            Role::Listed(listed) => Ok(listed.columns),
            role => Ok(role.layout()?.columns),
        }
    }

    fn GetItem(&self, row: i32, column: i32) -> Result<IRawElementProviderSimple> {
        if let Role::Listed(listed) = &self.role {
            return self.listed_provider(&listed.cell(row, column)?);
        }
        let layout = self.role.layout()?;
        let cell = usize::try_from(row)
            .ok()
            .zip(usize::try_from(column).ok())
            .and_then(|(row, column)| layout.cells.get()?.get(row)?.get(column))
            .ok_or_else(|| Error::from_hresult(UNEXPECTED))?;
        self.provider(cell)
    }
}

impl ITableProvider_Impl for Peer_Impl {
    fn RowOrColumnMajor(&self) -> Result<RowOrColumnMajor> {
        Ok(RowOrColumnMajor::RowMajor)
    }

    fn GetColumnHeaders(&self) -> Result<Array<IRawElementProviderSimple>> {
        if let Role::Listed(listed) = &self.role {
            let heads = listed
                .heads()?
                .iter()
                .map(|head| self.listed_provider(head).map(Some))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Array::from_slice(&heads));
        }
        let layout = self.role.layout()?;
        self.providers(layout.heads.get().into_iter().flatten())
    }

    fn GetRowHeaders(&self) -> Result<Array<IRawElementProviderSimple>> {
        Ok(Array::new())
    }
}

impl IGridItemProvider_Impl for Peer_Impl {
    fn Row(&self) -> Result<i32> {
        match self.role {
            Role::Cell { row, .. } => Ok(row),
            _ => Err(Error::from_hresult(UNEXPECTED)),
        }
    }

    fn Column(&self) -> Result<i32> {
        match self.role {
            Role::Cell { column, .. } | Role::Head { column, .. } => Ok(column),
            Role::Table(_)
            | Role::List
            | Role::Listed(_)
            | Role::Landmark
            | Role::Picture
            | Role::Level => Err(Error::from_hresult(UNEXPECTED)),
        }
    }

    fn RowSpan(&self) -> Result<i32> {
        Ok(1)
    }

    fn ColumnSpan(&self) -> Result<i32> {
        Ok(1)
    }

    fn ContainingGrid(&self) -> Result<IRawElementProviderSimple> {
        let table = self
            .role
            .layout()?
            .table
            .get()
            .ok_or_else(|| Error::from_hresult(UNEXPECTED))?
            .get()?
            .upgrade()
            .ok_or_else(|| Error::from_hresult(UNEXPECTED))?;
        self.provider(&table)
    }
}

impl IRangeValueProvider_Impl for Peer_Impl {
    fn Value(&self) -> Result<f64> {
        SHARES
            .try_with(|shares| shares.borrow().get(&self.of).copied())
            .ok()
            .flatten()
            .map(crate::view::Share::now)
            .ok_or_else(|| Error::from_hresult(UNEXPECTED))
    }

    fn Minimum(&self) -> Result<f64> {
        Ok(0.0)
    }

    fn Maximum(&self) -> Result<f64> {
        Ok(1.0)
    }

    fn IsReadOnly(&self) -> Result<bool> {
        Ok(true)
    }

    fn SmallChange(&self) -> Result<f64> {
        Ok(0.0)
    }

    fn LargeChange(&self) -> Result<f64> {
        Ok(0.0)
    }

    fn SetValue(&self, _value: f64) -> Result<()> {
        Err(Error::from_hresult(UNEXPECTED))
    }
}

impl ITableItemProvider_Impl for Peer_Impl {
    fn GetColumnHeaderItems(&self) -> Result<Array<IRawElementProviderSimple>> {
        let layout = self.role.layout()?;
        let head = match self.role {
            Role::Cell { column, .. } => usize::try_from(column)
                .ok()
                .and_then(|column| layout.heads.get()?.get(column)),
            _ => None,
        };
        self.providers(head)
    }

    fn GetRowHeaderItems(&self) -> Result<Array<IRawElementProviderSimple>> {
        Ok(Array::new())
    }
}

/// Builds the table `given` draws inside the border tagged `tag`, once the border stands in the
/// window's tree.
pub(crate) fn draw(tag: &Rc<str>, given: Given) {
    once_in_tree(tag, move |_, border| {
        if let Ok(border) = border.cast::<Border>()
            && let Ok(table) = built(&given).and_then(|table| table.cast::<DrawnElement>())
        {
            let _ = border.SetChild(&table);
        }
    });
}

/// The table `given` draws: its heads in the first row, then each row's cells.
fn built(given: &Given) -> Result<Grid> {
    let rows = i32::try_from(given.rows.len()).map_err(|_| Error::from_hresult(UNEXPECTED))?;
    let columns = i32::try_from(given.heads.len()).map_err(|_| Error::from_hresult(UNEXPECTED))?;
    let layout = Arc::new(Layout {
        rows,
        columns,
        ..Layout::default()
    });
    let table = element(Role::Table(Arc::clone(&layout)))?;
    for _ in 0..given.heads.len() {
        let column = ColumnDefinition::new()?;
        column.SetWidth(GridLength {
            value: 1.0,
            grid_unit_type: GridUnitType::Star,
        })?;
        table.ColumnDefinitions()?.Append(&column)?;
    }
    for _ in 0..=given.rows.len() {
        let row = RowDefinition::new()?;
        row.SetHeight(GridLength {
            value: 1.0,
            grid_unit_type: GridUnitType::Auto,
        })?;
        table.RowDefinitions()?.Append(&row)?;
    }
    let children = table.cast::<Panel>()?.Children()?;
    let mut heads = Vec::with_capacity(given.heads.len());
    for (column, words) in (0..columns).zip(given.heads.iter()) {
        let head = element(Role::Head {
            column,
            layout: Arc::downgrade(&layout),
        })?;
        cell(&head, 0, column, words)?;
        children.Append(&head.cast::<UIElement>()?)?;
        heads.push(head.cast::<FrameworkElement>()?);
    }
    let mut cells = Vec::with_capacity(given.rows.len());
    for (row, words) in (0..rows).zip(given.rows.iter()) {
        let mut made = Vec::with_capacity(words.len());
        for (column, words) in (0..columns).zip(words) {
            let element = element(Role::Cell {
                row,
                column,
                layout: Arc::downgrade(&layout),
            })?;
            cell(&element, row + 1, column, words)?;
            children.Append(&element.cast::<UIElement>()?)?;
            made.push(element.cast::<FrameworkElement>()?);
        }
        cells.push(made);
    }
    let _ = layout.heads.set(heads);
    let _ = layout.cells.set(cells);
    let _ = layout
        .table
        .set(Kept::new(table.cast::<FrameworkElement>()?.downgrade()?));
    Ok(table)
}

/// An element of the table in `role`, composed over XAML's grid.
fn element(role: Role) -> Result<Grid> {
    let base = Arc::new(Base::default());
    let element = Element {
        base: Arc::clone(&base),
        role,
    };
    composed(element, &base, |element| Grid::compose(element))
}

/// Places `holder` at `row` and `column`, its words shown and named.
fn cell(holder: &Grid, row: i32, column: i32, words: &str) -> Result<()> {
    let text = TextBlock::new()?;
    text.SetText(words)?;
    holder
        .cast::<Panel>()?
        .Children()?
        .Append(&text.cast::<UIElement>()?)?;
    Grid::SetRow(holder, row)?;
    Grid::SetColumn(holder, column)?;
    AutomationProperties::SetName(holder, words)?;
    Ok(())
}
