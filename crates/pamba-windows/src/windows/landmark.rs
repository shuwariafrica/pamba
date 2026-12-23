//! A region of a window a screen reader finds by its name and kind, and moves among by its own
//! landmark keys.

use windows_reactor::{AutomationLandmarkType, View};

/// The kind of region a [`landmark`] is, as a screen reader says it.
///
/// Windows expects one [`Main`](Landmark::Main) in a window: more than one is a program's choice to
/// avoid, and it is not refused. [`Search`](Landmark::Search) is the region of a find box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landmark {
    /// The window's main content.
    Main,
    /// Links or controls that move among the window's parts.
    Navigation,
    /// Where she searches.
    Search,
    /// A form she fills in.
    Form,
    /// A kind of the program's own: the word a screen reader says for it, in her language.
    Custom(String),
}

/// `content` as a region a screen reader finds as a landmark called `name`, of `kind`: Narrator
/// says the name and the kind as the keyboard or its landmark keys come into the region.
///
/// The region draws nothing, takes no keyboard and holds no tab stop: keys, copying and the pointer
/// reach what it holds as they would without it. A landmark may hold another, and each stays its
/// own. To bring the keyboard to a region's first control, give its content a
/// [`place`](crate::windows::place) and ask it with [`focus`](crate::windows::focus).
///
/// ```no_run
/// use pamba_windows::old::ui::{Landmark, TextBlock, View, landmark};
///
/// fn work(pane: View) -> View {
///     landmark(Landmark::Main, "Work", pane)
/// }
///
/// fn rail(items: View) -> View {
///     landmark(Landmark::Custom("rail".to_owned()), "Clients", items)
/// }
/// # let _ = TextBlock::new();
/// ```
pub fn landmark(kind: Landmark, name: impl AsRef<str>, content: impl Into<View>) -> View {
    let (kind, word) = match kind {
        Landmark::Main => (AutomationLandmarkType::Main, None),
        Landmark::Navigation => (AutomationLandmarkType::Navigation, None),
        Landmark::Search => (AutomationLandmarkType::Search, None),
        Landmark::Form => (AutomationLandmarkType::Form, None),
        Landmark::Custom(word) => (AutomationLandmarkType::Custom, Some(word)),
    };
    let region = windows_reactor::Landmark::new(kind).automation_name(name);
    let region = match word {
        Some(word) => region.localized_landmark_type(word),
        None => region,
    };
    region.content(content).into()
}
