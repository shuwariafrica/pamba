//! Each wheel turn, and each pointer event, over an element that is no scroller.
//!
//! The window is one large plain area. Each wheel turn over it is written as
//! `wheel <delta> horizontal|upright <keys>`, and each press, move and release of a pointer as
//! `pointer pressed|moved|released`, appended to the file its first argument names (`wheel.log`
//! beside where it runs otherwise) and shown in the window, the newest last. A mouse's wheel, its
//! tilt, Shift with its wheel, and a precision touchpad's two-finger pan each leave their own lines:
//! a touchpad's pan that Windows makes wheel turns of reads as wheel lines, often of small deltas;
//! one it does not reads as pointer lines, or as nothing. With `steps.txt` the hand turns a mouse's
//! wheel, tilts it and turns it with Shift held, and the log's wheel lines are `expected-log.txt`.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("wheel shows what a wheel and a pointer give an element, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::collections::VecDeque;
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, InputModifiers, PointerEventInfo, StackPanel, TextBlock, ThemeBrush, Thickness,
        Wheel, wheeled,
    };
    use pamba_windows::{Fault, Messages, Window};

    /// How many of the latest lines the window shows.
    const SHOWN: usize = 12;

    struct Heard {
        log: Rc<Path>,
        latest: VecDeque<String>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Wheel(Wheel),
        Pointer(&'static str),
    }

    impl Program for Heard {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            let line = match message {
                Message::Wheel(wheel) => format!(
                    "wheel {} {} {}",
                    wheel.delta,
                    if wheel.horizontal {
                        "horizontal"
                    } else {
                        "upright"
                    },
                    keys(wheel.modifiers)
                ),
                Message::Pointer(what) => format!("pointer {what}"),
            };
            write(&self.log, &line);
            self.latest.push_back(line);
            while self.latest.len() > SHOWN {
                self.latest.pop_front();
            }
            Vec::new()
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Heard {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Heard> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Message>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// The keys held, as one word: `none`, or their names joined by `+`.
    fn keys(modifiers: InputModifiers) -> String {
        let held: Vec<&str> = [
            (InputModifiers::SHIFT, "shift"),
            (InputModifiers::CONTROL, "ctrl"),
            (InputModifiers::ALT, "alt"),
            (InputModifiers::WINDOWS, "windows"),
        ]
        .into_iter()
        .filter(|(key, _)| modifiers.contains(*key))
        .map(|(_, name)| name)
        .collect();
        if held.is_empty() {
            "none".to_owned()
        } else {
            held.join("+")
        }
    }

    /// Appends one line to the log in one write, so that no line is torn.
    fn write(log: &Path, line: &str) {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }

    fn view(heard: &Heard, messages: &Messages<Message>) -> Window {
        let lines: Vec<_> = heard
            .latest
            .iter()
            .map(|line| TextBlock::new().text(line.as_str()).into())
            .collect();
        let area = Border::new()
            .automation_name("The area")
            .background(ThemeBrush::SolidBackground)
            .padding(Thickness::uniform(24.0))
            .min_height(400.0)
            .on_pointer_pressed(
                messages.callback(|_: PointerEventInfo| Message::Pointer("pressed")),
            )
            .on_pointer_moved(messages.callback(|_: PointerEventInfo| Message::Pointer("moved")))
            .on_pointer_released(
                messages.callback(|_: PointerEventInfo| Message::Pointer("released")),
            )
            .content(StackPanel::new().spacing(4.0).children(lines));
        Window::new(wheeled(area, messages.callback(Message::Wheel))).title("Wheel")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log: Rc<Path> = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("wheel.log"), PathBuf::from)
            .into();
        write(&log, "started");
        pamba_windows::run(
            Heard {
                log,
                latest: VecDeque::new(),
            },
            Vec::new(),
            Hand,
            view,
        )
    }
}
