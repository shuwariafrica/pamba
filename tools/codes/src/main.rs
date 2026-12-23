//! What a scanner sends: a code and Enter, and the next at once. Each code stands in the order it
//! was typed, in a field and in one that offers, and a payment opened by a key takes the sum typed
//! straight after it, however long the program is about each.
//!
//! ```text
//! codes [how many milliseconds the program takes over each]
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{Element as _, KeyboardKey, Shortcut, button, column, text, text_field};
use pamba_windows::{Fault, Program, Request, Window, focus, run};

#[derive(Default)]
struct Codes {
    slow: Duration,
    code: String,
    taken: Vec<String>,
    sought: String,
    found: Vec<String>,
    /// The sum being typed, while a payment is open.
    sum: Option<String>,
    sums: Vec<String>,
}

#[derive(Clone)]
enum Message {
    Code(String),
    Coded,
    Sought(String),
    Found,
    Take(String),
    Pay,
    Sum(String),
    Paid,
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum Place {
    Code,
    Sum,
}

impl Program for Codes {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        if matches!(
            message,
            Message::Coded | Message::Found | Message::Pay | Message::Paid
        ) {
            std::thread::sleep(self.slow);
        }
        match message {
            Message::Code(code) => self.code = code,
            Message::Coded => self.taken.push(std::mem::take(&mut self.code)),
            Message::Sought(sought) => self.sought = sought,
            Message::Found => self.found.push(std::mem::take(&mut self.sought)),
            Message::Take(offered) => {
                self.sought.clear();
                self.found.push(offered);
            }
            Message::Pay => {
                self.sum = Some(String::new());
                return vec![focus(Place::Sum)];
            }
            Message::Sum(sum) => self.sum = Some(sum),
            Message::Paid => {
                self.sums.extend(self.sum.take());
                return vec![focus(Place::Code)];
            }
        }
        Vec::new()
    }
}

fn view(codes: &Codes) -> Window<Message> {
    let offers = ["Bread", "Milk"].map(|offer| (offer.to_owned(), offer));
    let offers = offers
        .into_iter()
        .filter(|(offer, _)| !codes.sought.is_empty() && offer.starts_with(&codes.sought));
    Window::new(
        "Codes",
        column((
            text_field(codes.code.as_str())
                .label("Code")
                .on_change(Message::Code)
                .on_submit(Message::Coded)
                .id(Place::Code),
            text_field(codes.sought.as_str())
                .label("Find")
                .on_change(Message::Sought)
                .on_submit(Message::Found)
                .offers(offers, Message::Take),
            button("Pay").on_press(Message::Pay),
            codes.sum.as_deref().map(|sum| {
                text_field(sum)
                    .label("Sum")
                    .on_change(Message::Sum)
                    .on_submit(Message::Paid)
                    .id(Place::Sum)
            }),
            text(format!("Codes: {}", codes.taken.join(", "))),
            text(format!("Found: {}", codes.found.join(", "))),
            text(format!("Sums: {}", codes.sums.join(", "))),
        ))
        .spacing(8.0)
        .padding(16.0),
    )
    .size(640.0, 480.0)
    .shortcut(Shortcut::key(KeyboardKey::F(8)), Message::Pay)
}

fn main() -> Result<(), Fault> {
    let slow = std::env::args().nth(1).and_then(|slow| slow.parse().ok());
    run(
        Codes {
            slow: Duration::from_millis(slow.unwrap_or(0)),
            ..Codes::default()
        },
        view,
    )
}
