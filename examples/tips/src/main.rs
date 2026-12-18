//! A teaching tip holding a table of keys, as a desk's F1 map shows the keys that act where she
//! stands: "Open at prose width" opens it at Windows' cap for every tip, "Open as wide as its
//! content" opens it wide to its content within the window's room. Each closes by Escape or a
//! press elsewhere, and neither takes the keyboard.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("tips shows a teaching tip as wide as its content, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Button, Grid, GridLength, Orientation, StackPanel, TeachingTip, TextBlock, TextWrapping,
        View, WideToContent,
    };
    use pamba_windows::{Fault, Messages, Window};

    /// Each key and what it does where she stands.
    const KEYS: [(&str, &str); 6] = [
        (
            "Ctrl+Enter",
            "Take payment for the open sale by the means it last took",
        ),
        (
            "F2",
            "Change the quantity of the line the keyboard stands on",
        ),
        (
            "Ctrl+D",
            "Give a discount on the line, which a manager's word confirms",
        ),
        (
            "Ctrl+Shift+N",
            "Open a new sale beside this one without closing it",
        ),
        (
            "Escape",
            "Put down what is open, then step back out of the sale",
        ),
        ("Ctrl+P", "Print the receipt of the last sale again"),
    ];

    /// Which tip stands open.
    #[derive(Clone, Copy, Default, PartialEq)]
    enum Open {
        #[default]
        Neither,
        Prose,
        Wide,
    }

    #[derive(Default)]
    struct Keys {
        open: Open,
    }

    #[derive(Clone, Debug)]
    enum Message {
        OpenProse,
        OpenWide,
        Closed,
    }

    impl Program for Keys {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            self.open = match message {
                Message::OpenProse => Open::Prose,
                Message::OpenWide => Open::Wide,
                Message::Closed => Open::Neither,
            };
            Vec::new()
        }
    }

    // A press here only changes what is drawn, which every drawing shows.
    impl Pressed for Keys {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Keys> for Hand {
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

    /// The table: each key in a column as wide as the widest, what it does in the rest, wrapping
    /// there where the tip is narrower than its words.
    fn map() -> Grid {
        let cells = KEYS.iter().enumerate().flat_map(|(row, &(key, act))| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap,
                reason = "the table holds six rows"
            )]
            let row = row as i32;
            [
                TextBlock::new().text(key).grid_row(row).into(),
                TextBlock::new()
                    .text(act)
                    .automation_name(act)
                    .text_wrapping(TextWrapping::Wrap)
                    .grid_row(row)
                    .grid_column(1)
                    .into(),
            ]
        });
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR])
            .rows(KEYS.iter().map(|_| GridLength::Auto))
            .column_spacing(24.0)
            .row_spacing(8.0)
            .children(cells.collect::<Vec<View>>())
    }

    fn tip(title: &str, open: bool, messages: &Messages<Message>) -> TeachingTip {
        TeachingTip::new()
            .title(title)
            .content(map())
            .is_light_dismiss_enabled(true)
            .is_open(open)
            .on_closed(messages.message(Message::Closed))
    }

    fn view(keys: &Keys, messages: &Messages<Message>) -> Window {
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children([
                press("Open at prose width", Message::OpenProse, messages),
                press("Open as wide as its content", Message::OpenWide, messages),
            ]);
        let prose: View = tip(
            "Keys here, at prose width",
            keys.open == Open::Prose,
            messages,
        )
        .into();
        let wide: View = tip(
            "Keys here, as wide as its content",
            keys.open == Open::Wide,
            messages,
        )
        .wide_to_content()
        .into();
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .children([presses.into(), prose, wide]),
        )
        .title("Tips")
    }

    pub(super) fn run() -> Result<(), Fault> {
        pamba_windows::run(Keys::default(), Vec::new(), Hand, view)
    }
}
