//! A floor of thirty tables as one lit place, in three rooms. Each table says who sits at it
//! and for how long; one that waits on her stands in a pool of light, the stronger the longer
//! it has waited, with what it waits for over it; a plate that is up lies on it in its own
//! yellow. She presses a table and it opens into all that is happening at it, and closes
//! again. She takes a table by its top and carries it onto another: the two stand as one, and
//! the place says before she lets go how many it will seat, or why not here.
//!
//! Lengths are metres. What lies flat on a table top is a view like any other: it is pressed,
//! carried, reached by Tab and read aloud.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::{Duration, SystemTime};

use pamba_windows::view::{
    Angle, Answer, Camera, Color, Element as _, KeyboardKey, Menu, Motion, Paint, Passage,
    SceneView, Shortcut, Sign, Surface, TextStyle, ThemeColor, View, block, button, column,
    cylinder, divider, each, elapsed, group, icon, lamp, row, scene, spacer, surface, text,
};
use pamba_windows::{Fault, Program, Request, Window, announce, app, focus};

/// How high a table top stands.
const TOP: f64 = 0.75;
/// From how far the whole floor is seen, and from how far a table that stands open.
const WHOLE: f64 = 12.0;
const NEAR: f64 = 7.5;
/// How long a table may wait on her before its light is as strong as it gets.
const LONG: Duration = Duration::from_mins(8);

// The place's own materials, each said for her light colours and for her dark ones: pale stone
// and wood by day, dark stone by night with the table tops a step lighter, so that the theme's
// words on a top are read in both.
const FLOOR: Paint = Paint::colors(Color::hex(0xE4_E0_D8), Color::hex(0x2A_2C_31));
const GROUND: Paint = Paint::colors(Color::hex(0xC9_C4_BA), Color::hex(0x1E_1F_23));
const WOOD: Paint = Paint::colors(Color::hex(0xF4_F1_EB), Color::hex(0x4A_4E_58));
/// A seat: one step from the floor, so that the tables speak and the seats do not.
const SEAT: Paint = Paint::colors(Color::hex(0xCE_C9_BF), Color::hex(0x3A_3D_44));
/// A seat somebody sits on: dark on the pale floor, pale on the dark one.
const TAKEN: Paint = Paint::colors(Color::hex(0x2F_38_4B), Color::hex(0xC9_D2_E6));
/// The light a table that waits on her stands in.
const POOL: Color = Color::hex(0xF5_9E_0B);
/// What a waiting table's tag stands on, and its words.
const CALLS: Color = Color::hex(0xFF_A0_00);
const ON_CALLS: Color = Color::hex(0x23_16_00);
/// A plate that is up: the same yellow from every side.
const PLATE: Color = Color::hex(0xF5_B5_0B);
/// A plate that has been brought: china, a cool step from the wood it lies on.
const CHINA: Paint = Paint::colors(Color::hex(0xB9_C6_DE), Color::hex(0xE6_E8_EE));
/// The pass, where plates stand until they are brought: where its middle lies, how long it
/// is from back to front, and how high.
const PASS: (f64, f64) = (-6.4, 0.0);
const PASS_LONG: f64 = 7.0;
const PASS_HIGH: f64 = 0.9;

/// What a table waits on her for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Waits {
    what: &'static str,
    since: SystemTime,
}

#[derive(Clone, Debug)]
struct Table {
    number: u32,
    room: usize,
    /// Where its middle stands: to her right, and towards her.
    at: (f64, f64),
    round: bool,
    seats: u32,
    guests: u32,
    seated: Option<SystemTime>,
    waits: Option<Waits>,
    /// How many of its plates are up, and stand on the pass.
    up: u32,
    /// How many plates have been brought to it.
    brought: u32,
    /// What it has had so far, in shillings.
    spent: u32,
    /// The table pushed up to it, which stands as one with it.
    with: Option<u32>,
    /// Whether it has been pushed up to another, and no longer stands by itself.
    away: bool,
}

struct Floor {
    tables: Vec<Table>,
    /// The table that stands open.
    open: Option<u32>,
    /// The room the floor stands in on the glass, and its measure there, once it is known.
    seen: Option<SceneView>,
}

/// A table in her hand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Carried(u32);

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Open(u32),
    Close,
    /// One table is pushed up to another.
    Join {
        moved: u32,
        onto: u32,
    },
    /// The two that stand as one are parted again.
    Part(u32),
    /// She has seen to what the table waited for.
    Seen(u32),
    /// The floor stands in another room on the glass.
    Viewed(SceneView),
}

impl Floor {
    fn table(&self, number: u32) -> Option<&Table> {
        self.tables.iter().find(|table| table.number == number)
    }

    fn table_mut(&mut self, number: u32) -> Option<&mut Table> {
        self.tables.iter_mut().find(|table| table.number == number)
    }

    /// What pushing `moved` up to `onto` would mean, before it is done.
    fn joined(&self, moved: u32, onto: u32) -> Answer<Message> {
        let (Some(from), Some(to)) = (self.table(moved), self.table(onto)) else {
            return Answer::passes();
        };
        if moved == onto {
            return Answer::passes();
        }
        if from.room != to.room {
            return Answer::not_here(format!("Table {moved} stands in another room"));
        }
        if from.with.is_some() || to.with.is_some() {
            return Answer::not_here("One of them stands with another already");
        }
        if from.guests > 0 && to.guests > 0 {
            return Answer::not_here("Both are seated: their bills are their own");
        }
        Answer::takes(Message::Join { moved, onto }).says(format!(
            "Tables {onto} and {moved} as one, {} seats",
            from.seats + to.seats
        ))
    }
}

impl Program for Floor {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            Message::Open(number) => {
                // A press on the table that stands open closes it.
                self.open = (self.open != Some(number)).then_some(number);
                Vec::new()
            }
            Message::Close => {
                let was = self.open.take();
                was.map(|number| focus(number)).into_iter().collect()
            }
            Message::Join { moved, onto } => {
                if self.joined(moved, onto).message().is_none() {
                    return Vec::new();
                }
                let Some(from) = self.table(moved).cloned() else {
                    return Vec::new();
                };
                if let Some(from) = self.table_mut(moved) {
                    from.away = true;
                }
                let Some(to) = self.table_mut(onto) else {
                    return Vec::new();
                };
                to.with = Some(moved);
                to.seats += from.seats;
                // Whoever sat at the one that was moved sits at the two.
                to.guests += from.guests;
                to.spent += from.spent;
                to.up += from.up;
                to.brought += from.brought;
                to.seated = to.seated.or(from.seated);
                to.waits = to.waits.or(from.waits);
                let seats = to.seats;
                vec![
                    announce(format!(
                        "Tables {onto} and {moved} stand as one, {seats} seats"
                    )),
                    focus(onto),
                ]
            }
            Message::Part(number) => {
                let Some(with) = self.table_mut(number).and_then(|table| table.with.take()) else {
                    return Vec::new();
                };
                let seats = self.table(with).map_or(0, |table| table.seats);
                if let Some(table) = self.table_mut(number) {
                    table.seats = table.seats.saturating_sub(seats);
                    table.guests = table.guests.min(table.seats);
                }
                if let Some(parted) = self.table_mut(with) {
                    parted.away = false;
                    parted.guests = 0;
                    parted.seated = None;
                    parted.waits = None;
                    parted.up = 0;
                    parted.brought = 0;
                    parted.spent = 0;
                }
                vec![announce(format!("Tables {number} and {with} are parted"))]
            }
            Message::Seen(number) => {
                // What it waited for is seen to: its plates that were up are brought.
                if let Some(table) = self.table_mut(number) {
                    table.waits = None;
                    table.brought += table.up;
                    table.up = 0;
                }
                Vec::new()
            }
            Message::Viewed(seen) => {
                self.seen = Some(seen);
                Vec::new()
            }
        }
    }
}

/// How wide and how deep a table's top is.
fn top(table: &Table) -> (f64, f64) {
    match (table.with, table.round) {
        (Some(_), _) => (2.6, 1.2),
        (None, true) => (1.3, 1.3),
        (None, false) => (1.2, 1.2),
    }
}

/// The table's own name, with the one that stands with it.
fn called(table: &Table) -> String {
    match table.with {
        Some(with) => format!("{}\u{b7}{with}", table.number),
        None => table.number.to_string(),
    }
}

/// Where a seat stands about its table, from the table's middle: along its far side, along
/// its near side, and one at each end.
fn seat_at(table: &Table, seat: u32) -> (f64, f64) {
    let (wide, deep) = top(table);
    let along = (table.seats.saturating_sub(2) / 2).max(1);
    let step = f64::from(seat % along) - f64::from(along - 1) / 2.0;
    if seat < along {
        (step * 0.72, -deep / 2.0 - 0.36)
    } else if seat < 2 * along {
        (step * 0.72, deep / 2.0 + 0.36)
    } else if seat == 2 * along {
        (-wide / 2.0 - 0.36, 0.0)
    } else {
        (wide / 2.0 + 0.36, 0.0)
    }
}

/// The table as a body: its top on a stem, a seat for each place at it, dark where somebody
/// sits, and its plates. `ahead` is how many plates of other tables stand on the pass before
/// its own.
fn body(table: &Table, ahead: u32) -> View<Message> {
    let (wide, deep) = top(table);
    let slab = if table.round && table.with.is_none() {
        cylinder(wide / 2.0, 0.07)
    } else {
        block(wide, 0.07, deep)
    };
    let places = (0..table.seats).map(|seat| seat_at(table, seat));
    // A seat is a low slab that casts nothing: dark where somebody sits.
    let seats = places.enumerate().map(|(seat, (right, towards))| {
        let taken = u32::try_from(seat).unwrap_or(u32::MAX) < table.guests;
        block(0.48, 0.11, 0.48)
            .paint(if taken { TAKEN } else { SEAT })
            .no_shade()
            .place(right, 0.055, towards)
            .key(seat)
    });
    // A plate that has been brought lies before a seat; one that is up stands on the pass,
    // in its own yellow whatever the light. Brought, it travels from the pass to its seat
    // over the guests' heads and not through them, each a moment after the one before, so
    // that an eye follows the first and sees the rest arrive.
    let dishes = (0..table.brought + table.up).map(|plate| {
        let brought = plate < table.brought;
        let (right, up, towards) = if brought {
            // At the table's edge before its own seat, clear of the table's number.
            let (right, towards) = seat_at(table, plate % table.seats.max(1));
            let far = right.hypot(towards).max(0.01);
            let at = (far - 0.5).max(0.0) / far;
            (right * at, TOP + 0.015, towards * at)
        } else {
            let slot = f64::from(ahead + plate - table.brought);
            (
                PASS.0 - table.at.0,
                PASS_HIGH + 0.015,
                PASS.1 - PASS_LONG / 2.0 + 0.5 + 0.42 * slot - table.at.1,
            )
        };
        let plate_of = cylinder(0.12, 0.03);
        let plate_of = if brought {
            plate_of.paint(CHINA)
        } else {
            plate_of.paint(PLATE).exact()
        };
        plate_of
            .motion(
                Motion::travel(Duration::from_millis(520))
                    .over(0.8)
                    .after(Duration::from_millis(70) * plate),
            )
            .place(right, up, towards)
            .key(100 + plate)
    });
    group((
        slab.paint(WOOD).place(0.0, TOP - 0.035, 0.0),
        cylinder(0.09, TOP - 0.07)
            .paint(SEAT)
            .no_shade()
            .place(0.0, (TOP - 0.07) / 2.0, 0.0),
        each(seats),
        each(dishes),
    ))
    .place(table.at.0, 0.0, table.at.1)
    .key(table.number)
    .into()
}

/// What stands over the table's top and is the table to her hand: its number, and from where
/// the table is large enough on the glass, how long it has been seated. It stands upright on
/// the glass, so it is read alike in the near row and the far one. It is pressed to open the
/// table, carried onto another to join them, and takes another that is carried onto it.
fn plate(floor: &Floor, table: &Table) -> View<Message> {
    let (wide, deep) = top(table);
    let number = table.number;
    // How wide the table stands on the glass: its number is a third of that, and it says
    // more from forty across.
    let from = if floor.open.is_some() { NEAR } else { WHOLE };
    let across = floor.seen.map_or(40.0, |seen| seen.on_glass(wide, from));
    // The room its face has on the glass, which in a plan is the top itself, and its number
    // as large as stands in it at the size she reads letters in: the number is never cut,
    // and how long the table has sat is said where there is room for both.
    let high = (across * deep / wide).max(34.0);
    let letters = floor.seen.map_or(1.0, |seen| seen.letters);
    let figure = (across / 3.0).clamp(15.0, 60.0);
    let figure = floor
        .seen
        .map_or(figure, |seen| seen.fitted(figure, high * 0.62));
    let both = (figure + 12.0) * 1.33 * letters <= high + 4.0;
    let state = (across >= 40.0 && both).then(|| match (table.guests, table.seated) {
        (0, _) | (_, None) => text("free").caption().secondary(),
        (_, Some(seated)) => elapsed(seated, |sat| format!("{} min", sat.as_secs() / 60))
            .caption()
            .secondary(),
    });
    let waits = table
        .waits
        .map_or(String::new(), |waits| format!(", waits {}", waits.what));
    // The table she would push it up to by keys: the next in its room that stands free.
    let next = floor
        .tables
        .iter()
        .find(|other| floor.joined(number, other.number).message().is_some());
    let asked: Vec<(u32, Answer<Message>)> = floor
        .tables
        .iter()
        .map(|other| (other.number, floor.joined(other.number, number)))
        .collect();
    button(
        column((
            text(called(table))
                .strong()
                .size(figure)
                .centered_lines(),
            state.map(pamba_windows::view::Text::centered_lines),
        ))
        .spacing(0.0)
        .centered(),
    )
    .bare()
    .on_press(Message::Open(number))
    .carries(Carried(number))
    .accepts(move |carried: &Carried| {
        asked
            .iter()
            .find(|(other, _)| *other == carried.0)
            .map_or_else(Answer::passes, |(_, answer)| answer.clone())
    })
    .menu(
        Menu::new()
            .item_if(
                table.with.is_none() && next.is_some(),
                next.map_or(String::new(), |next| {
                    format!("Push up to table {}", next.number)
                }),
                Message::Join {
                    moved: number,
                    onto: next.map_or(number, |next| next.number),
                },
            )
            .item_if(
                table.with.is_some(),
                "Part the two tables",
                Message::Part(number),
            ),
    )
    .name(format!(
        "Table {}, {} of {} seats taken{waits}",
        called(table),
        table.guests,
        table.seats
    ))
    .id(number)
    // As large as the top stands on the glass, which in a plan is as large as it is.
    .width(across.max(40.0))
    .height(high)
    .place(table.at.0, TOP + 0.01, table.at.1)
    .key(number)
    .into()
}

const TAG: Surface = Surface::new()
    .ground_color(CALLS)
    .corners(2.0)
    .padding_xy(7.0, 2.0)
    .depth(4.0);

/// How wide a tag stands on the glass.
const TAG_WIDE: f64 = 128.0;

/// What a table waits for, with how long it has waited: a flag at the table's far corner,
/// flown towards the middle of the floor, so that it lies on no seat and never past a wall.
fn tag(floor: &Floor, table: &Table, waits: Waits) -> View<Message> {
    let from = if floor.open.is_some() { NEAR } else { WHOLE };
    // How far half the tag reaches on the ground, at the size the floor stands on the glass.
    let half = TAG_WIDE / 2.0 / floor.seen.map_or(48.0, |seen| seen.on_glass(1.0, from));
    let inward = table.at.0 > 0.0;
    let aside = if inward { -(0.34 + half) } else { 0.34 + half };
    surface(
        TAG,
        row((
            icon(Sign::BELL).size(12.0).paint(ON_CALLS),
            text(waits.what).caption().strong().paint(ON_CALLS),
            elapsed(waits.since, |waited| {
                format!("{} min", waited.as_secs() / 60)
            })
            .caption()
            .paint(ON_CALLS),
        ))
        .spacing(5.0)
        .centered(),
    )
    .width(TAG_WIDE)
    .place(
        table.at.0 + aside,
        0.0,
        table.at.1 - top(table).1 / 2.0 - 0.36,
    )
    .key(1000 + table.number)
    .into()
}

/// The pool of light a waiting table stands in: the stronger the longer it has waited.
fn pool(table: &Table, waits: Waits, now: SystemTime) -> View<Message> {
    let (wide, deep) = top(table);
    let waited = now.duration_since(waits.since).unwrap_or_default();
    let strength = 0.45 + 0.55 * (waited.as_secs_f64() / LONG.as_secs_f64()).min(1.0);
    lamp(wide + 4.4, deep + 4.4)
        .paint(POOL)
        .strength(strength)
        .place(table.at.0, 0.0, table.at.1)
        .key(2000 + table.number)
        .into()
}

/// How far to her right of a table what it opens into stands: at its left where the table
/// stands near the floor's right edge.
fn beside(table: &Table) -> f64 {
    let reach = top(table).0 / 2.0 + 3.4;
    if table.at.0 > 6.0 { -reach } else { reach }
}

/// What a table opens into: a card that stands well above the floor, over whatever is beside
/// it, on a ground nothing shows through.
const WHOLE_OF_IT: Surface = Surface::CARD.corners(4.0).depth(32.0);

/// All that is happening at a table, opened beside it.
fn whole(table: &Table) -> View<Message> {
    let number = table.number;
    let seated = table.seated.map(|seated| {
        elapsed(seated, |sat| format!("seated {} min", sat.as_secs() / 60)).secondary()
    });
    surface(
        WHOLE_OF_IT,
        column((
            row((
                text(format!("Table {}", called(table))).style(TextStyle::Subtitle),
                spacer(),
                button(icon(Sign::CLOSE))
                    .subtle()
                    .on_press(Message::Close)
                    .name(format!("Close table {}", called(table))),
            )),
            row((
                text(format!("{} of {} seats", table.guests, table.seats)),
                seated,
            ))
            .spacing(10.0),
            divider(),
            table.waits.map(|waits| {
                row((
                    icon(Sign::BELL).size(14.0).paint(ThemeColor::Caution),
                    text(format!("Waits {}", waits.what)).strong(),
                    elapsed(waits.since, |waited| {
                        format!("{} min", waited.as_secs() / 60)
                    })
                    .secondary(),
                ))
                .spacing(8.0)
            }),
            (table.up > 0).then(|| text(format!("{} plates up at the pass", table.up))),
            row((
                text("So far").secondary(),
                spacer(),
                text(format!("KES {}", table.spent)).strong(),
            )),
            row((
                table.waits.map(|_| {
                    button("Seen to")
                        .accent()
                        .on_press(Message::Seen(number))
                        .name(format!("Table {} is seen to", called(table)))
                }),
                table
                    .with
                    .map(|_| button("Part the tables").on_press(Message::Part(number))),
            ))
            .spacing(8.0),
        ))
        .spacing(10.0),
    )
    .width(280.0)
    .motion(
        Motion::still()
            .enter(Passage::Scale(0.5))
            .leave(Passage::Fade),
    )
    .place(table.at.0 + beside(table), TOP, table.at.1)
    .key("whole")
    .into()
}

/// A room of the floor.
struct Room {
    name: &'static str,
    /// The corner at her left that is furthest from her.
    corner: (f64, f64),
    /// How wide and how deep it is.
    size: (f64, f64),
    /// How many tables stand across it, and how many lines of them.
    tables: (u32, u32),
}

const ROOMS: [Room; 3] = [
    Room {
        name: "Terrace",
        corner: (-15.2, -7.0),
        size: (8.4, 14.0),
        tables: (2, 5),
    },
    Room {
        name: "Inside",
        corner: (-6.0, -7.0),
        size: (11.6, 14.0),
        tables: (3, 4),
    },
    Room {
        name: "Roof",
        corner: (6.4, -7.0),
        size: (8.4, 14.0),
        tables: (2, 4),
    },
];

/// The pass, and each table that stands by itself as a body with its plates: those that are
/// up stand along the pass, each table's after those of the tables before it.
fn pass_and_bodies(floor: &Floor) -> (View<Message>, Vec<View<Message>>) {
    let mut on_pass = 0;
    let bodies = floor
        .tables
        .iter()
        .filter(|table| !table.away)
        .map(|table| {
            let ahead = on_pass;
            on_pass += table.up;
            body(table, ahead)
        })
        .collect();
    let pass = block(0.5, PASS_HIGH, PASS_LONG)
        .paint(SEAT)
        .place(PASS.0, PASS_HIGH / 2.0, PASS.1)
        .name("The pass");
    (pass.into(), bodies)
}

fn view(floor: &Floor, now: SystemTime) -> Window<Message> {
    let standing = || floor.tables.iter().filter(|table| !table.away);
    let rooms = ROOMS.iter().map(|room| {
        block(room.size.0, 0.1, room.size.1)
            .paint(FLOOR)
            .floor()
            .place(
                room.corner.0 + room.size.0 / 2.0,
                0.0,
                room.corner.1 + room.size.1 / 2.0,
            )
    });
    let names = ROOMS.iter().map(|room| {
        text(room.name.to_uppercase())
            .caption()
            .strong()
            .secondary()
            .place(room.corner.0 + room.size.0 / 2.0, 0.0, room.corner.1 - 0.6)
    });
    let opened = floor.open.and_then(|number| floor.table(number));
    let whole_floor = Camera::FIRST.turned(Angle::ZERO);
    let (pass, bodies) = pass_and_bodies(floor);
    let place = scene((
        each(rooms),
        each(names),
        each(standing().filter_map(|table| table.waits.map(|waits| pool(table, waits, now)))),
        pass,
        each(bodies),
        each(standing().map(|table| plate(floor, table))),
        each(standing().filter_map(|table| table.waits.map(|waits| tag(floor, table, waits)))),
        opened.map(whole),
    ))
    .ground(GROUND)
    .camera(match opened {
        // Nearer the table that stands open and what it opened into, with more than half
        // the floor still in sight: what else calls is still seen to call.
        Some(table) => whole_floor
            .looking_at(table.at.0 + beside(table) / 2.0, 0.0, table.at.1)
            .from(NEAR),
        None => whole_floor.from(WHOLE),
    })
    .on_view(Message::Viewed)
    // A floor that is pressed forty times an hour is a plan: no room leans, a table is as
    // large at the far wall as at the near one, and its height is still seen.
    .oblique(0.62)
    .name("The floor");
    // With no table open the whole floor fills the room it is given, on a small screen and
    // on a wall: its rooms, and the names that stand behind them.
    let place = if opened.is_some() {
        place
    } else {
        let reach = |of: fn(&Room) -> f64, most: bool| {
            ROOMS
                .iter()
                .map(of)
                .fold(if most { f64::MIN } else { f64::MAX }, |held, at| {
                    if most { held.max(at) } else { held.min(at) }
                })
        };
        place.frames(
            (
                reach(|room| room.corner.0, false),
                0.0,
                reach(|room| room.corner.1, false) - 0.9,
            ),
            (
                reach(|room| room.corner.0 + room.size.0, true),
                0.0,
                reach(|room| room.corner.1 + room.size.1, true),
            ),
            28.0,
        )
    };
    let seated: u32 = floor.tables.iter().map(|table| table.guests).sum();
    let waiting = standing().filter(|table| table.waits.is_some()).count();
    Window::new(
        "Tables",
        column((
            row((
                text("Friday, dinner").style(TextStyle::Subtitle),
                text(format!("{seated} guests")).secondary(),
                (waiting > 0).then(|| {
                    text(format!("{waiting} tables wait on you"))
                        .strong()
                        .paint(ThemeColor::Caution)
                }),
                spacer(),
                text("Press a table to open it. Carry one onto another to join them.")
                    .caption()
                    .secondary(),
            ))
            .spacing(12.0)
            .padding((20.0, 12.0)),
            place.grow(1.0),
        ))
        .spacing(0.0),
    )
    .size(1500.0, 900.0)
    .shortcut(Shortcut::key(KeyboardKey::Escape), Message::Close)
}

/// The floor as a Friday has it by `now`: thirty tables in three rooms.
fn friday(now: SystemTime) -> Floor {
    let ago = |minutes: u64| now - Duration::from_mins(minutes);
    let mut tables = Vec::new();
    let mut number = 0;
    for (room, held) in ROOMS.iter().enumerate() {
        let (corner, size, (count, rows)) = (held.corner, held.size, held.tables);
        for at in 0..count * rows {
            number += 1;
            let (column, line) = (at % count, at / count);
            let right = corner.0 + size.0 * (f64::from(column) + 0.5) / f64::from(count);
            let towards = corner.1 + size.1 * (f64::from(line) + 0.5) / f64::from(rows);
            // Most are seated; a few wait on her, one of them for long.
            let guests = match number % 5 {
                0 => 0,
                1 | 2 => 4,
                3 => 2,
                _ => 3,
            };
            let waits = match number {
                4 => Some(("to order", 7)),
                9 => Some(("the bill", 3)),
                17 => Some(("plates up", 2)),
                22 => Some(("to order", 1)),
                _ => None,
            };
            tables.push(Table {
                number,
                room,
                at: (right, towards),
                round: number % 3 == 1,
                seats: 4,
                guests,
                seated: (guests > 0).then(|| ago(u64::from(11 * number % 83 + 4))),
                waits: waits.filter(|_| guests > 0).map(|(what, minutes)| Waits {
                    what,
                    since: ago(minutes),
                }),
                up: if number == 17 { 3 } else { 0 },
                brought: 0,
                spent: guests * (650 + 140 * (number % 7)),
                with: None,
                away: false,
            });
        }
    }
    Floor {
        tables,
        open: None,
        seen: None,
    }
}

fn main() -> Result<(), Fault> {
    let began = SystemTime::now();
    app(friday(began), move |floor| view(floor, began)).run()
}

#[cfg(test)]
mod tests {
    use super::{Duration, Message, SystemTime, friday, view};
    use pamba_windows::test::{Missed, Tester};
    use pamba_windows::view::Landed;

    fn floor() -> Tester<super::Floor> {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let mut floor = Tester::new(friday(noon), move |floor| view(floor, noon));
        floor.set_time(noon);
        floor
    }

    #[test]
    fn a_table_opens_into_all_that_happens_at_it_and_closes_again() -> Result<(), Missed> {
        let mut floor = floor();
        assert!(floor.says("30") && floor.says("4 tables wait on you"));
        floor.press_id(4_u32)?;
        assert!(floor.says("Waits to order") && floor.says("So far"));
        floor.press("Table 4 is seen to")?;
        assert!(floor.says("3 tables wait on you") && !floor.says("Waits to order"));
        floor.press("Close table 4")?;
        assert!(!floor.says("So far"));
        assert_eq!(floor.problems(), []);
        Ok(())
    }

    #[test]
    fn a_table_carried_onto_another_stands_as_one_with_it_or_is_told_why_not() -> Result<(), Missed>
    {
        let mut floor = floor();
        // A table is called by what a screen reader says of it.
        let (four, five) = (
            "Table 4, 3 of 4 seats taken, waits to order",
            "Table 5, 0 of 4 seats taken",
        );
        // Table 5 is free and table 4 is seated, in one room: the two stand as one.
        let answer = floor.carried_over(five, four, Landed::at(10.0, 10.0))?;
        assert_eq!(answer.said(), Some("Tables 4 and 5 as one, 8 seats"));
        floor.carry_to(five, four, Landed::at(10.0, 10.0))?;
        assert_eq!(floor.announced(), ["Tables 4 and 5 stand as one, 8 seats"]);
        assert!(floor.says("4\u{b7}5"));
        // Two that are both seated keep their own bills, and a table of another room stays.
        let (one, two, fifteen) = (
            "Table 1, 4 of 4 seats taken",
            "Table 2, 4 of 4 seats taken",
            "Table 15, 0 of 4 seats taken",
        );
        assert!(
            floor
                .carried_over(one, two, Landed::at(1.0, 1.0))?
                .refuses()
        );
        assert!(
            floor
                .carried_over(fifteen, one, Landed::at(1.0, 1.0))?
                .refuses()
        );
        // Parted again, each stands by itself.
        floor.tell(Message::Part(4))?;
        assert!(floor.says("5 free") && !floor.says("4\u{b7}5"));
        Ok(())
    }
}
