//! A table Windows reads as one.
//!
//! The window is one table of the day's takings by means: three columns and three rows. A screen
//! reader finds it as a table of four rows by three columns, its heads "Means", "Taken" and
//! "Tips", and each cell with its row, its column and its column's head.
//!
//! With the arguments `list 5000`, the window is instead one table of 5,000 payments whose rows are
//! a list built only as Windows shows them, its heads the list's header.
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
    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{Border, Thickness};
    use std::env;

    use pamba_windows::{Fault, Messages, Window, data_list_table, data_table};

    /// The rows of a list table, where the arguments ask for one.
    struct Takings {
        listed: Option<usize>,
    }

    impl Program for Takings {
        type Message = Never;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Never, _now: &()) -> Vec<Never> {
            match message {}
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

        fn perform(&mut self, effect: Never, _messages: &Sender<Never>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Never>) -> Running {
            match *subscription {}
        }
    }

    fn view(takings: &Takings, _messages: &Messages<Never>) -> Window {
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
        pamba_windows::run(Takings { listed }, Vec::new(), Hand, view)
    }
}
