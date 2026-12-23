//! Which key a tab strip tells when a tab is closed, over three kinds of tab.
//!
//! The window holds three tab strips: three tabs drawn as plain tab items in order (`O1` to `O3`),
//! three as a component each in order (`C1` to `C3`), and four as plain tab items each with a key
//! of its own (`K1` to `K4`, keyed `k1` to `k4`) and a sign before its header, the last with a
//! state's sign after its words too. A screen reader says `K1` and `K4` by the names the program
//! gives them, "K1, a visit, in view" and "K4, waiting to send", and the rest by their headers.
//! Each strip's close and reorder are written as
//! `<strip> closed <key>` and `<strip> reordered <keys>`, appended to the file its first argument
//! names. A close a strip drops writes nothing. With `steps.txt` the hand closes each strip's
//! second tab by Ctrl+F4.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("tabs shows which key a tab strip tells, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Component, ComponentContext, Icon, Key, KeyedView, Orientation, StackPanel, Symbol,
        TabView, TabViewItem, TextBlock, View, ViewContext,
    };
    use pamba_windows::{Fault, Messages, Window};

    struct Strips {
        log: Rc<Path>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        // Keys as written: a message crosses threads, and a key does not.
        Closed(&'static str, String),
        Reordered(&'static str, String),
    }

    impl Program for Strips {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            let line = match message {
                Message::Closed(strip, key) => format!("{strip} closed {key}"),
                Message::Reordered(strip, keys) => format!("{strip} reordered {keys}"),
            };
            write(&self.log, &line);
            Vec::new()
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Strips {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Strips> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Message>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// Appends one line to the log in one write, so that no line is torn.
    fn write(log: &Path, line: &str) {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }

    /// A tab drawn by a component of its own, headed by its input.
    struct Tab;

    impl Component for Tab {
        type Input = &'static str;
        type Message = ();

        fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
            Self
        }

        fn view(&self, input: &Self::Input, _context: &mut ViewContext<Self>) -> View {
            item(input).into()
        }
    }

    fn item(header: &str) -> TabViewItem {
        TabViewItem::new()
            .header(header)
            .is_closable(true)
            .content(header)
    }

    fn strip(name: &'static str, messages: &Messages<Message>) -> TabView {
        TabView::new()
            .automation_name(name)
            .can_reorder_tabs(true)
            .on_close_requested(
                messages.callback(move |key: Key| Message::Closed(name, format!("{key:?}"))),
            )
            .on_reordered(
                messages
                    .callback(move |keys: Vec<Key>| Message::Reordered(name, format!("{keys:?}"))),
            )
    }

    fn view(_strips: &Strips, messages: &Messages<Message>) -> Window {
        let objects = strip("objects", messages)
            .tab_items(["O1", "O2", "O3"].map(|header| item(header).into()));
        let components =
            strip("components", messages).tab_items(["C1", "C2", "C3"].map(View::component::<Tab>));
        // The first tab's name says what its sign means, which its header does not.
        let keyed = strip("keyed", messages).keyed_tab_items([
            KeyedView::new(
                "k1",
                item("K1")
                    .icon(Symbol::Calendar)
                    .automation_name("K1, a visit, in view"),
            ),
            KeyedView::new("k2", item("K2").icon(Icon::font("\u{E77B}"))),
            KeyedView::new("k3", item("K3").icon(Symbol::Library)),
            // A state's sign after the words, which its name says.
            KeyedView::new(
                "k4",
                item("K4")
                    .icon(Symbol::Library)
                    .header(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children([
                                View::from("K4"),
                                TextBlock::new()
                                    .text("\u{E814}")
                                    .font_family("Segoe Fluent Icons")
                                    .into(),
                            ]),
                    )
                    .automation_name("K4, waiting to send"),
            ),
        ]);
        Window::new(StackPanel::new().spacing(8.0).children([
            objects.into(),
            components.into(),
            keyed.into(),
        ]))
        .title("Tabs")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log: Rc<Path> = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("tabs.log"), PathBuf::from)
            .into();
        write(&log, "started");
        pamba_windows::run(Strips { log }, Vec::new(), Hand, view)
    }
}
