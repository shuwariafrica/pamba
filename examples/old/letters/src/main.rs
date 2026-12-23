//! Access keys, on a desktop: Alt shows a letter on each act of the row, each tab, and each press,
//! where the visits stand in a content region and take none, a list's notes take none, two
//! presses name the letter K, and "Add a press above" puts "Call client" above "Check in". "More"
//! opens a flyout whose presses take letters of their own. Each press, and each thing the window is
//! told, is appended, a line each, to the file the first argument names.
//!
//! ```text
//! letters <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("letters runs on Windows alone");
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
        Button, DataItem, Flyout, FlyoutExt as _, ListView, Orientation, StackPanel, TabView,
        TabViewItem, Thickness, View, act, act_row, content,
    };
    use pamba_windows::{Fault, Messages, Told, Window};

    const CLIENTS: [&str; 6] = ["Amina", "Baraka", "Chausiku", "Daudi", "Eshe", "Faraji"];

    struct Desk {
        above: bool,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Pressed(&'static str),
        Above,
        Told(String),
    }

    enum Effect {
        Log(String),
    }

    impl Program for Desk {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            let line = match message {
                Message::Pressed(press) => format!("pressed {press}"),
                Message::Above => {
                    self.above = !self.above;
                    format!("above {}", self.above)
                }
                Message::Told(told) => format!("told {told}"),
            };
            vec![Effect::Log(line)]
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

    fn press(messages: &Messages<Message>, words: &'static str) -> Button {
        Button::new()
            .automation_name(words)
            .on_click(messages.press(Message::Pressed(words)))
            .content(words)
    }

    fn tab(header: &str) -> View {
        TabViewItem::new().header(header).content(header).into()
    }

    fn view(desk: &Desk, messages: &Messages<Message>) -> Window {
        let row = act_row(
            ["Take payment", "Print receipt", "Hold"]
                .map(|words| act(words, messages.press(Message::Pressed(words)))),
        )
        .automation_name("Visit");
        let tabs = TabView::new()
            .automation_name("Days")
            .tab_items(["Today", "Week", "Month"].map(tab));
        let mut presses: Vec<View> = Vec::new();
        if desk.above {
            presses.push(press(messages, "Call client").into());
        }
        presses.push(press(messages, "Check in").into());
        presses.push(
            Button::new()
                .automation_name("Add a press above")
                .on_click(messages.press(Message::Above))
                .content("Add a press above")
                .into(),
        );
        presses.push(press(messages, "Keep for later").access_key('K').into());
        presses.push(press(messages, "Send reminder").access_key('K').into());
        let more = StackPanel::new().spacing(8.0).children(vec![
            press(messages, "Copy").into(),
            press(messages, "Cancel visit").into(),
        ]);
        presses.push(
            Button::new()
                .automation_name("More")
                .content("More")
                .flyout_with(Flyout::rich(more)),
        );
        let visits: Vec<View> = CLIENTS
            .iter()
            .map(|client| {
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(8.0)
                    .children(vec![
                        press(messages, client).into(),
                        press(messages, "Pay").into(),
                    ])
                    .into()
            })
            .collect();
        let notes = ListView::new().automation_name("Notes").items(
            ["Note on Amina", "Note on Baraka"]
                .map(|words| DataItem::new(words, words).content(press(messages, words))),
        );
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![
                    row.into(),
                    tabs.into(),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children(presses)
                        .into(),
                    content(StackPanel::new().spacing(4.0).children(visits)),
                    notes.into(),
                ]),
        )
        .title("Letters")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("letters.log"), PathBuf::from);
        pamba_windows::run(Desk { above: false }, Vec::new(), Hand { log }, view)
    }
}
