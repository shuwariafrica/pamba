use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use pamba_host::Refused;
use pamba_host::files::{self, Identity};

use crate::logic::{Format, Unchosen};

/// A media type, as a channel takes it: `image/png`, `application/pdf`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Media(Cow<'static, str>);

/// The type of a name with no extension this layer knows.
const BYTES: &str = "application/octet-stream";

/// Each extension this layer knows, in lower case, with its type as IANA registers it.
const BY_EXTENSION: [(&str, &str); 25] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("heic", "image/heic"),
    ("pdf", "application/pdf"),
    ("ogg", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
    ("amr", "audio/amr"),
    ("wav", "audio/wav"),
    ("mp4", "video/mp4"),
    ("3gp", "video/3gpp"),
    ("mov", "video/quicktime"),
    ("txt", "text/plain"),
    ("csv", "text/csv"),
    ("doc", "application/msword"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("xls", "application/vnd.ms-excel"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("ppt", "application/vnd.ms-powerpoint"),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
];

impl Media {
    /// The type a file's name gives by its extension, in any case; `application/octet-stream`
    /// for a name with none this layer knows.
    #[must_use]
    pub fn of_name(name: &str) -> Self {
        let kind = Path::new(name)
            .extension()
            .and_then(|extension| extension.to_str())
            .and_then(|extension| {
                BY_EXTENSION
                    .iter()
                    .find(|(known, _)| known.eq_ignore_ascii_case(extension))
            })
            .map_or(BYTES, |&(_, kind)| kind);
        Self(Cow::Borrowed(kind))
    }

    /// The type `start`, a file's first bytes, is written in, for the kinds a channel takes: a
    /// picture, a voice note, a PDF and a video. `None` for any other start, and for one too short
    /// to tell.
    #[must_use]
    pub fn of_start(start: &[u8]) -> Option<Self> {
        let kind = match Format::of(start) {
            Some(Format::Png) => "image/png",
            Some(Format::Jpeg) => "image/jpeg",
            Some(Format::WebP) => "image/webp",
            None if start.starts_with(b"GIF87a") || start.starts_with(b"GIF89a") => "image/gif",
            None if start.starts_with(b"OggS") => "audio/ogg",
            None if start.starts_with(b"%PDF-") => "application/pdf",
            None if start.get(4..8) == Some(b"ftyp") => {
                if start.get(8..11) == Some(b"3gp") {
                    "video/3gpp"
                } else {
                    "video/mp4"
                }
            }
            None => return None,
        };
        Some(Self(Cow::Borrowed(kind)))
    }

    /// The type as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Media {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A file attached to a draft: its name as she sees it, the type its name gives, its size when it
/// was attached, and where it is kept until it is sent. No byte of the file has been read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    name: String,
    media: Media,
    size: u64,
    kept: Kept,
}

impl Attachment {
    /// The file at `path`, attached under its own name, reading nothing of it.
    ///
    /// # Errors
    ///
    /// What the platform answered to reading how the file stands; `InvalidInput` for a path
    /// with no file name.
    pub fn of_file(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Self::named(name, path)
    }

    /// The file at `path`, attached under `name`, as a picture she pasted is attached under the
    /// program's words, reading nothing of it.
    ///
    /// # Errors
    ///
    /// What the platform answered to reading how the file stands.
    pub fn named(name: impl Into<String>, path: impl Into<PathBuf>) -> io::Result<Self> {
        let (name, path) = (name.into(), path.into());
        let standing = files::standing(&path)?;
        Ok(Self {
            media: Media::of_name(&name),
            name,
            size: standing.size,
            kept: Kept {
                path,
                identity: standing.identity,
            },
        })
    }

    /// Its name as she sees it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The type its name gives, to show her.
    #[must_use]
    pub fn media(&self) -> &Media {
        &self.media
    }

    /// Its size in bytes when it was attached.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Where it is kept until it is sent, for the program to keep with the draft.
    #[must_use]
    pub fn kept(&self) -> &Kept {
        &self.kept
    }
}

/// Where an attachment is kept until it is sent: its path, and the identity it had when attached.
/// Nothing is held open meanwhile, so the file stays hers to edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    path: PathBuf,
    identity: Identity,
}

impl Kept {
    /// An attachment kept at `path` with `identity`, as a program read it back with its draft.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>, identity: Identity) -> Self {
        Self {
            path: path.into(),
            identity,
        }
    }

    /// Where the file stood when it was attached.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file's identity when it was attached.
    #[must_use]
    pub fn identity(&self) -> Identity {
        self.identity
    }

    /// Opens the file to send it, once it is the file she attached, as unchanged: shared for
    /// reading, with the type read from its first bytes where it is a kind a channel takes.
    ///
    /// # Errors
    ///
    /// [`Unkept::Gone`] where nothing stands at its path; [`Unkept::Changed`] where what stands
    /// there is another file or was written since; [`Unkept::Unread`] where the platform refused
    /// reading it.
    pub fn open(&self) -> Result<Reopened, Unkept> {
        judged(
            self.identity,
            files::standing(&self.path).map(|now| now.identity),
        )?;
        let mut file = files::open_shared(&self.path).map_err(|error| unread(&error))?;
        let mut start = [0_u8; 16];
        let read = file.read(&mut start).map_err(|error| unread(&error))?;
        file.seek(SeekFrom::Start(0))
            .map_err(|error| unread(&error))?;
        let name = self.path.file_name().map(|name| name.to_string_lossy());
        let media = start
            .get(..read)
            .and_then(Media::of_start)
            .unwrap_or_else(|| Media::of_name(name.as_deref().unwrap_or("")));
        Ok(Reopened { file, media })
    }
}

fn unread(error: &io::Error) -> Unkept {
    Unkept::Unread(error.kind())
}

/// Whether the file now at a kept path, `now`, is the one attached as `was`.
fn judged(was: Identity, now: io::Result<Identity>) -> Result<(), Unkept> {
    match now {
        Ok(now) if now == was => Ok(()),
        Ok(now) => Err(Unkept::Changed { was, now }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(Unkept::Gone),
        Err(error) => Err(Unkept::Unread(error.kind())),
    }
}

/// An attached file opened to be sent.
#[derive(Debug)]
pub struct Reopened {
    file: File,
    media: Media,
}

impl Reopened {
    /// The type of what is sent: read from its first bytes for a kind a channel takes, else the
    /// one its name gives.
    #[must_use]
    pub fn media(&self) -> &Media {
        &self.media
    }

    /// The file, at its start.
    #[must_use]
    pub fn into_file(self) -> File {
        self.file
    }
}

/// Why an attachment cannot be sent as attached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// Nothing stands at its path: it was moved, renamed or deleted.
    Gone,
    /// What stands at its path is another file, or the file was written since it was attached.
    Changed { was: Identity, now: Identity },
    /// The platform refused reading it.
    Unread(io::ErrorKind),
}

impl fmt::Display for Unkept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gone => formatter.write_str("the attached file is no longer where it was"),
            Self::Changed { .. } => {
                formatter.write_str("the attached file changed since it was attached")
            }
            Self::Unread(kind) => write!(formatter, "the attached file could not be read: {kind}"),
        }
    }
}

impl Error for Unkept {}

/// Why no file was attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unattached {
    /// The dialog was not shown.
    Unchosen(Unchosen),
    /// How a file she chose, dropped or pasted stands could not be read.
    Unread {
        /// Where the file is.
        path: PathBuf,
        /// Why, as the platform said.
        kind: io::ErrorKind,
    },
    /// The copy Pamba writes into the program's folder, of a picture she pasted or a file she
    /// dropped that has no path of its own, was not written.
    Unwritten {
        /// Where it was to be written.
        path: PathBuf,
        /// Why, as the platform said.
        kind: io::ErrorKind,
    },
    /// A file she dropped that has no path of its own, as a browser or a mail program drags one,
    /// was not copied into the program's folder, with the platform's code for why.
    Undropped {
        /// The file's name.
        name: String,
        /// The platform's code.
        code: i32,
    },
    /// The program's folder was not kept to her, so nothing was written into it.
    Unkept(Refused),
    /// Another program held the clipboard open for as long as it was asked for.
    ClipboardHeld,
    /// The platform refused to give what the clipboard holds, with its code.
    ClipboardRefused(u32),
    /// The picture on the clipboard is in a form not read: compressed, with a palette, with fewer
    /// than 24 bits a pixel, or larger than [`Picture::MOST_EDGE`](crate::logic::Picture::MOST_EDGE) or
    /// [`Picture::MOST_PIXELS`](crate::logic::Picture::MOST_PIXELS) allow.
    Unpictured,
}

impl fmt::Display for Unattached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unchosen(unchosen) => unchosen.fmt(formatter),
            Self::Unread { path, kind } => {
                write!(
                    formatter,
                    "{} could not be attached: {kind}",
                    path.display()
                )
            }
            Self::Unwritten { path, kind } => {
                write!(formatter, "{} could not be written: {kind}", path.display())
            }
            Self::Undropped { name, code } => {
                write!(formatter, "{name} could not be copied (error {code})")
            }
            Self::Unkept(refused) => {
                write!(formatter, "the folder could not be kept to her: {refused}")
            }
            Self::ClipboardHeld => formatter.write_str("another program holds the clipboard open"),
            Self::ClipboardRefused(code) => {
                write!(formatter, "the clipboard could not be read (error {code})")
            }
            Self::Unpictured => {
                formatter.write_str("the picture on the clipboard is in a form not read")
            }
        }
    }
}

impl Error for Unattached {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unchosen(unchosen) => Some(unchosen),
            Self::Unkept(refused) => Some(refused),
            Self::Unread { .. }
            | Self::Unwritten { .. }
            | Self::Undropped { .. }
            | Self::ClipboardHeld
            | Self::ClipboardRefused(_)
            | Self::Unpictured => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use pamba_host::files::Identity;

    use super::{Media, Unkept, judged};

    const WAS: Identity = Identity {
        volume: 7,
        file: 42,
        written: 1_000,
    };

    #[test]
    fn a_name_gives_its_type_by_its_extension_in_any_case() {
        assert_eq!(Media::of_name("Takings.PDF").as_str(), "application/pdf");
        assert_eq!(Media::of_name("note.opus").as_str(), "audio/ogg");
        assert_eq!(
            Media::of_name("ledger.final.xlsx").as_str(),
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        );
    }

    #[test]
    fn a_name_with_no_known_extension_is_bytes() {
        assert_eq!(
            Media::of_name("README").as_str(),
            "application/octet-stream"
        );
        assert_eq!(
            Media::of_name("archive.tar.gz").as_str(),
            "application/octet-stream"
        );
        assert_eq!(Media::of_name(".pdf").as_str(), "application/octet-stream");
    }

    #[test]
    fn a_start_gives_the_kinds_a_channel_takes() {
        let cases: [(&[u8], &str); 9] = [
            (b"\x89PNG\r\n\x1a\n", "image/png"),
            (&[0xFF, 0xD8, 0xFF, 0xE0], "image/jpeg"),
            (b"RIFF\0\0\0\0WEBPVP8 ", "image/webp"),
            (b"GIF87a", "image/gif"),
            (b"GIF89a", "image/gif"),
            (b"OggS\0\x02", "audio/ogg"),
            (b"%PDF-1.7", "application/pdf"),
            (b"\0\0\0\x18ftypmp42", "video/mp4"),
            (b"\0\0\0\x14ftyp3gp4", "video/3gpp"),
        ];
        for (start, kind) in cases {
            assert_eq!(
                Media::of_start(start).map(|media| media.0),
                Some(kind.into()),
                "{kind}"
            );
        }
    }

    #[test]
    fn a_start_of_another_kind_or_too_short_gives_none() {
        assert_eq!(Media::of_start(b"PK\x03\x04"), None);
        assert_eq!(Media::of_start(b"%PDF"), None);
        assert_eq!(
            Media::of_start(b"\0\0\0\x18ftyp"),
            Some(Media::of_name("a.mp4"))
        );
        assert_eq!(Media::of_start(b"\0\0\0\x18fty"), None);
    }

    #[test]
    fn the_same_file_unwritten_since_is_kept() {
        assert_eq!(judged(WAS, Ok(WAS)), Ok(()));
    }

    #[test]
    fn a_file_written_since_is_changed() {
        let now = Identity {
            written: 2_000,
            ..WAS
        };
        assert_eq!(judged(WAS, Ok(now)), Err(Unkept::Changed { was: WAS, now }));
    }

    #[test]
    fn another_file_at_the_path_is_changed() {
        let now = Identity { file: 43, ..WAS };
        assert_eq!(judged(WAS, Ok(now)), Err(Unkept::Changed { was: WAS, now }));
        let elsewhere = Identity { volume: 8, ..WAS };
        assert_eq!(
            judged(WAS, Ok(elsewhere)),
            Err(Unkept::Changed {
                was: WAS,
                now: elsewhere
            })
        );
    }

    #[test]
    fn nothing_at_the_path_is_gone() {
        assert_eq!(
            judged(WAS, Err(io::ErrorKind::NotFound.into())),
            Err(Unkept::Gone)
        );
    }

    #[test]
    fn a_refused_read_says_what_was_refused() {
        assert_eq!(
            judged(WAS, Err(io::ErrorKind::PermissionDenied.into())),
            Err(Unkept::Unread(io::ErrorKind::PermissionDenied))
        );
    }
}
