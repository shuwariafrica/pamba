//! A program that Windows knows by an identity of its own.
//!
//! The identity is said to Windows before the window is made, so that the window's button on the
//! taskbar, its pin and its notifications are one program's. What Windows needs to show the
//! program's name on a notification and to start the program by a link is written under her own
//! account as the program starts, so that a program only copied to a computer has it too.
//!
//! The program runs once. A later start knocks on the door the first holds, hands it the words
//! it was started with and the right to come to the front, and ends. A press on a notification
//! and a task taken at the taskbar are such starts: each starts the program by a link that
//! carries the words of what she pressed, so the same thing happens whether the program was
//! running or not.

#![allow(
    unsafe_code,
    reason = "the process's identity and the window's message are reached through Windows' C interface, and a notification through its own classes, which nothing safe beneath this crate offers"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use pamba_host::registry::{self, Value};
use windows_core::{HSTRING, PCWSTR};

use self::bindings::{ToastNotification, ToastNotificationManager, XmlDocument};
use crate::Placement;
use crate::app::Identity;
use crate::logic::known::{Start, link, started, toast};
use crate::windows::taskbar::bindings::{
    PostMessageW, SetCurrentProcessExplicitAppUserModelID, WM_APP,
};

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from Windows' own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;

/// The message the window is told by that a start has arrived for it.
pub(crate) const ARRIVED: u32 = WM_APP as u32 + 2;

/// The group every notification of a program's is shown under, so that one is taken back by
/// its tag.
const GROUP: &str = "pamba";

/// How long a later start waits for the first to answer its knock.
const ANSWER: Duration = Duration::from_secs(2);

/// How long a start waits at a door whose name stands: long enough for a door that is busy
/// with another start, short enough that a name left by a program that fell is not felt.
const KNOCK: Duration = Duration::from_millis(150);

/// How long a start waits for another made at the same moment to make the door, and how often it
/// looks.
const TURN: Duration = Duration::from_secs(2);
const AGAIN: Duration = Duration::from_millis(5);

/// The longest one word of a start, and the most words of one, taken at the door.
const LONGEST: usize = 8 * 1024;
const MOST: usize = 64;

/// The program as Windows knows it, once said.
struct Known {
    id: String,
    /// What people call it.
    name: String,
    /// Where the door's name is kept, where her account gave a folder for it.
    door: Option<PathBuf>,
    /// Where the window's standing is kept, in the same folder.
    window: Option<PathBuf>,
    /// Where the window stood at the end of the run before this one.
    stood: Option<Placement>,
    /// What every link the program writes carries, so that it knows its own: empty where her
    /// account gave no folder to keep one in, and then no link is taken.
    secret: String,
}

/// Where the window last stood in this run: written to its file at each change, a line of a
/// few numbers, so that a program that is ended from outside still opens where she left it.
static PLACED: Mutex<Option<Placement>> = Mutex::new(None);

static KNOWN: OnceLock<Known> = OnceLock::new();

/// The starts that have arrived and that the window has not yet taken, the oldest first.
static STARTS: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

/// The window that is told of a start, as a number; nought while none stands.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// How a program with an identity began.
pub(crate) enum Begun {
    /// It is the one that runs.
    First,
    /// Another runs already and was handed this start's words: this one ends.
    Handed,
}

/// The identifier the program is known by, where it has said one.
fn id() -> Option<&'static str> {
    KNOWN.get().map(|known| known.id.as_str())
}

/// The secret the program's own links carry: empty where it has none.
fn secret() -> &'static str {
    KNOWN.get().map_or("", |known| known.secret.as_str())
}

/// Says the program's identity to Windows and finds whether it runs already.
pub(crate) fn begin(identity: &Identity) -> Begun {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let folder = pamba_host::places::local_data()
        .ok()
        .map(|local| local.join(&*identity.id));
    let door = folder.as_ref().map(|folder| folder.join("door"));
    let runs = || {
        door.as_ref()
            .is_some_and(|door| door.exists() && handed(door, &given))
    };
    if runs() {
        return Begun::Handed;
    }
    // What only she may read is written only into a folder that was closed to every other
    // account: the door's name, and the secret the program's links carry.
    let kept = folder.as_ref().filter(|folder| {
        std::fs::create_dir_all(folder).is_ok() && pamba_host::files::keep_to_her(folder).is_ok()
    });
    // Two starts at one moment both find no door: one makes it while the other waits, and then
    // finds it. Held until the door stands.
    let turn = kept.and_then(|folder| turn(&folder.join("starting")));
    if turn.is_some() && runs() {
        return Begun::Handed;
    }
    let id = HSTRING::from(&*identity.id);
    // SAFETY: `id` is ended by a zero and lives across the call.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(id.as_ptr())) };
    written(identity);
    if let (Some(_), Some(door)) = (kept, &door)
        && let Ok(held) = pamba_host::door::Door::open(door, &identity.id)
    {
        // Answered for as long as the program runs: the thread ends with the process.
        drop(held.serve(knocked));
    }
    drop(turn);
    let window = folder.as_ref().map(|folder| folder.join("window"));
    let stood = window
        .as_ref()
        .and_then(|window| std::fs::read_to_string(window).ok())
        .and_then(|kept| crate::logic::known::placement(&kept));
    let _ = KNOWN.set(Known {
        id: identity.id.to_string(),
        name: identity.name.to_string(),
        door,
        window,
        stood,
        secret: kept
            .and_then(|folder| pamba_host::door::secret(&folder.join("secret")).ok())
            .unwrap_or_default(),
    });
    // A start by a notification's press or by a task carries its words in a link.
    if !given.is_empty() {
        arrived(given);
    }
    Begun::First
}

/// This start's turn to look for the door and make it, as a lock on the file at `at`, which
/// Windows lets go where a start falls: none where it did not come in time, and the start goes on
/// as if it were alone.
fn turn(at: &std::path::Path) -> Option<std::fs::File> {
    let file = std::fs::File::create(at).ok()?;
    let began = Instant::now();
    while file.try_lock().is_err() {
        if began.elapsed() > TURN {
            return None;
        }
        std::thread::sleep(AGAIN);
    }
    Some(file)
}

/// Hands `given` to the program behind the door named in `door`, where one answers.
fn handed(door: &std::path::Path, given: &[String]) -> bool {
    let Ok(mut knocking) = pamba_host::door::knock(door, KNOCK) else {
        return false;
    };
    let mut said = String::new();
    for word in given.iter().take(MOST) {
        said.push_str(&link::kept(word));
        said.push('\n');
    }
    said.push('\n');
    knocking.say(said.as_bytes()).is_ok()
        && knocking
            .answer(16, ANSWER)
            .is_ok_and(|answer| answer == b"taken")
}

/// A later start knocked: its words are read and kept for the window.
fn knocked(mut knock: pamba_host::door::Knocked) {
    let mut given = Vec::new();
    while given.len() < MOST {
        let Ok(line) = knock.line(LONGEST, ANSWER) else {
            return;
        };
        let line = String::from_utf8_lossy(&line);
        let word = line.trim_end_matches(['\r', '\n']);
        if word.is_empty() {
            break;
        }
        given.push(link::read(word));
    }
    if knock.answer(b"taken").is_ok() {
        arrived(given);
    }
}

/// Keeps a start's words for the window and tells the window, where one stands.
fn arrived(given: Vec<String>) {
    if let Ok(mut starts) = STARTS.lock() {
        starts.push(given);
    }
    let window = WINDOW.load(Ordering::Acquire);
    if window != 0 {
        // SAFETY: a message posted to a window by its number; one that has gone takes none.
        let _ = unsafe { PostMessageW(Some(window as _), ARRIVED, 0, 0) };
    }
}

/// The window stands: from now it is told of each start as it arrives, and of those that
/// arrived before it stood, and its button on the taskbar is called by the program's name.
pub(crate) fn stands(window: isize) {
    if WINDOW.swap(window, Ordering::AcqRel) == window {
        return;
    }
    if let (Some(known), Ok(program)) = (KNOWN.get(), std::env::current_exe()) {
        // Refused, the button is called by the file's name, as a program with no identity.
        let _ = pamba_host::places::name_window(window, &known.id, &program, &known.name);
    }
    let waiting = STARTS.lock().is_ok_and(|starts| !starts.is_empty());
    if waiting {
        // SAFETY: a message posted to this thread's own window.
        let _ = unsafe { PostMessageW(Some(window as _), ARRIVED, 0, 0) };
    }
}

/// The window has gone, and with it the program: its door's name is taken away, so that the
/// next start does not wait at it.
pub(crate) fn gone() {
    WINDOW.store(0, Ordering::Release);
    let Some(known) = KNOWN.get() else {
        return;
    };
    if let Some(door) = &known.door {
        let _ = std::fs::remove_file(door);
    }
}

/// Where the window stood when the program last ended, where it is known.
pub(crate) fn placement() -> Option<Placement> {
    KNOWN.get().and_then(|known| known.stood)
}

/// The window stands at `at` now.
pub(crate) fn placed(at: Placement) {
    let Ok(mut placed) = PLACED.lock() else {
        return;
    };
    if *placed != Some(at)
        && let Some(window) = KNOWN.get().and_then(|known| known.window.as_ref())
    {
        *placed = Some(at);
        let _ = std::fs::write(window, crate::logic::known::placed(at));
    }
}

/// The starts that have arrived since this was last asked, each as what it is.
pub(crate) fn taken() -> Vec<Start> {
    let Some(id) = id() else {
        return Vec::new();
    };
    let starts = STARTS
        .lock()
        .map_or_else(|_| Vec::new(), |mut starts| std::mem::take(&mut *starts));
    starts
        .into_iter()
        .map(|given| started(id, secret(), given))
        .collect()
}

/// Writes under her own account what Windows shows a notification of the program's by, and
/// what starts the program by a link.
fn written(identity: &Identity) {
    let _ = registry::write(
        &format!(r"Software\Classes\AppUserModelId\{}", identity.id),
        &[("DisplayName", Value::Text(identity.name.to_string()))],
    );
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let scheme = link::scheme(&identity.id);
    let _ = registry::write(
        &format!(r"Software\Classes\{scheme}"),
        &[
            ("", Value::Text(format!("URL:{}", identity.name))),
            ("URL Protocol", Value::Text(String::new())),
        ],
    );
    let _ = registry::write(
        &format!(r"Software\Classes\{scheme}\shell\open\command"),
        &[("", Value::Text(format!("\"{}\" \"%1\"", program.display())))],
    );
}

/// Whether the program has an identity, so that Windows shows its notifications as its own.
pub(crate) fn known() -> bool {
    id().is_some()
}

/// Has Windows show `notification` under the program's identity. Gives what Windows answered
/// where it refused.
pub(crate) fn notify(notification: &crate::Notification) -> windows_core::Result<()> {
    let Some(id) = id() else {
        return Ok(());
    };
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(toast(id, secret(), notification)))?;
    let shown = ToastNotification::CreateToastNotification(&document)?;
    shown.SetGroup(&HSTRING::from(GROUP))?;
    if let Some(tag) = &notification.tag {
        shown.SetTag(&HSTRING::from(link::tag(tag)))?;
    }
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id))?.Show(&shown)
}

/// Takes back the notifications shown under `tag`.
pub(crate) fn withdraw(tag: &str) -> windows_core::Result<()> {
    let Some(id) = id() else {
        return Ok(());
    };
    ToastNotificationManager::History()?.RemoveGroupedTagWithId(
        &HSTRING::from(link::tag(tag)),
        &HSTRING::from(GROUP),
        &HSTRING::from(id),
    )
}

/// Writes the tasks at the program's taskbar button: each as its words and what it carries.
pub(crate) fn tasks(tasks: &[(String, String)]) {
    let (Some(id), Ok(program)) = (id(), std::env::current_exe()) else {
        return;
    };
    let entries: Vec<pamba_host::places::Task> = tasks
        .iter()
        .map(|(carried, words)| pamba_host::places::Task {
            words: words.clone(),
            argument: link::of(id, link::Kind::Task, secret(), carried),
        })
        .collect();
    let _ = pamba_host::places::write_tasks(id, &program, &entries);
}
