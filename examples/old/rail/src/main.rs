//! A rail of ways she reorders by dragging, on a desktop: Windows' list moves the way she drags,
//! and the program is told the ways' keys in their new order, keeps that order and draws it. Each
//! way is drawn as a view and carries its own menu, opened by the right button anywhere on the way
//! or by Shift+F10 or the menu key while the way holds the keyboard; the rail is taller than its
//! ways, as a rail filling its column is. Each order told, each way selected and each menu item
//! chosen is appended, a line each, to the file the first argument names. With `still`, the
//! rail's arrows move the keyboard alone, a press, Enter or Space opens a way, and "Open Money"
//! and "Close" open Money and close the way from the program.
//!
//! ```text
//! rail <log> [still]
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
    use pamba_windows::ui::{
        Button, DataItem, Key, ListView, Menu, MenuItem, StackPanel, TextBlock, Thickness,
    };
    use pamba_windows::{Fault, Messages, Window};

    struct Rail {
        ways: Vec<String>,
        /// With `still` among the arguments: the list's arrows move the keyboard alone, and the
        /// way open is the program's, which two presses set.
        still: bool,
        open: Option<usize>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Reordered(Vec<String>),
        Selected(Option<usize>),
        Chosen(String, String),
        Pressed(&'static str),
        Open(Option<usize>),
    }

    impl Program for Rail {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            let line = match message {
                Message::Reordered(told) => {
                    let line = format!("told {}", told.join(","));
                    self.ways = told;
                    line
                }
                Message::Selected(at) => {
                    self.open = at;
                    format!(
                        "selected {}",
                        at.and_then(|at| self.ways.get(at))
                            .map_or("none", String::as_str)
                    )
                }
                Message::Open(at) => {
                    self.open = at;
                    format!(
                        "opened {}",
                        at.and_then(|at| self.ways.get(at))
                            .map_or("none", String::as_str)
                    )
                }
                Message::Chosen(way, item) => format!("menu {way} {item}"),
                Message::Pressed(press) => format!("pressed {press}"),
            };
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
        let way_item = |way: &String| {
            let chosen = {
                let way = way.clone();
                messages.callback_press(move |item: Key| {
                    Message::Chosen(way.clone(), item.as_str().unwrap_or_default().to_owned())
                })
            };
            DataItem::new(way.as_str(), way)
                .content(TextBlock::new().text(way))
                .menu(Menu::new(
                    [
                        MenuItem::item("up", "Move up"),
                        MenuItem::item("down", "Move down"),
                    ],
                    chosen,
                ))
        };
        let press = |words: &'static str| {
            Button::new()
                .automation_name(words)
                .content(words)
                .on_click(messages.press(Message::Pressed(words)))
        };
        let mut list = ListView::new()
            .automation_name("Ways")
            .height(240.0)
            .can_drag_items(true)
            .can_reorder_items(true)
            .allow_drop(true)
            .items(rail.ways.iter().map(way_item))
            .on_selection_changed(messages.callback(Message::Selected))
            .on_reordered(told);
        let mut children = vec![press("Before").into()];
        if rail.still {
            list = list
                .single_selection_follows_focus(false)
                .selected_index(rail.open);
            let open = |words: &'static str, at: Option<usize>| {
                Button::new()
                    .automation_name(words)
                    .content(words)
                    .on_click(messages.press(Message::Open(at)))
            };
            children.push(list.into());
            children.push(open("Open Money", Some(1)).into());
            children.push(open("Close", None).into());
        } else {
            children.push(list.into());
        }
        children.push(press("After").into());
        Window::new(
            StackPanel::new()
                .margin(Thickness::uniform(16.0))
                .spacing(8.0)
                .children(children),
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
        let still = std::env::args().any(|argument| argument == "still");
        pamba_windows::run(
            Rail {
                ways,
                still,
                open: None,
            },
            Vec::new(),
            Hand { log },
            view,
        )
    }
}
