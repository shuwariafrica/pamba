use pamba::{Loop, Manual, Never, Pressed, Program};

use crate::probe::{Message, Probe, World};

/// What a till's `early` answers for each press.
#[derive(Clone, Copy)]
enum Answer {
    Same,
    Other,
}

/// A program that keeps every message it is stepped with, and answers an early press as told.
struct Till {
    answer: Answer,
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

    fn early(&self, press: &'static str) -> Option<&'static str> {
        match self.answer {
            Answer::Same => Some(press),
            Answer::Other => Some("not made"),
        }
    }
}

fn till(answer: Answer) -> Loop<Till, ()> {
    Loop::start(
        Till {
            answer,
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
fn an_early_press_the_program_takes_as_it_is_is_stepped() {
    let mut running = till(Answer::Same);

    running.early("add");

    assert_eq!(running.program().stepped, ["add"]);
}

#[test]
fn an_early_press_the_program_answers_with_another_message_steps_that_one() {
    let mut running = till(Answer::Other);

    running.early("add");

    assert_eq!(running.program().stepped, ["not made"]);
}
