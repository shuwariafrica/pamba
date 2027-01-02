use super::*;

pub(super) struct NativeMenu {
    pub(super) menu: Menu,
    pub(super) revision: u64,
    pub(super) flyout: Option<native::MenuFlyout>,
    pub(super) _revokers: Vec<windows_core::EventRevoker>,
}

/// A flyout attached to a button: its content and placement as last set, and what it tells the
/// program as Windows opens and closes it, replaced at each drawing and read as each is raised.
pub(super) struct NativeFlyout {
    pub(super) flyout: native::Flyout,
    content: ObjectId,
    placement: FlyoutPlacement,
    /// Whether the flyout stands open while it is attached, shown here and not by its button.
    standing: bool,
    told: Rc<FlyoutTold>,
    _revokers: Vec<windows_core::EventRevoker>,
}

#[derive(Default)]
struct FlyoutTold {
    opened: RefCell<Option<Callback<()>>>,
    closed: RefCell<Option<Callback<()>>>,
    /// Whether the flyout stands open, as its own `Opened` and `Closed` last said.
    open: Cell<bool>,
    /// Whether a showing of a flyout that stands is asked for and not yet made.
    showing: Cell<bool>,
}

impl FlyoutTold {
    fn set(&self, opened: &Option<Callback<()>>, closed: &Option<Callback<()>>) {
        self.opened.replace(opened.clone());
        self.closed.replace(closed.clone());
    }
}

/// Shows `flyout`, which stands while it is declared, at `anchor`, once what is queued for the
/// window has been taken and `anchor` stands in it: unless by then it is open, or no longer
/// attached.
fn shown_later(
    flyout: &native::Flyout,
    told: &Rc<FlyoutTold>,
    anchor: native::FrameworkElement,
) -> Result<(), WinUiError> {
    if told.showing.replace(true) {
        return Ok(());
    }
    let (flyout, told) = (flyout.clone(), Rc::clone(told));
    let queue = native::DispatcherQueue::GetForCurrentThread()?;
    let handler = native::DispatcherQueueHandler::new(local::task(move || {
        // Taken off already: detached, or shown by a later drawing.
        if !told.showing.replace(false) || told.open.get() {
            return;
        }
        // A target not in the window is refused by Windows, and a later drawing asks again.
        if let Ok(base) = flyout.cast::<native::IFlyoutBase>() {
            _ = base.ShowAt(&anchor);
        }
    }));
    // A dispatcher that is shutting down rejects the continuation; nothing is shown again.
    queue.TryEnqueueWithPriority(native::DispatcherQueuePriority::Low, &handler)?;
    Ok(())
}

/// Tells `told`'s callbacks as `flyout` opens and closes. `Closed` is raised however the flyout
/// closes: light dismiss, Escape, its owner pressed again, `Hide`, or its window deactivated.
fn heard(
    flyout: &native::Flyout,
    told: &Rc<FlyoutTold>,
) -> Result<Vec<windows_core::EventRevoker>, WinUiError> {
    let base = flyout.cast::<native::IFlyoutBase>()?;
    let opened = Rc::clone(told);
    let closed = Rc::clone(told);
    Ok(vec![
        base.Opened(local::handler(move |_, _| {
            opened.open.set(true);
            let callback = opened.opened.borrow().clone();
            if let Some(callback) = callback {
                callback.call(());
            }
        }))?,
        base.Closed(local::handler(move |_, _| {
            closed.open.set(false);
            let callback = closed.closed.borrow().clone();
            if let Some(callback) = callback {
                callback.call(());
            }
        }))?,
    ])
}

pub(super) struct NativeCommandBarFlyout {
    pub(super) flyout: CommandBarFlyout,
    pub(super) revision: u64,
    native: native::CommandBarFlyout,
    _revokers: Vec<windows_core::EventRevoker>,
    images: Vec<ImageUse>,
}

impl WinUiAdapter {
    pub(super) fn set_tooltip(
        &mut self,
        target: ObjectId,
        tooltip: Option<ObjectId>,
        placement: TooltipPlacement,
    ) -> Result<(), WinUiError> {
        if self.tooltip_owners.contains_key(&target) {
            return Err(WinUiError::StillOwned(target));
        }
        let target_element = self
            .ui_element(target)?
            .cast::<native::DependencyObject>()?;
        let tooltip_element = tooltip
            .map(|tooltip| {
                if tooltip == target || self.kind(tooltip)? != ObjectType::ToolTip {
                    return Err(WinUiError::InvalidObject(tooltip));
                }
                if self.owners.contains_key(&tooltip)
                    || self
                        .tooltip_owners
                        .get(&tooltip)
                        .is_some_and(|owner| *owner != target)
                {
                    return Err(WinUiError::StillOwned(tooltip));
                }
                self.ui_element(tooltip)
            })
            .transpose()?;
        if let Some(tooltip) = &tooltip_element {
            native::ToolTipService::SetToolTip(&target_element, tooltip)?;
        } else {
            native::ToolTipService::SetToolTip(&target_element, None::<&IInspectable>)?;
        }
        native::ToolTipService::SetPlacement(
            &target_element,
            match placement {
                TooltipPlacement::Top => native::PlacementMode::Top,
                TooltipPlacement::Bottom => native::PlacementMode::Bottom,
                TooltipPlacement::Left => native::PlacementMode::Left,
                TooltipPlacement::Right => native::PlacementMode::Right,
                TooltipPlacement::Mouse => native::PlacementMode::Mouse,
            },
        )?;
        if let Some((previous, _)) = self.tooltips.remove(&target) {
            self.tooltip_owners.remove(&previous);
        }
        if let Some(tooltip) = tooltip {
            self.tooltips.insert(target, (tooltip, placement));
            self.tooltip_owners.insert(tooltip, target);
        }
        Ok(())
    }

    pub(super) fn set_flyout(
        &mut self,
        target: ObjectId,
        content: Option<ObjectId>,
        placement: FlyoutPlacement,
        standing: bool,
        on_opened: &Option<Callback<()>>,
        on_closed: &Option<Callback<()>>,
    ) -> Result<(), WinUiError> {
        // A drawing that changes only what the flyout tells leaves the flyout as it stands.
        if let Some(attached) = self.flyouts.get(&target)
            && Some(attached.content) == content
            && attached.placement == placement
            && attached.standing == standing
        {
            attached.told.set(on_opened, on_closed);
            // One that stands and that she put down is shown again, once what her putting it
            // down told the program has been taken: the program may answer by no longer
            // declaring it.
            if standing && !attached.told.open.get() {
                let anchor = self
                    .ui_element(target)?
                    .cast::<native::FrameworkElement>()?;
                shown_later(&attached.flyout, &attached.told, anchor)?;
            }
            return Ok(());
        }
        if self.flyout_owners.contains_key(&target) {
            return Err(WinUiError::StillOwned(target));
        }
        let content_element = content
            .map(|content| {
                if content == target
                    || self.owners.contains_key(&content)
                    || self.tooltip_owners.contains_key(&content)
                    || self
                        .flyout_owners
                        .get(&content)
                        .is_some_and(|owner| *owner != target)
                    || self.content_dialog_owners.contains_key(&content)
                {
                    return Err(WinUiError::StillOwned(content));
                }
                self.ui_element(content)
            })
            .transpose()?;
        let handle = self
            .handles
            .get(&target)
            .ok_or(WinUiError::InvalidObject(target))?;
        if let Some(content) = content {
            let made = if let Some(attached) = self.flyouts.remove(&target) {
                if attached.content != content {
                    attached.flyout.SetContent(None::<&native::UIElement>)?;
                }
                self.flyout_owners.remove(&attached.content);
                attached
            } else {
                let flyout = native::Flyout::new()?;
                match handle {
                    // One that stands is shown here, at any element, and is no button's own.
                    _ if standing => {}
                    Handle::Generated(GeneratedHandle::Button(control)) => {
                        control.value.SetFlyout(&flyout)?;
                    }
                    Handle::Generated(GeneratedHandle::DropDownButton(control)) => {
                        control
                            .value
                            .cast::<native::IButton>()?
                            .SetFlyout(&flyout)?;
                    }
                    Handle::Generated(GeneratedHandle::SplitButton(control)) => {
                        control.value.SetFlyout(&flyout)?;
                    }
                    _ => return Err(WinUiError::InvalidObject(target)),
                }
                let told = Rc::new(FlyoutTold::default());
                let revokers = heard(&flyout, &told)?;
                NativeFlyout {
                    flyout,
                    content,
                    placement,
                    standing,
                    told,
                    _revokers: revokers,
                }
            };
            made.told.set(on_opened, on_closed);
            let flyout = made.flyout.clone();
            flyout.SetContent(content_element.as_ref().unwrap())?;
            flyout
                .cast::<native::IFlyoutBase>()?
                .SetPlacement(match placement {
                    FlyoutPlacement::Top => native::FlyoutPlacementMode::Top,
                    FlyoutPlacement::Bottom => native::FlyoutPlacementMode::Bottom,
                    FlyoutPlacement::Left => native::FlyoutPlacementMode::Left,
                    FlyoutPlacement::Right => native::FlyoutPlacementMode::Right,
                    FlyoutPlacement::Full => native::FlyoutPlacementMode::Full,
                    FlyoutPlacement::TopEdgeAlignedLeft => {
                        native::FlyoutPlacementMode::TopEdgeAlignedLeft
                    }
                    FlyoutPlacement::TopEdgeAlignedRight => {
                        native::FlyoutPlacementMode::TopEdgeAlignedRight
                    }
                    FlyoutPlacement::BottomEdgeAlignedLeft => {
                        native::FlyoutPlacementMode::BottomEdgeAlignedLeft
                    }
                    FlyoutPlacement::BottomEdgeAlignedRight => {
                        native::FlyoutPlacementMode::BottomEdgeAlignedRight
                    }
                    FlyoutPlacement::LeftEdgeAlignedTop => {
                        native::FlyoutPlacementMode::LeftEdgeAlignedTop
                    }
                    FlyoutPlacement::LeftEdgeAlignedBottom => {
                        native::FlyoutPlacementMode::LeftEdgeAlignedBottom
                    }
                    FlyoutPlacement::RightEdgeAlignedTop => {
                        native::FlyoutPlacementMode::RightEdgeAlignedTop
                    }
                    FlyoutPlacement::RightEdgeAlignedBottom => {
                        native::FlyoutPlacementMode::RightEdgeAlignedBottom
                    }
                    FlyoutPlacement::Auto => native::FlyoutPlacementMode::Auto,
                })?;
            if standing && !made.told.open.get() {
                let anchor = self
                    .ui_element(target)?
                    .cast::<native::FrameworkElement>()?;
                // What is in the window already takes it at once, so that the keyboard may be
                // asked into it by the step that opened it; what this drawing first makes takes
                // it once it stands.
                if anchor.IsLoaded()? {
                    made.told.showing.set(false);
                    made.flyout.cast::<native::IFlyoutBase>()?.ShowAt(&anchor)?;
                } else {
                    shown_later(&made.flyout, &made.told, anchor)?;
                }
            }
            self.flyouts.insert(
                target,
                NativeFlyout {
                    content,
                    placement,
                    ..made
                },
            );
            self.flyout_owners.insert(content, target);
        } else {
            let mut stood = false;
            if let Some(attached) = self.flyouts.remove(&target) {
                stood = attached.standing;
                attached.told.showing.set(false);
                // Its handlers go with it, so a flyout that stands open is hidden first and its
                // program told it closed here, once: taken out first, the event cannot tell it too.
                // One that stood while it was declared is shut by the program's own drawing,
                // which is told nothing.
                if attached.told.open.replace(false) {
                    let closed = attached.told.closed.take();
                    attached.flyout.cast::<native::IFlyoutBase>()?.Hide()?;
                    if let Some(closed) = closed
                        && !stood
                    {
                        closed.call(());
                    }
                }
                attached.flyout.SetContent(None::<&native::UIElement>)?;
                self.flyout_owners.remove(&attached.content);
            }
            if stood || standing {
                return Ok(());
            }
            match handle {
                Handle::Generated(GeneratedHandle::Button(control)) => {
                    control.value.SetFlyout(None::<&native::FlyoutBase>)?;
                }
                Handle::Generated(GeneratedHandle::DropDownButton(control)) => {
                    control
                        .value
                        .cast::<native::IButton>()?
                        .SetFlyout(None::<&native::FlyoutBase>)?;
                }
                Handle::Generated(GeneratedHandle::SplitButton(control)) => {
                    control.value.SetFlyout(None::<&native::FlyoutBase>)?;
                }
                _ => return Err(WinUiError::InvalidObject(target)),
            }
        }
        Ok(())
    }

    pub(super) fn set_menu(
        &mut self,
        target: ObjectId,
        menu: Option<&Menu>,
        revision: u64,
    ) -> Result<(), WinUiError> {
        let kind = self.kind(target)?;
        if let Some(menu) = menu
            && let Some(current) = self.menus.get_mut(&target)
            && current.revision == revision
        {
            current.menu.clone_from(menu);
            return Ok(());
        }
        if let Some(previous) = self.menus.remove(&target) {
            if let Some(flyout) = &previous.flyout {
                flyout.cast::<native::IFlyoutBase>()?.Hide()?;
            }
            match kind {
                ObjectType::Button | ObjectType::DropDownButton if !previous.menu.beside_press => {
                    let element = self.ui_element(target)?;
                    element
                        .cast::<native::IButton>()?
                        .SetFlyout(None::<&native::FlyoutBase>)?;
                    element
                        .cast::<native::IDependencyObject>()?
                        .ClearValue(&native::UIElement::ContextFlyoutProperty()?)?;
                }
                ObjectType::DataItem => self.show_data_item_menu(target, None)?,
                ObjectType::MenuBarItem => {
                    let Some(Handle::Generated(GeneratedHandle::MenuBarItem(item))) =
                        self.handles.get(&target)
                    else {
                        return Err(WinUiError::InvalidObject(target));
                    };
                    let peer = native::FrameworkElementAutomationPeer::CreatePeerForElement(item)?;
                    let provider = peer
                        .GetPattern(native::PatternInterface::ExpandCollapse)?
                        .cast::<native::IExpandCollapseProvider>()?;
                    if provider.ExpandCollapseState()? == native::ExpandCollapseState::Expanded {
                        provider.Collapse()?;
                    }
                    // WinUI's MenuBarItem mirrors item removals, but ignores vector resets.
                    let items = item.Items()?;
                    while items.Size()? != 0 {
                        items.RemoveAtEnd()?;
                    }
                }
                // Clearing restores style-provided flyouts, such as TextBox editing commands.
                _ => self
                    .ui_element(target)?
                    .cast::<native::IDependencyObject>()?
                    .ClearValue(&native::UIElement::ContextFlyoutProperty()?)?,
            }
            drop(previous);
        }
        let Some(menu) = menu else {
            return Ok(());
        };
        let mut revokers = Vec::new();
        let flyout = if kind == ObjectType::MenuBarItem {
            let Some(Handle::Generated(GeneratedHandle::MenuBarItem(item))) =
                self.handles.get(&target)
            else {
                return Err(WinUiError::InvalidObject(target));
            };
            build_menu_items(
                &menu.items,
                &item.Items()?,
                &mut revokers,
                &self.event_queue,
                target,
                revision,
            )?;
            None
        } else {
            let flyout = native::MenuFlyout::new()?;
            build_menu_items(
                &menu.items,
                &flyout.Items()?,
                &mut revokers,
                &self.event_queue,
                target,
                revision,
            )?;
            if kind == ObjectType::DataItem {
                self.show_data_item_menu(target, Some(&flyout.cast()?))?;
            } else {
                let element = self.ui_element(target)?;
                if matches!(kind, ObjectType::Button | ObjectType::DropDownButton)
                    && !menu.beside_press
                {
                    element.cast::<native::IButton>()?.SetFlyout(&flyout)?;
                }
                // Pamba's addition: a button that opens its menu by a press opens it by the other
                // button too. Without it that press fell to whatever stood behind the button.
                element.SetContextFlyout(&flyout)?;
            }
            Some(flyout)
        };
        self.menus.insert(
            target,
            NativeMenu {
                menu: menu.clone(),
                revision,
                flyout,
                _revokers: revokers,
            },
        );
        Ok(())
    }

    pub(super) fn set_command_bar_flyout(
        &mut self,
        target: ObjectId,
        flyout: Option<&CommandBarFlyout>,
        revision: u64,
    ) -> Result<(), WinUiError> {
        if self.kind(target)? != ObjectType::Button {
            return Err(WinUiError::InvalidObject(target));
        }
        if let Some(flyout) = flyout
            && let Some(current) = self.command_bar_flyouts.get_mut(&target)
            && current.revision == revision
        {
            current.flyout.clone_from(flyout);
            return Ok(());
        }
        if let Some(previous) = self.command_bar_flyouts.remove(&target) {
            previous.native.cast::<native::IFlyoutBase>()?.Hide()?;
            self.ui_element(target)?
                .cast::<native::IButton>()?
                .SetFlyout(None::<&native::FlyoutBase>)?;
            self.released_images
                .extend(previous.images.into_iter().map(ImageUse::release));
        }
        let Some(flyout) = flyout else {
            return Ok(());
        };
        let native = native::CommandBarFlyout::new()?;
        let primary = native.PrimaryCommands()?;
        let secondary = native.SecondaryCommands()?;
        let mut revokers = Vec::new();
        let mut images = Vec::new();
        for command in flyout.primary.iter() {
            primary.Append(&self.build_command_bar_element(
                command,
                &mut revokers,
                &mut images,
                target,
                revision,
            )?)?;
        }
        for command in flyout.secondary.iter() {
            secondary.Append(&self.build_command_bar_element(
                command,
                &mut revokers,
                &mut images,
                target,
                revision,
            )?)?;
        }
        self.ui_element(target)?
            .cast::<native::IButton>()?
            .SetFlyout(&native)?;
        self.command_bar_flyouts.insert(
            target,
            NativeCommandBarFlyout {
                flyout: flyout.clone(),
                revision,
                native,
                _revokers: revokers,
                images,
            },
        );
        Ok(())
    }

    fn build_command_bar_element(
        &mut self,
        command: &CommandBarCommand,
        revokers: &mut Vec<windows_core::EventRevoker>,
        images: &mut Vec<ImageUse>,
        target: ObjectId,
        revision: u64,
    ) -> Result<native::ICommandBarElement, WinUiError> {
        match command {
            CommandBarCommand::Button {
                key,
                label,
                icon,
                enabled,
            } => {
                let button = native::AppBarButton::new()?;
                button.SetLabel(label)?;
                button.cast::<native::IControl>()?.SetIsEnabled(*enabled)?;
                if let Some(icon) = icon {
                    let image = self.shared_icon_image(icon)?;
                    button.SetIcon(&icon_element(icon, image.as_deref())?)?;
                    images.extend(image);
                }
                let clicked_key = key.clone();
                let clicked_queue = Rc::clone(&self.event_queue);
                revokers.push(button.cast::<native::IButtonBase>()?.Click(local::handler(
                    move |_, _| {
                        clicked_queue.queue(
                            None,
                            Some(QueuedEvent {
                                object: target,
                                event: EventId::CommandInvoked,
                                handler: QueuedHandler::Presentation {
                                    revision,
                                    key: clicked_key.clone(),
                                },
                            }),
                        );
                    },
                ))?);
                Ok(button.cast()?)
            }
            CommandBarCommand::Separator { .. } => Ok(native::AppBarSeparator::new()?.cast()?),
        }
    }
}

/// Pamba's addition: the warning sign of Windows' own font of signs, on an act that cannot be undone.
const WARNING: &str = "\u{E7BA}";

/// Pamba's addition: draws the menu's act `item` as one that cannot be undone, with a warning sign,
/// and has `cannot` said after its words.
pub(in crate::native) fn warned(
    item: &native::MenuFlyoutItem,
    cannot: &str,
) -> windows_core::Result<()> {
    let sign = native::FontIcon::new()?;
    sign.SetGlyph(WARNING)?;
    item.cast::<items::MenuFlyoutItem>()?
        .SetIcon(&sign.cast::<items::IconElement>()?)?;
    let act = item.cast::<items::DependencyObject>()?;
    items::AutomationProperties::SetHelpText(&act, &HSTRING::from(cannot))
}

fn build_menu_items(
    items: &[MenuItem],
    output: &IVector<native::MenuFlyoutItemBase>,
    revokers: &mut Vec<windows_core::EventRevoker>,
    event_queue: &Rc<NativeEventQueue>,
    target: ObjectId,
    revision: u64,
) -> Result<(), WinUiError> {
    for entry in items {
        let item: native::MenuFlyoutItemBase = match entry {
            MenuItem::Item {
                key,
                label,
                enabled,
                irreversible,
            } => {
                let item = native::MenuFlyoutItem::new()?;
                item.SetText(label)?;
                if let Some(cannot) = irreversible {
                    warned(&item, cannot)?;
                }
                item.cast::<native::IControl>()?.SetIsEnabled(*enabled)?;
                let clicked_key = key.clone();
                let clicked_queue = Rc::clone(event_queue);
                revokers.push(item.Click(local::handler(move |_, _| {
                    clicked_queue.queue(
                        None,
                        Some(QueuedEvent {
                            object: target,
                            event: EventId::MenuItemInvoked,
                            handler: QueuedHandler::Presentation {
                                revision,
                                key: clicked_key.clone(),
                            },
                        }),
                    );
                }))?);
                item.cast()?
            }
            MenuItem::Separator { .. } => native::MenuFlyoutSeparator::new()?.cast()?,
            MenuItem::Submenu { label, items, .. } => {
                let item = native::MenuFlyoutSubItem::new()?;
                item.SetText(label)?;
                build_menu_items(
                    items,
                    &item.Items()?,
                    revokers,
                    event_queue,
                    target,
                    revision,
                )?;
                item.cast()?
            }
        };
        output.Append(&item)?;
    }
    Ok(())
}
