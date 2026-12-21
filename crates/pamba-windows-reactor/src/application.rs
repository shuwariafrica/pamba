use super::*;

/// Application state that outlives individual windows and notification icons.
///
/// The application exits when no user windows or declared notification icons remain and pending
/// lifecycle work has finished. Use [`ApplicationContext::exit`] to exit explicitly.
pub trait Application: Sized + 'static {
    type Input: 'static;
    type Message: 'static;

    fn create(input: &Self::Input, context: &ApplicationContext<Self>) -> Self;
    fn update(&mut self, message: Self::Message, context: &ApplicationContext<Self>);
    fn view(&self, input: &Self::Input, context: &ApplicationViewContext<Self>) -> ApplicationView;
}

/// Commands and typed messages for an application root.
pub struct ApplicationContext<A: Application> {
    pub(crate) sender: LocalSender<A::Message>,
    pub(crate) commands: RefCell<Vec<ApplicationCommand>>,
}

pub(crate) enum ApplicationCommand {
    Show(Key),
    Exit,
}

impl<A: Application> ApplicationContext<A> {
    pub fn sender(&self) -> LocalSender<A::Message> {
        self.sender.clone()
    }

    pub fn callback<T>(&self, map: impl Fn(T) -> A::Message + 'static) -> Callback<T> {
        self.sender.callback(map)
    }

    pub fn message(&self, message: A::Message) -> Callback<()>
    where
        A::Message: Clone,
    {
        self.sender.message(message)
    }

    pub fn forward(&self) -> Callback<A::Message> {
        self.sender.forward()
    }

    /// Opens, restores, or activates the declared window without creating duplicate instances.
    ///
    /// Requests are applied after the next application declaration is committed. An unknown key
    /// is an application error. A request during closure reopens after the old instance closes.
    pub fn show_window(&self, key: impl Into<Key>) {
        let key = key.into();
        let mut commands = self.commands.borrow_mut();
        if !commands
            .iter()
            .any(|command| matches!(command, ApplicationCommand::Show(current) if *current == key))
        {
            commands.push(ApplicationCommand::Show(key));
        }
    }

    /// Exits the application, closing its windows, menus, and notification icons.
    pub fn exit(&self) {
        let mut commands = self.commands.borrow_mut();
        if !commands
            .iter()
            .any(|command| matches!(command, ApplicationCommand::Exit))
        {
            commands.push(ApplicationCommand::Exit);
        }
    }
}

/// Typed callbacks used while describing application resources.
pub struct ApplicationViewContext<A: Application> {
    pub(crate) sender: LocalSender<A::Message>,
}

impl<A: Application> ApplicationViewContext<A> {
    pub fn callback<T>(&self, map: impl Fn(T) -> A::Message + 'static) -> Callback<T> {
        self.sender.callback(map)
    }

    pub fn message(&self, message: A::Message) -> Callback<()>
    where
        A::Message: Clone,
    {
        self.sender.message(message)
    }

    pub fn forward(&self) -> Callback<A::Message> {
        self.sender.forward()
    }
}

/// Keyed application resources, independent of any visual tree.
#[derive(Default)]
pub struct ApplicationView {
    pub(crate) windows: Vec<(Key, ComponentNode)>,
    pub(crate) icons: Vec<(Key, NotifyIcon)>,
}

impl ApplicationView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a reopenable window. Declaration alone does not open it.
    ///
    /// An open window receives updated inputs without recreating its component. Closing the
    /// window drops its component state; showing it again creates a new component.
    pub fn window<C: Component>(mut self, key: impl Into<Key>, input: C::Input) -> Self {
        let key = key.into();
        self.windows.push((key.clone(), component::<C>(key, input)));
        self
    }

    /// Declares a notification icon. Omit its key from the next view to remove it.
    pub fn notify_icon(mut self, key: impl Into<Key>, icon: NotifyIcon) -> Self {
        self.icons.push((key.into(), icon));
        self
    }

    pub(crate) fn validate(&self) {
        let mut keys = HashSet::new();
        for (key, _) in &self.windows {
            assert!(keys.insert(key), "duplicate application window key {key:?}");
        }
        keys.clear();
        for (key, _) in &self.icons {
            assert!(keys.insert(key), "duplicate notification icon key {key:?}");
        }
    }
}

/// A notification-area icon owned by an application declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct NotifyIcon {
    pub(crate) path: PathBuf,
    pub(crate) tooltip: Option<String>,
    pub(crate) on_activate: Option<Callback<ScreenPoint>>,
    pub(crate) menu: Option<Menu>,
}

impl NotifyIcon {
    /// Uses an `.ico` file. A file that fails to load panics, like other contract violations.
    ///
    /// If the Shell rejects an image update to an existing icon, the previous image is retained
    /// and the failure is logged. The latest path is retried on the next application render;
    /// rejection does not schedule a render.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            tooltip: None,
            on_activate: None,
            menu: None,
        }
    }

    /// Sets the standard tooltip. Invalid text panics when the declaration is applied.
    ///
    /// Updates rejected by the Shell are logged and retried on the next application render.
    /// A rejected update does not schedule a render.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn on_activate(mut self, callback: impl IntoPayloadCallback<ScreenPoint>) -> Self {
        self.on_activate = Some(callback.into_payload_callback());
        self
    }

    /// Attaches an application menu positioned from mouse or keyboard Shell invocation.
    pub fn menu(mut self, menu: Menu) -> Self {
        self.menu = Some(menu);
        self
    }
}
