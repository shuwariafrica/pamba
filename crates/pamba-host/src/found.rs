//! Windows' libraries found when a call needs them, not imported by every program.
//!
//! A library a program imports is loaded and started with the program and with each bounded child
//! it starts: linking `ole32` made every child of a program without a window's libraries end as it
//! started, and the task dialog's `comctl32` exports it only in the version a program's manifest
//! asks for. So a library that only some calls need is loaded at the call.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows loads libraries and finds their functions through its C interface alone"
)]

use std::ffi::{CStr, c_void};
use std::ptr::null_mut;

/// `libloaderapi/mod.rs:106`.
const SYSTEM32_ONLY: u32 = 2048;

#[link(name = "kernel32")]
unsafe extern "system" {
    /// `libloaderapi/mod.rs:51`.
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    /// `libloaderapi/mod.rs:45`.
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> Option<unsafe extern "system" fn()>;
    /// `libloaderapi/mod.rs:27`.
    fn FreeLibrary(module: *mut c_void) -> i32;
}

/// A library loaded for a call, let go on drop.
pub(crate) struct Library(*mut c_void);

impl Library {
    /// `name` from the system folder alone.
    pub(crate) fn system(name: &str) -> Option<Self> {
        Self::load(name, SYSTEM32_ONLY)
    }

    /// `name` as the program's manifest resolves it, side by side: the version of Common Controls
    /// a manifest asks for is found this way and no other.
    pub(crate) fn as_manifested(name: &str) -> Option<Self> {
        Self::load(name, 0)
    }

    fn load(name: &str, flags: u32) -> Option<Self> {
        let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: the name is nul-ended and lives for the call; no file handle is passed.
        let module = unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), flags) };
        (!module.is_null()).then_some(Self(module))
    }

    /// The function `name` exports, where it does; the caller gives it its declared type.
    pub(crate) fn function(&self, name: &CStr) -> Option<unsafe extern "system" fn()> {
        // SAFETY: the module is loaded; the name is nul-ended.
        unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: loaded by `load`, and released once.
        let _ = unsafe { FreeLibrary(self.0) };
    }
}
