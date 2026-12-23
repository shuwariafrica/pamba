//! A program that is there when its window is shut, and that Windows knows by its own name.
//! Orders arrive while she works elsewhere: Windows tells her of each under the program's name,
//! with a press that opens that order, the taskbar counts them, and the program's icon stands
//! beside the clock. Shutting the window hides it. Started again while it runs, the one that
//! runs comes to the front. What she left, the order she was reading and where the window
//! stood, is kept in a file and stands again at the next start.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::time::Duration;

use pamba_windows::view::{Element as _, Menu, TextStyle, View, button, column, each, split, text};
use pamba_windows::{
    App, Fault, Notification, Performer, Placement, Program, Request, Running, Sender, Tray,
    Window, app, hide, quit, show, withdraw,
};

/// What is kept from one run to the next.
#[derive(Clone, Debug, Default, PartialEq)]
struct Left {
    /// The order she was reading, by its number.
    reading: Option<u32>,
    list_width: Option<f64>,
    placement: Option<Placement>,
}

impl Left {
    /// One line a thing: what a person could read and mend by hand.
    fn written(&self) -> String {
        let mut lines = Vec::new();
        if let Some(reading) = self.reading {
            lines.push(format!("reading {reading}"));
        }
        if let Some(width) = self.list_width {
            lines.push(format!("list {width}"));
        }
        if let Some(at) = self.placement {
            lines.push(format!(
                "window {} {} {} {} {}",
                at.x, at.y, at.width, at.height, at.maximized
            ));
        }
        lines.join("\n")
    }

    /// What `text` holds of it. A line that says nothing known is passed over, so a file
    /// written by a later version, or half written, still opens.
    fn read(text: &str) -> Self {
        let mut left = Self::default();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("reading") => left.reading = words.next().and_then(|n| n.parse().ok()),
                Some("list") => left.list_width = words.next().and_then(|n| n.parse().ok()),
                Some("window") => {
                    let mut number = || words.next().and_then(|n| n.parse::<i32>().ok());
                    if let (Some(x), Some(y), Some(width), Some(height)) =
                        (number(), number(), number(), number())
                    {
                        left.placement = Some(Placement {
                            x,
                            y,
                            width,
                            height,
                            maximized: words.next() == Some("true"),
                        });
                    }
                }
                _ => {}
            }
        }
        left
    }
}

struct Inbox {
    orders: Vec<(u32, String)>,
    left: Left,
    /// Whether she works in the window now.
    active: bool,
    /// Whether the window is shut and the program stands beside the clock alone.
    shut: bool,
    /// How many orders arrived that she has not yet come back to.
    unseen: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Arrived(u32, String),
    Read(u32),
    ListWidth(f64),
    Placed(Placement),
    Active(bool),
    /// She shut the window.
    Shut,
    /// She asked for the window: by the icon, its menu, or a later start of the program.
    Open,
    /// She pressed a notification or took a task, which carried these words.
    Asked(String),
    Quit,
}

#[derive(Debug, PartialEq)]
enum Effect {
    Window(Request),
    /// What she left, to be written where it is kept.
    Keep(String),
}

/// What the program attends to while it runs.
#[derive(Clone, Debug, PartialEq)]
enum Watch {
    /// Orders, as they arrive.
    Orders,
}

impl Inbox {
    fn new(left: Left) -> Self {
        Self {
            orders: vec![(1, "2 loaves, 1 cake".to_owned())],
            left,
            active: true,
            shut: false,
            unseen: 0,
        }
    }

    fn keep(&self) -> Effect {
        Effect::Keep(self.left.written())
    }
}

impl Program for Inbox {
    type Message = Message;
    type Effect = Effect;
    type Subscription = Watch;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Arrived(number, what) => {
                let told = format!("Order {number}: {what}");
                self.orders.push((number, what));
                // She is told only where she is not looking.
                if self.active && !self.shut {
                    return Vec::new();
                }
                self.unseen += 1;
                let shown = Notification::new("A new order", told)
                    .carries(format!("order:{number}"))
                    .tag(format!("order:{number}"))
                    .button("Open it", format!("order:{number}"))
                    .button("Later", "later")
                    .show();
                vec![Effect::Window(shown)]
            }
            // An order she reads in the window no longer waits for her in Windows' centre.
            Message::Read(number) => {
                self.left.reading = Some(number);
                vec![
                    Effect::Window(withdraw(format!("order:{number}"))),
                    self.keep(),
                ]
            }
            Message::ListWidth(width) => {
                self.left.list_width = Some(width);
                vec![self.keep()]
            }
            Message::Placed(at) => {
                self.left.placement = Some(at);
                vec![self.keep()]
            }
            Message::Active(active) => {
                self.active = active;
                if active {
                    self.unseen = 0;
                }
                Vec::new()
            }
            // Shut, the program stays beside the clock and goes on taking orders.
            Message::Shut => {
                self.shut = true;
                vec![Effect::Window(hide())]
            }
            Message::Open => {
                self.shut = false;
                self.unseen = 0;
                self.left.reading = self.orders.last().map(|(number, _)| *number);
                vec![Effect::Window(show()), self.keep()]
            }
            // "Later" leaves the window where it is.
            Message::Asked(carried) if carried == "later" => Vec::new(),
            // What she pressed says which order: that one is shown, or else the newest.
            Message::Asked(carried) => {
                let asked = carried
                    .strip_prefix("order:")
                    .and_then(|number| number.parse().ok())
                    .filter(|asked| self.orders.iter().any(|(number, _)| number == asked));
                self.shut = false;
                self.unseen = 0;
                self.left.reading = asked.or(self.orders.last().map(|(number, _)| *number));
                vec![Effect::Window(show()), self.keep()]
            }
            Message::Quit => vec![Effect::Window(quit())],
        }
    }

    fn subscriptions(&self) -> Vec<Watch> {
        vec![Watch::Orders]
    }
}

fn view(inbox: &Inbox) -> Window<Message> {
    let orders = column(each(inbox.orders.iter().rev().map(|(number, what)| {
        button(column((
            text(format!("Order {number}")).strong(),
            text(what).caption().secondary(),
        )))
        .bare()
        .on_press(Message::Read(*number))
        .key(*number)
    })))
    .padding(8.0);
    let reading: View<Message> = inbox
        .orders
        .iter()
        .find(|(number, _)| Some(*number) == inbox.left.reading)
        .map_or_else(
            || text("Choose an order").secondary().centered().into(),
            |(number, what)| {
                column((
                    text(format!("Order {number}")).style(TextStyle::Title),
                    text(what),
                ))
                .padding(20.0)
                .into()
            },
        );
    let mut window = Window::new(
        "Orders",
        split(orders, reading)
            .size(inbox.left.list_width.unwrap_or(260.0))
            .limits(180.0..=420.0)
            .on_resize(Message::ListWidth)
            .name("Width of the orders"),
    )
    .size(760.0, 480.0)
    .on_placement(Message::Placed)
    .on_active(Message::Active)
    .on_close(Message::Shut)
    .on_notification(|carried| Message::Asked(carried.to_owned()))
    .tasks([("newest", "Newest order")], |carried| {
        Message::Asked(carried.to_owned())
    })
    .on_launch(|_| Message::Open)
    .waiting(inbox.unseen, "orders have arrived")
    .tray(
        Tray::new(format!("Orders: {} today", inbox.orders.len()))
            .on_press(Message::Open)
            .menu(
                Menu::new()
                    .item("Open", Message::Open)
                    .separator()
                    .item("Quit", Message::Quit),
            ),
    );
    if let Some(at) = inbox.left.placement {
        window = window.placement(at);
    }
    window
}

/// Where what she left is kept, and what stands in for a kitchen's orders.
struct Shop {
    kept: Option<PathBuf>,
    /// How long between one order and the next.
    every: Duration,
}

impl Performer<Inbox> for Shop {
    fn perform(&mut self, effect: Effect, _messages: &Sender<Message>) {
        match effect {
            Effect::Window(request) => request.perform(),
            Effect::Keep(written) => {
                // Not kept, she begins the next run as a first one: nothing she is owed is lost.
                if let Some(kept) = &self.kept {
                    let _ = std::fs::write(kept, written);
                }
            }
        }
    }

    fn subscribe(&mut self, watch: &Watch, messages: Sender<Message>) -> Running {
        match watch {
            // A source that never ends runs on a thread of its own, and ends when its sending
            // is refused: once the watch is stopped or the program has ended.
            Watch::Orders => {
                let every = self.every;
                std::thread::spawn(move || {
                    let whats = ["6 rolls", "1 birthday cake", "12 buns", "3 loaves"];
                    for number in 2_u32.. {
                        std::thread::sleep(every);
                        let what = whats.get(number as usize % whats.len()).copied();
                        let arrived = Message::Arrived(number, what.unwrap_or("").to_owned());
                        if messages.send(arrived).is_err() {
                            return;
                        }
                    }
                });
                Running::new(|| {})
            }
        }
    }
}

/// Where what she left is kept: a file among the program's own in her account.
fn kept() -> Option<PathBuf> {
    let folder = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)?
        .join("PambaInbox");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join("left.txt"))
}

/// The program as it is run and as it is tested, taking up what was `left`.
fn inbox(left: Left, shop: Shop) -> App<Inbox, Shop> {
    app(Inbox::new(left), view)
        .performer(shop)
        .identity("example.pamba.inbox", "Orders")
}

fn main() -> Result<(), Fault> {
    let kept = kept();
    let left = kept
        .as_ref()
        .and_then(|kept| std::fs::read_to_string(kept).ok())
        .map_or_default(|text| Left::read(&text));
    let every = std::env::args()
        .nth(1)
        .and_then(|seconds| seconds.parse().ok())
        .map_or(Duration::from_secs(20), Duration::from_secs);
    inbox(left, Shop { kept, every }).run()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use pamba_windows::Placement;
    use pamba_windows::test::Missed;

    use super::{Left, Message, Shop, inbox};

    fn shop() -> Shop {
        Shop {
            kept: None,
            every: Duration::from_secs(3600),
        }
    }

    #[test]
    fn shut_it_stays_and_tells_her_of_what_arrives_and_a_press_of_the_notice_brings_it_back()
    -> Result<(), Missed> {
        let mut inbox = inbox(Left::default(), shop()).test();
        // In front of her, an order is shown and nothing is told.
        inbox.tell(Message::Arrived(2, "6 rolls".into()))?;
        assert_eq!(inbox.notifications(), []);

        inbox.close_window()?;
        assert!(inbox.hidden() && !inbox.ended());
        inbox.tell(Message::Arrived(3, "12 buns".into()))?;
        let told: Vec<_> = inbox
            .notifications()
            .iter()
            .map(|shown| (shown.title(), shown.words()))
            .collect();
        assert_eq!(told, [("A new order", "Order 3: 12 buns")]);
        assert_eq!(inbox.program().unseen, 1);

        // A second order arrives; she presses the first one's button, and it is the first
        // that is shown.
        inbox.tell(Message::Arrived(4, "3 loaves".into()))?;
        assert_eq!(inbox.notifications().len(), 2);
        inbox.press_notification_button("Later")?;
        assert!(inbox.hidden());
        inbox.press_notification()?;
        assert!(!inbox.hidden());
        assert_eq!(inbox.program().left.reading, Some(3));
        assert_eq!(inbox.program().unseen, 0);
        assert_eq!(inbox.notifications(), []);

        // Started again while it runs, and by its task at the taskbar, it shows the newest.
        inbox.close_window()?;
        inbox.launch(&[])?;
        assert!(!inbox.hidden());
        inbox.take_task("Newest order")?;
        assert_eq!(inbox.program().left.reading, Some(4));

        inbox.close_window()?;
        inbox.take_from_tray("Quit")?;
        assert!(inbox.ended());
        Ok(())
    }

    #[test]
    fn what_she_left_is_written_whole_and_read_back_the_same() {
        let left = Left {
            reading: Some(7),
            list_width: Some(312.0),
            placement: Some(Placement {
                x: -1200,
                y: 40,
                width: 900,
                height: 600,
                maximized: true,
            }),
        };
        assert_eq!(Left::read(&left.written()), left);
        // A file half written, or of a later version, still opens.
        assert_eq!(
            Left::read("reading 4\nwindow 1 2\ncolour blue\n"),
            Left {
                reading: Some(4),
                ..Left::default()
            }
        );
    }

    #[test]
    fn the_program_begins_where_she_left_it() -> Result<(), Missed> {
        let left = Left {
            reading: Some(1),
            list_width: Some(300.0),
            placement: None,
        };
        let mut inbox = inbox(left, shop()).test();
        // The order she was reading stands open, and the edge where she left it.
        assert!(inbox.says("2 loaves, 1 cake"));
        inbox.drag("Width of the orders", (40.0, 0.0))?;
        assert_eq!(inbox.program().left.list_width, Some(340.0));
        assert_eq!(inbox.problems(), []);
        Ok(())
    }
}
