//! Files a client sent, opened with Windows on a press, on a desktop.
//!
//! Each press writes one kind of file where her account alone reads it, marked as from the
//! internet, and hands it to Windows: a PDF, a note, an empty note, the anti-virus test file, a
//! program, a script, and a file of a type no program takes. "Forget files" removes them all. What
//! came of each is appended, a line each, to the file the first argument names, after the
//! milliseconds since the program started.
//!
//! ```text
//! received <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("received runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::time::Instant;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender, SentName, Unhanded};
    use pamba_windows::ui::{Button, Orientation, StackPanel, Thickness, View};
    use pamba_windows::{Fault, Messages, Told, Window};

    /// A PDF of one empty page.
    const PDF: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";

    /// The anti-virus test file, kept reversed so that no scanner takes this program for it.
    const TEST_REVERSED: &str =
        "*H+H$!ELIF-TSET-SURIVITNA-DRADNATS-RACIE$}7)CC7)^P(45XZP\\4[PA@%P!O5X";

    struct Desk;

    #[derive(Clone, Debug)]
    enum Message {
        Send(&'static str),
        Forget,
        Handed(&'static str, Result<(), Unhanded>),
        Told(String),
    }

    enum Effect {
        Open(&'static str, Vec<u8>),
        Forget,
        Log(String),
    }

    /// What each press sends, by its name.
    fn sent(name: &str) -> Vec<u8> {
        match name {
            "Lab results 12/2026.pdf" => PDF.to_vec(),
            "Note.txt" => b"Please bring the form on Tuesday.\r\n".to_vec(),
            "eicar.com" => TEST_REVERSED.chars().rev().collect::<String>().into_bytes(),
            "setup.exe" => b"MZ".to_vec(),
            "notice.js" => b"WScript.Echo(\"Your results are ready.\");\r\n".to_vec(),
            "record.zq7" => b"no program reads this\r\n".to_vec(),
            _ => Vec::new(),
        }
    }

    impl Program for Desk {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Send(name) => vec![
                    Effect::Log(format!("sent {name}")),
                    Effect::Open(name, sent(name)),
                ],
                Message::Forget => vec![Effect::Forget],
                Message::Handed(name, Ok(())) => vec![Effect::Log(format!("handed {name}"))],
                Message::Handed(name, Err(why)) => {
                    vec![Effect::Log(format!("not handed {name}: {why:?}"))]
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
        started: Instant,
    }

    impl Hand {
        fn log(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{} {line}", self.started.elapsed().as_millis());
            }
        }
    }

    impl Performer<Desk> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Open(name, bytes) => {
                    let messages = messages.clone();
                    pamba_windows::open_received(bytes, &SentName::new(name), move |handed| {
                        let _ = messages.send(Message::Handed(name, handed));
                    });
                }
                Effect::Forget => {
                    let stay = pamba_windows::forget_received();
                    self.log(&format!("forgotten; {} stay", stay.len()));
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

    fn view(_desk: &Desk, messages: &Messages<Message>) -> Window {
        Window::new(
            StackPanel::new()
                .spacing(8.0)
                .margin(Thickness::uniform(16.0))
                .orientation(Orientation::Vertical)
                .children(vec![
                    press(
                        messages,
                        "Open lab results",
                        Message::Send("Lab results 12/2026.pdf"),
                    ),
                    press(messages, "Open note", Message::Send("Note.txt")),
                    press(messages, "Open empty note", Message::Send("Empty.txt")),
                    press(messages, "Open test file", Message::Send("eicar.com")),
                    press(messages, "Open program", Message::Send("setup.exe")),
                    press(messages, "Open script", Message::Send("notice.js")),
                    press(messages, "Open unknown type", Message::Send("record.zq7")),
                    press(messages, "Forget files", Message::Forget),
                ]),
        )
        .title("Received")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("received.log"), PathBuf::from);
        let hand = Hand {
            log,
            started: Instant::now(),
        };
        pamba_windows::run(Desk, vec![Effect::Forget], hand, view)
    }
}
