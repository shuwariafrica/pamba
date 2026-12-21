use pamba::{Loop, Manual, Never, Pressed, Program};

/// A program that keeps every message it is stepped with, and answers a press on what she cannot
/// have seen with another message.
struct Till {
    stepped: Vec<&'static str>,
}

impl Program for Till {
    type Message = &'static str;
    type Effect = Never;
    type Subscription = Never;
    type Moment = ();

    fn update(&mut self, message: &'static str, _now: &()) -> Vec<Never> {
        self.stepped.push(message);
        Vec::new()
    }
}

impl Pressed for Till {
    type Place = Never;

    fn answered(&self) -> bool {
        true
    }

    fn unseen(&self, _press: &'static str) -> Option<&'static str> {
        Some("not taken")
    }
}

/// The shortest program: it says nothing of a press she cannot have seen.
struct Plain(Vec<&'static str>);

impl Program for Plain {
    type Message = &'static str;
    type Effect = Never;
    type Subscription = Never;
    type Moment = ();

    fn update(&mut self, message: &'static str, _now: &()) -> Vec<Never> {
        self.0.push(message);
        Vec::new()
    }
}

impl Pressed for Plain {
    type Place = Never;

    fn answered(&self) -> bool {
        true
    }
}

fn till() -> Loop<Till, ()> {
    let till = Till {
        stepped: Vec::new(),
    };
    Loop::start(till, Vec::new(), (), Manual::new())
}

#[test]
fn a_press_on_what_she_cannot_have_seen_takes_nothing_where_the_program_says_nothing() {
    let mut running = Loop::start(Plain(Vec::new()), Vec::new(), (), Manual::new());

    running.unseen("pay");

    assert_eq!(
        running.program().0,
        Vec::<&str>::new(),
        "the payment was taken"
    );
}

#[test]
fn a_press_the_program_answers_with_another_message_steps_that_one() {
    let mut running = till();

    running.unseen("pay");

    assert_eq!(running.program().stepped, ["not taken"]);
}
