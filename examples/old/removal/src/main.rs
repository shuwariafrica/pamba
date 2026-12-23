//! Where the keyboard goes when news takes out, makes anew or reorders what holds it.
//!
//! The band holds the find box, where the window begins, and presses that each send news a moment
//! later: card 3 taken out after the program's ask put the keyboard on it; card 3 taken out; every
//! card and the payment list made anew under their names, the cards turned one place round; the
//! cards reversed; and the row's named act "Issue receipt" given an act before it and new words,
//! after an ask put the keyboard on it. A control made anew under its name keeps the keyboard; a
//! card the program put the keyboard on, taken out, sends it where the window begins, and one she
//! brought it to sends it to the next card.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("removal runs on Windows alone");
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
    use std::thread;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Button, ComboBox, Orientation, Part, StackPanel, TextBox, Thickness, View, act, act_row,
        deck, keyed,
    };
    use pamba_windows::{Fault, Messages, Nameable as _, Window};

    /// How long after a press its news comes: time for the hand to move the keyboard first.
    const LATER: Duration = Duration::from_millis(2500);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        Find,
        Card(u8),
        Payment,
        Pay,
        Receipt,
    }

    struct Cards {
        order: Vec<u8>,
        /// How many times the cards have been made anew: part of each card's key.
        made: u64,
        /// Whether the row holds an act before its named acts, and the receipt's words its sum.
        row_changed: bool,
    }

    #[derive(Clone, Copy, Debug)]
    enum Message {
        AskThenTakeOut,
        TakeOutLater,
        RemakeLater,
        ReverseLater,
        AskReceiptThenChangeRow,
        ChangeRow,
        TakeOut,
        Remake,
        Reverse,
        Reset,
    }

    #[derive(Debug)]
    enum Effect {
        Note(&'static str),
        Focus(Place),
        Later(Message),
    }

    impl Program for Cards {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::AskThenTakeOut => vec![
                    Effect::Note("asked card 3, taking it out later"),
                    Effect::Focus(Place::Card(3)),
                    Effect::Later(Message::TakeOut),
                ],
                Message::TakeOutLater => vec![
                    Effect::Note("taking card 3 out later"),
                    Effect::Later(Message::TakeOut),
                ],
                Message::RemakeLater => vec![
                    Effect::Note("making the cards anew later"),
                    Effect::Later(Message::Remake),
                ],
                Message::ReverseLater => vec![
                    Effect::Note("reversing later"),
                    Effect::Later(Message::Reverse),
                ],
                Message::AskReceiptThenChangeRow => vec![
                    Effect::Note("asked the receipt, changing the row later"),
                    Effect::Focus(Place::Receipt),
                    Effect::Later(Message::ChangeRow),
                ],
                Message::ChangeRow => {
                    self.row_changed = true;
                    vec![Effect::Note("news: row changed")]
                }
                Message::TakeOut => {
                    self.order.retain(|card| *card != 3);
                    vec![Effect::Note("news: card 3 taken out")]
                }
                Message::Remake => {
                    self.made += 1;
                    // Card 3 is made anew one place earlier, so the keyboard kept on it is kept by
                    // its name and not by its place.
                    self.order.rotate_left(1);
                    vec![Effect::Note("news: cards made anew")]
                }
                Message::Reverse => {
                    self.order.reverse();
                    vec![Effect::Note("news: cards reversed")]
                }
                Message::Reset => {
                    self.order = vec![1, 2, 3, 4, 5];
                    self.row_changed = false;
                    vec![Effect::Note("reset")]
                }
            }
        }
    }

    impl Pressed for Cards {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Cards> for Hand {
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
                Effect::Focus(place) => pamba_windows::focus(place),
                Effect::Later(message) => {
                    let messages = messages.clone();
                    thread::spawn(move || {
                        thread::sleep(LATER);
                        let _ = messages.send(message);
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(cards: &Cards, messages: &Messages<Message>) -> Window {
        let press = |name: &'static str, message: Message| -> View {
            Button::new()
                .automation_name(name)
                .on_click(messages.message(message))
                .content(name)
                .into()
        };
        let band = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(vec![
                press("Online", Message::Reset),
                TextBox::new()
                    .automation_name("Find")
                    .width(160.0)
                    .named(Place::Find),
                press("Ask card 3, take it out later", Message::AskThenTakeOut),
                press("Take card 3 out later", Message::TakeOutLater),
                press("Make the cards anew later", Message::RemakeLater),
                press("Reverse later", Message::ReverseLater),
                press(
                    "Ask the receipt, change the row later",
                    Message::AskReceiptThenChangeRow,
                ),
                press("Reset", Message::Reset),
            ]);
        let mut acts = Vec::new();
        if cards.row_changed {
            acts.push(act("Void", messages.press(Message::Reset)));
        }
        acts.push(act("Pay", messages.press(Message::Reset)).named(Place::Pay));
        let receipt = if cards.row_changed {
            "Issue receipt KES 500"
        } else {
            "Issue receipt"
        };
        acts.push(act(receipt, messages.press(Message::Reset)).named(Place::Receipt));
        acts.push(act("Hold", messages.press(Message::Reset)));
        let row = act_row(acts).automation_name("Sale");
        let payment: View = ComboBox::new()
            .automation_name("Payment")
            .items_source(["Cash", "Card", "On account"])
            .named(Place::Payment);
        let list = StackPanel::new().spacing(4.0).keyed_children(keyed(
            cards
                .order
                .iter()
                .map(|card| {
                    let name = format!("Card {card}");
                    (
                        u64::from(*card) + 1000 * cards.made,
                        Button::new()
                            .automation_name(name.clone())
                            .content(name)
                            .named(Place::Card(*card)),
                    )
                })
                .chain([(900 + 1000 * cards.made, payment)]),
        ));
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![
                    band.into(),
                    deck("cards", [Part::new("cards", list)]).into(),
                    row.into(),
                ]),
        )
        .title("Removal")
        .begins_at(Place::Find)
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("removal.log"), PathBuf::from);
        pamba_windows::run(
            Cards {
                order: vec![1, 2, 3, 4, 5],
                made: 0,
                row_changed: false,
            },
            Vec::new(),
            Hand { log },
            view,
        )
    }
}
