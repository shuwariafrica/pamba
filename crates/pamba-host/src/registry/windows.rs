//! Her hive of the registry, on Windows.
//!
//! Each declaration below cites the line of Microsoft's `windows-sys` it was read from: at the
//! commit of `windows-rs` that `Cargo.lock` names, `crates/libs/sys/src/Windows/Win32/`.

#![allow(
    unsafe_code,
    reason = "Windows keeps its registry through its C interface alone"
)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use super::Value;
use crate::Refused;
use crate::refused::windows::{hresult, refused};

/// A key's handle, given as `session`'s declaration of `RegGetValueW` gives it.
type Key = isize;

/// `winreg/mod.rs:184`.
const CURRENT_USER: Key = -2_147_483_647;
/// `winnt/mod.rs:10417`.
const NON_VOLATILE: u32 = 0;
/// `winnt/mod.rs:6239`.
const KEY_WRITE: u32 = 131_078;
/// `winnt/mod.rs:10429`.
const SZ: u32 = 1;
/// `winnt/mod.rs:10384`.
const DWORD: u32 = 4;
/// `winreg/mod.rs:279`.
const READ_SZ: u32 = 2;
/// `winreg/mod.rs:274`.
const READ_DWORD: u32 = 16;
/// `winerror/mod.rs:2104`.
const FILE_NOT_FOUND: u32 = 2;
/// `winerror/mod.rs:3105`.
const MORE_DATA: u32 = 234;

#[link(name = "advapi32")]
unsafe extern "system" {
    /// `winreg/mod.rs:36`.
    fn RegCreateKeyExW(
        key: Key,
        sub_key: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        access: u32,
        attributes: *const c_void,
        made: *mut Key,
        disposition: *mut u32,
    ) -> u32;
    /// `winreg/mod.rs:172`.
    fn RegSetValueExW(
        key: Key,
        name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        size: u32,
    ) -> u32;
    /// `winreg/mod.rs:18`.
    fn RegCloseKey(key: Key) -> u32;
    /// `winreg/mod.rs:92`.
    fn RegGetValueW(
        key: Key,
        sub_key: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
    /// `winreg/mod.rs:62`.
    fn RegDeleteTreeW(key: Key, sub_key: *const u16) -> u32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn status(code: u32) -> Result<(), Refused> {
    if code == 0 {
        Ok(())
    } else {
        Err(refused(hresult(code)))
    }
}

pub(super) fn write(key: &str, values: &[(&str, Value)]) -> Result<(), Refused> {
    let path = wide(key);
    let mut made: Key = 0;
    // SAFETY: the path is nul-ended and lives for the call, which writes the key it opened, closed
    // below.
    status(unsafe {
        RegCreateKeyExW(
            CURRENT_USER,
            path.as_ptr(),
            0,
            null(),
            NON_VOLATILE,
            KEY_WRITE,
            null(),
            &raw mut made,
            null_mut(),
        )
    })?;
    let written = values.iter().try_for_each(|(name, value)| {
        let name = wide(name);
        let (kind, data): (u32, Vec<u8>) = match value {
            Value::Text(text) => (
                SZ,
                wide(text)
                    .iter()
                    .flat_map(|unit| unit.to_le_bytes())
                    .collect(),
            ),
            Value::Count(count) => (DWORD, count.to_le_bytes().to_vec()),
        };
        // SAFETY: the key is open; the name is nul-ended and the data holds the size given, a
        // text's nul included.
        status(unsafe {
            RegSetValueExW(
                made,
                name.as_ptr(),
                0,
                kind,
                data.as_ptr(),
                u32::try_from(data.len()).unwrap_or(u32::MAX),
            )
        })
    });
    // SAFETY: the key opened above, closed once.
    let _ = unsafe { RegCloseKey(made) };
    written
}

pub(super) fn text(key: &str, name: &str) -> Option<String> {
    let (path, name) = (wide(key), wide(name));
    let mut size = 0_u32;
    // SAFETY: both names are nul-ended; the first call measures the value.
    let measured = unsafe {
        RegGetValueW(
            CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            READ_SZ,
            null_mut(),
            null_mut(),
            &raw mut size,
        )
    };
    if measured != 0 && measured.cast_unsigned() != MORE_DATA {
        return None;
    }
    let mut data = vec![0_u16; usize::try_from(size).ok()?.div_ceil(2)];
    // SAFETY: the buffer holds the size the first call stated.
    let read = unsafe {
        RegGetValueW(
            CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            READ_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    if read != 0 {
        return None;
    }
    let units = usize::try_from(size).ok()? / 2;
    let text = data.get(..units)?;
    Some(String::from_utf16_lossy(
        text.strip_suffix(&[0]).unwrap_or(text),
    ))
}

pub(super) fn count(key: &str, name: &str) -> Option<u32> {
    let (path, name) = (wide(key), wide(name));
    let mut value = 0_u32;
    let mut size = u32::try_from(size_of::<u32>()).ok()?;
    // SAFETY: both names are nul-ended; the value holds the four bytes the size says.
    let read = unsafe {
        RegGetValueW(
            CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            READ_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &raw mut size,
        )
    };
    (read == 0).then_some(value)
}

pub(super) fn remove(key: &str) -> Result<(), Refused> {
    let path = wide(key);
    // SAFETY: the path is nul-ended and lives for the call.
    match unsafe { RegDeleteTreeW(CURRENT_USER, path.as_ptr()) } {
        0 | FILE_NOT_FOUND => Ok(()),
        code => Err(refused(hresult(code))),
    }
}
