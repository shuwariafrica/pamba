//! A window that takes away what it drew before Windows has done drawing it: a page that is
//! replaced as its day is loaded, a view still seen to leave, a list that follows a feed. It turns
//! by itself so many times, and then says so. Or she takes away a line of ten by its own press, and
//! the keyboard goes to the line that comes into its place.
//!
//! ```text
//! turns <what> <milliseconds between turns> <turns> [milliseconds the program takes over each]
//! ```
//!
//! `what` is one of:
//!
//! - `pages`: sixty check boxes, their ticks still being drawn, all taken away for sixty others;
//! - `leaving`: the same, each seen to go over three seconds;
//! - `feed`: forty lines known by their numbers, of which each turn brings one, lets the oldest
//!   go and changes what every other says;
//! - `service`: a floor of twenty tables, a dozen tickets and what waits for her, as a restaurant's
//!   evening changes them: at each turn three tables say something else and one thing that waits
//!   is another, and at every other turn the oldest ticket is seen to go and a new one to come;
//! - `lines`: ten lines, each with a press that takes it away, which turn by nothing else.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{
    Element as _, Motion, Passage, Sign, Surface, ThemeColor, Track, View, badge, button, card,
    checkbox, column, each, grid, icon, plan, row, scroll, spacer, surface, text,
};
use pamba_windows::{Fault, Program, Window, app};

#[derive(Clone, Copy)]
enum What {
    Pages,
    Leaving,
    Feed,
    Service,
    Lines,
}

struct Turns {
    what: What,
    turn: usize,
    most: usize,
    /// How long the program holds the window's thread at each turn, as on a slow computer.
    slow: Duration,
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
                std::thread::sleep(self.slow);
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

/// What stands on a table, and since when, after `turn` turns: a few tables change at each.
fn table(at: usize, turn: usize) -> View<Message> {
    // One table in seven changes at each turn.
    let changed = turn.saturating_sub((at + turn) % 7);
    let (ground, says) = match (at + changed / 7) % 4 {
        0 => (ThemeColor::Card, "Free"),
        1 => (ThemeColor::NeutralGround, "Seated"),
        2 => (ThemeColor::CautionGround, "Waits for food"),
        _ => (ThemeColor::SuccessGround, "Wants to pay"),
    };
    let stands = column((
        text(format!("Table {}", at + 1)).strong(),
        text(says).caption(),
        text(format!("since turn {changed}")).caption().secondary(),
    ));
    let across = u32::try_from(at % 5).map_or(0.0, f64::from);
    let down = u32::try_from(at / 5).map_or(0.0, f64::from);
    button(surface(Surface::CARD.ground(ground), stands))
        .bare()
        .on_press(Message::Kept)
        .frame(across, down, 0.9, 0.9)
        .key(at)
        .into()
}

/// A ticket at the pass: its table, what is wanted, and a press for each dish that is up.
fn ticket(number: usize) -> View<Message> {
    let dishes = (0..=number % 3).map(|dish| {
        let different = (number + dish).is_multiple_of(4).then(|| {
            row((
                icon(Sign::WARNING).name("Different"),
                text("No chilli").strong(),
            ))
        });
        button(column((
            text(format!("Dish {dish} of {number}")),
            different,
        )))
        .on_press(Message::Kept)
        .key(dish)
    });
    card(column((
        text(format!("Ticket {number}")).strong(),
        each(dishes),
    )))
    .motion(
        Motion::travel(Duration::from_millis(250))
            .enter(Passage::Fade)
            .leave(Passage::Fade),
    )
    .key(number)
    .into()
}

/// A restaurant's evening after `turn` turns.
fn service(turn: usize) -> View<Message> {
    let floor = plan(each((0..20).map(|at| table(at, turn))))
        .scale(130.0, 90.0)
        .name("The floor")
        .width(660.0)
        .height(370.0);
    let first = turn / 2;
    let tickets = row(each((first..first + 12).map(ticket)))
        .wrap()
        .spacing(8.0);
    let waits = (0..6).map(|at| {
        let what = if turn % 6 == at {
            turn
        } else {
            turn - (turn + 6 - at) % 6 % (turn + 1)
        };
        row((
            badge(u32::try_from(at + 1).unwrap_or(0)),
            text(format!("Something from turn {what}")),
            button("See to it").on_press(Message::Kept),
        ))
        .spacing(8.0)
        .key(at)
    });
    row((
        column((floor, column(each(waits)).spacing(4.0))).spacing(8.0),
        scroll(tickets).grow(1.0),
    ))
    .spacing(12.0)
    .into()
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
        What::Service => service(turns.turn),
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
        Some("service") => What::Service,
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
    let slow = Duration::from_millis(number(0));
    app(
        Turns {
            what,
            turn: 0,
            most,
            slow,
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
