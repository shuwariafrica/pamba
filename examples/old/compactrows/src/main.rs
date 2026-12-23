//! Six rows of a table 32 epx high, each with a client's name and a row of acts at the compact size:
//! Pay and Move in view, and Note and Void in the menu its mark opens. "Narrow" narrows the acts'
//! column so that Move folds into the menu, and "Wide" widens it again; "Standard" draws each row of
//! acts at its full size, which stands taller than the row. Each row's line is marked by a text
//! block stretched over it, named "Row n", whose bounds are the row's.
//!
//! Each act pressed is appended a line to the file the first argument names.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("compactrows draws rows of acts at a table row's size, and runs on Windows alone");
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
        Button, Grid, GridLength, StackPanel, Symbol, TextBlock, Thickness, VerticalAlignment,
        View, act, act_row,
    };
    use pamba_windows::{Fault, Messages, Window};

    const CLIENTS: [&str; 6] = [
        "Mercy Akinyi",
        "Joseph Otieno",
        "Amina Said",
        "Grace Wanjiru",
        "Brian Mwangi",
        "Fatuma Hassan",
    ];

    struct Rows {
        standard: bool,
        acts_width: f64,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Act(String),
        Standard,
        Width(f64),
    }

    impl Program for Rows {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            match message {
                Message::Act(words) => return vec![format!("pressed {words}")],
                Message::Standard => self.standard = !self.standard,
                Message::Width(width) => self.acts_width = width,
            }
            Vec::new()
        }
    }

    // A press here only changes what is drawn, which every drawing shows.
    impl Pressed for Rows {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Rows> for Hand {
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

    fn acts(number: usize, client: &str, standard: bool, messages: &Messages<Message>) -> View {
        let named = |words: &str| {
            act(
                words,
                messages.press(Message::Act(format!("{words} {number}"))),
            )
            .automation_name(format!("{words} {number}"))
        };
        let row = act_row([named("Pay").sign(Symbol::Accept), named("Move")])
            .menu([
                named("Note").into(),
                named("Void").sign(Symbol::Cancel).into(),
            ])
            .automation_name(client);
        let row = if standard { row } else { row.compact() };
        View::from(row)
    }

    fn row(index: usize, client: &str, rows: &Rows, messages: &Messages<Message>) -> [View; 3] {
        let number = index + 1;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            reason = "six rows"
        )]
        let at = index as i32;
        let line = TextBlock::new()
            .text(" ")
            .automation_name(format!("Row {number}"))
            .grid_row(at)
            .grid_column_span(2);
        let name = TextBlock::new()
            .text(client)
            .vertical_alignment(VerticalAlignment::Center)
            .margin(Thickness {
                left: 12.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            })
            .grid_row(at);
        let acts = Grid::new().grid_row(at).grid_column(1).children([acts(
            number,
            client,
            rows.standard,
            messages,
        )]);
        [line.into(), name.into(), acts.into()]
    }

    fn press(words: &str, message: Message, messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name(words)
            .on_click(messages.message(message))
            .content(words)
            .into()
    }

    fn view(rows: &Rows, messages: &Messages<Message>) -> Window {
        let table = Grid::new()
            .columns([GridLength::STAR, GridLength::Pixel(rows.acts_width)])
            .rows(CLIENTS.iter().map(|_| GridLength::Pixel(32.0)))
            .children(
                CLIENTS
                    .iter()
                    .enumerate()
                    .flat_map(|(index, client)| row(index, client, rows, messages))
                    .collect::<Vec<View>>(),
            );
        let presses = StackPanel::new()
            .orientation(pamba_windows::ui::Orientation::Horizontal)
            .spacing(8.0)
            .children([
                press("Standard", Message::Standard, messages),
                press("Narrow", Message::Width(150.0), messages),
                press("Wide", Message::Width(360.0), messages),
            ]);
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .children([presses.into(), table.into()]),
        )
        .title("Compact rows")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("compactrows.log"), PathBuf::from);
        pamba_windows::run(
            Rows {
                standard: false,
                acts_width: 360.0,
            },
            Vec::new(),
            Hand { log },
            view,
        )
    }
}
