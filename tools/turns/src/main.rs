//! A window that takes away what it drew before Windows has done drawing it: a page that is
//! replaced as its day is loaded, a view still seen to leave, a list that follows a feed. It turns
//! by itself so many times, and then says so.
//!
//! ```text
//! turns <what> <milliseconds between turns> <turns>
//! ```
//!
//! `what` is one of:
//!
//! - `pages`: sixty check boxes, their ticks still being drawn, all taken away for sixty others;
//! - `leaving`: the same, each seen to go over three seconds;
//! - `feed`: forty lines known by their numbers, of which each turn brings one, lets the oldest
//!   go and changes what every other says.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{
    Element as _, Motion, Passage, Track, View, checkbox, column, each, grid, row, spacer, text,
};
use pamba_windows::{Fault, Program, Window, app};

#[derive(Clone, Copy)]
enum What {
    Pages,
    Leaving,
    Feed,
}

struct Turns {
    what: What,
    turn: usize,
    most: usize,
}

#[derive(Clone)]
enum Message {
    Turn,
    Kept,
}

/// The next turn is waited for.
struct Wait;

impl Program for Turns {
    type Message = Message;
    type Effect = Wait;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Wait> {
        match message {
            Message::Turn => {
                self.turn += 1;
                if self.turn < self.most {
                    vec![Wait]
                } else {
                    Vec::new()
                }
            }
            Message::Kept => Vec::new(),
        }
    }
}

/// Sixty check boxes that are no other page's.
fn page(turn: usize, leaving: bool) -> View<Message> {
    let boxes = (0..60_usize).map(|at| -> View<Message> {
        let kept = checkbox(format!("Line {at} of page {turn}"), at % 2 == 0)
            .on_change(|_| Message::Kept)
            .key(turn * 60 + at);
        if leaving {
            let motion = Motion::travel(Duration::from_secs(3)).leave(Passage::Fade);
            kept.motion(motion).into()
        } else {
            kept.into()
        }
    });
    grid([Track::Fill(1.0); 4], each(boxes)).into()
}

/// The forty lines that stand after `turn` turns, the newest first.
fn feed(turn: usize) -> View<Message> {
    let lines = (turn..turn + 40).rev().map(|number| {
        row((
            checkbox(format!("Order {number}"), number % 2 == 0).on_change(|_| Message::Kept),
            spacer(),
            text(format!("{} s", turn + 40 - number)),
        ))
        .key(number)
    });
    column(each(lines)).into()
}

fn view(turns: &Turns) -> Window<Message> {
    let stands = match turns.what {
        What::Pages => page(turns.turn, false),
        What::Leaving => page(turns.turn, true),
        What::Feed => feed(turns.turn),
    };
    Window::new(
        "Turns",
        column((text(format!("Turned {} times", turns.turn)), stands))
            .spacing(8.0)
            .padding(16.0),
    )
    .size(1100.0, 800.0)
}

fn main() -> Result<(), Fault> {
    let mut given = std::env::args().skip(1);
    let what = match given.next().as_deref() {
        Some("leaving") => What::Leaving,
        Some("feed") => What::Feed,
        _ => What::Pages,
    };
    let mut number = |otherwise| {
        given
            .next()
            .and_then(|given| given.parse().ok())
            .unwrap_or(otherwise)
    };
    let every = Duration::from_millis(number(150));
    let most = usize::try_from(number(20)).unwrap_or(usize::MAX);
    app(
        Turns {
            what,
            turn: 0,
            most,
        },
        view,
    )
    .perform(move |Wait, messages| {
        messages.spawn(move || {
            std::thread::sleep(every);
            Message::Turn
        });
    })
    .begin_with(vec![Wait])
    .run()
}
