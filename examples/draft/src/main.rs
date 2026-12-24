//! What comes in from outside the program. An order is written to a supplier: files dropped on
//! the draft from Explorer, or pasted while she types, are attached to it, a picture pasted
//! from the clipboard among them; and the rows she copied out of a spreadsheet are pasted or
//! dropped onto the list of what is ordered, where she also types one thing at a time.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;

use pamba_windows::view::{
    Element as _, Flyout, Sign, TextStyle, View, button, card, column, each, icon, row, spacer,
    text, text_field,
};
use pamba_windows::{App, Fault, Program, Request, Window, announce, app};

#[derive(Default)]
struct Order {
    said: String,
    attached: Vec<PathBuf>,
    /// What is ordered: a thing and how many, as the spreadsheet's rows had them.
    lines: Vec<(String, String)>,
    /// One more thing, being typed.
    typed: String,
    /// Whether she is asked if all of what is ordered is to go.
    clearing: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Said(String),
    Attach(Vec<PathBuf>),
    Detach(usize),
    /// Rows as a spreadsheet copies them: a tab between cells, a line a row.
    Rows(String),
    Typed(String),
    Add,
    AskClear,
    Clear,
    Keep,
}

impl Program for Order {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            Message::Said(said) => self.said = said,
            Message::Attach(files) => {
                let before = self.attached.len();
                for file in files {
                    // A file attached twice is attached once.
                    if !self.attached.contains(&file) {
                        self.attached.push(file);
                    }
                }
                let more = self.attached.len() - before;
                return vec![announce(format!("{more} attached"))];
            }
            Message::Detach(at) if at < self.attached.len() => {
                self.attached.remove(at);
            }
            Message::Detach(_) => {}
            Message::Rows(rows) => {
                let read = rows.lines().filter_map(|line| {
                    let mut cells = line.split('\t').map(str::trim);
                    let thing = cells.next().filter(|thing| !thing.is_empty())?;
                    Some((thing.to_owned(), cells.next().unwrap_or("1").to_owned()))
                });
                let before = self.lines.len();
                self.lines.extend(read);
                let more = self.lines.len() - before;
                return vec![announce(format!("{more} rows added"))];
            }
            Message::Typed(typed) => self.typed = typed,
            Message::Add if self.typed.trim().is_empty() => {}
            Message::Add => {
                let thing = std::mem::take(&mut self.typed);
                self.lines.push((thing, "1".to_owned()));
            }
            Message::AskClear => self.clearing = true,
            Message::Keep => self.clearing = false,
            Message::Clear => {
                self.lines.clear();
                self.clearing = false;
            }
        }
        Vec::new()
    }
}

/// A file's name as she knows it.
fn name_of(file: &std::path::Path) -> String {
    file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn draft(order: &Order) -> View<Message> {
    let attached = order.attached.iter().enumerate().map(|(at, file)| {
        let name = name_of(file);
        row((
            icon(Sign::ATTACH),
            text(&name),
            spacer(),
            button(icon(Sign::CLOSE))
                .subtle()
                .name(format!("Remove {name}"))
                .on_press(Message::Detach(at)),
        ))
        .key(file.display().to_string())
    });
    card(
        column((
            text("To the supplier").style(TextStyle::Subtitle),
            text_field(&order.said)
                .label("Message")
                .placeholder("Type, and drop or paste what goes with it")
                .multiline()
                .on_change(Message::Said)
                .min_height(120.0),
            each(attached),
        ))
        .spacing(12.0),
    )
    .accepts_files(Message::Attach)
    .name("The draft")
    .into()
}

/// Asked beside the press: what is ordered was typed and gathered, and goes at once.
fn clear() -> Flyout<Message> {
    let asks = column((
        text("Clear all that is ordered?"),
        row((
            button("Clear it")
                .on_press(Message::Clear)
                .irreversible("What is ordered goes, and cannot be brought back"),
            button("Keep it").on_press(Message::Keep),
        )),
    ));
    Flyout::new(asks, Message::Keep)
}

fn ordered(order: &Order) -> View<Message> {
    let lines = order.lines.iter().map(|(thing, many)| {
        row((text(thing), spacer(), text(many).secondary())).key(thing.clone())
    });
    card(
        column((
            row((
                text("Ordered").style(TextStyle::Subtitle),
                spacer(),
                button("Clear")
                    .on_press(Message::AskClear)
                    .flyout(order.clearing.then(clear)),
            )),
            order.lines.is_empty().then(|| {
                text("Copy rows in a spreadsheet and paste them here, or drop them").secondary()
            }),
            each(lines),
            text_field(&order.typed)
                .label("One more thing")
                .on_change(Message::Typed)
                .on_submit(Message::Add),
        ))
        .spacing(8.0),
    )
    .accepts_text(Message::Rows)
    .name("What is ordered")
    .into()
}

fn view(order: &Order) -> Window<Message> {
    Window::new(
        "Order",
        column((draft(order), ordered(order)))
            .spacing(16.0)
            .padding(24.0),
    )
    .size(560.0, 680.0)
}

/// The program as it is run and as it is tested.
fn order() -> App<Order> {
    app(Order::default(), view)
}

fn main() -> Result<(), Fault> {
    order().run()
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::Missed;

    use super::order;

    #[test]
    fn files_brought_to_the_draft_are_attached_once_each_and_one_is_removed() -> Result<(), Missed>
    {
        let mut order = order().test();
        order.drop_files("The draft", ["/scans/invoice.pdf", "/scans/crate.png"])?;
        order.drop_files("The draft", ["/scans/crate.png"])?;
        assert!(order.says("invoice.pdf") && order.says("crate.png"));
        assert_eq!(order.program().attached.len(), 2);
        assert_eq!(order.announced(), ["2 attached", "0 attached"]);
        order.press("Remove invoice.pdf")?;
        assert!(!order.says("invoice.pdf"));
        assert_eq!(order.problems(), []);
        Ok(())
    }

    #[test]
    fn rows_copied_from_a_spreadsheet_are_read_a_thing_and_how_many() -> Result<(), Missed> {
        let mut order = order().test();
        order.drop_text(
            "What is ordered",
            "Flour 25 kg\t4\r\nYeast\t12\n\n\tnothing\nSalt",
        )?;
        assert_eq!(
            order.program().lines,
            [
                ("Flour 25 kg".to_owned(), "4".to_owned()),
                ("Yeast".to_owned(), "12".to_owned()),
                ("Salt".to_owned(), "1".to_owned()),
            ]
        );
        // The draft takes files and no words; the list takes words and no files.
        assert!(matches!(
            order.drop_text("The draft", "Flour"),
            Err(Missed::Unable { .. })
        ));
        // Enter alone clears nothing: the question begins on the way out.
        order.press("Clear")?;
        order.enter()?;
        assert!(order.says("Yeast"));
        order.press("Clear")?;
        order.press("Clear it")?;
        assert!(order.says("Copy rows in a spreadsheet"));
        Ok(())
    }
}
