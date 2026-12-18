//! Files a program replaces while others read them, and folders kept to the person alone.

use std::fs::File;
use std::io;
use std::path::Path;

use crate::Refused;

#[cfg(windows)]
pub(crate) mod windows;

/// Moves `new` over `over` in one step: a reader opening `over` meanwhile finds the old file or the
/// new one, never no file, and a reader holding the old file open keeps reading it. Both stand on
/// one volume.
///
/// On Windows the rename is made by `new`'s handle with POSIX semantics, so a reader holding `over`
/// open with [`open_shared`] does not hold the move off.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it refused the open or the move,
/// such as a reader of `over` opened without delete sharing, or the two on different volumes.
pub fn replace(new: &Path, over: &Path) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::replace(new, over)
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(new, over).map_err(|error| refused(&error))
    }
}

/// Opens `file` for reading so that [`replace`] can move another file over it while it is open.
///
/// # Errors
///
/// What the platform answered to the open.
pub fn open_shared(file: &Path) -> io::Result<File> {
    #[cfg(windows)]
    {
        windows::open_shared(file)
    }
    #[cfg(not(windows))]
    {
        File::open(file)
    }
}

/// Keeps `folder` to the person this program runs as, and to the system on Windows, for what
/// stands in it and what is made in it later, whatever it held before: on Windows its access list
/// grants her and the system alone, inherited and protected from what it would inherit; elsewhere
/// its mode is `0700`. A folder already so is left as it is, since setting the list walks
/// everything under it.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words where it refused the reading or the
/// setting; [`Refused::Unbuilt`] on a platform with neither.
pub fn keep_to_her(folder: &Path) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::keep_to_her(folder)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(folder)
            .map_err(|error| refused(&error))?
            .permissions()
            .mode();
        if mode & 0o777 == 0o700 {
            return Ok(());
        }
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| refused(&error))
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = folder;
        Err(Refused::Unbuilt)
    }
}

/// `error` as the platform's refusal, its code the platform's own.
#[cfg(not(windows))]
fn refused(error: &io::Error) -> Refused {
    Refused::Platform {
        code: error.raw_os_error().unwrap_or(-1),
        words: error.to_string(),
    }
}
