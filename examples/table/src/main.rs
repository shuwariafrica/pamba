//! A table Windows reads as one.
//!
//! The window is one table of the day's takings by means: three columns and three rows. A screen
//! reader finds it as a table of four rows by three columns, its heads "Means", "Taken" and
//! "Tips", and each cell with its row, its column and its column's head.
//!
//! With the arguments `list 5000`, the window is instead one table of 5,000 payments whose rows are
//! a list built only as Windows shows them, its heads the list's header.
//!
//! With the arguments `table 5000`, the window is one table of 5,000 payments drawn as a program
//! draws one: a press on a head orders the rows by its column, ascending, then descending, then in
//! the program's order, and the program keeps her order and gives it back. Ctrl+C in it copies
//! every row in her order under its heads, as text and as a table.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("table shows a table Windows reads as one, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::env;

    use pamba::table::{Columns, Figure, Heard, Order, Way, Ways, Width, Wording};
    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Callback, Cell, Column, Grid, GridLength, Key, Row, Rows, Table, TextBlock,
        Thickness,
    };
    use pamba_windows::{Fault, Messages, Window, data_list_table, data_table};

    /// What the arguments ask the window to draw, and her columns as the table hands them back.
    struct Takings {
        listed: Option<usize>,
        payments: Option<usize>,
        kept: Columns,
        opened: Option<usize>,
    }

    /// Her columns, handed back by the table, and the payment she opened.
    #[derive(Clone, Debug, PartialEq)]
    enum Message {
        Kept(Columns),
        Opened(usize),
    }

    impl Program for Takings {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            match message {
                Message::Kept(kept) => self.kept = kept,
                Message::Opened(at) => self.opened = Some(at),
            }
            Vec::new()
        }
    }

    /// Payments given row by row, as a program gives rows over its own data; a press on one opens it.
    struct Payments {
        count: usize,
        open: Callback<usize>,
    }

    impl Payments {
        fn taken(at: usize) -> i128 {
            // Hundredths, so 100.00 is 10000; spread so the order by figure is not the program's.
            i128::try_from((at * 7_919) % 1_000_000).unwrap_or(0)
        }
    }

    impl Rows for Payments {
        fn count(&self) -> usize {
            self.count
        }

        fn key(&self, at: usize) -> Key {
            Key::from(at)
        }

        fn order(&self, at: usize, column: usize) -> Option<Order> {
            match column {
                0 => Some(Order::Words(format!("Payment {}", at + 1).into())),
                1 => Figure::new(Self::taken(at), 2).ok().map(Order::Figure),
                _ => None,
            }
        }

        fn row(&self, at: usize) -> Row {
            let payment = format!("Payment {}", at + 1);
            let taken = Self::taken(at);
            let taken = format!("{}.{:02}", taken / 100, taken % 100);
            let means = if at.is_multiple_of(3) { "Card" } else { "Cash" };
            Row::new(
                at,
                [
                    Cell::new(TextBlock::new().text(payment.as_str()), &payment),
                    Cell::new(TextBlock::new().text(taken.as_str()), &taken),
                    Cell::new(TextBlock::new().text(means), means),
                ],
            )
            .opens({
                let open = self.open.clone();
                Callback::new(move |()| open.call(at))
            })
        }
    }

    fn way(act: &str, heard: &str) -> Way {
        Way {
            act: act.into(),
            heard: Heard::new(heard).unwrap_or_else(|_| unreachable!("each form names its head")),
        }
    }

    /// The words the designer's sheet gives a table.
    fn wording() -> Wording {
        Wording {
            words: Ways {
                ascending: way("Order A to Z", "{head}, A to Z"),
                descending: way("Order Z to A", "{head}, Z to A"),
            },
            figures: Ways {
                ascending: way("Smallest first", "{head}, smallest first"),
                descending: way("Largest first", "{head}, largest first"),
            },
            days: Ways {
                ascending: way("Earliest first", "{head}, earliest first"),
                descending: way("Latest first", "{head}, latest first"),
            },
            back: "Back to the list's order".into(),
            wider: "Wider".into(),
            narrower: "Narrower".into(),
        }
    }

    // Nothing here is a press.
    impl Pressed for Takings {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Takings> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Message>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(takings: &Takings, messages: &Messages<Message>) -> Window {
        if let Some(count) = takings.payments {
            let table = Table::new(
                [
                    Column::new("payment", "Payment"),
                    Column::new("taken", "Taken")
                        .figures()
                        .width(Width::Fixed(120.0)),
                    Column::new("means", "Means"),
                ],
                Payments {
                    count,
                    open: messages.callback(Message::Opened),
                },
                wording(),
            )
            .kept(takings.kept.clone())
            .on_columns(messages.callback(Message::Kept))
            .automation_name("Payments")
            .copied_plain();
            let opened = takings
                .opened
                .map_or_else(String::new, |at| format!("Opened Payment {}", at + 1));
            let shown = TextBlock::new()
                .text(opened.as_str())
                .automation_name(opened.as_str())
                .automation_id("opened");
            return Window::new(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::Star(1.0)])
                    .children(vec![
                        shown.into(),
                        Border::new().content(table).grid_row(1).into(),
                    ]),
            )
            .title("Takings");
        }
        if let Some(rows) = takings.listed {
            let rows = (0..rows).map(|at| {
                [
                    format!("Payment {}", at + 1),
                    format!("{}.{:02}", 100 + at * 7, at % 100),
                    String::from("Cash"),
                ]
            });
            return Window::new(data_list_table(["Payment", "Taken", "Means"], rows))
                .title("Takings");
        }
        let table = data_table(
            ["Means", "Taken", "Tips"],
            [
                ["Cash", "5,000.00", "200.00"],
                ["Card", "1,250.50", "0.00"],
                ["Mobile money", "12,000.00", "350.00"],
            ],
        );
        Window::new(
            Border::new()
                .padding(Thickness::uniform(16.0))
                .content(table),
        )
        .title("Takings")
    }

    pub(super) fn run() -> Result<(), Fault> {
        // The word `list` may follow other arguments, such as the path of a log a take gives.
        let arguments: Vec<String> = env::args().skip(1).collect();
        let listed = arguments.iter().position(|word| word == "list").map(|at| {
            arguments
                .get(at + 1)
                .and_then(|rows| rows.parse().ok())
                .unwrap_or(5_000)
        });
        let payments = arguments.iter().position(|word| word == "table").map(|at| {
            arguments
                .get(at + 1)
                .and_then(|rows| rows.parse().ok())
                .unwrap_or(5_000)
        });
        let takings = Takings {
            listed,
            payments,
            kept: Columns::new(),
            opened: None,
        };
        pamba_windows::run(takings, Vec::new(), Hand, view)
    }
}
