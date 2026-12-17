//! Values a program keeps under her own part of the platform's registry, such as its Installed
//! apps entry and its notifications' activator.
//!
//! Every key named here lies under her hive (`HKEY_CURRENT_USER` on Windows); nothing reaches
//! another account's or the computer's.

use std::path::Path;

use crate::Refused;

#[cfg(windows)]
mod windows;

/// A value kept under a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Text.
    Text(String),
    /// A count of 32 bits.
    Count(u32),
}

/// Writes each of `values` under `key`, made where it is not yet.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn write(key: &str, values: &[(&str, Value)]) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::write(key, values)
    }
    #[cfg(not(windows))]
    {
        let _ = (key, values);
        Err(Refused::Unbuilt)
    }
}

/// The text value `name` under `key`, where it stands as text.
#[must_use]
pub fn text(key: &str, name: &str) -> Option<String> {
    #[cfg(windows)]
    {
        windows::text(key, name)
    }
    #[cfg(not(windows))]
    {
        let _ = (key, name);
        None
    }
}

/// The count value `name` under `key`, where it stands as a count.
#[must_use]
pub fn count(key: &str, name: &str) -> Option<u32> {
    #[cfg(windows)]
    {
        windows::count(key, name)
    }
    #[cfg(not(windows))]
    {
        let _ = (key, name);
        None
    }
}

/// Removes `key` and everything under it; a key already gone counts as removed.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn remove(key: &str) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::remove(key)
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        Err(Refused::Unbuilt)
    }
}

/// Names `launcher`, with `argument`, as the program that Windows starts for the notification
/// activator `clsid`: its `LocalServer32` under her classes. A path written into a version's
/// folder would outlive the version, so the activator names the program's fixed launcher.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn name_activator(clsid: u128, launcher: &Path, argument: &str) -> Result<(), Refused> {
    let line = format!("\"{}\" {argument}", launcher.display());
    write(
        &activator_key(clsid),
        &[("", Value::Text(line.trim_end().to_owned()))],
    )
}

/// The key a class's `LocalServer32` stands under, its identifier in Windows' braced form.
fn activator_key(clsid: u128) -> String {
    let hex = format!("{clsid:032X}");
    let part = |from: usize, to: usize| hex.get(from..to).unwrap_or_default();
    format!(
        r"Software\Classes\CLSID\{{{}-{}-{}-{}-{}}}\LocalServer32",
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32)
    )
}

#[cfg(test)]
mod tests {
    use super::activator_key;

    #[test]
    fn an_activator_is_named_under_its_class_in_windows_braced_form() {
        assert_eq!(
            activator_key(0x0123_4567_89ab_cdef_0011_2233_4455_6677),
            r"Software\Classes\CLSID\{01234567-89AB-CDEF-0011-223344556677}\LocalServer32"
        );
    }
}
