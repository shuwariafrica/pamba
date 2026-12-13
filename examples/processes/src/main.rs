//! A confined child, run from inside the program's own job: answering; overrunning its memory, its
//! work and its time; panicking; asked a task it was not given; and trying to reach beyond its
//! confinement. Then a start outside the job that waits for the program's end. Each verdict is a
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
use std::time::{Duration, Instant};

use pamba_host::processes::{
    Bounded, Bounds, Task, Unanswered, Waits, end_with_this_one, serve, start_outside, starter,
};

const TASKS: [Task; 6] = [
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
