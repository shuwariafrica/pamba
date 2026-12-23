//! A row of acts that folds into its menu by Windows' measure.
//!
//! A pane of a width the program sets holds a heading, "Ways in", where the pane begins, and
//! beneath it a row of eight acts, which start there too: Charge foremost, "Add a note",
//! whose press opens and closes its form beneath the row, in place of a client's press, and asks
//! the keyboard of the form's field as it opens, Charge giving the accent up while the form stands
//! open; Escape puts the form down and asks the keyboard back to "Add a note"; "Keep for later",
//! whose press tells the program nothing,
//! Discount with a place and a name of its own, and "Split payment", whose form the program never
//! opens. The row's menu holds Void, a line and a Copy
//! menu, and its mark has a place; Void can be dropped from it. The presses beneath the pane set
//! its width, change what the row's fold reads (the acts' fold orders, one act's words, the first
//! act there or not, Charge's sign), give Refund twice and mark Print foremost too, draw the row
//! at a table row's compact size, draw another sale's acts where the row stands, each with a place
//! of its own, draw the row in a scrolling area made with it, and ask the keyboard of Discount's
//! place and of the mark's; "Draw again" draws it all as it was; "Plain
//! Charge soon", "Narrow soon" and "Wide soon" make their change two seconds after the press, while
//! the keyboard rests where she left it. Each act
//! pressed, each ask, each change and each thing the layer tells is appended a line each to the
//! file the first argument names; an act's press she cannot have seen is written `unseen` and
//! taken nothing of.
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
        Border, Button, Callback, KeyEventInfo, ScrollViewer, StackPanel, Symbol, TextBlock,
        TextBox, ThemeBrush, Thickness, View, VirtualKey, WindowPlacement, WindowVisuals, act,
        act_row, separator, submenu,
    };
    use pamba_windows::{Fault, Messages, Nameable as _, Told, Window};

    struct Rows {
        width: f64,
        /// Whether the note's form stands open.
        note_open: bool,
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
        /// Refund is given twice, and Print is marked foremost too.
        Twice,
        /// Void is not in the row's menu, which holds a line and Copy alone.
        DropVoid,
        /// Charge is not foremost.
        Plain,
        /// The row is drawn at a table row's compact size.
        Compact,
        /// The row holds another sale's acts, none of whose places the first sale's row gave.
        OtherSale,
        /// The pane's content stands in a scrolling area, which takes it in at its first layout.
        Scrolled,
    }

    /// The places the program asks the keyboard of.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        AddNote,
        Discount,
        Mark,
        Note,
        TakePayment,
    }

    enum Effect {
        Note(String),
        Focus(Place),
        /// The message, sent two seconds later, so that a drawing changes the row while the
        /// keyboard stands where she left it.
        Soon(Message),
    }

    #[derive(Clone, Debug)]
    enum Message {
        Act(&'static str),
        Note,
        /// Escape, heard by the window once every control inside has had its turn: an open note is
        /// put down, and the keyboard asked back to "Add a note".
        PutDown,
        Ask(Place),
        Told(Told),
        Unseen(&'static str),
        Width(f64),
        Toggle(Change),
        DrawAgain,
        Soon(Box<Message>),
    }

    impl Program for Rows {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            let note = match message {
                Message::Act(words) => format!("pressed {words}"),
                Message::Note => {
                    self.note_open = !self.note_open;
                    let note = format!("pressed Add a note: open {}", self.note_open);
                    if self.note_open {
                        return vec![
                            Effect::Note(note),
                            Effect::Note("ask Note".to_owned()),
                            Effect::Focus(Place::Note),
                        ];
                    }
                    note
                }
                Message::PutDown => {
                    if !self.note_open {
                        return vec![Effect::Note("heard Escape: no note open".to_owned())];
                    }
                    self.note_open = false;
                    return vec![
                        Effect::Note("heard Escape: the note is put down".to_owned()),
                        Effect::Note("ask AddNote".to_owned()),
                        Effect::Focus(Place::AddNote),
                    ];
                }
                Message::Ask(place) => {
                    return vec![Effect::Note(format!("ask {place:?}")), Effect::Focus(place)];
                }
                Message::Told(told) => format!("told: {told:?}"),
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
                Message::Soon(message) => {
                    return vec![
                        Effect::Note(format!("in two seconds: {message:?}")),
                        Effect::Soon(*message),
                    ];
                }
            };
            vec![Effect::Note(note)]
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
                Message::Note => Some(Message::Unseen("Add a note")),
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

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Note(note) => self.note(&note),
                Effect::Focus(place) => pamba_windows::focus(place),
                Effect::Soon(message) => {
                    let messages = messages.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        let _ = messages.send(message);
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// Another sale's row, drawn where the first sale's stands.
    fn other_row(rows: &Rows, messages: &Messages<Message>) -> View {
        let row = act_row([
            act("Take payment", messages.press(Message::Act("Take payment")))
                .foremost(true)
                .named(Place::TakePayment),
            act("Send receipt", messages.press(Message::Act("Send receipt"))),
        ])
        .menu([act("Reopen", messages.press(Message::Act("Reopen"))).into()])
        .automation_name("Next sale");
        if rows.has(Change::Compact) {
            row.compact().into()
        } else {
            row.into()
        }
    }

    fn row(rows: &Rows, messages: &Messages<Message>) -> View {
        if rows.has(Change::OtherSale) {
            return other_row(rows, messages);
        }
        let (print, refund) = if rows.has(Change::Reorder) {
            (2, 1)
        } else {
            (1, 2)
        };
        // The note's form, while it stands open, holds the window's foremost act, as a form's own
        // press does: Charge is made anew as it gives the accent up and takes it back.
        let charge = act("Charge", messages.press(Message::Act("Charge")))
            .foremost(!rows.has(Change::Plain) && !rows.note_open);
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
        let twice = rows.has(Change::Twice);
        let mut acts = vec![
            charge,
            act("Add a note", messages.press(Message::Note))
                .sign(Symbol::Edit)
                .open(rows.note_open)
                .named(Place::AddNote),
            // Its press tells the program nothing, so no drawing follows it.
            act("Keep for later", Callback::new(|()| {}))
                .sign(Symbol::Save)
                .open(false),
            act("Refund", messages.press(Message::Act("Refund"))).fold_order(refund),
            act("Print", messages.press(Message::Act("Print")))
                .sign(Symbol::Print)
                .fold_order(print)
                .foremost(twice),
            act(discount, messages.press(Message::Act("Discount")))
                .sign(pamba_windows::ui::Sign::glyph('\u{E8EC}'))
                .automation_name("Discount, Sale")
                .named(Place::Discount),
            act("Hold sale", messages.press(Message::Act("Hold sale"))).sign(Symbol::Pause),
            // Its form is never opened here: a press of it is handed back and the act stays closed.
            act(
                "Split payment",
                messages.press(Message::Act("Split payment")),
            )
            .sign(Symbol::Switch)
            .open(false),
        ];
        if twice {
            acts.push(act("Refund", messages.press(Message::Act("Refund again"))));
        }
        let skip = usize::from(rows.has(Change::DropFirst));
        let void = act("Void", messages.press(Message::Act("Void"))).sign(Symbol::Cancel);
        let void = (!rows.has(Change::DropVoid)).then(|| void.into());
        let row = act_row(acts.into_iter().skip(skip));
        let row = if rows.has(Change::Compact) {
            row.compact()
        } else {
            row
        };
        row.menu(
            void.into_iter().chain([
                separator(),
                submenu(
                    "Copy",
                    [
                        act(
                            "Client's phone number",
                            messages.press(Message::Act("Copy phone")),
                        ),
                        act("Sale's number", messages.press(Message::Act("Copy number"))),
                    ],
                )
                .sign(Symbol::Copy)
                .into(),
            ]),
        )
        .menu_mark(Place::Mark)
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

    /// Beneath the row, the note's form while it stands open, whose field the press that opens it
    /// asks the keyboard of, else a client's press, which the open form takes out.
    fn beneath(rows: &Rows, messages: &Messages<Message>) -> View {
        if rows.note_open {
            StackPanel::new()
                .spacing(8.0)
                .children((
                    TextBox::new()
                        .automation_name("Note")
                        .placeholder_text("A note for the sale")
                        .named(Place::Note),
                    press("Keep the note", Message::Act("Keep the note"), messages),
                ))
                .into()
        } else {
            press("Check in, Grace Njeri", Message::Act("Check in"), messages)
        }
    }

    fn view(rows: &Rows, messages: &Messages<Message>) -> Window {
        let held = StackPanel::new().spacing(8.0).children((
            TextBlock::new().text("Ways in"),
            row(rows, messages),
            beneath(rows, messages),
        ));
        let held: View = if rows.has(Change::Scrolled) {
            ScrollViewer::new().content(held).into()
        } else {
            held.into()
        };
        let pane = Border::new()
            .width(rows.width)
            .background(ThemeBrush::SolidBackground)
            .content(held);
        let presses = StackPanel::new().spacing(8.0).children([
            press("Wide", Message::Width(900.0), messages),
            press("Middle", Message::Width(500.0), messages),
            press("Narrow", Message::Width(300.0), messages),
            press("Narrowest", Message::Width(200.0), messages),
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
            press("Repeat acts", Message::Toggle(Change::Twice), messages),
            press("Compact", Message::Toggle(Change::Compact), messages),
            press("Drop Void", Message::Toggle(Change::DropVoid), messages),
            press("Other sale", Message::Toggle(Change::OtherSale), messages),
            press("In a scroller", Message::Toggle(Change::Scrolled), messages),
            press("Ask Discount", Message::Ask(Place::Discount), messages),
            press("Ask the mark", Message::Ask(Place::Mark), messages),
            press("Draw again", Message::DrawAgain, messages),
            press(
                "Plain Charge soon",
                Message::Soon(Box::new(Message::Toggle(Change::Plain))),
                messages,
            ),
            press(
                "Narrow soon",
                Message::Soon(Box::new(Message::Width(300.0))),
                messages,
            ),
            press(
                "Wide soon",
                Message::Soon(Box::new(Message::Width(900.0))),
                messages,
            ),
        ]);
        let content = Border::new()
            .padding(Thickness::uniform(16.0))
            .on_key_down(messages.routed(|key: KeyEventInfo| {
                (key.key == VirtualKey::ESCAPE).then_some(Message::PutDown)
            }))
            .content(StackPanel::new().spacing(24.0).children((pane, presses)));
        Window::new(content)
            .on_told(messages.callback(Message::Told))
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
            note_open: false,
            changed: Vec::new(),
        };
        pamba_windows::run(rows, Vec::new(), hand, view)
    }
}
