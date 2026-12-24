//! A day drawn as time: lanes down, hours across, each visit a thing she presses and hears
//! named. She makes the hours nearer and further about the pointer and moves through them, and
//! the plan follows her hand by itself. A visit is carried to another hour and another lane by
//! taking hold of it. While she carries it the day answers: the quarter of an hour it would
//! stand on is outlined in its lane and follows her hand from one to the next, the hour and with
//! whom are said beside her hand, and where somebody is already seen then, or the house is not
//! open yet, the day says why it cannot stand there. The program is told once, where she let go.
//! Alt with an arrow moves the visit the keyboard stands on.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an hour of a day and a lane's number are small whole numbers"
)]

use pamba_windows::view::{
    Answer, Element as _, KeyboardKey, Landed, PlanView, Shortcut, Surface, TextStyle, ThemeColor,
    View, button, column, each, plan, row, spacer, surface, text,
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
    /// A visit carried by hand and let go with its beginning at this hour, in this lane.
    Carried(usize, f64, f64),
    /// A visit moved by keys: so many quarter hours later, so many lanes down.
    Nudged(usize, i32, i32),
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
            Message::Carried(at, hour, lane) => {
                let most = self.lanes.len().saturating_sub(1);
                if let Some(visit) = self.visits.get_mut(at) {
                    // It stands on the quarter hour nearest where she let it go.
                    visit.from = ((hour * 4.0).round() / 4.0).max(0.0);
                    visit.lane = (lane.round().max(0.0) as usize).min(most);
                    self.said = format!("{} moved to {}", visit.who, clock(visit.from));
                }
            }
            Message::Nudged(at, quarters, lanes) => {
                let most = self.lanes.len().saturating_sub(1);
                if let Some(visit) = self.visits.get_mut(at) {
                    visit.from = (visit.from + f64::from(quarters) * 0.25).max(0.0);
                    visit.lane = visit.lane.saturating_add_signed(lanes as isize).min(most);
                    self.said = format!("{} moved to {}", visit.who, clock(visit.from));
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

/// When the house opens.
const OPENS: f64 = 8.0;

impl Day {
    /// The day as it stands at this drawing, for what answers a carried visit to reckon from.
    fn as_it_stands(&self) -> Self {
        Self {
            lanes: self.lanes.clone(),
            visits: self
                .visits
                .iter()
                .map(|visit| Visit {
                    who: visit.who.clone(),
                    ..*visit
                })
                .collect(),
            said: String::new(),
            ..*self
        }
    }

    /// What the day answers of the visit `at` carried with its beginning at `hour` in `lane`:
    /// the quarter of an hour it would stand on and with whom, or why it cannot stand there.
    fn answer(&self, at: usize, hour: f64, lane: f64) -> Answer<Message> {
        let Some(visit) = self.visits.get(at) else {
            return Answer::passes();
        };
        let from = ((hour * 4.0).round() / 4.0).max(0.0);
        let most = self.lanes.len().saturating_sub(1);
        let lane = (lane.round().max(0.0) as usize).min(most);
        let with = self.lanes.get(lane).copied().unwrap_or_default();
        if from < OPENS {
            return Answer::not_here(format!("The house opens at {}", clock(OPENS)));
        }
        // Whoever is already seen in that lane during any of that time.
        let taken = self.visits.iter().enumerate().find(|(other, seen)| {
            *other != at
                && seen.lane == lane
                && seen.from < from + visit.hours
                && from < seen.from + seen.hours
        });
        if let Some((_, seen)) = taken {
            return Answer::not_here(format!(
                "{with} has {} until {}",
                seen.who,
                clock(seen.from + seen.hours)
            ));
        }
        Answer::takes(Message::Carried(at, from, lane as f64))
            .stands(from, lane as f64, visit.hours, 1.0)
            .says(format!("{} with {with}", clock(from)))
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
                    text(&visit.who).strong().one_line(),
                    text(visit.what).caption().secondary().one_line(),
                ))
                .spacing(0.0),
            ))
            .bare()
            .on_press(Message::Open(at))
            .carries(at)
            .on_key(Shortcut::alt(KeyboardKey::Left), Message::Nudged(at, -1, 0))
            .on_key(Shortcut::alt(KeyboardKey::Right), Message::Nudged(at, 1, 0))
            .on_key(Shortcut::alt(KeyboardKey::Up), Message::Nudged(at, 0, -1))
            .on_key(Shortcut::alt(KeyboardKey::Down), Message::Nudged(at, 0, 1))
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
        .accepts_at({
            let day = day.as_it_stands();
            move |visit: &usize, landed: Landed| {
                day.answer(*visit, landed.corner.0, landed.corner.1)
            }
        })
        .name("The day")
        .grow(1.0);
    Window::new(
        "Day",
        column((
            row((
                text("Tuesday").style(TextStyle::Subtitle),
                spacer(),
                text(&day.said).secondary(),
            ))
            .padding((16.0, 8.0)),
            field,
        ))
        .spacing(0.0),
    )
    .size(1100.0, 520.0)
}

/// A day of `many` visits.
fn day(many: usize) -> Day {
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
    Day {
        lanes,
        visits,
        scale: 120.0,
        origin: (7.5, -0.5),
        size: (1100.0, 440.0),
        said: "Press a visit, or an empty lane to book".to_owned(),
    }
}

fn main() -> Result<(), Fault> {
    let many: usize = std::env::args()
        .nth(1)
        .and_then(|count| count.parse().ok())
        .unwrap_or(24);
    run(day(many), view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};
    use pamba_windows::view::{KeyboardKey, Landed, Shortcut};

    use super::{day, view};

    const FIRST: &str = "Client 1, Cut, 08:00 to 08:15";

    #[test]
    fn a_visit_taken_in_hand_stands_on_the_quarter_hour_nearest_where_she_lets_go()
    -> Result<(), Missed> {
        let mut day = Tester::new(day(3), view);
        // Let go with its beginning at ten to nine in the third lane: the nearest quarter is
        // a quarter to.
        day.carry_to(FIRST, "The day", Landed::at(8.0 + 50.0 / 60.0, 2.1))?;
        assert!(day.says("Client 1 moved to 08:45"));
        assert_eq!(day.program().visits[0].lane, 2);
        assert_eq!(day.problems(), []);
        Ok(())
    }

    #[test]
    fn the_day_answers_where_a_visit_would_stand_before_she_lets_go_and_why_not()
    -> Result<(), Missed> {
        let mut day = Tester::new(day(3), view);
        // Over ten to nine in Baraka's lane, where nobody is seen then.
        let over = day.carried_over(FIRST, "The day", Landed::at(9.0 + 50.0 / 60.0, 1.1))?;
        assert_eq!(over.said(), Some("09:45 with Baraka"));
        assert_eq!(over.room(), Some((9.75, 1.0, 0.25, 1.0)));
        // Over the second client's own three quarters of an hour.
        let over = day.carried_over(FIRST, "The day", Landed::at(9.0, 1.0))?;
        assert!(over.refuses());
        assert_eq!(over.said(), Some("Baraka has Client 2 until 09:30"));
        // Before the house opens. Let go there, nothing is sent and the case is told why.
        let early = day.carry_to(FIRST, "The day", Landed::at(7.0, 0.0));
        assert!(matches!(
            early,
            Err(Missed::NotHere { ref why, .. }) if why == "The house opens at 08:00"
        ));
        assert!(!day.says("moved"));
        Ok(())
    }

    #[test]
    fn alt_with_an_arrow_moves_the_visit_the_keyboard_stands_on() -> Result<(), Missed> {
        let mut day = Tester::new(day(3), view);
        day.strike_on(FIRST, Shortcut::alt(KeyboardKey::Right))?;
        assert!(day.says("Client 1 moved to 08:15"));
        day.strike_on(
            "Client 1, Cut, 08:15 to 08:30",
            Shortcut::alt(KeyboardKey::Down),
        )?;
        assert_eq!(day.program().visits[0].lane, 1);
        Ok(())
    }
}
