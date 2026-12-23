//! A form whose questions depend on her answers. What is wrong is said beneath the field it is
//! wrong in, the keyboard is sent to the first such field, and a screen reader is told.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Element as _, Menu, Severity, TextStyle, View, button, card, checkbox, choice, column, notice,
    picker, row, scroll, slider, spacer, switch, text, text_field,
};
use pamba_windows::{Fault, Performer, Program, Running, Sender, Window, announce, app, focus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Cut,
    Colour,
    Fitting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shade {
    Copper,
    Ash,
    Black,
}

/// What the program calls the fields it sends the keyboard to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Field {
    Name,
    Kind,
    Shade,
    Tested,
    Phone,
}

#[derive(Default)]
struct Booking {
    name: String,
    kind: Option<Kind>,
    shade: Option<Shade>,
    tested: bool,
    minutes: f64,
    remind: bool,
    phone: String,
    /// Whether she has asked to book, from when what is wrong is shown.
    asked: bool,
    booked: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Name(String),
    Kind(Kind),
    Shade(Shade),
    Tested(bool),
    Minutes(f64),
    Remind(bool),
    Phone(String),
    Book,
    Clear,
    Seen,
}

#[derive(Debug, PartialEq)]
enum Effect {
    Focus(Field),
    Say(String),
}

impl Booking {
    /// What is wrong with what `field` holds, as the form now stands.
    fn wrong(&self, field: Field) -> Option<&'static str> {
        match field {
            Field::Name if self.name.trim().is_empty() => Some("Say who the visit is for"),
            Field::Kind if self.kind.is_none() => Some("Choose what the visit is for"),
            Field::Shade if self.kind == Some(Kind::Colour) && self.shade.is_none() => {
                Some("Choose a colour")
            }
            Field::Tested if self.kind == Some(Kind::Colour) && !self.tested => {
                Some("A colour needs its patch test first")
            }
            Field::Phone if self.remind && !phone(&self.phone) => {
                Some("A reminder needs a number of at least nine digits")
            }
            _ => None,
        }
    }

    /// The first field that holds something wrong, in the order she meets them.
    fn first_wrong(&self) -> Option<(Field, &'static str)> {
        [
            Field::Name,
            Field::Kind,
            Field::Shade,
            Field::Tested,
            Field::Phone,
        ]
        .into_iter()
        .find_map(|field| self.wrong(field).map(|wrong| (field, wrong)))
    }

    /// What is wrong in `field`, once she has asked to book.
    fn shown(&self, field: Field) -> Option<&'static str> {
        self.wrong(field).filter(|_| self.asked)
    }
}

fn phone(number: &str) -> bool {
    number.chars().filter(char::is_ascii_digit).count() >= 9
        && number
            .chars()
            .all(|digit| digit.is_ascii_digit() || " +-".contains(digit))
}

impl Program for Booking {
    type Message = Message;
    type Effect = Effect;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Name(name) => self.name = name,
            Message::Kind(kind) => {
                self.kind = Some(kind);
                self.minutes = match kind {
                    Kind::Cut => 30.0,
                    Kind::Colour => 90.0,
                    Kind::Fitting => 45.0,
                };
            }
            Message::Shade(shade) => self.shade = Some(shade),
            Message::Tested(tested) => self.tested = tested,
            Message::Minutes(minutes) => self.minutes = minutes,
            Message::Remind(remind) => {
                self.remind = remind;
                if remind {
                    return vec![Effect::Focus(Field::Phone)];
                }
            }
            Message::Phone(number) => self.phone = number,
            Message::Book => {
                self.asked = true;
                return match self.first_wrong() {
                    Some((field, wrong)) => {
                        vec![Effect::Focus(field), Effect::Say(wrong.to_owned())]
                    }
                    None => {
                        let said = format!("Booked {} for {:.0} minutes", self.name, self.minutes);
                        let booked = std::mem::take(&mut self.booked);
                        *self = Self {
                            booked,
                            ..Self::default()
                        };
                        self.booked.push(said.clone());
                        vec![Effect::Focus(Field::Name), Effect::Say(said)]
                    }
                };
            }
            Message::Clear => {
                let booked = std::mem::take(&mut self.booked);
                *self = Self {
                    booked,
                    ..Self::default()
                };
                return vec![Effect::Focus(Field::Name)];
            }
            Message::Seen => {
                self.booked.clear();
            }
        }
        Vec::new()
    }
}

struct Windows;

impl Performer<Booking> for Windows {
    fn perform(&mut self, effect: Effect, _messages: &Sender<Message>) {
        match effect {
            Effect::Focus(field) => focus(field),
            Effect::Say(words) => announce(words),
        }
    }

    fn subscribe(&mut self, never: &!, _messages: Sender<Message>) -> Running {
        *never
    }
}

/// What is wrong, beneath something that is no field of text.
fn wrong_beneath(wrong: Option<&'static str>) -> Option<View<Message>> {
    wrong.map(|wrong| {
        text(wrong)
            .caption()
            .paint(pamba_windows::view::ThemeColor::Critical)
            .into()
    })
}

fn view(booking: &Booking) -> Window<Message> {
    let colour = (booking.kind == Some(Kind::Colour)).then(|| {
        card(column((
            picker(
                [
                    (Shade::Copper, "Copper"),
                    (Shade::Ash, "Ash"),
                    (Shade::Black, "Black"),
                ],
                booking.shade.as_ref(),
            )
            .label("Colour")
            .on_choose(Message::Shade)
            .id(Field::Shade),
            wrong_beneath(booking.shown(Field::Shade)),
            checkbox("Her patch test is done", booking.tested)
                .on_change(Message::Tested)
                .id(Field::Tested),
            wrong_beneath(booking.shown(Field::Tested)),
        )))
    });
    let reminder = booking.remind.then(|| {
        text_field(booking.phone.as_str())
            .label("Her number")
            .placeholder("0722 555 202")
            .on_change(Message::Phone)
            .on_submit(Message::Book)
            .error(booking.shown(Field::Phone))
            .id(Field::Phone)
            .max_width(260.0)
    });
    let booked = booking
        .booked
        .last()
        .map(|said| notice(Severity::Success, "Booked", said.as_str()).on_close(Message::Seen));
    let form = column((
        booked,
        text("New visit").style(TextStyle::Subtitle).heading(1),
        text_field(booking.name.as_str())
            .label("Who is it for?")
            .on_change(Message::Name)
            .on_submit(Message::Book)
            .error(booking.shown(Field::Name))
            .id(Field::Name)
            .max_width(320.0),
        choice(
            [
                (Kind::Cut, "A cut"),
                (Kind::Colour, "A colour"),
                (Kind::Fitting, "A fitting"),
            ],
            booking.kind.as_ref(),
        )
        .label("What is it for?")
        .on_choose(Message::Kind)
        .id(Field::Kind),
        wrong_beneath(booking.shown(Field::Kind)),
        colour,
        booking.kind.map(|_| {
            slider(booking.minutes, 15.0..=180.0)
                .step(15.0)
                .label(format!("How long: {:.0} minutes", booking.minutes))
                .on_change(Message::Minutes)
                .max_width(320.0)
        }),
        switch("Send her a reminder", booking.remind).on_change(Message::Remind),
        reminder,
        row((
            button("Book").accent().on_press(Message::Book).menu(
                Menu::new()
                    .item("Book", Message::Book)
                    .item("Clear the form", Message::Clear),
            ),
            button("Clear").on_press(Message::Clear),
            spacer(),
        )),
    ))
    .spacing(14.0)
    .padding(24.0);
    Window::new("New visit", scroll(form)).size(520.0, 640.0)
}

fn main() -> Result<(), Fault> {
    app(Booking::default(), view)
        .performer(Windows)
        .effects(vec![Effect::Focus(Field::Name)])
        .run()
}

#[cfg(test)]
mod tests {
    use pamba_windows::Program as _;
    use pamba_windows::test::{Missed, Tester};

    use super::{Booking, Effect, Field, Message, Windows, view};

    fn form() -> Tester<Booking, Windows, fn(&Booking) -> pamba_windows::Window<Message>> {
        Tester::with(
            Booking::default(),
            vec![Effect::Focus(Field::Name)],
            Windows,
            view,
        )
    }

    #[test]
    fn a_colour_asks_for_its_shade_and_its_patch_test_and_a_cut_does_not() -> Result<(), Missed> {
        let mut form = form();
        assert!(!form.says("patch test"));
        form.choose("What is it for?", "A colour")?;
        assert!(form.says("Her patch test is done"));
        form.choose("What is it for?", "A cut")?;
        assert!(!form.says("patch test"));
        Ok(())
    }

    #[test]
    fn booking_with_nothing_entered_says_what_is_wrong_at_the_first_field_and_sends_her_there()
    -> Result<(), Missed> {
        let mut form = form();
        form.press("Book")?;
        assert!(form.says("Say who the visit is for"));
        assert_eq!(form.focused().as_deref(), Some("Who is it for?"));
        assert_eq!(form.announced(), ["Say who the visit is for"]);
        // What she types goes where the keyboard was sent, and what was wrong there goes.
        form.type_text("Asha")?;
        assert!(!form.says("Say who the visit is for"));
        Ok(())
    }

    #[test]
    fn a_whole_visit_is_typed_and_booked_without_a_look_at_the_keyboards_place()
    -> Result<(), Missed> {
        let mut form = form();
        // The keyboard begins in the name.
        form.type_text("Asha Mwangi")?;
        form.choose("What is it for?", "A colour")?;
        form.choose("Colour", "Copper")?;
        form.press("Her patch test is done")?;
        form.press("Send her a reminder")?;
        // Turning the reminder on sends the keyboard to her number.
        form.type_text("0722 555 202")?;
        form.enter()?;
        assert!(form.says("Booked Asha Mwangi for 90 minutes"));
        assert_eq!(form.focused().as_deref(), Some("Who is it for?"));
        assert_eq!(form.problems(), []);
        Ok(())
    }

    #[test]
    fn a_reminder_with_a_short_number_is_refused_at_the_number() {
        let mut booking = Booking {
            name: "Asha".into(),
            kind: Some(super::Kind::Cut),
            remind: true,
            phone: "0722".into(),
            ..Booking::default()
        };
        assert_eq!(
            booking.update(Message::Book),
            [
                Effect::Focus(Field::Phone),
                Effect::Say("A reminder needs a number of at least nine digits".into())
            ]
        );
    }
}
