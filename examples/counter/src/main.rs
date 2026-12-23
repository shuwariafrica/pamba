//! A first window: a count, a press, and a field whose text the program keeps.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Element as _, TextStyle, button, card, column, row, spacer, text, text_field,
};
use pamba_windows::{Fault, Program, Window, run};

#[derive(Default)]
struct Counter {
    count: u32,
    name: String,
}

#[derive(Clone)]
enum Message {
    Add,
    Reset,
    Name(String),
}

impl Program for Counter {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Add => self.count += 1,
            Message::Reset => self.count = 0,
            Message::Name(name) => self.name = name,
        }
        Vec::new()
    }
}

fn view(counter: &Counter) -> Window<Message> {
    let greeting = if counter.name.is_empty() {
        "Hello".to_owned()
    } else {
        format!("Hello, {}", counter.name)
    };
    let nameless = counter.count > 2 && counter.name.is_empty();
    Window::new(
        "Counter",
        column((
            text(greeting).style(TextStyle::Subtitle),
            card(column((
                text(counter.count.to_string()).style(TextStyle::Display),
                text("presses").secondary(),
            ))),
            row((
                button("Press").accent().on_press(Message::Add),
                button("Reset").on_press(Message::Reset),
                spacer(),
                text("Every press reaches the program")
                    .caption()
                    .secondary(),
            )),
            text_field(counter.name.as_str())
                .label("Your name")
                .placeholder("Type it here")
                .on_change(Message::Name)
                .on_submit(Message::Add)
                .error(nameless.then_some("Three presses and still no name"))
                .max_width(320.0),
        ))
        .spacing(16.0)
        .padding(24.0),
    )
    .size(520.0, 420.0)
}

fn main() -> Result<(), Fault> {
    let count = std::env::args()
        .nth(1)
        .and_then(|count| count.parse().ok())
        .unwrap_or(0);
    run(
        Counter {
            count,
            ..Counter::default()
        },
        view,
    )
}
