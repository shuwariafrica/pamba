//! A visit is carried by hand to another hour, and a place answers as it passes over.
//!
//! The window holds, from its top: a press that turns the day as a visit is held over it, the
//! visits drawn anew; a shelf that takes products and no visits; the products, one of which another
//! program is given and one kept from it; a strip of tabs she puts in order, each a product she
//! carries too; and a day that scrolls, its hours 80 high, with two visits, each a press that opens
//! it. The day takes a visit at the hour nearest its start, and refuses it at 12:00. Each press,
//! beginning, landing, rest and end is appended, a line each, to the file the first argument names.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("carry shows things carried by hand in a window, and runs on Windows alone");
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

    use pamba::table::Kind;
    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Area, Border, Button, Canvas, Grid, HorizontalAlignment, KeyedView, Landing, Orientation,
        Over, ScrollViewer, StackPanel, TabView, TabViewItem, TextBlock, ThemeBrush, Thickness,
        View, WindowPlacement, WindowVisuals, carrying, taking,
    };
    use pamba_windows::{Copied, Fault, Messages, Window};

    const HOUR: f64 = 80.0;
    const HOURS: u8 = 16;
    const FIRST: u8 = 6;
    const NOON: u8 = 12;

    /// A visit, by its place in the day's.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Visit(usize);

    /// A product, by its name.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Product(&'static str);

    struct Day {
        visits: [(&'static str, u8); 2],
        turned: u32,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Moved(Visit, u8),
        Turned,
        Said(String),
    }

    impl Program for Day {
        type Message = Message;
        type Effect = String;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<String> {
            vec![match message {
                Message::Moved(Visit(at), hour) => {
                    if let Some(visit) = self.visits.get_mut(at) {
                        visit.1 = hour;
                    }
                    format!("moved {at} to {hour}:00")
                }
                Message::Turned => {
                    self.turned += 1;
                    format!("turned {}", self.turned)
                }
                Message::Said(line) => line,
            }]
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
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

        fn perform(&mut self, line: String, _messages: &Sender<Message>) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn hour(name: &str) -> impl Fn(u8) -> String {
        let name = name.to_owned();
        move |hour| format!("{name} {hour}:00")
    }

    fn visit(at: usize, name: &str, from: u8, messages: &Messages<Message>) -> View {
        let card = Button::new()
            .content(name)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .height(HOUR)
            .width(300.0)
            .on_click(messages.message(Message::Said(format!("opened {name}"))));
        let began = messages.message(Message::Said(format!("began {name}")));
        let ended = messages.callback(|landed| Message::Said(format!("ended, taken {landed}")));
        let top = f64::from(from.saturating_sub(FIRST)) * HOUR;
        Border::new()
            .margin(Thickness::new(60.0, top, 0.0, 0.0))
            .content(carrying(card, Visit(at)).on_began(began).on_ended(ended))
            .into()
    }

    fn day(day: &Day, messages: &Messages<Message>) -> View {
        let names = day.visits.map(|(name, _)| name);
        let over = move |over: &Over<'_, Visit>| {
            let last = f64::from(HOURS - 1);
            let row = (over.stands.y / HOUR).round().clamp(0.0, last);
            let to = (0..HOURS).find(|at| f64::from(*at) >= row)? + FIRST;
            let said = hour(names.get(over.thing.0)?)(to);
            let stands = Area {
                x: 60.0,
                y: row * HOUR,
                ..over.stands
            };
            Some(if to == NOON {
                Landing::refused("Closed at 12:00")
            } else {
                Landing::new(Message::Moved(*over.thing, to), said).outline(stands)
            })
        };
        let hours = (0..HOURS).map(|at| {
            Border::new()
                .margin(Thickness::new(0.0, f64::from(at) * HOUR, 0.0, 0.0))
                .content(TextBlock::new().text(format!("{}:00", at + FIRST)))
                .into()
        });
        let visits = (0..)
            .zip(day.visits)
            .map(|(at, (name, from))| visit(at, name, from, messages));
        let drawn = Border::new()
            .background(ThemeBrush::SolidBackground)
            .height(f64::from(HOURS) * HOUR)
            .content(Canvas::new().children(hours.chain(visits).collect::<Vec<View>>()));
        // Each turn draws the day anew, so that a visit held through one leaves the window.
        let drawn = Grid::new().keyed_children([KeyedView::new(day.turned.to_string(), drawn)]);
        let landed = messages.callback(|message| message);
        ScrollViewer::new()
            .automation_name("The day")
            .content(taking(drawn, over, landed))
            .grid_row(2)
            .into()
    }

    fn product(name: &'static str, copied: Copied) -> View {
        let words = TextBlock::new().text(name);
        let card = Border::new()
            .background(ThemeBrush::CardBackground)
            .padding(Thickness::uniform(12.0))
            .content(words);
        carrying(card, Product(name)).copied(copied).into()
    }

    fn view(shown: &Day, messages: &Messages<Message>) -> Window {
        let turn = Button::new()
            .content(format!("Turned {} times", shown.turned))
            .on_click(messages.message(Message::Turned));
        let turns = taking(turn, |_: &Over<'_, Visit>| None::<Landing<Message>>, |_| {})
            .on_rested(messages.message(Message::Turned));
        let shelf = Border::new()
            .background(ThemeBrush::CardBackground)
            .padding(Thickness::uniform(12.0))
            .content(TextBlock::new().text("The shelf"));
        let shelf = taking(
            shelf,
            |over: &Over<'_, Product>| {
                let Product(name) = *over.thing;
                let whole = Area {
                    width: over.size.0,
                    height: over.size.1,
                    ..Area::default()
                };
                let said = Message::Said(format!("shelved {name}"));
                Some(Landing::new(said, format!("Add {name}")).outline(whole))
            },
            messages.callback(|message| message),
        );
        let soap = Copied::plain_rows(
            [("Product", Kind::Words), ("Left", Kind::Figures)],
            [["Soap", "12"]],
        );
        let above = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .margin(Thickness::uniform(12.0))
            .children([
                turns.into(),
                shelf.into(),
                product("Soap", soap),
                product("Kept oil", Copied::protected("Kept oil")),
            ]);
        let tabs: [View; 3] = ["Balm", "Candle", "Oil"].map(|name| {
            let ended = messages
                .callback(move |landed| Message::Said(format!("{name} ended, taken {landed}")));
            let header = carrying(TextBlock::new().text(name), Product(name)).on_ended(ended);
            TabViewItem::new()
                .header(header)
                .automation_name(name)
                .into()
        });
        let tabs = TabView::new()
            .is_add_tab_button_visible(false)
            .can_reorder_tabs(true)
            .tab_items(tabs)
            .grid_row(1);
        let content = Grid::new()
            .rows([
                pamba_windows::ui::GridLength::Auto,
                pamba_windows::ui::GridLength::Auto,
                pamba_windows::ui::GridLength::STAR,
            ])
            .children([above.into(), tabs.into(), day(shown, messages)]);
        Window::new(
            Border::new()
                .background(ThemeBrush::SolidBackground)
                .content(content),
        )
        .title("Carry")
        .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
            x: 100,
            y: 20,
            width: 560,
            height: 700,
            maximized: false,
        }))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("carry.log"), PathBuf::from);
        let day = Day {
            visits: [("Amina Said", 8), ("Joyce Wambui", 10)],
            turned: 0,
        };
        pamba_windows::run(day, Vec::new(), Hand { log }, view)
    }
}
