//! A client's conversation, on a desktop: its messages in an area that opens at the newest and
//! follows new ones while she stands there, a reply that comes back with the words she kept and
//! the caret after them, and a row of acts whose overdue promise carries its sign in the theme's
//! tone for care.
//!
//! "Add message" adds one at the foot; "Go to newest" scrolls there; "Newer below" stands while
//! she has scrolled back. Each step, and each change of whether the area stands at its end, is
//! appended, a line each, to the file the first argument names.
//!
//! ```text
//! thread <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("thread runs on Windows alone");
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
    use std::rc::Rc;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Appearance, Button, EndAnchor as _, FillColor, Grid, GridLength, InsetContent as _,
        ScrollView, Sign, StackPanel, Symbol, TextBlock, TextBox, Thickness, View, act, act_row,
    };
    use pamba_windows::{Caret, Fault, Messages, Nameable as _, Window};

    /// The words she kept in the reply when she left the conversation.
    const KEPT: &str = "Your visit is Tuesday at two";

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        Reply,
    }

    struct Thread {
        messages: Vec<String>,
        reply: String,
        at_end: bool,
        to_end: u64,
        appearance: Option<Appearance>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Add,
        ToNewest,
        AtEnd(bool),
        Reply(String),
        Appeared(Appearance),
        Kept,
    }

    enum Effect {
        StandInReply,
        Log(String),
    }

    impl Program for Thread {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Add => {
                    let number = self.messages.len() + 1;
                    self.messages.push(format!("Message {number}"));
                    vec![Effect::Log(format!("added {number}"))]
                }
                Message::ToNewest => {
                    self.to_end += 1;
                    vec![Effect::Log("to newest".to_owned())]
                }
                Message::AtEnd(at_end) => {
                    self.at_end = at_end;
                    vec![Effect::Log(format!("at end {at_end}"))]
                }
                Message::Reply(reply) => {
                    self.reply = reply;
                    Vec::new()
                }
                Message::Appeared(appearance) => {
                    self.appearance = Some(appearance);
                    Vec::new()
                }
                Message::Kept => vec![Effect::Log("kept".to_owned())],
            }
        }
    }

    // Each press's step holds what it comes to.
    impl Pressed for Thread {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Hand {
        fn log(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    impl Performer<Thread> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, _messages: &Sender<Message>) {
            match effect {
                Effect::StandInReply => pamba_windows::focus_with(Place::Reply, Caret::End),
                Effect::Log(line) => self.log(&line),
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(messages: &Messages<Message>, name: &'static str, message: Message) -> View {
        Button::new()
            .height(32.0)
            .automation_name(name)
            .on_click(messages.press(message))
            .content(name)
            .into()
    }

    fn view(thread: &Thread, messages: &Messages<Message>) -> Window {
        let caution = thread
            .appearance
            .map(|appearance| appearance.brush(FillColor::SystemCaution));
        let mut overdue = Sign::glyph('\u{E7BA}');
        if let Some(caution) = caution {
            overdue = overdue.tone(caution);
        }
        let acts = act_row([
            act("Mark kept", messages.press(Message::Kept)).sign(overdue),
            act("Close", messages.press(Message::Kept)).sign(Symbol::Cancel),
        ]);
        let rows: Vec<View> = thread
            .messages
            .iter()
            .map(|words| {
                TextBlock::new()
                    .text(words)
                    .margin(Thickness::uniform(4.0))
                    .into()
            })
            .collect();
        let area = ScrollView::new()
            .automation_name("Messages")
            .grid_row(1)
            .inset_content(StackPanel::new().children(rows))
            .anchored_at_end()
            .on_at_end(messages.callback(Message::AtEnd))
            .scroll_to_end_on(thread.to_end);
        let below = if thread.at_end { "" } else { "Newer below" };
        let foot = StackPanel::new().grid_row(2).spacing(8.0).children(vec![
            TextBlock::new().automation_name("Below").text(below).into(),
            press(messages, "Add message", Message::Add),
            press(messages, "Go to newest", Message::ToNewest),
            TextBox::new()
                .accepts_return(true)
                .automation_name("Reply")
                .text(&thread.reply)
                .on_text_changed(
                    messages.callback(|text: Rc<str>| Message::Reply(text.to_string())),
                )
                .named(Place::Reply),
        ]);
        Window::new(
            Grid::new()
                .margin(Thickness::uniform(16.0))
                .rows([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
                .children(vec![acts.into(), View::from(area), foot.into()]),
        )
        .title("Thread")
        .on_appearance(messages.callback(Message::Appeared))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("thread.log"), PathBuf::from);
        let thread = Thread {
            messages: (1..=60).map(|number| format!("Message {number}")).collect(),
            reply: KEPT.to_owned(),
            at_end: false,
            to_end: 0,
            appearance: None,
        };
        pamba_windows::run(thread, vec![Effect::StandInReply], Hand { log }, view)
    }
}
