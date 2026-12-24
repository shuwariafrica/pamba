//! A house of rooms as one lit place, seen from above. Each person is a piece that stands where
//! the hour has them, and walks there as she pulls the hour. A room says more the larger it
//! stands on the glass: its name alone from afar, then who is in it, then what comes next, with
//! no press. A press on a room brings the eye near it, and another brings back the whole house.
//! A lens lays what each room has taken over the same place, and the people go pale beneath it.
//!
//! The house never turns: people find things again by where they were.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(
    clippy::cast_precision_loss,
    reason = "a house has a handful of rooms and of people"
)]

use std::time::Duration;

use pamba_windows::view::{
    Angle, Camera, Color, Ease, Element as _, Group, Mesh, Motion, Paint, SceneView, Surface,
    TextStyle, ThemeColor, View, block, choice, column, cylinder, each, group, row, scene, slider,
    solid, spacer, surface, text,
};
use pamba_windows::{Fault, Program, Window, run};

/// A room: where it lies on the floor, from its left and far corner, in metres.
struct Room {
    name: &'static str,
    corner: (f64, f64),
    size: (f64, f64),
    floor: Paint,
    /// What it has taken today.
    taken: u32,
    /// What it holds beside people: tables, by where each stands in the room.
    tables: &'static [(f64, f64)],
}

/// How a person is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Client,
    Works(Color),
}

struct Person {
    name: &'static str,
    role: Role,
    /// Where they are from each hour on: the hour, the room, and where in it.
    day: &'static [(f64, usize, (f64, f64))],
    /// Since when they wait, where they wait.
    waits: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lens {
    People,
    Money,
}

struct House {
    rooms: Vec<Room>,
    people: Vec<Person>,
    /// A piece's form, made once.
    piece: Mesh,
    hour: f64,
    lens: Lens,
    /// The room the eye is near, where it is near one.
    near: Option<usize>,
    /// The room the house stands in on the glass, once it has been told.
    view: Option<SceneView>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Hour(f64),
    Lens(Lens),
    Near(usize),
    Viewed(SceneView),
}

impl Program for House {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Hour(hour) => self.hour = hour,
            Message::Lens(lens) => self.lens = lens,
            // A press on the room the eye is near brings back the whole house.
            Message::Near(room) => {
                self.near = (self.near != Some(room)).then_some(room);
            }
            Message::Viewed(view) => self.view = Some(view),
        }
        Vec::new()
    }
}

// The house's own materials, each said for her light colours and for her dark ones.
const WALL: Paint = Paint::colors(Color::hex(0xC9_C3_B8), Color::hex(0x3B_3E_46));
const TABLE: Paint = Paint::colors(Color::hex(0xF1_EE_E8), Color::hex(0x4A_4E_58));
/// A client: dark on the pale floors, pale on the dark ones.
const CLIENT: Paint = Paint::colors(Color::hex(0x2F_38_4B), Color::hex(0xC9_D2_E6));
const SLAB: Paint = Paint::colors(Color::hex(0xD6_D1_C7), Color::hex(0x22_23_27));
const PLANT: Paint = Paint::colors(Color::hex(0x7F_96_78), Color::hex(0x4F_6B_4A));
const GROUND: Paint = Paint::colors(Color::hex(0xC8_C3_B9), Color::hex(0x1B_1C_1F));

/// The rooms: each by its name, its far left corner and its size on the floor in metres, its
/// floor's colour by day and by night, what it has taken today, and where its tables stand in
/// it.
type RoomSaid = (
    &'static str,
    (f64, f64),
    (f64, f64),
    (u32, u32),
    u32,
    &'static [(f64, f64)],
);
const ROOMS: [RoomSaid; 7] = [
    (
        "Garden room",
        (-9.0, -5.0),
        (4.8, 3.8),
        (0xCD_D9_C6, 0x2A_33_28),
        9_600,
        &[],
    ),
    (
        "Salt room",
        (-4.2, -5.0),
        (2.6, 3.8),
        (0xE9_D4_CD, 0x38_2B_2A),
        6_400,
        &[(0.7, 1.6), (1.9, 1.6)],
    ),
    (
        "Warm room",
        (-1.6, -5.0),
        (2.6, 3.8),
        (0xE4_E0_D8, 0x2A_2C_31),
        3_200,
        &[(1.3, 1.6)],
    ),
    (
        "Room 3",
        (1.0, -5.0),
        (4.6, 3.8),
        (0xE4_E0_D8, 0x2A_2C_31),
        0,
        &[(2.6, 1.7)],
    ),
    (
        "Room 1",
        (-9.0, -0.2),
        (4.0, 5.2),
        (0xE4_E0_D8, 0x2A_2C_31),
        4_800,
        &[(1.9, 2.4)],
    ),
    (
        "Room 2",
        (-5.0, -0.2),
        (3.6, 5.2),
        (0xCB_D7_E3, 0x28_31_3C),
        2_400,
        &[(1.6, 2.4)],
    ),
    (
        "Reception",
        (-1.4, -0.2),
        (7.6, 5.2),
        (0xE4_E0_D8, 0x2A_2C_31),
        1_530,
        &[],
    ),
];

/// The people: each by name, the colour of whoever works here, where the hours have them (from
/// which hour, in which room, where in it), and since when they wait.
type PersonSaid = (
    &'static str,
    Option<u32>,
    &'static [(f64, usize, (f64, f64))],
    Option<f64>,
);
const PEOPLE: [PersonSaid; 11] = [
    (
        "Asha",
        Some(0xC8_A2_3A),
        &[(8.0, 4, (2.9, 2.4)), (11.5, 5, (2.6, 2.4))],
        None,
    ),
    (
        "Rama",
        Some(0x3F_A9_8C),
        &[(8.0, 6, (0.6, 0.5)), (11.25, 5, (2.6, 2.0))],
        None,
    ),
    (
        "Lulu",
        Some(0xC2_64_B9),
        &[(8.0, 0, (4.2, 1.6)), (12.5, 1, (1.3, 0.8))],
        None,
    ),
    ("Tatu", Some(0xD9_60_7A), &[(8.0, 6, (4.6, 1.6))], None),
    (
        "Goma",
        None,
        &[(10.0, 4, (1.9, 2.4)), (11.5, 6, (5.0, 2.6))],
        None,
    ),
    (
        "Hamisi",
        None,
        &[(10.1, 6, (0.8, 4.6)), (11.25, 5, (1.6, 2.4))],
        Some(10.1),
    ),
    (
        "Jabali",
        None,
        &[(10.6, 6, (2.4, 4.6)), (11.5, 4, (1.9, 2.4))],
        Some(10.6),
    ),
    (
        "Vumilia",
        None,
        &[
            (9.0, 2, (1.3, 1.6)),
            (10.5, 6, (4.2, 2.6)),
            (11.0, 6, (7.0, 4.8)),
        ],
        None,
    ),
    (
        "Mosi",
        None,
        &[(10.5, 0, (0.9, 1.0)), (12.0, 6, (6.6, 4.6))],
        None,
    ),
    (
        "Neema",
        None,
        &[(10.5, 0, (2.2, 2.4)), (12.0, 6, (7.0, 4.0))],
        None,
    ),
    (
        "Pili",
        None,
        &[(10.5, 0, (0.9, 2.8)), (12.0, 3, (2.6, 1.7))],
        None,
    ),
];

impl House {
    fn new() -> Self {
        Self {
            rooms: ROOMS
                .into_iter()
                .map(|(name, corner, size, floor, taken, tables)| Room {
                    name,
                    corner,
                    size,
                    floor: Paint::colors(Color::hex(floor.0), Color::hex(floor.1)),
                    taken,
                    tables,
                })
                .collect(),
            people: PEOPLE
                .into_iter()
                .map(|(name, works, day, waits)| Person {
                    name,
                    role: works.map_or(Role::Client, |colour| Role::Works(Color::hex(colour))),
                    day,
                    waits,
                })
                .collect(),
            piece: Mesh::turned([
                (0.0, 0.0),
                (0.2, 0.0),
                (0.22, 0.06),
                (0.16, 0.34),
                (0.12, 0.66),
                (0.07, 0.72),
                (0.15, 0.8),
                (0.17, 0.92),
                (0.12, 1.02),
                (0.0, 1.06),
            ]),
            hour: 10.75,
            lens: Lens::People,
            near: None,
            view: None,
        }
    }

    /// Where a person stands at the hour: the room, and the place on the house's floor. None
    /// before they have come.
    fn stands(&self, person: &Person) -> Option<(usize, (f64, f64))> {
        let (_, at, within) = person
            .day
            .iter()
            .rev()
            .find(|(from, ..)| *from <= self.hour)?;
        let room = self.rooms.get(*at)?;
        Some((*at, (room.corner.0 + within.0, room.corner.1 + within.1)))
    }

    /// Who is in a room at the hour, by name.
    fn within(&self, at: usize) -> Vec<&'static str> {
        self.people
            .iter()
            .filter(|person| self.stands(person).is_some_and(|(room, _)| room == at))
            .map(|person| person.name)
            .collect()
    }

    /// Who has waited longest at the hour.
    fn longest(&self) -> Option<&Person> {
        self.people
            .iter()
            .filter(|person| {
                // They wait from when they came until the hour moves them on.
                person.waits.is_some_and(|since| since <= self.hour)
                    && self.stands(person).is_some_and(|(room, _)| room == 6)
            })
            .min_by(|one, other| {
                one.waits
                    .unwrap_or(0.0)
                    .total_cmp(&other.waits.unwrap_or(0.0))
            })
    }

    /// From where the house is seen: whole, or near a room.
    fn eye(&self) -> Camera {
        let whole = Camera::FIRST
            .turned(Angle::ZERO)
            .tilted(Angle::degrees(57.0));
        match self.near.and_then(|at| self.rooms.get(at)) {
            Some(room) => whole
                .looking_at(
                    room.corner.0 + room.size.0 / 2.0,
                    0.0,
                    room.corner.1 + room.size.1 / 2.0,
                )
                // As near as has the room and its neighbours' edges in sight.
                .from(12.0 * (room.size.0.max(room.size.1) + 5.0) / 18.0),
            None => whole,
        }
    }
}

fn clock(hour: f64) -> String {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "an hour of a day"
    )]
    let (whole, minutes) = (
        hour.floor() as u32 % 24,
        (hour.fract() * 60.0).round() as u32,
    );
    format!("{whole:02}:{minutes:02}")
}

/// A plate over a room: words on a small ground, with a tight corner.
const PLATE: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(2.0)
    .padding_xy(10.0, 6.0)
    .depth(4.0);
const TAG: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .corners(2.0)
    .padding_xy(6.0, 1.0);
const CALLS: Surface = Surface::new()
    .ground(ThemeColor::Caution)
    .corners(2.0)
    .padding_xy(6.0, 1.0);

/// A room's floor, its low walls and its tables, as one thing she presses.
fn built(at: usize, room: &Room) -> Group<Message> {
    let (wide, deep) = room.size;
    let high = 0.42;
    // A wall along each side, with a gap for its door in the side that looks on the passage.
    let walls = [
        ((wide / 2.0, 0.0), (wide, 0.1)),
        ((0.0, deep / 2.0), (0.1, deep)),
        ((wide, deep / 2.0), (0.1, deep)),
        ((wide * 0.22, deep), (wide * 0.44, 0.1)),
        ((wide * 0.82, deep), (wide * 0.36, 0.1)),
    ]
    .map(|((right, towards), (long, thick))| {
        block(long, high, thick)
            .paint(WALL)
            .place(right, high / 2.0, towards)
    });
    let tables = room.tables.iter().map(|(right, towards)| {
        block(0.8, 0.5, 1.9)
            .paint(TABLE)
            .place(*right, 0.25, *towards)
    });
    group((
        // The room's floor, which takes the shadows of what stands in the room.
        block(wide, 0.04, deep)
            .paint(room.floor.clone())
            .floor()
            .place(wide / 2.0, 0.0, deep / 2.0),
        each(walls),
        each(tables),
    ))
    .on_press(Message::Near(at))
    .name(room.name)
    .place(room.corner.0, 0.0, room.corner.1)
    .key(at)
}

/// What a room says of itself, as much as it has room for on the glass.
fn plate(house: &House, at: usize, room: &Room) -> View<Message> {
    // How wide the room stands on the glass: a name alone from afar, then who is in it, then
    // each of them by name.
    let wide = house
        .view
        .map_or(0.0, |view| view.on_glass(room.size.0, house.eye().distance));
    let within = house.within(at);
    let line = match (house.lens, within.len()) {
        (Lens::Money, _) => format!("KES {}", room.taken),
        (Lens::People, 0) => "Free".to_owned(),
        (Lens::People, 1) => within.first().copied().unwrap_or_default().to_owned(),
        (Lens::People, many) => format!("{many} here"),
    };
    let more = (wide >= 330.0 && house.lens == Lens::People && within.len() > 1)
        .then(|| text(within.join(" · ")).caption().secondary());
    surface(
        PLATE,
        column((
            text(room.name.to_uppercase()).caption().secondary(),
            (wide >= 150.0).then(|| text(line).strong()),
            more,
        ))
        .spacing(0.0),
    )
    // Over the far wall of the room.
    .place(room.corner.0 + room.size.0 / 2.0, 1.1, room.corner.1)
    .key(format!("plate {at}"))
    .into()
}

/// The people: each a piece where the hour has them, which walks there as the hour is pulled.
/// Under the lens of money they go pale, and the house is read without them.
fn pieces(house: &House) -> Vec<View<Message>> {
    let waits = house.longest().map(|person| person.name);
    let pale = if house.lens == Lens::Money { 0.22 } else { 1.0 };
    let walks = Motion::travel(Duration::from_millis(620)).ease(Ease::SETTLES);
    house
        .people
        .iter()
        .filter_map(|person| {
            let (_, at) = house.stands(person)?;
            let piece = solid(&house.piece)
                .paint(match person.role {
                    Role::Client => CLIENT,
                    Role::Works(colour) => colour.into(),
                })
                .seen_through(pale)
                .motion(walks)
                .name(person.name)
                .place(at.0, 0.0, at.1)
                .key(person.name);
            Some(if waits == Some(person.name) {
                piece.lamp(ThemeColor::Caution).into()
            } else {
                piece.into()
            })
        })
        .collect()
}

/// Each person's name over their piece, and how long whoever waits longest has waited.
fn named(house: &House) -> Vec<View<Message>> {
    let waits = house.longest().map(|person| person.name);
    house
        .people
        .iter()
        .filter(|_| house.lens == Lens::People)
        .filter_map(|person| {
            let (_, at) = house.stands(person)?;
            let waited = person
                .waits
                .filter(|since| *since <= house.hour && waits == Some(person.name))
                .map(|since| format!(" {:.0} min", (house.hour - since) * 60.0));
            Some(
                surface(
                    if waited.is_some() { CALLS } else { TAG },
                    text(format!("{}{}", person.name, waited.unwrap_or_default()))
                        .caption()
                        .strong(),
                )
                .place(at.0, 1.5, at.1)
                .key(format!("name {}", person.name))
                .into(),
            )
        })
        .collect()
}

fn view(house: &House) -> Window<Message> {
    let rooms = house
        .rooms
        .iter()
        .enumerate()
        .map(|(at, room)| built(at, room));
    let plates = house
        .rooms
        .iter()
        .enumerate()
        .map(|(at, room)| plate(house, at, room));
    let (people, names) = (pieces(house), named(house));
    // The slab the house stands on, a pillar of the passage and a plant by the door.
    let slab = block(18.6, 0.06, 10.8)
        .paint(SLAB)
        .floor()
        .place(0.0, -0.1, 0.0);
    let plant = cylinder(0.32, 0.9).paint(PLANT).place(-1.0, 0.45, -0.7);
    let place = scene((
        slab,
        each(rooms),
        plant,
        each(people),
        each(plates),
        each(names),
    ))
    .ground(GROUND)
    .camera(house.eye())
    .motion(Motion::travel(Duration::from_millis(520)).ease(Ease::SETTLES))
    .still()
    .on_view(Message::Viewed)
    .name("The house")
    .grow(1.0);
    Window::new(
        "House",
        column((
            row((
                text("Kisima Kumi House").style(TextStyle::Subtitle),
                text(clock(house.hour)).style(TextStyle::Subtitle),
                spacer(),
                choice(
                    [(Lens::People, "Who is where"), (Lens::Money, "Money")],
                    Some(&house.lens),
                )
                .on_choose(Message::Lens)
                .name("What is laid over the house"),
            ))
            .spacing(16.0)
            .padding((16.0, 10.0)),
            place,
            row((
                text("08:00").caption().secondary(),
                slider(house.hour, 8.0..=20.0)
                    .step(0.25)
                    .on_change(Message::Hour)
                    .name("The hour")
                    .grow(1.0),
                text("20:00").caption().secondary(),
            ))
            .spacing(12.0)
            .padding((16.0, 8.0)),
        ))
        .spacing(0.0),
    )
    .size(1366.0, 768.0)
}

fn main() -> Result<(), Fault> {
    let mut house = House::new();
    // What a picture of the program is taken with: the hour, and a lens.
    for said in std::env::args().skip(1) {
        match said.parse::<f64>() {
            Ok(hour) => house.hour = hour,
            Err(_) if said == "money" => house.lens = Lens::Money,
            Err(_) => house.near = house.rooms.iter().position(|room| room.name == said),
        }
    }
    run(house, view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};
    use pamba_windows::view::SceneView;

    use super::{House, Lens, Message, Program as _, view};

    #[test]
    fn people_stand_where_the_hour_has_them_and_a_room_says_more_the_larger_it_stands()
    -> Result<(), Missed> {
        let mut house = Tester::new(House::new(), view);
        // Before it is told its room it says each room's name alone.
        assert!(house.says("GARDEN ROOM") && !house.says("4 here"));
        house.stand_in(
            "The house",
            SceneView {
                size: (1366.0, 600.0),
                unit: 60.0,
                letters: 1.0,
            },
        )?;
        assert!(house.says("4 here"));
        // Near the garden room, each of them is named.
        house.press("Garden room")?;
        assert!(house.says("Lulu · Mosi · Neema · Pili"));
        // At half past eleven Hamisi is in Room 2 with Rama, and nobody has waited longest.
        house.slide("The hour", 11.5)?;
        assert_eq!(house.program().within(5), ["Asha", "Rama", "Hamisi"]);
        assert!(house.program().longest().is_none());
        assert_eq!(house.problems(), []);
        Ok(())
    }

    #[test]
    fn the_lens_of_money_lays_what_each_room_took_over_the_same_place() {
        let mut house = House::new();
        let _ = house.update(Message::Viewed(SceneView {
            size: (1366.0, 600.0),
            unit: 60.0,
            letters: 1.0,
        }));
        let _ = house.update(Message::Lens(Lens::Money));
        let outline = pamba_windows::Outline::of(&view(&house));
        assert!(outline.to_string().contains("KES 9600"));
    }
}
