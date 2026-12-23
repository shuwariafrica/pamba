//! Two lines of a front desk's "now" list - a client's name, who performs, the time, an act and a
//! mark - in a pane whose width the presses above set: who performs stands beside the name where it
//! fits and beneath it, whole, where it does not.

#![cfg_attr(windows, windows_subsystem = "windows")]

use pamba::{Never, Pressed, Program};

/// How wide the pane of lines stands, in effective pixels: wide enough for every fact beside its
/// name, wide enough for a short one only, and too narrow for any.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    Wide,
    Middle,
    Narrow,
}

impl Pane {
    const fn width(self) -> f64 {
        match self {
            Self::Wide => 600.0,
            Self::Middle => 400.0,
            Self::Narrow => 280.0,
        }
    }
}

struct Lines {
    pane: Pane,
    /// Whether the first line's performer has the longer name.
    longer: bool,
}

#[derive(Clone)]
enum Message {
    Pane(Pane),
    ChangePerformer,
}

impl Program for Lines {
    type Message = Message;
    type Effect = Never;
    type Subscription = Never;
    type Moment = ();

    fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
        match message {
            Message::Pane(pane) => self.pane = pane,
            Message::ChangePerformer => self.longer = !self.longer,
        }
        Vec::new()
    }
}

// No control here is wired as a press, so no press waits on what it asked for.
impl Pressed for Lines {
    type Place = Never;

    fn answered(&self) -> bool {
        true
    }
}

#[cfg(windows)]
fn view(lines: &Lines, messages: &pamba_windows::Messages<Message>) -> pamba_windows::Window {
    use pamba_windows::ui::{Border, Button, StackPanel, TextBlock, View, fact_line};

    let line = |name: &str, performer: &str, time: &str| -> View {
        fact_line(
            TextBlock::new().text(name),
            TextBlock::new().text(performer),
            [
                TextBlock::new().text(time).into(),
                Button::new().content("Check in").into(),
                TextBlock::new().text("...").into(),
            ],
        )
        .spacing(12.0)
        .into()
    };
    let performer = if lines.longer {
        "Wanjiku Achieng Otieno"
    } else {
        "Juma"
    };
    let presses = StackPanel::new().spacing(8.0).children((
        Button::new()
            .on_click(messages.message(Message::Pane(Pane::Wide)))
            .content("Wide"),
        Button::new()
            .on_click(messages.message(Message::Pane(Pane::Middle)))
            .content("Middle"),
        Button::new()
            .on_click(messages.message(Message::Pane(Pane::Narrow)))
            .content("Narrow"),
        Button::new()
            .on_click(messages.message(Message::ChangePerformer))
            .content("Change who performs"),
    ));
    let pane =
        Border::new()
            .width(lines.pane.width())
            .content(StackPanel::new().spacing(8.0).children((
                line("Joyce Wambui", performer, "14:00"),
                line(
                    "Esther Chebet",
                    "with Joseph Mwangi, room 2, after the facial",
                    "15:30",
                ),
            )));
    let content = StackPanel::new().spacing(16.0).children((presses, pane));
    pamba_windows::Window::new(content).title("lines")
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    let lines = Lines {
        pane: Pane::Wide,
        longer: false,
    };
    pamba_windows::run(lines, Vec::new(), (), view)
}

#[cfg(not(windows))]
fn main() {
    // The program is platform-free and its window is Windows': elsewhere it is only stepped.
    let mut lines = Lines {
        pane: Pane::Wide,
        longer: false,
    };
    lines.update(Message::Pane(Pane::Middle), &());
    lines.update(Message::Pane(Pane::Narrow), &());
    lines.update(Message::ChangePerformer, &());
    println!(
        "a pane {} wide, the longer performer: {}",
        lines.pane.width(),
        lines.longer
    );
}
