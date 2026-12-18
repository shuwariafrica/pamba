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
}

fn set_container_menu(
    container: &native::UIElement,
    menu: Option<&native::FlyoutBase>,
) -> windows_core::Result<()> {
    match menu {
        Some(menu) => container.SetContextFlyout(menu),
        None => container
            .cast::<native::IDependencyObject>()?
            .ClearValue(&native::UIElement::ContextFlyoutProperty()?),
    }
}

/// Shows `content` in the container's presenter. An element stands under one parent at a time, and
/// a list can prepare an item's new container while its old one still shows it, as a drag moves
/// the item: the element is taken from the presenter that shows it before this one shows it.
fn show_content(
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
