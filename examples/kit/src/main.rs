//! A place made of things another program modelled. The program is given the text of a
//! Wavefront file whose parts are named `<what it is>#<rrggbb>`: each part becomes a thing,
//! pressed where it stands, read aloud by its name, and painted in the colour its name carries.
//!
//! ```text
//! kit garage.obj        the workshop, as it stands
//! kit garage.obj 55     tipped fifty-five degrees towards her
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Angle, Camera, Color, Element as _, Mesh, Paint, TextStyle, ThemeColor, column, each, row,
    scene, solid, spacer, text,
};
use pamba_windows::{Fault, Program, Window, run};

struct Kit {
    /// Each part by its name, with the colour its name carried.
    parts: Vec<(String, Color, Mesh)>,
    chosen: Option<usize>,
    tilt: f64,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Choose(usize),
}

impl Program for Kit {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Choose(part) => {
                self.chosen = (self.chosen != Some(part)).then_some(part);
            }
        }
        Vec::new()
    }
}

/// A part's name and its colour, from `name#rrggbb`; white where the name carries none.
fn named(name: &str) -> (String, Color) {
    match name.rsplit_once('#') {
        Some((what, digits)) => (
            what.to_owned(),
            Color::hex(u32::from_str_radix(digits, 16).unwrap_or(0x8E_9A_B4)),
        ),
        // A part whose corners carry their own colours is painted white, so that they show
        // as they are.
        None => (name.to_owned(), Color::hex(0xFF_FF_FF)),
    }
}

fn view(kit: &Kit) -> Window<Message> {
    let parts = kit
        .parts
        .iter()
        .enumerate()
        .map(|(at, (name, color, mesh))| {
            let thing = solid(mesh)
                .paint(if kit.chosen == Some(at) {
                    Paint::from(ThemeColor::Accent)
                } else {
                    Paint::from(*color)
                })
                .on_press(Message::Choose(at))
                .name(name)
                .key(at);
            // The floor carries the shadows of what stands on it. A part that has come and waits
            // is a lamp: it calls.
            if name.starts_with("Floor") {
                thing.floor()
            } else if name.starts_with("The part for") {
                thing.lamp(Color::hex(0xFF_A4_00))
            } else {
                thing
            }
        });
    let seen = scene(each(parts))
        .ground(ThemeColor::GroundSecondary)
        .lens(Angle::ZERO)
        .shade(0.7)
        .camera(
            Camera::FIRST
                .turned(Angle::degrees(-12.0))
                .tilted(Angle::degrees(kit.tilt)),
        )
        .name("The place. The arrow keys turn it, and Tab goes on to its things.")
        .grow(1.0);
    let said = kit
        .chosen
        .and_then(|at| kit.parts.get(at))
        .map_or_else(|| "Press a thing".to_owned(), |(name, _, _)| name.clone());
    Window::new(
        "Kit",
        column((
            row((
                text("Pwani Auto, the workshop").style(TextStyle::Subtitle),
                text(format!(
                    "{} things, {} triangles",
                    kit.parts.len(),
                    kit.parts
                        .iter()
                        .map(|(_, _, mesh)| mesh.triangles())
                        .sum::<usize>()
                ))
                .secondary(),
                spacer(),
                text(said).strong(),
            ))
            .spacing(16.0)
            .padding((16.0, 12.0)),
            seen,
        ))
        .spacing(0.0),
    )
    .size(1366.0, 768.0)
}

fn main() -> Result<(), Fault> {
    let mut said = std::env::args().skip(1);
    let text = said
        .next()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    let tilt = said.next().and_then(|by| by.parse().ok()).unwrap_or(42.0);
    let parts = Mesh::wavefront(&text)
        .into_iter()
        .map(|(name, mesh)| {
            let (what, color) = named(&name);
            (what, color, mesh)
        })
        .collect();
    run(
        Kit {
            parts,
            chosen: None,
            tilt,
        },
        view,
    )
}
