//! What needs her, on a desktop: "One more" adds one thing that needs her, "One more later" adds
//! one three seconds on, and "None" takes them all away, and the window's taskbar button carries the count, flashing once when more need her
//! while the window is behind. Each step is appended, a line each, to the file the first argument
//! names.
//!
//! ```text
//! needs <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("needs runs on Windows alone");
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
    use std::thread;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{Button, StackPanel, TextBlock, Thickness, View};
    use pamba_windows::{Fault, Messages, Needs, Window};

    struct Desk {
        count: u32,
    }

    #[derive(Clone, Debug)]
    enum Message {
        More,
        Later,
        None,
    }

    enum Effect {
        Log(String),
        Later,
    }

    impl Program for Desk {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            self.count = match message {
                Message::More => self.count + 1,
                Message::Later => return vec![Effect::Later],
                Message::None => 0,
            };
            vec![Effect::Log(format!("count {}", self.count))]
        }
    }

    // Each press's step holds what it comes to.
    impl Pressed for Desk {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Desk> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Log(line) => {
                    if let Ok(mut file) =
                        OpenOptions::new().create(true).append(true).open(&self.log)
                    {
                        let _ = writeln!(file, "{line}");
                    }
                }
                Effect::Later => {
                    let messages = messages.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_secs(3));
                        let _ = messages.send(Message::More);
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(messages: &Messages<Message>, name: &'static str, message: Message) -> View {
        Button::new()
            .height(32.0)
            .automation_name(name)
            .on_click(messages.press(message))
            .content(name)
            .into()
    }

    fn view(desk: &Desk, messages: &Messages<Message>) -> Window {
        let count = format!("{} need you", desk.count);
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![
                    press(messages, "One more", Message::More),
                    press(messages, "One more later", Message::Later),
                    press(messages, "None", Message::None),
                    TextBlock::new().automation_name(&count).text(&count).into(),
                ]),
        )
        .title("Needs")
        .needs(Needs::count(desk.count, count))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("needs.log"), PathBuf::from);
        pamba_windows::run(Desk { count: 0 }, Vec::new(), Hand { log }, view)
    }
}
