//! A till: "Pay" opens the amount and sends the keyboard to it, and she types the figure and
//! Enter without looking. A second "Pay" while a payment is open does nothing, by the program's
//! own rule.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Element as _, TextStyle, button, card, column, each, row, text, text_field,
};
use pamba_windows::{Fault, Program, Request, Window, focus, run};

#[derive(Default)]
struct Till {
    /// The amount being entered, while a payment is open.
    paying: Option<String>,
    taken: Vec<u32>,
    wrong: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Pay,
    Amount(String),
    Take,
    Cancel,
}

/// What the program calls the views it sends the keyboard to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Amount,
    Pay,
}

impl Program for Till {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            // A payment already open is not opened again: her second press does nothing.
            Message::Pay if self.paying.is_some() => Vec::new(),
            Message::Pay => {
                self.paying = Some(String::new());
                self.wrong = None;
                vec![focus(Place::Amount)]
            }
            Message::Amount(amount) => {
                self.paying = self.paying.as_ref().map(|_| amount);
                self.wrong = None;
                Vec::new()
            }
            Message::Take => match self.paying.as_deref().map(str::parse::<u32>) {
                Some(Ok(amount)) if amount > 0 => {
                    self.taken.push(amount);
                    self.paying = None;
                    vec![focus(Place::Pay)]
                }
                Some(_) => {
                    self.wrong = Some("Enter the amount in whole shillings");
                    Vec::new()
                }
                None => Vec::new(),
            },
            Message::Cancel => {
                self.paying = None;
                self.wrong = None;
                vec![focus(Place::Pay)]
            }
        }
    }
}

fn view(till: &Till) -> Window<Message> {
    let total: u32 = till.taken.iter().sum();
    let paying = till.paying.as_deref().map(|amount| {
        card(column((
            text_field(amount)
                .label("Amount")
                .on_change(Message::Amount)
                .on_submit(Message::Take)
                .error(till.wrong)
                .id(Place::Amount)
                .max_width(240.0),
            row((
                button("Take").accent().on_press(Message::Take),
                button("Cancel").on_press(Message::Cancel),
            )),
        )))
    });
    Window::new(
        "Till",
        column((
            text(format!("Taken today: {total}")).style(TextStyle::Subtitle),
            button("Pay").on_press(Message::Pay).id(Place::Pay),
            paying,
            each(
                till.taken
                    .iter()
                    .enumerate()
                    .map(|(at, amount)| text(format!("Payment {}: {amount}", at + 1))),
            ),
        ))
        .spacing(12.0)
        .padding(24.0),
    )
    .size(420.0, 460.0)
}

fn main() -> Result<(), Fault> {
    run(Till::default(), view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::Act;
    use pamba_windows::test::{Missed, Tester};

    use super::{Message, Place, Till, view};
    use pamba_windows::{Program as _, focus};

    #[test]
    fn pay_sends_the_keyboard_to_the_amount() {
        assert_eq!(Till::default().update(Message::Pay), [focus(Place::Amount)]);
    }

    #[test]
    fn a_second_pay_while_one_is_open_does_nothing() {
        let mut till = Till::default();
        till.update(Message::Pay);
        till.update(Message::Amount("300".into()));
        assert_eq!(till.update(Message::Pay), []);
        assert_eq!(till.paying.as_deref(), Some("300"));
    }

    #[test]
    fn pay_a_figure_and_enter_take_the_payment_without_a_look() -> Result<(), Missed> {
        let mut till = Tester::new(Till::default(), view);
        till.press("Pay")?;
        till.type_text("500")?;
        till.enter()?;
        assert!(till.says("Taken today: 500"));
        // The keyboard is back on "Pay": Enter opens the next payment.
        assert_eq!(till.focused().as_deref(), Some("Pay"));
        till.enter()?;
        till.type_text("abc")?;
        till.enter()?;
        assert!(till.says("Enter the amount in whole shillings"));
        assert_eq!(till.problems(), []);
        Ok(())
    }

    #[test]
    fn a_model_handed_the_window_pays_by_the_same_messages_as_a_hand() -> Result<(), Missed> {
        let mut till = Tester::new(Till::default(), view);
        // What stands in the window, as a model is handed it.
        let stands = till.outline().to_json();
        assert!(
            stands.contains(r#""role":"button","name":"Pay","can":["press"]"#),
            "{stands}"
        );
        let at = |till: &Tester<Till>, name: &str| {
            let outline = till.outline();
            outline
                .things()
                .iter()
                .position(|thing| thing.name == name)
                .unwrap_or(usize::MAX)
        };
        // What it answers with, read as acts and done.
        let pay = at(&till, "Pay");
        till.perform(&Act::Press { at: pay })?;
        let amount = at(&till, "Amount");
        for answer in [
            format!(r#"{{"act":"type","at":{amount},"text":"750"}}"#),
            format!(r#"{{"act":"enter","at":{amount}}}"#),
        ] {
            let act = Act::from_json(&answer).ok_or(Missed::Unsettled)?;
            till.perform(&act)?;
        }
        assert!(till.says("Taken today: 750"));
        // An act on what is no longer there does nothing and says so.
        assert!(matches!(
            till.perform(&Act::Enter { at: amount }),
            Err(Missed::Unable { .. })
        ));
        Ok(())
    }
}
