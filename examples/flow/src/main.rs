//! Sections laid by Windows' measure of each: six parts of fixed sizes, `P1` to `P6`, in a flow
//! 24 epx apart, inside a work 1,400 epx wide. `P5` stands alone and `P6` is wider than any work
//! here. "Narrow" makes the work 900 epx wide; "Change words" changes what `P2` says without
//! changing its size, which moves nothing.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("flow lays sections by WinUI's measure of each, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{Border, Button, FlowPart, Orientation, StackPanel, View, flow};
    use pamba_windows::{Fault, Messages, Window};

    /// Each part's words and size: a section of a way stands in for each.
    const PARTS: [(&str, f64, f64); 6] = [
        ("P1", 560.0, 200.0),
        ("P2", 540.0, 260.0),
        ("P3", 700.0, 180.0),
        ("P4", 150.0, 120.0),
        ("P5", 300.0, 240.0),
        ("P6", 1600.0, 160.0),
    ];

    #[derive(Default)]
    struct Sections {
        narrow: bool,
        changed: bool,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Narrow,
        ChangeWords,
    }

    impl Program for Sections {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            match message {
                Message::Narrow => self.narrow = true,
                Message::ChangeWords => self.changed = true,
            }
            Vec::new()
        }
    }

    // A press here only changes what is drawn, which every drawing shows.
    impl Pressed for Sections {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Sections> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Message>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(words: &str, message: Message, messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name(words)
            .on_click(messages.message(message))
            .content(words)
            .into()
    }

    fn view(sections: &Sections, messages: &Messages<Message>) -> Window {
        let parts = PARTS.iter().map(|&(name, width, height)| {
            let words = if name == "P2" && sections.changed {
                "P2, changed"
            } else {
                name
            };
            let part: View = Button::new()
                .automation_name(name)
                .width(width)
                .height(height)
                .content(words)
                .into();
            if name == "P5" {
                FlowPart::alone(part)
            } else {
                part.into()
            }
        });
        let work = Border::new()
            .width(if sections.narrow { 900.0 } else { 1400.0 })
            .content(flow(parts).gaps(24.0, 24.0));
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children([
                press("Narrow", Message::Narrow, messages),
                press("Change words", Message::ChangeWords, messages),
            ]);
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .children([presses.into(), work.into()]),
        )
        .title("Flow")
    }

    pub(super) fn run() -> Result<(), Fault> {
        pamba_windows::run(Sections::default(), Vec::new(), Hand, view)
    }
}
