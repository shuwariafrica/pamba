//! A shop floor in depth. Each till is a counter that stands where it stands in the shop, with
//! what it has taken as a solid bar on it, as high as its figure, which she presses where it
//! stands and hears named. The solids take the light, so she sees at a glance which till has taken most
//! and where it stands. She turns the floor by dragging it and by the arrow keys.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Angle, Camera, Color, Element as _, Stance, Surface, TextStyle, ThemeColor, View, block,
    button, column, cylinder, each, row, scene, spacer, surface, text,
};
use pamba_windows::{Fault, Program, Window, run};

struct Till {
    name: &'static str,
    /// Where it stands on the floor: to the right, and towards her.
    at: (f64, f64),
    taken: u32,
    busy: bool,
}

struct Floor {
    tills: Vec<Till>,
    camera: Camera,
    said: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Serve(usize),
    Turned(Camera),
    Reset,
}

impl Program for Floor {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Serve(at) => {
                if let Some(till) = self.tills.get_mut(at) {
                    till.taken += 250;
                    till.busy = !till.busy;
                    self.said = format!("{} has taken {}", till.name, till.taken);
                }
            }
            Message::Turned(camera) => self.camera = camera,
            Message::Reset => self.camera = Camera::FIRST,
        }
        Vec::new()
    }
}

const GROUND: Surface = Surface::new()
    .ground(ThemeColor::GroundSecondary)
    .edge(ThemeColor::Divider, 1.0)
    .corners(12.0);
const FREE: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(6.0)
    .padding_xy(12.0, 6.0);
const BUSY: Surface = Surface::new()
    .ground(ThemeColor::CautionGround)
    .edge(ThemeColor::Caution, 1.0)
    .corners(6.0)
    .padding_xy(12.0, 6.0);

/// How high a till's counter stands, in the scene's units.
const COUNTER: f64 = 0.5;

/// The most a till has taken, which the tallest bar stands for.
fn most(floor: &Floor) -> f64 {
    f64::from(
        floor
            .tills
            .iter()
            .map(|till| till.taken)
            .max()
            .unwrap_or(1)
            .max(1),
    )
}

fn view(floor: &Floor) -> Window<Message> {
    let most = most(floor);
    // How tall a till's bar stands on its counter for what it has taken: up to two units.
    let tall = |till: &Till| 2.0 * f64::from(till.taken) / most;
    let ground = surface(GROUND, View::empty())
        .width(520.0)
        .height(360.0)
        .stance(Stance::Flat);
    // Each till's counter, half a unit high, and a round table by the door.
    let counters = floor.tills.iter().map(|till| {
        block(1.5, COUNTER, 0.9)
            .paint(ThemeColor::Card)
            .place(till.at.0, COUNTER / 2.0, till.at.1)
    });
    let table = cylinder(0.7, 0.45)
        .paint(Color::hex(0x8A_6A_4A))
        .place(0.0, 0.225, -0.2)
        .name("The table by the door");
    // What each till has taken, as a bar she presses where it stands.
    let bars = floor.tills.iter().enumerate().map(|(at, till)| {
        block(0.5, tall(till), 0.5)
            .paint(if till.busy {
                Color::hex(0xD8_8A_00)
            } else {
                Color::hex(0x00_78_D4)
            })
            .on_press(Message::Serve(at))
            .name(format!(
                "{}, {} taken, {}",
                till.name,
                till.taken,
                if till.busy { "serving" } else { "free" }
            ))
            // A thing stands by its centre, so the bar's stands half its height up.
            .place(till.at.0, COUNTER + tall(till) / 2.0, till.at.1)
    });
    // Over each bar, its till's name and figure, for whoever reads and does not press.
    let figures = floor.tills.iter().map(|till| {
        surface(
            if till.busy { BUSY } else { FREE },
            column((
                text(till.name).strong().one_line(),
                text(till.taken.to_string()).caption().secondary(),
            ))
            .spacing(0.0),
        )
        .place(till.at.0, COUNTER + tall(till) + 0.6, till.at.1)
    });
    let floor_seen = scene((ground, each(counters), table, each(bars), each(figures)))
        .camera(floor.camera)
        .on_camera(Message::Turned)
        .name("The shop floor. Turn it with the arrow keys.")
        .grow(1.0);
    Window::new(
        "Floor",
        column((
            row((
                text("The floor").style(TextStyle::Subtitle),
                spacer(),
                text(&floor.said).secondary(),
                button("Reset the view").on_press(Message::Reset),
            ))
            .padding((16.0, 12.0)),
            floor_seen,
        ))
        .spacing(0.0),
    )
    .size(820.0, 600.0)
}

fn main() -> Result<(), Fault> {
    let turn: f64 = std::env::args()
        .nth(1)
        .and_then(|turn| turn.parse().ok())
        .unwrap_or(30.0);
    let tills = [
        ("Front", (-3.5, 2.0), 1_500),
        ("Counter", (0.0, 2.0), 4_250),
        ("Back", (3.5, 2.0), 750),
        ("Yard", (-2.0, -2.0), 2_000),
        ("Office", (2.0, -2.0), 3_000),
    ]
    .into_iter()
    .enumerate()
    .map(|(at, (name, at_floor, taken))| Till {
        name,
        at: at_floor,
        taken,
        busy: at == 1,
    })
    .collect();
    run(
        Floor {
            tills,
            camera: Camera {
                turn: Angle::degrees(turn),
                ..Camera::FIRST
            },
            said: "Press a till, or drag the floor".to_owned(),
        },
        view,
    )
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Camera, Floor, Till, view};

    #[test]
    fn a_till_is_pressed_by_its_name_and_its_figure_follows() -> Result<(), Missed> {
        let mut floor = Tester::new(
            Floor {
                tills: vec![Till {
                    name: "Front",
                    at: (0.0, 0.0),
                    taken: 500,
                    busy: false,
                }],
                camera: Camera::FIRST,
                said: String::new(),
            },
            view,
        );
        floor.press("Front, 500 taken, free")?;
        assert!(floor.says("Front has taken 750"));
        assert!(floor.outline().find("Front, 750 taken, serving").is_some());
        assert_eq!(floor.problems(), []);
        Ok(())
    }
}
