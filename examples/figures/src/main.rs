//! A board of two hundred live figures: every cold store of a business, each with what it
//! reads now, the course it has taken, and where it stands in the band it should keep. Twenty
//! of them change each second, and each figure runs to its new reading and its bar travels
//! there with nothing said of how. One of them is wrong: it has left its band, and it alone
//! stands forward over a light with an edge, says by how much in words, and is counted at the
//! board's head, so that it is found before a figure is read and is also said to whoever hears
//! the window.
//!
//! The readings come by themselves here, ten times a second, two at a time. Started with
//! `still`, none comes.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{
    Align, Element as _, Fit, Path, Sign, Surface, TextStyle, ThemeColor, Track, View, column,
    each, figure, grid, icon, level, row, scroll, shape, spacer, surface, text,
};
use pamba_windows::{App, Fault, Performer, Program, Sender, Window, app};

/// How many stores the board holds.
const STORES: usize = 200;
/// How many readings a store keeps of its course.
const COURSE: u32 = 24;
/// How far a store may stand from what it should read, in degrees.
const BAND: f64 = 2.0;
/// How long the board waits for the next readings.
const EVERY: Duration = Duration::from_millis(100);

#[derive(Clone, Debug)]
struct Store {
    name: String,
    /// What it should read, in degrees.
    should: f64,
    /// What it read, the newest last.
    course: Vec<f64>,
}

impl Store {
    fn reads(&self) -> f64 {
        self.course.last().copied().unwrap_or(self.should)
    }

    /// How far it stands outside its band, where it does.
    fn wrong(&self) -> Option<f64> {
        let off = self.reads() - self.should;
        (off.abs() > BAND).then_some(off)
    }
}

struct Board {
    stores: Vec<Store>,
    /// What the readings are drawn from.
    chance: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// Readings have come: each a store by its place on the board and what it reads now.
    Read(Vec<(usize, f64)>),
    /// The next readings are due.
    Due,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Effect {
    /// The next readings come after a while.
    Wait,
}

impl Board {
    fn draw(&mut self) -> u32 {
        self.chance = self.chance.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.chance >> 16) % 1000
    }

    /// Two stores' next readings: each a little from its last and drawn back to what it
    /// should read, but for the one that has broken down, which only warms.
    fn readings(&mut self) -> Vec<(usize, f64)> {
        (0..2)
            .filter_map(|_| {
                // The broken one is read a little more often than its turn, as a store that
                // somebody watches is.
                let at = if self.draw().is_multiple_of(25) {
                    BROKEN
                } else {
                    self.draw() as usize % self.stores.len()
                };
                let step = f64::from(self.draw()) / 1000.0 - 0.5;
                let store = self.stores.get(at)?;
                let reads = if at == BROKEN {
                    store.reads() + 0.35
                } else {
                    let back = (store.should - store.reads()) * 0.2;
                    store.reads() + back + step * 0.8
                };
                Some((at, (reads * 10.0).round() / 10.0))
            })
            .collect()
    }
}

/// The store that has broken down.
const BROKEN: usize = 137;

impl Program for Board {
    type Message = Message;
    type Effect = Effect;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Read(readings) => {
                for (at, reads) in readings {
                    if let Some(store) = self.stores.get_mut(at) {
                        store.course.push(reads);
                        if store.course.len() > COURSE as usize {
                            store.course.remove(0);
                        }
                    }
                }
                Vec::new()
            }
            Message::Due => {
                let readings = self.readings();
                let mut asked = self.update(Message::Read(readings));
                asked.push(Effect::Wait);
                asked
            }
        }
    }
}

const TILE: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(2.0)
    .padding_xy(8.0, 6.0);
/// What is wrong stands forward, over a light, with an edge that says so under any theme.
const WRONG: Surface = TILE
    .edge(ThemeColor::Critical, 2.0)
    .depth(16.0)
    .lamp(ThemeColor::Critical, 14.0);

/// The course a store has taken, as a line across its tile: the band it should keep is the
/// height of the drawing, so a line that leaves it is seen to leave.
fn course(store: &Store) -> View<Message> {
    let reach = 2.0 * BAND;
    let points = (0_u32..).zip(&store.course).map(|(at, reads)| {
        let off = (reads - store.should).clamp(-reach, reach);
        (f64::from(at), reach - off)
    });
    shape(
        Path::lines(points).and(
            Path::new()
                .move_to(0.0, 0.0)
                .move_to(f64::from(COURSE - 1), 2.0 * reach),
        ),
    )
    .stroke(
        if store.wrong().is_some() {
            ThemeColor::Critical
        } else {
            ThemeColor::Neutral
        },
        1.5,
    )
    .fit(Fit::Stretched)
    .height(18.0)
    .into()
}

fn tile(at: usize, store: &Store) -> View<Message> {
    let wrong = store.wrong();
    // Where it stands in twice its band: the middle is what it should read.
    let stands = ((store.reads() - store.should) / (4.0 * BAND) + 0.5).clamp(0.0, 1.0);
    let said = match wrong {
        Some(off) if off > 0.0 => format!(", {off:.1} degrees too warm"),
        Some(off) => format!(", {:.1} degrees too cold", -off),
        None => String::new(),
    };
    surface(
        if wrong.is_some() { WRONG } else { TILE },
        column((
            row((
                text(&store.name).caption().secondary().one_line(),
                spacer(),
                wrong.map(|_| icon(Sign::WARNING).size(12.0).paint(ThemeColor::Critical)),
            )),
            figure(store.reads(), |reads| format!("{reads:.1}\u{b0}"))
                .style(TextStyle::Large)
                .strong()
                .one_line(),
            course(store),
            level(stands)
                .mark(0.5)
                .thick(3.0)
                .paint(if wrong.is_some() {
                    ThemeColor::Critical
                } else {
                    ThemeColor::Accent
                })
                .name(format!(
                    "{} against {:.0} degrees{said}",
                    store.name, store.should
                )),
            // Said in words as well: what stands forward is also read.
            wrong.map(|off| {
                text(if off > 0.0 {
                    format!("{off:.1}\u{b0} too warm")
                } else {
                    format!("{:.1}\u{b0} too cold", -off)
                })
                .caption()
                .strong()
                .paint(ThemeColor::Critical)
            }),
        ))
        .spacing(3.0),
    )
    .key(at)
    .into()
}

fn view(board: &Board) -> Window<Message> {
    let wrong: Vec<&Store> = board
        .stores
        .iter()
        .filter(|store| store.wrong().is_some())
        .collect();
    Window::new(
        "Cold stores",
        column((
            row((
                text("Cold stores").style(TextStyle::Subtitle),
                text(format!("{} stores", board.stores.len())).secondary(),
                match wrong.as_slice() {
                    [] => text("All within their bands").secondary(),
                    [one] => text(format!("{} is out of its band", one.name))
                        .strong()
                        .paint(ThemeColor::Critical),
                    many => text(format!("{} are out of their bands", many.len()))
                        .strong()
                        .paint(ThemeColor::Critical),
                },
            ))
            .spacing(12.0)
            .align(Align::Center)
            .padding((20.0, 0.0)),
            scroll(
                grid(
                    [Track::Fill(1.0); 20],
                    each(
                        board
                            .stores
                            .iter()
                            .enumerate()
                            .map(|(at, store)| tile(at, store)),
                    ),
                )
                .spacing(6.0, 6.0)
                .padding((20.0, 8.0, 20.0, 20.0)),
            )
            .grow(1.0),
        ))
        .spacing(8.0)
        .padding((0.0, 14.0, 0.0, 0.0)),
    )
    .size(1700.0, 980.0)
}

/// The board as it begins: two hundred stores, freezers and fridges, each reading what it
/// should.
fn stores() -> Board {
    let stores = (0..STORES)
        .map(|at| {
            let freezer = at % 3 != 0;
            let should = if freezer { -18.0 } else { 4.0 };
            Store {
                name: format!("{} {:03}", if freezer { "FRZ" } else { "FRG" }, at + 1),
                should,
                course: vec![should; COURSE as usize],
            }
        })
        .collect();
    Board { stores, chance: 11 }
}

fn perform(effect: Effect, messages: &Sender<Message>) {
    match effect {
        Effect::Wait => messages.spawn(|| {
            std::thread::sleep(EVERY);
            Message::Due
        }),
    }
}

/// The program as it is run and as it is tested.
fn board() -> App<Board, impl Performer<Board>> {
    app(stores(), view).perform(perform)
}

fn main() -> Result<(), Fault> {
    let goes_on = std::env::args().nth(1).as_deref() != Some("still");
    board()
        .begin_with(if goes_on {
            vec![Effect::Wait]
        } else {
            Vec::new()
        })
        .run()
}

#[cfg(test)]
mod tests {
    use super::{BROKEN, Effect, Message, board, stores};
    use pamba_windows::Program as _;
    use pamba_windows::test::Missed;

    #[test]
    fn a_store_that_leaves_its_band_is_said_at_the_head_and_on_its_tile() -> Result<(), Missed> {
        let mut board = board().test();
        assert!(board.says("All within their bands"));
        board.tell(Message::Read(vec![(BROKEN, -15.4), (3, 4.6)]))?;
        assert!(board.says("FRZ 138 is out of its band"));
        assert!(board.says("2.6\u{b0} too warm"));
        // Whoever hears the window is told the same of the bar that shows it.
        let said = board.stands();
        assert!(
            said.contains("FRZ 138 against -18 degrees, 2.6 degrees too warm"),
            "{said}"
        );
        // Back in its band, nothing stands forward.
        board.tell(Message::Read(vec![(BROKEN, -17.5)]))?;
        assert!(board.says("All within their bands") && !board.says("too warm"));
        assert_eq!(board.problems(), []);
        Ok(())
    }

    #[test]
    fn the_readings_come_two_at_a_time_and_only_the_broken_store_leaves_its_band() {
        let mut board = stores();
        for _ in 0..3000 {
            assert_eq!(board.update(Message::Due), [Effect::Wait]);
        }
        let wrong: Vec<usize> = board
            .stores
            .iter()
            .enumerate()
            .filter(|(_, store)| store.wrong().is_some())
            .map(|(at, _)| at)
            .collect();
        assert_eq!(wrong, [BROKEN]);
    }
}
