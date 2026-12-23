//! A delivery counted in with a scanner: each code and Enter counts one; what is short or was never ordered is said,
//! and what was never ordered is heard as it is scanned, since she is looking at the boxes and not at the screen.
#![cfg_attr(windows, windows_subsystem = "windows")]
use std::collections::BTreeMap;

use pamba_windows::view::{Element as _, TextStyle, button, column, each, row, text, text_field};
use pamba_windows::{App, Fault, Program, Request, Sound, Window, app, focus, sound};

struct Delivery {
    ordered: BTreeMap<&'static str, u32>,
    came: BTreeMap<String, u32>,
    code: String,
    scans: u32,
}

#[derive(Clone)]
enum Message {
    Typed(String),
    Scanned,
    Undo(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Field {
    Code,
}

impl Default for Delivery {
    fn default() -> Self {
        let ordered = [("6001", 3), ("6002", 2), ("6003", 1)].into();
        Self {
            ordered,
            came: BTreeMap::new(),
            code: String::new(),
            scans: 0,
        }
    }
}

impl Program for Delivery {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            Message::Typed(code) => self.code = code,
            Message::Scanned => {
                let code = std::mem::take(&mut self.code);
                if !code.is_empty() {
                    let ordered = self.ordered.contains_key(code.as_str());
                    *self.came.entry(code).or_default() += 1;
                    self.scans += 1;
                    if !ordered {
                        return vec![sound(Sound::Error)];
                    }
                }
            }
            Message::Undo(code) => {
                if let Some(count) = self.came.get_mut(&code) {
                    *count = count.saturating_sub(1);
                }
                return vec![focus(Field::Code)];
            }
        }
        Vec::new()
    }
}

fn view(delivery: &Delivery) -> Window<Message> {
    let ordered = delivery.ordered.iter().map(|(code, wanted)| {
        let came = delivery.came.get(*code).copied().unwrap_or_default();
        line(code, format!("{came} of {wanted}"), came > 0)
    });
    let extra = delivery
        .came
        .iter()
        .filter(|(code, _)| !delivery.ordered.contains_key(code.as_str()));
    let extra = extra.map(|(code, came)| line(code, format!("{came}, not ordered"), *came > 0));
    Window::new(
        "Delivery",
        column((
            text(format!("Scanned {}", delivery.scans)).style(TextStyle::Title),
            text_field(delivery.code.as_str())
                .label("Code")
                .on_change(Message::Typed)
                .on_submit(Message::Scanned)
                .id(Field::Code),
            each(ordered.chain(extra)),
        ))
        .spacing(8.0)
        .padding(24.0),
    )
}

fn line(code: &str, said: String, some: bool) -> pamba_windows::view::View<Message> {
    let back = some.then(|| {
        button("One less")
            .name(format!("One less of {code}"))
            .on_press(Message::Undo(code.to_owned()))
    });
    row((text(code), text(said), back))
        .spacing(12.0)
        .key(code.to_owned())
        .into()
}

fn delivery() -> App<Delivery> {
    app(Delivery::default(), view).begin_with(vec![focus(Field::Code)])
}

fn main() -> Result<(), Fault> {
    delivery().run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pamba_windows::test::Missed;

    #[test]
    fn scans_in_a_row_are_each_counted_and_what_was_not_ordered_is_said() -> Result<(), Missed> {
        let mut at = delivery().test();
        for code in ["6001", "6002", "6001", "7777"] {
            at.type_text(code)?;
            at.enter()?;
        }
        assert!(
            at.says("2 of 3")
                && at.says("1 of 2")
                && at.says("0 of 1")
                && at.says("1, not ordered")
        );
        at.press("One less of 6001")?;
        at.type_text("6003")?;
        at.enter()?;
        assert!(at.says("1 of 3") && at.says("1 of 1"));
        // The one code that was never ordered was heard, and no other.
        assert_eq!(at.sounds(), [Sound::Error]);
        assert_eq!(at.problems(), []);
        Ok(())
    }
}
