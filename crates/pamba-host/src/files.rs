//! Files a program replaces while others read them, and folders kept to the person alone.

use std::fs::File;
use std::io;
use std::path::Path;

use crate::Refused;

#[cfg(windows)]
pub(crate) mod windows;

/// What tells a file from every other on the computer, and from itself before its last write: the
/// serial number of its volume, its number on that volume, and when it was last written, in the
/// platform's own units (100 ns since 1601 on Windows, nanoseconds since 1970 elsewhere). Where a
/// volume numbers no file 128 bits wide, as FAT32 and some network shares do not, `volume` and
/// `file` are 0, and the time alone tells the file from itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub volume: u64,
    pub file: u128,
    pub written: i64,
}

/// A file as it stands: its [`Identity`] and its length in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Standing {
    pub identity: Identity,
    pub size: u64,
}

/// How `file` stands, read without reading any of it. On Windows it is read from a handle opened
/// for the file's attributes alone and asking no cloud provider to fetch it, so a file a sync
/// client keeps as a placeholder is not downloaded.
///
/// # Errors
///
/// What the platform answered to the open or the read; [`io::ErrorKind::Unsupported`] on a
/// platform with neither Windows' nor Unix's reading.
pub fn standing(file: &Path) -> io::Result<Standing> {
    #[cfg(windows)]
    {
        windows::standing(file)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let found = std::fs::metadata(file)?;
        Ok(Standing {
            identity: Identity {
                volume: found.dev(),
                file: u128::from(found.ino()),
                written: found
                    .mtime()
                    .saturating_mul(1_000_000_000)
                    .saturating_add(found.mtime_nsec()),
            },
            size: found.len(),
        })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = file;
        Err(io::ErrorKind::Unsupported.into())
    }
}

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
