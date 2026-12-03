//! Ctrl+C on something the program gives copies of puts its first copy on the clipboard, protected
//! where it names a person; a box copies its own text, and where nothing gives copies the key does
//! nothing.
//!
//! A client's row gives two copies, her number and then her name, both protected, and holds her
//! line as text its drawing makes selectable, a press, a list, a box holding "xy", and each other
//! kind of field she types in. A sale's row gives its figure, plain, and holds its line as
//! selectable text. A ticket's row gives its number, plain until its press asks the program to
//! protect it two seconds later, and holds its line as selectable text. A press stands outside
//! them. Each message the program takes is appended, a
//! line each, to the file the first argument names, so the file shows what came of each copy the
//! window made, and that a key which found nothing to copy told nothing.
//!
//! On a signed-in Windows desktop, start it with the path of a log, then run the reach example's
//! `hand.ps1` with `steps.txt` beside this crate's manifest. What the hand read after each step is
//! then `expected-answers.txt`, and the log `expected-log.txt`: Ctrl+C and Ctrl+Insert on the
//! client's press copy her number, kept out of clipboard history, and the sale's figure is copied
//! plain; the box copies what is selected in it; the open list copies the row's number; the press
//! outside copies nothing; AltGr+C in the box types its letter and copies nothing; a clipboard
//! another program holds is told; every field she types in copies only her selection there, and
//! nothing with none; the sale's line copies the figure where nothing is selected in it and its
//! own text where all is; the client's line takes no selection, so Ctrl+C after a drag across it
//! copies her number, protected; and the ticket's line, selected while its row was plain, copies
//! its number protected once the row is, and not itself.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("copies puts text on Windows' clipboard, and runs there alone");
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
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        AutoSuggestBox, Border, Button, ComboBox, NumberBox, PasswordBox, RichEditBox, StackPanel,
        TextBlock, TextBox, ThemeBrush, Thickness, View, WindowPlacement, WindowVisuals,
    };
    use pamba_windows::{Copied, Fault, Messages, Uncopied, Window};

    struct Copies {
        /// Whether the ticket's row gives its number protected.
        ticket_protected: bool,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Pressed(&'static str),
        Copied(Result<(), Uncopied>),
        /// The ticket's number is to be given protected two seconds from now.
        ProtectSoon,
        Protect,
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        After(Duration, Message),
    }

    impl Program for Copies {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            let line = match message {
                Message::Pressed(press) => format!("pressed: {press}"),
                Message::Copied(Ok(())) => "copied".to_owned(),
                Message::Copied(Err(why)) => format!("not copied: {why}"),
                Message::ProtectSoon => {
                    return vec![
                        Effect::Note("protecting the ticket soon".to_owned()),
                        Effect::After(Duration::from_secs(2), Message::Protect),
                    ];
                }
                Message::Protect => {
                    self.ticket_protected = true;
                    "the ticket is protected".to_owned()
                }
            };
            vec![Effect::Note(line)]
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Copies {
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

    impl Performer<Copies> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Note(line) => self.note(&line),
                Effect::After(wait, message) => {
                    let messages = messages.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(wait);
                        // Unsent once the window has closed, when nothing is left to protect.
                        let _ = messages.send(message);
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(words: &'static str, messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name(words)
            .on_click(messages.message(Message::Pressed(words)))
            .content(words)
            .into()
    }

    fn view(copies: &Copies, messages: &Messages<Message>) -> Window {
        let client = pamba_windows::copies(
            StackPanel::new().spacing(8.0).children((
                TextBlock::new()
                    .text("Amina Said  0712 345 678")
                    .is_text_selection_enabled(true),
                press("Client", messages),
                ComboBox::new()
                    .automation_name("Visit")
                    .items_source(["Today 10:00", "Friday 14:30"])
                    .selected_index(0),
                TextBox::new().automation_name("Note").text("xy"),
                PasswordBox::new().automation_name("Pin"),
                NumberBox::new().automation_name("Amount"),
                AutoSuggestBox::new().automation_name("Find"),
                ComboBox::new()
                    .automation_name("Payer")
                    .is_editable(true)
                    .items_source(["Cash", "Card"]),
                RichEditBox::new().automation_name("Remark"),
            )),
            [
                Copied::protected("0712 345 678"),
                Copied::protected("Amina Said"),
            ],
        );
        let sale = pamba_windows::copies(
            StackPanel::new().spacing(8.0).children((
                TextBlock::new()
                    .text("Sale 3,500.00")
                    .is_text_selection_enabled(true),
                press("Sale", messages),
            )),
            [Copied::plain("3,500.00")],
        );
        let number = if copies.ticket_protected {
            Copied::protected("42")
        } else {
            Copied::plain("42")
        };
        let ticket = pamba_windows::copies(
            StackPanel::new().spacing(8.0).children((
                TextBlock::new()
                    .text("Ticket 42  Amina Said")
                    .is_text_selection_enabled(true),
                Button::new()
                    .automation_name("Protect the ticket soon")
                    .on_click(messages.message(Message::ProtectSoon))
                    .content("Protect the ticket soon"),
            )),
            [number],
        );
        let content = StackPanel::new().spacing(16.0).children((
            client,
            sale,
            ticket,
            press("Outside", messages),
        ));
        let content = Border::new()
            .background(ThemeBrush::SolidBackground)
            .padding(Thickness::uniform(16.0))
            .content(content);
        Window::new(content)
            .title("Copies")
            .on_copied(messages.callback(Message::Copied))
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 100,
                y: 20,
                width: 520,
                height: 1000,
                maximized: false,
            }))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("copies.log"), PathBuf::from);
        let hand = Hand { log };
        hand.note("copies starts");
        pamba_windows::run(
            Copies {
                ticket_protected: false,
            },
            Vec::new(),
            hand,
            view,
        )
    }
}
