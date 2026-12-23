//! Receipts given one after another in one launch, each in a part of a deck, on a desktop.
//!
//! The deck holds the day and, while one is open, a receipt: a document Windows' web view shows,
//! named by its number. Above the deck, "Issue receipt" opens the next receipt in a part of its
//! own and brings it forward; "Close document" takes the open receipt's part out of the deck and
//! brings the day forward. Each step and each time a receipt stands, or why it does not, is
//! appended, a line each, to the file the first argument names.
//!
//! ```text
//! receipts <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("receipts runs on Windows alone");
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
    use std::sync::Arc;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, Orientation, Part, StackPanel, TextBlock, Thickness, View, deck,
    };
    use pamba_windows::{Fault, Messages, Told, Unshown, Window};

    /// A receipt's document, named by its number.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Receipt(u32);

    struct Desk {
        /// How many receipts have been issued.
        issued: u32,
        /// The receipt open in the deck, with its bytes.
        open: Option<(u32, Arc<[u8]>)>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Issue,
        Close,
        Shown(u32, Result<(), Unshown>),
        Told(String),
    }

    impl Program for Desk {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            match message {
                Message::Issue => {
                    self.issued += 1;
                    let number = self.issued;
                    let html = format!(
                        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
                         <title>Receipt {number}</title></head><body><h1>Receipt {number}</h1>\
                         <p>Body lotion: 900.00</p><p>Paid in cash: 1,000.00</p></body></html>"
                    );
                    self.open = Some((number, Arc::from(html.into_bytes())));
                    vec![format!("receipt {number} issued")]
                }
                Message::Close => match self.open.take() {
                    Some((number, _)) => vec![format!("receipt {number} closed")],
                    None => vec!["nothing open to close".to_owned()],
                },
                Message::Shown(number, Ok(())) => vec![format!("receipt {number} stands")],
                Message::Shown(number, Err(why)) => {
                    vec![format!("receipt {number} not shown: {why}")]
                }
                Message::Told(told) => vec![format!("told: {told}")],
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

    impl Performer<Desk> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, line: String, _messages: &Sender<Message>) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(messages: &Messages<Message>, name: &'static str, message: Message) -> View {
        Button::new()
            .width(170.0)
            .height(32.0)
            .automation_name(name)
            .on_click(messages.press(message))
            .content(name)
            .into()
    }

    fn view(desk: &Desk, messages: &Messages<Message>) -> Window {
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(vec![
                press(messages, "Issue receipt", Message::Issue),
                press(messages, "Close document", Message::Close),
            ]);
        let day = Part::new("day", TextBlock::new().text("The day"));
        let receipt = desk.open.as_ref().map(|(number, html)| {
            let number = *number;
            Part::new(
                format!("receipt {number}"),
                Border::new().width(600.0).height(380.0).content(
                    pamba_windows::document(Receipt(number), Arc::clone(html))
                        .automation_name(format!("Receipt {number}"))
                        .on_shown(messages.callback(move |shown: Result<(), Unshown>| {
                            Message::Shown(number, shown)
                        })),
                ),
            )
        });
        let front = desk.open.as_ref().map_or_else(
            || "day".to_owned(),
            |(number, _)| format!("receipt {number}"),
        );
        let parts = deck(front, std::iter::once(day).chain(receipt));
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![presses.into(), parts.into()]),
        )
        .title("Receipts")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("receipts.log"), PathBuf::from);
        let desk = Desk {
            issued: 0,
            open: None,
        };
        pamba_windows::run(desk, Vec::new(), Hand { log }, view)
    }
}
