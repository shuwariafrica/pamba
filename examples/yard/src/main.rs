//! A yard of pallets, stacked up to four high in six rows of eight. She types an order and
//! the stacks that hold it stand in a light, its pallets in her accent. She presses a stack
//! and its top pallet is lifted over the others and set down on the dock.
//!
//! The yard is a plan: every stack is where it is and as large as the next. A stack is
//! pressed by its top alone, so a tall stack in front never takes the press meant for the low
//! one behind it.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{
    Color, Element as _, Motion, Paint, Scene, TextStyle, ThemeColor, View, block, column, each,
    lamp, row, scene, spacer, text, text_field,
};
use pamba_windows::{Fault, Program, Window, run};

/// How many stacks stand across the yard, and how many rows of them.
const ACROSS: usize = 8;
const ROWS: usize = 6;
/// How high one pallet is, with what stands on it.
const HIGH: f64 = 0.42;
/// How many pallets the dock holds.
const DOCK: usize = 6;

const GROUND: Paint = Paint::colors(Color::hex(0xD6_D2_C8), Color::hex(0x1E_1F_23));
const CONCRETE: Paint = Paint::colors(Color::hex(0xE6_E3_DC), Color::hex(0x2A_2C_31));
const WOOD: Paint = Paint::colors(Color::hex(0xC8_A2_6E), Color::hex(0x8A_6C_44));

#[derive(Clone, Debug, PartialEq)]
struct Pallet {
    /// What tells it from every other pallet.
    number: u32,
    /// The order it is for.
    order: u32,
}

struct Yard {
    /// Each stack from the ground up, row by row from the far row.
    stacks: Vec<Vec<Pallet>>,
    /// What has been set down on the dock, in the order it came.
    dock: Vec<Pallet>,
    /// What she has typed to find.
    find: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Find(String),
    /// The top pallet of a stack is taken to the dock.
    Take(usize),
}

impl Yard {
    /// The order she looks for, where what she typed is one.
    fn sought(&self) -> Option<u32> {
        self.find.trim().parse().ok()
    }
}

impl Program for Yard {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Find(typed) => self.find = typed,
            Message::Take(stack) => {
                if self.dock.len() < DOCK
                    && let Some(pallet) = self.stacks.get_mut(stack).and_then(Vec::pop)
                {
                    self.dock.push(pallet);
                }
            }
        }
        Vec::new()
    }
}

/// A count as a length: how many of something, as a number that is measured with.
fn count(of: usize) -> f64 {
    f64::from(u32::try_from(of).unwrap_or(u32::MAX))
}

/// Where a stack stands: to her right, and towards her.
fn stands(stack: usize) -> (f64, f64) {
    let (column, line) = (stack % ACROSS, stack / ACROSS);
    (
        (count(column) - (count(ACROSS) - 1.0) / 2.0) * 1.7 - 2.0,
        (count(line) - (count(ROWS) - 1.0) / 2.0) * 1.7,
    )
}

/// Where the pallet at a place on the dock stands.
fn docked(at: usize) -> (f64, f64) {
    (7.4, (count(at) - (count(DOCK) - 1.0) / 2.0) * 1.5)
}

/// One pallet where it stands, so high above the ground.
fn pallet(yard: &Yard, pallet: &Pallet, at: (f64, f64), level: usize) -> View<Message> {
    let sought = yard.sought() == Some(pallet.order);
    block(1.2, HIGH - 0.06, 1.2)
        .paint(if sought {
            Paint::from(ThemeColor::Accent)
        } else {
            WOOD
        })
        // Lifted over whatever stands between, and set down.
        .motion(Motion::travel(Duration::from_millis(620)).over(2.2))
        .place(at.0, count(level) * HIGH + (HIGH - 0.06) / 2.0, at.1)
        .key(u64::from(pallet.number))
        .into()
}

/// The yard as a place: its stacks, the dock, and the light on what she looks for.
fn place_of(yard: &Yard) -> Scene<Message> {
    let sought = yard.sought();
    let full = yard.dock.len() >= DOCK;
    // Every pallet of every stack, each told from the others by its own number, so that the
    // one taken is seen to go to the dock and no other moves.
    let stacked = yard.stacks.iter().enumerate().flat_map(|(stack, pallets)| {
        let at = stands(stack);
        pallets
            .iter()
            .enumerate()
            .map(move |(level, held)| pallet(yard, held, at, level))
    });
    // A stack to her hand: the room of its top pallet, of which nothing is drawn. It is
    // pressed by its top alone, and says what the stack holds.
    let rooms = yard
        .stacks
        .iter()
        .enumerate()
        .filter_map(|(stack, pallets)| {
            let held = pallets.last()?;
            let (at, many) = (stands(stack), pallets.len());
            let room = block(1.2, HIGH - 0.06, 1.2)
                .seen_through(0.0)
                .pressed_by_top()
                .name(format!(
                    "Stack {}, {many} high, order {} on top",
                    stack + 1,
                    held.order
                ))
                .place(
                    at.0,
                    count(many - 1) * HIGH + (HIGH - 0.06) / 2.0 + 0.01,
                    at.1,
                )
                .key(format!("stack {stack}"));
            Some(if full {
                room
            } else {
                room.on_press(Message::Take(stack))
            })
        });
    let lights = yard
        .stacks
        .iter()
        .enumerate()
        .filter_map(|(stack, pallets)| {
            let holds = pallets.iter().any(|held| Some(held.order) == sought);
            let at = stands(stack);
            holds.then(|| {
                lamp(2.6, 2.6)
                    .paint(ThemeColor::Accent)
                    .place(at.0, 0.0, at.1)
                    .key(format!("light {stack}"))
            })
        });
    let on_dock = yard
        .dock
        .iter()
        .enumerate()
        .map(|(at, held)| pallet(yard, held, docked(at), 0));
    let orders = yard.dock.iter().enumerate().map(|(at, held)| {
        let place = docked(at);
        text(held.order.to_string())
            .caption()
            .strong()
            .place(place.0, HIGH, place.1)
            .key(format!("order {}", held.number))
    });
    scene((
        block(14.6, 0.1, 11.0).paint(CONCRETE).floor().place(-2.0, 0.0, 0.0),
        block(2.2, 0.1, 9.6)
            .paint(ThemeColor::Card)
            .floor()
            .place(7.4, 0.02, 0.0)
            .name("The dock"),
        each(lights),
        each(stacked),
        each(rooms),
        each(on_dock),
        each(orders),
    ))
    // A plan, as a scene is that says no camera, drawn a little flatter than most: four
    // pallets stand high, and at this rise a stack does not hide the one behind it.
    .oblique(0.4)
    .ground(GROUND)
    .name("The yard")
}

fn view(yard: &Yard) -> Window<Message> {
    let full = yard.dock.len() >= DOCK;
    let found = yard.sought().map(|order| {
        let stacks = yard
            .stacks
            .iter()
            .filter(|pallets| pallets.iter().any(|held| held.order == order))
            .count();
        text(match stacks {
            0 => format!("Order {order} is not in the yard"),
            1 => format!("Order {order} stands in 1 stack"),
            many => format!("Order {order} stands in {many} stacks"),
        })
        .secondary()
    });
    Window::new(
        "Yard",
        column((
            row((
                text("The yard").style(TextStyle::Subtitle),
                text_field(&yard.find)
                    .placeholder("Find an order")
                    .on_change(Message::Find)
                    .name("Find an order")
                    .width(200.0),
                found,
                spacer(),
                text(if full {
                    "The dock is full".to_owned()
                } else {
                    format!("{} of {DOCK} on the dock", yard.dock.len())
                })
                .secondary(),
            ))
            .spacing(12.0)
            .padding((20.0, 12.0)),
            place_of(yard).grow(1.0),
        ))
        .spacing(0.0),
    )
    .size(1280.0, 820.0)
}

/// The yard as a morning leaves it: forty-eight stacks, one to four high.
fn morning() -> Yard {
    let (mut number, across) = (0, u32::try_from(ACROSS).unwrap_or(1));
    let stacks = (0..u32::try_from(ACROSS * ROWS).unwrap_or(0))
        .map(|stack| {
            let high = 1 + (stack * 7 + stack / across * 3) % 4;
            (0..high)
                .map(|level| {
                    number += 1;
                    Pallet {
                        number,
                        order: 1000 + (stack * 5 + level * 11) % 23,
                    }
                })
                .collect()
        })
        .collect();
    Yard {
        stacks,
        dock: Vec::new(),
        find: String::new(),
    }
}

fn main() -> Result<(), Fault> {
    run(morning(), view)
}

#[cfg(test)]
mod tests {
    use super::{DOCK, Message, morning, view};
    use pamba_windows::Program as _;
    use pamba_windows::test::Tester;

    #[test]
    fn a_stack_pressed_gives_its_top_pallet_to_the_dock_until_the_dock_is_full() {
        let mut yard = Tester::new(morning(), view);
        assert!(yard.says("0 of 6 on the dock"));
        // The second stack stands four high in the morning, with order 1015 on top.
        yard.press("Stack 2, 4 high, order 1015 on top").unwrap();
        assert!(yard.says("1 of 6 on the dock"));
        // What was under it is the top now.
        yard.press("Stack 2, 3 high, order 1004 on top").unwrap();
        assert!(yard.says("2 of 6 on the dock"));
        assert_eq!(yard.problems(), []);
    }

    #[test]
    fn nothing_is_taken_once_the_dock_is_full() {
        let mut yard = morning();
        for stack in 0..DOCK + 3 {
            yard.update(Message::Take(stack));
        }
        assert_eq!(yard.dock.len(), DOCK);
    }
}
