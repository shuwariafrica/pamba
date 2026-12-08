//! A deck of a day, a visit, a receipt and notes, on a desktop.
//!
//! The day is forty rows in a scrolling area; the visit is a field, its foremost act "Mark
//! finished", where the part begins, and "Close", which takes the visit out and brings the day
//! forward as Ctrl+W would; the receipt is a document Windows' web view shows, and begins at "Mark
//! finished", which is drawn in the visit and not in it; the notes begin at a name drawn nowhere.
//! One is in front. Above the deck: "Show day", "Show visit", "Show receipt" and "Show notes",
//! which bring a part forward as her presses do and move the deck's count of her acts; "Day by
//! news", which brings the day forward 1.5 s later as news would; and a field, "Outside", where
//! typing a part's number (1 the day, 2 the visit, 3 the receipt, 4 the notes) brings that part
//! forward as finding it would, with no count moved. Inside
//! each part, "Next" brings the next part forward from within it; in the day, "Write words" brings
//! the visit forward and asks the keyboard to its field. The day and the visit are drawn from
//! their input, which never changes, so out of sight they are kept. Each step, each slip told and
//! each time the document stands is appended, a line each, to the file the first argument names.
//! A fifth part, the pay part, is a row of acts drawn anew at each drawing that begins at its act
//! "Take payment"; "Show pay" and the number 5 bring it forward. A second argument, "visit",
//! "receipt" or "pay", puts that part in front at the first drawing in place of the day, and "pay"
//! also makes the window begin at "Take payment"; "nowhere" keeps the day in front and makes the
//! window begin at a name no drawing gives; a third, "navigation", holds the deck in a
//! navigation view's content, whose template comes after the window first takes the keyboard.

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
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, NavigationView, NavigationViewBackButtonVisible,
        NavigationViewPaneDisplayMode, Orientation, Part, ScrollViewer, StackPanel, TextBox,
        Thickness, View, act, act_row, deck,
    };
    use pamba_windows::{Fault, Messages, Nameable as _, Told, Unshown, Window};

    const RECEIPT: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <title>Receipt 0042</title></head><body><h1>Receipt 0042</h1>\
        <p>Therapeutic massage, 60 min: 3,000.00</p></body></html>";

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Paper;

    /// The names the drawing gives the places parts begin at.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Spot {
        /// The visit's foremost act.
        Mark,
        /// The visit's field.
        Words,
        /// A name no drawing gives.
        Nowhere,
        /// The pay part's act, in its row of acts.
        Pay,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Front {
        Day,
        Visit,
        Receipt,
        Notes,
        Pay,
    }

    impl Front {
        const fn key(self) -> &'static str {
            match self {
                Self::Day => "day",
                Self::Visit => "visit",
                Self::Receipt => "receipt",
                Self::Notes => "notes",
                Self::Pay => "pay",
            }
        }

        const fn next(self) -> Self {
            match self {
                Self::Day => Self::Visit,
                Self::Visit => Self::Receipt,
                Self::Receipt | Self::Notes | Self::Pay => Self::Day,
            }
        }

        fn numbered(text: &str) -> Option<Self> {
            match text {
                "1" => Some(Self::Day),
                "2" => Some(Self::Visit),
                "3" => Some(Self::Receipt),
                "4" => Some(Self::Notes),
                "5" => Some(Self::Pay),
                _ => None,
            }
        }
    }

    struct Desk {
        front: Front,
        /// How many times her acts have brought a part forward.
        brought: u64,
        /// Whether the visit is open: "Close" takes it out of the deck.
        visit_open: bool,
        receipt: Arc<[u8]>,
        /// Whether the deck stands in a navigation view's content.
        navigation: bool,
        /// Where the window begins, where the drawing says.
        begins: Option<Spot>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        /// Her act brings a part forward.
        Show(Front),
        /// News brings a part forward.
        Brought(Front),
        DayByNews,
        /// She typed in "Outside".
        Typed(String),
        /// She closed the visit.
        Close,
        /// She chose to write in the visit from the day: the visit comes forward and the
        /// keyboard is asked to its field.
        WriteWords,
        Told(String),
        Shown(Result<(), Unshown>),
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        Later(Front),
        Focus(Spot),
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
                    self.brought += 1;
                    self.visit_open |= front == Front::Visit;
                    vec![Effect::Note(format!("front {}", front.key()))]
                }
                Message::Brought(front) => {
                    self.front = front;
                    vec![Effect::Note(format!("front {} by news", front.key()))]
                }
                Message::DayByNews => vec![Effect::Later(Front::Day)],
                Message::Typed(text) => match Front::numbered(&text) {
                    Some(front) if front != self.front => {
                        self.front = front;
                        vec![Effect::Note(format!("front {} by typing", front.key()))]
                    }
                    _ => Vec::new(),
                },
                Message::Close => {
                    self.visit_open = false;
                    self.front = Front::Day;
                    self.brought += 1;
                    vec![Effect::Note("visit closed, front day".to_owned())]
                }
                Message::WriteWords => {
                    self.front = Front::Visit;
                    self.brought += 1;
                    self.visit_open = true;
                    vec![
                        Effect::Note("front visit, asking Words".to_owned()),
                        Effect::Focus(Spot::Words),
                    ]
                }
                Message::Told(line) => vec![Effect::Note(format!("told: {line}"))],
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
                Effect::Focus(spot) => pamba_windows::focus(spot),
                Effect::Later(front) => {
                    let messages = messages.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(1500));
                        // Where the loop has ended there is no window to tell.
                        let _ = messages.send(Message::Brought(front));
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// The deck, in a navigation view's content where `navigation`.
    fn held(navigation: bool, deck: View) -> View {
        if !navigation {
            return deck;
        }
        NavigationView::new()
            .pane_display_mode(NavigationViewPaneDisplayMode::LeftMinimal)
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .is_pane_toggle_button_visible(false)
            .always_show_header(false)
            .content(deck)
            .into()
    }

    fn press(messages: &Messages<Message>, name: String, message: Message) -> View {
        Button::new()
            .automation_name(name.as_str())
            .on_click(messages.press(message))
            .content(name)
            .into()
    }

    fn next(messages: &Messages<Message>, front: Front) -> View {
        press(
            messages,
            format!("Next ({})", front.key()),
            Message::Show(front.next()),
        )
    }

    /// The day, drawn from nothing that changes: kept while out of sight.
    fn day(messages: &Messages<Message>) -> View {
        let rows: Vec<View> = [
            next(messages, Front::Day),
            press(messages, "Write words".to_owned(), Message::WriteWords),
        ]
        .into_iter()
        .chain((1..=40).map(|n| press(messages, format!("Row {n}"), Message::Show(Front::Day))))
        .collect();
        ScrollViewer::new()
            .height(420.0)
            .automation_name("The day")
            .content(StackPanel::new().spacing(4.0).children(rows))
            .into()
    }

    /// The pay part: a row of acts whose first, "Take payment", is where the part begins. Drawn
    /// anew at each drawing.
    fn pay(messages: &Messages<Message>) -> View {
        act_row([
            act("Take payment", messages.press(Message::Show(Front::Day))).named(Spot::Pay),
            act("Hold the sale", messages.press(Message::Show(Front::Day))),
        ])
        .into()
    }

    /// The visit, drawn from nothing that changes: kept while out of sight.
    fn visit(messages: &Messages<Message>) -> View {
        StackPanel::new()
            .spacing(8.0)
            .children(vec![
                TextBox::new()
                    .width(300.0)
                    .automation_name("Words")
                    .named(Spot::Words),
                Button::new()
                    .automation_name("Mark finished")
                    .on_click(messages.press(Message::Show(Front::Day)))
                    .content("Mark finished")
                    .named(Spot::Mark),
                press(messages, "Close".to_owned(), Message::Close),
                next(messages, Front::Visit),
            ])
            .into()
    }

    fn view(desk: &Desk, messages: &Messages<Message>) -> Window {
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(vec![
                press(messages, "Show day".to_owned(), Message::Show(Front::Day)),
                press(
                    messages,
                    "Show visit".to_owned(),
                    Message::Show(Front::Visit),
                ),
                press(
                    messages,
                    "Show receipt".to_owned(),
                    Message::Show(Front::Receipt),
                ),
                press(
                    messages,
                    "Show notes".to_owned(),
                    Message::Show(Front::Notes),
                ),
                press(messages, "Show pay".to_owned(), Message::Show(Front::Pay)),
                press(messages, "Day by news".to_owned(), Message::DayByNews),
                TextBox::new()
                    .width(200.0)
                    .automation_name("Outside")
                    .on_text_changed(
                        messages.callback(|text: Rc<str>| Message::Typed(text.to_string())),
                    )
                    .into(),
            ]);
        let receipt = StackPanel::new().spacing(8.0).children(vec![
            next(messages, Front::Receipt),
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
        let notes = StackPanel::new().spacing(8.0).children(vec![
            press(messages, "Note".to_owned(), Message::Show(Front::Notes)),
            next(messages, Front::Notes),
        ]);
        let parts = deck(
            desk.front.key(),
            [
                Some(Part::of(Front::Day.key(), (), messages, |(), messages| {
                    day(messages)
                })),
                desk.visit_open.then(|| {
                    Part::of(Front::Visit.key(), (), messages, |(), messages| {
                        visit(messages)
                    })
                    .begins_at(Spot::Mark)
                }),
                Some(Part::new(Front::Receipt.key(), receipt).begins_at(Spot::Mark)),
                Some(Part::new(Front::Notes.key(), notes).begins_at(Spot::Nowhere)),
                Some(Part::new(Front::Pay.key(), pay(messages)).begins_at(Spot::Pay)),
            ]
            .into_iter()
            .flatten(),
        )
        .brought(desk.brought);
        let parts = held(desk.navigation, parts.into());
        let window = Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![presses.into(), parts]),
        )
        .title("Deck")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())));
        match desk.begins {
            Some(spot) => window.begins_at(spot),
            None => window,
        }
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("deck.log"), PathBuf::from);
        let mut arguments = std::env::args().skip(2);
        let first = arguments.next();
        let front = match first.as_deref() {
            Some("visit") => Front::Visit,
            Some("receipt") => Front::Receipt,
            Some("pay") => Front::Pay,
            _ => Front::Day,
        };
        let begins = match first.as_deref() {
            Some("pay") => Some(Spot::Pay),
            Some("nowhere") => Some(Spot::Nowhere),
            _ => None,
        };
        let desk = Desk {
            front,
            brought: 0,
            visit_open: true,
            receipt: Arc::from(RECEIPT.as_bytes()),
            navigation: arguments.next().as_deref() == Some("navigation"),
            begins,
        };
        pamba_windows::run(desk, Vec::new(), Hand { log }, view)
    }
}
