//! A door a running program answers at, and a later launch of it, or its setup, knocks on.
//!
//! A program that runs once for her account holds its door while it runs. A second launch finds
//! the door's name in a file only she reads, knocks, and hands the running program the right to
//! come to the front that her launch gave it, so the program's window comes forward where she
//! started it again. What is said at the door is the program's own: a knock carries bytes, read a
//! line at a time, and an answer.
//!
//! On Windows the door is a named pipe that she and the system alone may open, with remote
//! clients refused, under a name with 16 random bytes in it: pipe names are one namespace for
//! every account on the computer, so a name another account could guess is a door another account
//! could stand behind.

use std::io;
use std::path::Path;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::Refused;

#[cfg(windows)]
mod windows;

/// The door a running program answers at.
#[derive(Debug)]
pub struct Door {
    #[cfg(windows)]
    side: windows::Door,
    #[cfg(not(windows))]
    side: std::convert::Infallible,
}

impl Door {
    /// Makes the door, its name drawn here, and writes its name to `name_file`, which the program
    /// keeps where only she reads, as [`crate::files::keep_to_her`] keeps a folder. `identifier`
    /// begins the name.
    ///
    /// # Errors
    ///
    /// [`Refused::Platform`] with the platform's code and words where it refused the door or the
    /// file; [`Refused::Unbuilt`] off Windows.
    pub fn open(name_file: &Path, identifier: &str) -> Result<Self, Refused> {
        #[cfg(windows)]
        {
            windows::Door::open(name_file, identifier).map(|side| Self { side })
        }
        #[cfg(not(windows))]
        {
            let _ = (name_file, identifier);
            Err(Refused::Unbuilt)
        }
    }

    /// Answers each knock on a thread of its own, handing it to `on_knock` on a thread of the
    /// knock's own, so that two launches close together both find the door. The door stands until
    /// the platform refuses the next of its instances; the thread then ends with that refusal.
    pub fn serve(self, on_knock: impl Fn(Knocked) + Send + Sync + 'static) -> JoinHandle<Refused> {
        #[cfg(windows)]
        {
            self.side.serve(on_knock)
        }
        #[cfg(not(windows))]
        {
            let _ = on_knock;
            match self.side {}
        }
    }
}

/// A knock at the door, read and answered by the program.
#[derive(Debug)]
pub struct Knocked {
    #[cfg(windows)]
    side: windows::Talk,
    #[cfg(not(windows))]
    side: std::convert::Infallible,
}

impl Knocked {
    /// Reads what the knock says up to its line's end, at most `longest` bytes, within `wait`: a
    /// pipe has no half-close for the knock to say it is done.
    ///
    /// # Errors
    ///
    /// What the platform answered to the read; [`io::ErrorKind::TimedOut`] where `wait` passed.
    pub fn line(&mut self, longest: usize, wait: Duration) -> io::Result<Vec<u8>> {
        #[cfg(windows)]
        {
            self.side.line(longest, wait)
        }
        #[cfg(not(windows))]
        {
            let _ = (longest, wait);
            match self.side {}
        }
    }

    /// Answers the knock with `words`; the knock reads them to the end once this is dropped.
    ///
    /// # Errors
    ///
    /// What the platform answered to the write.
    pub fn answer(&mut self, words: &[u8]) -> io::Result<()> {
        #[cfg(windows)]
        {
            self.side.write(words)
        }
        #[cfg(not(windows))]
        {
            let _ = words;
            match self.side {}
        }
    }
}

/// Whether the knock handed the running program the right to come to the front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Foreground {
    /// It was handed.
    Handed,
    /// The door's process runs another executable than this program's, so nothing was handed: any
    /// process of hers could have made an instance of the door's pipe.
    NotThisProgram,
    /// The platform refused it.
    Refused(Refused),
}

/// A knock made at a running program's door.
#[derive(Debug)]
pub struct Knocking {
    #[cfg(windows)]
    side: windows::Talk,
    #[cfg(not(windows))]
    side: std::convert::Infallible,
    foreground: Foreground,
}

impl Knocking {
    /// Whether the right to come to the front was handed to the program behind the door.
    #[must_use]
    pub fn foreground(&self) -> &Foreground {
        &self.foreground
    }

    /// Says `words` at the door.
    ///
    /// # Errors
    ///
    /// What the platform answered to the write.
    pub fn say(&mut self, words: &[u8]) -> io::Result<()> {
        #[cfg(windows)]
        {
            self.side.write(words)
        }
        #[cfg(not(windows))]
        {
            let _ = words;
            match self.side {}
        }
    }

    /// Reads the door's answer to its end, at most `longest` bytes, within `wait`.
    ///
    /// # Errors
    ///
    /// What the platform answered to the read; [`io::ErrorKind::TimedOut`] where `wait` passed.
    pub fn answer(&mut self, longest: usize, wait: Duration) -> io::Result<Vec<u8>> {
        #[cfg(windows)]
        {
            self.side.read_to_end(longest, wait)
        }
        #[cfg(not(windows))]
        {
            let _ = (longest, wait);
            match self.side {}
        }
    }
}

/// A secret of the program's own, kept in `file` from one run to the next: 16 bytes from the
/// platform's generator as 32 hexadecimal digits, drawn and written the first time it is asked
/// for. The program keeps `file` where only she reads, as [`crate::files::keep_to_her`] keeps a
/// folder. What the program hands to the platform to be handed back later, as a link that starts
/// it, carries the secret, so that the program knows its own from what anybody else wrote.
///
/// # Errors
///
/// [`Refused::Platform`] with the platform's code and words; [`Refused::Unbuilt`] off Windows.
pub fn secret(file: &Path) -> Result<String, Refused> {
    #[cfg(windows)]
    {
        windows::secret(file)
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        Err(Refused::Unbuilt)
    }
}

/// Why a knock was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unknocked {
    /// No door was found free within the wait: its program may still be starting, or closing.
    Unanswered,
    /// The platform refused the reading of the door's name or the opening of the door.
    Unreached(Refused),
}

/// Knocks at the door whose name `name_file` holds, waiting up to `within` for the file and a free
/// instance of the door, and hands the door's process the right to come to the front where it runs
/// this program's executable.
///
/// # Errors
///
/// [`Unknocked::Unanswered`] where no door was free within the wait; [`Unknocked::Unreached`]
/// where the platform refused, or off Windows.
pub fn knock(name_file: &Path, within: Duration) -> Result<Knocking, Unknocked> {
    #[cfg(windows)]
    {
        windows::knock(name_file, within).map(|(side, foreground)| Knocking { side, foreground })
    }
    #[cfg(not(windows))]
    {
        let _ = (name_file, within);
        Err(Unknocked::Unreached(Refused::Unbuilt))
    }
}
