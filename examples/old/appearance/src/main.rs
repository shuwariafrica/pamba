//! Each report of how Windows draws, as the window is told it, with when it came.
//!
//! The window shows the last report. Each report is appended as a line, with the milliseconds
//! since the program started, to the file named by the argument that ends `.log`, so a contrast
//! theme turned on and off, or a colour mode changed, shows how many reports each change gave and
//! what each carried.
//!
//! On a signed-in Windows desktop: `appearance appearance.log`.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("appearance shows how Windows draws, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::cell::RefCell;
    use std::env;
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::time::Instant;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{Appearance, TextBlock, Thickness, WindowPlacement, WindowVisuals};
    use pamba_windows::{Fault, Messages, Window};

    thread_local! {
        static LOG: RefCell<Option<(PathBuf, Instant)>> = const { RefCell::new(None) };
    }

    /// Appends one line to the log, after the milliseconds since the program started.
    fn write(line: &str) {
        LOG.with_borrow(|log| {
            if let Some((log, started)) = log
                && let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log)
            {
                let _ = writeln!(file, "{} {line}", started.elapsed().as_millis());
            }
        });
    }

    struct Told {
        /// How many reports have come.
        count: u32,
        /// The last report.
        last: Option<Appearance>,
    }

    #[derive(Clone)]
    enum Message {
        Appeared(Appearance),
    }

    impl Program for Told {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            match message {
                Message::Appeared(appearance) => {
                    self.count += 1;
                    self.last = Some(appearance);
                    write(&format!("told {}: {appearance:?}", self.count));
                }
            }
            Vec::new()
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Told {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Told> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Message>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(told: &Told, messages: &Messages<Message>) -> Window {
        let words = match told.last {
            Some(appearance) => format!("Report {}: {appearance:?}", told.count),
            None => "No report yet".to_owned(),
        };
        Window::new(
            TextBlock::new()
                .text(words)
                .margin(Thickness::uniform(24.0)),
        )
        .title("Appearance")
        .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
            x: 100,
            y: 100,
            width: 720,
            height: 480,
            maximized: false,
        }))
        .on_appearance(messages.callback(Message::Appeared))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .find(|argument| {
                argument
                    .extension()
                    .is_some_and(|extension| extension == "log")
            })
            .unwrap_or_else(|| PathBuf::from("appearance.log"));
        LOG.with_borrow_mut(|held| *held = Some((log, Instant::now())));
        write("appearance starts");
        pamba_windows::run(
            Told {
                count: 0,
                last: None,
            },
            Vec::new(),
            Hand,
            view,
        )
    }
}
