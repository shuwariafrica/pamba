//! A dairy's cooling tanks: something drawn by the program itself, with a light, a press and a
//! name.
//!
//! Each tank is a form of the program's own, a profile turned about its upright axis, drawn as
//! glass. What it holds is seen through it, as high as the tank is full. A tank whose milk is
//! too warm stands in a light and says by how much. A press on a tank turns its cooling on or
//! off, and a tank that cools wears a band. A screen reader says each whole: "Tank 3, 2,400 of
//! 4,000 litres, 5.6 degrees, too warm, cooling off".

// On Windows, no console window opens beside the program's own.
#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Angle, Camera, Color, Element as _, Mesh, Paint, TextStyle, ThemeColor, View, column, cylinder,
    each, group, lamp, ring, row, scene, solid, spacer, text,
};
use pamba_windows::{Fault, Program, Window, run};

/// The warmest milk may stand, in degrees.
const WARMEST: f64 = 4.0;
/// How wide a tank is and how high its wall stands, in metres, and how far apart they stand.
const RADIUS: f64 = 0.9;
const WALL: f64 = 2.4;
const APART: f64 = 2.8;

const YARD: Paint = Paint::colors(Color::hex(0xD6_D9_DC), Color::hex(0x1D_1F_22));
const GLASS: Paint = Paint::colors(Color::hex(0x9F_B4_C6), Color::hex(0x8A_A0_B4));
const MILK: Paint = Paint::colors(Color::hex(0xFB_F8_EE), Color::hex(0xF1_EC_DC));
const BAND: Paint = Paint::colors(Color::hex(0x1F_6F_B8), Color::hex(0x62_B4_F0));

#[derive(Clone, Debug, PartialEq)]
struct Tank {
    number: u32,
    /// How many litres it holds when full, and how many it holds.
    room: f64,
    holds: f64,
    /// How warm its milk is, in degrees.
    warm: f64,
    cools: bool,
}

impl Tank {
    fn too_warm(&self) -> Option<f64> {
        (self.warm > WARMEST).then_some(self.warm - WARMEST)
    }

    /// What a screen reader says of it after its name.
    fn said(&self) -> String {
        format!(
            "{:.0} of {:.0} litres, {:.1} degrees{}, cooling {}",
            self.holds,
            self.room,
            self.warm,
            if self.too_warm().is_some() {
                ", too warm"
            } else {
                ""
            },
            if self.cools { "on" } else { "off" }
        )
    }
}

struct Dairy {
    tanks: Vec<Tank>,
    /// The tank's form, made once: a foot, a wall and a shoulder up to its neck.
    form: Mesh,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// A tank's cooling turned on, or off.
    Cool(u32),
}

impl Dairy {
    fn new() -> Self {
        let tank = |number, holds, warm, cools| Tank {
            number,
            room: 4000.0,
            holds,
            warm,
            cools,
        };
        Self {
            tanks: vec![
                tank(1, 3600.0, 3.4, true),
                tank(2, 1200.0, 3.8, true),
                tank(3, 2400.0, 5.6, false),
                tank(4, 4000.0, 3.1, true),
                tank(5, 300.0, 3.9, false),
                tank(6, 2900.0, 3.6, true),
            ],
            form: Mesh::turned([
                (RADIUS * 0.7, 0.0),
                (RADIUS, 0.15),
                (RADIUS, WALL),
                (RADIUS * 0.55, WALL + 0.45),
                (RADIUS * 0.3, WALL + 0.6),
                (0.0, WALL + 0.6),
            ]),
        }
    }
}

impl Program for Dairy {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, Message::Cool(number): Message) -> Vec<!> {
        if let Some(tank) = self.tanks.iter_mut().find(|tank| tank.number == number) {
            tank.cools = !tank.cools;
        }
        Vec::new()
    }
}

/// Where a tank stands along the yard.
fn stands(dairy: &Dairy, tank: &Tank) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "a yard holds a few tanks")]
    let middle = (dairy.tanks.len() as f64 - 1.0) / 2.0;
    (f64::from(tank.number - 1) - middle) * APART
}

/// One tank: its glass, the milk in it, the band it wears while it cools, and its press.
fn stood(dairy: &Dairy, tank: &Tank) -> View<Message> {
    let high = (WALL - 0.2) * (tank.holds / tank.room).clamp(0.0, 1.0);
    group((
        // The milk first, then the glass about it.
        (high > 0.0).then(|| {
            cylinder(RADIUS - 0.08, high)
                .paint(MILK)
                .exact()
                .no_shade()
                .place(0.0, 0.15 + high / 2.0, 0.0)
        }),
        solid(&dairy.form)
            .paint(GLASS)
            .polish(0.6)
            .seen_through(0.3)
            .place(0.0, 0.0, 0.0),
        tank.cools.then(|| {
            ring(RADIUS + 0.06, RADIUS, 0.22)
                .paint(BAND)
                .exact()
                .no_shade()
                .place(0.0, WALL * 0.82, 0.0)
        }),
    ))
    .on_press(Message::Cool(tank.number))
    .name(format!("Tank {}", tank.number))
    .description(tank.said())
    .place(stands(dairy, tank), 0.0, 0.0)
    .key(tank.number)
    .into()
}

/// What is written before a tank: its number, how much it holds, how warm it is, and that it
/// is too warm in words where it is.
fn face(dairy: &Dairy, tank: &Tank) -> View<Message> {
    let warm = text(format!("{:.1}°", tank.warm)).strong();
    column((
        text(format!("Tank {}", tank.number)).caption().secondary(),
        text(format!("{:.0} l", tank.holds)).strong(),
        match tank.too_warm() {
            Some(over) => row((
                warm.paint(ThemeColor::Critical),
                text(format!("{over:.1}° too warm"))
                    .caption()
                    .paint(ThemeColor::Critical),
            ))
            .spacing(4.0),
            None => row((
                warm,
                text(if tank.cools { "cooling" } else { "cooling off" })
                    .caption()
                    .secondary(),
            ))
            .spacing(4.0),
        },
    ))
    .spacing(0.0)
    .place(stands(dairy, tank), 0.0, RADIUS + 0.9)
    .key(format!("tank {} said", tank.number))
    .into()
}

fn view(dairy: &Dairy) -> Window<Message> {
    let tanks = dairy.tanks.iter();
    let lights = tanks
        .clone()
        .filter(|tank| tank.too_warm().is_some())
        .map(|tank| {
            lamp(APART * 1.5, APART * 1.5)
                .paint(ThemeColor::Critical)
                .place(stands(dairy, tank), 0.0, 0.0)
                .key(format!("tank {} lit", tank.number))
        });
    let yard = scene((
        each(lights),
        each(tanks.clone().map(|tank| stood(dairy, tank))),
        each(tanks.clone().map(|tank| face(dairy, tank))),
    ))
    .ground(YARD)
    .camera(
        Camera::FIRST
            .turned(Angle::degrees(12.0))
            .tilted(Angle::degrees(24.0)),
    )
    .name("The yard. The arrow keys turn it, and Tab goes on to its tanks.");
    let warm = tanks.filter(|tank| tank.too_warm().is_some()).count();
    Window::new(
        "Tanks",
        column((
            row((
                text("Cooling tanks").style(TextStyle::Subtitle),
                (warm > 0).then(|| {
                    text(if warm == 1 {
                        "1 tank is too warm".to_owned()
                    } else {
                        format!("{warm} tanks are too warm")
                    })
                    .strong()
                    .paint(ThemeColor::Critical)
                }),
                spacer(),
                text("Press a tank to turn its cooling on or off.")
                    .caption()
                    .secondary(),
            ))
            .spacing(12.0)
            .padding((20.0, 12.0)),
            yard.grow(1.0),
        ))
        .spacing(0.0),
    )
    .size(1300.0, 760.0)
}

fn main() -> Result<(), Fault> {
    run(Dairy::new(), view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Dairy, view};

    #[test]
    fn a_tank_is_named_says_what_it_holds_and_its_cooling_is_pressed_where_it_stands()
    -> Result<(), Missed> {
        let mut dairy = Tester::new(Dairy::new(), view);
        assert!(dairy.says("1 tank is too warm"));
        assert!(dairy.says("1.6° too warm"));
        assert!(!dairy.program().tanks[2].cools);
        dairy.press("Tank 3")?;
        assert!(dairy.program().tanks[2].cools);
        assert_eq!(
            dairy.program().tanks[2].said(),
            "2400 of 4000 litres, 5.6 degrees, too warm, cooling on"
        );
        assert_eq!(dairy.problems(), []);
        Ok(())
    }
}
