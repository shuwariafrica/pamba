//! A box that attaches the files or the picture pasted into it.

use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;

use crate::logic::{Attachment, Unattached};
use pamba_host::files;
use windows_reactor::{
    Border, Callback, Component, ComponentContext, IntoPayloadCallback, View, ViewContext,
};

use crate::windows::clipboard::{self, Pastable, Taken};
use crate::windows::{WindowThread, beside, xaml};

/// What a paste or a drop attaches, or why it attached nothing.
pub type Attached = Result<Vec<Attachment>, Unattached>;

/// `child`, a text box, with a paste of files or of a picture into it attached rather than
/// pasted as words, and told to `pasted`: Ctrl+V, Shift+Insert and the box's own Paste alike.
///
/// Files a copy in Explorer left on the clipboard are attached where they stand, nothing of them
/// read. A picture is written into `folder` as PNG, as the clipboard holds it or from its bitmap,
/// and attached under `picture_name` with `.png` after it; the file takes that name, or the first
/// free one after it with a number, and is the program's to remove when the draft is sent or
/// discarded. `folder` is made where it is not, and kept to her as
/// [`keep_to_her`](pamba_host::files::keep_to_her) keeps a folder. Words paste into the box as
/// before. The clipboard is read on the window's thread and its picture written off it, so
/// `pasted` is told a moment after the paste.
pub fn pasting(
    child: impl Into<View>,
    folder: impl Into<PathBuf>,
    picture_name: impl Into<String>,
    pasted: impl IntoPayloadCallback<Attached>,
) -> Pasting {
    Pasting {
        child: child.into(),
        folder: folder.into(),
        picture: picture_name.into(),
        pasted: pasted.into_payload_callback(),
    }
}

/// What [`pasting`] gives: a text box that attaches the files or picture pasted into it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pasting {
    child: View,
    folder: PathBuf,
    picture: String,
    pasted: Callback<Attached>,
}

impl From<Pasting> for View {
    fn from(pasting: Pasting) -> Self {
        View::component::<Heard>(pasting)
    }
}

/// Where a box's paste is told, and what a picture pasted into it is written as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Paster {
    pub(crate) folder: PathBuf,
    pub(crate) picture: String,
    pub(crate) told: Callback<Attached>,
}

thread_local! {
    static HEARD: Cell<u64> = const { Cell::new(0) };
}

/// The box as drawn: a border the layer finds by its own tag.
struct Heard {
    tag: Rc<str>,
}

impl Drop for Heard {
    fn drop(&mut self) {
        xaml::pasting::forget(&self.tag);
    }
}

impl Component for Heard {
    type Input = Pasting;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = HEARD.get();
        HEARD.set(number.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-paste-{number}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let paster = Paster {
            folder: input.folder.clone(),
            picture: input.picture.clone(),
            told: input.pasted.clone(),
        };
        let tag = Rc::clone(&self.tag);
        // Once the drawing stands; again whenever the program gives another folder, name or
        // callback.
        context.use_effect("pamba-windows: a paste heard", paster.clone(), move || {
            xaml::pasting::hear(tag, paster);
            None
        });
        Border::new()
            .automation_id(&*self.tag)
            .content(input.child.clone())
            .into()
    }
}

/// Reads what the clipboard holds of `pastable` for the box tagged `tag`, and tells its paster what
/// was attached once the files' standing is read or the picture written, off the window's thread.
pub(crate) fn paste(tag: &str, pastable: Pastable, paster: &Paster) {
    let window = beside::window().unwrap_or(std::ptr::null_mut());
    let taken = match clipboard::take(window, pastable) {
        Ok(taken) => taken,
        Err(unattached) => {
            paster.told.call(Err(unattached));
            return;
        }
    };
    let (folder, picture, tag) = (
        paster.folder.clone(),
        paster.picture.clone(),
        tag.to_owned(),
    );
    let unstarted = folder.clone();
    let thread = WindowThread::current();
    let started = thread::Builder::new()
        .name("pamba paste".to_owned())
        .spawn(move || {
            let attachments = attached(taken, &folder, &picture);
            // Where the window or the box has gone, what was written stays the program's.
            let _ = thread.run(move |_| xaml::pasting::tell(&tag, attachments));
        });
    if let Err(error) = started {
        paster.told.call(Err(Unattached::Unwritten {
            path: unstarted,
            kind: error.kind(),
        }));
    }
}

/// What `taken` attaches: each file where it stands, or the picture written into `folder`.
fn attached(taken: Taken, folder: &Path, picture: &str) -> Attached {
    if let Taken::Files(paths) = taken {
        return paths
            .into_iter()
            .map(|path| {
                Attachment::of_file(path.clone()).map_err(|error| Unattached::Unread {
                    path,
                    kind: error.kind(),
                })
            })
            .collect();
    }
    let png = clipboard::png_of(taken).ok_or(Unattached::Unpictured)?;
    let name = format!("{picture}.png");
    let path = written(folder, &name, &png)?;
    Attachment::named(name, path.clone())
        .map(|attachment| vec![attachment])
        .map_err(|error| Unattached::Unread {
            path,
            kind: error.kind(),
        })
}

/// The most files of one name a folder is looked through for a free one.
const MOST_NAMED: u32 = 1_000;

/// Writes `png` into `folder`, made and kept to her, under the first free file name `name` gives.
fn written(folder: &Path, name: &str, png: &[u8]) -> Result<PathBuf, Unattached> {
    let unwritten = |path: &Path, error: &io::Error| Unattached::Unwritten {
        path: path.to_owned(),
        kind: error.kind(),
    };
    fs::create_dir_all(folder).map_err(|error| unwritten(folder, &error))?;
    files::keep_to_her(folder).map_err(Unattached::Unkept)?;
    in_free_name(folder, name, |path| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        if let Err(error) = file.write_all(png).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(error);
        }
        Ok(())
    })
    .map_err(|(path, error)| unwritten(&path, &error))
}

/// Gives the file at `from`, in `folder`, the first free file name `name` gives, never replacing
/// a file that stands under it: a file dropped with no path of its own, read into a numbered file.
pub(crate) fn named_in(
    folder: &Path,
    name: &str,
    from: &Path,
) -> Result<PathBuf, (PathBuf, io::Error)> {
    let named = in_free_name(folder, name, |path| fs::hard_link(from, path))?;
    let _ = fs::remove_file(from);
    Ok(named)
}

/// Makes a file of `folder` by `make` under the first of the names `name` gives that `make` does
/// not find taken; gives its path, or the last path tried with why it was not made.
fn in_free_name(
    folder: &Path,
    name: &str,
    mut make: impl FnMut(&Path) -> io::Result<()>,
) -> Result<PathBuf, (PathBuf, io::Error)> {
    let (stem, extension) = split(name);
    let mut last = (
        folder.to_owned(),
        io::Error::from(io::ErrorKind::AlreadyExists),
    );
    for number in 1..=MOST_NAMED {
        let path = folder.join(file_name(&stem, extension.as_deref(), number));
        match make(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => last = (path, error),
            Err(error) => return Err((path, error)),
        }
    }
    Err(last)
}

/// `name` as Windows takes it, split at its last dot into the part a number follows and its
/// extension, where it has one.
fn split(name: &str) -> (String, Option<String>) {
    let taken = stem_of(name);
    match taken.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => {
            (stem.to_owned(), Some(extension.to_owned()))
        }
        _ => (taken, None),
    }
}

/// The file name `stem` and `extension` give the `number`th time: `stem.png`, then
/// `stem (2).png` and on.
fn file_name(stem: &str, extension: Option<&str>, number: u32) -> String {
    let numbered = if number == 1 {
        stem.to_owned()
    } else {
        format!("{stem} ({number})")
    };
    match extension {
        Some(extension) => format!("{numbered}.{extension}"),
        None => numbered,
    }
}

/// `picture` as Windows takes a file's name: each character it refuses in one made `_`, the dots
/// and spaces it drops from a name's end dropped, and a device's name, which no file may take,
/// given `_` after it.
fn stem_of(picture: &str) -> String {
    let mut stem: String = picture
        .chars()
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    stem.truncate(stem.trim_end_matches(['.', ' ']).len());
    if stem.is_empty() {
        stem.push('_');
    }
    // Windows reads a device's name in the part before the first dot, spaces after it dropped.
    let first = stem.split('.').next().unwrap_or_default();
    let device = first.trim_end();
    let devices = ["CON", "PRN", "AUX", "NUL"];
    let numbered = ["COM", "LPT"];
    let is_device = devices.iter().any(|name| device.eq_ignore_ascii_case(name))
        || numbered.iter().any(|name| {
            device.len() == 4
                && device
                    .get(..3)
                    .is_some_and(|start| start.eq_ignore_ascii_case(name))
                && device
                    .get(3..)
                    .is_some_and(|digit| digit.chars().all(|digit| digit.is_ascii_digit()))
        });
    if is_device {
        stem.insert(first.len(), '_');
    }
    stem
}

#[cfg(test)]
mod tests {
    use super::{file_name, split, stem_of};

    #[test]
    fn a_file_takes_its_name_then_the_next_free_number() {
        assert_eq!(
            file_name("Pasted picture", Some("png"), 1),
            "Pasted picture.png"
        );
        assert_eq!(
            file_name("Pasted picture", Some("png"), 2),
            "Pasted picture (2).png"
        );
        assert_eq!(file_name("README", None, 3), "README (3)");
    }

    #[test]
    fn a_name_is_numbered_before_its_extension_and_never_leaves_its_folder() {
        let split_as =
            |stem: &str, extension: Option<&str>| (stem.to_owned(), extension.map(str::to_owned));
        assert_eq!(split("picture.png"), split_as("picture", Some("png")));
        assert_eq!(split("archive.tar.gz"), split_as("archive.tar", Some("gz")));
        assert_eq!(split(".profile"), split_as(".profile", None));
        assert_eq!(
            split("..\\..\\evil.exe"),
            split_as(".._.._evil", Some("exe"))
        );
        assert_eq!(split("COM1.txt"), split_as("COM1_", Some("txt")));
    }

    #[test]
    fn a_picture_name_windows_refuses_is_made_one_it_takes() {
        assert_eq!(stem_of("Receipt: 12/3"), "Receipt_ 12_3");
        assert_eq!(stem_of("note. "), "note");
        assert_eq!(stem_of("..."), "_");
        assert_eq!(stem_of("con"), "con_");
        assert_eq!(stem_of("COM1.txt"), "COM1_.txt");
        assert_eq!(stem_of("Command"), "Command");
    }
}
