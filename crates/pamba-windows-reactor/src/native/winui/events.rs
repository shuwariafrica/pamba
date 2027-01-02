use super::*;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use windows_core::AgileReference;

/// A dropped item as read where its drop is told.
pub(super) struct ReadItem {
    name: String,
    path: String,
    /// Where it has no path of its own, a reference another thread may copy it through.
    pathless: Option<AgileReference<native::IStorageItem>>,
}

impl WinUiAdapter {
    pub(super) fn dispatch_pointer(
        event: &Rc<RefCell<NativePointerEventInfoEvent>>,
        event_queue: &Rc<NativeEventQueue>,
        object: ObjectId,
        event_id: EventId,
        value: PointerEventInfo,
    ) -> bool {
        let subscription = event.borrow().subscription.clone();
        match subscription {
            Some(NativeSubscription {
                callback: PointerCallback::Routed(callback),
                ..
            }) => callback.call(value),
            Some(NativeSubscription {
                callback: PointerCallback::Queued(callback),
                live,
            }) => {
                event_queue.queue(
                    None,
                    Some(QueuedEvent {
                        object,
                        event: event_id,
                        handler: NativeSubscription { callback, live }.handler(value),
                    }),
                );
                false
            }
            None => false,
        }
    }

    pub(super) fn dispatch<T: EventArg>(
        event: &Rc<RefCell<NativeValueEvent<T>>>,
        event_queue: &Rc<NativeEventQueue>,
        object: ObjectId,
        event_id: EventId,
        observation: Option<Observation>,
        value: T::Native,
    ) {
        let queued = event.borrow().handler(value).map(|handler| QueuedEvent {
            object,
            event: event_id,
            handler,
        });
        event_queue.queue(observation, queued);
    }

    pub(super) fn drag_kind(
        args: Ref<native::DragEventArgs>,
        policy: &Rc<RefCell<Option<Rc<DragDropPolicy>>>>,
    ) -> Result<DragKind, WinUiError> {
        let args = args.unwrap();
        let data = args.DataView()?;
        let kind = if data.Contains("Shell IDList Array")? {
            DragKind::StorageItems
        } else if data.Contains("Text")? {
            DragKind::Text
        } else {
            DragKind::Unsupported
        };
        let policy = policy.borrow();
        let action = policy.as_ref().and_then(|policy| policy.action(kind));
        args.SetAcceptedOperation(action.map_or(native::DataPackageOperation::None, |action| {
            Self::native_drag_operation(action.operation)
        }))?;
        let ui = args.DragUIOverride()?;
        if let Some(caption) = action.and_then(|action| action.caption.as_deref()) {
            ui.SetCaption(caption)?;
            ui.SetIsCaptionVisible(true)?;
        } else {
            ui.SetIsCaptionVisible(false)?;
        }
        Ok(action.map_or(DragKind::Unsupported, |_| kind))
    }

    pub(super) fn dispatch_dropped_data(
        event: &Rc<RefCell<NativeDroppedDataEvent>>,
        event_queue: &Rc<NativeEventQueue>,
        object: ObjectId,
        event_id: EventId,
        observation: Option<Observation>,
        args: Ref<native::DragEventArgs>,
        policy: &Rc<RefCell<Option<Rc<DragDropPolicy>>>>,
    ) -> Result<(), WinUiError> {
        let args = args.unwrap();
        let deferral = args.GetDeferral()?;
        let data = args.DataView()?;
        let kind = if data.Contains("Shell IDList Array")? {
            DragKind::StorageItems
        } else if data.Contains("Text")? {
            DragKind::Text
        } else {
            DragKind::Unsupported
        };
        let action = policy
            .borrow()
            .as_ref()
            .and_then(|policy| policy.action(kind))
            .cloned();
        let Some(action) = action else {
            args.SetAcceptedOperation(native::DataPackageOperation::None)?;
            deferral.Complete()?;
            Self::dispatch(
                event,
                event_queue,
                object,
                event_id,
                observation,
                DroppedData::Unsupported,
            );
            return Ok(());
        };
        args.SetAcceptedOperation(Self::native_drag_operation(action.operation))?;
        let subscription = event.borrow().subscription.clone();
        let result = Arc::new(Mutex::new(None::<windows_core::Result<DroppedData>>));
        let result_for_handler = Arc::clone(&result);
        let event_queue = Rc::clone(event_queue);
        let deferral_for_handler = deferral.clone();
        let callback = UiCallback::once(move || {
            // The drag source owns the data and can fail or disconnect before it is read.
            let value = result_for_handler
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .unwrap_or(DroppedData::Unsupported);
            if let Some(subscription) = subscription {
                event_queue.queue(
                    observation,
                    Some(QueuedEvent {
                        object,
                        event: event_id,
                        handler: subscription.handler(value),
                    }),
                );
            }
            _ = deferral_for_handler.Complete();
        })?;
        match kind {
            DragKind::StorageItems => {
                let operation = data.GetStorageItemsAsync()?;
                let completion = callback.clone();
                let completion_deferral = deferral.clone();
                let pathless_into = action.pathless_into;
                if let Err(error) = operation.when(move |items| {
                    let told = move |value| {
                        *result.lock().unwrap() = Some(value);
                        if !matches!(completion.try_wake(), Ok(true)) {
                            _ = completion_deferral.Complete();
                        }
                    };
                    match (pathless_into, items.and_then(|items| Self::read(&items))) {
                        // A copy is waited for, which the window's thread may not do: `when` calls
                        // back on it where the items were ready at once.
                        (Some(folder), Ok(read))
                            if read.iter().any(|item| item.pathless.is_some()) =>
                        {
                            windows_threading::submit(move || {
                                told(Ok(Self::kept(read, Some(&folder))));
                            });
                        }
                        (_, read) => told(read.map(|read| Self::kept(read, None))),
                    }
                }) {
                    callback.cancel();
                    deferral.Complete()?;
                    return Err(error.into());
                }
            }
            DragKind::Text => {
                let operation = data.GetTextAsync()?;
                let completion = callback.clone();
                let completion_deferral = deferral.clone();
                if let Err(error) = operation.when(move |value| {
                    *result.lock().unwrap() =
                        Some(value.map(|value| DroppedData::Text(value.to_string_lossy())));
                    if !matches!(completion.try_wake(), Ok(true)) {
                        _ = completion_deferral.Complete();
                    }
                }) {
                    callback.cancel();
                    deferral.Complete()?;
                    return Err(error.into());
                }
            }
            DragKind::Unsupported => unreachable!(),
        }
        Ok(())
    }

    /// Each dropped item's name and path, and, where it has no path of its own, a reference
    /// another thread may copy it through.
    fn read(items: &IVectorView<native::IStorageItem>) -> windows_core::Result<Vec<ReadItem>> {
        let mut read = Vec::with_capacity(items.Size()? as usize);
        for index in 0..items.Size()? {
            let item = items.GetAt(index)?;
            let path = item.Path()?;
            let pathless = if path.is_empty() {
                Some(AgileReference::new(&item)?)
            } else {
                None
            };
            read.push(ReadItem {
                name: item.Name()?,
                path,
                pathless,
            });
        }
        Ok(read)
    }

    /// The items `read` holds, each with its path; one with no path of its own read into a file of
    /// `folder` where one is named, which waits on each read and so runs off the window's thread.
    fn kept(read: Vec<ReadItem>, folder: Option<&Path>) -> DroppedData {
        let dropped = read
            .into_iter()
            .map(
                |ReadItem {
                     name,
                     path,
                     pathless,
                 }| {
                    let (path, kept) = match (pathless, folder) {
                        (None, _) => (path, DroppedKept::Own),
                        (Some(_), None) => (path, DroppedKept::Pathless),
                        (Some(item), Some(folder)) => match Self::copied(&item, folder) {
                            Ok(copied) => (copied, DroppedKept::Copied),
                            Err(error) => (String::new(), DroppedKept::Uncopied(error.code().0)),
                        },
                    };
                    DroppedStorageItem { name, path, kept }
                },
            )
            .collect();
        DroppedData::StorageItems(dropped)
    }

    /// Reads `item` into a new file of `folder`, named `dropped <n>.part` for the first free `n`,
    /// a part of its bytes at a time; gives the file's path. Nothing of the source's name is taken
    /// into the path: whoever is told names the file.
    fn copied(
        item: &AgileReference<native::IStorageItem>,
        folder: &Path,
    ) -> windows_core::Result<String> {
        const PART: u32 = 1 << 16;
        let stream = item
            .resolve()?
            .cast::<storage::StorageFile>()?
            .OpenSequentialReadAsync()?
            .join()?;
        let (path, mut file) = Self::created(folder)?;
        let written = (|| -> windows_core::Result<()> {
            loop {
                let read = stream
                    .ReadAsync(
                        &storage::Buffer::Create(PART)?,
                        PART,
                        storage::InputStreamOptions::None,
                    )?
                    .join()?;
                let length = read.Length()?;
                if length == 0 {
                    return Ok(());
                }
                let mut bytes = vec![0; length as usize];
                storage::DataReader::FromBuffer(&read)?.ReadBytes(&mut bytes)?;
                file.write_all(&bytes).map_err(windows_core::Error::from)?;
            }
        })();
        if let Err(error) = written {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(error);
        }
        Ok(path.to_string_lossy().into_owned())
    }

    /// A new file of `folder` for a dropped item's bytes, under the first free numbered name.
    fn created(folder: &Path) -> windows_core::Result<(PathBuf, std::fs::File)> {
        let mut number = 1_u32;
        loop {
            let path = folder.join(format!("dropped {number}.part"));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(file) => return Ok((path, file)),
                Err(error)
                    if error.kind() == std::io::ErrorKind::AlreadyExists && number < 1_000 =>
                {
                    number += 1;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn native_drag_operation(value: DragDropOperation) -> native::DataPackageOperation {
        match value {
            DragDropOperation::Copy => native::DataPackageOperation::Copy,
            DragDropOperation::Move => native::DataPackageOperation::Move,
            DragDropOperation::Link => native::DataPackageOperation::Link,
        }
    }

    pub(super) fn handle_selection_changed(
        event: &Rc<RefCell<NativeSelectionEvent>>,
        event_queue: &Rc<NativeEventQueue>,
        object: ObjectId,
        event_id: EventId,
        selected: windows_core::Result<IInspectable>,
        payload_property: PropertyId,
    ) {
        let selected = match selected {
            Ok(selected) => Some(selected),
            Err(error) if error.code().is_ok() => None,
            Err(error) => panic!("{error:?}"),
        };
        let selected_object = selected
            .as_ref()
            .and_then(|selected| event_queue.item_object(object, selected));
        let observation = Observation::SetSelection {
            object,
            selected: match (&selected, selected_object) {
                (_, Some(item)) => ObservedSelection::Item(item),
                (Some(_), None) => ObservedSelection::Untracked,
                (None, None) => ObservedSelection::Cleared,
            },
        };
        if !event_queue.reports(object, event_id) {
            return;
        }
        let value = selected.as_ref().and_then(|selected| {
            GeneratedHandle::selection_payload(payload_property, selected).unwrap()
        });
        let handler = event.borrow().handler(SelectionChange {
            item: selected_object,
            value,
        });
        event_queue.queue(
            Some(observation),
            handler.map(|handler| QueuedEvent {
                object,
                event: event_id,
                handler,
            }),
        );
    }

    pub(super) fn pointer_event_info(
        object: ObjectId,
        element: &native::UIElement,
        args: &native::PointerRoutedEventArgs,
        capture_on_press: Option<bool>,
        release_capture: bool,
        focus_on_release: bool,
        pending_focus_states: &Rc<RefCell<HashMap<ObjectId, ElementFocusState>>>,
    ) -> Result<PointerEventInfo, WinUiError> {
        let local = args.GetCurrentPoint(element)?;
        let local_position = local.Position()?;
        let window = args.GetCurrentPoint(None::<&native::UIElement>)?;
        let window_position = window.Position()?;
        let properties = local.Properties()?;
        let pointer = args.Pointer()?;
        let capture_succeeded = if capture_on_press == Some(true) {
            Some(element.CapturePointer(&pointer)?)
        } else {
            capture_on_press.map(|_| false)
        };
        let mut capture_index = 0;
        let is_captured = element
            .PointerCaptures()
            .ok()
            .and_then(|captures| captures.IndexOf(&pointer, &mut capture_index).ok())
            .unwrap_or(false);
        if release_capture {
            element.ReleasePointerCapture(&pointer)?;
        }

        if focus_on_release {
            let element = element.clone();
            let pending_focus_states = Rc::clone(pending_focus_states);
            let handler = native::DispatcherQueueHandler::new(local::task(move || {
                pending_focus_states
                    .borrow_mut()
                    .insert(object, ElementFocusState::Pointer);
                if !element.Focus(native::FocusState::Pointer).unwrap() {
                    pending_focus_states.borrow_mut().remove(&object);
                    return;
                }
                let cleanup_states = Rc::clone(&pending_focus_states);
                let cleanup = native::DispatcherQueueHandler::new(local::task(move || {
                    cleanup_states.borrow_mut().remove(&object);
                }));
                // The dispatcher rejects work only once it is shutting down.
                if !native::DispatcherQueue::GetForCurrentThread()
                    .unwrap()
                    .TryEnqueueWithPriority(native::DispatcherQueuePriority::Low, &cleanup)
                    .unwrap()
                {
                    pending_focus_states.borrow_mut().remove(&object);
                }
            }));
            // The focus request is dropped if the dispatcher is shutting down.
            native::DispatcherQueue::GetForCurrentThread()?
                .TryEnqueueWithPriority(native::DispatcherQueuePriority::Normal, &handler)?;
        }
        Ok(PointerEventInfo {
            x: f64::from(local_position.x),
            y: f64::from(local_position.y),
            window_x: f64::from(window_position.x),
            window_y: f64::from(window_position.y),
            pointer_id: local.PointerId()?,
            modifiers: Self::input_modifiers_from_virtual_keys(args.KeyModifiers()?),
            capture_succeeded,
            is_captured,
            is_left_button_pressed: properties.IsLeftButtonPressed()?,
            is_right_button_pressed: properties.IsRightButtonPressed()?,
            is_middle_button_pressed: properties.IsMiddleButtonPressed()?,
        })
    }

    /// The modifier keys held as Windows handles the input it now handles.
    pub(super) fn input_modifiers() -> Result<InputModifiers, WinUiError> {
        let mut keys = [0u8; 256];
        if !unsafe { native::GetKeyboardState(keys.as_mut_ptr()) }.as_bool() {
            return Err(windows_core::Error::from_thread().into());
        }
        let mut modifiers = InputModifiers::NONE;
        if keys[0x10] & 0x80 != 0 {
            modifiers |= InputModifiers::SHIFT;
        }
        if keys[0x11] & 0x80 != 0 {
            modifiers |= InputModifiers::CONTROL;
        }
        if keys[0x12] & 0x80 != 0 {
            modifiers |= InputModifiers::ALT;
        }
        if keys[0x5b] & 0x80 != 0 || keys[0x5c] & 0x80 != 0 {
            modifiers |= InputModifiers::WINDOWS;
        }
        Ok(modifiers)
    }

    fn physical_key_status(value: native::CorePhysicalKeyStatus) -> PhysicalKeyStatus {
        PhysicalKeyStatus {
            repeat_count: value.repeat_count,
            scan_code: value.scan_code,
            is_extended: value.is_extended_key,
            is_menu_down: value.is_menu_key_down,
            was_down: value.was_key_down,
            is_released: value.is_key_released,
        }
    }

    pub(super) fn input_modifiers_from_virtual_keys(
        value: native::VirtualKeyModifiers,
    ) -> InputModifiers {
        let mut modifiers = InputModifiers::NONE;
        if value.contains(native::VirtualKeyModifiers::Shift) {
            modifiers |= InputModifiers::SHIFT;
        }
        if value.contains(native::VirtualKeyModifiers::Control) {
            modifiers |= InputModifiers::CONTROL;
        }
        if value.contains(native::VirtualKeyModifiers::Menu) {
            modifiers |= InputModifiers::ALT;
        }
        if value.contains(native::VirtualKeyModifiers::Windows) {
            modifiers |= InputModifiers::WINDOWS;
        }
        modifiers
    }

    pub(super) fn key_event_info(
        args: &native::KeyRoutedEventArgs,
    ) -> Result<KeyEventInfo, WinUiError> {
        Ok(KeyEventInfo {
            key: VirtualKey(args.Key()?.0 as u32),
            original_key: VirtualKey(args.OriginalKey()?.0 as u32),
            status: Self::physical_key_status(args.KeyStatus()?),
            modifiers: Self::input_modifiers()?,
            in_text: args
                .cast::<native::IRoutedEventArgs>()?
                .OriginalSource()
                .is_ok_and(|source| {
                    source.cast::<native::TextBox>().is_ok()
                        || source.cast::<native::PasswordBox>().is_ok()
                }),
        })
    }

    pub(super) fn character_event_info(
        args: &native::CharacterReceivedRoutedEventArgs,
    ) -> Result<CharacterEventInfo, WinUiError> {
        Ok(CharacterEventInfo {
            character: args.Character()?,
            status: Self::physical_key_status(args.KeyStatus()?),
            modifiers: Self::input_modifiers()?,
        })
    }

    pub(super) fn focus_event_info(
        object: ObjectId,
        element: &native::UIElement,
        args: Ref<native::RoutedEventArgs>,
        got_focus: bool,
        pending_focus_states: &Rc<RefCell<HashMap<ObjectId, ElementFocusState>>>,
    ) -> Result<FocusEventInfo, WinUiError> {
        let args = args.unwrap();
        let original = args.OriginalSource()?;
        let element_identity: &windows_core::IUnknown = element.into();
        let original_identity: &windows_core::IUnknown = (&original).into();
        let is_direct = element_identity == original_identity;
        let state = if got_focus {
            pending_focus_states.borrow_mut().remove(&object).unwrap_or(
                match element.FocusState()? {
                    native::FocusState::Pointer => ElementFocusState::Pointer,
                    native::FocusState::Keyboard => ElementFocusState::Keyboard,
                    native::FocusState::Programmatic => ElementFocusState::Programmatic,
                    _ => ElementFocusState::Unfocused,
                },
            )
        } else {
            ElementFocusState::Unfocused
        };
        Ok(FocusEventInfo { state, is_direct })
    }

    /// Records a native change Reactor caused through its own write, without a callback.
    pub(super) fn record(event_queue: &Rc<NativeEventQueue>, observation: Observation) {
        event_queue.push(NativeEvent::Record(observation));
    }

    pub(super) fn set_events(
        &mut self,
        object: ObjectId,
        set: &[Event],
        clear: &[EventId],
    ) -> Result<(), WinUiError> {
        let context = EventContext {
            event_queue: &self.event_queue,
            pending_focus_states: &self.pending_focus_states,
        };
        match self
            .handles
            .get_mut(&object)
            .ok_or(WinUiError::MissingObject(object))?
        {
            Handle::Generated(value) => {
                return value
                    .set_events(object, set, clear, context)
                    .unwrap_or(Err(WinUiError::InvalidObject(object)));
            }
            Handle::TreeView(value) => {
                let mut native_event = value.item_invoked.borrow_mut();
                if clear.contains(&EventId::ItemInvoked) {
                    native_event.set(None);
                }
                for event in set {
                    match (event.id, &event.value) {
                        (EventId::ItemInvoked, EventValue::String(callback)) => {
                            native_event.set(Some(callback.clone()));
                        }
                        _ => return Err(WinUiError::InvalidEvent(object, event.id)),
                    }
                }
            }
            _ => return Err(WinUiError::InvalidObject(object)),
        }
        Ok(())
    }
}
