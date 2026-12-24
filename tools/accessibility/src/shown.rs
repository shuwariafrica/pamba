//! Each case drawn in one window, and read while it stands.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use pamba_windows::{Fault, Outline, Performer, Program, Role, Running, Sender, Window, app};

use crate::cases;
use crate::compared::{Thing, differences};
use crate::read::Reader;

/// How long a drawing may take to be read as it is said, before what differs is told.
const PATIENCE: Duration = Duration::from_secs(3);

/// The case that stands, by its place among them all.
struct Drawn(usize);

enum Message {
    /// Something in a case was used, which nothing here does.
    Used,
    /// The case that stood has been read.
    Read,
}

/// Read the window of the case at this place.
struct Read(usize);

impl Program for Drawn {
    type Message = Message;
    type Effect = Read;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Read> {
        match message {
            Message::Used => Vec::new(),
            Message::Read => {
                self.0 += 1;
                vec![Read(self.0)]
            }
        }
    }
}

fn view(drawn: &Drawn) -> Window<Message> {
    match cases::ALL.get(drawn.0) {
        Some(case) => Window::new(titled(case), (case.view)().map(|()| Message::Used)),
        None => Window::new("Read", ""),
    }
    .size(560.0, 560.0)
}

fn titled(case: &cases::Case) -> String {
    format!("Pamba: {}", case.name)
}

/// Reads each case on a thread of its own, and writes the report once all are read.
struct Reading {
    to: Option<PathBuf>,
    ask: Option<std::sync::mpsc::Sender<(usize, Sender<Message>)>>,
}

impl Performer<Drawn> for Reading {
    fn perform(&mut self, Read(at): Read, messages: &Sender<Message>) {
        let ask = self.ask.get_or_insert_with(|| {
            let (ask, asked) = std::sync::mpsc::channel::<(usize, Sender<Message>)>();
            let to = self.to.take();
            thread::spawn(move || {
                let reader = Reader::new();
                let mut report = String::new();
                let mut faults = 0;
                for (at, messages) in asked {
                    let Some(case) = cases::ALL.get(at) else {
                        finish(&report, faults, to.as_deref());
                    };
                    let found = match &reader {
                        Ok(reader) => read(reader, case),
                        Err(refused) => vec![format!("no client of UI Automation: {refused}")],
                    };
                    faults += found.len();
                    let _ = writeln!(
                        report,
                        "{} {}",
                        if found.is_empty() { "ok  " } else { "DIFF" },
                        case.name
                    );
                    for line in found {
                        let _ = writeln!(report, "       {line}");
                    }
                    let _ = messages.send(Message::Read);
                }
            });
            ask
        });
        let _ = ask.send((at, messages.clone()));
    }

    fn subscribe(&mut self, never: &!, _messages: Sender<Message>) -> Running {
        *never
    }
}

/// What `outline` says.
fn said<M>(outline: &Outline<M>) -> Vec<Thing> {
    outline
        .things()
        .iter()
        .map(|thing| {
            // The words that stand in what she presses, where it has a name of its own, are said after the name.
            let pressed = matches!(thing.role, Role::Button | Role::Link);
            let (value, shown) = if pressed {
                (None, thing.value.clone())
            } else {
                (thing.value.clone(), None)
            };
            Thing {
                role: thing.role,
                name: thing.name.clone(),
                value,
                options: (!thing.options.is_empty()).then(|| thing.options.clone()),
                more: thing
                    .wrong
                    .iter()
                    .chain(&thing.irreversible)
                    .chain(&shown)
                    .cloned()
                    .collect::<Vec<String>>()
                    .join(" "),
                usable: thing.enabled,
            }
        })
        .collect()
}

/// Where the window of `case` is not read as it is said, once it stands or has been waited for.
fn read(reader: &Reader, case: &cases::Case) -> Vec<String> {
    let drawn = (case.view)();
    let said: Vec<Thing> = said(&Outline::of_view(&drawn));
    let begun = Instant::now();
    loop {
        let found = match reader.window(&titled(case)) {
            Ok(read) => differences(&said, &read),
            Err(refused) => vec![format!("the window could not be read: {refused}")],
        };
        if found.is_empty() || begun.elapsed() > PATIENCE {
            return found;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Ends the tool with its report, written to the file asked for or said.
#[allow(
    clippy::exit,
    reason = "the window's thread is not this one, and the tool's exit code is its verdict"
)]
fn finish(report: &str, faults: usize, to: Option<&std::path::Path>) -> ! {
    let report = format!("{report}{} cases, {faults} differences\n", cases::ALL.len());
    let written = if let Some(to) = to {
        fs::write(to, &report).is_ok()
    } else {
        print!("{report}");
        true
    };
    process::exit(i32::from(faults > 0 || !written))
}

pub(crate) fn run() -> Result<(), Fault> {
    app(Drawn(0), view)
        .performer(Reading {
            to: env::args_os().nth(1).map(PathBuf::from),
            ask: None,
        })
        .begin_with(vec![Read(0)])
        .run()
}
