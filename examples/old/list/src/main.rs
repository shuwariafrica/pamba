//! A long list in Windows' own list view, its rows built only as they come into view.
//!
//! The window holds a list of 5,000 payments, or as many as the first argument names. Each row is
//! the program's own view: its words, its figure and a press of its own. Windows keeps the list's
//! keys, its choosing of several rows and its focus mark; each row is built when Windows first
//! shows it and its view handed back when Windows takes the row away.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("list shows a long list in Windows' own list view, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::env;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Button, Grid, GridLength, ListView, ListViewSelectionMode, TextBlock, VirtualSource,
    };
    use pamba_windows::{Fault, Messages, Window};

    /// How many rows the list holds where no argument names it.
    const ROWS: usize = 5_000;

    struct Payments {
        rows: usize,
    }

    impl Program for Payments {
        type Message = Never;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Never, _now: &()) -> Vec<Never> {
            match message {}
        }
    }

    // A row's own press opens nothing here: the list is read, not acted on.
    impl Pressed for Payments {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Payments> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Never>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Never>) -> Running {
            match *subscription {}
        }
    }

    fn row(at: usize) -> Grid {
        let words = format!("Payment {}", at + 1);
        let figure = format!("{}.{:02}", 100 + at * 7, at % 100);
        Grid::new()
            .columns([
                GridLength::Star(1.0),
                GridLength::Pixel(120.0),
                GridLength::Auto,
            ])
            .automation_name(format!("{words}, {figure}"))
            .children(vec![
                TextBlock::new().text(words.as_str()).into(),
                TextBlock::new().text(figure.as_str()).grid_column(1).into(),
                Button::new()
                    .content(TextBlock::new().text("Open"))
                    .automation_name(format!("Open {words}"))
                    .grid_column(2)
                    .into(),
            ])
    }

    fn view(payments: &Payments, _messages: &Messages<Never>) -> Window {
        let list = ListView::new()
            .selection_mode(ListViewSelectionMode::Extended)
            .automation_name("Payments")
            .virtual_source(VirtualSource::new(0, payments.rows, |at| at, row));
        Window::new(list).title("Payments")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let rows = env::args()
            .nth(1)
            .and_then(|rows| rows.parse().ok())
            .unwrap_or(ROWS);
        pamba_windows::run(Payments { rows }, Vec::new(), Hand, view)
    }
}
