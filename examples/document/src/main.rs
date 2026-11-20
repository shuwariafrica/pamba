//! A document a program on Pamba holds, shown inert and printed, on a desktop.
//!
//! It draws one document with presses beside it: to print it on a named printer or Windows'
//! default, to let her choose a printer, to give the document other bytes, and to put it away and
//! bring it back. Every thing it is told - that the document stands or why it does not, and what
//! came of each print - is appended, a line each, to the file its first argument names.
//!
//! ```text
//! document <log> [<document> [<other document> [<printer> [at-start]]]]
//! ```
//!
//! Each document is a file of HTML, or `-` for the one this program carries. The printer is a
//! name as Windows lists it, or `-` for Windows' default. With `at-start` the document is asked
//! to print by the step that first shows it.
//!
//! It is the proof a move of the web view's package or of the reactor's commit owes: on a
//! signed-in Windows desktop, with a document that tries everything a page can try, the log and
//! a listener on the same machine show that it did nothing.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("document shows a document through Windows' web view, and runs there alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::ffi::OsString;
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::sync::Arc;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, Orientation, StackPanel, TextBlock, Thickness, View, WindowPlacement,
        WindowVisuals,
    };
    use pamba_windows::{Fault, Messages, Printed, Printer, Unprinted, Unshown, Window};

    /// The document this program carries: a receipt as a shop's program would hold it.
    const CARRIED: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <title>Receipt 0042</title><style>body{font:12pt/1.4 system-ui,sans-serif;margin:2em}\
        td.n{text-align:right}</style></head><body><h1>Receipt 0042</h1><table>\
        <tr><td>Therapeutic massage, 60 min</td><td class=\"n\">3,000.00</td></tr>\
        <tr><td>Paid by M-PESA</td><td class=\"n\">3,000.00</td></tr></table>\
        <p>Thank you.</p></body></html>";
    /// The other document it carries, to show that other bytes take the first one's place.
    const OTHER: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <title>Receipt 0043</title></head><body><h1>Receipt 0043</h1>\
        <p>The second document.</p></body></html>";

    /// The one document the drawing names.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Paper;

    struct Shows {
        paper: Arc<[u8]>,
        other: Arc<[u8]>,
        /// Whether the drawing gives the document.
        drawn: bool,
        printer: Printer,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Shown(Result<(), Unshown>),
        Print,
        Choose,
        Other,
        PutAway,
        BringBack,
        Printed(Result<Printed, Unprinted>),
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        Print(Printer),
    }

    fn note(said: &str) -> Vec<Effect> {
        vec![Effect::Note(said.to_owned())]
    }

    fn asked(to: &Printer) -> Vec<Effect> {
        let on = match to {
            Printer::Default => "Windows' default printer".to_owned(),
            Printer::Named(name) => format!("the printer \"{name}\""),
            Printer::Chosen => "the printer she chooses".to_owned(),
        };
        vec![
            Effect::Note(format!("asked to print on {on}")),
            Effect::Print(to.clone()),
        ]
    }

    impl Program for Shows {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Shown(Ok(())) => note("the document stands"),
                Message::Shown(Err(why)) => vec![Effect::Note(format!("not shown: {why}"))],
                Message::Print => asked(&self.printer),
                Message::Choose => asked(&Printer::Chosen),
                Message::Other => {
                    std::mem::swap(&mut self.paper, &mut self.other);
                    note("the document is given other bytes")
                }
                Message::PutAway => {
                    self.drawn = false;
                    note("the document is put away")
                }
                Message::BringBack => {
                    self.drawn = true;
                    note("the document is brought back")
                }
                Message::Printed(Ok(Printed::Sent)) => note("printed: Windows took it"),
                Message::Printed(Ok(Printed::Asked)) => note("printed: Windows' window opened"),
                Message::Printed(Err(why)) => vec![Effect::Note(format!("not printed: {why}"))],
            }
        }
    }

    // Each press's step holds what it comes to; a print's outcome comes after as news.
    impl Pressed for Shows {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Hand {
        fn note(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    impl Performer<Shows> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Note(line) => self.note(&line),
                Effect::Print(to) => {
                    let messages = messages.clone();
                    pamba_windows::print(Paper, to, move |printed| {
                        // Where the loop has ended there is no window to tell.
                        let _ = messages.send(Message::Printed(printed));
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(shows: &Shows, messages: &Messages<Message>) -> Window {
        let press = |name: &'static str, message: Message| -> View {
            Button::new()
                .width(180.0)
                .height(32.0)
                .automation_name(name)
                .on_click(messages.press(message))
                .content(name)
                .into()
        };
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children(vec![
                press("Print", Message::Print),
                press("Choose a printer", Message::Choose),
                press("Other document", Message::Other),
                if shows.drawn {
                    press("Put away", Message::PutAway)
                } else {
                    press("Bring back", Message::BringBack)
                },
            ]);
        let paper: View = if shows.drawn {
            Border::new()
                .width(920.0)
                .height(560.0)
                .content(
                    pamba_windows::document(Paper, Arc::clone(&shows.paper))
                        .automation_name("The document")
                        .on_shown(messages.callback(Message::Shown)),
                )
                .into()
        } else {
            TextBlock::new().text("The document is put away").into()
        };
        let content = StackPanel::new()
            .spacing(12.0)
            .margin(Thickness::uniform(16.0))
            .children(vec![presses.into(), paper]);
        Window::new(content)
            .title("Document")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 300,
                y: 120,
                width: 980,
                height: 700,
                maximized: false,
            }))
    }

    /// The bytes of the file an argument names, or the carried document for `-` and for none.
    fn bytes(argument: Option<&OsString>, carried: &str, hand: &Hand) -> Arc<[u8]> {
        match argument.filter(|argument| argument.as_os_str() != "-") {
            None => Arc::from(carried.as_bytes()),
            Some(path) => match std::fs::read(path) {
                Ok(bytes) => Arc::from(bytes),
                Err(error) => {
                    hand.note(&format!(
                        "{} could not be read ({error}); the carried document is shown",
                        PathBuf::from(path).display()
                    ));
                    Arc::from(carried.as_bytes())
                }
            },
        }
    }

    pub(super) fn run() -> Result<(), Fault> {
        let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
        let log = arguments
            .first()
            .map_or_else(|| PathBuf::from("document.log"), PathBuf::from);
        let hand = Hand { log };
        hand.note("document starts");
        let printer = match arguments.get(3).and_then(|name| name.to_str()) {
            None | Some("-") => Printer::Default,
            Some(name) => Printer::Named(name.to_owned()),
        };
        let at_start = arguments
            .get(4)
            .is_some_and(|argument| argument.as_os_str() == "at-start");
        let shows = Shows {
            paper: bytes(arguments.get(1), CARRIED, &hand),
            other: bytes(arguments.get(2), OTHER, &hand),
            drawn: true,
            printer,
        };
        // The step that first shows the document may be the one that asks for its print.
        let first = if at_start {
            asked(&shows.printer)
        } else {
            Vec::new()
        };
        pamba_windows::run(shows, first, hand, view)
    }
}
