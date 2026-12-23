//! A board: jobs stand in lanes, and she carries a job from one lane onto another. Whoever uses
//! keys alone moves a job by Alt with an arrow, or by its menu.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba_windows::view::{
    Element as _, KeyboardKey, Menu, Shortcut, Surface, TextStyle, ThemeColor, View, button,
    column, each, row, surface, text,
};
use pamba_windows::{Fault, Program, Request, Window, focus, run};

const LANES: [&str; 3] = ["Waiting", "Under way", "Done"];

struct Board {
    /// Each job with the lane it stands in.
    jobs: Vec<(&'static str, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// The job at a place among the jobs goes to a lane.
    Move { job: usize, lane: usize },
}

/// What the program calls a job as it is drawn: its place among the jobs.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Job(usize);

impl Program for Board {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            Message::Move { job, lane } => {
                if let (Some(moved), true) = (self.jobs.get_mut(job), lane < LANES.len()) {
                    moved.1 = lane;
                }
                // The job is drawn in another lane, and the keyboard goes there with it.
                vec![focus(Job(job))]
            }
        }
    }
}

const LANE: Surface = Surface::new()
    .ground(ThemeColor::GroundSecondary)
    .corners(8.0)
    .padding(12.0);

/// A job: carried by hand, and moved by Alt with an arrow or by its menu.
fn job(at: usize, name: &str, lane: usize) -> View<Message> {
    let to = |lane: usize| Message::Move { job: at, lane };
    let mut menu = Menu::new();
    for (other, called) in LANES.iter().enumerate() {
        menu = menu.item_if(other != lane, format!("Move to {called}"), to(other));
    }
    button(text(name))
        .carries(at)
        .on_key(Shortcut::alt(KeyboardKey::Left), to(lane.saturating_sub(1)))
        .on_key(Shortcut::alt(KeyboardKey::Right), to(lane + 1))
        .menu(menu)
        .name(format!(
            "{name}, {}",
            LANES.get(lane).copied().unwrap_or("")
        ))
        .key(at)
        .id(Job(at))
        .into()
}

fn view(board: &Board) -> Window<Message> {
    let lanes = LANES.iter().enumerate().map(|(lane, called)| {
        let here = board
            .jobs
            .iter()
            .enumerate()
            .filter(move |(_, (_, stands))| *stands == lane)
            .map(move |(at, (name, _))| job(at, name, lane));
        surface(
            LANE,
            column((text(*called).style(TextStyle::Strong), each(here))).spacing(8.0),
        )
        // A lane takes a job let go anywhere on it.
        .accepts(move |job: &usize| Some(Message::Move { job: *job, lane }))
        .name(format!("{called} lane"))
        .grow(1.0)
        .min_height(320.0)
    });
    Window::new(
        "Board",
        row(each(lanes))
            .align(pamba_windows::view::Align::Start)
            .spacing(12.0)
            .padding(16.0),
    )
    .size(720.0, 420.0)
}

fn board() -> Board {
    Board {
        jobs: vec![("Hem trousers", 0), ("Take in a dress", 0), ("New zip", 1)],
    }
}

fn main() -> Result<(), Fault> {
    run(board(), view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};
    use pamba_windows::view::{KeyboardKey, Shortcut};

    use super::{board, view};

    #[test]
    fn a_job_carried_onto_a_lane_stands_in_it() -> Result<(), Missed> {
        let mut board = Tester::new(board(), view);
        board.carry("Hem trousers, Waiting", "Done lane")?;
        assert_eq!(board.program().jobs[0], ("Hem trousers", 2));
        // Nothing she moves by hand is closed to whoever uses keys alone.
        assert_eq!(board.problems(), []);
        Ok(())
    }

    #[test]
    fn keys_and_the_menu_move_a_job_as_a_hand_does() -> Result<(), Missed> {
        let mut board = Tester::new(board(), view);
        board.strike_on("New zip, Under way", Shortcut::alt(KeyboardKey::Right))?;
        assert_eq!(board.program().jobs[2].1, 2);
        // The next key is for the same job.
        assert_eq!(board.focused().as_deref(), Some("New zip, Done"));
        board.take("New zip, Done", "Move to Waiting")?;
        assert_eq!(board.program().jobs[2].1, 0);
        // The lane a job stands in is offered and cannot be taken.
        assert!(matches!(
            board.take("New zip, Waiting", "Move to Waiting"),
            Err(Missed::Unable { .. })
        ));
        Ok(())
    }
}
