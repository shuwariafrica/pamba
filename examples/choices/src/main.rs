//! A group of choices that tells the program only her own choice, by value, and takes the keyboard
//! on the choice held.
//!
//! One group of payments stands in the window, with the payment the program holds beside it in
//! words. Each message the program takes is appended, a line each, to the file the first argument
//! names, so the file shows which choices the program was told of: hers alone, and none that a
//! drawing made.
//!
//! The presses beneath it change what the drawing gives the group: a payment held, none, the
//! payments in another order, in an order that keeps Card where it stands, one the group does not
//! offer, one offered twice, and none offered. "Shuffle" has the program draw the payments in its
//! two orders by turns, every 2 ms, until pressed again, so that a choice of hers is told while the
//! program's own drawings stand queued before it; the file names neither those drawings nor the
//! orders they gave.
//! "Ask its place in 2 s" has the program ask the keyboard of the group's place two seconds later,
//! time for her to stand on a choice and press a key there first.
//!
//! On a signed-in Windows desktop, start it with the path of a log, then run the reach example's
//! `hand.ps1` with `steps.txt` beside this crate's manifest. What the hand read of the keyboard's
//! focus after each step is then `expected-answers.txt`, and the log `expected-log.txt`: an ask
//! with nothing chosen lands on the first choice and chooses nothing; her press of Card is told;
//! an ask from outside lands on Card; an ask while she stands on Card leaves her there, told
//! nothing; the program's own holds tell nothing; Shift+Tab into the group lands on Card and her
//! arrow moves to On account and is told; and drawings that move On account, keep it in place, and
//! hold nothing while reordering tell nothing, each ask landing on what is held, else on the first.
//! Run at every move of the reactor's pin: the last three rest on how the reactor applies a
//! drawing's items and position together.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("choices draws Windows' radio buttons, and runs there alone");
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
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, StackPanel, TextBlock, ThemeBrush, Thickness, View, WindowPlacement,
        WindowVisuals, choice_group,
    };
    use pamba_windows::{Fault, Messages, Window};

    /// How long after the press the program asks the keyboard of the group's place.
    const ASK_AFTER: Duration = Duration::from_secs(2);

    /// How often the shuffle draws the payments in its other order.
    const SHUFFLE_EVERY: Duration = Duration::from_millis(2);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        Payment,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Payment {
        Cash,
        Card,
        Account,
        Voucher,
    }

    /// What the drawing offers the group.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Offer {
        Three,
        Reordered,
        CardInPlace,
        CashTwice,
        Nothing,
    }

    struct Choices {
        held: Option<Payment>,
        offer: Offer,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Chosen(Payment),
        Hold(Option<Payment>),
        Offer(Offer),
        Shuffled(Offer),
        Shuffle,
        AskLater,
        Ask,
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        Shuffle,
        AskLater,
        Ask,
    }

    impl Program for Choices {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Chosen(payment) => {
                    self.held = Some(payment);
                    vec![Effect::Note(format!("her choice: {payment:?}"))]
                }
                Message::Hold(held) => {
                    self.held = held;
                    vec![Effect::Note(format!("the program holds {held:?}"))]
                }
                Message::Offer(offer) => {
                    self.offer = offer;
                    vec![Effect::Note(format!("the drawing offers {offer:?}"))]
                }
                Message::Shuffled(offer) => {
                    self.offer = offer;
                    Vec::new()
                }
                Message::Shuffle => vec![Effect::Shuffle],
                Message::AskLater => vec![Effect::AskLater],
                Message::Ask => vec![
                    Effect::Note("the program asks the group's place".to_owned()),
                    Effect::Ask,
                ],
            }
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Choices {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
        /// Whether the shuffle runs, where one was started.
        shuffling: Option<Arc<AtomicBool>>,
    }

    impl Hand {
        fn note(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }

        /// Starts the shuffle, or stops the one running.
        fn shuffle(&mut self, messages: &Sender<Message>) {
            if let Some(running) = self.shuffling.take() {
                running.store(false, Ordering::Relaxed);
                self.note("the shuffle stops");
                return;
            }
            let running = Arc::new(AtomicBool::new(true));
            self.shuffling = Some(Arc::clone(&running));
            self.note("the shuffle starts");
            let messages = messages.clone();
            thread::spawn(move || {
                let orders = [Offer::Three, Offer::Reordered];
                let mut turn = 0;
                while running.load(Ordering::Relaxed) {
                    thread::sleep(SHUFFLE_EVERY);
                    turn = (turn + 1) % orders.len();
                    if let Some(offer) = orders.get(turn)
                        && messages.send(Message::Shuffled(*offer)).is_err()
                    {
                        return;
                    }
                }
            });
        }
    }

    impl Performer<Choices> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Note(line) => self.note(&line),
                Effect::Shuffle => self.shuffle(messages),
                Effect::AskLater => {
                    let messages = messages.clone();
                    thread::spawn(move || {
                        thread::sleep(ASK_AFTER);
                        let _ = messages.send(Message::Ask);
                    });
                }
                Effect::Ask => pamba_windows::focus(Place::Payment),
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn offered(offer: Offer) -> Vec<(Payment, &'static str)> {
        match offer {
            Offer::Three => vec![
                (Payment::Cash, "Cash"),
                (Payment::Card, "Card"),
                (Payment::Account, "On account"),
            ],
            Offer::Reordered => vec![
                (Payment::Account, "On account"),
                (Payment::Cash, "Cash"),
                (Payment::Card, "Card"),
            ],
            Offer::CardInPlace => vec![
                (Payment::Account, "On account"),
                (Payment::Card, "Card"),
                (Payment::Cash, "Cash"),
            ],
            Offer::CashTwice => vec![
                (Payment::Cash, "Cash"),
                (Payment::Card, "Card"),
                (Payment::Cash, "Notes"),
            ],
            Offer::Nothing => Vec::new(),
        }
    }

    /// The group, holding the payment the program holds where it offers it; where it does not,
    /// holding none, with the program's own words beside it.
    fn group(choices: &Choices, messages: &Messages<Message>) -> (View, String) {
        let group = choice_group(offered(choices.offer))
            .automation_name("Payment")
            .element_ref(&pamba_windows::named(Place::Payment))
            .on_chosen(messages.callback(Message::Chosen));
        match group.choosing(choices.held) {
            Ok(group) => (group.into(), format!("Held: {:?}", choices.held)),
            Err(refused) => {
                let words = format!("Held: {:?}, which the group does not offer", refused.held());
                (refused.offered().into(), words)
            }
        }
    }

    fn press(words: &str, message: Message, messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name(words)
            .on_click(messages.message(message))
            .content(words)
            .into()
    }

    fn view(choices: &Choices, messages: &Messages<Message>) -> Window {
        let (group, held) = group(choices, messages);
        let content = StackPanel::new().spacing(12.0).children((
            group,
            TextBlock::new().text(held),
            press("Hold Card", Message::Hold(Some(Payment::Card)), messages),
            press("Hold nothing", Message::Hold(None), messages),
            press(
                "Hold Voucher",
                Message::Hold(Some(Payment::Voucher)),
                messages,
            ),
            press("Offer three", Message::Offer(Offer::Three), messages),
            press("Reorder", Message::Offer(Offer::Reordered), messages),
            press(
                "Reorder, Card in place",
                Message::Offer(Offer::CardInPlace),
                messages,
            ),
            press("Shuffle", Message::Shuffle, messages),
            press(
                "Offer Cash twice",
                Message::Offer(Offer::CashTwice),
                messages,
            ),
            press("Offer nothing", Message::Offer(Offer::Nothing), messages),
            press("Ask its place in 2 s", Message::AskLater, messages),
        ));
        let content = Border::new()
            .background(ThemeBrush::SolidBackground)
            .padding(Thickness::uniform(16.0))
            .content(content);
        Window::new(content)
            .title("Choices")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 100,
                y: 100,
                width: 520,
                height: 760,
                maximized: false,
            }))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("choices.log"), PathBuf::from);
        let hand = Hand {
            log,
            shuffling: None,
        };
        hand.note("choices starts: holds nothing, offers three");
        let choices = Choices {
            held: None,
            offer: Offer::Three,
        };
        pamba_windows::run(choices, Vec::new(), hand, view)
    }
}
