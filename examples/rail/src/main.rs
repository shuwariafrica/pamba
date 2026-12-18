//! A rail of ways she reorders by dragging, on a desktop: Windows' list moves the way she drags,
//! and the program is told the ways' keys in their new order, keeps that order and draws it. Each
//! order told, and each drawn, is appended, a line each, to the file the first argument names.
//!
//! ```text
//! rail <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("rail runs on Windows alone");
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
    use pamba_windows::ui::{DataItem, Key, ListView, Thickness};
    use pamba_windows::{Fault, Messages, Window};

    struct Rail {
        ways: Vec<String>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Reordered(Vec<String>),
    }

    impl Program for Rail {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            let Message::Reordered(told) = message;
            let line = format!("told {}", told.join(","));
            self.ways = told;
            vec![line]
        }
    }

    // Each step holds what it comes to.
    impl Pressed for Rail {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Rail> for Hand {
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

    fn view(rail: &Rail, messages: &Messages<Message>) -> Window {
        let told = messages.callback(|keys: Vec<Key>| {
            Message::Reordered(
                keys.iter()
                    .map(|key| key.as_str().unwrap_or_default().to_owned())
                    .collect(),
            )
        });
        Window::new(
            ListView::new()
                .automation_name("Ways")
                .margin(Thickness::uniform(16.0))
                .can_drag_items(true)
                .can_reorder_items(true)
                .allow_drop(true)
                .items(rail.ways.iter().map(|way| DataItem::new(way.as_str(), way)))
                .on_reordered(told),
        )
        .title("Rail")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("rail.log"), PathBuf::from);
        let ways = ["Day", "Money", "Clients", "Messages"]
            .map(str::to_owned)
            .to_vec();
        pamba_windows::run(Rail { ways }, Vec::new(), Hand { log }, view)
    }
}
