//! A counter of goods chosen by a quick hand, two hundred times a day.
//!
//! Each thing to sell stands on the counter as a pile as high as what is left of it, so that
//! what runs low is seen before a figure is read. A press on a pile puts one on the slip. The
//! pile goes down by one, what is on the slip stands in a light, and how many of it are on
//! the slip stands on the pile. A thing that has run out stands pale and takes no press. The
//! slip beside the counter counts up, takes one back, and takes the payment.
//!
//! By keys: Tab comes to the counter's goods, the arrows go from one to the next as they
//! stand, and Enter puts one on the slip. Typed in the field, a name lights the goods it finds
//! and Enter takes the first.

// On Windows, no console window opens beside the program's own.
#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Align, Angle, Camera, Color, Element as _, Paint, SceneView, Severity, Solid, TextStyle,
    ThemeColor, View, badge, block, button, column, cylinder, divider, each, figure, group, lamp,
    notice, row, scene, scroll, spacer, text, text_field,
};
use pamba_windows::{Fault, Program, Window, run};

/// How far one good stands from the next across the counter and from back to front, in the
/// scene's units, and how many stand in a row.
const ACROSS: f64 = 2.3;
const DEEP: f64 = 2.9;
const IN_A_ROW: usize = 6;
/// How high a pile stands when the shelf is full of it.
const FULL: f64 = 0.9;

// The counter's own materials, each said for her light colours and for her dark ones.
const COUNTER: Paint = Paint::colors(Color::hex(0xD9_D4_CA), Color::hex(0x1E_1F_23));
const TILE: Paint = Paint::colors(Color::hex(0xEE_EA_E3), Color::hex(0x2C_2E_34));

/// What a thing to sell is packed as, which is how its pile is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Packed {
    Box,
    Tin,
    Bottle,
    Sack,
}

#[derive(Clone, Debug, PartialEq)]
struct Good {
    name: &'static str,
    /// What one costs, in shillings.
    price: u32,
    /// How many the shelf holds when it is full, and how many are left.
    holds: u32,
    left: u32,
    packed: Packed,
    paint: Paint,
}

#[derive(Default)]
struct Shop {
    goods: Vec<Good>,
    /// What is on the slip: which good, and how many of it, in the order they were first
    /// taken.
    slip: Vec<(usize, u32)>,
    find: String,
    /// What the last payment came to.
    taken: Option<u32>,
    seen: Option<SceneView>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// One more of a good on the slip.
    Add(usize),
    /// One of a good back on its shelf.
    Back(usize),
    Find(String),
    /// Enter in the field: the first good found goes on the slip.
    First,
    Pay,
    Viewed(SceneView),
}

impl Shop {
    fn new() -> Self {
        let day = |digits| Paint::colors(Color::hex(digits), Color::hex(digits));
        let good = |name, price, holds, left, packed, paint| Good {
            name,
            price,
            holds,
            left,
            packed,
            paint: day(paint),
        };
        Self {
            goods: vec![
                good("Sugar 2 kg", 340, 24, 19, Packed::Sack, 0xE9_E2_D0),
                good("Rice 5 kg", 890, 16, 4, Packed::Sack, 0xD8_C7_A0),
                good("Wheat flour", 210, 30, 26, Packed::Sack, 0xF0_EA_DC),
                good("Maize flour", 180, 30, 11, Packed::Sack, 0xE6_C9_6A),
                good("Cooking oil 1 l", 420, 20, 20, Packed::Bottle, 0xE0_A9_1E),
                good("Milk 500 ml", 65, 48, 31, Packed::Box, 0x5B_8F_D6),
                good("Tea leaves", 150, 36, 2, Packed::Box, 0x3F_7D_4E),
                good("Coffee", 480, 18, 9, Packed::Tin, 0x6B_42_26),
                good("Salt", 40, 40, 37, Packed::Box, 0x9A_A4_B2),
                good("Tomato paste", 55, 60, 44, Packed::Tin, 0xC6_3B_2B),
                good("Beans tin", 120, 36, 0, Packed::Tin, 0x8E_5A_3C),
                good("Soap bar", 70, 50, 23, Packed::Box, 0x7A_C6_B5),
                good("Candles", 30, 80, 61, Packed::Box, 0xE9_E4_D2),
                good("Matches", 10, 100, 88, Packed::Box, 0xD9_4F_3A),
                good("Soda 500 ml", 80, 48, 17, Packed::Bottle, 0x2D_2A_26),
                good("Water 1 l", 50, 60, 52, Packed::Bottle, 0x9C_D3_F0),
                good("Bread", 60, 20, 6, Packed::Box, 0xC9_8B_4B),
                good("Eggs tray", 450, 12, 5, Packed::Box, 0xE7_D7_B8),
            ],
            ..Self::default()
        }
    }

    /// How many of a good are on the slip.
    fn on_slip(&self, good: usize) -> u32 {
        self.slip
            .iter()
            .find(|(held, _)| *held == good)
            .map_or(0, |(_, count)| *count)
    }

    fn total(&self) -> u32 {
        self.slip
            .iter()
            .filter_map(|(good, count)| Some(self.goods.get(*good)?.price * count))
            .sum()
    }

    /// Whether the field's words find a good: every good where nothing is typed.
    fn finds(&self, good: &Good) -> bool {
        let sought = self.find.trim().to_lowercase();
        sought.is_empty() || good.name.to_lowercase().contains(&sought)
    }

    /// The goods the field's words find, where anything is typed.
    fn found(&self) -> impl Iterator<Item = usize> {
        let typed = !self.find.trim().is_empty();
        self.goods
            .iter()
            .enumerate()
            .filter(move |(_, good)| typed && self.finds(good))
            .map(|(at, _)| at)
    }

    fn add(&mut self, at: usize) {
        let Some(good) = self.goods.get_mut(at).filter(|good| good.left > 0) else {
            return;
        };
        good.left -= 1;
        self.taken = None;
        match self.slip.iter_mut().find(|(held, _)| *held == at) {
            Some((_, count)) => *count += 1,
            None => self.slip.push((at, 1)),
        }
    }
}

impl Program for Shop {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Add(at) => self.add(at),
            Message::Back(at) => {
                if let Some((_, count)) = self.slip.iter_mut().find(|(held, _)| *held == at) {
                    *count -= 1;
                    if let Some(good) = self.goods.get_mut(at) {
                        good.left += 1;
                    }
                }
                self.slip.retain(|(_, count)| *count > 0);
            }
            Message::Find(typed) => self.find = typed,
            Message::First => {
                let first = self.found().next();
                if let Some(first) = first {
                    self.add(first);
                    self.find.clear();
                }
            }
            Message::Pay => {
                self.taken = Some(self.total());
                self.slip.clear();
            }
            Message::Viewed(seen) => self.seen = Some(seen),
        }
        Vec::new()
    }
}

/// Where the good at `at` stands on the counter: so far to the right, and so far towards her.
fn stands(at: usize, many: usize) -> (f64, f64) {
    let rows = many.div_ceil(IN_A_ROW);
    let (column, line) = (at % IN_A_ROW, at / IN_A_ROW);
    #[allow(
        clippy::cast_precision_loss,
        reason = "a counter holds a few rows of a few goods"
    )]
    let middle = |of: usize, among: usize| of as f64 - (among as f64 - 1.0) / 2.0;
    (middle(column, IN_A_ROW) * ACROSS, middle(line, rows) * DEEP)
}

/// A good's pile: as high as what is left of it, drawn as it is packed. One that has run out
/// stands pale, a quarter of its full height, so that its place is still seen.
fn pile(good: &Good) -> Solid<Message> {
    let share = f64::from(good.left) / f64::from(good.holds.max(1));
    let high = if good.left == 0 {
        FULL * 0.25
    } else {
        (FULL * share).max(0.12)
    };
    let body = match good.packed {
        Packed::Box => block(1.0, high, 0.8),
        Packed::Sack => block(1.2, high, 0.9),
        Packed::Tin => cylinder(0.5, high),
        Packed::Bottle => cylinder(0.36, high),
    };
    body.paint(good.paint.clone())
        .seen_through(if good.left == 0 { 0.22 } else { 1.0 })
        .place(0.0, high / 2.0, -0.2)
}

/// One good where it stands: its tile, its pile, and the press of both.
fn stood(shop: &Shop, at: usize, good: &Good) -> View<Message> {
    let (right, towards) = stands(at, shop.goods.len());
    let chosen = shop.on_slip(at);
    let whole = group((
        block(ACROSS - 0.3, 0.06, DEEP - 0.3)
            .paint(TILE)
            .floor()
            .place(0.0, 0.0, 0.0),
        pile(good),
    ))
    .name(good.name)
    .description(format!(
        "{} shillings, {} left{}",
        good.price,
        good.left,
        if chosen > 0 {
            format!(", {chosen} on the slip")
        } else {
            String::new()
        }
    ))
    .place(right, 0.0, towards)
    .key(good.name);
    // What has run out takes no press: nothing is sold that is not there.
    if good.left > 0 {
        whole.on_press(Message::Add(at)).into()
    } else {
        whole.into()
    }
}

/// What is written before a good: its name and its price, how many are left where few are,
/// and how many are on the slip.
fn face(shop: &Shop, at: usize, good: &Good) -> View<Message> {
    let (right, towards) = stands(at, shop.goods.len());
    let chosen = shop.on_slip(at);
    let low = good.left > 0 && good.left * 4 <= good.holds;
    column((
        row((
            text(good.name).caption().strong(),
            (chosen > 0).then(|| badge(chosen)),
        ))
        .spacing(6.0),
        row((
            text(format!("{}", good.price)).caption().secondary(),
            if good.left == 0 {
                Some(text("none left").caption().paint(ThemeColor::Critical))
            } else if low {
                Some(
                    text(format!("{} left", good.left))
                        .caption()
                        .paint(ThemeColor::Caution),
                )
            } else {
                None
            },
        ))
        .spacing(6.0),
    ))
    .spacing(0.0)
    .place(right, 0.0, towards + DEEP / 2.0 - 0.42)
    .key(format!("{} said", good.name))
    .into()
}

/// The slip: what she has taken, one line a good, what it comes to, and the payment.
fn slip(shop: &Shop) -> View<Message> {
    let lines = shop.slip.iter().filter_map(|(at, count)| {
        let good = shop.goods.get(*at)?;
        Some(
            row((
                text(format!("{count} ×")).strong().width(36.0),
                text(good.name),
                spacer(),
                text(format!("{}", good.price * count)).secondary(),
                button("−")
                    .subtle()
                    .on_press(Message::Back(*at))
                    .name(format!("One {} back", good.name)),
            ))
            .spacing(8.0)
            .key(good.name),
        )
    });
    let total = f64::from(shop.total());
    column((
        text("The slip").style(TextStyle::Subtitle),
        shop.taken.map(|taken| {
            notice(
                Severity::Success,
                "Paid",
                format!("{taken} shillings taken"),
            )
        }),
        scroll(column(each(lines)).spacing(6.0)).grow(1.0),
        divider(),
        row((
            text("To pay").secondary(),
            spacer(),
            figure(total, |total| format!("{total:.0}")).style(TextStyle::Title),
        )),
        button("Take payment")
            .accent()
            .on_press_if(!shop.slip.is_empty(), Message::Pay),
    ))
    .spacing(12.0)
    .padding(20.0)
    .width(340.0)
    .align_y(Align::Fill)
    .into()
}

fn view(shop: &Shop) -> Window<Message> {
    let found: Vec<usize> = shop.found().collect();
    let goods = shop.goods.iter().enumerate();
    // What is on the slip stands in a light, the stronger the more of it; what the field
    // finds stands in a light of its own.
    let lights = goods.clone().filter_map(|(at, good)| {
        let (right, towards) = stands(at, shop.goods.len());
        let chosen = shop.on_slip(at);
        let sought = found.contains(&at);
        (chosen > 0 || sought).then(|| {
            lamp(ACROSS, DEEP)
                .paint(if sought {
                    ThemeColor::Caution
                } else {
                    ThemeColor::Accent
                })
                .strength((0.45 + 0.15 * f64::from(chosen)).min(1.0))
                .place(right, 0.0, towards)
                .key(format!("{} lit", good.name))
        })
    });
    let counter = scene((
        each(lights),
        each(goods.clone().map(|(at, good)| stood(shop, at, good))),
        each(goods.map(|(at, good)| face(shop, at, good))),
    ))
    .ground(COUNTER)
    .camera(Camera::FIRST.turned(Angle::ZERO))
    // Laid out like cards: each good is where it is and as large as the next, wherever it
    // stands, and its pile is still seen to be high or low.
    .oblique(0.62)
    // A quick hand never moves the counter by mistake.
    .still()
    .on_view(Message::Viewed)
    .name("The counter");
    Window::new(
        "Sell",
        column((
            row((
                text("The counter").style(TextStyle::Subtitle),
                text_field(&shop.find)
                    .placeholder("Find a thing")
                    .on_change(Message::Find)
                    .on_submit(Message::First)
                    .name("Find a thing")
                    .width(240.0),
                spacer(),
                text("Press a thing to put one on the slip.")
                    .caption()
                    .secondary(),
            ))
            .spacing(12.0)
            .padding((20.0, 12.0)),
            row((counter.grow(1.0), slip(shop))).spacing(0.0).grow(1.0),
        ))
        .spacing(0.0),
    )
    .size(1400.0, 800.0)
}

fn main() -> Result<(), Fault> {
    run(Shop::new(), view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Message, Program as _, Shop, view};

    #[test]
    fn a_press_puts_one_on_the_slip_and_takes_one_from_its_pile() -> Result<(), Missed> {
        let mut shop = Tester::new(Shop::new(), view);
        shop.press("Sugar 2 kg")?;
        shop.press("Sugar 2 kg")?;
        shop.press("Salt")?;
        assert_eq!(shop.program().goods[0].left, 17);
        assert_eq!(shop.program().total(), 2 * 340 + 40);
        assert!(shop.says("2 ×"));
        shop.press("One Sugar 2 kg back")?;
        assert_eq!(shop.program().goods[0].left, 18);
        shop.press("Take payment")?;
        assert!(shop.says("380 shillings taken"));
        assert_eq!(shop.problems(), []);
        Ok(())
    }

    #[test]
    fn what_has_run_out_takes_no_press_and_nothing_is_sold_below_nothing() {
        let mut shop = Tester::new(Shop::new(), view);
        assert!(shop.press("Beans tin").is_err());
        let mut shop = Shop::new();
        for _ in 0..10 {
            let _ = shop.update(Message::Add(6));
        }
        assert_eq!(shop.goods[6].left, 0);
        assert_eq!(shop.on_slip(6), 2);
    }

    #[test]
    fn enter_in_the_field_takes_the_first_thing_found() -> Result<(), Missed> {
        let mut shop = Tester::new(Shop::new(), view);
        shop.type_into("Find a thing", "coff")?;
        shop.enter()?;
        assert_eq!(shop.program().on_slip(7), 1);
        assert_eq!(shop.program().find, "");
        Ok(())
    }
}
