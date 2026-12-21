//! One place that is the press to sign in, then the picture of who did.
//!
//! The window's top right holds "Sign in". Pressed, the press holds a ring and "Signing in" where
//! it stands, and a second later turns into Amina's picture with her name; her picture pressed
//! turns back into "Sign in". Where Windows' animation effects are off, each stands there at once.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("turning shows a press turned into a picture, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::thread;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, HorizontalAlignment, Orientation, PersonPicture, ProgressRing, StackPanel,
        TextBlock, Thickness, VerticalAlignment, View, turning,
    };
    use pamba_windows::{Fault, Messages, Window};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Who {
        Nobody,
        Asking,
        Amina,
    }

    impl Program for Who {
        type Message = Self;
        type Effect = Self;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Self, _now: &()) -> Vec<Self> {
            *self = message;
            match message {
                Self::Asking => vec![Self::Amina],
                Self::Nobody | Self::Amina => Vec::new(),
            }
        }
    }

    // No control here waits on what it asked for.
    impl Pressed for Who {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Who> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, answer: Who, messages: &Sender<Who>) {
            let messages = messages.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(1));
                // Unsent once the window has closed.
                let _ = messages.send(answer);
            });
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Who>) -> Running {
            match *subscription {}
        }
    }

    fn row(children: [View; 2]) -> View {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(children)
            .into()
    }

    fn view(who: Who, messages: &Messages<Who>) -> Window {
        let words = |words: &str| -> View {
            TextBlock::new()
                .text(words)
                .vertical_alignment(VerticalAlignment::Center)
                .into()
        };
        let press = |name: &str, does: Who, content: View| {
            Button::new()
                .automation_name(name)
                .on_click(messages.message(does))
                .content(content)
        };
        let place = match who {
            Who::Nobody => turning(false, press("Sign in", Who::Asking, words("Sign in"))),
            Who::Asking => {
                let ring = ProgressRing::new().width(16.0).height(16.0).into();
                let asking = row([ring, words("Signing in")]);
                turning(false, press("Signing in", Who::Asking, asking))
            }
            Who::Amina => {
                let picture = PersonPicture::new()
                    .display_name("Amina Said")
                    .width(32.0)
                    .height(32.0)
                    .into();
                let her = row([picture, words("Amina Said")]);
                turning(true, press("Amina Said", Who::Nobody, her))
            }
        };
        Window::new(
            Border::new()
                .padding(Thickness::uniform(16.0))
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Top)
                .content(place),
        )
        .title("Turning")
    }

    pub(super) fn run() -> Result<(), Fault> {
        pamba_windows::run(Who::Nobody, Vec::new(), Hand, |&who, messages| {
            view(who, messages)
        })
    }
}
