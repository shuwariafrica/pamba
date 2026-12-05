//! A deck of a day, a visit and a receipt, on a desktop.
//!
//! The day is forty rows in a scrolling area; the visit is a field and its foremost act, "Mark
//! finished", where the part begins; the receipt is a document Windows' web view shows. One is in
//! front. Above the deck: "Show day", "Show visit" and "Show receipt", which bring a part forward
//! as her presses do; "Day by news", which brings the day forward 1.5 s later as news would; and a
//! field, "Outside", beside the deck. Inside each part, "Next" brings the next part forward from
//! within it. Each step, and each time the document stands, is appended, a line each, to the file
//! the first argument names.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("deck runs on Windows alone");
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
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, ElementRef, Orientation, Part, ScrollViewer, StackPanel, TextBox,
        Thickness, View, deck,
    };
    use pamba_windows::{Fault, Messages, Unshown, Window};

    const RECEIPT: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <title>Receipt 0042</title></head><body><h1>Receipt 0042</h1>\
        <p>Therapeutic massage, 60 min: 3,000.00</p></body></html>";

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Paper;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Front {
        Day,
        Visit,
        Receipt,
    }

    impl Front {
        const fn key(self) -> &'static str {
            match self {
                Self::Day => "day",
                Self::Visit => "visit",
                Self::Receipt => "receipt",
            }
        }

        const fn next(self) -> Self {
            match self {
                Self::Day => Self::Visit,
                Self::Visit => Self::Receipt,
                Self::Receipt => Self::Day,
            }
        }
    }

    struct Desk {
        front: Front,
        receipt: Arc<[u8]>,
        /// Where the visit begins, kept from one drawing to the next.
        begin: ElementRef,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Show(Front),
        DayByNews,
        Shown(Result<(), Unshown>),
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        Later(Front),
    }

    impl Program for Desk {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Show(front) => {
                    self.front = front;
                    vec![Effect::Note(format!("front {}", front.key()))]
                }
                Message::DayByNews => vec![Effect::Later(Front::Day)],
                Message::Shown(Ok(())) => vec![Effect::Note("the document stands".to_owned())],
                Message::Shown(Err(why)) => vec![Effect::Note(format!("not shown: {why}"))],
            }
        }
    }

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

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Note(line) => {
                    if let Ok(mut file) =
                        OpenOptions::new().create(true).append(true).open(&self.log)
                    {
                        let _ = writeln!(file, "{line}");
                    }
                }
                Effect::Later(front) => {
                    let messages = messages.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(1500));
                        // Where the loop has ended there is no window to tell.
                        let _ = messages.send(Message::Show(front));
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(desk: &Desk, messages: &Messages<Message>) -> Window {
        let press = |name: String, message: Message| -> View {
            Button::new()
                .automation_name(name.as_str())
                .on_click(messages.press(message))
                .content(name)
                .into()
        };
        let next = |front: Front| {
            press(
                format!("Next ({})", front.key()),
                Message::Show(front.next()),
            )
        };
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(vec![
                press("Show day".to_owned(), Message::Show(Front::Day)),
                press("Show visit".to_owned(), Message::Show(Front::Visit)),
                press("Show receipt".to_owned(), Message::Show(Front::Receipt)),
                press("Day by news".to_owned(), Message::DayByNews),
                TextBox::new()
                    .width(200.0)
                    .automation_name("Outside")
                    .into(),
            ]);
        let rows: Vec<View> = std::iter::once(next(Front::Day))
            .chain((1..=40).map(|n| press(format!("Row {n}"), Message::Show(Front::Day))))
            .collect();
        let day = ScrollViewer::new()
            .height(420.0)
            .automation_name("The day")
            .content(StackPanel::new().spacing(4.0).children(rows));
        let visit = StackPanel::new().spacing(8.0).children(vec![
            TextBox::new().width(300.0).automation_name("Words").into(),
            Button::new()
                .automation_name("Mark finished")
                .element_ref(&desk.begin)
                .on_click(messages.press(Message::Show(Front::Day)))
                .content("Mark finished")
                .into(),
            next(Front::Visit),
        ]);
        let receipt = StackPanel::new().spacing(8.0).children(vec![
            next(Front::Receipt),
            Border::new()
                .width(600.0)
                .height(380.0)
                .content(
                    pamba_windows::document(Paper, Arc::clone(&desk.receipt))
                        .automation_name("The receipt")
                        .on_shown(messages.callback(Message::Shown)),
                )
                .into(),
        ]);
        let parts = deck(
            desk.front.key(),
            [
                Part::new(Front::Day.key(), day),
                Part::new(Front::Visit.key(), visit).begins_at(&desk.begin),
                Part::new(Front::Receipt.key(), receipt),
            ],
        );
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![presses.into(), parts.into()]),
        )
        .title("Deck")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("deck.log"), PathBuf::from);
        let desk = Desk {
            front: Front::Day,
            receipt: Arc::from(RECEIPT.as_bytes()),
            begin: ElementRef::new(),
        };
        pamba_windows::run(desk, Vec::new(), Hand { log }, view)
    }
}
