//! An element that attaches the files dropped on it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use crate::logic::{Attachment, Unattached};
use pamba_host::files;
use windows_reactor::{
    Border, Callback, Component, ComponentContext, DragDropAction, DragDropOperation,
    DragDropPolicy, DroppedData, DroppedKept, IntoPayloadCallback, View, ViewContext,
};

use crate::windows::WindowThread;
use crate::windows::paste::{self, Attached};

/// `child`, with files dragged over it shown Windows' copy sign and `caption`, and the files
/// dropped on it attached and told to `dropped`.
///
/// A file from Explorer is attached where it stands, nothing of it read. A file with no path of its
/// own, as a browser or a mail program drags one, is read into `folder` while the drop is held
/// open, since its source keeps it only for the drop, and named as it was, or the first free name
/// after it with a number, made one Windows takes; the copy is the program's to remove when the
/// draft is sent or discarded.
/// `folder` is made where it is not, and kept to her as
/// [`keep_to_her`](pamba_host::files::keep_to_her) keeps a folder. Words dragged over it are
/// refused. It takes a drag only where `child` takes the pointer: an element with no background
/// takes it over its content alone, so an area meant to take a drop across its whole room is given
/// one. `dropped` is told once each file's standing is read, off the window's thread.
pub fn dropping(
    child: impl Into<View>,
    caption: impl Into<String>,
    folder: impl Into<PathBuf>,
    dropped: impl IntoPayloadCallback<Attached>,
) -> Dropping {
    Dropping {
        child: child.into(),
        caption: caption.into(),
        folder: folder.into(),
        dropped: dropped.into_payload_callback(),
    }
}

/// What [`dropping`] gives: an element that attaches the files dropped on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dropping {
    child: View,
    caption: String,
    folder: PathBuf,
    dropped: Callback<Attached>,
}

impl From<Dropping> for View {
    fn from(dropping: Dropping) -> Self {
        View::component::<Heard>(dropping)
    }
}

/// Where an element's drops are told, and where a file with no path of its own is copied.
#[derive(Clone, Debug, PartialEq)]
struct Dropper {
    folder: PathBuf,
    told: Callback<Attached>,
}

thread_local! {
    static NUMBERED: Cell<u64> = const { Cell::new(0) };
    /// Each element drawn, by its number.
    static DROPPERS: RefCell<HashMap<u64, Dropper>> = RefCell::new(HashMap::new());
}

/// The element as drawn.
struct Heard {
    number: u64,
}

impl Drop for Heard {
    fn drop(&mut self) {
        let gone = DROPPERS.with_borrow_mut(|droppers| droppers.remove(&self.number));
        drop(gone);
    }
}

impl Component for Heard {
    type Input = Dropping;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = NUMBERED.get();
        NUMBERED.set(number.wrapping_add(1));
        Self { number }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let dropper = Dropper {
            folder: input.folder.clone(),
            told: input.dropped.clone(),
        };
        let number = self.number;
        // Once the drawing stands; again whenever the program gives another folder or callback.
        // The folder is made here, since a copy is written into it while the drop is held open.
        context.use_effect("pamba-windows: a drop heard", dropper.clone(), move || {
            if fs::create_dir_all(&dropper.folder).is_ok() {
                let _ = files::keep_to_her(&dropper.folder);
            }
            DROPPERS.with_borrow_mut(|droppers| droppers.insert(number, dropper));
            None
        });
        Border::new()
            .drop_policy(
                DragDropPolicy::new().storage_items(
                    DragDropAction::new(DragDropOperation::Copy)
                        .caption(input.caption.clone())
                        .pathless_into(input.folder.clone()),
                ),
            )
            .on_drop(move |data: DroppedData| dropped(number, data))
            .content(input.child.clone())
            .into()
    }
}

/// A drop on the element numbered `number`: each file's standing read off the window's thread, and
/// told.
fn dropped(number: u64, data: DroppedData) {
    let DroppedData::StorageItems(items) = data else {
        return;
    };
    let Some(folder) = DROPPERS
        .with_borrow(|droppers| droppers.get(&number).map(|dropper| dropper.folder.clone()))
    else {
        return;
    };
    let items: Vec<(String, String, DroppedKept)> = items
        .into_iter()
        .map(|item| (item.name, item.path, item.kept))
        .collect();
    let thread = WindowThread::current();
    let started = thread::Builder::new()
        .name("pamba drop".to_owned())
        .spawn(move || {
            let attached = items
                .into_iter()
                .map(|(name, path, kept)| attached(name, path, kept, &folder))
                .collect::<Attached>();
            // Where the window or the element has gone, a copy written stays the program's.
            let _ = thread.run(move |_| tell(number, attached));
        });
    if let Err(error) = started {
        tell(
            number,
            Err(Unattached::Unwritten {
                path: PathBuf::new(),
                kind: error.kind(),
            }),
        );
    }
}

/// A dropped file as attached: where it stands, or as copied into `folder`.
fn attached(
    name: String,
    path: String,
    kept: DroppedKept,
    folder: &Path,
) -> Result<Attachment, Unattached> {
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
            files::keep_to_her(folder).map_err(Unattached::Unkept)?;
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
        // Every drop here names a folder for such a file.
        DroppedKept::Pathless => Err(Unattached::Undropped { name, code: 0 }),
    }
}

fn tell(number: u64, attached: Attached) {
    let told =
        DROPPERS.with_borrow(|droppers| droppers.get(&number).map(|dropper| dropper.told.clone()));
    if let Some(told) = told {
        told.call(attached);
    }
}
