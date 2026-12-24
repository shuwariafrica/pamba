//! What a drawing costs and what a window holds after many: a window that changes by itself a
//! number of times and then ends, writing a line for every drawing to a file.
//!
//! ```text
//! measure <what> <turns> <milliseconds between turns> <file> [square]
//! ```
//!
//! `what` is one of:
//!
//! - `pages`: two pages of a hundred views each, of every kind, shown in turn, the second written
//!   over the first where their kinds are the same;
//! - `swap`: the same two pages, each made anew and the other taken away at every turn;
//! - `one`: three hundred buttons of two lines each, of which one changes at each turn;
//! - `all`: the same, of which every one changes;
//! - `plan`: a plan of a hundred lanes and twelve hundred bars, of which one moves;
//! - `texts`, `plain`, `bare`, `cards`: three hundred of one kind standing still, for what each
//!   kind holds: words alone, a button of words, a bare button of words, a card of words;
//! - `flat`, `round`, `edged`: the same of a surface with a ground alone, with round corners,
//!   and with an edge, to tell which part of a card is the heavy one;
//! - `lifted`, `lamps`: the same of a surface that stands above its page, and of one with a
//!   lamp beneath it;
//! - `checks`, `fields`, `pickers`: the same of a check box, a field and a picker;
//! - `calls`: forty tickets, of which one more begins to call at each turn and one that called
//!   goes back: it rises, its shadow deepens and its lamp comes up;
//! - `rise`: the same forty, all of which rise and go back together.
//!
//! Each line of the file is one drawing: how long the program's own drawing took, the making of
//! what is compared, the comparing and the writing to Windows, in microseconds; how many
//! changes were written; how many times memory was asked for since the drawing before, and how
//! many bytes; and how many bytes the program then held. The last lines say the same over all
//! the drawings: the middle one and the slowest but one in twenty of each.
//!
//! What Windows itself holds for the window is not in these: read the process from outside,
//! as Task Manager does, at the start and at the end.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use pamba_windows::view::{
    Date, Element as _, Motion, Path, Severity, Sign, Surface, ThemeColor, Track, Transform, View,
    badge, button, card, checkbox, choice, column, date_field, divider, each, expander, grid, icon,
    link, notice, number_field, picker, plan, progress, row, shape, slider, spacer, surface,
    switch, tabs, text, text_field, toggle_button,
};
use pamba_windows::{
    App, Cost, Fault, Performer, Program, Request, Running, Sender, Window, app, quit,
};

/// Counts every asking for memory and what is held.
struct Counted;

static ASKED: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is handed to the system's allocator unchanged; the counts beside it are
// atomic and touch no memory of the allocation's.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        HELD.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller's own layout, as `GlobalAlloc` asks.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the block and the layout it was given with, as `GlobalAlloc` asks.
        unsafe { System.dealloc(block, layout) }
    }
}

#[global_allocator]
static MEMORY: Counted = Counted;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Pages,
    Swap,
    One,
    All,
    Plan,
    /// Three hundred of one kind, standing still.
    Still(Kind),
    /// Forty tickets, one of which calls.
    Calls,
    /// Forty tickets, all of which rise together.
    Rise,
}

/// A kind of view whose standing cost is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Texts,
    Plain,
    Bare,
    Cards,
    Flat,
    Round,
    Edged,
    Lifted,
    Lamps,
    Checks,
    Fields,
    Pickers,
}

struct Measured {
    what: What,
    turn: usize,
    turns: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Turn,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
enum Watch {
    Clock,
}

impl Program for Measured {
    type Message = Message;
    type Effect = Request;
    type Subscription = Watch;

    fn update(&mut self, message: Message) -> Vec<Request> {
        if message == Message::Turn {
            self.turn += 1;
            if self.turn > self.turns {
                return vec![quit()];
            }
        }
        Vec::new()
    }

    fn subscriptions(&self) -> Vec<Watch> {
        vec![Watch::Clock]
    }
}

/// A page of about a hundred views of every kind. `other` is the second of the two.
fn page(other: bool) -> View<Message> {
    let word = if other { "Stock" } else { "People" };
    let fields = (0..6_u32).map(|at| {
        row((
            text_field(format!("{word} {at}"))
                .label(format!("Name {at}"))
                .on_change(|_| Message::Nothing)
                .grow(1.0),
            number_field(Some(f64::from(at)))
                .label(format!("Count {at}"))
                .on_change(|_| Message::Nothing)
                .width(140.0),
            checkbox(format!("Kept {at}"), at % 2 == 0).on_change(|_| Message::Nothing),
        ))
        .key(at)
    });
    let cards = (0..6).map(|at| {
        card(column((
            row((
                icon(Sign::PERSON),
                text(format!("{word} {at}")).strong(),
                badge(at),
            )),
            text("Two lines of words under a name, as a card most often holds").secondary(),
            row((
                button("Open").on_press(Message::Nothing),
                button("More").subtle().on_press(Message::Nothing),
                link("Why").on_press(Message::Nothing),
            )),
        )))
        .key(at)
    });
    column((
        text(word).style(pamba_windows::view::TextStyle::Title),
        notice(
            Severity::Info,
            word,
            "A notice that says something of this page",
        ),
        tabs(
            [(0, "One"), (1, "Two"), (2, "Three")],
            Some(&usize::from(other)),
        )
        .on_choose(|_: usize| Message::Nothing)
        .name("Parts"),
        each(fields),
        row((
            switch("On", other).on_change(|_| Message::Nothing),
            toggle_button("Held", !other).on_change(|_| Message::Nothing),
            slider(if other { 30.0 } else { 70.0 }, 0.0..=100.0)
                .label("How much")
                .on_change(|_| Message::Nothing)
                .width(160.0),
            picker([(0, "Small"), (1, "Middling"), (2, "Large")], Some(&1))
                .label("Size")
                .on_choose(|_: i32| Message::Nothing),
            date_field(Date::new(2026, 12, if other { 24 } else { 25 }))
                .label("Day")
                .on_change(|_| Message::Nothing),
        ))
        .wrap(),
        choice([(0, "Cash"), (1, "Card"), (2, "Mobile")], Some(&0))
            .label("Paid by")
            .on_choose(|_: i32| Message::Nothing),
        progress(Some(if other { 0.3 } else { 0.8 })).name("Done"),
        divider(),
        grid(
            [Track::Fill(1.0), Track::Fill(1.0), Track::Fill(1.0)],
            each(cards),
        ),
        expander("More", text("What stands under it"), false).on_toggle(|_| Message::Nothing),
        row((
            shape(Path::circle(12.0, 12.0, 10.0))
                .fill(ThemeColor::Accent)
                .name("A mark"),
            spacer(),
            text(if other {
                "The second page"
            } else {
                "The first page"
            })
            .caption(),
        )),
    ))
    .spacing(8.0)
    .padding(16.0)
    .into()
}

/// Three hundred buttons of two lines each. `turn` changes the words of one, or of all.
fn buttons(turn: usize, all: bool) -> View<Message> {
    let cells = (0..300_usize).map(|at| {
        let changed = all || at == turn % 300;
        button(column((
            text(format!("Thing {at}")).strong(),
            text(if changed {
                format!("turn {turn}")
            } else {
                "as it was".to_owned()
            })
            .caption(),
        )))
        .on_press(Message::Nothing)
        .key(at)
    });
    grid(std::iter::repeat_n(Track::Fill(1.0), 15), each(cells))
        .spacing(4.0, 4.0)
        .padding(8.0)
        .into()
}

/// Three hundred of one kind, the same at every turn.
fn still(kind: Kind) -> View<Message> {
    let cells = (0..300_usize).map(|at| -> View<Message> {
        let words = format!("Thing {at}");
        match kind {
            Kind::Texts => text(words).into(),
            Kind::Plain => button(words).on_press(Message::Nothing).into(),
            Kind::Bare => button(words).bare().on_press(Message::Nothing).into(),
            Kind::Cards => card(text(words)).into(),
            Kind::Checks => checkbox(words, at % 2 == 0)
                .on_change(|_| Message::Nothing)
                .into(),
            Kind::Fields => text_field(&words)
                .name(&words)
                .on_change(|_| Message::Nothing)
                .into(),
            Kind::Pickers => picker([(0, "One"), (1, "Two")], Some(&0))
                .name(words)
                .on_choose(|_: i32| Message::Nothing)
                .into(),
            Kind::Flat => surface(Surface::new().ground(ThemeColor::Card), text(words)).into(),
            Kind::Lifted => surface(
                Surface::new().ground(ThemeColor::Card).depth(8.0),
                text(words),
            )
            .into(),
            Kind::Lamps => surface(
                Surface::new()
                    .ground(ThemeColor::Card)
                    .depth(8.0)
                    .lamp(ThemeColor::Caution, 16.0),
                text(words),
            )
            .into(),
            Kind::Round => surface(
                Surface::new().ground(ThemeColor::Card).corners(8.0),
                text(words),
            )
            .into(),
            Kind::Edged => surface(
                Surface::new()
                    .ground(ThemeColor::Card)
                    .edge(ThemeColor::CardEdge, 1.0),
                text(words),
            )
            .into(),
        }
    });
    grid(std::iter::repeat_n(Track::Fill(1.0), 15), each(cells))
        .spacing(4.0, 4.0)
        .padding(8.0)
        .into()
}

/// Forty tickets as a kitchen has them, of which those `calls` names stand forward.
fn tickets(turn: usize, called: impl Fn(usize) -> bool) -> View<Message> {
    const REST: Surface = Surface::CARD.corners(4.0).depth(2.0);
    const CALLS: Surface = Surface::CARD
        .corners(4.0)
        .depth(14.0)
        .lamp(ThemeColor::Caution, 16.0);
    let drawn = (0..40_usize).map(|at| {
        let calls = called(at);
        surface(
            if calls { CALLS } else { REST },
            column((
                text(format!("Table {at}")).strong(),
                text("2 ribeye, 1 chips").caption(),
                text(if calls {
                    format!("sent back at {turn}")
                } else {
                    "grilling".to_owned()
                })
                .caption(),
            )),
        )
        .transform(Transform::new().shift(0.0, if calls { -4.0 } else { 0.0 }))
        .motion(Motion::travel(Duration::from_millis(240)))
        .key(at)
    });
    grid(std::iter::repeat_n(Track::Fill(1.0), 8), each(drawn))
        .spacing(16.0, 16.0)
        .padding(24.0)
        .into()
}

/// A hundred lanes and twelve hundred bars, of which the one `turn` names moves a day.
fn bars(turn: usize) -> View<Message> {
    let lanes = (0..100_u32).map(|lane| {
        text(format!("Place {lane}"))
            .caption()
            .frame(0.0, f64::from(lane), 80.0, 1.0)
            .pinned_across()
            .key(u64::from(lane) + 10_000)
    });
    let stays = (0..1200_usize).map(|at| {
        let (lane, slot) = (at % 100, at / 100);
        let moved = if at == turn % 1200 { 1.0 } else { 0.0 };
        #[allow(
            clippy::cast_precision_loss,
            reason = "places among a hundred lanes and twelve slots"
        )]
        let (across, down) = (slot as f64 * 5.0 + moved, lane as f64);
        button(text(format!("Stay {at}")).caption().one_line())
            .on_press(Message::Nothing)
            .frame(across, down, 4.0, 1.0)
            .key(at)
    });
    plan((each(stays), each(lanes)))
        .scale(24.0, 28.0)
        .name("Stays")
        .into()
}

fn view(measured: &Measured) -> Window<Message> {
    let content = match measured.what {
        What::Pages => page(measured.turn % 2 == 1),
        // A key that changes has the whole page taken away and the other made.
        What::Swap => column(page(measured.turn % 2 == 1).key(measured.turn % 2)).into(),
        What::One => buttons(measured.turn, false),
        What::All => buttons(measured.turn, true),
        What::Plan => bars(measured.turn),
        What::Still(kind) => still(kind),
        What::Calls => tickets(measured.turn, |at| at == measured.turn % 40),
        What::Rise => tickets(measured.turn, |_| measured.turn % 2 == 1),
    };
    Window::new(format!("Measure, turn {}", measured.turn), content).size(1280.0, 860.0)
}

/// Sends a turn every so often, for as long as the program attends to its clock.
struct Clock {
    every: Duration,
}

impl Performer<Measured> for Clock {
    fn perform(&mut self, effect: Request, _messages: &Sender<Message>) {
        effect.perform();
    }

    fn subscribe(&mut self, _watch: &Watch, messages: Sender<Message>) -> Running {
        let every = self.every;
        std::thread::spawn(move || {
            // The window is given time to stand before its first turn.
            std::thread::sleep(Duration::from_secs(2));
            while messages.send(Message::Turn).is_ok() {
                std::thread::sleep(every);
            }
        });
        Running::new(|| {})
    }
}

/// One drawing, as it is written.
#[derive(Clone, Copy)]
struct Line {
    cost: Cost,
    asked: usize,
    bytes: usize,
    held: usize,
}

/// The middle of `figures` and the one that nineteen in twenty are no greater than.
fn middle_and_most(mut figures: Vec<u128>) -> (u128, u128) {
    figures.sort_unstable();
    let at = |share: usize| {
        figures
            .get((figures.len() * share / 100).min(figures.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0)
    };
    (at(50), at(95))
}

/// One figure of a drawing.
type Part = fn(&Line) -> u128;

/// Every drawing a line, then the same over all of them.
fn written(lines: &[Line]) -> String {
    let mut out = String::from(
        "view_us lowering_us comparing_us writing_us whole_us changes asked bytes held plans_us\n",
    );
    for line in lines {
        let cost = line.cost;
        let _ = writeln!(
            out,
            "{} {} {} {} {} {} {} {} {} {}",
            cost.view.as_micros(),
            cost.lowering.as_micros(),
            cost.comparing.as_micros(),
            cost.writing.as_micros(),
            cost.whole().as_micros(),
            cost.changes,
            line.asked,
            line.bytes,
            line.held,
            cost.plans.as_micros(),
        );
    }
    // The first drawings make the window: what is said of a turn begins after them.
    let turns = lines.get(3..).unwrap_or(lines);
    let of = |part: Part| middle_and_most(turns.iter().map(part).collect());
    let parts: [(&str, Part); 8] = [
        ("view_us", |line| line.cost.view.as_micros()),
        ("lowering_us", |line| line.cost.lowering.as_micros()),
        ("comparing_us", |line| line.cost.comparing.as_micros()),
        ("writing_us", |line| line.cost.writing.as_micros()),
        ("whole_us", |line| line.cost.whole().as_micros()),
        ("changes", |line| line.cost.changes as u128),
        ("asked", |line| line.asked as u128),
        ("bytes", |line| line.bytes as u128),
    ];
    let _ = writeln!(out, "# over {} drawings after the first three", turns.len());
    for (name, part) in parts {
        let (middle, most) = of(part);
        let _ = writeln!(
            out,
            "# {name}: middle {middle}, nineteen in twenty within {most}"
        );
    }
    let held = |at: usize| turns.get(at).map_or(0, |line| line.held);
    let _ = writeln!(
        out,
        "# held: {} after the first tenth, {} at the middle, {} at the end",
        held(turns.len() / 10),
        held(turns.len() / 2),
        held(turns.len().saturating_sub(1)),
    );
    out
}

fn measured(what: What, turns: usize, every: Duration, file: String) -> App<Measured, Clock> {
    let lines: Rc<RefCell<Vec<Line>>> = Rc::new(RefCell::new(Vec::with_capacity(turns + 16)));
    let before = Rc::new(RefCell::new((0_usize, 0_usize)));
    app(
        Measured {
            what,
            turn: 0,
            turns,
        },
        view,
    )
    .performer(Clock { every })
    .cost(move |cost| {
        let (asked, bytes) = (ASKED.load(Ordering::Relaxed), BYTES.load(Ordering::Relaxed));
        let (asked_before, bytes_before) = before.replace((asked, bytes));
        let mut lines = lines.borrow_mut();
        lines.push(Line {
            cost: *cost,
            asked: asked - asked_before,
            bytes: bytes - bytes_before,
            held: HELD.load(Ordering::Relaxed),
        });
        // Written as it goes, a line in twenty and the last, so that a run that is ended
        // from outside still leaves its figures.
        if lines.len().is_multiple_of(20) || lines.len() > turns {
            let _ = std::fs::write(&file, written(&lines));
        }
    })
}

fn main() -> Result<(), Fault> {
    let mut given = std::env::args().skip(1);
    let what = match given.next().as_deref() {
        Some("swap") => What::Swap,
        Some("one") => What::One,
        Some("all") => What::All,
        Some("plan") => What::Plan,
        Some("texts") => What::Still(Kind::Texts),
        Some("plain") => What::Still(Kind::Plain),
        Some("bare") => What::Still(Kind::Bare),
        Some("cards") => What::Still(Kind::Cards),
        Some("flat") => What::Still(Kind::Flat),
        Some("round") => What::Still(Kind::Round),
        Some("edged") => What::Still(Kind::Edged),
        Some("lifted") => What::Still(Kind::Lifted),
        Some("lamps") => What::Still(Kind::Lamps),
        Some("calls") => What::Calls,
        Some("rise") => What::Rise,
        Some("checks") => What::Still(Kind::Checks),
        Some("fields") => What::Still(Kind::Fields),
        Some("pickers") => What::Still(Kind::Pickers),
        _ => What::Pages,
    };
    let turns = given
        .next()
        .and_then(|turns| turns.parse().ok())
        .unwrap_or(100);
    let every = given
        .next()
        .and_then(|every| every.parse().ok())
        .map_or(Duration::from_millis(300), Duration::from_millis);
    let file = given.next().unwrap_or_else(|| "measure.txt".to_owned());
    // A fifth word, `square`, has every corner drawn square.
    let square = given.next().as_deref() == Some("square");
    measured(what, turns, every, file)
        .square_corners(square)
        .run()
}

#[cfg(test)]
mod tests {
    use super::{What, measured};

    /// What the program's own drawing asks of memory, which any system can count: printed for
    /// whoever runs the cases with `--nocapture`.
    #[test]
    fn the_programs_own_drawing_is_counted() {
        use std::sync::atomic::Ordering;
        for what in [What::Pages, What::All, What::Plan] {
            let state = super::Measured {
                what,
                turn: 1,
                turns: 3,
            };
            let (asked, bytes) = (
                super::ASKED.load(Ordering::Relaxed),
                super::BYTES.load(Ordering::Relaxed),
            );
            let drawn = super::view(&state);
            let (asked, bytes) = (
                super::ASKED.load(Ordering::Relaxed) - asked,
                super::BYTES.load(Ordering::Relaxed) - bytes,
            );
            drop(drawn);
            println!("{what:?}: the drawing asked {asked} times for {bytes} bytes");
        }
    }

    /// Each thing measured draws with nothing a person could not use, so that what is
    /// measured is a window as one would be written.
    #[test]
    fn each_thing_measured_is_a_window_a_person_could_use() {
        for what in [
            What::Pages,
            What::Swap,
            What::One,
            What::All,
            What::Plan,
            What::Calls,
            What::Rise,
        ] {
            let window = measured(what, 3, std::time::Duration::ZERO, String::new()).test();
            assert_eq!(window.problems(), [], "{what:?}");
        }
    }
}
