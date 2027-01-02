//! Pamba's addition: what a layer above adds to the engine in one place. An [`ElementKind`] is a
//! kind of element made by its own `make`, and a [`Setting`] is something a view asks of the
//! native element it is drawn as.

use std::any::{Any, TypeId};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use windows_core::IInspectable;

use super::*;

/// A kind of element the engine makes by calling `make`, which returns an object deriving from
/// WinUI's `UIElement`. Where that object derives from `Panel`, the element's children are the
/// panel's. Two kinds are the same kind where their names are equal, so each kind has one name.
#[derive(Clone, Copy)]
pub struct ElementKind {
    /// The kind's name, its identity among kinds.
    pub name: &'static str,
    /// Makes one element of the kind, on the window's thread.
    pub make: fn() -> windows_core::Result<IInspectable>,
}

impl PartialEq for ElementKind {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for ElementKind {}

impl Hash for ElementKind {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl PartialOrd for ElementKind {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ElementKind {
    fn cmp(&self, other: &Self) -> Ordering {
        self.name.cmp(other.name)
    }
}

impl fmt::Debug for ElementKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name)
    }
}

/// Something a view asks of the native element it is drawn as: a property written, a handler
/// heard, a visual attached.
///
/// A view carries at most one setting of each type. The engine applies a setting when its element
/// is made, and again whenever a drawing gives a setting of that type that is not equal to the one
/// before. What `apply` returns is kept with the element; it is dropped when a drawing no longer
/// gives the setting or the element goes, so whatever must be undone or released is undone by its
/// `Drop`.
///
/// Where a setting changes, what the one before it kept is dropped first and the new one is
/// applied to an element that holds nothing of it. So a `Drop` that undoes a writing can never
/// undo the writing that follows it. A setting that would sooner carry something over, such as a
/// handler it would otherwise register again, says so in [`change`](Self::change).
pub trait Setting: PartialEq + 'static {
    /// What the setting keeps with the element while it holds.
    type Held: 'static;

    /// Applies the setting to `element`, which holds nothing of a setting of this type.
    fn apply(&self, element: &IInspectable) -> Self::Held;

    /// Applies the setting to `element` in place of one of its type, which kept `held`. Unless a
    /// setting says otherwise, `held` is dropped and the setting applied anew.
    fn change(&self, element: &IInspectable, held: Self::Held) -> Self::Held {
        drop(held);
        self.apply(element)
    }
}

thread_local! {
    /// Whether what a setting kept is being dropped because its element goes.
    static GOING: Cell<bool> = const { Cell::new(false) };
}

/// Whether what a [`Setting`] kept is being dropped because its element goes from the window,
/// and not because a drawing no longer gives the setting.
///
/// A `Drop` that undoes a writing asks this first, and leaves an element that goes as it
/// stands. Windows goes on drawing such an element until it has been seen to go (its implicit
/// hide animation), so whatever is undone on it then is undone before the person's eyes, and
/// an animation taken off it ends its going at once.
#[must_use]
pub fn going() -> bool {
    GOING.get()
}

thread_local! {
    /// Whether the element that goes does so within another that goes.
    static WITHIN: Cell<bool> = const { Cell::new(false) };
}

/// Whether the element that goes does so only because what holds it goes.
///
/// What goes is seen to go as one thing: by the going of whatever was taken out, where it has
/// one, and at once where it has none. An element within it that has a going of its own (its
/// implicit hide animation) holds the whole of it on the glass until that has run, which out
/// of sight it never does; so the `Drop` of such a setting takes the animation off here.
#[must_use]
pub fn goes_within() -> bool {
    GOING.get() && WITHIN.get()
}

/// Drops `kept`, what the settings of an element that goes kept with it, `within` another that
/// goes or by itself: [`going`] and [`goes_within`] say so while their `Drop`s run.
pub(crate) fn gone<K>(kept: K, within: bool) {
    let was = (GOING.replace(true), WITHIN.replace(within));
    drop(kept);
    GOING.set(was.0);
    WITHIN.set(was.1);
}

/// A setting whose type the engine does not name.
trait Erased {
    fn id(&self) -> TypeId;
    fn any(&self) -> &dyn Any;
    fn same(&self, other: &dyn Erased) -> bool;
    fn apply(&self, element: &IInspectable, held: Option<Box<dyn Any>>) -> Box<dyn Any>;
}

impl<S: Setting> Erased for S {
    fn id(&self) -> TypeId {
        TypeId::of::<S>()
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, other: &dyn Erased) -> bool {
        other.any().downcast_ref::<S>() == Some(self)
    }

    fn apply(&self, element: &IInspectable, held: Option<Box<dyn Any>>) -> Box<dyn Any> {
        // What a setting of another type kept, which cannot be, is dropped as any other is.
        match held.map(|held| held.downcast::<S::Held>()) {
            Some(Ok(held)) => Box::new(Setting::change(self, element, *held)),
            Some(Err(_)) | None => Box::new(Setting::apply(self, element)),
        }
    }
}

/// A setting as a declaration carries it.
#[derive(Clone)]
pub(crate) struct DeclaredSetting(Rc<dyn Erased>);

impl DeclaredSetting {
    pub(crate) fn id(&self) -> TypeId {
        self.0.id()
    }

    pub(crate) fn apply(&self, element: &IInspectable, held: Option<Box<dyn Any>>) -> Box<dyn Any> {
        self.0.apply(element, held)
    }
}

impl PartialEq for DeclaredSetting {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(&*other.0)
    }
}

impl fmt::Debug for DeclaredSetting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Setting({:?})", self.0.id())
    }
}

/// A setting given to any view.
pub trait SettingExt: Into<View> + Sized {
    /// The view with `setting` asked of its element, in place of any setting of that type it
    /// carried. Asked of a component's view, it is asked of the element the component draws.
    #[must_use]
    fn setting(self, setting: impl Setting) -> View {
        let mut view = self.into();
        let declared = DeclaredSetting(Rc::new(setting));
        let settings = &mut view
            .0
            .attachments_mut()
            .get_or_insert_with(Default::default)
            .settings;
        match settings
            .iter_mut()
            .find(|current| current.id() == declared.id())
        {
            Some(current) => *current = declared,
            None => settings.push(declared),
        }
        view
    }
}

impl<T> SettingExt for T where T: Into<View> {}
