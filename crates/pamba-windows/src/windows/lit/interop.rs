//! The door by which a swap chain is laid under what the window's own compositor draws.
//!
//! The Windows App SDK states it in a header alone (`Microsoft.UI.Composition.Interop.h`), so
//! it is declared here as written there: `ICompositorSwapChainInterop`, which follows
//! `ICompositorInterop`'s one call with its own two.

#![allow(
    unsafe_code,
    non_snake_case,
    clippy::missing_safety_doc,
    reason = "an interface of Windows', declared as its header writes it"
)]

use core::ffi::c_void;

use windows_core::{HRESULT, IUnknown, interface};

/// What the window's compositor answers to for a surface that shows a swap chain.
#[interface("FC084699-67D8-40E1-ADE7-08901D84FFDA")]
pub(super) unsafe trait ICompositorSwapChainInterop: IUnknown {
    pub(super) unsafe fn CreateGraphicsDevice(
        &self,
        rendering_device: *mut c_void,
        result: *mut *mut c_void,
    ) -> HRESULT;
    pub(super) unsafe fn CreateCompositionSurfaceForHandle(
        &self,
        swap_chain: *mut c_void,
        result: *mut *mut c_void,
    ) -> HRESULT;
    pub(super) unsafe fn CreateCompositionSurfaceForSwapChain(
        &self,
        swap_chain: *mut c_void,
        result: *mut *mut c_void,
    ) -> HRESULT;
}
