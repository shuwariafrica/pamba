//! The calls an update, its launcher and its setup make, each tried on the platform: a signed
//! file's signature read and an unsigned one's; a file mapped as an image and a text refused; a
//! start answered within its bound and one ended at it; a start watched to its first act, to its
//! end before it, and past its wait; a file replaced while a reader holds it, and a folder kept to
//! her; a door knocked at by another copy; her places, her Start entry and her registry; a process
//! waited on to its end; a progress dialog shown while its work runs and closed at its end, which
//! the build's windowless manifest lets Windows show. Each verdict is a line on standard output, and the program exits with 0
//! where every one is as named.
//!
//! ```text
//! update <folder> <signed file>
//! ```

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use pamba_host::door::{self, Door, Foreground};
use pamba_host::processes::{self, Answer, FirstAct};
use pamba_host::registry::{self, Value};
use pamba_host::{dialog, files, places, trust};

/// The variable a watched start hands its event in.
const STARTED: &str = "PAMBA_UPDATE_STARTED";
/// A variable a watched start adds beside it.
const ALSO: &str = "PAMBA_UPDATE_ALSO";
/// The key the registry's cases write under her hive.
const KEY: &str = r"Software\PambaUpdateExample";
/// A class identifier made for the activator's case alone.
const CLSID: u128 = 0x5a4b_0001_7e57_4a11_9c3e_0d0e_0f10_1112;

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let Some(first) = arguments.next() else {
        println!("usage: update <folder> <signed file>");
        return ExitCode::from(2);
    };
    match first.to_str() {
        Some("answer") => return ExitCode::SUCCESS,
        Some("sleep") => {
            std::thread::sleep(Duration::from_secs(30));
            return ExitCode::SUCCESS;
        }
        Some("exit7") => return ExitCode::from(7),
        Some("act") => return act(arguments.next().map(PathBuf::from)),
        Some("knock") => return knock(arguments.next().map(PathBuf::from)),
        _ => {}
    }
    let folder = PathBuf::from(first);
    let Some(signed) = arguments.next().map(PathBuf::from) else {
        println!("usage: update <folder> <signed file>");
        return ExitCode::from(2);
    };
    let Ok(me) = std::env::current_exe() else {
        println!("NOT this program's path read");
        return ExitCode::FAILURE;
    };
    let mut held = true;
    held &= signatures(&signed, &me);
    held &= maps(&folder, &me);
    held &= answers(&me);
    held &= watched(&folder, &me);
    held &= replaced(&folder);
    held &= kept(&folder);
    held &= doors(&folder, &me);
    held &= placed(&folder, &me);
    held &= registered(&me);
    held &= waited(&me);
    held &= shown();
    if held {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn said(claim: &str, held: bool, answer: &str) -> bool {
    println!("{} {claim}: {answer}", if held { "held" } else { "NOT" });
    held
}

/// `CERT_E_UNTRUSTEDROOT`, `CERT_E_CHAINING` and `TRUST_E_TIME_STAMP`: answers that say only that
/// a chain ends in a root this computer does not trust.
const UNTRUSTED_ROOTS: [i32; 3] = [
    0x800B_0109_u32.cast_signed(),
    0x800B_010A_u32.cast_signed(),
    0x8009_6005_u32.cast_signed(),
];
/// `TRUST_E_NOSIGNATURE`.
const NO_SIGNATURE: i32 = 0x800B_0100_u32.cast_signed();

fn signatures(signed: &Path, me: &Path) -> bool {
    let read = trust::read(signed);
    let mut held = said(
        "a signed file's signature is read whole",
        read.as_ref().is_ok_and(|signature| {
            (signature.answer == 0 || UNTRUSTED_ROOTS.contains(&signature.answer))
                && signature.steps.object == Some(0)
                && signature.steps.signature == Some(0)
                && signature.steps.certificate == Some(0)
                && signature.signer.as_ref().is_some_and(|signer| {
                    signer.error == 0
                        && !signer.name.is_empty()
                        && signer.key.as_ref().is_some_and(|key| !key.der.is_empty())
                })
        }),
        &format!("{read:?}"),
    );
    let unsigned = trust::read(me);
    held &= said(
        "an unsigned file is told as unsigned, with no signer",
        unsigned
            .as_ref()
            .is_ok_and(|signature| signature.answer == NO_SIGNATURE && signature.signer.is_none()),
        &format!("{unsigned:?}"),
    );
    held
}

fn maps(folder: &Path, me: &Path) -> bool {
    let mapped = trust::map_as_image(me);
    let mut held = said(
        "this program maps as an image",
        mapped.is_ok(),
        &format!("{mapped:?}"),
    );
    let text = folder.join("not-an-image.dll");
    let written = std::fs::write(&text, b"not an image");
    let refused = trust::map_as_image(&text);
    held &= said(
        "a text is refused as an image, with Windows' words",
        written.is_ok()
            && matches!(&refused, Err(pamba_host::Refused::Platform { words, .. }) if !words.is_empty()),
        &format!("{refused:?}"),
    );
    held
}

fn answers(me: &Path) -> bool {
    let answered = processes::answer(me, &[OsStr::new("answer")], Duration::from_secs(30));
    let mut held = said(
        "a start answers within its bound",
        answered == Ok(Answer::Exited(0)),
        &format!("{answered:?}"),
    );
    let slept = processes::answer(me, &[OsStr::new("sleep")], Duration::from_secs(1));
    held &= said(
        "a start past its bound is ended there",
        slept == Ok(Answer::NoExit),
        &format!("{slept:?}"),
    );
    held
}

fn watched(folder: &Path, me: &Path) -> bool {
    let told = folder.join("act.txt");
    let _ = std::fs::remove_file(&told);
    let start = |mode: &str| {
        processes::start_watched(
            me,
            &[OsStr::new(mode), told.as_os_str()],
            folder,
            OsStr::new(STARTED),
            &[(OsStr::new(ALSO), OsStr::new("press"))],
        )
    };
    let acted = start("act").map(|watched| watched.first_act(Duration::from_secs(30)));
    std::thread::sleep(Duration::from_secs(1));
    let heard = std::fs::read_to_string(&told).unwrap_or_default();
    let mut held = said(
        "a watched start's first act is heard",
        acted == Ok(FirstAct::Acted),
        &format!("{acted:?}"),
    );
    held &= said(
        "the started program's variable is gone before it acts on, and the added one stands",
        heard == "gone press",
        &format!("{heard:?}"),
    );
    let ended = start("exit7").map(|watched| watched.first_act(Duration::from_secs(30)));
    held &= said(
        "a watched start that ends before its first act is told with its code",
        ended == Ok(FirstAct::Exited(7)),
        &format!("{ended:?}"),
    );
    let loading = start("sleep").map(|watched| watched.first_act(Duration::from_secs(1)));
    held &= said(
        "a watched start that neither acts nor ends within the wait is still loading",
        loading == Ok(FirstAct::StillLoading),
        &format!("{loading:?}"),
    );
    held
}

/// A watched start's side: its first act, then what it finds of the two variables.
fn act(told: Option<PathBuf>) -> ExitCode {
    let Some(told) = told else {
        return ExitCode::from(2);
    };
    let acted = processes::act_first(OsStr::new(STARTED));
    let gone = std::env::var_os(STARTED).is_none();
    let also = std::env::var_os(ALSO).unwrap_or_default();
    let line = format!(
        "{} {}",
        if acted && gone { "gone" } else { "kept" },
        also.to_string_lossy()
    );
    if std::fs::write(told, line).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn replaced(folder: &Path) -> bool {
    let over = folder.join("pointer.txt");
    let new = folder.join("pointer.txt.new");
    let written = std::fs::write(&over, b"old").and_then(|()| std::fs::write(&new, b"new"));
    let reader = files::open_shared(&over);
    let moved = files::replace(&new, &over);
    let read = std::fs::read_to_string(&over).unwrap_or_default();
    let mut kept = String::new();
    let held_read = reader
        .and_then(|mut reader| std::io::Read::read_to_string(&mut reader, &mut kept).map(|_| ()));
    said(
        "a file is replaced while a reader holds it, and the reader keeps the old",
        written.is_ok()
            && moved.is_ok()
            && read == "new"
            && held_read.is_ok()
            && kept == "old"
            && !new.exists(),
        &format!("{moved:?} {read:?} {kept:?} {held_read:?}"),
    )
}

fn kept(folder: &Path) -> bool {
    let hers = folder.join("hers");
    let made = std::fs::create_dir_all(&hers);
    let first = files::keep_to_her(&hers);
    let again = files::keep_to_her(&hers);
    let listed = std::process::Command::new("icacls")
        .arg(&hers)
        .output()
        .map_or_else(
            |_| String::new(),
            |output| String::from_utf8_lossy(&output.stdout).into_owned(),
        );
    let entries: Vec<&str> = listed
        .lines()
        .map(str::trim)
        .filter(|line| line.contains(":("))
        .collect();
    said(
        "a folder kept to her lists her and the system alone, inherited by what is in it",
        made.is_ok()
            && first.is_ok()
            && again.is_ok()
            && entries.len() == 2
            && entries.iter().all(|entry| entry.ends_with("(OI)(CI)(F)"))
            && entries
                .iter()
                .any(|entry| entry.contains("NT AUTHORITY\\SYSTEM")),
        &format!("{first:?} {again:?} {entries:?}"),
    )
}

fn doors(folder: &Path, me: &Path) -> bool {
    let name_file = folder.join("door.txt");
    let opened = Door::open(&name_file, "PambaUpdateExample");
    let Ok(door) = opened else {
        return said("the door is opened", false, &format!("{opened:?}"));
    };
    let _serving = door.serve(|mut knocked| {
        if knocked
            .line(64, Duration::from_secs(5))
            .is_ok_and(|line| line == b"show\n")
        {
            let _ = knocked.answer(b"shown");
        }
    });
    let knocked = std::process::Command::new(me)
        .arg("knock")
        .arg(&name_file)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned());
    said(
        "another copy knocks, is answered, and hands the door's program the foreground or is refused it",
        knocked.as_ref().is_ok_and(|line| {
            line.starts_with("answered shown") && !line.contains("NotThisProgram")
        }),
        &format!("{knocked:?}"),
    )
}

/// The second copy: knocks at the door its argument names, and says what came back.
fn knock(name_file: Option<PathBuf>) -> ExitCode {
    let Some(name_file) = name_file else {
        return ExitCode::from(2);
    };
    match door::knock(&name_file, Duration::from_secs(10)) {
        Ok(mut knocking) => {
            let foreground = knocking.foreground().clone();
            let answer = knocking
                .say(b"show\n")
                .and_then(|()| knocking.answer(64, Duration::from_secs(10)));
            match answer {
                Ok(answer) => {
                    println!(
                        "answered {} {}",
                        String::from_utf8_lossy(&answer),
                        foreground_word(&foreground)
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    println!("unanswered {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(unknocked) => {
            println!("unknocked {unknocked:?}");
            ExitCode::FAILURE
        }
    }
}

fn foreground_word(foreground: &Foreground) -> String {
    match foreground {
        Foreground::Handed => "Handed".to_owned(),
        Foreground::NotThisProgram => "NotThisProgram".to_owned(),
        Foreground::Refused(refused) => format!("Refused({refused})"),
    }
}

fn placed(folder: &Path, me: &Path) -> bool {
    let programs = places::programs();
    let mut held = said(
        "her programs folder is named",
        programs
            .as_ref()
            .is_ok_and(|path| path.ends_with("Programs") && path.is_dir()),
        &format!("{programs:?}"),
    );
    let start_menu = places::start_menu_programs();
    held &= said(
        "her Start menu's programs folder is named",
        start_menu.as_ref().is_ok_and(|path| path.is_dir()),
        &format!("{start_menu:?}"),
    );
    let local = places::local_data();
    held &= said(
        "her local data folder is named",
        local.as_ref().is_ok_and(|path| path.is_dir()),
        &format!("{local:?}"),
    );
    let free = places::free_room(folder);
    held &= said(
        "the room free to her is read",
        free.as_ref().is_ok_and(|bytes| *bytes > 0),
        &format!("{free:?}"),
    );
    let at = folder.join("Update example.lnk");
    let entry = places::StartEntry {
        program: me.to_path_buf(),
        folder: folder.to_path_buf(),
        description: "Update example".to_owned(),
        identity: "Pamba.UpdateExample".to_owned(),
    };
    let written = places::write_start_entry(&at, &entry);
    let read = places::read_start_entry(&at);
    held &= said(
        "a Start entry is written and read back with its program and identity",
        written.is_ok()
            && read.as_ref().is_ok_and(|target| {
                target
                    .program
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&me.to_string_lossy())
                    && target.identity.as_deref() == Some("Pamba.UpdateExample")
            }),
        &format!("{written:?} {read:?}"),
    );
    held
}

fn registered(me: &Path) -> bool {
    let written = registry::write(
        KEY,
        &[
            ("DisplayName", Value::Text("Update example".to_owned())),
            ("EstimatedSize", Value::Count(7)),
        ],
    );
    let text = registry::text(KEY, "DisplayName");
    let count = registry::count(KEY, "EstimatedSize");
    let removed = registry::remove(KEY);
    let again = registry::remove(KEY);
    let gone = registry::text(KEY, "DisplayName");
    let mut held = said(
        "values are written under her hive, read back, and removed, a removed key removed again",
        written.is_ok()
            && text.as_deref() == Some("Update example")
            && count == Some(7)
            && removed.is_ok()
            && again.is_ok()
            && gone.is_none(),
        &format!("{written:?} {text:?} {count:?} {removed:?} {again:?} {gone:?}"),
    );
    let named = registry::name_activator(CLSID, me, "-ToastActivated");
    let class = r"Software\Classes\CLSID\{5A4B0001-7E57-4A11-9C3E-0D0E0F101112}";
    let line = registry::text(&format!(r"{class}\LocalServer32"), "");
    let _ = registry::remove(class);
    held &= said(
        "the activator names the launcher with its argument",
        named.is_ok() && line == Some(format!("\"{}\" -ToastActivated", me.display())),
        &format!("{named:?} {line:?}"),
    );
    held
}

fn waited(me: &Path) -> bool {
    let child = std::process::Command::new(me).arg("answer").spawn();
    let number = child.as_ref().map_or(0, std::process::Child::id);
    let ended = processes::wait_for_end(number, Duration::from_secs(30));
    let gone = processes::wait_for_end(0xFFFF_FFF0, Duration::from_millis(10));
    let sleeper = std::process::Command::new(me).arg("sleep").spawn();
    let sleeping = sleeper.as_ref().map_or(0, std::process::Child::id);
    let not_yet = processes::wait_for_end(sleeping, Duration::from_millis(200));
    if let Ok(mut sleeper) = sleeper {
        let _ = sleeper.kill();
        let _ = sleeper.wait();
    }
    if let Ok(mut child) = child {
        let _ = child.wait();
    }
    said(
        "a process is waited on to its end; one that does not stand has ended; one still running has not",
        ended && gone && !not_yet,
        &format!("{ended} {gone} {not_yet}"),
    )
}

fn shown() -> bool {
    let told = dialog::Told {
        title: "Update example",
        instruction: Some("Working"),
        words: "Three seconds of work, then the dialog closes.",
        tone: dialog::Tone::Plain,
        press: dialog::Press::Close,
    };
    let progressed = dialog::progress(&told, |progress| {
        for step in 1..=30 {
            std::thread::sleep(Duration::from_millis(100));
            progress.set(step * 1000 / 30);
        }
        progress.asked_to_stop()
    });
    said(
        "a progress dialog is shown while its work runs, and closes at its end",
        progressed.unshown.is_none() && !progressed.value,
        &format!("{progressed:?}"),
    )
}
