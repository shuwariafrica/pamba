//! An evening's orders in a kitchen: a rail of up to forty tickets, oldest first, each with
//! how long it has waited against what was promised, every plate on it in full, and how far it
//! has got. A plate is pressed where it stands when it is up. A guest sends one back, and one
//! field of one order changes: that ticket comes forward over its neighbours with a light
//! beneath it, its figures run to where they now are, and nothing else moves. A ticket whose
//! last plate is up leaves the rail, and the ones after it are seen to close up. The rings and
//! the minutes go on by themselves: nothing is drawn again for them.
//!
//! The evening goes on by itself here, as it does where orders come from the floor: every two
//! seconds something may happen. Started with `still`, nothing does.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::{Duration, SystemTime};

use pamba_windows::view::{
    Align, Element as _, Share, Shortcut, Sign, Surface, TextStyle, ThemeColor, View, button,
    column, dial, divider, each, elapsed, figure, icon, level, row, scroll, spacer, surface, text,
};
use pamba_windows::{
    App, Fault, Performer, Program, Request, Sender, Window, announce, app, focus,
};

/// How long an order may take from the moment it is sent.
const PROMISED: Duration = Duration::from_mins(15);
/// How many tickets the rail holds.
const RAIL: usize = 40;
/// How long the evening waits before something may happen again.
const EVERY: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
struct Plate {
    what: &'static str,
    up: bool,
}

#[derive(Clone, Debug)]
struct Order {
    number: u32,
    table: u32,
    sent: SystemTime,
    plates: Vec<Plate>,
    /// Why a plate of it came back, where one did.
    back: Option<&'static str>,
}

impl Order {
    fn up(&self) -> u32 {
        u32::try_from(self.plates.iter().filter(|plate| plate.up).count()).unwrap_or(0)
    }
}

struct Kitchen {
    orders: Vec<Order>,
    /// The number the next order takes.
    next: u32,
    /// What the evening's chances are drawn from.
    chance: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// That plate of the order is up.
    Up { order: u32, plate: usize },
    /// A guest has sent a plate of the order back.
    Back { order: u32, why: &'static str },
    /// The evening has gone on, and it is this time.
    Turn(SystemTime),
}

#[derive(Debug, PartialEq)]
enum Effect {
    /// The evening goes on after a while.
    Wait,
    Window(Request),
}

const DISHES: [&str; 12] = [
    "Ribeye, medium",
    "Ribeye, well done",
    "Chips",
    "Tilapia, whole, fried",
    "Sukuma wiki",
    "Chapati",
    "Beans in coconut",
    "Pilau",
    "Kachumbari",
    "Burger, no onion",
    "Beef ribs, half rack",
    "Ugali",
];

impl Kitchen {
    /// The next of the evening's chances: a number from 0 to 99.
    fn draw(&mut self) -> u32 {
        self.chance = self.chance.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.chance >> 16) % 100
    }

    /// An order as the floor sends it at `now`: two to four plates.
    fn order(&mut self, sent: SystemTime) -> Order {
        let number = self.next;
        self.next += 1;
        let plates = (0..2 + self.draw() % 3)
            .map(|_| Plate {
                what: DISHES
                    .get(self.draw() as usize % DISHES.len())
                    .copied()
                    .unwrap_or_default(),
                up: false,
            })
            .collect();
        Order {
            number,
            table: 1 + self.draw() % 30,
            sent,
            plates,
            back: None,
        }
    }

    /// One plate of some order that has one up comes back.
    fn comes_back(&mut self) -> Vec<Effect> {
        let waiting: Vec<u32> = self
            .orders
            .iter()
            .filter(|order| order.back.is_none() && order.up() > 0)
            .map(|order| order.number)
            .collect();
        let chosen = self.draw() as usize;
        match waiting.get(chosen % waiting.len().max(1)) {
            Some(order) => self.update(Message::Back {
                order: *order,
                why: "it came rare",
            }),
            None => Vec::new(),
        }
    }
}

impl Program for Kitchen {
    type Message = Message;
    type Effect = Effect;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Up { order, plate } => {
                let Some(at) = self.orders.iter().position(|held| held.number == order) else {
                    return Vec::new();
                };
                let Some(held) = self.orders.get_mut(at) else {
                    return Vec::new();
                };
                if let Some(plate) = held.plates.get_mut(plate) {
                    plate.up = true;
                }
                held.back = None;
                if held.plates.iter().any(|plate| !plate.up) {
                    return Vec::new();
                }
                // Every plate is up: the ticket leaves the rail, and the keyboard goes to the
                // one that comes into its place.
                self.orders.remove(at);
                let next = self.orders.get(at).or(self.orders.last());
                next.map(|order| Effect::Window(focus((order.number, 0_usize))))
                    .into_iter()
                    .collect()
            }
            Message::Back { order, why } => {
                let Some(held) = self.orders.iter_mut().find(|held| held.number == order) else {
                    return Vec::new();
                };
                // The plate that went up last is to be made again.
                if let Some(plate) = held.plates.iter_mut().rev().find(|plate| plate.up) {
                    plate.up = false;
                }
                held.back = Some(why);
                vec![Effect::Window(announce(format!(
                    "Table {}: a plate came back, {why}",
                    held.table
                )))]
            }
            Message::Turn(now) => {
                let mut asked = match self.draw() {
                    0..35 if self.orders.len() < RAIL => {
                        let order = self.order(now);
                        self.orders.push(order);
                        Vec::new()
                    }
                    35..42 => self.comes_back(),
                    _ => Vec::new(),
                };
                asked.push(Effect::Wait);
                asked
            }
        }
    }
}

const TICKET: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(4.0)
    .padding(12.0)
    .depth(2.0);
/// A ticket that has a plate come back stands forward, over a light.
const BACK: Surface = TICKET.depth(24.0).lamp(ThemeColor::Caution, 18.0);

/// One plate of an order, pressed when it is up.
fn plate(order: &Order, at: usize, plate: &Plate) -> View<Message> {
    let sign = if plate.up {
        icon(Sign::DONE).size(14.0).paint(ThemeColor::Success)
    } else {
        icon(Sign::FORWARD)
            .size(14.0)
            .paint(ThemeColor::TextTertiary)
    };
    let words = if plate.up {
        text(plate.what).paint(ThemeColor::TextTertiary)
    } else {
        text(plate.what).strong()
    };
    button(
        row((
            sign.align_y(Align::Start).margin((0.0, 3.0)),
            words.grow(1.0),
        ))
        .spacing(8.0)
        .padding((4.0, 3.0)),
    )
    .bare()
    .on_press_if(
        !plate.up,
        Message::Up {
            order: order.number,
            plate: at,
        },
    )
    .on_key(
        Shortcut::key('B'),
        Message::Back {
            order: order.number,
            why: "it came rare",
        },
    )
    .name(format!(
        "{}, table {}{}",
        plate.what,
        order.table,
        if plate.up { ", up" } else { "" }
    ))
    .id((order.number, at))
    .into()
}

fn ticket(order: &Order) -> View<Message> {
    let waited = dial(
        Share::passed(order.sent, PROMISED),
        elapsed(order.sent, |waited| format!("{}", waited.as_secs() / 60)).strong(),
    )
    .paint(ThemeColor::Neutral)
    .once_full(ThemeColor::Critical)
    .width(40.0)
    .name(format!("Table {} has waited, minutes of 15", order.table));
    let (up, plates) = (
        order.up(),
        u32::try_from(order.plates.len()).unwrap_or(u32::MAX),
    );
    surface(
        if order.back.is_some() { BACK } else { TICKET },
        column((
            row((
                column((
                    text("TABLE").caption().secondary(),
                    text(order.table.to_string()).style(TextStyle::Title),
                ))
                .spacing(0.0),
                spacer(),
                waited,
            )),
            divider(),
            column(each(
                order
                    .plates
                    .iter()
                    .enumerate()
                    .map(|(at, held)| plate(order, at, held)),
            ))
            .spacing(0.0),
            row((
                level(f64::from(up) / f64::from(plates.max(1)))
                    .paint(ThemeColor::Success)
                    .name(format!("Plates up, table {}", order.table))
                    .grow(1.0),
                figure(up, move |up| format!("{up:.0} of {plates}"))
                    .caption()
                    .secondary(),
            ))
            .spacing(8.0),
            // Said in words as well: what stands forward is also read.
            order.back.map(|why| {
                row((
                    icon(Sign::WARNING).size(14.0).paint(ThemeColor::Caution),
                    text(format!("Came back: {why}")).caption().strong(),
                ))
                .spacing(6.0)
            }),
        ))
        .spacing(8.0),
    )
    .width(216.0)
    .align_y(Align::Start)
    .key(order.number)
    .into()
}

fn view(kitchen: &Kitchen) -> Window<Message> {
    let back = kitchen
        .orders
        .iter()
        .filter(|order| order.back.is_some())
        .count();
    Window::new(
        "Kitchen",
        column((
            row((
                text("On the rail").style(TextStyle::Subtitle),
                figure(u32::try_from(kitchen.orders.len()).unwrap_or(0), |now| {
                    format!("{now:.0} orders")
                })
                .secondary(),
                (back > 0).then(|| {
                    text(format!("{back} came back"))
                        .strong()
                        .paint(ThemeColor::Caution)
                }),
                spacer(),
                text("Press a plate when it is up").caption().secondary(),
            ))
            .spacing(12.0)
            .align(Align::Center)
            .padding((20.0, 0.0)),
            scroll(
                row(each(kitchen.orders.iter().map(ticket)))
                    .wrap()
                    .spacing(14.0)
                    .padding((24.0, 20.0, 24.0, 24.0)),
            )
            .grow(1.0),
        ))
        .spacing(4.0)
        .padding((0.0, 14.0, 0.0, 0.0)),
    )
    .size(1480.0, 900.0)
}

/// The rail as an evening has left it by `now`: forty orders, the oldest sent a little over a
/// quarter of an hour ago.
fn evening(now: SystemTime) -> Kitchen {
    let mut kitchen = Kitchen {
        orders: Vec::new(),
        next: 1,
        chance: 7,
    };
    for at in 0..RAIL {
        let ago = Duration::from_secs(1000 - 25 * at as u64);
        let mut order = kitchen.order(now - ago);
        // The older an order, the more of it is up; no order stands with every plate up.
        let plates = order.plates.len();
        let up = ((RAIL - at) * plates / RAIL).min(plates - 1);
        for plate in order.plates.iter_mut().take(up) {
            plate.up = true;
        }
        kitchen.orders.push(order);
    }
    kitchen
}

fn perform(effect: Effect, messages: &Sender<Message>) {
    match effect {
        Effect::Wait => messages.spawn(|| {
            std::thread::sleep(EVERY);
            Message::Turn(SystemTime::now())
        }),
        Effect::Window(request) => request.perform(),
    }
}

/// The program as it is run and as it is tested, begun at `now`.
fn kitchen(now: SystemTime) -> App<Kitchen, impl Performer<Kitchen>> {
    app(evening(now), view).perform(perform)
}

fn main() -> Result<(), Fault> {
    let goes_on = std::env::args().nth(1).as_deref() != Some("still");
    kitchen(SystemTime::now())
        .begin_with(if goes_on {
            vec![Effect::Wait]
        } else {
            Vec::new()
        })
        .run()
}

#[cfg(test)]
mod tests {
    use super::{Duration, Effect, Message, SystemTime, evening, kitchen};
    use pamba_windows::Program as _;
    use pamba_windows::test::Missed;

    #[test]
    fn a_plate_that_comes_back_is_said_and_made_again_and_the_last_plate_up_ends_the_ticket()
    -> Result<(), Missed> {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let mut kitchen = kitchen(noon).test();
        kitchen.set_time(noon);
        let first = kitchen.program().orders[0].clone();
        assert!(kitchen.says("40 orders") && first.up() > 0);
        kitchen.tell(Message::Back {
            order: first.number,
            why: "it came rare",
        })?;
        assert_eq!(
            kitchen.announced(),
            [format!(
                "Table {}: a plate came back, it came rare",
                first.table
            )]
        );
        assert!(kitchen.says("Came back: it came rare") && kitchen.says("1 came back"));
        // Each plate that is not up is pressed where it stands: the last one ends the ticket.
        for plate in 0..first.plates.len() {
            if !kitchen.program().orders[0].plates[plate].up {
                kitchen.press_id((first.number, plate))?;
            }
        }
        assert!(kitchen.says("39 orders") && !kitchen.says("Came back"));
        assert_eq!(kitchen.problems(), []);
        Ok(())
    }

    #[test]
    fn the_evening_goes_on_by_what_it_is_told_and_asks_to_be_told_again() {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let mut kitchen = evening(noon);
        kitchen.orders.truncate(30);
        for turn in 0..200 {
            let asked = kitchen.update(Message::Turn(noon + Duration::from_secs(2 * turn)));
            assert_eq!(asked.last(), Some(&Effect::Wait));
        }
        assert!(kitchen.orders.len() > 30 && kitchen.orders.len() <= 40);
        assert!(kitchen.orders.iter().any(|order| order.back.is_some()));
    }
}
