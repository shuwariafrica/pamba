use super::*;

/// A native system backdrop material for a window or a [`SystemBackdropElement`].
///
/// Place a `SystemBackdropElement` before its foreground siblings in a panel. It is an effect
/// surface, not a content container; WinUI owns its bounds, rounded corners, and connection to
/// the backdrop. Material appearance and fallback follow Windows settings.
///
/// ```rust
/// use pamba_windows_reactor::*;
///
/// let panel = Grid::new().children((
///     SystemBackdropElement::new()
///         .system_backdrop(SystemBackdrop::Acrylic)
///         .corner_radius(8.0),
///     TextBlock::new().text("Foreground content"),
/// ));
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SystemBackdrop {
    #[default]
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WindowTheme {
    #[default]
    System,
    Light,
    Dark,
}

/// Active light or dark color scheme for a window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

/// Current window client size in device-independent pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowSize {
    pub width: f64,
    pub height: f64,
}

/// Restored outer-window bounds in physical screen pixels and the maximized state.
///
/// Negative positions are valid on a multi-monitor desktop. These are not client-area DIPs.
/// Applications own persistence; Reactor converts to and from Win32 workspace coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

impl WindowPlacement {
    fn outside(self) -> Option<Range> {
        if self.width <= 0 || self.height <= 0 {
            Some(Range::WholePositive)
        } else if self.x.checked_add(self.width).is_none()
            || self.y.checked_add(self.height).is_none()
        {
            Some(Range::Representable)
        } else {
            None
        }
    }
}

/// Optional window client-size limits in device-independent pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowConstraints {
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
    pub max_width: Option<f64>,
    pub max_height: Option<f64>,
}

impl WindowConstraints {
    fn outside(self) -> Option<Range> {
        if [
            self.min_width,
            self.min_height,
            self.max_width,
            self.max_height,
        ]
        .into_iter()
        .flatten()
        .any(|value| !(value.is_finite() && value > 0.0))
        {
            Some(Range::FinitePositive)
        } else if self
            .min_width
            .zip(self.max_width)
            .is_some_and(|(min, max)| min > max)
            || self
                .min_height
                .zip(self.max_height)
                .is_some_and(|(min, max)| min > max)
        {
            Some(Range::Ordered)
        } else {
            None
        }
    }
}

/// Window appearance, presentation, client sizing, and initial placement declared by a component.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowVisuals {
    pub(crate) backdrop: SystemBackdrop,
    pub(crate) client_size: Option<(f64, f64)>,
    pub(crate) constraints: Option<WindowConstraints>,
    pub(crate) icon: Option<Rc<str>>,
    pub(crate) theme: WindowTheme,
    pub(crate) initial_position: Option<ScreenPoint>,
    pub(crate) initial_placement: Option<WindowPlacement>,
    pub(crate) always_on_top: bool,
    pub(crate) minimizable: Option<bool>,
    pub(crate) maximizable: Option<bool>,
}

impl WindowVisuals {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn backdrop(mut self, backdrop: SystemBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// Keeps the window above non-topmost windows. Disabled by default.
    pub fn always_on_top(mut self, value: bool) -> Self {
        self.always_on_top = value;
        self
    }

    /// Enables or disables window minimization. Enabled by default.
    pub fn minimizable(mut self, value: bool) -> Self {
        self.minimizable = Some(value);
        self
    }

    /// Enables or disables native title-bar maximization. Enabled by default.
    ///
    /// Omitting this setting restores the default. This does not change window resizability.
    pub fn maximizable(mut self, value: bool) -> Self {
        self.maximizable = Some(value);
        self
    }

    /// Sets the native client-area size in DIPs, including any custom title bar.
    pub fn client_size(mut self, width: f64, height: f64) -> Self {
        self.client_size = Some((width, height));
        self
    }

    /// Sets the initial outer-window top-left position in physical screen pixels.
    ///
    /// Read only from the initial component declaration. Later changes do not move the window.
    /// Client sizing remains in DIPs. A full `initial_placement` takes precedence.
    pub fn initial_position(mut self, position: ScreenPoint) -> Self {
        self.initial_position = Some(position);
        self
    }

    /// Restores outer bounds and maximized state before the window first becomes visible.
    ///
    /// Read only from the initial component declaration. This overrides initial position and
    /// client size, but subsequent explicit changes to `client_size` still resize the window.
    /// Load saved placement before opening the window, not from a later asynchronous update.
    /// Windows adjusts fully off-screen bounds to an available monitor. Size constraints still
    /// apply. A placement whose width or height is not positive, or whose right or bottom edge does
    /// not fit in 32 bits, is not applied and is told through [`on_refused`].
    pub fn initial_placement(mut self, placement: WindowPlacement) -> Self {
        self.initial_placement = Some(placement);
        self
    }

    pub fn icon(mut self, path: impl Into<Rc<str>>) -> Self {
        let path = path.into();
        assert!(!path.is_empty(), "window icon path must not be empty");
        self.icon = Some(path);
        self
    }

    pub fn constraints(mut self, constraints: WindowConstraints) -> Self {
        self.constraints = Some(constraints);
        self
    }

    pub fn theme(mut self, theme: WindowTheme) -> Self {
        self.theme = theme;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowPolicy {
    pub(crate) title: Option<String>,
    pub(crate) theme: WindowTheme,
    pub(crate) client_size: Option<(f64, f64)>,
    pub(crate) minimum_client_size: Option<(f64, f64)>,
}

impl WindowPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn theme(mut self, theme: WindowTheme) -> Self {
        self.theme = theme;
        self
    }

    /// Sets the native client-area size in DIPs, including any custom title bar.
    pub fn client_size(mut self, width: f64, height: f64) -> Self {
        self.client_size = Some((width, height));
        self
    }

    pub fn minimum_client_size(mut self, width: f64, height: f64) -> Self {
        self.minimum_client_size = Some((width, height));
        self
    }

    /// The policy as a window applies it: each value outside its range left unset, and told.
    pub(crate) fn applied(&self) -> Self {
        let mut applied = self.clone();
        if let Some(value) = size_outside(self.client_size) {
            refused_for_window("ClientSize", value, Range::FinitePositive);
            applied.client_size = None;
        }
        if let Some(value) = size_outside(self.minimum_client_size) {
            refused_for_window("MinimumClientSize", value, Range::FinitePositive);
            applied.minimum_client_size = None;
        }
        applied
    }
}

/// A size's value as told, where either extent is not finite and above 0.
fn size_outside(size: Option<(f64, f64)>) -> Option<String> {
    size.filter(|(width, height)| !Range::FinitePositive.holds_both(*width, *height))
        .map(|(width, height)| format!("({width}, {height})"))
}

impl WindowVisuals {
    /// Each value outside the range it takes: the property, the value as told and the range.
    pub(crate) fn outside(&self) -> Vec<(&'static str, String, Range)> {
        let mut outside = Vec::new();
        if let Some(value) = size_outside(self.client_size) {
            outside.push(("ClientSize", value, Range::FinitePositive));
        }
        if let Some(constraints) = self.constraints
            && let Some(range) = constraints.outside()
        {
            outside.push(("Constraints", format!("{constraints:?}"), range));
        }
        if let Some(placement) = self.initial_placement
            && let Some(range) = placement.outside()
        {
            outside.push(("InitialPlacement", format!("{placement:?}"), range));
        }
        outside
    }

    /// The visuals as a window applies them: each value outside its range left unset, and told
    /// unless it is among `told`, the values outside their range the window told before. A value
    /// is compared as it is told, so that a size of NaN declared again is not told again.
    pub(crate) fn applied(&self, told: &[(&'static str, String, Range)]) -> Self {
        let mut applied = self.clone();
        for (property, value, range) in self.outside() {
            match property {
                "ClientSize" => applied.client_size = None,
                "Constraints" => applied.constraints = None,
                _ => applied.initial_placement = None,
            }
            if !told
                .iter()
                .any(|(was, held, within)| *was == property && *held == value && *within == range)
            {
                refused_for_window(property, value, range);
            }
        }
        applied
    }
}
