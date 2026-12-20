use super::*;

/// The keys a data item's map holds what belongs to the item under, for the containers that show it.
#[derive(Clone)]
pub(super) struct ItemKeys {
    pub content: HSTRING,
    pub menu: HSTRING,
}

/// The name the list template gives the presenter of an item's content.
const ITEM_CONTENT: &str = "ItemContent";

impl WinUiAdapter {
    pub(super) fn item_keys(&self) -> ItemKeys {
        ItemKeys {
            content: self.data_content_key.clone(),
            menu: self.data_menu_key.clone(),
        }
    }

    /// Holds a data item's menu in its map and shows it on the container that shows the item now.
    pub(super) fn show_data_item_menu(
        &self,
        target: ObjectId,
        menu: Option<&native::FlyoutBase>,
    ) -> Result<(), WinUiError> {
        let Some(Handle::Data(item)) = self.handles.get(&target) else {
            return Err(WinUiError::InvalidObject(target));
        };
        match menu {
            Some(menu) => item.Insert(&self.data_menu_key, &menu.cast::<IInspectable>()?)?,
            None => item.Insert(&self.data_menu_key, None)?,
        };
        if let Some(container) = self.shown_container(target)? {
            set_container_menu(&container.cast()?, menu)?;
        }
        Ok(())
    }

    /// Shows a data item's content, as its map now holds it, in the container that shows the item.
    pub(super) fn show_data_item_content(&self, target: ObjectId) -> Result<(), WinUiError> {
        let Some(Handle::Data(item)) = self.handles.get(&target) else {
            return Err(WinUiError::InvalidObject(target));
        };
        if let Some(container) = self.shown_container(target)? {
            show_content(
                &container.cast()?,
                item.Lookup(&self.data_content_key).ok().as_ref(),
            )?;
        }
        Ok(())
    }

    /// The container a list shows a data item in now, where the item is in a list and shown.
    fn shown_container(
        &self,
        target: ObjectId,
    ) -> Result<Option<items::DependencyObject>, WinUiError> {
        let Some(Handle::Data(item)) = self.handles.get(&target) else {
            return Err(WinUiError::InvalidObject(target));
        };
        let Some((parent, RelationId::Items)) = self.owners.get(&target).copied() else {
            return Ok(None);
        };
        let Some(Handle::Generated(GeneratedHandle::ListView(list))) = self.handles.get(&parent)
        else {
            return Ok(None);
        };
        match list
            .value
            .cast::<items::ItemsControl>()?
            .ContainerFromItem(item)
        {
            Ok(container) => Ok(Some(container)),
            // No container shows the item now: the list gives one what belongs to the item when it
            // shows it.
            Err(error) if error.code() == HRESULT(0) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// A container given an item takes what belongs to the item, its menu and its content; one
    /// given back for reuse keeps neither, so it never offers or shows an item it no longer shows.
    pub(super) fn give_container_its_item(
        keys: &ItemKeys,
        args: &items::ContainerContentChangingEventArgs,
    ) -> windows_core::Result<()> {
        let container = args.ItemContainer()?;
        let item = if args.InRecycleQueue()? {
            None
        } else {
            args.Item()?.cast::<IMap<HSTRING, IInspectable>>().ok()
        };
        let looked_up = |key: &HSTRING| item.as_ref().and_then(|item| item.Lookup(key).ok());
        let menu = looked_up(&keys.menu).and_then(|menu| menu.cast::<native::FlyoutBase>().ok());
        set_container_menu(&container.cast()?, menu.as_ref())?;
        show_content(&container.cast()?, looked_up(&keys.content).as_ref())
    }

    /// Opens the menu of the item an ask rose from: a pointer's ask where the pointer stands, a
    /// key's at the item's start, where its content begins, at its middle height, as File Explorer
    /// opens one. The menu is the container's attached flyout, which the item does not open of
    /// itself; held as its context flyout, the item would open it centred above itself before the
    /// list heard the ask.
    pub(super) fn open_item_menu(
        list: &items::UIElement,
        args: &items::ContextRequestedEventArgs,
    ) -> windows_core::Result<()> {
        let source = args.cast::<native::IRoutedEventArgs>()?.OriginalSource()?;
        let Some(container) = item_container(list, &source)? else {
            return Ok(());
        };
        let menu = match items::FlyoutBase::GetAttachedFlyout(
            &container.cast::<items::FrameworkElement>()?,
        ) {
            Ok(menu) => menu,
            // The item has no menu: the ask is left to whatever holds one around the list.
            Err(error) if error.code() == HRESULT(0) => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut at = items::Point::default();
        if !args.TryGetPosition(&container.cast::<items::UIElement>()?, &mut at)? {
            let start = container.cast::<items::Control>()?.Padding()?.Left;
            let height = container
                .cast::<native::IFrameworkElement>()?
                .ActualHeight()?;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a place inside an item, in view pixels, which an f32 holds exactly enough"
            )]
            let start = items::Point {
                X: start as f32,
                Y: (height / 2.0) as f32,
            };
            at = start;
        }
        let options = items::FlyoutShowOptions::new()?;
        options.SetPosition(Some(at))?;
        options.SetShowMode(items::FlyoutShowMode::Standard)?;
        menu.ShowAtWithOptions(&container, &options)?;
        args.SetHandled(true)
    }
}

/// The container of `list`'s own item that `source` stands in, read up the visual tree from it; none
/// where it stands in no item of `list`, as the list itself does. An item of a list held inside one
/// of `list`'s items is passed over, so the ask reaches the outer item's menu where the inner item
/// has none.
fn item_container(
    list: &items::UIElement,
    source: &IInspectable,
) -> windows_core::Result<Option<items::DependencyObject>> {
    let Ok(mut at) = source.cast::<items::DependencyObject>() else {
        return Ok(None);
    };
    let list = list.cast::<windows_core::IUnknown>()?;
    loop {
        if at.cast::<items::SelectorItem>().is_ok() {
            match items::ItemsControl::ItemsControlFromItemContainer(&at) {
                Ok(owner) if owner.cast::<windows_core::IUnknown>()? == list => {
                    return Ok(Some(at));
                }
                Ok(_) => {}
                // A container no list holds now, as one given back for reuse.
                Err(error) if error.code() == HRESULT(0) => {}
                Err(error) => return Err(error),
            }
        }
        at = match items::VisualTreeHelper::GetParent(&at) {
            Ok(parent) => parent,
            Err(error) if error.code() == HRESULT(0) => return Ok(None),
            Err(error) => return Err(error),
        };
    }
}

fn set_container_menu(
    container: &native::UIElement,
    menu: Option<&native::FlyoutBase>,
) -> windows_core::Result<()> {
    let container = container.cast::<items::FrameworkElement>()?;
    match menu {
        Some(menu) => {
            items::FlyoutBase::SetAttachedFlyout(&container, &menu.cast::<items::FlyoutBase>()?)
        }
        None => items::FlyoutBase::SetAttachedFlyout(&container, None::<&items::FlyoutBase>),
    }
}

/// Shows `content` in the container's presenter. An element stands under one parent at a time, and
/// a list can prepare an item's new container while its old one still shows it, as a drag moves
/// the item: the element is taken from the presenter that shows it before this one shows it.
pub(super) fn show_content(
    container: &items::ContentControl,
    content: Option<&IInspectable>,
) -> windows_core::Result<()> {
    let root = match container.ContentTemplateRoot() {
        Ok(root) => root,
        // The container has not made its template yet; it is given its item again once it has.
        Err(error) if error.code() == HRESULT(0) => return Ok(()),
        Err(error) => return Err(error),
    };
    let presenter = root
        .cast::<items::FrameworkElement>()?
        .FindName(&HSTRING::from(ITEM_CONTENT))?
        .cast::<items::ContentPresenter>()?;
    if let Some(content) = content
        && let Ok(element) = content.cast::<items::DependencyObject>()
    {
        match items::VisualTreeHelper::GetParent(&element) {
            Ok(parent) => {
                if let Ok(previous) = parent.cast::<items::ContentPresenter>()
                    && previous != presenter
                {
                    previous.SetContent(None::<&IInspectable>)?;
                }
            }
            Err(error) if error.code() == HRESULT(0) => {}
            Err(error) => return Err(error),
        }
    }
    presenter.SetContent(content)
}

/// The place a menu opens at is given to Windows boxed. The items bindings write their own
/// `IReference`, the same interface as `windows-reference`'s for the same `Point`, so a point is
/// boxed by that crate and taken as this one.
impl From<items::Point> for items::IReference<items::Point> {
    fn from(point: items::Point) -> Self {
        match windows_reference::IReference::from(point).cast() {
            Ok(reference) => reference,
            Err(error) => unreachable!("a boxed point is not the reference to a point: {error}"),
        }
    }
}
