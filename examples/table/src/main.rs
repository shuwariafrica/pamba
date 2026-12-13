//! A table Windows reads as one.
//!
//! The window is one table of the day's takings by means: three columns and three rows. A screen
//! reader finds it as a table of four rows by three columns, its heads "Means", "Taken" and
//! "Tips", and each cell with its row, its column and its column's head.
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
    use pamba_windows::{Fault, Messages, Window, data_table};

    struct Takings;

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

    fn view(_takings: &Takings, _messages: &Messages<Never>) -> Window {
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
        pamba_windows::run(Takings, Vec::new(), Hand, view)
    }
}
