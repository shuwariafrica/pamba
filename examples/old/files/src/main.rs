//! A file saved and a file opened through Windows' own dialogs, on a desktop.
//!
//! "Export for accountant" asks where to save the month's journal, offered as
//! `Journal 2026-12.csv`, and writes it there. "Attach evidence" asks for a text file to open and
//! reads it where it holds no more than the most the second argument gives, 64 bytes where none
//! is given. Each press also starts a count that another thread moves every quarter second, so
//! that the window is seen drawing while a dialog stands over it. Each step, and what came of each
//! dialog, is appended, a line each, to the file the first argument names.
//!
//! ```text
//! files <log> [most]
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("files runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::{self, OpenOptions};
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::thread;
    use std::time::Duration;

    use pamba::{
        FileType, Never, Open, Opened, Performer, Pressed, Program, Running, Save, Sender,
        Unchosen, Unopened,
    };
    use pamba_windows::ui::{Button, Orientation, StackPanel, TextBlock, Thickness, View};
    use pamba_windows::{Fault, Messages, Told, Window};

    /// The month's journal, as the export writes it.
    const JOURNAL: &str = "date,account,debit,credit\r\n2026-12-01,Cash,5000.00,\r\n";

    struct Desk {
        most: u64,
        /// How far the count has moved.
        ticks: u32,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Export,
        Attach,
        Saved(Result<Option<PathBuf>, Unchosen>),
        Opened(Result<Option<Opened>, Unopened>),
        Tick,
        Told(String),
    }

    enum Effect {
        Save(Save),
        Open(Open),
        Write(PathBuf),
        Count,
        Log(String),
    }

    impl Program for Desk {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Export => vec![
                    Effect::Log("export asked".to_owned()),
                    Effect::Count,
                    Effect::Save(
                        Save::new("Journal 2026-12.csv")
                            .file_type(FileType::new("Comma-separated values", ["csv"])),
                    ),
                ],
                Message::Attach => vec![
                    Effect::Log("attach asked".to_owned()),
                    Effect::Count,
                    Effect::Open(
                        Open::new(self.most).file_type(FileType::new("Text", ["txt", "csv"])),
                    ),
                ],
                Message::Saved(Ok(Some(path))) => vec![
                    Effect::Log(format!("save chose {}", path.display())),
                    Effect::Write(path),
                ],
                Message::Saved(Ok(None)) => vec![Effect::Log("save chose nothing".to_owned())],
                Message::Saved(Err(why)) => vec![Effect::Log(format!("save not shown: {why}"))],
                Message::Opened(Ok(Some(opened))) => vec![Effect::Log(format!(
                    "opened {} of {} bytes",
                    opened.path.display(),
                    opened.bytes.len()
                ))],
                Message::Opened(Ok(None)) => vec![Effect::Log("open chose nothing".to_owned())],
                Message::Opened(Err(why)) => vec![Effect::Log(format!("not opened: {why}"))],
                Message::Tick => {
                    self.ticks += 1;
                    Vec::new()
                }
                Message::Told(told) => vec![Effect::Log(format!("told: {told}"))],
            }
        }
    }

    // Each press's step holds what it comes to.
    impl Pressed for Desk {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Hand {
        fn log(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    impl Performer<Desk> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Save(save) => {
                    let messages = messages.clone();
                    pamba_windows::save_file(&save, move |saved| {
                        let _ = messages.send(Message::Saved(saved));
                    });
                }
                Effect::Open(open) => {
                    let messages = messages.clone();
                    pamba_windows::open_file(&open, move |opened| {
                        let _ = messages.send(Message::Opened(opened));
                    });
                }
                Effect::Write(path) => match fs::write(&path, JOURNAL) {
                    Ok(()) => self.log(&format!("wrote {} bytes", JOURNAL.len())),
                    Err(error) => self.log(&format!("not written: {error}")),
                },
                Effect::Count => {
                    let messages = messages.clone();
                    thread::spawn(move || {
                        for _ in 0..40 {
                            thread::sleep(Duration::from_millis(250));
                            if messages.send(Message::Tick).is_err() {
                                return;
                            }
                        }
                    });
                }
                Effect::Log(line) => self.log(&line),
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(messages: &Messages<Message>, name: &'static str, message: Message) -> View {
        Button::new()
            .height(32.0)
            .automation_name(name)
            .on_click(messages.press(message))
            .content(name)
            .into()
    }

    fn view(desk: &Desk, messages: &Messages<Message>) -> Window {
        let count = format!("Count {}", desk.ticks);
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children(vec![
                            press(messages, "Export for accountant", Message::Export),
                            press(messages, "Attach evidence", Message::Attach),
                        ])
                        .into(),
                    TextBlock::new().automation_name(&count).text(&count).into(),
                ]),
        )
        .title("Files")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let mut arguments = std::env::args_os().skip(1);
        let log = arguments
            .next()
            .map_or_else(|| PathBuf::from("files.log"), PathBuf::from);
        let most = arguments
            .next()
            .and_then(|most| most.to_str().and_then(|most| most.parse().ok()))
            .unwrap_or(64);
        pamba_windows::run(Desk { most, ticks: 0 }, Vec::new(), Hand { log }, view)
    }
}
