//! Text she reads can be selected unasked, and what takes her press still answers on its words.
//!
//! The window holds, from its top: a line she reads; a press; a list whose rows open; a strip of
//! two tabs, each holding a line; an expander whose heading opens it; a field with a heading; an
//! information bar whose words the program states as a plain copy; one it states nothing of; and a
//! client's row, whose copy is protected. With an argument `many` after the log's path it holds
//! six hundred lines beneath them, and with `unselectable` the same lines asked not to select, so
//! that the time each takes to draw can be read apart. Each press, row opened and tab chosen is
//! appended, a line each, to the file the first argument names.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("selects shows which text Windows lets a person select, and runs there alone");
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
        Border, Button, Expander, InfoBar, ItemInvokedInfo, ListView, ScrollViewer, StackPanel,
        TabView, TabViewItem, TextBlock, TextBox, ThemeBrush, Thickness, View, VirtualSource,
        WindowPlacement, WindowVisuals,
    };
    use pamba_windows::{Copied, Fault, Messages, Window};

    const ROWS: [&str; 2] = ["Row Therapeutic Massage", "Row Facial"];
    const STATED: &str = "The printer is out of paper.";
    const UNSTATED: &str = "Amina Said is waiting.";

    struct Selects {
        /// Whether many lines stand beneath, and whether they can be selected.
        many: Option<bool>,
    }

    type Message = String;

    impl Program for Selects {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            vec![message]
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Selects {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Selects> for Hand {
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

    fn tab(header: &str, line: &str) -> View {
        TabViewItem::new()
            .header(header)
            .content(TextBlock::new().text(line))
            .into()
    }

    fn view(selects: &Selects, messages: &Messages<Message>) -> Window {
        let row = |at: usize| TextBlock::new().text(ROWS.get(at).copied().unwrap_or_default());
        let mut parts: Vec<View> = vec![
            TextBlock::new()
                .text("Reading line of a client's note")
                .into(),
            Button::new()
                .content("Press on these words")
                .on_click(messages.message("pressed".to_owned()))
                .into(),
            ListView::new()
                .virtual_source(VirtualSource::new(0, ROWS.len(), |at| at, row))
                .on_item_invoked(messages.callback(|row: ItemInvokedInfo| {
                    format!("opened {} with {:?}", row.index, row.modifiers)
                }))
                .into(),
            TabView::new()
                .is_add_tab_button_visible(false)
                .height(90.0)
                .tab_items([
                    tab("First tab", "First tab's line"),
                    tab("Second tab", "Second tab's line"),
                ])
                .on_selection_changed(messages.callback(|at: Option<usize>| format!("tab {at:?}")))
                .into(),
            Expander::new()
                .header("Heading that opens")
                .content("Line under the heading")
                .into(),
            TextBox::new().header("Heading of a field").into(),
            pamba_windows::copies(
                InfoBar::new()
                    .is_open(true)
                    .is_closable(false)
                    .title("Not printed.")
                    .message(STATED),
                [Copied::plain(format!("Not printed. {STATED}"))],
            )
            .into(),
            InfoBar::new()
                .is_open(true)
                .is_closable(false)
                .message(UNSTATED)
                .into(),
            pamba_windows::copies(
                TextBlock::new().text("Client Amina Said 0712 345 678"),
                [Copied::protected("0712 345 678")],
            )
            .into(),
        ];
        if let Some(selectable) = selects.many {
            parts.extend((0..600).map(|at| {
                TextBlock::new()
                    .text(format!("Line {at} of many she reads"))
                    .is_text_selection_enabled(selectable)
                    .into()
            }));
        }
        let content = ScrollViewer::new().content(
            Border::new()
                .background(ThemeBrush::SolidBackground)
                .padding(Thickness::uniform(16.0))
                .content(StackPanel::new().spacing(12.0).children(parts)),
        );
        Window::new(content)
            .title("Selects")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 100,
                y: 20,
                width: 560,
                height: 900,
                maximized: false,
            }))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let mut arguments = std::env::args_os().skip(1);
        let log = arguments
            .next()
            .map_or_else(|| PathBuf::from("selects.log"), PathBuf::from);
        let many = arguments.next().map(|word| word == "many");
        pamba_windows::run(Selects { many }, Vec::new(), Hand { log }, view)
    }
}
