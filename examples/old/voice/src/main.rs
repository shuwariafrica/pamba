//! Voice notes read from bytes in memory, on a desktop: each in its row, one playing at a time, at
//! the speed she last chose for any of them.
//!
//! Each file the arguments after the first name is read whole into memory, as the bytes a server
//! fetched would be, and shown in a row. Each speed she chooses, and each note that could not be
//! played, is appended, a line each, to the file the first argument names.
//!
//! ```text
//! voice <log> <note>...
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("voice runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::{self, OpenOptions};
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender, Speed, Unheard, Unplayed};
    use pamba_windows::ui::{StackPanel, Thickness, View, voice_note};
    use pamba_windows::{Fault, Messages, Window};

    struct Notes {
        sent: Vec<Arc<[u8]>>,
        speed: Speed,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Speed(Speed),
        Unplayed(usize, Unplayed),
        Unheard(usize, Unheard),
    }

    enum Effect {
        Log(String),
    }

    impl Program for Notes {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Speed(speed) => {
                    self.speed = speed;
                    vec![Effect::Log(format!("speed {}", speed.rate()))]
                }
                Message::Unplayed(index, why) => {
                    vec![Effect::Log(format!("note {index} not played: {why}"))]
                }
                Message::Unheard(index, why) => {
                    vec![Effect::Log(format!("note {index} not heard: {why}"))]
                }
            }
        }
    }

    // Each press's step holds what it comes to.
    impl Pressed for Notes {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Notes> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, _messages: &Sender<Message>) {
            let Effect::Log(line) = effect;
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// A length as a person says it: "0:42".
    fn spoken(at: Duration) -> String {
        let seconds = at.as_secs();
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }

    fn view(notes: &Notes, messages: &Messages<Message>) -> Window {
        let rows: Vec<View> = notes
            .sent
            .iter()
            .enumerate()
            .map(|(index, bytes)| {
                voice_note(Arc::clone(bytes), |length| {
                    format!("Voice note, {}", spoken(length))
                })
                .place_words(|at| format!("At {}", spoken(at)))
                .played_words("Played")
                .speed(notes.speed, messages.callback(Message::Speed), |speed| {
                    format!("{}x", speed.rate())
                })
                .on_unplayed(messages.callback(move |why| Message::Unplayed(index, why)))
                .on_unheard(messages.callback(move |why| Message::Unheard(index, why)))
                .into()
            })
            .collect();
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(rows),
        )
        .title("Voice notes")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let mut arguments = std::env::args_os().skip(1);
        let log = arguments
            .next()
            .map_or_else(|| PathBuf::from("voice.log"), PathBuf::from);
        let sent = arguments
            .filter_map(|path| fs::read(path).ok().map(Arc::from))
            .collect();
        pamba_windows::run(
            Notes {
                sent,
                speed: Speed::Once,
            },
            Vec::new(),
            Hand { log },
            view,
        )
    }
}
