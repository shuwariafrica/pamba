//! The engine's folder of data: one for each launch, beside those of the program's other
//! launches, so that an engine a killed launch left running holds no later launch's engine back.
//!
//! A launch is known to run by its lock: a file beside its folder that the launch holds open,
//! shared with no one, and that Windows deletes once its handle closes, which the launch's end
//! and its killing both do. A folder whose lock is gone, or can be opened, is a launch's that no
//! longer runs, and the next launch to show a document removes it.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `DELETE` (winnt.h): the right to delete, which a handle that deletes its file on close holds.
const DELETE: u32 = 0x0001_0000;
/// `GENERIC_WRITE` (winnt.h).
const GENERIC_WRITE: u32 = 0x4000_0000;
/// `FILE_FLAG_DELETE_ON_CLOSE` (fileapi.h).
const DELETE_ON_CLOSE: u32 = 0x0400_0000;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE` (winnt.h).
const SHARED_WITH_ALL: u32 = 0x0000_0007;
/// The extension of a launch's lock beside its folder.
const LOCK: &str = "lock";

/// Where this program's launches keep their engines' folders: the user's temporary folder, which
/// every user can write wherever the program itself is installed.
pub(super) fn place() -> PathBuf {
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_name().map(ToOwned::to_owned))
        .unwrap_or_else(|| OsString::from("pamba"));
    let mut name = program;
    name.push(".WebView2");
    std::env::temp_dir().join(name)
}

/// A launch's own folder, held as its own while the launch runs.
pub(super) struct Launch {
    folder: PathBuf,
    /// Never read: open, it says the launch runs, and Windows deletes it once closed.
    _lock: File,
}

impl Launch {
    /// Takes in `place` a name no other launch holds, and holds it. The folder itself is the
    /// engine's to make.
    pub(super) fn take(place: &Path) -> io::Result<Self> {
        fs::create_dir_all(place)?;
        let process = std::process::id();
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let mut again = 0_u32;
        loop {
            let folder = place.join(format!("{process}-{at}-{again}"));
            // The lock is made before the folder, so a folder whose lock is absent is never a
            // running launch's.
            let held = OpenOptions::new()
                .write(true)
                .create_new(true)
                .access_mode(GENERIC_WRITE | DELETE)
                .share_mode(0)
                .custom_flags(DELETE_ON_CLOSE)
                .open(folder.with_extension(LOCK));
            match held {
                Ok(lock) => {
                    return Ok(Self {
                        folder,
                        _lock: lock,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    again = again.wrapping_add(1);
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// The folder the engine is given.
    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Removes the folder as the launch ends. What an engine still closing holds is left, and the
    /// next launch removes it.
    pub(super) fn end(&self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Removes from `place` the folder of every launch that no longer runs. What cannot be removed
/// now, a file an engine left running still holds, is left for a later launch.
pub(super) fn sweep(place: &Path) {
    let Ok(entries) = fs::read_dir(place) else {
        return;
    };
    let mut launches: Vec<OsString> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension() == Some(LOCK.as_ref()) {
                path.file_stem().map(ToOwned::to_owned)
            } else {
                entry
                    .file_type()
                    .is_ok_and(|kind| kind.is_dir())
                    .then(|| entry.file_name())
            }
        })
        .collect();
    launches.sort_unstable();
    launches.dedup();
    for launch in launches {
        let folder = place.join(launch);
        if !runs(&folder.with_extension(LOCK)) {
            let _ = fs::remove_dir_all(&folder);
        }
    }
}

/// Whether the launch whose lock is `lock` runs. A lock that opens is held by no launch: a
/// machine that stopped short left it, and closing it here deletes it. One that cannot be read
/// for another reason is left as a running launch's.
fn runs(lock: &Path) -> bool {
    let opened = OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARED_WITH_ALL)
        .custom_flags(DELETE_ON_CLOSE)
        .open(lock);
    match opened {
        Ok(_) => false,
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{Launch, sweep};

    /// A place of the case's own under the temporary folder, removed when it ends.
    struct Place(PathBuf);

    impl Place {
        fn new(case: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "pamba-windows-folder-{case}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// What an engine leaves in its folder.
    fn fill(folder: &std::path::Path) {
        fs::create_dir_all(folder.join("EBWebView")).unwrap();
        fs::write(folder.join("EBWebView").join("Local State"), "{}").unwrap();
    }

    #[test]
    fn two_launches_take_folders_of_their_own() {
        let place = Place::new("two");
        let first = Launch::take(&place.0).unwrap();
        let second = Launch::take(&place.0).unwrap();
        assert_ne!(first.folder(), second.folder());
        assert!(first.folder().with_extension("lock").is_file());
        assert!(second.folder().with_extension("lock").is_file());
    }

    #[test]
    fn a_running_launch_s_folder_is_kept() {
        let place = Place::new("running");
        let running = Launch::take(&place.0).unwrap();
        fill(running.folder());
        sweep(&place.0);
        assert!(
            running
                .folder()
                .join("EBWebView")
                .join("Local State")
                .is_file()
        );
    }

    #[test]
    fn an_ended_launch_leaves_no_lock_and_its_folder_is_removed() {
        let place = Place::new("ended");
        let ended = Launch::take(&place.0).unwrap();
        let folder = ended.folder().to_owned();
        fill(&folder);
        drop(ended);
        assert!(
            !folder.with_extension("lock").exists(),
            "the lock outlived its launch"
        );
        sweep(&place.0);
        assert!(!folder.exists(), "the folder of a launch that ended stayed");
    }

    #[test]
    fn a_lock_no_launch_holds_frees_its_folder() {
        let place = Place::new("stale");
        let folder = place.0.join("7-0-0");
        fill(&folder);
        fs::write(folder.with_extension("lock"), "").unwrap();
        sweep(&place.0);
        assert!(
            !folder.exists(),
            "the folder of a lock no launch holds stayed"
        );
        assert!(
            !folder.with_extension("lock").exists(),
            "a lock no launch holds stayed"
        );
    }

    #[test]
    fn an_ending_launch_removes_its_own_folder() {
        let place = Place::new("end");
        let launch = Launch::take(&place.0).unwrap();
        fill(launch.folder());
        launch.end();
        assert!(!launch.folder().exists());
    }
}
