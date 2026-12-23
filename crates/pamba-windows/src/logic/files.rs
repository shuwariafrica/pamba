//! A file she chooses to save to or to open, as a program asks for one and hears of it: what a
//! platform's layer shows in its own dialog for choosing a file.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// A kind of file she may choose, by the words it is offered under and the extensions its names
/// end in, each without its dot.
///
/// ```
/// use pamba_windows::logic::FileType;
///
/// let csv = FileType::new("Comma-separated values", ["csv"]);
/// assert_eq!(csv.extensions(), ["csv"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileType {
    label: String,
    extensions: Vec<String>,
}

impl FileType {
    /// Files whose names end in one of `extensions`, offered as `label`. A leading dot is taken
    /// off each extension.
    #[must_use]
    pub fn new(
        label: impl Into<String>,
        extensions: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            label: label.into(),
            extensions: extensions
                .into_iter()
                .map(|extension| {
                    let extension: String = extension.into();
                    extension
                        .strip_prefix('.')
                        .map_or(extension.clone(), str::to_owned)
                })
                .collect(),
        }
    }

    /// The words the kind is offered under.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The extensions its names end in, without their dots.
    #[must_use]
    pub fn extensions(&self) -> &[String] {
        &self.extensions
    }
}

/// A file to save to that she chooses: the name she is offered, and the kinds of file she may
/// save as, the first of them chosen when the dialog opens.
///
/// A name she gives without an extension takes the first kind's first one. A file she chooses
/// that is already there is hers to confirm replacing before it is chosen.
///
/// ```
/// use pamba_windows::logic::{FileType, Save};
///
/// let save = Save::new("Journal 2026-12.csv")
///     .file_type(FileType::new("Comma-separated values", ["csv"]));
/// assert_eq!(save.name(), "Journal 2026-12.csv");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    name: String,
    types: Vec<FileType>,
}

impl Save {
    /// Offers her `name`, with any kind of file.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            types: Vec::new(),
        }
    }

    /// Offers `kind` among the kinds she may save as, after those given before.
    #[must_use]
    pub fn file_type(mut self, kind: FileType) -> Self {
        self.types.push(kind);
        self
    }

    /// The name she is offered.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The kinds she may save as, in the order offered.
    #[must_use]
    pub fn types(&self) -> &[FileType] {
        &self.types
    }
}

/// A file to open that she chooses, read whole where it is no larger than `most` bytes.
///
/// ```
/// use pamba_windows::logic::{FileType, Open};
///
/// let open = Open::new(10 * 1024 * 1024).file_type(FileType::new("PDF", ["pdf"]));
/// assert_eq!(open.most(), 10_485_760);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    most: u64,
    types: Vec<FileType>,
}

impl Open {
    /// Any kind of file, read where it is no larger than `most` bytes.
    #[must_use]
    pub fn new(most: u64) -> Self {
        Self {
            most,
            types: Vec::new(),
        }
    }

    /// Offers `kind` among the kinds she may open, after those given before; once one is given,
    /// she is shown only the files of the kinds offered.
    #[must_use]
    pub fn file_type(mut self, kind: FileType) -> Self {
        self.types.push(kind);
        self
    }

    /// The most bytes a file she chooses may hold.
    #[must_use]
    pub fn most(&self) -> u64 {
        self.most
    }

    /// The kinds she may open, in the order offered.
    #[must_use]
    pub fn types(&self) -> &[FileType] {
        &self.types
    }
}

/// A file she chose to open, read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// Where the file is.
    pub path: PathBuf,
    /// What it holds.
    pub bytes: Vec<u8>,
}

/// Why no file was chosen: the dialog was not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unchosen {
    /// No window of the program stands to show the dialog over.
    NoWindow,
    /// A dialog for choosing a file stands open over the window already.
    Open,
    /// The platform refused to show the dialog, with its code.
    Refused(i32),
}

impl fmt::Display for Unchosen {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindow => formatter.write_str("no window stands to choose a file over"),
            Self::Open => formatter.write_str("a dialog for choosing a file is open already"),
            Self::Refused(code) => {
                write!(
                    formatter,
                    "the dialog for choosing a file was refused (0x{code:08X})"
                )
            }
        }
    }
}

impl Error for Unchosen {}

/// Why no file was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unopened {
    /// The dialog was not shown.
    Unchosen(Unchosen),
    /// The file she chose holds more than the most asked for, and was not read.
    TooLarge {
        /// Where the file is.
        path: PathBuf,
        /// The most bytes asked for.
        most: u64,
    },
    /// The file she chose could not be read.
    Unread {
        /// Where the file is.
        path: PathBuf,
        /// Why, as the platform said.
        kind: io::ErrorKind,
    },
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unchosen(unchosen) => unchosen.fmt(formatter),
            Self::TooLarge { path, most } => write!(
                formatter,
                "{} holds more than the {most} bytes asked for",
                path.display()
            ),
            Self::Unread { path, kind } => {
                write!(formatter, "{} could not be read: {kind}", path.display())
            }
        }
    }
}

impl Error for Unopened {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unchosen(unchosen) => Some(unchosen),
            Self::TooLarge { .. } | Self::Unread { .. } => None,
        }
    }
}

impl From<Unchosen> for Unopened {
    fn from(unchosen: Unchosen) -> Self {
        Self::Unchosen(unchosen)
    }
}

#[cfg(test)]
mod tests {
    use super::FileType;

    #[test]
    fn an_extension_given_with_its_dot_is_kept_without_it() {
        let kind = FileType::new("Text", [".txt", "csv"]);
        assert_eq!(kind.extensions(), ["txt", "csv"]);
    }
}
