//! A window that takes away what it drew before Windows has done drawing it: a page that is
//! replaced as its day is loaded, a view still seen to leave, a list that follows a feed. It turns
//! by itself so many times, and then says so. Or she takes away a line of ten by its own press, and
//! the keyboard goes to the line that comes into its place.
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
//!   go and changes what every other says;
//! - `lines`: ten lines, each with a press that takes it away, which turn by nothing else.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{
    Element as _, Motion, Passage, Track, View, button, checkbox, column, each, grid, row, spacer,
    text,
};
use pamba_windows::{Fault, Program, Window, app};

#[derive(Clone, Copy)]
enum What {
    Pages,
    Leaving,
    Feed,
    Lines,
}

struct Turns {
    what: What,
    turn: usize,
    most: usize,
    /// The lines that stand, of `lines`.
    lines: Vec<usize>,
}

#[derive(Clone)]
enum Message {
    Turn,
    Kept,
    Taken(usize),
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
            Message::Taken(line) => {
                self.lines.retain(|stands| *stands != line);
                Vec::new()
            }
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

/// Each line that stands, with the press that takes it away. No line has an id.
fn lines(stand: &[usize]) -> View<Message> {
    let lines = stand.iter().map(|&line| {
        row((
            text(format!("Line {line}")),
            button("Take away")
                .on_press(Message::Taken(line))
                .name(format!("Take away line {line}")),
        ))
        .spacing(8.0)
        .key(line)
    });
    column((
        button("Close the bill").on_press(Message::Kept),
        each(lines),
    ))
    .into()
}

fn view(turns: &Turns) -> Window<Message> {
    let stands = match turns.what {
        What::Pages => page(turns.turn, false),
        What::Leaving => page(turns.turn, true),
        What::Feed => feed(turns.turn),
        What::Lines => lines(&turns.lines),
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
        Some("lines") => What::Lines,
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
            lines: (1..=10).collect(),
        },
        view,
    )
    .perform(move |Wait, messages| {
        messages.spawn(move || {
            std::thread::sleep(every);
            Message::Turn
        });
    })
    .begin_with(if matches!(what, What::Lines) {
        Vec::new()
    } else {
        vec![Wait]
    })
    .run()
}
