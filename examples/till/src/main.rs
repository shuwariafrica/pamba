//! A till: "Pay" opens the amount and sends the keyboard to it, and she types the figure and
//! Enter without looking. A second "Pay" while a payment is open does nothing, by the program's
//! own rule. It speaks English and Kiswahili: it begins in the one she has set Windows to, and
//! she changes it as she works.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Element as _, TextStyle, button, card, column, each, picker, row, text, text_field,
};
use pamba_windows::{Fault, Program, Request, Window, focus, languages, run};

/// The words the till draws, in each language it speaks. Every language gives every one: a
/// word added here is missing in each until it is written, and the compiler says so.
trait Words {
    /// The language's own tag, which the window says its words are in.
    fn tag(&self) -> &'static str;
    fn title(&self) -> &'static str;
    fn language(&self) -> &'static str;
    fn pay(&self) -> &'static str;
    fn amount(&self) -> &'static str;
    fn take(&self) -> &'static str;
    fn cancel(&self) -> &'static str;
    fn not_whole(&self) -> &'static str;
    fn taken_today(&self, total: u32) -> String;
    fn payment(&self, number: usize, amount: u32) -> String;
}

struct English;
struct Kiswahili;

impl Words for English {
    fn tag(&self) -> &'static str {
        "en"
    }
    fn title(&self) -> &'static str {
        "Till"
    }
    fn language(&self) -> &'static str {
        "Language"
    }
    fn pay(&self) -> &'static str {
        "Pay"
    }
    fn amount(&self) -> &'static str {
        "Amount"
    }
    fn take(&self) -> &'static str {
        "Take"
    }
    fn cancel(&self) -> &'static str {
        "Cancel"
    }
    fn not_whole(&self) -> &'static str {
        "Enter the amount in whole shillings"
    }
    fn taken_today(&self, total: u32) -> String {
        format!("Taken today: {total}")
    }
    fn payment(&self, number: usize, amount: u32) -> String {
        format!("Payment {number}: {amount}")
    }
}

impl Words for Kiswahili {
    fn tag(&self) -> &'static str {
        "sw"
    }
    fn title(&self) -> &'static str {
        "Kaunta ya malipo"
    }
    fn language(&self) -> &'static str {
        "Lugha"
    }
    fn pay(&self) -> &'static str {
        "Lipa"
    }
    fn amount(&self) -> &'static str {
        "Kiasi"
    }
    fn take(&self) -> &'static str {
        "Pokea"
    }
    fn cancel(&self) -> &'static str {
        "Ghairi"
    }
    fn not_whole(&self) -> &'static str {
        "Weka kiasi kwa shilingi kamili"
    }
    fn taken_today(&self, total: u32) -> String {
        format!("Imepokelewa leo: {total}")
    }
    fn payment(&self, number: usize, amount: u32) -> String {
        format!("Malipo {number}: {amount}")
    }
}

/// The languages the till speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Speaks {
    #[default]
    English,
    Kiswahili,
}

impl Speaks {
    fn words(self) -> &'static dyn Words {
        match self {
            Self::English => &English,
            Self::Kiswahili => &Kiswahili,
        }
    }

    /// The first of the languages she asked for that the till speaks, or else English.
    fn of(asked: &[String]) -> Self {
        asked
            .iter()
            .find_map(|tag| match tag.split('-').next() {
                Some("sw") => Some(Self::Kiswahili),
                Some("en") => Some(Self::English),
                _ => None,
            })
            .unwrap_or_default()
    }
}

#[derive(Default)]
struct Till {
    speaks: Speaks,
    /// The amount being entered, while a payment is open.
    paying: Option<String>,
    taken: Vec<u32>,
    /// Whether what she entered is no whole sum.
    wrong: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Pay,
    Amount(String),
    Take,
    Cancel,
    Speak(Speaks),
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
                self.wrong = false;
                vec![focus(Place::Amount)]
            }
            Message::Amount(amount) => {
                self.paying = self.paying.as_ref().map(|_| amount);
                self.wrong = false;
                Vec::new()
            }
            Message::Take => match self.paying.as_deref().map(str::parse::<u32>) {
                Some(Ok(amount)) if amount > 0 => {
                    self.taken.push(amount);
                    self.paying = None;
                    vec![focus(Place::Pay)]
                }
                Some(_) => {
                    self.wrong = true;
                    Vec::new()
                }
                None => Vec::new(),
            },
            Message::Cancel => {
                self.paying = None;
                self.wrong = false;
                vec![focus(Place::Pay)]
            }
            Message::Speak(speaks) => {
                self.speaks = speaks;
                Vec::new()
            }
        }
    }
}

fn view(till: &Till) -> Window<Message> {
    let words = till.speaks.words();
    let total: u32 = till.taken.iter().sum();
    let paying = till.paying.as_deref().map(|amount| {
        card(column((
            text_field(amount)
                .label(words.amount())
                .on_change(Message::Amount)
                .on_submit(Message::Take)
                .error(till.wrong.then(|| words.not_whole()))
                .id(Place::Amount)
                .max_width(240.0),
            row((
                button(words.take()).accent().on_press(Message::Take),
                button(words.cancel()).on_press(Message::Cancel),
            )),
        )))
    });
    Window::new(
        words.title(),
        column((
            text(words.taken_today(total)).style(TextStyle::Subtitle),
            button(words.pay()).on_press(Message::Pay).id(Place::Pay),
            paying,
            each(
                till.taken
                    .iter()
                    .enumerate()
                    .map(|(at, amount)| text(words.payment(at + 1, *amount))),
            ),
            // Each language is called by its own name, whichever is spoken.
            picker(
                [
                    (Speaks::English, "English"),
                    (Speaks::Kiswahili, "Kiswahili"),
                ],
                Some(&till.speaks),
            )
            .label(words.language())
            .on_choose(Message::Speak),
        ))
        .spacing(12.0)
        .padding(24.0),
    )
    .size(420.0, 520.0)
    .language(words.tag())
}

fn main() -> Result<(), Fault> {
    let till = Till {
        speaks: Speaks::of(&languages()),
        ..Till::default()
    };
    run(till, view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::Act;
    use pamba_windows::test::{Missed, Tester};

    use super::{Message, Place, Till, view};
    use pamba_windows::{Program as _, focus};

    #[test]
    fn it_speaks_the_first_language_she_asked_for_that_it_knows_and_is_paid_in_it()
    -> Result<(), Missed> {
        use super::Speaks;
        let asked = |tags: &[&str]| -> Vec<String> { tags.iter().map(|&tag| tag.into()).collect() };
        assert_eq!(
            Speaks::of(&asked(&["fr-FR", "sw-TZ", "en-GB"])),
            Speaks::Kiswahili
        );
        assert_eq!(Speaks::of(&asked(&["fr-FR"])), Speaks::English);

        let mut till = Tester::new(Till::default(), view);
        till.choose("Language", "Kiswahili")?;
        assert_eq!(till.outline().language(), Some("sw"));
        till.press("Lipa")?;
        till.type_text("abc")?;
        till.enter()?;
        assert!(till.says("Weka kiasi kwa shilingi kamili"));
        till.type_into("Kiasi", "500")?;
        till.enter()?;
        assert!(till.says("Imepokelewa leo: 500") && till.says("Malipo 1: 500"));
        till.choose("Lugha", "English")?;
        assert!(till.says("Taken today: 500"));
        assert_eq!(till.problems(), []);
        Ok(())
    }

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
