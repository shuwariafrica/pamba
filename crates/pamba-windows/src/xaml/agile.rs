//! Handlers boxed for XAML's `AddHandler`.

#![allow(
    unsafe_code,
    reason = "boxing asks `Send` and `Sync` of a delegate's type, which only an unsafe impl gives it"
)]

use windows_core::{IInspectable, Interface as _};
use windows_reference::IReference;

pub(super) fn boxed<D>(handler: D) -> windows_core::Result<IInspectable>
where
    D: windows_core::Interface
        + windows_core::RuntimeType
        + windows_core::imp::TypeKind<TypeKind = windows_core::imp::InterfaceType>
        + 'static,
{
    IReference::from(Agile(handler)).cast()
}

/// A handler boxed for `AddHandler`. Boxing asks `Send` and `Sync` of the value, and the generator
/// gives a delegate's type neither, though the object behind it is agile: windows-core's delegate
/// answers `IAgileObject` and marshals free-threaded (`crates/libs/core/src/imp/delegate_box.rs:33-58`
/// at windows-rs 0.101.0), and its `new` takes only a closure that is `Send` and `Sync`. `boxed`
/// alone makes one, of a delegate made here by its `new`.
#[repr(transparent)]
#[derive(Clone)]
struct Agile<D>(D);

// SAFETY: an `Agile` holds a delegate windows-core made by its `new`, which may be called and
// released on any thread (above).
unsafe impl<D> Send for Agile<D> {}
// SAFETY: as for `Send`.
unsafe impl<D> Sync for Agile<D> {}

// SAFETY: transparent over `D`, an owned interface pointer of `D`'s own vtable and IID.
unsafe impl<D: windows_core::Interface> windows_core::Interface for Agile<D> {
    type Vtable = D::Vtable;
    const IID: windows_core::GUID = D::IID;
    const UNKNOWN: bool = D::UNKNOWN;
    const INSPECTABLE: bool = D::INSPECTABLE;
}

impl<D: windows_core::Interface + windows_core::RuntimeType> windows_core::RuntimeType
    for Agile<D>
{
    const SIGNATURE: windows_core::imp::ConstBuffer = D::SIGNATURE;
    const NAME: windows_core::imp::ConstBuffer = D::NAME;
}
