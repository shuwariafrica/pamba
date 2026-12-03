use std::num::NonZeroUsize;

use pamba::{Loop, Manual, Never, Performer, Pressed, Program, Running, Sender};

use crate::probe::{Message, Probe, World};

/// What a till's `again` answers for each press.
#[derive(Clone, Copy)]
enum Answer {
    Same,
    Other,
}

/// A program whose press asks for a payment to be journalled, answered once the journal has
/// written it, and that keeps every message it is stepped with.
struct Till {
    answer: Answer,
    paying: bool,
    stepped: Vec<&'static str>,
}

#[derive(Debug, PartialEq)]
enum Effect {
    Journal,
}

impl Program for Till {
    type Message = &'static str;
    type Effect = Effect;
    type Subscription = Never;
    type Moment = ();

    fn update(&mut self, message: &'static str, _now: &()) -> Vec<Effect> {
        self.stepped.push(message);
        match message {
            "pay" => {
                self.paying = true;
                vec![Effect::Journal]
            }
            "paid" => {
                self.paying = false;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

impl Pressed for Till {
    type Place = Never;

    fn answered(&self) -> bool {
        !self.paying
    }

    fn again(&self, press: &'static str) -> Option<&'static str> {
        match self.answer {
            Answer::Same => Some(press),
            Answer::Other => Some("not changed"),
        }
    }
}

/// A journal that writes each payment and answers through the mailbox, as work on another
/// thread does: the answer is stepped at the loop's next turn.
struct Journal;

impl Performer<Till> for Journal {
    fn moment(&mut self) {}

    fn perform(&mut self, effect: Effect, messages: &Sender<&'static str>) {
        match effect {
            Effect::Journal => messages.send("paid").unwrap(),
        }
    }

    fn subscribe(&mut self, subscription: &Never, _messages: Sender<&'static str>) -> Running {
        match *subscription {}
    }
}

fn till(answer: Answer) -> Loop<Till, Journal> {
    Loop::start(
        Till {
            answer,
            paying: false,
            stepped: Vec::new(),
        },
        Vec::new(),
        Journal,
        Manual::new(),
    )
}

const TURN: NonZeroUsize = match NonZeroUsize::new(8) {
    Some(turn) => turn,
    None => unreachable!(),
};

#[test]
fn a_press_made_again_steps_nothing_where_the_program_says_nothing_of_it() {
    let (world, _seen) = World::new();
    let mut probe = Loop::start(Probe::default(), Vec::new(), world, Manual::new());

    probe.again(Message::Note("again"));

    assert_eq!(probe.program().told, Vec::<(&str, u32)>::new());
}

#[test]
fn a_press_made_again_the_program_takes_as_it_is_is_stepped() {
    let mut running = till(Answer::Same);

    running.again("pay");

    assert_eq!(running.program().stepped, ["pay"]);
}

#[test]
fn a_press_made_again_the_program_answers_with_another_message_steps_that_one_and_not_the_press() {
    let mut running = till(Answer::Other);

    running.again("pay");

    assert_eq!(running.program().stepped, ["not changed"]);
}

#[test]
fn a_programs_answer_is_read_from_its_state_after_each_step() {
    let mut running = till(Answer::Same);
    assert!(running.program().answered());

    running.step("pay");
    assert!(!running.program().answered());

    let turn = running.turn(TURN);
    assert!(running.program().answered());
    assert_eq!(turn.stepped, 1);
    assert_eq!(running.program().stepped, ["pay", "paid"]);
}
