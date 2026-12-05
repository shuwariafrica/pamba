//! A press whose handling panics, inside the callback Windows makes for it. The first argument
//! names a log the program writes `started` to before its window is asked for; what the panic
//! itself leaves, and where, is what a take of this program reads.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod ended {
    use pamba::{Never, Pressed, Program};
    use pamba_windows::ui::Button;
    use pamba_windows::{Messages, Window};

    pub(crate) struct Ended;

    #[derive(Clone)]
    pub(crate) enum Message {
        End,
    }

    impl Program for Ended {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        #[expect(clippy::panic, reason = "the panic is what this program is taken for")]
        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            match message {
                Message::End => panic!("the press was handled by ending"),
            }
        }
    }

    impl Pressed for Ended {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    pub(crate) fn view(_: &Ended, messages: &Messages<Message>) -> Window {
        let end = Button::new()
            .automation_name("End")
            .on_click(messages.press(Message::End))
            .content("End");
        Window::new(end).title("Ended")
    }
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    if let Some(log) = std::env::args_os().nth(1) {
        let _ = std::fs::write(log, "started\n");
    }
    pamba_windows::run(ended::Ended, Vec::new(), (), ended::view)
}

#[cfg(not(windows))]
fn main() {
    println!("ended runs on Windows alone");
}
