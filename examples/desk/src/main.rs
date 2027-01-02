//! A working window whole, as most programs' windows are: a box in the title bar that finds
//! somebody, a list beside what it shows with an edge between them that she moves, tabs, a row
//! of tags that wraps, a day and a number she sets, a tag asked for where she pressed, and a
//! question asked before something is deleted.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::rc::Rc;

use pamba_windows::view::{
    Date, Element as _, Flyout, Mode, Shortcut, TextStyle, View, button, column, date_field, each,
    list, number_field, picker, row, spacer, split, tabs, text, text_field, toggle_button,
};
use pamba_windows::{App, Dialog, Fault, Program, Request, Window, app, focus};

#[derive(Clone, Debug, PartialEq)]
struct Client {
    name: String,
    tags: Vec<String>,
    born: Option<Date>,
    visits: f64,
    regular: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Details,
    Visits,
}

/// The two panes of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    List,
    Detail,
}

/// What the program calls the views it sends the keyboard to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Find,
    Tag,
}

struct Desk {
    clients: Rc<[Client]>,
    /// Whose details are shown, by her place among the clients.
    shown: usize,
    list_width: f64,
    tab: Tab,
    find: String,
    /// Whether she has been asked if the client shown is to be deleted.
    deleting: bool,
    /// The pane the keyboard is in, where it is in either.
    works: Option<Pane>,
    /// The tag she is giving the client shown, while she is asked for one.
    tagging: Option<String>,
    /// The look she chose for this program: light or dark, or none while it follows Windows.
    look: Option<Mode>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    ListWidth(f64),
    Show(usize),
    Tab(Tab),
    Find,
    Sought(String),
    /// The keyboard came into a pane.
    Works(Pane),
    Born(Option<Date>),
    Visits(Option<f64>),
    Regular(bool),
    AskDelete,
    Delete,
    Keep,
    AskTag,
    Tag(String),
    AddTag,
    LeaveTag,
    /// She chose her look: light, dark, or as Windows is set.
    Look(Option<Mode>),
}

impl Desk {
    fn new() -> Self {
        let client = |name: &str, tags: &[&str], born, visits| Client {
            name: name.to_owned(),
            tags: tags.iter().map(|&tag| tag.to_owned()).collect(),
            born,
            visits,
            regular: visits >= 6.0,
        };
        Self {
            clients: Rc::from(vec![
                client(
                    "Asha Mwangi",
                    &["Regular", "Colour"],
                    Date::new(1990, 5, 17),
                    8.0,
                ),
                client("Baraka Otieno", &["Owes"], None, 2.0),
                client(
                    "Chausiku Zulia",
                    &[
                        "Regular",
                        "Allergy: latex",
                        "Prefers mornings",
                        "Card on file",
                    ],
                    Date::new(1984, 11, 2),
                    12.0,
                ),
                client("Daudi Dirisha", &[], Date::new(2001, 1, 30), 1.0),
            ]),
            shown: 0,
            list_width: 240.0,
            tab: Tab::Details,
            find: String::new(),
            deleting: false,
            works: None,
            tagging: None,
            look: None,
        }
    }

    /// Changes the client shown.
    fn change(&mut self, change: impl FnOnce(&mut Client)) {
        let mut clients = self.clients.to_vec();
        if let Some(client) = clients.get_mut(self.shown) {
            change(client);
        }
        self.clients = clients.into();
    }
}

impl Program for Desk {
    type Message = Message;
    type Effect = Request;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<Request> {
        match message {
            Message::ListWidth(width) => self.list_width = width,
            Message::Show(at) => {
                self.shown = at.min(self.clients.len().saturating_sub(1));
                self.find.clear();
            }
            Message::Tab(tab) => self.tab = tab,
            Message::Look(look) => self.look = look,
            Message::Find => return vec![focus(Place::Find)],
            Message::Sought(find) => self.find = find,
            Message::Works(pane) => self.works = Some(pane),
            Message::Born(born) => self.change(|client| client.born = born),
            Message::Visits(visits) => {
                self.change(|client| client.visits = visits.unwrap_or(0.0));
            }
            Message::Regular(regular) => self.change(|client| client.regular = regular),
            // Nobody is deleted by one press: she is asked first.
            Message::AskDelete => self.deleting = !self.clients.is_empty(),
            Message::Delete if self.deleting => {
                let mut clients = self.clients.to_vec();
                if self.shown < clients.len() {
                    clients.remove(self.shown);
                }
                self.clients = clients.into();
                self.shown = self.shown.min(self.clients.len().saturating_sub(1));
                self.deleting = false;
            }
            Message::Delete => {}
            Message::Keep => self.deleting = false,
            // The tag is asked for where she pressed, with the keyboard in its field.
            Message::AskTag => {
                self.tagging = Some(String::new());
                return vec![focus(Place::Tag)];
            }
            Message::Tag(tag) => self.tagging = Some(tag),
            Message::AddTag => {
                let tag = self.tagging.take().unwrap_or_default();
                if !tag.trim().is_empty() {
                    self.change(|client| client.tags.push(tag.trim().to_owned()));
                }
            }
            Message::LeaveTag => self.tagging = None,
        }
        Vec::new()
    }
}

fn details(client: &Client, tagging: Option<&String>) -> View<Message> {
    let asked = tagging.map(|tag| {
        Flyout::new(
            column((
                text_field(tag)
                    .label("Tag")
                    .on_change(Message::Tag)
                    .on_submit(Message::AddTag)
                    .id(Place::Tag)
                    .width(220.0),
                button("Add it").accent().on_press(Message::AddTag),
            ))
            .spacing(12.0),
            Message::LeaveTag,
        )
    });
    column((
        date_field(client.born)
            .label("Born")
            .on_change(Message::Born)
            .width(200.0),
        number_field(Some(client.visits))
            .label("Visits this year")
            .range(0.0..=365.0)
            .step(1.0)
            .on_change(Message::Visits)
            .width(200.0),
        toggle_button("Regular", client.regular).on_change(Message::Regular),
        button("Add a tag").on_press(Message::AskTag).flyout(asked),
        button("Delete").on_press(Message::AskDelete),
    ))
    .spacing(12.0)
    .into()
}

fn shown(desk: &Desk) -> View<Message> {
    let Some(client) = desk.clients.get(desk.shown) else {
        return text("Nobody yet").secondary().centered().into();
    };
    column((
        text(&client.name).style(TextStyle::Title),
        // As many tags on a row as it holds, and the rest on the next.
        row(each(client.tags.iter().map(|tag| text(tag).caption())))
            .wrap()
            .spacing(12.0),
        tabs(
            [(Tab::Details, "Details"), (Tab::Visits, "Visits")],
            Some(&desk.tab),
        )
        .on_choose(Message::Tab)
        .name("Parts"),
        match desk.tab {
            Tab::Details => details(client, desk.tagging.as_ref()),
            Tab::Visits => text(format!("{:.0} visits this year", client.visits)).into(),
        },
        spacer(),
    ))
    .spacing(12.0)
    .padding(20.0)
    .on_focus_in(Message::Works(Pane::Detail))
    // Named apart from the tab called "Details", so that each is found by what it is called.
    .name("The client shown")
    .into()
}

fn view(desk: &Desk) -> Window<Message> {
    let sought = desk.find.trim().to_lowercase();
    let found = desk
        .clients
        .iter()
        .enumerate()
        .filter(|(_, client)| !sought.is_empty() && client.name.to_lowercase().contains(&sought))
        .map(|(at, client)| (at, client.name.clone()));
    let clients = Rc::clone(&desk.clients);
    let everybody = list(desk.clients.len(), move |at| {
        text(clients.get(at).map_or("", |client| client.name.as_str())).into()
    })
    .on_press(Message::Show)
    .on_focus_in(Message::Works(Pane::List))
    .name("Clients");
    let asked = desk.clients.get(desk.shown).filter(|_| desk.deleting);
    Window::new(
        "Desk",
        split(everybody, shown(desk))
            .size(desk.list_width)
            .limits(160.0..=420.0)
            .on_resize(Message::ListWidth)
            .name("Width of the list"),
    )
    .size(860.0, 560.0)
    .title_bar(
        text_field(&desk.find)
            .placeholder("Find somebody (Ctrl+K)")
            .name("Find")
            .on_change(Message::Sought)
            .offers(found, Message::Show)
            .id(Place::Find)
            .width(300.0),
        // Her look is hers to choose, here where she would look for it: the whole window, its
        // title bar and every control in it follow, whatever Windows is set to.
        picker(
            [
                (None, "As Windows is set"),
                (Some(Mode::Light), "Light"),
                (Some(Mode::Dark), "Dark"),
            ],
            Some(&desk.look),
        )
        .name("Look")
        .on_choose(Message::Look),
    )
    .mode(desk.look)
    .shortcut(Shortcut::ctrl('K'), Message::Find)
    .dialog(asked.map(|client| {
        Dialog::new(
            format!("Delete {}?", client.name),
            "Her visits and what she owes go with her.",
            "Keep",
            Message::Keep,
        )
        .irreversible("Delete", "This cannot be undone", Message::Delete)
    }))
}

/// The program as it is run and as it is tested.
fn desk() -> App<Desk> {
    app(Desk::new(), view)
}

fn main() -> Result<(), Fault> {
    desk().run()
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::Missed;
    use pamba_windows::view::{Date, KeyboardKey, Shortcut};

    use super::desk;

    #[test]
    fn the_edge_between_the_panes_is_moved_by_hand_and_by_keys_within_its_limits()
    -> Result<(), Missed> {
        let mut desk = desk().test();
        desk.drag("Width of the list", (60.0, 0.0))?;
        assert!((desk.program().list_width - 300.0).abs() < f64::EPSILON);
        desk.strike_on("Width of the list", Shortcut::key(KeyboardKey::Left))?;
        assert!((desk.program().list_width - 284.0).abs() < f64::EPSILON);
        // No further than the most it may be.
        desk.drag("Width of the list", (900.0, 0.0))?;
        assert!((desk.program().list_width - 420.0).abs() < f64::EPSILON);
        assert_eq!(desk.problems(), []);
        Ok(())
    }

    #[test]
    fn her_look_is_hers_to_choose_and_follows_windows_until_she_does() {
        use pamba_windows::Program as _;
        use pamba_windows::view::Mode;

        let mut desk = super::Desk::new();
        assert_eq!(
            desk.look, None,
            "until she chooses, the window follows Windows"
        );
        let _ = desk.update(super::Message::Look(Some(Mode::Dark)));
        assert_eq!(desk.look, Some(Mode::Dark));
        let _ = desk.update(super::Message::Look(None));
        assert_eq!(desk.look, None, "and she can give it back to Windows");
    }

    #[test]
    fn nobody_is_deleted_until_she_answers_and_nothing_else_is_reached_meanwhile()
    -> Result<(), Missed> {
        let mut desk = desk().test();
        desk.press("Delete")?;
        assert!(desk.says("Delete Asha Mwangi?"));
        // The dialog is all of the window she can reach.
        assert!(matches!(
            desk.press_row("Clients", 1),
            Err(Missed::NotThere { .. })
        ));
        // Enter alone deletes nobody: it takes the way out.
        desk.enter()?;
        assert!(!desk.says("Delete Asha Mwangi?"));
        assert_eq!(desk.program().clients.len(), 4);
        desk.press("Delete")?;
        desk.press("Delete")?;
        assert_eq!(desk.program().clients.len(), 3);
        assert!(!desk.says("Asha Mwangi"));
        Ok(())
    }

    #[test]
    fn a_tag_is_asked_for_where_she_pressed_and_escape_adds_none() -> Result<(), Missed> {
        let mut desk = desk().test();
        desk.press("Add a tag")?;
        // The keyboard is in the question, and what is behind it takes no press and no key
        // of the window's.
        assert_eq!(desk.focused().as_deref(), Some("Tag"));
        assert!(matches!(desk.press("Delete"), Err(Missed::Behind { .. })));
        assert!(matches!(
            desk.strike(Shortcut::ctrl('K')),
            Err(Missed::Unable { .. })
        ));
        desk.type_text("Pays late")?;
        desk.enter()?;
        assert!(desk.says("Pays late"));
        assert_eq!(desk.focused().as_deref(), Some("Add a tag"));
        desk.press("Add a tag")?;
        desk.type_text("Never mind")?;
        desk.escape()?;
        assert!(!desk.says("Never mind"));
        assert_eq!(desk.problems(), []);
        Ok(())
    }

    #[test]
    fn a_day_a_number_and_a_tab_are_set_as_a_hand_sets_them() -> Result<(), Missed> {
        let mut desk = desk().test();
        desk.press_row("Clients", 1)?;
        desk.set_date("Born", Date::new(1995, 7, 4))?;
        // A number past the most is brought to it.
        desk.set_number("Visits this year", Some(400.0))?;
        desk.press("Regular")?;
        let baraka = &desk.program().clients[1];
        assert_eq!(baraka.born, Date::new(1995, 7, 4));
        assert!((baraka.visits - 365.0).abs() < f64::EPSILON);
        assert!(baraka.regular);
        desk.choose("Parts", "Visits")?;
        assert!(desk.says("365 visits this year"));
        Ok(())
    }

    #[test]
    fn the_program_is_told_which_pane_the_keyboard_came_into() -> Result<(), Missed> {
        let mut desk = desk().test();
        assert_eq!(desk.program().works, None);
        desk.focus_in("The client shown")?;
        assert_eq!(desk.program().works, Some(super::Pane::Detail));
        desk.focus_in("Clients")?;
        assert_eq!(desk.program().works, Some(super::Pane::List));
        Ok(())
    }

    #[test]
    fn ctrl_k_sends_the_keyboard_to_the_box_that_finds_and_an_offer_taken_shows_her()
    -> Result<(), Missed> {
        let mut desk = desk().test();
        desk.strike(Shortcut::ctrl('K'))?;
        assert_eq!(desk.focused().as_deref(), Some("Find"));
        desk.type_text("zul")?;
        desk.choose("Find", "Chausiku Zulia")?;
        assert!(desk.says("Allergy: latex"));
        Ok(())
    }
}
