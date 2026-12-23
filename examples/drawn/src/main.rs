//! Shapes, paints, an element turned and stood in depth, and movement between two drawings.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba::{Never, Pressed, Program};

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
    type Effect = Never;
    type Subscription = Never;
    type Moment = ();

    fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
        match message {
            Message::More => self.share = (self.share + 0.125) % 1.125,
            Message::Turn => self.turned = !self.turned,
        }
        Vec::new()
    }
}

impl Pressed for Drawn {
    type Place = Never;

    fn answered(&self) -> bool {
        true
    }
}

#[cfg(windows)]
fn view(drawn: &Drawn, messages: &pamba_windows::Messages<Message>) -> pamba_windows::Window {
    use std::time::Duration;

    use pamba::path::{Angle, Path};
    use pamba_windows::ui::{
        Axis, Border, Button, Cap, Color, CornerRadius, Fit, Linear, Motion, Orientation, Passage,
        Shape, StackPanel, TextBlock, ThemeBrush, Thickness, Transform, Transformed as _,
    };

    let ring = Shape::new(Path::arc(
        40.0,
        40.0,
        32.0,
        Angle::ZERO,
        Angle::turns(drawn.share),
    ))
    .stroke(ThemeBrush::Accent, 8.0)
    .ends(Cap::Round)
    .width(80.0)
    .height(80.0)
    .automation_name(format!("{:.0} per cent", drawn.share * 100.0));
    let track = Shape::new(Path::circle(40.0, 40.0, 32.0))
        .stroke(ThemeBrush::CardStroke, 8.0)
        .width(80.0)
        .height(80.0);
    let wedge = Shape::new(Path::sector(
        40.0,
        40.0,
        36.0,
        Angle::ZERO,
        Angle::turns(drawn.share),
    ))
    .fill(Linear::down([
        Color::rgb(0, 120, 212),
        Color::rgb(135, 100, 184),
    ]))
    .width(80.0)
    .height(80.0);
    let roof = Shape::new(
        Path::new()
            .move_to(0.0, 10.0)
            .line_to(10.0, 0.0)
            .line_to(20.0, 10.0),
    )
    .stroke(Color::rgb(196, 43, 28), 2.0)
    .fit(Fit::Whole)
    .width(80.0)
    .height(40.0);
    let card = |words: &str| {
        Border::new()
            .background(ThemeBrush::CardBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(Thickness::uniform(1.0))
            .corner_radius(CornerRadius::uniform(8.0))
            .padding(Thickness::uniform(16.0))
            .width(160.0)
            .content(TextBlock::new().text(words))
    };
    let leaning = card("Leaning").transform(
        Transform::new()
            .turn(Angle::degrees(if drawn.turned { -8.0 } else { 0.0 }))
            .scale(if drawn.turned { 1.1 } else { 1.0 }),
    );
    let swung = card("Swung in depth")
        .transform(Transform::new().turn_about(
            Axis::Down,
            Angle::degrees(if drawn.turned { 50.0 } else { 0.0 }),
        ))
        .motion(Motion::travel(Duration::from_millis(400)));
    let travelling = card("Travels")
        .transform(Transform::new().shift(if drawn.turned { 120.0 } else { 0.0 }, 0.0))
        .motion(Motion::travel(Duration::from_millis(300)).enter(Passage::Slide(0.0, 24.0)));
    fn row(children: impl pamba_windows::ui::IntoViews) -> StackPanel {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(24.0)
            .children(children)
    }
    let content = StackPanel::new()
        .spacing(24.0)
        .margin(Thickness::uniform(24.0))
        .children((
            row((
                pamba_windows::ui::Grid::new().children((track, ring)),
                wedge,
                roof,
            )),
            row((leaning, swung)).perspective(600.0),
            travelling,
            row((
                Button::new()
                    .content("More")
                    .on_click(messages.message(Message::More)),
                Button::new()
                    .content("Turn")
                    .on_click(messages.message(Message::Turn)),
            )),
        ));
    pamba_windows::Window::new(content).title("Drawn")
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    let turned = std::env::args().any(|argument| argument == "turned");
    pamba_windows::run(
        Drawn {
            share: 0.625,
            turned,
        },
        Vec::new(),
        (),
        view,
    )
}

#[cfg(not(windows))]
fn main() {
    let mut drawn = Drawn {
        share: 0.0,
        turned: false,
    };
    drawn.update(Message::More, &());
    drawn.update(Message::Turn, &());
    println!("{} of the ring, turned: {}", drawn.share, drawn.turned);
}
