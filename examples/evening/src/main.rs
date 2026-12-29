//! A dining room from noon to night. Nothing of the room is painted again as the hour goes:
//! the same floor, cloths and walls stand in the sun at noon and under their own lamps at
//! night, and only the light that falls on them changes. A table where people sit has a lamp
//! over it; a free one stands pale and bare, so that it is found at once; one that waits on
//! somebody has a ring round it that is brighter than white, and glows.
//!
//! Lengths are metres. She turns the room with a hand or with Ctrl and the arrows, and draws
//! near with the wheel.
//!
//! Started with `turns` and a number of seconds, the room turns by itself for so long, at
//! dusk, and the program then ends: with `PAMBA_SCENES_COST` naming a file in the environment,
//! that file then says what the pictures cost on this computer.
//!
//! ```text
//! set PAMBA_SCENES_COST=%TEMP%\evening.txt
//! evening turns 20
//! ```
//!
//! With `two` as its last word, the room is drawn a second time in a corner of the window, by
//! an eye that stands still above one table: one place seen from two eyes at once, each a scene
//! of its own with the same things in it. What a second eye costs is then in the same file.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Align, Angle, Camera, Color, Element as _, Light, View, ball, block, button, column, cone,
    cylinder, each, lamp, layers, ring, row, scene, spacer, text,
};
use pamba_windows::{App, Fault, Performer, Program, Request, Sender, Window, app, quit};

/// How high a table top stands.
const TOP: f64 = 0.76;

// The room's own materials, said once: what light falls on them is the hour's.
const GROUND: Color = Color::hex(0x77_73_6B);
const DECK: Color = Color::hex(0xB0_9A_7C);
const FLOOR: Color = Color::hex(0x94_8C_7F);
const WALL: Color = Color::hex(0xEC_E7_DD);
const WOOD: Color = Color::hex(0xA8_79_4C);
const SEAT: Color = Color::hex(0x6B_58_48);
const LINEN: Color = Color::hex(0xF7_F2_E7);
const BARE: Color = Color::hex(0xCF_D6_DE);
const STEEL: Color = Color::hex(0xB9_C0_C6);
const LEAF: Color = Color::hex(0x6F_8F_5C);
const PLATE: Color = Color::hex(0xFB_FA_F6);
/// What a lamp over a table gives: warm.
const WARM: Color = Color::hex(0xFF_C9_8A);
/// What says that a table waits on somebody.
const CALLS: Color = Color::hex(0xFF_B0_20);
/// Five near tints for whoever sits, none of them a colour that means something.
const GUESTS: [Color; 5] = [
    Color::hex(0xDD_D6_C9),
    Color::hex(0xD3_D8_DC),
    Color::hex(0xD9_CF_C4),
    Color::hex(0xCB_D2_CC),
    Color::hex(0xD8_D1_D6),
];

/// How long the room waits before it turns on where it turns by itself: a little less than a
/// turn takes, so that it is on its way all the time and never comes to rest.
const EVERY: std::time::Duration = std::time::Duration::from_millis(380);

struct Evening {
    /// How far the day has gone: nought at noon, one at night.
    dusk: f64,
    /// How far the room is turned from where it is first seen, in degrees.
    turned: f64,
    /// How many turns it still makes by itself.
    turns: u32,
    /// Whether the room is drawn a second time, by an eye above one table.
    two: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Hour(f64),
    /// The room turns on by itself.
    Turn,
}

#[derive(Debug, PartialEq)]
enum Effect {
    /// Wait, and then turn on.
    Wait,
    Window(Request),
}

impl Program for Evening {
    type Message = Message;
    type Effect = Effect;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Hour(dusk) => {
                self.dusk = dusk;
                Vec::new()
            }
            Message::Turn if self.turns == 0 => vec![Effect::Window(quit())],
            Message::Turn => {
                self.turns -= 1;
                self.turned += 30.0;
                vec![Effect::Wait]
            }
        }
    }
}

fn perform(effect: Effect, messages: &Sender<Message>) {
    match effect {
        Effect::Wait => messages.spawn(|| {
            std::thread::sleep(EVERY);
            Message::Turn
        }),
        Effect::Window(request) => request.perform(),
    }
}

/// One table: where it stands, how long it is, how many seats it has, how many of them are
/// taken, and whether it waits on somebody.
struct Table {
    at: (f64, f64),
    long: f64,
    seats: u32,
    guests: u32,
    waits: bool,
}

/// The tables of the room: four rows of six, of which some are taken and a few wait.
fn tables() -> Vec<Table> {
    let mut tables = Vec::new();
    for row in 0..4_u32 {
        for place in 0..6_u32 {
            let number = row * 6 + place;
            let long = if place % 3 == 2 { 2.4 } else { 1.3 };
            let seats = if long > 2.0 { 6 } else { 4 };
            // Two in three are taken, by between two guests and a full table.
            let guests = if number % 3 == 1 {
                0
            } else {
                2 + (number * 7) % (seats - 1)
            };
            tables.push(Table {
                at: (
                    -11.5 + f64::from(place) * 4.4 + if long > 2.0 { 0.5 } else { 0.0 },
                    -6.6 + f64::from(row) * 4.2,
                ),
                long,
                seats,
                guests,
                waits: guests > 0 && number % 5 == 2,
            });
        }
    }
    tables
}

/// Where each seat of `table` stands from the table's middle: along its two long sides.
fn seats(table: &Table) -> Vec<(f64, f64)> {
    let side = table.seats.div_ceil(2);
    (0..table.seats)
        .map(|seat| {
            let (along, near) = (seat % side, seat >= side);
            let across = (f64::from(along) + 0.5) / f64::from(side) * table.long - table.long / 2.0;
            (across, if near { 0.95 } else { -0.95 })
        })
        .collect()
}

fn table(number: usize, table: &Table, dusk: f64) -> Vec<View<Message>> {
    let (x, z) = table.at;
    let taken = table.guests > 0;
    let key = number * 100;
    let mut things: Vec<View<Message>> = vec![
        // A taken table wears its cloth; a free one is a pale bare top.
        block(table.long, 0.06, 1.0)
            .paint(if taken { LINEN } else { BARE })
            .place(x, TOP - 0.03, z)
            .name(format!("Table {}", number + 1))
            .key(key)
            .into(),
        block(table.long - 0.5, TOP - 0.06, 0.12)
            .paint(WOOD)
            .place(x, (TOP - 0.06) / 2.0, z)
            .key(key + 1)
            .into(),
    ];
    for (seat, (across, towards)) in (0_u32..).zip(seats(table)) {
        let seat_key = key + 10 + seat as usize * 4;
        things.push(
            block(0.42, 0.45, 0.42)
                .paint(SEAT)
                .place(x + across, 0.225, z + towards)
                .key(seat_key)
                .into(),
        );
        if seat < table.guests {
            let tint = GUESTS
                .get((seat as usize + number) % GUESTS.len())
                .copied()
                .unwrap_or(LINEN);
            things.push(
                cone(0.2, 0.62)
                    .paint(tint)
                    .place(x + across, 0.45 + 0.31, z + towards)
                    .key(seat_key + 1)
                    .into(),
            );
            things.push(
                ball(0.13)
                    .paint(tint)
                    .place(x + across, 1.16, z + towards)
                    .key(seat_key + 2)
                    .into(),
            );
            things.push(
                cylinder(0.13, 0.02)
                    .paint(PLATE)
                    .no_shade()
                    .place(x + across, TOP + 0.01, z + towards * 0.36)
                    .key(seat_key + 3)
                    .into(),
            );
        }
    }
    if taken {
        things.push(
            lamp(table.long + 5.0, 6.0)
                .paint(WARM)
                .strength(0.78)
                .place(x, 0.0, z)
                .key(key + 90)
                .into(),
        );
    }
    if table.waits {
        let about = table.long / 2.0 + 1.0;
        things.push(
            ring(about, about - 0.12, 0.02)
                .paint(CALLS)
                // By day what calls stands in exactly its colour; by night it is brighter
                // than white, and glows.
                .glows(1.0 + 1.4 * dusk)
                .no_shade()
                .place(x, 0.08, z)
                .key(key + 91)
                .into(),
        );
    }
    things
}

/// The room itself: its two floors, the walls about the inner one, a counter, and green
/// along the open side.
fn room() -> Vec<View<Message>> {
    let mut things: Vec<View<Message>> = vec![
        block(30.0, 0.12, 9.6)
            .paint(FLOOR)
            .floor()
            .place(0.0, 0.0, -4.6)
            .key("inside")
            .into(),
        block(30.0, 0.12, 9.2)
            .paint(DECK)
            .floor()
            .place(0.0, 0.0, 4.8)
            .key("deck")
            .into(),
        block(8.0, 1.05, 0.7)
            .paint(STEEL)
            .place(11.0, 0.525, -9.2)
            .key("counter")
            .into(),
        lamp(9.0, 5.0)
            .paint(Color::hex(0xDF_E9_FF))
            .strength(0.5)
            .place(11.0, 0.0, -8.6)
            .key("counter light")
            .into(),
    ];
    let walls = [
        (0.0, -9.5, 30.4, 0.24),
        (-15.1, -4.6, 0.24, 9.8),
        (15.1, -4.6, 0.24, 9.8),
        (-9.4, 0.18, 11.2, 0.24),
        (6.6, 0.18, 16.8, 0.24),
    ];
    for (number, (x, z, wide, deep)) in walls.into_iter().enumerate() {
        things.push(
            block(wide, 1.15, deep)
                .paint(WALL)
                .place(x, 0.575, z)
                .key(format!("wall {number}"))
                .into(),
        );
    }
    for planter in 0..9_u32 {
        let x = -13.2 + f64::from(planter) * 3.3;
        things.push(
            block(1.6, 0.4, 0.5)
                .paint(STEEL)
                .place(x, 0.2, 9.9)
                .key(format!("planter {planter}"))
                .into(),
        );
        for bush in 0..3_u32 {
            things.push(
                ball(0.3)
                    .paint(LEAF)
                    .place(x - 0.5 + f64::from(bush) * 0.5, 0.62, 9.9)
                    .key(format!("bush {planter} {bush}"))
                    .into(),
            );
        }
    }
    things
}

fn view(evening: &Evening) -> Window<Message> {
    let tables = tables();
    let things = || -> Vec<View<Message>> {
        tables
            .iter()
            .enumerate()
            .flat_map(|(number, one)| table(number, one, evening.dusk))
            .collect()
    };
    let light = Light::DAY.toward(&Light::NIGHT, evening.dusk);
    let place = scene((each(room()), each(things())))
        .camera(
            Camera::FIRST
                .turned(Angle::degrees(-24.0 + evening.turned))
                .tilted(Angle::degrees(46.0)),
        )
        .lens(Angle::degrees(26.0))
        .frames(
            (-15.5, 0.0, -10.0),
            (15.5, 1.2, 10.5),
            (24.0, 24.0, 24.0, 24.0),
        )
        .ground(GROUND)
        .light(light)
        .name("The dining room");
    // The same room a second time: an eye that stands still, nearly straight above the first
    // table, with no narrowing, so that what lies on the table is read. It is a scene of its
    // own, given the same things under the same keys, and is drawn in the same light.
    let above = evening.two.then(|| {
        let at = tables.first().map_or((0.0, 0.0), |table| table.at);
        scene((each(room()), each(things())))
            .camera(Camera::FIRST.tilted(Angle::degrees(82.0)))
            .lens(Angle::ZERO)
            .frames(
                (at.0 - 2.6, 0.0, at.1 - 1.6),
                (at.0 + 2.6, 1.2, at.1 + 1.6),
                (8.0, 8.0, 8.0, 8.0),
            )
            .ground(GROUND)
            .light(light)
            .name("One table, from above")
            .width(560.0)
            .height(300.0)
            .margin(16.0)
            .align_x(Align::End)
            .align_y(Align::Start)
    });
    let place = layers((place, above));
    let hour = |words: &str, dusk: f64| button(text(words)).on_press(Message::Hour(dusk));
    let head = row((
        text("The dining room").strong().size(20.0),
        spacer(),
        hour("Noon", 0.0),
        hour("Late afternoon", 0.45),
        hour("Dusk", 0.75),
        hour("Night", 1.0),
    ))
    .spacing(8.0)
    .padding(12.0);
    Window::new("Evening", column((head, place.grow(1.0))))
}

/// The program as it is run: begun at night; or, with `turns` seconds to turn by itself, at
/// dusk.
fn evening(turns: Option<u32>, two: bool) -> App<Evening, impl Performer<Evening>> {
    let begun = Evening {
        dusk: if turns.is_some() { 0.75 } else { 1.0 },
        turned: 0.0,
        turns: turns.unwrap_or(0),
        two,
    };
    app(begun, view)
        .perform(perform)
        .begin_with(if turns.is_some() {
            vec![Effect::Wait]
        } else {
            Vec::new()
        })
}

fn main() -> Result<(), Fault> {
    let two = std::env::args().next_back().as_deref() == Some("two");
    let mut given = std::env::args().skip(1);
    // So many seconds of turning are so many turns, each with its rest.
    let turns = (given.next().as_deref() == Some("turns")).then(|| {
        let seconds: f64 = given
            .next()
            .and_then(|said| said.parse().ok())
            .unwrap_or(20.0);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "some tens of turns, and never fewer than one"
        )]
        let turns = (seconds / EVERY.as_secs_f64()).clamp(1.0, 10_000.0) as u32;
        turns
    });
    evening(turns, two).run()
}
