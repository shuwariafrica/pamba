//! The calls an update, its launcher and its setup make, each tried on the platform: a signed
//! file's signature read and an unsigned one's; a file mapped as an image and a text refused; a
//! start answered within its bound and one ended at it; a start watched to its first act, to its
//! end before it, and past its wait, and passing no handle of this program's but its own event; a
//! file replaced while a reader holds it, and a folder kept to her; a door knocked at by another
//! copy, whose list names her and the system alone; her places, her Start entry and her registry;
//! a process waited on to its end; a progress dialog shown while its work runs and closed at its
//! end, which the build's windowless manifest lets Windows show. Each verdict is a line on standard
//! output, and the program exits with 0 where every one is as named.
//!
//! With `tell` after a log's path it shows a dialog until she presses OK, and writes to the log how
//! long it stood. With `choose` and a case it shows that case's choice and writes the press she
//! made to the log, and each press of its footer's link: `installed` (a press before Close,
//! foremost), `unsent` and `removal` (Cancel foremost, a warning, a press after it; `unsent` names
//! items one per line, one holding a link's markup), `ended` (an error, a press before Close,
//! foremost, a footer's link, and words naming a sale by a name holding a link's markup). With
//! `waiting` it shows a progress dialog begun with no heading whose work changes its heading and
//! words and moves its bar without a measure, a stop press standing meanwhile, then measures it;
//! `waiting-headed` begins with a heading.
//!
//! ```text
//! update <folder> <signed file>
//! update <log> tell
//! update <log> choose installed|unsent|removal|ended
//! update <log> waiting|waiting-headed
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
        Some("alone") => return alone(&arguments.collect::<Vec<_>>()),
        _ => {}
    }
    let Some(second) = arguments.next() else {
        println!("usage: update <folder> <signed file>");
        return ExitCode::from(2);
    };
    if second == "tell" {
        return tell(&PathBuf::from(first));
    }
    if second == "choose" {
        let case = arguments.next();
        return choose(
            &PathBuf::from(first),
            case.as_deref().and_then(OsStr::to_str),
        );
    }
    if second == "waiting" || second == "waiting-headed" {
        return waiting(&PathBuf::from(first), second == "waiting-headed");
    }
    let folder = PathBuf::from(first);
    let signed = PathBuf::from(second);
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
        "the started program's variable and the one added beside it are taken before it acts on, the added one's value given",
        heard == "gone press taken",
        &format!("{heard:?}"),
    );
    let bare = folder.join("act-bare.txt");
    let _ = std::fs::remove_file(&bare);
    let handed_none = processes::start_watched(
        me,
        &[OsStr::new("act"), bare.as_os_str()],
        folder,
        OsStr::new(STARTED),
        &[],
    )
    .map(|watched| watched.first_act(Duration::from_secs(30)));
    std::thread::sleep(Duration::from_secs(1));
    let heard_bare = std::fs::read_to_string(&bare).unwrap_or_default();
    held &= said(
        "a watched start that hands nothing beside its event takes nothing and is given none",
        handed_none == Ok(FirstAct::Acted) && heard_bare == "gone none taken",
        &format!("{handed_none:?} {heard_bare:?}"),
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
    held & passed_alone(folder, me)
}

/// A handle this process made inheritable reaches no watched start: the start passes its own
/// event alone.
fn passed_alone(folder: &Path, me: &Path) -> bool {
    let told = folder.join("alone.txt");
    let _ = std::fs::remove_file(&told);
    let name = format!(r"Local\PambaUpdateAlone{}", std::process::id());
    let Some(event) = marks::Event::inheritable(&name) else {
        return said("an inheritable event is made", false, "refused");
    };
    let value = event.value().to_string();
    let ended = processes::start_watched(
        me,
        &[
            OsStr::new("alone"),
            told.as_os_str(),
            OsStr::new(&name),
            OsStr::new(&value),
        ],
        folder,
        OsStr::new(STARTED),
        &[],
    )
    .map(|watched| watched.first_act(Duration::from_secs(30)));
    let found = std::fs::read_to_string(&told).unwrap_or_default();
    said(
        "a watched start holds no other handle this program made inheritable",
        ended == Ok(FirstAct::Exited(0)) && found == "not passed",
        &format!("{ended:?} {found:?}"),
    )
}

/// A watched start's side: whether the value its starter names is the starter's event, by name.
fn alone(arguments: &[std::ffi::OsString]) -> ExitCode {
    let [told, name, value] = arguments else {
        return ExitCode::from(2);
    };
    let Some(value) = value.to_str().and_then(|value| value.parse::<usize>().ok()) else {
        return ExitCode::from(2);
    };
    let word = match marks::is_event(value, &name.to_string_lossy()) {
        Some(true) => "passed",
        Some(false) => "not passed",
        None => "no event",
    };
    if std::fs::write(told, word).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// A watched start's side: its first act, then what it finds of the two variables.
fn act(told: Option<PathBuf>) -> ExitCode {
    let Some(told) = told else {
        return ExitCode::from(2);
    };
    let first = processes::act_first(OsStr::new(STARTED), &[OsStr::new(ALSO)]);
    let gone = std::env::var_os(STARTED).is_none();
    let also = first
        .taken
        .first()
        .cloned()
        .flatten()
        .unwrap_or_else(|| "none".into());
    let line = format!(
        "{} {} {}",
        if first.acted && gone { "gone" } else { "kept" },
        also.to_string_lossy(),
        if std::env::var_os(ALSO).is_some() {
            "left"
        } else {
            "taken"
        },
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
    let held = said(
        "another copy knocks, is answered, and hands the door's program the foreground or is refused it",
        knocked.as_ref().is_ok_and(|line| {
            line.starts_with("answered shown") && !line.contains("NotThisProgram")
        }),
        &format!("{knocked:?}"),
    );
    held & door_list(&name_file)
}

/// The door's list, as Windows reads it from outside: her and the system alone, each allowed
/// whole. It is read through a handle on the pipe, as `Get-Acl` finds no pipe on Windows 11 26300.
fn door_list(name_file: &Path) -> bool {
    let path = std::fs::read_to_string(name_file).unwrap_or_default();
    let pipe = path.rsplit('\\').next().unwrap_or_default().trim();
    // A read that comes back empty is made again a short while later, and what refused it kept.
    let mut entries = Vec::new();
    let mut refusal = String::new();
    for _ in 0..10 {
        let read = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "$c = New-Object -TypeName System.IO.Pipes.NamedPipeClientStream -ArgumentList '.', \
                     '{pipe}', ([System.IO.Pipes.PipeAccessRights]::Read -bor \
                     [System.IO.Pipes.PipeAccessRights]::ReadPermissions), \
                     ([System.IO.Pipes.PipeOptions]::None), \
                     ([System.Security.Principal.TokenImpersonationLevel]::Identification), \
                     ([System.IO.HandleInheritability]::None); $c.Connect(2000); \
                     $c.GetAccessControl().GetAccessRules($true, $false, \
                     [System.Security.Principal.NTAccount]) | ForEach-Object {{ \
                     $_.IdentityReference.Value + '|' + $_.AccessControlType + '|' + \
                     [int]$_.PipeAccessRights }}; $c.Dispose()"
                ),
            ])
            .output();
        if let Ok(output) = read {
            entries = String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| line.len() > 2)
                .map(str::to_owned)
                .collect();
            String::from_utf8_lossy(&output.stderr)
                .trim()
                .clone_into(&mut refusal);
        }
        if !entries.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let her = std::env::var("USERNAME").unwrap_or_default();
    said(
        "the door's list names her and the system alone, each allowed whole",
        entries.len() == 2
            && entries
                .iter()
                // Every right on a pipe, as its whole mask: what the door's list grants.
                .all(|entry| entry.ends_with("|Allow|2032127"))
            && entries
                .iter()
                .any(|entry| entry.starts_with("NT AUTHORITY\\SYSTEM|"))
            && entries
                .iter()
                .any(|entry| !her.is_empty() && entry.contains(&format!("\\{her}|"))),
        &format!("{entries:?} {refusal:?}"),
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

/// The dialog shown until she presses its one press: how long it stood is written to `log` when it
/// closes, so the hand's press after its wait reads as a stand of at least that wait.
fn tell(log: &Path) -> ExitCode {
    let Ok(press) = dialog::PressWords::new("OK") else {
        return ExitCode::FAILURE;
    };
    let began = std::time::Instant::now();
    let told = dialog::tell(&dialog::Told {
        title: "Update example",
        instruction: Some("The update is ready"),
        words: "It takes its place when you next start the program.",
        tone: dialog::Tone::Information,
        press,
    });
    let line = format!("told {told:?} after {} ms\n", began.elapsed().as_millis());
    if std::fs::write(log, line).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Appends `line` to `log`.
fn noted(log: &Path, line: &str) {
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// What each case's presses answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    Close,
    Restart,
    Cancel,
    Install,
    Remove,
    StartAgain,
}

fn offer(words: &str, value: Pressed) -> Result<dialog::Offer<'_, Pressed>, dialog::NoWords> {
    Ok(dialog::Offer {
        words: dialog::PressWords::new(words)?,
        value,
    })
}

/// The case `case`'s choice, shown; her press written to `log`.
fn choose(log: &Path, case: Option<&str>) -> ExitCode {
    match choice_of(log, case) {
        Ok(Some(choice)) => {
            let chosen = dialog::choose(choice);
            noted(
                log,
                &format!("chose {:?}, unshown {:?}", chosen.value, chosen.unshown),
            );
            ExitCode::SUCCESS
        }
        Ok(None) => {
            println!("usage: update <log> choose installed|unsent|removal|ended");
            ExitCode::from(2)
        }
        Err(empty) => {
            println!("NOT a choice made: {empty}");
            ExitCode::FAILURE
        }
    }
}

/// The case `case`'s choice, where there is such a case; its footer's link writes to `log`.
fn choice_of(
    log: &Path,
    case: Option<&str>,
) -> Result<Option<dialog::Choice<'static, Pressed, dialog::Set>>, dialog::NoWords> {
    let link = |log: &Path| {
        let log = log.to_owned();
        move || noted(&log, "link pressed")
    };
    Ok(Some(match case {
        Some("installed") => dialog::Choice::new(
            "Example setup",
            "Example 2.0 is installed. It opens the next time Example starts.",
            offer("Close", Pressed::Close)?,
        )
        .tone(dialog::Tone::Information)
        .foremost_before(offer("Restart Example", Pressed::Restart)?),
        Some("unsent") => dialog::Choice::new(
            "Example setup",
            "These have not been sent yet, and would be set aside:\nGrace Njeri, 2 visits\n<a href=\"x\">Amina</a>, 1 sale\nInstalling now keeps them on this computer only.",
            offer("Cancel", Pressed::Cancel)?,
        )
        .instruction("Some work has not been sent")
        .tone(dialog::Tone::Warning)
        .after(offer("Install anyway", Pressed::Install)?)
        .foremost_unchanged(),
        Some("removal") => dialog::Choice::new(
            "Example removal",
            "Work on this computer that has not been sent would be lost.",
            offer("Cancel", Pressed::Cancel)?,
        )
        .tone(dialog::Tone::Warning)
        .after(offer("Remove anyway", Pressed::Remove)?)
        .foremost_unchanged(),
        Some("ended") => dialog::Choice::new(
            "Example",
            "Example stopped because of a fault while the sale of <a href=\"x\">Amina</a> was open. What you had entered is kept.",
            offer("Close", Pressed::Close)?,
        )
        .instruction("Example stopped")
        .tone(dialog::Tone::Error)
        .footer(dialog::Footer::new(
            dialog::Tone::Information,
            "What happened is written in a log.",
            "Show the log",
            link(log),
        ))
        .foremost_before(offer("Start Example again", Pressed::StartAgain)?),
        _ => return Ok(None),
    }))
}

/// A progress dialog whose work waits without a measure and may be stopped then, its heading and
/// words changed, then measures its bar to its end; each change written to `log` as it is made.
fn waiting(log: &Path, headed: bool) -> ExitCode {
    let Ok(stop) = dialog::PressWords::new("Cancel") else {
        return ExitCode::FAILURE;
    };
    let working = dialog::Working {
        title: "Example setup",
        instruction: headed.then_some("Preparing"),
        words: "Example is getting ready to install.",
        tone: dialog::Tone::Plain,
    };
    let began = std::time::Instant::now();
    let at = || began.elapsed().as_millis();
    let progressed = dialog::progress(&working, |progress| {
        progress.set(200);
        noted(log, &format!("{} ms measured 200", at()));
        std::thread::sleep(Duration::from_secs(8));
        progress.unmeasured();
        progress.stoppable(Some(stop));
        progress.set_words(
            "Waiting",
            "Waiting for the update Example is preparing on this computer to finish.",
        );
        noted(
            log,
            &format!("{} ms unmeasured, stoppable, words Waiting", at()),
        );
        std::thread::sleep(Duration::from_secs(8));
        noted(
            log,
            &format!("{} ms asked to stop {}", at(), progress.asked_to_stop()),
        );
        progress.stoppable(None);
        progress.set_words("Installing", "Example is being installed.");
        progress.set(500);
        noted(log, &format!("{} ms measured 500, words Installing", at()));
        std::thread::sleep(Duration::from_secs(4));
        progress.set(1000);
        noted(log, &format!("{} ms measured 1000", at()));
        std::thread::sleep(Duration::from_secs(1));
        progress.asked_to_stop()
    });
    noted(
        log,
        &format!(
            "{} ms ended: asked to stop {}, unshown {:?}",
            at(),
            progressed.value,
            progressed.unshown
        ),
    );
    ExitCode::SUCCESS
}

fn shown() -> bool {
    let working = dialog::Working {
        title: "Update example",
        instruction: Some("Working"),
        words: "Three seconds of work, then the dialog closes.",
        tone: dialog::Tone::Plain,
    };
    let progressed = dialog::progress(&working, |progress| {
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

/// What the handle list's case needs of Windows beyond Pamba: an inheritable event made by name,
/// and whether a handle value names the event of that name.
#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "Windows' calls for the case's own event, each named at its declaration"
)]
mod marks {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    #[repr(C)]
    struct SecurityAttributes {
        length: u32,
        descriptor: *mut c_void,
        inherit: i32,
    }

    /// `SYNCHRONIZE`: as little as opening an event by name needs.
    const SYNCHRONIZE: u32 = 0x0010_0000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(
            attributes: *const SecurityAttributes,
            manual: i32,
            initial: i32,
            name: *const u16,
        ) -> *mut c_void;
        fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "kernelbase", kind = "raw-dylib")]
    unsafe extern "system" {
        fn CompareObjectHandles(first: *mut c_void, second: *mut c_void) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// An event this process holds, made inheritable, closed when dropped.
    pub(super) struct Event(*mut c_void);

    impl Event {
        pub(super) fn inheritable(name: &str) -> Option<Self> {
            let attributes = SecurityAttributes {
                length: u32::try_from(size_of::<SecurityAttributes>()).unwrap_or(u32::MAX),
                descriptor: null_mut(),
                inherit: 1,
            };
            let name = wide(name);
            // SAFETY: the attributes and the name outlive the call; a null descriptor is the
            // default one.
            let made = unsafe { CreateEventW(&raw const attributes, 1, 0, name.as_ptr()) };
            (!made.is_null()).then_some(Self(made))
        }

        pub(super) fn value(&self) -> usize {
            self.0.addr()
        }
    }

    impl Drop for Event {
        fn drop(&mut self) {
            // SAFETY: the handle is this value's own, closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Whether `value` names, in this process, the event called `name`; `None` where no event
    /// of that name stands.
    pub(super) fn is_event(value: usize, name: &str) -> Option<bool> {
        let name = wide(name);
        // SAFETY: the name outlives the call.
        let opened = unsafe { OpenEventW(SYNCHRONIZE, 0, name.as_ptr()) };
        if opened.is_null() {
            return None;
        }
        // SAFETY: both are handle values; Windows answers false for one this process does not
        // hold, and neither is used after.
        let same = unsafe { CompareObjectHandles(null_mut::<c_void>().with_addr(value), opened) };
        // SAFETY: `opened` is this function's own, closed once.
        let _ = unsafe { CloseHandle(opened) };
        Some(same != 0)
    }
}

/// Off Windows the case has no event to make.
#[cfg(not(windows))]
mod marks {
    pub(super) enum Event {}

    impl Event {
        pub(super) fn inheritable(_name: &str) -> Option<Self> {
            None
        }

        pub(super) fn value(&self) -> usize {
            match *self {}
        }
    }

    pub(super) fn is_event(_value: usize, _name: &str) -> Option<bool> {
        None
    }
}
