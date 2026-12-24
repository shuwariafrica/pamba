//! A form another program modelled, brought as it is. The program is given the text of a
//! Wavefront file, as every modelling program writes one, and each named part of it becomes a
//! thing: pressed where it stands, reached by the keyboard, read aloud by its name, and painted
//! by itself, while the whole is lit as the one body it is. Started with no file it shows a
//! piece of its own, turned from three profiles.
//!
//! ```text
//! model                      the piece
//! model figure.obj 0.01 lie  a figure modelled in centimetres, laid on its back
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Angle, Camera, Color, Element as _, Mesh, Paint, TextStyle, ThemeColor, block, button, column,
    each, group, row, scene, solid, spacer, text,
};
use pamba_windows::{Fault, Program, Window, run};

struct Model {
    /// Each part by its name. A mesh is made once and kept, so a drawing gives the same one
    /// again and nothing is made anew for it.
    parts: Vec<(String, Mesh)>,
    /// How long, how high and how deep the room is that the whole stands in.
    room: (f64, f64, f64),
    chosen: Option<usize>,
    /// Laid on its back, its head away from her.
    lying: bool,
    /// Rolled over onto its front.
    over: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Choose(usize),
    Lay,
    Roll,
}

impl Program for Model {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Choose(part) => {
                self.chosen = (self.chosen != Some(part)).then_some(part);
            }
            Message::Lay => self.lying = !self.lying,
            Message::Roll => self.over = !self.over,
        }
        Vec::new()
    }
}

impl Model {
    /// The parts of a model, each `by` times its size, with the room they stand in together.
    fn of(parts: Vec<(String, Mesh)>, by: f64) -> Self {
        let parts: Vec<(String, Mesh)> = parts
            .into_iter()
            .map(|(name, mesh)| (name, mesh.scaled(by)))
            .collect();
        let far = f64::INFINITY;
        let (mut least, mut most) = ((far, far, far), (-far, -far, -far));
        for (_, mesh) in &parts {
            let (low, high) = mesh.reach();
            least = (least.0.min(low.0), least.1.min(low.1), least.2.min(low.2));
            most = (most.0.max(high.0), most.1.max(high.1), most.2.max(high.2));
        }
        Self {
            parts,
            room: (most.0 - least.0, most.1 - least.1, most.2 - least.2),
            chosen: None,
            lying: false,
            over: false,
        }
    }

    /// A piece of the program's own: three profiles turned about the upright axis.
    fn piece() -> Self {
        Self::of(
            vec![
                (
                    "Foot".to_owned(),
                    Mesh::turned([
                        (0.0, -0.9),
                        (0.55, -0.9),
                        (0.6, -0.8),
                        (0.42, -0.62),
                        (0.3, -0.6),
                    ]),
                ),
                (
                    "Body".to_owned(),
                    Mesh::turned([
                        (0.3, -0.6),
                        (0.2, -0.2),
                        (0.16, 0.2),
                        (0.26, 0.34),
                        (0.2, 0.4),
                    ]),
                ),
                (
                    "Head".to_owned(),
                    Mesh::turned([
                        (0.2, 0.4),
                        (0.3, 0.52),
                        (0.34, 0.66),
                        (0.3, 0.8),
                        (0.2, 0.9),
                        (0.0, 0.94),
                    ]),
                ),
            ],
            1.0,
        )
    }
}

/// What a body is painted in where nothing is said of it: the same in light and in dark.
const BODY: Color = Color::hex(0x8E_9A_B4);

fn view(model: &Model) -> Window<Message> {
    let (wide, high, deep) = model.room;
    let parts = model.parts.iter().enumerate().map(|(at, (name, mesh))| {
        solid(mesh)
            .paint(if model.chosen == Some(at) {
                Paint::from(ThemeColor::Accent)
            } else {
                Paint::from(BODY)
            })
            .on_press(Message::Choose(at))
            .name(name)
            .key(at)
    });
    // The whole stands on its foot, or lies on its back with its head away from her; rolled
    // over, it turns about the line from its foot to its head. A turn is travelled to, so she
    // sees it laid down and rolled.
    let quarter = Angle::degrees(if model.lying { -90.0 } else { 0.0 });
    let half = Angle::degrees(if model.over { 180.0 } else { 0.0 });
    let lift = if model.lying {
        deep / 2.0 + 0.08
    } else {
        high / 2.0
    };
    let body = group(group(each(parts)).turned_about((0.0, 1.0, 0.0), half))
        .turned_about((1.0, 0.0, 0.0), quarter)
        .place(0.0, lift, 0.0);
    // What it lies on, a little larger than itself.
    let table = model.lying.then(|| {
        block(wide + 0.3, 0.08, high + 0.2)
            .paint(ThemeColor::Card)
            .place(0.0, 0.04, 0.0)
    });
    let seen = scene((table, body))
        .ground(ThemeColor::GroundSecondary)
        .camera(if model.lying {
            Camera::FIRST
                .turned(Angle::degrees(0.0))
                .tilted(Angle::degrees(57.0))
        } else {
            Camera::FIRST
        })
        .name("The model. The arrow keys turn it, and Tab goes on to its parts.")
        .grow(1.0);
    let said = model
        .chosen
        .and_then(|at| model.parts.get(at))
        .map_or_else(|| "Press a part".to_owned(), |(name, _)| name.clone());
    Window::new(
        "Model",
        column((
            row((
                text("The model").style(TextStyle::Subtitle),
                text(format!(
                    "{} parts, {} triangles",
                    model.parts.len(),
                    model
                        .parts
                        .iter()
                        .map(|(_, mesh)| mesh.triangles())
                        .sum::<usize>()
                ))
                .secondary(),
                spacer(),
                text(said).strong(),
                button(if model.lying {
                    "Stand it up"
                } else {
                    "Lay it down"
                })
                .on_press(Message::Lay),
                button("Turn it over").on_press(Message::Roll),
            ))
            .spacing(16.0)
            .padding((16.0, 12.0)),
            seen,
        ))
        .spacing(0.0),
    )
    .size(720.0, 760.0)
}

fn main() -> Result<(), Fault> {
    let mut said = std::env::args().skip(1);
    let mut model = match said.next().map(std::fs::read_to_string) {
        Some(Ok(text)) => {
            let by = said.next().and_then(|by| by.parse().ok()).unwrap_or(1.0);
            let parts = Mesh::wavefront(&text);
            if parts.is_empty() {
                Model::piece()
            } else {
                Model::of(parts, by)
            }
        }
        _ => Model::piece(),
    };
    model.lying = said.next().is_some();
    run(model, view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Model, view};

    #[test]
    fn a_part_is_pressed_by_its_name_and_the_whole_is_laid_down_and_rolled() -> Result<(), Missed> {
        let mut model = Tester::new(Model::piece(), view);
        assert!(model.says("3 parts"));
        model.press("Head")?;
        assert_eq!(model.program().chosen, Some(2));
        model.press("Lay it down")?;
        model.press("Turn it over")?;
        assert!(model.program().lying && model.program().over);
        assert!(model.says("Stand it up"));
        assert_eq!(model.problems(), []);
        Ok(())
    }
}
