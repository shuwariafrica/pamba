//! A beginning a window or a deck's part is given by name: the program's own name for a control
//! or a place its drawing gives, taken as an ask of that name is.

use std::any::Any;
use std::fmt;
use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;

use crate::logic::{BeginningNotDrawn, Slip};
use windows_reactor::ElementRef;

use crate::windows::told::{self, Told};

/// A name of any type, held for a beginning.
trait Name: Any {
    fn reference(&self) -> Option<ElementRef>;
    fn same(&self, other: &dyn Any) -> bool;
    fn as_any(&self) -> &dyn Any;
    fn write(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl<K: Hash + Eq + fmt::Debug + 'static> Name for K {
    fn reference(&self) -> Option<ElementRef> {
        crate::windows::named::reference(self)
    }

    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn write(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, formatter)
    }
}

/// A beginning by name, with where the program's drawing gave it.
#[derive(Clone)]
pub(crate) struct Begins {
    name: Rc<dyn Name>,
    at: &'static Location<'static>,
}

impl Begins {
    pub(crate) fn new<K: Hash + Eq + fmt::Debug + 'static>(
        name: K,
        at: &'static Location<'static>,
    ) -> Self {
        Self {
            name: Rc::new(name),
            at,
        }
    }

    /// The reference the newest drawing has for the name: its control's, else its place's.
    pub(crate) fn reference(&self) -> Option<ElementRef> {
        self.name.reference()
    }

    /// The beginning has been taken, and nothing drawn where it may begin holds its name.
    pub(crate) fn not_drawn(&self) {
        told::now(Told::Slip(Slip::BeginningNotDrawn(BeginningNotDrawn {
            name: format!("{self:?}"),
            at: self.at,
        })));
    }
}

impl PartialEq for Begins {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at && self.name.same(other.name.as_any())
    }
}

impl fmt::Debug for Begins {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.write(formatter)
    }
}
