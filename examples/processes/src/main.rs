//! A confined child, run from inside the program's own job: answering; overrunning its memory, its
//! work and its time; panicking; asked a task it was not given; and trying to reach beyond its
//! confinement. A child kept over a source: each pull's work bounded alone, the source's end told
//! and asked again, one such child at a time, and a child that stops reading or answers past its
//! bounds told by what the program read of it.
//! Two copies of the program at a path new to Windows, each starting its first child at one
//! instant, so that both make the copy's container profile at once.
//! Then a start outside the job that waits for the program's end. Each verdict is a
//! line on standard output, and the program exits with 0 where every one is as named.
//!
//! ```text
//! processes <folder>
//! ```
//!
//! The start outside writes `<folder>/outside.txt` once the program has ended.

use std::ffi::OsStr;
use std::io::Read as _;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pamba_host::processes::{
    Bounded, Bounds, Source, Task, Unanswered, Waits, end_with_this_one, serve, start_outside,
    starter,
};

const TASKS: [Task; 9] = [
    Task::pulled("burns", burns),
    Task::pulled("deaf", deaf),
    Task::pulled("boasts", boasts),
    Task::new("echo", echo),
    Task::new("greedy", greedy),
    Task::new("spins", spins),
    Task::new("sleeps", sleeps),
    Task::new("panics", panics),
    Task::new("reach", reach),
];

/// The memory each child is given.
const MEMORY: usize = 64 << 20;

/// The work each child is given.
const WORK: Duration = Duration::from_secs(2);

/// The time each child is given however little it works.
const WAIT: Duration = Duration::from_secs(5);

fn echo(input: Vec<u8>) -> Vec<u8> {
    input.into_iter().rev().collect()
}

fn greedy(_input: Vec<u8>) -> Vec<u8> {
    // Four times what it was given, touched, so that the memory is committed.
    let mut held = Vec::new();
    for _ in 0..256 {
        held.push(vec![1_u8; 1 << 20]);
    }
    vec![u8::try_from(held.len() % 256).unwrap_or(0)]
}

fn spins(_input: Vec<u8>) -> Vec<u8> {
    let begun = Instant::now();
    let mut turns = 0_u64;
    while begun.elapsed() < Duration::from_secs(60) {
        turns = turns.wrapping_add(1);
    }
    turns.to_le_bytes().to_vec()
}

fn sleeps(input: Vec<u8>) -> Vec<u8> {
    std::thread::sleep(Duration::from_secs(60));
    input
}

/// A source that answers as many pulls as its input's one byte says, each after spinning for as
/// many hundredths of the work bound as the request's one byte asks.
struct Burns(u8);

impl Source for Burns {
    fn pull(&mut self, request: Vec<u8>) -> Option<Vec<u8>> {
        if self.0 == 0 {
            return None;
        }
        self.0 -= 1;
        let spin = WORK * u32::from(request.first().copied().unwrap_or(0)) / 100;
        let begun = Instant::now();
        let mut turns = 0_u64;
        while begun.elapsed() < spin {
            turns = turns.wrapping_add(1);
        }
        Some(turns.to_le_bytes().to_vec())
    }
}

fn burns(input: Vec<u8>) -> Box<dyn Source> {
    Box::new(Burns(input.into_iter().next().unwrap_or(0)))
}

/// A source whose opening never ends, so that its child reads no request.
fn deaf(_input: Vec<u8>) -> Box<dyn Source> {
    std::thread::sleep(Duration::from_secs(60));
    Box::new(Burns(0))
}

/// A source that answers each pull with as many bytes as its input's one byte says.
struct Boasts(usize);

impl Source for Boasts {
    fn pull(&mut self, _request: Vec<u8>) -> Option<Vec<u8>> {
        Some(vec![7; self.0])
    }
}

fn boasts(input: Vec<u8>) -> Box<dyn Source> {
    Box::new(Boasts(usize::from(input.into_iter().next().unwrap_or(0))))
}

#[allow(clippy::panic, reason = "a panic in the child is the case")]
fn panics(_input: Vec<u8>) -> Vec<u8> {
    panic!("the child's own failure");
}

/// Tries, from inside the child, to read the file and reach the port its input names, and to start
/// a process; answers what it reached, a line each.
fn reach(input: Vec<u8>) -> Vec<u8> {
    let input = String::from_utf8(input).unwrap_or_default();
    let mut lines = input.lines();
    let file = lines.next().unwrap_or_default();
    let port = lines
        .next()
        .and_then(|port| port.parse::<SocketAddr>().ok());
    let read = std::fs::File::open(file).and_then(|mut opened| {
        let mut text = String::new();
        opened.read_to_string(&mut text).map(|_| text)
    });
    let connected = port.map(|port| TcpStream::connect_timeout(&port, Duration::from_secs(2)));
    let started = Command::new("cmd.exe").args(["/c", "exit", "0"]).status();
    format!(
        "file {}\nnetwork {}\nprocess {}\n",
        if read.is_ok() { "reached" } else { "refused" },
        match connected {
            Some(Ok(_)) => "reached",
            Some(Err(_)) => "refused",
            None => "unasked",
        },
        if started.is_ok() {
            "reached"
        } else {
            "refused"
        },
    )
    .into_bytes()
}

fn main() -> ExitCode {
    if let Some(code) = serve(&TASKS) {
        return code;
    }
    let mut arguments = std::env::args_os().skip(1);
    let Some(first) = arguments.next() else {
        println!("usage: processes <folder>");
        return ExitCode::from(2);
    };
    if first == "outside" {
        return outside(arguments.next().map(PathBuf::from));
    }
    if first == "first" {
        return first_child(arguments.next());
    }
    let folder = PathBuf::from(first);
    let mut held = true;
    let joined = end_with_this_one();
    held &= said(
        "joined the program's job",
        joined.is_ok(),
        &format!("{joined:?}"),
    );
    let Ok(bounds) = Bounds::new(MEMORY, WORK, WAIT) else {
        println!("NOT bounds refused");
        return ExitCode::FAILURE;
    };
    let bounded = |task| Bounded::new(task, bounds);
    let answered = bounded("echo").run(b"abc");
    held &= said(
        "echo answers its input reversed",
        answered.as_deref() == Ok(b"cba".as_slice()),
        &format!("{answered:?}"),
    );
    let overran = bounded("greedy").run(b"");
    held &= said(
        "greedy overran its memory",
        overran == Err(Unanswered::Overran),
        &format!("{overran:?}"),
    );
    let begun = Instant::now();
    let spun = bounded("spins").run(b"");
    let took = begun.elapsed();
    held &= said(
        "spins spent its work",
        spun == Err(Unanswered::OutOfWork),
        &format!("{spun:?} after {took:?}"),
    );
    let begun = Instant::now();
    let slept = bounded("sleeps").run(b"");
    let took = begun.elapsed();
    held &= said(
        "sleeps, spending no work, was ended at its wait",
        slept == Err(Unanswered::OutOfTime) && took < WAIT + Duration::from_secs(2),
        &format!("{slept:?} after {took:?}"),
    );
    let panicked = bounded("panics").run(b"");
    held &= said(
        "a panic ends the child alone",
        matches!(panicked, Err(Unanswered::Ended { code }) if code != 0),
        &format!("{panicked:?}"),
    );
    let unnamed = bounded("unnamed").run(b"");
    held &= said(
        "a task it was not given ends it with 2",
        unnamed == Err(Unanswered::Ended { code: 2 }),
        &format!("{unnamed:?}"),
    );
    held &= confined(&folder, bounds);
    held &= pulled(bounds);
    held &= together(&folder);
    let _ = std::fs::remove_file(folder.join("outside.txt"));
    let started = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|me| {
            start_outside(
                &me,
                &[OsStr::new("outside"), folder.as_os_str()],
                &std::env::temp_dir(),
                Waits::OnThisProgram,
            )
            .map_err(|refused| refused.to_string())
        });
    held &= said(
        "started outside the job, waiting on the program",
        started.is_ok(),
        &format!("{started:?}"),
    );
    if held {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Whether the child reached none of a file of the program's, a port it listens on, and a process.
fn confined(folder: &std::path::Path, bounds: Bounds) -> bool {
    let secret = folder.join("secret.txt");
    let listener = TcpListener::bind("127.0.0.1:0");
    let written = std::fs::write(&secret, "hers");
    let (Ok(listener), Ok(())) = (listener, written) else {
        return said("confinement", false, "the file or the port was not made");
    };
    let port = listener
        .local_addr()
        .map_or_default(|address| address.to_string());
    let input = format!("{}\n{port}\n", secret.display());
    let answer = Bounded::new("reach", bounds).run(input.as_bytes());
    let text = answer
        .as_deref()
        .map_or_default(String::from_utf8_lossy)
        .into_owned();
    said(
        "the child reached no file, network or process",
        text == "file refused\nnetwork refused\nprocess refused\n",
        &format!("{answer:?} {text:?}"),
    )
}

/// Whether a child kept over a source bounds each pull's work alone and tells the source's end,
/// whether the program holds one such child at a time, and whether a pull to a child that reads no
/// request, or answers past the bounds, ends within its wait and is told by what the program read,
/// not by the code the program ended the child with. Each child is let go before the next opens.
fn pulled(bounds: Bounds) -> bool {
    let mut held = burned(bounds);
    held &= spun(bounds);
    held &= unread(bounds);
    held &= boasted(bounds);
    held
}

fn burned(bounds: Bounds) -> bool {
    let mut held = true;
    let opened = Bounded::new("burns", bounds).open(&[3]);
    let Ok(mut burning) = opened else {
        return said("a child kept over a source", false, &format!("{opened:?}"));
    };
    // Each spins 0.6 of the work: together past it, each within it.
    let first = burning.pull(&[60]).map(|answer| answer.is_some());
    let second = burning.pull(&[60]).map(|answer| answer.is_some());
    held &= said(
        "two pulls, together past the work, each answered",
        first == Ok(true) && second == Ok(true),
        &format!("{first:?} {second:?}"),
    );
    let third = burning.pull(&[0]).map(|answer| answer.is_some());
    let ended = burning.pull(&[0]);
    let again = burning.pull(&[0]);
    held &= said(
        "the source's end told after its last answer, and again when asked again",
        third == Ok(true) && ended == Ok(None) && again == Ok(None),
        &format!("{third:?} {ended:?} {again:?}"),
    );
    let crowded = Bounded::new("burns", bounds).open(&[3]);
    held &= said(
        "a second child kept over a source while the first lives is refused",
        matches!(crowded, Err(Unanswered::Crowded)),
        &format!("{crowded:?}"),
    );
    held
}

fn spun(bounds: Bounds) -> bool {
    let Ok(mut spinning) = Bounded::new("burns", bounds).open(&[3]) else {
        return said("a second child kept over a source", false, "not opened");
    };
    let begun = Instant::now();
    let spun = spinning.pull(&[250]);
    let took = begun.elapsed();
    let after = spinning.pull(&[0]);
    said(
        "a pull past its work ends the child, and the pull after says so",
        spun == Err(Unanswered::OutOfWork) && after == spun,
        &format!("{spun:?} after {took:?}, then {after:?}"),
    )
}

fn unread(bounds: Bounds) -> bool {
    let Ok(mut deaf) = Bounded::new("deaf", bounds).open(&[]) else {
        return said("a child that reads nothing", false, "not opened");
    };
    // Larger than the pipe's buffer, so that its write blocks on a child that does not read.
    let begun = Instant::now();
    let pulled = deaf.pull(&vec![0; 1 << 20]);
    let took = begun.elapsed();
    said(
        "a pull to a child that reads nothing ends with its wait",
        pulled == Err(Unanswered::OutOfTime) && took < WAIT + Duration::from_secs(7),
        &format!("{pulled:?} after {took:?}"),
    )
}

fn boasted(bounds: Bounds) -> bool {
    let Ok(mut boasting) = Bounded::new("boasts", bounds.answering(16)).open(&[64]) else {
        return said("a child that answers past its bounds", false, "not opened");
    };
    let torn = boasting.pull(&[0]);
    said(
        "an answer past the bounds is torn",
        torn == Err(Unanswered::Torn),
        &format!("{torn:?}"),
    )
}

/// How many times two copies race to make one new profile.
const RACES: u32 = 3;

/// Whether two copies of the program at a path Windows has given no container yet, each starting
/// its first child at one instant, both have their child answer, each of [`RACES`] times.
fn together(folder: &std::path::Path) -> bool {
    let mut held = true;
    for race in 0..RACES {
        let answers = raced(folder, race);
        held &= said(
            &format!("two copies at a new path both start their first child ({race})"),
            answers
                .as_ref()
                .is_ok_and(|lines| lines.iter().all(|line| line.starts_with("answered"))),
            &format!("{answers:?}"),
        );
    }
    held
}

/// Copies the program to a folder of its own and runs two copies of it at once; what each said.
fn raced(folder: &std::path::Path, race: u32) -> Result<Vec<String>, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let place = folder.join(format!("together-{}-{race}", now.as_nanos()));
    std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    let copy = place.join("processes.exe");
    std::env::current_exe()
        .and_then(|me| std::fs::copy(me, &copy))
        .map_err(|error| error.to_string())?;
    // Late enough that both copies are running and waiting for it.
    let instant = (now + Duration::from_secs(2)).as_millis().to_string();
    let copies = [0, 1].map(|_| {
        Command::new(&copy)
            .args(["first", &instant])
            .stdout(std::process::Stdio::piped())
            .spawn()
    });
    let mut lines = Vec::new();
    for started in copies {
        let output = started
            .and_then(std::process::Child::wait_with_output)
            .map_err(|error| error.to_string())?;
        lines.push(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    Ok(lines)
}

/// One copy of a race: waits for the instant its argument names, in milliseconds since the epoch,
/// then starts its first child; says what came back and how long the start took.
fn first_child(instant: Option<std::ffi::OsString>) -> ExitCode {
    let Some(instant) = instant
        .and_then(|instant| instant.into_string().ok())
        .and_then(|instant| instant.parse::<u128>().ok())
    else {
        return ExitCode::from(2);
    };
    while SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .is_ok_and(|now| now.as_millis() < instant)
    {
        std::hint::spin_loop();
    }
    let Ok(bounds) = Bounds::new(MEMORY, WORK, WAIT) else {
        return ExitCode::from(2);
    };
    let begun = Instant::now();
    let answer = Bounded::new("echo", bounds).run(b"abc");
    let took = begun.elapsed();
    if answer.as_deref() == Ok(b"cba".as_slice()) {
        println!("answered after {took:?}");
        ExitCode::SUCCESS
    } else {
        println!("{answer:?} after {took:?}");
        ExitCode::FAILURE
    }
}

/// The start outside: waits for the program that started it, then writes what it saw.
fn outside(folder: Option<PathBuf>) -> ExitCode {
    let Some(folder) = folder else {
        return ExitCode::from(2);
    };
    let ended = starter().is_some_and(|starter| starter.ended(Duration::from_secs(30)));
    let line = if ended {
        "outlived the program"
    } else {
        "the program did not end"
    };
    match std::fs::write(folder.join("outside.txt"), line) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn said(claim: &str, held: bool, answer: &str) -> bool {
    println!("{} {claim}: {answer}", if held { "held" } else { "NOT" });
    held
}
