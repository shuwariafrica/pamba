//! Her account's places, as the platform names them for her.

use std::path::{Path, PathBuf};

use crate::Refused;

#[cfg(windows)]
pub(crate) mod windows;

/// Her own folder for programs installed for her alone: on Windows `%LOCALAPPDATA%\Programs`, made
/// where it is not yet.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn programs() -> Result<PathBuf, Refused> {
    #[cfg(windows)]
    {
        windows::known(windows::Known::Programs)
    }
    #[cfg(not(windows))]
    {
        Err(Refused::Unbuilt)
    }
}

/// Her Start menu's programs folder, made where it is not yet.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn start_menu_programs() -> Result<PathBuf, Refused> {
    #[cfg(windows)]
    {
        windows::known(windows::Known::StartMenu)
    }
    #[cfg(not(windows))]
    {
        Err(Refused::Unbuilt)
    }
}

/// Her local application data folder, made where it is not yet.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn local_data() -> Result<PathBuf, Refused> {
    #[cfg(windows)]
    {
        windows::known(windows::Known::LocalData)
    }
    #[cfg(not(windows))]
    {
        Err(Refused::Unbuilt)
    }
}

/// The bytes free to her on the volume `folder` stands on, quotas counted.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn free_room(folder: &Path) -> Result<u64, Refused> {
    #[cfg(windows)]
    {
        windows::free_room(folder)
    }
    #[cfg(not(windows))]
    {
        let _ = folder;
        Err(Refused::Unbuilt)
    }
}

/// Her Start entry for a program: a shell link to `program`, which starts in `folder`, described by
/// `description`, and carrying the program's identity, its `AppUserModelID`, which groups its windows
/// and its notifications under the entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartEntry {
    /// The program the entry opens.
    pub program: PathBuf,
    /// The folder it starts in.
    pub folder: PathBuf,
    /// The entry's description.
    pub description: String,
    /// The program's identity.
    pub identity: String,
}

/// What a Start entry opens, read as Windows reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartTarget {
    /// The program it opens.
    pub program: PathBuf,
    /// The identity it carries, where it carries one as text.
    pub identity: Option<String>,
}

/// Writes `entry` as her Start entry at `at`, a `.lnk` file in [`start_menu_programs`].
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn write_start_entry(at: &Path, entry: &StartEntry) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::write_start_entry(at, entry)
    }
    #[cfg(not(windows))]
    {
        let _ = (at, entry);
        Err(Refused::Unbuilt)
    }
}

/// Something she can start from a program's button on the taskbar and its entry in Start, in the
/// list a right press opens there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// What she reads in the list.
    pub words: String,
    /// What the program is started with when she takes it.
    pub argument: String,
}

/// Writes `tasks` as the list at the taskbar button of the program whose identity, its
/// `AppUserModelID`, is `identity`: each starts `program` with its argument. The list stands
/// until it is written again, whether or not the program runs; with no task it is taken away.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn write_tasks(identity: &str, program: &Path, tasks: &[Task]) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::write_tasks(identity, program, tasks)
    }
    #[cfg(not(windows))]
    {
        let _ = (identity, program, tasks);
        Err(Refused::Unbuilt)
    }
}

/// Has Windows call the program `name`, in place of its file's name, at the taskbar button of
/// its window `window`, a handle as a number: in the list a right press opens there, and on
/// the button once she pins it, which then starts `program`. `identity` is the program's
/// `AppUserModelID`.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn name_window(
    window: isize,
    identity: &str,
    program: &Path,
    name: &str,
) -> Result<(), Refused> {
    #[cfg(windows)]
    {
        windows::name_window(window, identity, program, name)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, identity, program, name);
        Err(Refused::Unbuilt)
    }
}

/// What the Start entry at `at` opens, and the identity it carries.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words, as where no entry stands at `at`;
/// [`Refused::Unbuilt`] off Windows.
pub fn read_start_entry(at: &Path) -> Result<StartTarget, Refused> {
    #[cfg(windows)]
    {
        windows::read_start_entry(at)
    }
    #[cfg(not(windows))]
    {
        let _ = at;
        Err(Refused::Unbuilt)
    }
}
