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
/// before. What `apply` returns is kept with the element and handed to the next `apply`; it is
/// dropped when a drawing no longer gives the setting or the element goes, so whatever must be
/// undone or released is undone by its `Drop`.
pub trait Setting: PartialEq + 'static {
    /// What the setting keeps with the element while it holds.
    type Held: 'static;

    /// Applies the setting to `element`, with what the setting before it kept, where there was one.
    /// Where the drop of `held` undoes what it stands for, drop it or keep it before writing: a drop
    /// at the end of this call would undo the new writing.
    fn apply(&self, element: &IInspectable, held: Option<Self::Held>) -> Self::Held;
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
        let held = held
            .and_then(|held| held.downcast::<S::Held>().ok())
            .map(|held| *held);
        Box::new(Setting::apply(self, element, held))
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
