//! A place and a keyboard ask in a scrolling area the drawing that asks for them mounts, on a
//! desktop.
//!
//! The day is twelve hours of 80 view pixels in a scrolling area 520 high, with a place from the
//! fifth hour to the day's end over them: an empty border, Top-aligned, with a top margin. The
//! start asks for the place to be brought into view, and for the keyboard on the card under the
//! day, which is not the window's first stop; "Back" after "Away" drew the day away asks for the
//! place again. A card under the day opens a pane in the day's stead, and its step asks the keyboard onto
//! the pane's "Mark finished": Enter on the card takes the card out in the drawing that mounts the
//! pane. "Card asking nowhere" opens the pane and asks the keyboard to a place no drawing gives,
//! in a window that begins at "Mark finished"; "Card asking nowhere, beginning nowhere" does the
//! same in a window whose beginning no drawing gives either. "Online" stands where a band's mark
//! would. Each step is appended, a line each, to the file the
//! first argument names.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("brought runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::PathBuf;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, Grid, Orientation, ScrollViewer, StackPanel, TextBlock, Thickness,
        VerticalAlignment, View,
    };
    use pamba_windows::{Fault, Messages, Window};

    const HOUR: f64 = 80.0;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        AtHand,
        /// The card under the day, which the start asks the keyboard to: not the window's first
        /// stop.
        Card,
        Away,
        /// The opened pane's foremost act.
        Next,
        /// A place no drawing gives.
        Missing,
    }

    struct Day {
        shown: bool,
        opened: bool,
        /// Where the window says its keyboard begins.
        begins: Place,
    }

    #[derive(Clone, Copy, Debug)]
    enum Message {
        Away,
        Back,
        Open,
        /// Opens the pane and asks the keyboard to a place no drawing gives.
        OpenNowhere,
        /// As `OpenNowhere`, with the window's beginning a place no drawing gives either.
        OpenNowhereUnbegun,
    }

    #[derive(Debug)]
    enum Effect {
        Note(&'static str),
        Bring,
        Focus(Place),
    }

    impl Program for Day {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Away => {
                    self.shown = false;
                    vec![Effect::Note("away"), Effect::Focus(Place::Away)]
                }
                Message::Back => {
                    self.shown = true;
                    vec![Effect::Note("back"), Effect::Bring]
                }
                Message::Open => {
                    self.opened = true;
                    vec![Effect::Note("opened"), Effect::Focus(Place::Next)]
                }
                Message::OpenNowhere => {
                    self.opened = true;
                    vec![
                        Effect::Note("opened, asking nowhere"),
                        Effect::Focus(Place::Missing),
                    ]
                }
                Message::OpenNowhereUnbegun => {
                    self.opened = true;
                    self.begins = Place::Missing;
                    vec![
                        Effect::Note("opened, asking nowhere, beginning nowhere"),
                        Effect::Focus(Place::Missing),
                    ]
                }
            }
        }
    }

    impl Pressed for Day {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Day> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, _messages: &Sender<Message>) {
            match effect {
                Effect::Note(line) => {
                    if let Ok(mut file) =
                        OpenOptions::new().create(true).append(true).open(&self.log)
                    {
                        let _ = writeln!(file, "{line}");
                    }
                }
                Effect::Bring => pamba_windows::bring_into_view(Place::AtHand),
                Effect::Focus(place) => pamba_windows::focus(place),
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(day: &Day, messages: &Messages<Message>) -> Window {
        let press = |name: &'static str, message: Message| -> View {
            Button::new()
                .automation_name(name)
                .on_click(messages.message(message))
                .content(name)
                .into()
        };
        let presses = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(vec![
                Button::new()
                    .automation_name("Away")
                    .on_click(messages.message(Message::Away))
                    .element_ref(&pamba_windows::named(Place::Away))
                    .content("Away")
                    .into(),
                press("Back", Message::Back),
                press("Online", Message::Back),
            ]);
        let work: View = if day.opened {
            ScrollViewer::new()
                .height(300.0)
                .automation_name("The pane")
                .content(
                    Button::new()
                        .automation_name("Mark finished")
                        .element_ref(&pamba_windows::named(Place::Next))
                        .content("Mark finished"),
                )
                .into()
        } else if day.shown {
            let hours: Vec<View> = (8..20)
                .map(|hour| {
                    TextBlock::new()
                        .height(HOUR)
                        .automation_name(format!("{hour:02}:00"))
                        .text(format!("{hour:02}:00"))
                        .into()
                })
                .collect();
            let at_hand = pamba_windows::place(Place::AtHand, Border::new())
                .vertical_alignment(VerticalAlignment::Top)
                .margin(Thickness::new(0.0, 4.0 * HOUR, 0.0, 0.0))
                .height(8.0 * HOUR);
            let day: View = ScrollViewer::new()
                .height(520.0)
                .automation_name("The day")
                .content(Grid::new().children(vec![
                    StackPanel::new().children(hours).into(),
                    at_hand.into(),
                ]))
                .into();
            StackPanel::new()
                .spacing(8.0)
                .children(vec![
                    day,
                    Button::new()
                        .automation_name("Card")
                        .on_click(messages.message(Message::Open))
                        .element_ref(&pamba_windows::named(Place::Card))
                        .content("Card")
                        .into(),
                    press("Card asking nowhere", Message::OpenNowhere),
                    press(
                        "Card asking nowhere, beginning nowhere",
                        Message::OpenNowhereUnbegun,
                    ),
                ])
                .into()
        } else {
            TextBlock::new().text("Away from the day").into()
        };
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![presses.into(), work]),
        )
        .title("Brought")
        .begins_at(day.begins)
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("brought.log"), PathBuf::from);
        let hand = Hand { log };
        pamba_windows::run(
            Day {
                shown: true,
                opened: false,
                begins: Place::Next,
            },
            vec![Effect::Focus(Place::Card), Effect::Bring],
            hand,
            view,
        )
    }
}
