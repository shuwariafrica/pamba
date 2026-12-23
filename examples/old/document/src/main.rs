//! A document a program on Pamba holds, shown inert and printed, on a desktop.
//!
//! It draws one document with presses beside it: to print it on a named printer or Windows'
//! default, as it is, in two copies, only some of its pages, landscape, with runs that overlap or
//! say a page twice, or with a page it does not have; to list the printers this computer holds; to open Windows' printer settings; to give the
//! document other bytes; and to put it away and bring it back. Every thing it is told - that the document stands or why it does not, what came of each
//! print, and the printers listed - is appended, a line each, to the file its first argument
//! names.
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
    use pamba_windows::{
        Copies, Fault, Installed, Messages, PageOrientation, Pages, Print, Printer, SettingsPage,
        Unlisted, Unprinted, Unshown, Window,
    };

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

    /// What a press asks a print to put on paper.
    #[derive(Clone, Copy, Debug)]
    enum Way {
        AsItIs,
        TwoCopies,
        /// The third page and on, and the first: given out of order, printed in order.
        FirstAndThirdOn,
        Landscape,
        /// A page the carried documents do not have.
        PastTheEnd,
        /// A run from a page the carried documents have to one they do not.
        RunPastTheEnd,
        /// Pages 1 to 2 and 2 to 3: printed once each.
        Overlapping,
        /// Page 2, said twice: printed once.
        PageTwice,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Shown(Result<(), Unshown>),
        Print(Way),
        Other,
        PutAway,
        BringBack,
        Printed(Result<(), Unprinted>),
        List,
        Listed(Result<Vec<Installed>, Unlisted>),
        Settings,
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        Print(Print),
        List,
        Settings,
    }

    fn note(said: &str) -> Vec<Effect> {
        vec![Effect::Note(said.to_owned())]
    }

    fn asked(print: Print) -> Vec<Effect> {
        vec![
            Effect::Note(format!("asked to print: {print:?}")),
            Effect::Print(print),
        ]
    }

    impl Shows {
        fn print(&self, way: Way) -> Print {
            let print = Print::to(self.printer.clone());
            match way {
                Way::AsItIs => print,
                Way::TwoCopies => match Copies::new(2) {
                    Some(two) => print.copies(two),
                    None => print,
                },
                Way::FirstAndThirdOn => {
                    print.pages(Pages::onward(3).into_iter().chain(Pages::one(1)))
                }
                Way::Landscape => print.orientation(PageOrientation::Landscape),
                Way::PastTheEnd => print.pages(Pages::one(4)),
                Way::RunPastTheEnd => print.pages(Pages::between(2, 99)),
                Way::Overlapping => {
                    print.pages(Pages::between(1, 2).into_iter().chain(Pages::between(2, 3)))
                }
                Way::PageTwice => print.pages(Pages::one(2).into_iter().chain(Pages::one(2))),
            }
        }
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
                Message::Print(way) => asked(self.print(way)),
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
                Message::Printed(Ok(())) => note("printed: Windows took it"),
                Message::Printed(Err(why)) => vec![Effect::Note(format!("not printed: {why}"))],
                Message::List => vec![
                    Effect::Note("asked for the printers".to_owned()),
                    Effect::List,
                ],
                Message::Listed(Ok(printers)) => {
                    let mut said = vec![Effect::Note(format!("printers: {}", printers.len()))];
                    said.extend(printers.iter().map(|printer| {
                        Effect::Note(format!(
                            "printer \"{}\" {:?}{}",
                            printer.name,
                            printer.kind,
                            if printer.default { " default" } else { "" }
                        ))
                    }));
                    said
                }
                Message::Listed(Err(why)) => vec![Effect::Note(format!("not listed: {why}"))],
                Message::Settings => vec![Effect::Settings],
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
                Effect::Print(print) => {
                    let messages = messages.clone();
                    pamba_windows::print(Paper, print, move |printed| {
                        // Where the loop has ended there is no window to tell.
                        let _ = messages.send(Message::Printed(printed));
                    });
                }
                Effect::List => {
                    let messages = messages.clone();
                    pamba_windows::printers(move |listed| {
                        // Where the loop has ended there is no window to tell.
                        let _ = messages.send(Message::Listed(listed));
                    });
                }
                Effect::Settings => self.note(&match pamba_windows::open_settings(
                    SettingsPage::Printers,
                ) {
                    Ok(()) => "printer settings opened".to_owned(),
                    Err(why) => format!("printer settings not opened: {why}"),
                }),
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(shows: &Shows, messages: &Messages<Message>) -> Window {
        let press = |name: &'static str, message: Message| -> View {
            Button::new()
                .width(170.0)
                .height(32.0)
                .automation_name(name)
                .on_click(messages.press(message))
                .content(name)
                .into()
        };
        let prints = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children(vec![
                press("Print", Message::Print(Way::AsItIs)),
                press("Print two copies", Message::Print(Way::TwoCopies)),
                press("Print page 1, 3 on", Message::Print(Way::FirstAndThirdOn)),
                press("Print landscape", Message::Print(Way::Landscape)),
            ]);
        let pages = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children(vec![
                press("Print page 4", Message::Print(Way::PastTheEnd)),
                press("Print pages 2 to 99", Message::Print(Way::RunPastTheEnd)),
                press("Print pages 1-2, 2-3", Message::Print(Way::Overlapping)),
                press("Print page 2 twice", Message::Print(Way::PageTwice)),
            ]);
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children(vec![
                press("Printers", Message::List),
                press("Printer settings", Message::Settings),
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
                .height(512.0)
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
            .children(vec![prints.into(), pages.into(), presses.into(), paper]);
        Window::new(content)
            .title("Document")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 300,
                y: 120,
                width: 980,
                height: 750,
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
            asked(shows.print(Way::AsItIs))
        } else {
            Vec::new()
        };
        pamba_windows::run(shows, first, hand, view)
    }
}
