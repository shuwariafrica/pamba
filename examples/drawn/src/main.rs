//! Shapes, paints, a view turned and stood in depth, and movement between two drawings.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::time::Duration;

use pamba_windows::view::{
    Angle, Axis, Cap, Color, Element as _, Fit, Gradient, Motion, Passage, Path, Shadow, Surface,
    ThemeColor, Transform, View, button, card, column, layers, row, shape, surface, text,
};
use pamba_windows::{Fault, Program, Window, run};

struct Drawn {
    share: f64,
    turned: bool,
}

#[derive(Clone)]
enum Message {
    More,
    Turn,
}

impl Program for Drawn {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::More => self.share = (self.share + 0.125) % 1.125,
            Message::Turn => self.turned = !self.turned,
        }
        Vec::new()
    }
}

/// What waits on her: one meaning, declared once.
const WAITING: Surface = Surface::new()
    .ground(ThemeColor::CautionGround)
    .edge(ThemeColor::Caution, 1.0)
    .corners(6.0)
    .padding(12.0)
    .depth(16.0);

/// A card that lies on the page.
const FLUSH: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(4.0)
    .padding(12.0);

/// How much of something is done, as a ring on its track.
fn ring(share: f64) -> View<Message> {
    let track = shape(Path::circle(40.0, 40.0, 32.0)).stroke(ThemeColor::Divider, 8.0);
    let done = shape(Path::arc(
        40.0,
        40.0,
        32.0,
        Angle::ZERO,
        Angle::turns(share),
    ))
    .stroke(ThemeColor::Accent, 8.0)
    .ends(Cap::Round);
    layers((track, done))
        .width(80.0)
        .height(80.0)
        .name(format!("{:.0} per cent done", share * 100.0))
        .into()
}

fn view(drawn: &Drawn) -> Window<Message> {
    let wedge = shape(Path::sector(
        40.0,
        40.0,
        36.0,
        Angle::ZERO,
        Angle::turns(drawn.share),
    ))
    .fill(Gradient::down([
        Color::hex(0x00_78_D4),
        Color::hex(0x87_64_B8),
    ]))
    .width(80.0)
    .height(80.0);
    let filling = shape(Path::lines([
        (0.0, 30.0),
        (20.0, 24.0),
        (40.0, 26.0),
        (60.0, 8.0),
        (80.0, 12.0),
        (100.0, 2.0),
    ]))
    .stroke(ThemeColor::Success, 2.0)
    .fit(Fit::Whole)
    .width(160.0)
    .height(60.0)
    .name("The day fills towards the evening");
    let leaning = card("Leaning").width(160.0).transform(
        Transform::new()
            .turn(Angle::degrees(if drawn.turned { -8.0 } else { 0.0 }))
            .scale(if drawn.turned { 1.1 } else { 1.0 }),
    );
    let swung = card("Swung in depth")
        .width(160.0)
        .transform(Transform::new().turn_about(
            Axis::Down,
            Angle::degrees(if drawn.turned { 50.0 } else { 0.0 }),
        ))
        .motion(Motion::travel(Duration::from_millis(400)));
    // What stands above its page casts a shadow, which travels as the thing rises; what waits
    // on somebody has a lamp beneath it.
    let heights = row((
        surface(FLUSH, "Flush").width(96.0),
        surface(FLUSH.depth(2.0), "At rest").width(96.0),
        surface(FLUSH.depth(if drawn.turned { 32.0 } else { 8.0 }), "Rises").width(96.0),
        surface(
            if drawn.turned {
                FLUSH.depth(14.0).lamp_color(Color::hex(0xF5_9E_0B), 18.0)
            } else {
                FLUSH.depth(14.0)
            },
            "Waits",
        )
        .width(96.0),
        surface(
            FLUSH
                .corners(24.0)
                .shadow(Shadow::new(6.0, 9.0, 12.0).color(Color::rgba(0, 0, 0, 70))),
            "Her own",
        )
        .width(96.0),
    ))
    .spacing(28.0);
    let travelling = surface(WAITING, "Waits, and travels")
        .width(180.0)
        .transform(Transform::new().shift(if drawn.turned { 160.0 } else { 0.0 }, 0.0))
        .motion(Motion::travel(Duration::from_millis(300)).enter(Passage::Slide(0.0, 24.0)));
    Window::new(
        "Drawn",
        column((
            row((ring(drawn.share), wedge, filling)).spacing(24.0),
            row((leaning, swung)).spacing(24.0).perspective(600.0),
            heights,
            travelling,
            row((
                button("More").on_press(Message::More),
                button("Turn").on_press(Message::Turn),
                text("A shape says what it tells by its name")
                    .caption()
                    .secondary(),
            )),
        ))
        .spacing(24.0)
        .padding(24.0),
    )
    .size(700.0, 600.0)
}

fn main() -> Result<(), Fault> {
    let turned = std::env::args().any(|argument| argument == "turned");
    run(
        Drawn {
            share: 0.625,
            turned,
        },
        view,
    )
}
