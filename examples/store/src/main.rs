//! A store of two hundred bays, as the place it is. A man at a counter knows where a thing
//! stands and not what its bay is called: he types what he is after and the store turns to it,
//! lit; he draws near, turns it with a finger, and presses the bay itself to see what is on each
//! of its shelves. What stands on a shelf is as long as the shelf is full, so a store that runs
//! low is seen to run low before a figure is read.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Align, Angle, Camera, Color, Element as _, Group, Paint, Surface, TextStyle, ThemeColor, View,
    block, button, column, cone, each, group, layers, level, row, scene, spacer, surface, text,
    text_field,
};
use pamba_windows::{Fault, Program, Window, run};

/// How many pairs of racks stand back to back, how many bays long each rack is, and how many
/// shelves a bay has.
const PAIRS: usize = 5;
const LONG: usize = 20;
const SHELVES: usize = 4;

/// A bay's room, in metres: how deep, how high and how wide along its rack.
const DEEP: f64 = 0.6;
const HIGH: f64 = 2.2;
const WIDE: f64 = 1.0;

struct Shelf {
    holds: &'static str,
    /// How many it holds when it is full, and how many it holds now.
    room: u32,
    has: u32,
}

impl Shelf {
    fn full(&self) -> f64 {
        f64::from(self.has) / f64::from(self.room.max(1))
    }
}

struct Bay {
    /// What it is called on its post: the aisle's letter and its number along it.
    code: String,
    /// Where its middle stands on the floor: to the right, and towards the door.
    at: (f64, f64),
    /// Which way its open side looks: towards the right, or away from it.
    faces_right: bool,
    shelves: Vec<Shelf>,
}

struct Store {
    bays: Vec<Bay>,
    find: String,
    open: Option<usize>,
    camera: Camera,
    /// What a number that seems to be chance is made from next.
    chance: u64,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Find(String),
    Open(usize),
    Close,
    /// An hour's trade goes out of the store.
    Trade,
    Turned(Camera),
    Whole,
}

/// The first sight: the whole store from its door's corner.
const WHOLE: Camera = Camera::FIRST
    .tilted(Angle::degrees(38.0))
    .turned(Angle::degrees(32.0));

impl Store {
    fn new() -> Self {
        const GOODS: [&str; 12] = [
            "Sugar",
            "Rice",
            "Maize flour",
            "Tea",
            "Salt",
            "Cooking oil",
            "Soap",
            "Beans",
            "Milk",
            "Matches",
            "Wheat flour",
            "Candles",
        ];
        let mut bays = Vec::new();
        let mut chance = 7_u64;
        for rack in 0..PAIRS * 2 {
            let pair = rack / 2;
            let faces_right = rack % 2 == 1;
            // Two racks stand back to back, and an aisle runs between each pair and the next.
            #[allow(clippy::cast_precision_loss, reason = "a store has a handful of racks")]
            let across = (pair as f64 - (PAIRS as f64 - 1.0) / 2.0) * 3.2
                + if faces_right { DEEP / 2.0 } else { -DEEP / 2.0 };
            for along in 0..LONG {
                #[allow(clippy::cast_precision_loss, reason = "a rack has a score of bays")]
                let towards = (along as f64 - (LONG as f64 - 1.0) / 2.0) * WIDE;
                let shelves = (0..SHELVES)
                    .map(|shelf| {
                        chance = next(chance);
                        let room = 12 + u32::try_from(chance % 4).unwrap_or(0) * 12;
                        chance = next(chance);
                        let has = u32::try_from(chance % u64::from(room + 1)).unwrap_or(0);
                        Shelf {
                            holds: GOODS
                                .get((rack * 5 + along * 3 + shelf) % GOODS.len())
                                .copied()
                                .unwrap_or("Sugar"),
                            room,
                            has,
                        }
                    })
                    .collect();
                bays.push(Bay {
                    code: format!(
                        "{}{:02}",
                        char::from(b'A' + u8::try_from(rack).unwrap_or(0)),
                        along + 1
                    ),
                    at: (across, towards),
                    faces_right,
                    shelves,
                });
            }
        }
        Self {
            bays,
            find: String::new(),
            open: None,
            camera: WHOLE,
            chance,
        }
    }

    /// What he is after, as it is held against a name.
    fn after(&self) -> String {
        self.find.trim().to_lowercase()
    }

    /// Whether a shelf holds what he is after.
    fn holds(after: &str, shelf: &Shelf) -> bool {
        !after.is_empty() && shelf.has > 0 && shelf.holds.to_lowercase().starts_with(after)
    }

    /// Whether a bay is one he is after: its code begins with what he typed, or a shelf of it
    /// holds a thing whose name does.
    fn sought(&self, bay: &Bay) -> bool {
        let after = self.after();
        !after.is_empty()
            && (bay.code.to_lowercase().starts_with(&after)
                || bay.shelves.iter().any(|shelf| Self::holds(&after, shelf)))
    }

    /// The bay he is most likely after: of those sought, the one that holds most of it.
    fn first_sought(&self) -> Option<usize> {
        let find = self.find.trim().to_lowercase();
        self.bays
            .iter()
            .enumerate()
            .filter(|(_, bay)| self.sought(bay))
            .max_by_key(|(_, bay)| {
                bay.shelves
                    .iter()
                    .filter(|shelf| shelf.holds.to_lowercase().starts_with(&find))
                    .map(|shelf| shelf.has)
                    .sum::<u32>()
            })
            .map(|(at, _)| at)
    }

    /// From where a bay is seen near, from its open side: three times as near as the whole
    /// store, with its aisle and its neighbours still about it.
    fn near(bay: &Bay) -> Camera {
        Camera::FIRST
            .looking_at(bay.at.0, HIGH / 2.0, bay.at.1)
            .turned(Angle::degrees(if bay.faces_right { -50.0 } else { 50.0 }))
            .tilted(Angle::degrees(32.0))
            .from(4.0)
    }
}

/// The next of a run of numbers that seem to be chance and are the same at every start.
const fn next(chance: u64) -> u64 {
    chance
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
        >> 1
}

impl Program for Store {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Find(find) => {
                self.find = find;
                // The store turns to what he is after, and comes back whole when he clears it.
                self.camera = match self.first_sought().and_then(|at| self.bays.get(at)) {
                    Some(bay) => Self::near(bay),
                    None => WHOLE,
                };
            }
            Message::Open(at) => self.open = Some(at),
            Message::Close => self.open = None,
            Message::Trade => {
                for _ in 0..24 {
                    self.chance = next(self.chance);
                    let bay = usize::try_from(self.chance % 200).unwrap_or(0);
                    self.chance = next(self.chance);
                    let level = usize::try_from(self.chance % 4).unwrap_or(0);
                    self.chance = next(self.chance);
                    let sold = 1 + u32::try_from(self.chance % 9).unwrap_or(0);
                    if let Some(shelf) = self
                        .bays
                        .get_mut(bay)
                        .and_then(|bay| bay.shelves.get_mut(level))
                    {
                        shelf.has = shelf.has.saturating_sub(sold);
                    }
                }
            }
            Message::Turned(camera) => self.camera = camera,
            Message::Whole => self.camera = WHOLE,
        }
        Vec::new()
    }
}

/// What things are made of. Steel and board are the same in light and in dark; what says
/// something is a colour of the theme.
const STEEL: Color = Color::hex(0x6F_7B_88);
const BOX: Color = Color::hex(0xC8_A4_6A);
const BOX_DIM: Color = Color::hex(0xB9_B4_AB);

/// The name over the bay he is after.
const TAG: Surface = Surface::new()
    .ground(ThemeColor::Accent)
    .corners(2.0)
    .padding_xy(8.0, 3.0)
    .depth(8.0);

const PANEL: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(4.0)
    .padding(16.0)
    .depth(16.0);

/// How high a shelf's board lies above the floor.
#[allow(clippy::cast_precision_loss, reason = "a bay has a handful of shelves")]
fn shelf_height(shelf: usize) -> f64 {
    0.12 + shelf as f64 * (HIGH - 0.2) / SHELVES as f64
}

/// How he looks at a bay.
#[derive(Clone, Copy, PartialEq)]
enum Sought {
    /// He looks for nothing.
    Nothing,
    /// He looks for something, and it is not here.
    Elsewhere,
    /// What he looks for is here too.
    Here,
    /// This is the bay he is most likely after.
    First,
}

/// One bay: what stands on each of its shelves, as long as the shelf is full, in the room the
/// bay takes. `after` is what he looks for, and `open` whether this is the bay he pressed.
fn bay(at: usize, bay: &Bay, after: &str, sought: Sought, open: bool) -> Group<Message> {
    let stock = bay.shelves.iter().enumerate().filter_map(|(shelf, held)| {
        let full = held.full();
        (full > 0.0).then(|| {
            let long = (WIDE - 0.12) * full;
            let is_it = sought != Sought::Nothing
                && (Store::holds(after, held) || bay.code.to_lowercase().starts_with(after));
            block(DEEP - 0.16, 0.34, long)
                .paint(if is_it {
                    Paint::from(ThemeColor::Accent)
                } else if sought != Sought::Nothing {
                    Paint::from(BOX_DIM)
                } else if full < 0.25 {
                    Paint::from(ThemeColor::Caution)
                } else {
                    Paint::from(BOX)
                })
                // It stands on its board, and is taken from the end nearest the door.
                .place(
                    0.0,
                    shelf_height(shelf) + 0.02 + 0.17,
                    -(WIDE - 0.12 - long) / 2.0,
                )
                .key(shelf)
        })
    });
    // A screen reader says the bay, and then what stands on each shelf of it.
    let low = bay
        .shelves
        .iter()
        .filter(|shelf| shelf.full() < 0.25)
        .count();
    let holds = format!(
        "{}{}",
        bay.shelves
            .iter()
            .map(|shelf| format!("{} {} of {}", shelf.holds, shelf.has, shelf.room))
            .collect::<Vec<_>>()
            .join(", "),
        if low > 0 {
            format!(". {low} running low")
        } else {
            String::new()
        }
    );
    let whole = group((
        // The bay's own room takes his press where a shelf is empty.
        block(DEEP, HIGH, WIDE)
            .seen_through(0.0)
            .place(0.0, HIGH / 2.0, 0.0),
        each(stock),
        // A pin over the bay he is most likely after.
        (sought == Sought::First).then(|| {
            cone(0.2, 0.42)
                .turned_about((1.0, 0.0, 0.0), Angle::degrees(180.0))
                .paint(ThemeColor::Accent)
                .no_shade()
                .place(0.0, HIGH + 0.5, 0.0)
        }),
    ))
    .on_press(Message::Open(at))
    .name(format!("Bay {}", bay.code))
    .description(holds)
    .place(bay.at.0, 0.0, bay.at.1)
    .key(at);
    // The bay he is after stands in a light of the accent, and the one he has open in a
    // quieter light: he sees which bay the panel beside the store speaks of.
    if sought == Sought::First {
        whole.lamp(ThemeColor::Accent)
    } else if open {
        whole.lamp(ThemeColor::Caution)
    } else {
        whole
    }
}

/// The steel of one rack: a board for each shelf, as long as the rack, and its posts.
#[allow(clippy::cast_precision_loss, reason = "a rack has a score of bays")]
fn rack(across: f64) -> Group<Message> {
    let long = LONG as f64 * WIDE;
    let boards = (0..SHELVES).map(move |shelf| {
        block(DEEP, 0.04, long)
            .paint(STEEL)
            .place(0.0, shelf_height(shelf), 0.0)
    });
    let posts = (0..=LONG).flat_map(move |post| {
        let towards = post as f64 * WIDE - long / 2.0;
        [-1.0, 1.0].map(move |side| {
            block(0.05, HIGH, 0.05).paint(STEEL).place(
                side * (DEEP / 2.0 - 0.025),
                HIGH / 2.0,
                towards,
            )
        })
    });
    group((each(boards), each(posts))).place(across, 0.0, 0.0)
}

/// What stands on each shelf of the bay he pressed.
fn opened(bay: &Bay) -> View<Message> {
    let shelves = bay.shelves.iter().rev().map(|shelf| {
        column((
            row((
                text(shelf.holds).strong(),
                spacer(),
                text(format!("{} of {}", shelf.has, shelf.room)).secondary(),
            )),
            level(shelf.full())
                .mark(0.25)
                .paint(if shelf.full() < 0.25 {
                    ThemeColor::Caution
                } else {
                    ThemeColor::Accent
                })
                .name(shelf.holds),
        ))
        .spacing(6.0)
    });
    surface(
        PANEL,
        column((
            row((
                text(format!("Bay {}", bay.code)).style(TextStyle::Subtitle),
                spacer(),
                button("Close").subtle().on_press(Message::Close),
            )),
            text("From the top shelf down").caption().secondary(),
            each(shelves),
        ))
        .spacing(14.0),
    )
    .width(300.0)
    .margin(16.0)
    .align_x(Align::End)
    .align_y(Align::Start)
    .into()
}

fn view(store: &Store) -> Window<Message> {
    let after = store.after();
    let first = store.first_sought();
    let found = store.bays.iter().filter(|bay| store.sought(bay)).count();
    let racks = store.bays.iter().step_by(LONG).map(|bay| rack(bay.at.0));
    let bays = store.bays.iter().enumerate().map(|(at, each_bay)| {
        let sought = if after.is_empty() {
            Sought::Nothing
        } else if first == Some(at) {
            Sought::First
        } else if store.sought(each_bay) {
            Sought::Here
        } else {
            Sought::Elsewhere
        };
        bay(at, each_bay, &after, sought, store.open == Some(at))
    });
    // The name of the bay he is most likely after, over it.
    let called = first.and_then(|at| store.bays.get(at)).map(|bay| {
        surface(
            TAG,
            text(format!("{} · {}", bay.code, store.find.trim()))
                .strong()
                .paint(ThemeColor::OnAccent),
        )
        .place(bay.at.0, HIGH + 1.35, bay.at.1)
    });
    let place = scene((each(racks), each(bays), called))
        .ground(ThemeColor::GroundSecondary)
        .camera(store.camera)
        .on_camera(Message::Turned)
        .clear((
            0.0,
            0.0,
            if store.open.is_some() { 332.0 } else { 0.0 },
            0.0,
        ))
        .name("The store. The arrow keys turn it, and Tab goes on to its bays.")
        .grow(1.0);
    let said = if after.is_empty() {
        format!("{} bays", store.bays.len())
    } else {
        match found {
            0 => "Nothing of that name stands here".to_owned(),
            1 => "In one bay".to_owned(),
            many => format!("In {many} bays"),
        }
    };
    Window::new(
        "Store",
        column((
            row((
                text("The store").style(TextStyle::Subtitle),
                text_field(&store.find)
                    .placeholder("Find a thing or a bay")
                    .on_change(Message::Find)
                    .name("Find a thing or a bay")
                    .width(260.0),
                text(said).secondary(),
                spacer(),
                button("An hour's trade").on_press(Message::Trade),
                button("The whole store").on_press(Message::Whole),
            ))
            .spacing(16.0)
            .padding((16.0, 12.0)),
            layers((
                place,
                store.open.and_then(|at| store.bays.get(at)).map(opened),
            ))
            .grow(1.0),
        ))
        .spacing(0.0),
    )
    .size(1180.0, 760.0)
}

fn main() -> Result<(), Fault> {
    let mut store = Store::new();
    // What a picture of the program is taken with: a thing to find, and a bay open.
    for said in std::env::args().skip(1) {
        match said.strip_prefix("open=").map(str::parse::<usize>) {
            Some(Ok(at)) => store.open = Some(at),
            _ => {
                let _ = store.update(Message::Find(said));
            }
        }
    }
    run(store, view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Message, Program as _, Store, view};

    #[test]
    fn a_bay_is_found_by_what_it_holds_pressed_where_it_stands_and_read_by_its_shelves()
    -> Result<(), Missed> {
        let mut store = Tester::new(Store::new(), view);
        store.type_into("Find a thing or a bay", "sugar")?;
        assert!(store.says("In "));
        // The bay he is most likely after is named over itself.
        let first = store.program().first_sought().unwrap_or_default();
        let code = store.program().bays[first].code.clone();
        assert!(store.says(&format!("{code} · sugar")));
        store.press(&format!("Bay {code}"))?;
        assert!(store.says("From the top shelf down"));
        assert_eq!(store.problems(), []);
        Ok(())
    }

    #[test]
    fn trade_takes_from_the_shelves_and_never_below_nothing() {
        let mut store = Store::new();
        let before: u32 = store
            .bays
            .iter()
            .flat_map(|bay| &bay.shelves)
            .map(|shelf| shelf.has)
            .sum();
        for _ in 0..400 {
            let _ = store.update(Message::Trade);
        }
        let after: u32 = store
            .bays
            .iter()
            .flat_map(|bay| &bay.shelves)
            .map(|shelf| shelf.has)
            .sum();
        assert!(after < before);
    }
}
