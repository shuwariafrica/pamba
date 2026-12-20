//! A press, "Needs", whose flyout lists what needs her, and a line that says whether the list
//! stands open, kept by the program from the flyout's own opened and closed: it opens by her press
//! or the keyboard, and closes by a press outside it, Escape, "Needs" pressed again, or the window
//! losing the keyboard. "Elsewhere" is a place to press outside the list. "Done", in the list,
//! has the program draw "Needs" with no list at all while it stands open.
//!
//! Each opened and closed is appended a line, with how many came before, to the file the first
//! argument names.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!(
        "flyouts shows a flyout that tells its program it opened and closed, and runs on Windows alone"
    );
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
        Button, Flyout, FlyoutExt as _, FlyoutPlacement, StackPanel, TextBlock, Thickness,
    };
    use pamba_windows::{Fault, Messages, Window};

    #[derive(Default)]
    struct Needs {
        open: bool,
        done: bool,
        told: u32,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Opened,
        Closed,
        Seen,
        Done,
    }

    impl Program for Needs {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            self.told += 1;
            match message {
                Message::Opened => self.open = true,
                Message::Closed => self.open = false,
                Message::Seen => return vec![format!("{}: seen", self.told)],
                Message::Done => self.done = true,
            }
            vec![format!("{}: {message:?}", self.told)]
        }
    }

    // A press here only changes what is drawn, which every drawing shows.
    impl Pressed for Needs {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Needs> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, line: String, _messages: &Sender<Message>) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "program: {line}");
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(needs: &Needs, messages: &Messages<Message>) -> Window {
        let list = StackPanel::new().spacing(8.0).children([
            TextBlock::new().text("Room 3 is ready").into(),
            TextBlock::new().text("A client waits at the desk").into(),
            Button::new()
                .automation_name("Seen")
                .on_click(messages.message(Message::Seen))
                .content("Seen")
                .into(),
            Button::new()
                .automation_name("Done")
                .on_click(messages.message(Message::Done))
                .content("Done")
                .into(),
        ]);
        let mark = Button::new().automation_name("Needs").content("Needs");
        let mark = if needs.done {
            mark.into()
        } else {
            mark.flyout_with(
                Flyout::rich(list)
                    .placement(FlyoutPlacement::Bottom)
                    .on_opened(messages.message(Message::Opened))
                    .on_closed(messages.message(Message::Closed)),
            )
        };
        let state = TextBlock::new().text(if needs.open {
            "The list stands open"
        } else {
            "The list is closed"
        });
        let elsewhere = TextBlock::new()
            .text("Elsewhere")
            .automation_name("Elsewhere")
            .margin(Thickness::uniform(40.0));
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(24.0))
                .children([mark, state.into(), elsewhere.into()]),
        )
        .title("Flyouts")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("flyouts.log"), PathBuf::from);
        pamba_windows::run(Needs::default(), Vec::new(), Hand { log }, view)
    }
}
