//! An evening's orders in a kitchen, read from two metres with both hands full: a rail of up to
//! forty tickets, oldest first. Each says how long it has waited against what was promised,
//! every plate on it in full, and how far it has got; what a guest asked that differs from the
//! usual stands under its plate in capitals, since that is what a kitchen misses. Over the
//! rail stands how many of each dish are still to make, which is what goes on the fire. A
//! plate is pressed where it stands when it is up. A guest sends one back, and one field of
//! one plate changes: that ticket comes forward over its neighbours with a light beneath it,
//! the plate says why, its figures run to where they now are, and nothing else moves. A
//! ticket whose last plate is up leaves the rail, and the ones after it are seen to close up.
//! The rings and the minutes go on by themselves: nothing is drawn again for them.
//!
//! The evening goes on by itself here, the cook's own hand included, as it does where orders
//! come from the floor: every two seconds something may happen. Started with `still`,
//! nothing does.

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
    dish: &'static str,
    /// What the guest asked of it that differs from the usual.
    asked: Option<&'static str>,
    up: bool,
    /// Why it came back, where it did.
    back: Option<&'static str>,
}

#[derive(Clone, Debug)]
struct Order {
    number: u32,
    table: u32,
    sent: SystemTime,
    plates: Vec<Plate>,
}

impl Order {
    fn up(&self) -> u32 {
        u32::try_from(self.plates.iter().filter(|plate| plate.up).count()).unwrap_or(0)
    }

    /// Whether a plate of it has come back and is not up again.
    fn came_back(&self) -> bool {
        self.plates.iter().any(|plate| plate.back.is_some())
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
    /// A guest has sent that plate of the order back.
    Back {
        order: u32,
        plate: usize,
        why: &'static str,
    },
    /// The evening has gone on, and it is this time.
    Turn(SystemTime),
}

#[derive(Debug, PartialEq)]
enum Effect {
    /// The evening goes on after a while.
    Wait,
    Window(Request),
}

/// What the kitchen makes, each with what a guest may ask of it.
const DISHES: [(&str, Option<&str>); 14] = [
    ("Ribeye", None),
    ("Ribeye", Some("well done")),
    ("Chips", None),
    ("Tilapia, whole", None),
    ("Sukuma wiki", None),
    ("Chapati", None),
    ("Beans in coconut", None),
    ("Pilau", None),
    ("Kachumbari", Some("no chilli")),
    ("Burger", None),
    ("Burger", Some("no onion")),
    ("Beef ribs", None),
    ("Beef ribs", Some("sauce apart")),
    ("Ugali", None),
];

impl Kitchen {
    /// The next of the evening's chances: a number from 0 to 99.
    fn draw(&mut self) -> u32 {
        self.chance = self.chance.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.chance >> 16) % 100
    }

    /// An order as the floor sends it at `sent`: two to four plates.
    fn order(&mut self, sent: SystemTime) -> Order {
        let number = self.next;
        self.next += 1;
        let plates = (0..2 + self.draw() % 3)
            .map(|_| {
                let (dish, asked) = DISHES
                    .get(self.draw() as usize % DISHES.len())
                    .copied()
                    .unwrap_or_default();
                Plate {
                    dish,
                    asked,
                    up: false,
                    back: None,
                }
            })
            .collect();
        Order {
            number,
            table: 1 + self.draw() % 30,
            sent,
            plates,
        }
    }

    /// Puts that plate up. Where its ticket has left the rail with it, where on the rail it
    /// stood.
    fn put_up(&mut self, order: u32, plate: usize) -> Option<usize> {
        let at = self.orders.iter().position(|held| held.number == order)?;
        let held = self.orders.get_mut(at)?;
        if let Some(plate) = held.plates.get_mut(plate) {
            plate.up = true;
            plate.back = None;
        }
        if held.plates.iter().any(|plate| !plate.up) {
            return None;
        }
        self.orders.remove(at);
        Some(at)
    }

    /// The cook's own hand: the next plate of the oldest ticket goes up.
    fn cooks(&mut self) {
        let next = self.orders.first().and_then(|order| {
            let plate = order.plates.iter().position(|plate| !plate.up)?;
            Some((order.number, plate))
        });
        if let Some((order, plate)) = next {
            self.put_up(order, plate);
        }
    }

    /// A plate that is up, of some order, comes back.
    fn comes_back(&mut self) -> Vec<Effect> {
        let up: Vec<(u32, usize)> = self
            .orders
            .iter()
            .filter(|order| !order.came_back())
            .filter_map(|order| {
                let plate = order.plates.iter().rposition(|plate| plate.up)?;
                Some((order.number, plate))
            })
            .collect();
        let chosen = self.draw() as usize;
        match up.get(chosen % up.len().max(1)) {
            Some((order, plate)) => self.update(Message::Back {
                order: *order,
                plate: *plate,
                why: "it came rare",
            }),
            None => Vec::new(),
        }
    }

    /// How many of each dish are still to make, the most first: what goes on the fire.
    fn to_make(&self) -> Vec<(&'static str, u32)> {
        let mut dishes: Vec<(&'static str, u32)> = Vec::new();
        for plate in self.orders.iter().flat_map(|order| &order.plates) {
            if plate.up {
                continue;
            }
            match dishes.iter_mut().find(|(dish, _)| *dish == plate.dish) {
                Some((_, many)) => *many += 1,
                None => dishes.push((plate.dish, 1)),
            }
        }
        dishes.sort_by(|one, other| other.1.cmp(&one.1).then(one.0.cmp(other.0)));
        dishes
    }
}

impl Program for Kitchen {
    type Message = Message;
    type Effect = Effect;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Up { order, plate } => {
                // Where every plate is up the ticket leaves the rail, and the keyboard goes to
                // the one that comes into its place.
                let Some(at) = self.put_up(order, plate) else {
                    return Vec::new();
                };
                let next = self.orders.get(at).or(self.orders.last());
                next.map(|order| Effect::Window(focus((order.number, 0_usize))))
                    .into_iter()
                    .collect()
            }
            Message::Back { order, plate, why } => {
                let Some(held) = self.orders.iter_mut().find(|held| held.number == order) else {
                    return Vec::new();
                };
                let table = held.table;
                let Some(came) = held.plates.get_mut(plate) else {
                    return Vec::new();
                };
                came.up = false;
                came.back = Some(why);
                vec![Effect::Window(announce(format!(
                    "Table {table}: the {} came back, {why}",
                    came.dish.to_lowercase()
                )))]
            }
            Message::Turn(now) => {
                let mut asked = match self.draw() {
                    0..30 if self.orders.len() < RAIL => {
                        let order = self.order(now);
                        self.orders.push(order);
                        Vec::new()
                    }
                    30..33 => self.comes_back(),
                    33..90 => {
                        self.cooks();
                        Vec::new()
                    }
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
/// How many of a dish are still to make.
const TALLY: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(2.0)
    .padding_xy(9.0, 3.0);

/// One plate of an order, pressed when it is up: its dish, what was asked of it that differs
/// from the usual, and why it came back where it did.
fn plate(order: &Order, at: usize, plate: &Plate) -> View<Message> {
    let sign = if plate.up {
        icon(Sign::DONE).size(14.0).paint(ThemeColor::Success)
    } else if plate.back.is_some() {
        icon(Sign::WARNING).size(14.0).paint(ThemeColor::Caution)
    } else {
        icon(Sign::FORWARD)
            .size(14.0)
            .paint(ThemeColor::TextTertiary)
    };
    let dish = if plate.up {
        text(plate.dish).paint(ThemeColor::TextTertiary)
    } else {
        text(plate.dish).strong()
    };
    // In capitals as well as in colour: it reads as an instruction under any theme.
    let asked = plate.asked.map(|asked| {
        text(asked.to_uppercase())
            .caption()
            .strong()
            .paint(if plate.up {
                ThemeColor::TextTertiary
            } else {
                ThemeColor::Caution
            })
    });
    let back = plate
        .back
        .map(|why| text(format!("Came back: {why}")).caption().strong());
    let said = [
        Some(plate.dish.to_owned()),
        plate.asked.map(str::to_owned),
        Some(format!("table {}", order.table)),
        plate.up.then(|| "up".to_owned()),
        plate.back.map(|why| format!("came back, {why}")),
    ];
    button(
        row((
            sign.align_y(Align::Start).margin((0.0, 3.0)),
            column((dish, asked, back)).spacing(0.0).grow(1.0),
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
            plate: at,
            why: "it came rare",
        },
    )
    .name(said.into_iter().flatten().collect::<Vec<_>>().join(", "))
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
        if order.came_back() { BACK } else { TICKET },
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
        ))
        .spacing(8.0),
    )
    .width(216.0)
    .align_y(Align::Start)
    .key(order.number)
    .into()
}

/// How many of each dish are still to make, the most first.
fn tallies(kitchen: &Kitchen) -> View<Message> {
    let dishes = kitchen.to_make().into_iter().map(|(dish, many)| {
        surface(
            TALLY,
            row((
                figure(many, |many| format!("{many:.0}")).strong(),
                text(dish).caption(),
            ))
            .spacing(6.0)
            .align(Align::Center),
        )
        .key(dish)
    });
    row((
        text("TO MAKE").caption().strong().secondary(),
        row(each(dishes)).wrap().spacing(6.0).grow(1.0),
    ))
    .spacing(12.0)
    .align(Align::Center)
    .padding((20.0, 0.0))
    .name("Still to make, by dish")
    .into()
}

fn view(kitchen: &Kitchen) -> Window<Message> {
    let back = kitchen
        .orders
        .iter()
        .filter(|order| order.came_back())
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
            tallies(kitchen),
            scroll(
                row(each(kitchen.orders.iter().map(ticket)))
                    .wrap()
                    .spacing(14.0)
                    .padding((24.0, 16.0, 24.0, 24.0)),
            )
            .grow(1.0),
        ))
        .spacing(8.0)
        .padding((0.0, 14.0, 0.0, 0.0)),
    )
    .size(1480.0, 900.0)
}

/// The rail as an evening has left it by `now`: forty orders, the two oldest sent more than a
/// quarter of an hour ago.
fn evening(now: SystemTime) -> Kitchen {
    let mut kitchen = Kitchen {
        orders: Vec::new(),
        next: 1,
        chance: 7,
    };
    for at in 0..RAIL {
        let ago = if at < 2 {
            1020 - 60 * at as u64
        } else {
            840 - 21 * at as u64
        };
        let mut order = kitchen.order(now - Duration::from_secs(ago));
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
    fn a_plate_that_comes_back_says_which_and_why_and_the_last_plate_up_ends_the_ticket()
    -> Result<(), Missed> {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let mut kitchen = kitchen(noon).test();
        kitchen.set_time(noon);
        let first = kitchen.program().orders[0].clone();
        assert!(kitchen.says("40 orders") && first.up() > 0);
        let dish = first.plates[0].dish;
        kitchen.tell(Message::Back {
            order: first.number,
            plate: 0,
            why: "it came rare",
        })?;
        assert_eq!(
            kitchen.announced(),
            [format!(
                "Table {}: the {} came back, it came rare",
                first.table,
                dish.to_lowercase()
            )]
        );
        assert!(kitchen.says("Came back: it came rare") && kitchen.says("1 came back"));
        // The plate itself says that it came back, to whoever hears the window.
        let said = kitchen.stands();
        assert!(
            said.contains(&format!("table {}, came back, it came rare", first.table)),
            "{said}"
        );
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
    fn what_is_still_to_make_is_counted_by_dish_whatever_was_asked_of_it() {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let kitchen = evening(noon);
        let to_make = kitchen.to_make();
        let counted: u32 = to_make.iter().map(|(_, many)| many).sum();
        let waiting = kitchen
            .orders
            .iter()
            .flat_map(|order| &order.plates)
            .filter(|plate| !plate.up)
            .count();
        assert_eq!(counted as usize, waiting);
        // A burger with no onion is a burger on the fire: one line for the dish.
        assert_eq!(
            to_make.iter().filter(|(dish, _)| *dish == "Burger").count(),
            1
        );
        // The most first.
        assert!(to_make.windows(2).all(|pair| pair[0].1 >= pair[1].1));
    }

    #[test]
    fn the_evening_goes_on_by_what_it_is_told_and_asks_to_be_told_again() {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let mut kitchen = evening(noon);
        let first = kitchen.orders[0].number;
        for turn in 0..200 {
            let asked = kitchen.update(Message::Turn(noon + Duration::from_secs(2 * turn)));
            assert_eq!(asked.last(), Some(&Effect::Wait));
        }
        // The cook has worked the oldest tickets off, and others have come.
        assert!(kitchen.orders.iter().all(|order| order.number != first));
        assert!(kitchen.orders.len() <= 40 && kitchen.next > 41);
    }
}
