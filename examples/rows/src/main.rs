//! A row of acts that folds into its menu by Windows' measure.
//!
//! A pane of a width the program sets holds a row of five acts with an item of its own. The presses
//! beneath the pane set its width, and change what the row's fold reads: the acts' fold orders, one act's
//! words, the first act there or not, and Charge's sign; "Draw again" draws it all as it was. Each
//! act pressed, and each change, is appended a line each to the file the first argument names; an
//! act's press she cannot have seen is written `unseen` and taken nothing of.
//!
//! On a signed-in Windows desktop, start it with the path of a log, then run the presses example's
//! `facts.ps1` hand with `steps.txt` beside this crate's manifest: its pictures show the row at
//! each width and after each change.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("rows draws Windows' command bar and grid, and runs there alone");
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

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, StackPanel, Symbol, ThemeBrush, Thickness, View, WindowPlacement,
        WindowVisuals, act, act_row,
    };
    use pamba_windows::{Fault, Messages, Window};

    struct Rows {
        width: f64,
        /// The changes made to the row, each until pressed again.
        changed: Vec<Change>,
    }

    impl Rows {
        fn has(&self, change: Change) -> bool {
            self.changed.contains(&change)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Change {
        /// Print and Refund swap their fold orders.
        Reorder,
        /// Discount's words grow.
        Lengthen,
        /// Charge is not drawn.
        DropFirst,
        /// Charge has no sign.
        Unsign,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Act(&'static str),
        Unseen(&'static str),
        Width(f64),
        Toggle(Change),
        DrawAgain,
    }

    impl Program for Rows {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            let note = match message {
                Message::Act(words) => format!("pressed {words}"),
                Message::Unseen(words) => format!("unseen {words}"),
                Message::Width(width) => {
                    self.width = width;
                    format!("the pane is {width} wide")
                }
                Message::Toggle(change) => {
                    if self.has(change) {
                        self.changed.retain(|made| *made != change);
                    } else {
                        self.changed.push(change);
                    }
                    format!("{change:?} {}", self.has(change))
                }
                Message::DrawAgain => "drawn again as it was".to_owned(),
            };
            vec![note]
        }
    }

    impl Pressed for Rows {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }

        // Each act's press she cannot have seen is told apart in the log, not taken.
        fn unseen(&self, press: Message) -> Option<Message> {
            match press {
                Message::Act(words) => Some(Message::Unseen(words)),
                _ => None,
            }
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

    impl Performer<Rows> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, note: String, _messages: &Sender<Message>) {
            self.note(&note);
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn row(rows: &Rows, messages: &Messages<Message>) -> View {
        let (print, refund) = if rows.has(Change::Reorder) {
            (2, 1)
        } else {
            (1, 2)
        };
        let charge = act("Charge", messages.press(Message::Act("Charge")));
        let charge = if rows.has(Change::Unsign) {
            charge
        } else {
            charge.sign(Symbol::Accept)
        };
        let discount = if rows.has(Change::Lengthen) {
            "Discount for a returning client"
        } else {
            "Discount"
        };
        let acts = [
            charge,
            act("Refund", messages.press(Message::Act("Refund"))).fold_order(refund),
            act("Print", messages.press(Message::Act("Print")))
                .sign(Symbol::Print)
                .fold_order(print),
            act(discount, messages.press(Message::Act("Discount"))),
            act("Edit", messages.press(Message::Act("Edit"))).sign(Symbol::Edit),
        ];
        let skip = usize::from(rows.has(Change::DropFirst));
        act_row(acts.into_iter().skip(skip))
            .menu([act("Void", messages.press(Message::Act("Void"))).sign(Symbol::Cancel)])
            .automation_name("Sale")
            .into()
    }

    fn press(words: &str, message: Message, messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name(words)
            .on_click(messages.message(message))
            .content(words)
            .into()
    }

    fn view(rows: &Rows, messages: &Messages<Message>) -> Window {
        let pane = Border::new()
            .width(rows.width)
            .background(ThemeBrush::SolidBackground)
            .content(row(rows, messages));
        let presses = StackPanel::new().spacing(8.0).children((
            press("Wide", Message::Width(900.0), messages),
            press("Middle", Message::Width(500.0), messages),
            press("Narrow", Message::Width(300.0), messages),
            press(
                "Swap the orders",
                Message::Toggle(Change::Reorder),
                messages,
            ),
            press(
                "Lengthen Discount",
                Message::Toggle(Change::Lengthen),
                messages,
            ),
            press(
                "Drop the first act",
                Message::Toggle(Change::DropFirst),
                messages,
            ),
            press("Unsign Charge", Message::Toggle(Change::Unsign), messages),
            press("Draw again", Message::DrawAgain, messages),
        ));
        let content = Border::new()
            .padding(Thickness::uniform(16.0))
            .content(StackPanel::new().spacing(24.0).children((pane, presses)));
        Window::new(content)
            .title("Rows")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 40,
                y: 40,
                width: 980,
                height: 900,
                maximized: false,
            }))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("rows.log"), PathBuf::from);
        let hand = Hand { log };
        hand.note("rows starts: 900 wide");
        let rows = Rows {
            width: 900.0,
            changed: Vec::new(),
        };
        pamba_windows::run(rows, Vec::new(), hand, view)
    }
}
