//! A price list kept in a file of comma-separated values. It is opened and saved by Windows' own
//! dialogs, a price is changed beside the list, the list is printed, and she is asked before
//! what she changed is lost.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use pamba_windows::view::{
    Column, Element as _, Selection, Severity, Shortcut, View, button, column, document, notice,
    number_field, row, table, text,
};
use pamba_windows::{
    App, Dialog, Fault, FileType, Open, Opened, Performer, Printer, Program, Request, Save, Sender,
    Unchosen, Unopened, Unprinted, Window, app, open_file, print, quit, save_file,
};

#[derive(Clone, Debug, PartialEq)]
struct Item {
    name: String,
    price: f64,
}

/// What she was about to do when she was asked about her changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaving {
    ForAnother,
    ForGood,
}

#[derive(Default)]
struct Prices {
    items: Rc<[Item]>,
    /// Where the list is kept, once it was opened or saved.
    file: Option<PathBuf>,
    changed: bool,
    chosen: Selection,
    asked: Option<Leaving>,
    /// What she goes on to once the list is saved.
    then: Option<Leaving>,
    said: Option<(Severity, String)>,
    /// The list as it goes to paper, while it is printed.
    paper: Option<Arc<[u8]>>,
}

#[derive(Clone)]
enum Message {
    Open,
    Opened(Result<Option<Opened>, Unopened>),
    Choose(Selection),
    Price(Option<f64>),
    Save,
    SaveAt(Result<Option<PathBuf>, Unchosen>),
    Saved(Result<(), String>),
    Print,
    Printed(Result<(), Unprinted>),
    Close,
    SaveFirst,
    LeaveUnsaved,
    Stay,
    Seen,
}

#[derive(Debug, PartialEq)]
enum Effect {
    AskWhichToOpen,
    AskWhereToSave,
    Write(PathBuf, String),
    Print,
    Window(Request),
}

/// The list on paper, by which it is asked to be printed.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Paper;

/// The items of a file's lines: a name, a comma and a price. A line that is not so is passed over.
fn read(bytes: &[u8]) -> Vec<Item> {
    let item = |line: &str| {
        let (name, price) = line.rsplit_once(',')?;
        Some(Item {
            name: name.trim().to_owned(),
            price: price.trim().parse().ok()?,
        })
    };
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(item)
        .collect()
}

fn written(items: &[Item]) -> String {
    let line = |item: &Item| format!("{},{:.2}\n", item.name, item.price);
    items.iter().map(line).collect()
}

fn page(items: &[Item]) -> String {
    let safe = |name: &str| name.replace('&', "&amp;").replace('<', "&lt;");
    let line = |item: &Item| format!("<p>{}: {:.2}</p>", safe(&item.name), item.price);
    let lines: String = items.iter().map(line).collect();
    format!("<h1>Prices</h1>{lines}")
}

impl Prices {
    fn go(leaving: Leaving) -> Vec<Effect> {
        vec![match leaving {
            Leaving::ForAnother => Effect::AskWhichToOpen,
            Leaving::ForGood => Effect::Window(quit()),
        }]
    }

    /// She goes on at once where nothing would be lost by it, and is asked first where it would.
    fn leave(&mut self, leaving: Leaving) -> Vec<Effect> {
        if self.changed {
            self.asked = Some(leaving);
            return Vec::new();
        }
        Self::go(leaving)
    }

    fn save(&self) -> Vec<Effect> {
        vec![match &self.file {
            Some(file) => Effect::Write(file.clone(), written(&self.items)),
            None => Effect::AskWhereToSave,
        }]
    }

    /// What went wrong is said, and whatever waited for it is not done.
    fn failed(&mut self, why: String) {
        self.then = None;
        self.said = Some((Severity::Error, why));
    }
}

impl Program for Prices {
    type Message = Message;
    type Effect = Effect;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Open => return self.leave(Leaving::ForAnother),
            Message::Close => return self.leave(Leaving::ForGood),
            Message::Opened(Ok(Some(opened))) => {
                *self = Self {
                    items: read(&opened.bytes).into(),
                    file: Some(opened.path),
                    ..Self::default()
                };
            }
            Message::Opened(Ok(None)) => {}
            Message::Opened(Err(why)) => self.failed(why.to_string()),
            Message::Choose(chosen) => self.chosen = chosen,
            Message::Price(price) => {
                let mut items = self.items.to_vec();
                let chosen = self.chosen.first().and_then(|at| items.get_mut(at));
                if let (Some(item), Some(price)) = (chosen, price) {
                    item.price = price;
                    self.items = items.into();
                    self.changed = true;
                }
            }
            Message::Save => return self.save(),
            Message::SaveAt(Ok(Some(file))) => {
                self.file = Some(file);
                return self.save();
            }
            Message::SaveAt(Ok(None)) => self.then = None,
            Message::SaveAt(Err(why)) => self.failed(why.to_string()),
            Message::Saved(Ok(())) => {
                self.changed = false;
                self.said = Some((Severity::Success, "Saved".to_owned()));
                return self.then.take().map_or_else(Vec::new, Self::go);
            }
            Message::Saved(Err(why)) => self.failed(format!("Not saved: {why}")),
            Message::Print => {
                self.paper = Some(page(&self.items).into_bytes().into());
                return vec![Effect::Print];
            }
            Message::Printed(came) => {
                self.paper = None;
                self.said = Some(match came {
                    Ok(()) => (Severity::Success, "Sent to the printer".to_owned()),
                    Err(why) => (Severity::Error, why.to_string()),
                });
            }
            Message::SaveFirst => {
                self.then = self.asked.take();
                return self.save();
            }
            Message::LeaveUnsaved => return self.asked.take().map_or_else(Vec::new, Self::go),
            Message::Stay => self.asked = None,
            Message::Seen => self.said = None,
        }
        Vec::new()
    }
}

/// Carries out what the rules asked for. What comes of each goes back as a message.
fn perform(effect: Effect, messages: &Sender<Message>) {
    let prices = || FileType::new("Prices", ["csv"]);
    match effect {
        Effect::AskWhichToOpen => {
            let open = Open::new(1_000_000).file_type(prices());
            open_file(&open, messages, Message::Opened);
        }
        Effect::AskWhereToSave => {
            let save = Save::new("Prices.csv").file_type(prices());
            save_file(&save, messages, Message::SaveAt);
        }
        // The disk is waited for off the window's thread.
        Effect::Write(file, lines) => messages.spawn(move || {
            Message::Saved(std::fs::write(file, lines).map_err(|why| why.to_string()))
        }),
        Effect::Print => print(Paper, Printer::Default, messages, Message::Printed),
        Effect::Window(request) => request.perform(),
    }
}

fn view(prices: &Prices) -> Window<Message> {
    let items = Rc::clone(&prices.items);
    let list = table(
        [
            Column::new("Item"),
            Column::new("Price").figures().width(120.0),
        ],
        items.len(),
        move |at| -> Vec<View<Message>> {
            items.get(at).map_or_else(Vec::new, |item| {
                vec![
                    text(&item.name).into(),
                    text(format!("{:.2}", item.price)).into(),
                ]
            })
        },
    )
    .name("Prices")
    .selected(&prices.chosen)
    .on_select(Message::Choose)
    .grow(1.0);
    let chosen = prices.chosen.first().and_then(|at| prices.items.get(at));
    let price = chosen.map(|item| {
        number_field(Some(item.price))
            .label(format!("Price of {}", item.name))
            .range(0.0..=1_000_000.0)
            .on_change(Message::Price)
            .width(240.0)
    });
    let paper = prices.paper.as_ref().map(|paper| {
        document(Arc::clone(paper))
            .name("The list on paper")
            .id(Paper)
            .height(160.0)
    });
    let called = prices.file.as_deref().and_then(|file| file.file_name());
    let called = called.map_or("Prices".into(), |name| name.to_string_lossy());
    let changed = if prices.changed { ", not saved" } else { "" };
    Window::new(
        format!("{called}{changed}"),
        column((
            row((
                button("Open").on_press(Message::Open),
                button("Save").on_press_if(prices.changed, Message::Save),
                button("Print").on_press_if(!prices.items.is_empty(), Message::Print),
            )),
            prices
                .said
                .as_ref()
                .map(|(how, said)| notice(*how, "", said).on_close(Message::Seen)),
            list,
            price,
            paper,
        ))
        .spacing(12.0)
        .padding(16.0),
    )
    .size(640.0, 560.0)
    .shortcut(Shortcut::ctrl('O'), Message::Open)
    .shortcut(Shortcut::ctrl('S'), Message::Save)
    .on_close(Message::Close)
    .dialog(prices.asked.map(|_| {
        Dialog::new(
            "Save the prices you changed?",
            "They are lost where they are not saved.",
            "Go back",
            Message::Stay,
        )
        .primary("Save", Message::SaveFirst)
        .secondary("Don't save", Message::LeaveUnsaved)
    }))
}

/// The program as it is run and as it is tested.
fn prices() -> App<Prices, impl Performer<Prices>> {
    app(Prices::default(), view).perform(perform)
}

fn main() -> Result<(), Fault> {
    prices().run()
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::Missed;
    use pamba_windows::view::Shortcut;
    use pamba_windows::{Opened, Program as _, quit};

    use super::{Effect, Message, Prices, prices};

    fn opened() -> Message {
        Message::Opened(Ok(Some(Opened {
            path: "prices.csv".into(),
            bytes: b"Bread, 120\nno price\nMilk,65.5".to_vec(),
        })))
    }

    #[test]
    fn a_price_is_changed_in_its_row_and_printed() -> Result<(), Missed> {
        let mut window = prices().test();
        window.tell(opened())?;
        window.select("Prices", [1])?;
        window.set_number("Price of Milk", Some(70.0))?;
        assert!(window.says("70.00") && window.says("120.00"));
        assert_eq!(window.problems(), []);
        window.press("Print")?;
        assert_eq!(window.printed(), ["Paper"]);
        Ok(())
    }

    #[test]
    fn she_is_asked_before_her_changes_go_and_may_go_back() -> Result<(), Missed> {
        let mut window = prices().test();
        window.tell(opened())?;
        window.select("Prices", [0])?;
        window.set_number("Price of Bread", Some(130.0))?;
        window.close_window()?;
        window.press("Go back")?;
        assert!(!window.ended() && window.says("130.00"));
        window.strike(Shortcut::ctrl('O'))?;
        assert!(window.says("Save the prices you changed?"));
        window.press("Go back")?;
        window.close_window()?;
        window.press("Don't save")?;
        assert!(window.ended());
        Ok(())
    }

    #[test]
    fn a_list_saved_on_her_way_out_is_written_first_and_a_failure_keeps_her_there() {
        let mut prices = Prices::default();
        let _ = prices.update(opened());
        prices.changed = true;
        assert_eq!(prices.update(Message::Close), []);
        let write = Effect::Write("prices.csv".into(), "Bread,120.00\nMilk,65.50\n".to_owned());
        assert_eq!(prices.update(Message::SaveFirst), [write]);
        assert_eq!(prices.update(Message::Saved(Err("full".to_owned()))), []);
        assert!(prices.changed);
        let _ = prices.update(Message::Close);
        let _ = prices.update(Message::SaveFirst);
        let gone = prices.update(Message::Saved(Ok(())));
        assert_eq!(gone, [Effect::Window(quit())]);
    }
}
