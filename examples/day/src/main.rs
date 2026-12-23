//! A day drawn as time: lanes down, hours across, each visit a thing she presses and hears
//! named. She makes the hours nearer and further about the pointer and moves through them, and
//! the plan follows her hand by itself.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an hour of a day and a lane's number are small whole numbers"
)]

use pamba_windows::view::{
    Element as _, PlanView, Surface, TextStyle, ThemeColor, View, button, column, each, plan, row,
    spacer, surface, text,
};
use pamba_windows::{Fault, Program, Window, run};

/// The height of a lane, and the width of its name, in effective pixels.
const LANE: f64 = 56.0;
const NAMES: f64 = 132.0;
/// The height of the axis of hours.
const AXIS: f64 = 28.0;

struct Visit {
    who: String,
    what: &'static str,
    lane: usize,
    from: f64,
    hours: f64,
}

struct Day {
    lanes: Vec<&'static str>,
    visits: Vec<Visit>,
    /// Effective pixels to the hour, and the hour and lane at the plan's corner.
    scale: f64,
    origin: (f64, f64),
    size: (f64, f64),
    said: String,
}

#[derive(Clone)]
enum Message {
    Open(usize),
    Book(f64, f64),
    Viewed(PlanView),
}

impl Program for Day {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Open(at) => {
                if let Some(visit) = self.visits.get(at) {
                    self.said = format!("{} at {}", visit.who, clock(visit.from));
                }
            }
            Message::Book(hour, lane) => {
                // A press on an empty lane books the half hour under it.
                let from = (hour * 2.0).floor() / 2.0;
                let lane = lane.max(0.0) as usize;
                if lane < self.lanes.len() {
                    self.visits.push(Visit {
                        who: "Walk-in".to_owned(),
                        what: "New",
                        lane,
                        from,
                        hours: 0.5,
                    });
                    self.said = format!(
                        "Booked {} at {}",
                        self.lanes.get(lane).unwrap_or(&""),
                        clock(from)
                    );
                }
            }
            Message::Viewed(view) => {
                self.scale = view.scale.0;
                self.origin = view.origin;
                self.size = view.size;
                self.said = format!(
                    "{:.0} pixels to the hour, from {}",
                    self.scale,
                    clock(self.origin.0.max(0.0))
                );
            }
        }
        Vec::new()
    }
}

fn clock(hour: f64) -> String {
    let (whole, minutes) = (
        hour.floor() as u32 % 24,
        ((hour.fract()) * 60.0).round() as u32,
    );
    format!("{whole:02}:{minutes:02}")
}

const VISIT: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(4.0)
    .padding_xy(8.0, 4.0);
const HEAD: Surface = Surface::new().ground(ThemeColor::GroundSecondary);

fn view(day: &Day) -> Window<Message> {
    // The hours in sight, with one each side so that a move shows no empty edge.
    let span = day.size.0 / day.scale;
    let (first, last) = (day.origin.0 - 1.0, day.origin.0 + span + 1.0);
    let hours = (first.floor() as i64..=last.ceil() as i64).map(|hour| {
        let at = hour as f64;
        // A line down every lane at each hour.
        surface(Surface::new().ground(ThemeColor::Divider), View::empty())
            .frame(at, 0.0, 0.0, day.lanes.len() as f64)
            .min_width(1.0)
            .key(format!("line {hour}"))
    });
    let visits = day
        .visits
        .iter()
        .enumerate()
        .filter(|(_, visit)| visit.from + visit.hours >= first && visit.from <= last)
        .map(|(at, visit)| {
            let lane = visit.lane as f64;
            button(surface(
                VISIT,
                column((
                    text(visit.who.as_str()).strong().one_line(),
                    text(visit.what).caption().secondary().one_line(),
                ))
                .spacing(0.0),
            ))
            .bare()
            .on_press(Message::Open(at))
            .name(format!(
                "{}, {}, {} to {}",
                visit.who,
                visit.what,
                clock(visit.from),
                clock(visit.from + visit.hours)
            ))
            .frame(visit.from, lane, visit.hours, 1.0)
            .min_width(8.0)
            .margin((1.0, 3.0))
            .key(at)
        });
    let names = day.lanes.iter().enumerate().map(|(lane, name)| {
        let lane = lane as f64;
        surface(
            HEAD,
            text(*name)
                .strong()
                .one_line()
                .align_y(pamba_windows::view::Align::Center),
        )
        .padding((12.0, 0.0))
        .frame(0.0, lane, NAMES, 1.0)
        .pinned_across()
        .key(format!("lane {name}"))
    });
    let axis = (first.floor() as i64..=last.ceil() as i64).map(|hour| {
        let at = hour as f64;
        text(clock(at))
            .caption()
            .secondary()
            .frame(at, 0.0, 1.0, AXIS)
            .pinned_down()
            .margin((4.0, 4.0))
            .key(format!("hour {hour}"))
    });
    let field = plan((each(hours), each(visits), each(axis), each(names)))
        .scale(day.scale, LANE)
        .origin(day.origin.0, day.origin.1)
        .zoom_across(12.0..=480.0)
        .pan(true, true)
        .on_press_at(Message::Book)
        .on_view(Message::Viewed)
        .name("The day")
        .grow(1.0);
    Window::new(
        "Day",
        column((
            row((
                text("Tuesday").style(TextStyle::Subtitle),
                spacer(),
                text(day.said.as_str()).secondary(),
            ))
            .padding((16.0, 8.0)),
            field,
        ))
        .spacing(0.0),
    )
    .size(1100.0, 520.0)
}

fn main() -> Result<(), Fault> {
    let many: usize = std::env::args()
        .nth(1)
        .and_then(|count| count.parse().ok())
        .unwrap_or(24);
    let lanes = vec!["Asha", "Baraka", "Chausiku", "Room 1", "Room 2", "Bench"];
    let whats = ["Cut", "Colour", "Massage", "Fitting", "Repair"];
    let visits = (0..many)
        .map(|at| {
            let step = at as f64;
            Visit {
                who: format!("Client {}", at + 1),
                what: whats.get(at % whats.len()).copied().unwrap_or("Cut"),
                lane: at % lanes.len(),
                from: 8.0 + (step * 0.75) % 72.0,
                hours: 0.25 + (step % 4.0) * 0.5,
            }
        })
        .collect();
    run(
        Day {
            lanes,
            visits,
            scale: 120.0,
            origin: (7.5, -0.5),
            size: (1100.0, 440.0),
            said: "Press a visit, or an empty lane to book".to_owned(),
        },
        view,
    )
}
