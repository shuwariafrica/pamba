use pamba::{Loop, Manual, Never, Pressed, Program};

use crate::probe::{Message, Probe, World};

/// A program that keeps every message it is stepped with, and answers an early press with another message.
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

    fn early(&self, _press: &'static str) -> Option<&'static str> {
        Some("not made")
    }
}

fn till() -> Loop<Till, ()> {
    Loop::start(
        Till {
            stepped: Vec::new(),
        },
        Vec::new(),
        (),
        Manual::new(),
    )
}

#[test]
fn an_early_press_steps_nothing_where_the_program_says_nothing_of_it() {
    let (world, _seen) = World::new();
    let mut probe = Loop::start(Probe::default(), Vec::new(), world, Manual::new());

    probe.early(Message::Note("early"));

    assert_eq!(probe.program().told, Vec::<(&str, u32)>::new());
}

#[test]
fn an_early_press_the_program_answers_with_another_message_steps_that_one() {
    let mut running = till();

    running.early("add");

    assert_eq!(running.program().stepped, ["not made"]);
}
