//! What comes to a view from outside the program: files and words dropped on it from another
//! program, and the same pasted while the keyboard stands in it.
//!
//! A file from Explorer is told where it stands, nothing of it read. A file with no path of its
//! own, as a browser or a mail program drags one, and a picture pasted from the clipboard, are
//! written into a folder of the program's own among her temporary files, kept to her alone, and
//! told by their paths there. That folder goes when the program ends.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;

use pamba_host::files;
use windows_reactor::{
    Border, Callback, Component, ComponentContext, DragDropAction, DragDropOperation,
    DragDropPolicy, DroppedData, DroppedKept, KeyEventInfo, RoutedCallback, View, ViewContext,
};

use crate::logic::Unattached;
use crate::windows::paste::{self, Attached, Paster};
use crate::windows::{WindowThread, clipboard, xaml};

/// The most letters of words taken from outside at once: more is no words a person pasted.
const MOST_TEXT: usize = 4 * 1024 * 1024;

/// Windows' numbers of the keys that paste: V with Control, Insert with Shift.
const V: u32 = 0x56;
const INSERT: u32 = 0x2D;

/// The name a pasted picture's file takes, before `.png` and a number where it is taken.
const PICTURE: &str = "picture";

/// A view that takes what comes from outside.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Taking {
    child: View,
    files: Option<Callback<Vec<PathBuf>>>,
    text: Option<Callback<String>>,
}

/// `child`, taking files where `files` says what is done with them, and words where `text`
/// does.
pub(crate) fn taking(
    child: View,
    files: Option<Rc<dyn Fn(Vec<PathBuf>)>>,
    text: Option<Rc<dyn Fn(String)>>,
) -> View {
    View::component::<Heard>(Taking {
        child,
        files: files.map(|files| Callback::new(move |paths| files(paths))),
        text: text.map(|text| Callback::new(move |words| text(words))),
    })
}

thread_local! {
    static NUMBERED: Cell<u64> = const { Cell::new(0) };
    /// Each view drawn that takes from outside, by its number: what it does with files and
    /// with words.
    static TAKERS: RefCell<HashMap<u64, Taking>> = RefCell::new(HashMap::new());
    /// The folder of the program's own for what comes with no path, once made.
    static FOLDER: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// The folder of the program's own that a file with no path and a pasted picture are written
/// into: made at its first asking, among her temporary files, and kept to her.
fn folder() -> PathBuf {
    FOLDER.with_borrow_mut(|held| {
        held.get_or_insert_with(|| {
            let program = std::env::current_exe()
                .ok()
                .and_then(|program| program.file_stem().map(std::ffi::OsStr::to_os_string))
                .unwrap_or_else(|| "program".into());
            let mut name = program;
            name.push(format!("-{}", std::process::id()));
            let folder = std::env::temp_dir().join(name);
            if std::fs::create_dir_all(&folder).is_ok() {
                let _ = files::keep_to_her(&folder);
            }
            folder
        })
        .clone()
    })
}

/// The window has gone: what was written for it goes too.
pub(crate) fn gone() {
    if let Some(folder) = FOLDER.take() {
        let _ = std::fs::remove_dir_all(folder);
    }
    TAKERS.with_borrow_mut(HashMap::clear);
}

/// The view as drawn.
struct Heard {
    number: u64,
    tag: Rc<str>,
}

impl Drop for Heard {
    fn drop(&mut self) {
        xaml::pasting::forget(&self.tag);
        let gone = TAKERS.with_borrow_mut(|takers| takers.remove(&self.number));
        drop(gone);
    }
}

impl Component for Heard {
    type Input = Taking;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = NUMBERED.get();
        NUMBERED.set(number.wrapping_add(1));
        Self {
            number,
            tag: Rc::from(format!("pamba-windows-outside-{number}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (number, tag) = (self.number, Rc::clone(&self.tag));
        let taker = input.clone();
        // Once the drawing stands, and again whenever the program says otherwise what is done.
        context.use_effect(
            "pamba-windows: what comes from outside",
            (input.files.clone(), input.text.clone()),
            move || {
                // A paste of files or of a picture into a field inside is taken from the field.
                if taker.files.is_some() {
                    xaml::pasting::hear(
                        tag,
                        Paster {
                            folder: folder(),
                            picture: PICTURE.to_owned(),
                            told: Callback::new(move |attached| told(number, attached)),
                        },
                    );
                }
                TAKERS.with_borrow_mut(|takers| takers.insert(number, taker));
                None
            },
        );
        let mut policy = DragDropPolicy::new();
        if input.files.is_some() {
            policy = policy.storage_items(
                DragDropAction::new(DragDropOperation::Copy).pathless_into(folder()),
            );
        }
        if input.text.is_some() {
            policy = policy.text(DragDropAction::new(DragDropOperation::Copy));
        }
        let tag = Rc::clone(&self.tag);
        Border::new()
            .automation_id(&*self.tag)
            .drop_policy(policy)
            .on_drop(move |data: DroppedData| dropped(number, data))
            .on_preview_key_down(RoutedCallback::new(move |key: KeyEventInfo| {
                pasted_by_key(number, &tag, &key)
            }))
            .content(input.child.clone())
            .into()
    }
}

/// What the view numbered `number` does with files and with words, where it still stands.
fn taker(number: u64) -> Option<Taking> {
    TAKERS.with_borrow(|takers| takers.get(&number).cloned())
}

/// Tells the view numbered `number` of files that came, or the window's log why none did.
fn told(number: u64, attached: Attached) {
    match attached {
        Ok(attached) => {
            let paths: Vec<PathBuf> = attached
                .iter()
                .map(|file| file.kept().path().to_owned())
                .collect();
            if let Some(files) = taker(number).and_then(|taker| taker.files)
                && !paths.is_empty()
            {
                files.call(paths);
            }
        }
        Err(unattached) => crate::windows::told::now(crate::windows::Told::Unwritten(
            crate::windows::told::Unwritten {
                what: "what was dropped or pasted",
                code: 0,
                message: unattached.to_string(),
            },
        )),
    }
}

/// A drop on the view numbered `number`: words are told as they are, and each file's standing
/// is read off the window's thread before the files are told.
fn dropped(number: u64, data: DroppedData) {
    let items = match data {
        DroppedData::StorageItems(items) => items,
        DroppedData::Text(mut words) => {
            if let Some(text) = taker(number).and_then(|taker| taker.text) {
                cut(&mut words);
                text.call(words);
            }
            return;
        }
        DroppedData::Unsupported => return,
    };
    let folder = folder();
    let thread = WindowThread::current();
    let started = thread::Builder::new()
        .name("pamba drop".to_owned())
        .spawn(move || {
            let attached = items
                .into_iter()
                .map(|item| attached(item.name, item.path, item.kept, &folder))
                .collect::<Attached>();
            // Where the window or the view has gone, a copy written stays until the program ends.
            let _ = thread.run(move |_| told(number, attached));
        });
    if let Err(error) = started {
        told(
            number,
            Err(Unattached::Unwritten {
                path: PathBuf::new(),
                kind: error.kind(),
            }),
        );
    }
}

/// A dropped file as it is told: where it stands, or as copied into `folder`.
fn attached(
    name: String,
    path: String,
    kept: DroppedKept,
    folder: &Path,
) -> Result<crate::logic::Attachment, Unattached> {
    use crate::logic::Attachment;
    let unread = |path: PathBuf, error: std::io::Error| Unattached::Unread {
        path,
        kind: error.kind(),
    };
    match kept {
        DroppedKept::Own => {
            let path = PathBuf::from(path);
            Attachment::of_file(path.clone()).map_err(|error| unread(path, error))
        }
        DroppedKept::Copied => {
            let path =
                paste::named_in(folder, &name, Path::new(&path)).map_err(|(path, error)| {
                    Unattached::Unwritten {
                        path,
                        kind: error.kind(),
                    }
                })?;
            Attachment::named(name, path.clone()).map_err(|error| unread(path, error))
        }
        DroppedKept::Uncopied(code) => Err(Unattached::Undropped { name, code }),
        DroppedKept::Pathless => Err(Unattached::Undropped { name, code: 0 }),
    }
}

/// `words` cut to the most taken at once, at a letter's edge.
fn cut(words: &mut String) {
    if words.len() > MOST_TEXT {
        let mut at = MOST_TEXT;
        while !words.is_char_boundary(at) {
            at -= 1;
        }
        words.truncate(at);
    }
}

/// A key going down inside the view numbered `number`: where it is the key that pastes and the
/// keyboard stands on no field of its own, what the clipboard holds is taken as a drop of it
/// would be. A field takes its own paste, of words into itself and of files through its own
/// asking, so the key is left to it.
fn pasted_by_key(number: u64, tag: &str, key: &KeyEventInfo) -> bool {
    use windows_reactor::InputModifiers as Held;
    let held = |which| key.modifiers.contains(which);
    let pastes = (key.key.0 == V && held(Held::CONTROL) && !held(Held::SHIFT) && !held(Held::ALT))
        || (key.key.0 == INSERT && held(Held::SHIFT) && !held(Held::CONTROL) && !held(Held::ALT));
    if !pastes || key.status.was_down || xaml::pasting::in_a_field() {
        return false;
    }
    let Some(taker) = taker(number) else {
        return false;
    };
    if taker.files.is_some()
        && let Some(pastable) = clipboard::pastable()
    {
        paste::paste(
            tag,
            pastable,
            &Paster {
                folder: folder(),
                picture: PICTURE.to_owned(),
                told: Callback::new(move |attached| told(number, attached)),
            },
        );
        return true;
    }
    if let Some(text) = taker.text
        && let Some(mut words) = clipboard::words()
    {
        cut(&mut words);
        text.call(words);
        return true;
    }
    false
}
