//! An evening's orders in a kitchen: forty tickets, each with how long it has waited against
//! what was promised, how far it has got, and what it is for. A guest sends a plate back, and
//! one field of one order changes: that ticket comes forward over its neighbours with a light
//! beneath it, its figures run to where they now are, and nothing else moves. The rings and the
//! minutes go on by themselves: nothing is drawn again for them.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::{Duration, SystemTime};

use pamba_windows::view::{
    Color, Element as _, Share, Shortcut, Surface, TextStyle, ThemeColor, Track, View, button,
    column, dial, each, elapsed, figure, grid, level, row, scroll, spacer, surface, text,
};
use pamba_windows::{Fault, Program, Request, Window, announce, app, focus};

/// How long an order may take from the moment it is sent.
const PROMISED: Duration = Duration::from_mins(15);

#[derive(Clone, Debug)]
struct Order {
    number: u32,
    table: u32,
    what: &'static str,
    sent: SystemTime,
    /// How many of its plates are up.
    up: u32,
    plates: u32,
    /// Why it came back, where it did.
    back: Option<&'static str>,
}

struct Kitchen {
    orders: Vec<Order>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// One more plate of the order is up.
    PlateUp(u32),
    /// A guest has sent a plate of the order back.
    SentBack(u32, &'static str),
}

impl Program for Kitchen {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            Message::PlateUp(number) => {
                let Some(at) = self.orders.iter().position(|order| order.number == number) else {
                    return Vec::new();
                };
                let Some(order) = self.orders.get_mut(at) else {
                    return Vec::new();
                };
                order.up += 1;
                order.back = None;
                if order.up < order.plates {
                    return Vec::new();
                }
                // Every plate is up: the ticket goes, and the keyboard to the one after it.
                self.orders.remove(at);
                let next = self.orders.get(at).or(self.orders.last());
                next.map(|order| focus(order.number)).into_iter().collect()
            }
            Message::SentBack(number, why) => {
                let Some(order) = self.orders.iter_mut().find(|order| order.number == number)
                else {
                    return Vec::new();
                };
                order.back = Some(why);
                order.up = order.up.saturating_sub(1);
                vec![announce(format!("Table {}: {why}", order.table))]
            }
        }
    }
}

const TICKET: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(4.0)
    .padding(10.0)
    .depth(2.0);
/// A ticket that has come back stands forward, over a light.
const BACK: Surface = TICKET.depth(24.0).lamp_color(Color::hex(0xF5_9E_0B), 18.0);

fn ticket(order: &Order) -> View<Message> {
    let waited = dial(
        Share::passed(order.sent, PROMISED),
        elapsed(order.sent, |waited| format!("{}", waited.as_secs() / 60)).strong(),
    )
    .paint(ThemeColor::Neutral)
    .once_full(ThemeColor::Critical)
    .name("Minutes waited of 15");
    let done = f64::from(order.up) / f64::from(order.plates);
    button(surface(
        if order.back.is_some() { BACK } else { TICKET },
        column((
            row((
                column((
                    text(format!("Table {}", order.table)).strong().one_line(),
                    text(order.what).caption().secondary().one_line(),
                ))
                .spacing(0.0)
                .grow(1.0),
                waited,
            ))
            .spacing(8.0),
            row((
                level(done).name("Plates up").grow(1.0),
                figure(order.up, {
                    let plates = order.plates;
                    move |up| format!("{up:.0} of {plates}")
                })
                .caption(),
            ))
            .spacing(8.0),
            // Said in words as well: what stands forward is also read.
            text(
                order
                    .back
                    .map_or("Grilling".to_owned(), |why| format!("Sent back: {why}")),
            )
            .caption()
            .paint(if order.back.is_some() {
                ThemeColor::Critical
            } else {
                ThemeColor::TextTertiary
            }),
        ))
        .spacing(6.0),
    ))
    .bare()
    .on_press(Message::PlateUp(order.number))
    .on_key(
        Shortcut::key('B'),
        Message::SentBack(order.number, "it came rare"),
    )
    .id(order.number)
    .key(order.number)
    .into()
}

fn view(kitchen: &Kitchen) -> Window<Message> {
    Window::new(
        "Kitchen",
        column((
            row((
                text("On the grill").style(TextStyle::Subtitle),
                figure(u32::try_from(kitchen.orders.len()).unwrap_or(0), |now| {
                    format!("{now:.0} orders")
                })
                .secondary(),
                spacer(),
                button("Table 14 sends a plate back")
                    .on_press(Message::SentBack(14, "it came rare")),
            ))
            .spacing(12.0),
            scroll(
                grid(
                    [Track::Fill(1.0); 8],
                    each(kitchen.orders.iter().map(ticket)),
                )
                .spacing(14.0, 14.0)
                .padding(20.0),
            )
            .grow(1.0),
        ))
        .spacing(4.0)
        .padding((16.0, 12.0)),
    )
    .size(1480.0, 860.0)
}

fn evening(now: SystemTime) -> Kitchen {
    const WHAT: [&str; 6] = [
        "2 ribeye, 1 chips",
        "Tilapia, greens",
        "3 chapati, beans",
        "Pilau, kachumbari",
        "1 burger, no onion",
        "Beef ribs, ugali",
    ];
    Kitchen {
        orders: (1..=40)
            .map(|number| Order {
                number,
                table: number,
                what: WHAT
                    .get(number as usize % WHAT.len())
                    .copied()
                    .unwrap_or_default(),
                sent: now - Duration::from_secs(u64::from(number * 53 % 1000)),
                up: number % 3,
                plates: 3 + number % 2,
                back: None,
            })
            .collect(),
    }
}

fn main() -> Result<(), Fault> {
    app(evening(SystemTime::now()), view).run()
}

#[cfg(test)]
mod tests {
    use super::{Duration, SystemTime, evening, view};
    use pamba_windows::test::{Missed, Tester};

    #[test]
    fn a_plate_sent_back_is_said_and_a_plate_put_up_again_ends_it() -> Result<(), Missed> {
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let mut kitchen = Tester::new(evening(noon), view);
        kitchen.set_time(noon + Duration::from_mins(2));
        kitchen.press("Table 14 sends a plate back")?;
        assert_eq!(kitchen.announced(), ["Table 14: it came rare"]);
        assert!(kitchen.says("Sent back: it came rare"));
        kitchen.press_id(14_u32)?;
        assert!(!kitchen.says("Sent back: it came rare"));
        assert_eq!(kitchen.problems(), []);
        Ok(())
    }
}
