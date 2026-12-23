//! A hundred thousand rows she finds in, orders, chooses from and copies. Only the rows in sight
//! are built, so the list costs what the screen holds.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::collections::HashSet;
use std::rc::Rc;

use pamba_windows::view::{
    Align, Element as _, Selection, Sign, TextStyle, Track, View, button, column, grid, icon, list,
    row, spacer, text, text_field,
};
use pamba_windows::{Fault, Program, Window, run};

struct Client {
    name: String,
    /// The name as it is found by: in small letters.
    found_by: String,
    phone: String,
    owed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Name,
    Owed,
}

struct Clients {
    all: Rc<[Client]>,
    /// The clients shown, by their places in `all`, in the order shown.
    shown: Rc<[u32]>,
    find: String,
    by: By,
    descending: bool,
    /// The clients she has chosen, by their places in `all`: a choice is of people, and stays
    /// with them when the rows are ordered or narrowed.
    chosen: HashSet<u32>,
    said: String,
    /// What she has typed in the box that goes to somebody.
    go: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Find(String),
    Order(By),
    Chose(Selection),
    Open(usize),
    /// What she typed in the box that goes to somebody.
    Sought(String),
    /// She took an offer of that box: the client's place in `all`.
    Go(u32),
}

impl Clients {
    fn new(count: u32) -> Self {
        const FIRST: [&str; 12] = [
            "Asha", "Baraka", "Chausiku", "Daudi", "Eshe", "Faraji", "Goma", "Hamisi", "Imani",
            "Jabali", "Kesi", "Lulu",
        ];
        const LAST: [&str; 9] = [
            "Mwangi", "Otieno", "Zulia", "Dirisha", "Limau", "Kamau", "Njeri", "Wanjiru", "Achieng",
        ];
        let all: Rc<[Client]> = (0..count)
            .map(|at| {
                let name = format!(
                    "{} {} {}",
                    FIRST.get(at as usize % FIRST.len()).copied().unwrap_or(""),
                    LAST.get((at as usize / FIRST.len()) % LAST.len())
                        .copied()
                        .unwrap_or(""),
                    at
                );
                Client {
                    found_by: name.to_lowercase(),
                    name,
                    phone: format!("07{:08}", (u64::from(at) * 7_919) % 100_000_000),
                    owed: (at.wrapping_mul(2_654_435_761) >> 20) % 9_000,
                }
            })
            .collect();
        let mut clients = Self {
            all,
            shown: Rc::from([]),
            find: String::new(),
            by: By::Name,
            descending: false,
            chosen: HashSet::new(),
            said: String::new(),
            go: String::new(),
        };
        clients.show();
        clients
    }

    /// Reckons which clients are shown, and in what order, from what she looks for and orders
    /// by.
    fn show(&mut self) {
        let sought = self.find.trim().to_lowercase();
        let mut shown: Vec<u32> = (0..u32::try_from(self.all.len()).unwrap_or(u32::MAX))
            .filter(|at| {
                sought.is_empty()
                    || self
                        .all
                        .get(*at as usize)
                        .is_some_and(|client| client.found_by.contains(&sought))
            })
            .collect();
        let all = &self.all;
        match self.by {
            By::Name => shown.sort_by(|one, other| {
                let name = |at: &u32| all.get(*at as usize).map(|client| client.name.as_str());
                name(one).cmp(&name(other))
            }),
            By::Owed => shown.sort_by_key(|at| all.get(*at as usize).map(|client| client.owed)),
        }
        if self.descending {
            shown.reverse();
        }
        self.shown = shown.into();
    }

    /// The places among the rows shown of the clients she has chosen.
    fn selection(&self) -> Selection {
        if self.chosen.is_empty() {
            return Selection::none();
        }
        self.shown
            .iter()
            .enumerate()
            .filter(|(_, client)| self.chosen.contains(client))
            .map(|(row, _)| row)
            .collect()
    }
}

impl Program for Clients {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Find(find) => {
                self.find = find;
                self.show();
            }
            Message::Order(by) => {
                // The same head pressed again turns the order round.
                self.descending = self.by == by && !self.descending;
                self.by = by;
                self.show();
            }
            Message::Chose(rows) => {
                // Those shown are chosen as she left them; those out of sight stay as they were.
                let shown: HashSet<u32> = self.shown.iter().copied().collect();
                self.chosen.retain(|client| !shown.contains(client));
                self.chosen
                    .extend(rows.iter().filter_map(|row| self.shown.get(row).copied()));
            }
            Message::Open(row) => {
                if let Some(client) = self
                    .shown
                    .get(row)
                    .and_then(|at| self.all.get(*at as usize))
                {
                    self.said = format!("Opened {}", client.name);
                }
            }
            Message::Sought(go) => self.go = go,
            Message::Go(at) => {
                if let Some(client) = self.all.get(at as usize) {
                    self.said = format!("Opened {}", client.name);
                    self.go.clear();
                }
            }
        }
        Vec::new()
    }
}

/// How many people the box that goes to somebody offers at once.
const OFFERED: usize = 6;

impl Clients {
    /// The first few people whose names hold what she typed, each by its place in `all`.
    fn offered(&self) -> Vec<(u32, String)> {
        let sought = self.go.trim().to_lowercase();
        if sought.is_empty() {
            return Vec::new();
        }
        self.all
            .iter()
            .zip(0_u32..)
            .filter(|(client, _)| client.found_by.contains(&sought))
            .take(OFFERED)
            .map(|(client, at)| (at, client.name.clone()))
            .collect()
    }
}

/// The widths of a row's columns, which its heads stand over.
const COLUMNS: [Track; 3] = [Track::Fill(1.0), Track::Fixed(140.0), Track::Fixed(90.0)];

fn head(clients: &Clients, by: By, words: &str) -> View<Message> {
    let ordered = (clients.by == by).then(|| {
        icon(if clients.descending {
            Sign::DOWN
        } else {
            Sign::UP
        })
        .size(10.0)
    });
    button(row((text(words).caption(), ordered)).spacing(4.0))
        .subtle()
        .on_press(Message::Order(by))
        .name(match (clients.by == by, clients.descending) {
            (true, false) => format!("{words}, ordered upwards"),
            (true, true) => format!("{words}, ordered downwards"),
            (false, _) => format!("{words}, not ordered"),
        })
        .align_x(if by == By::Owed {
            Align::End
        } else {
            Align::Start
        })
        .into()
}

fn view(clients: &Clients) -> Window<Message> {
    let (all, shown) = (Rc::clone(&clients.all), Rc::clone(&clients.shown));
    let (copied_all, copied_shown) = (Rc::clone(&clients.all), Rc::clone(&clients.shown));
    let client = move |all: &Rc<[Client]>, shown: &Rc<[u32]>, row: usize| {
        shown
            .get(row)
            .and_then(|at| all.get(*at as usize))
            .map(|client| (client.name.clone(), client.phone.clone(), client.owed))
    };
    let rows = list(clients.shown.len(), move |row| {
        let Some((name, phone, owed)) = client(&all, &shown, row) else {
            return View::empty();
        };
        grid(
            COLUMNS,
            (
                text(name).one_line(),
                text(phone).secondary().one_line(),
                text(owed.to_string()).one_line().align_x(Align::End),
            ),
        )
        .into()
    })
    .selected(&clients.selection())
    .on_select(Message::Chose)
    .on_open(Message::Open)
    .copies(move |row| {
        client(&copied_all, &copied_shown, row)
            .map_or_default(|(name, phone, owed)| format!("{name}\t{phone}\t{owed}"))
    })
    .name("Clients")
    .grow(1.0);
    let count = if clients.chosen.is_empty() {
        format!("{} of {}", clients.shown.len(), clients.all.len())
    } else {
        format!(
            "{} chosen · {} of {}",
            clients.chosen.len(),
            clients.shown.len(),
            clients.all.len()
        )
    };
    Window::new(
        "Clients",
        column((
            row((
                text("Clients").style(TextStyle::Subtitle),
                spacer(),
                text(clients.said.as_str()).secondary(),
            )),
            row((
                text_field(clients.find.as_str())
                    .placeholder("Find by name")
                    .name("Find")
                    .on_change(Message::Find)
                    .width(260.0),
                text(count).secondary(),
            )),
            grid(
                COLUMNS,
                (
                    head(clients, By::Name, "Name"),
                    text("Phone").caption().secondary().align_y(Align::Center),
                    head(clients, By::Owed, "Owed"),
                ),
            )
            // A list's rows stand in from its edge by Windows' own measure.
            .padding((16.0, 0.0, 12.0, 0.0)),
            rows,
        ))
        .spacing(8.0)
        .padding((16.0, 16.0, 16.0, 0.0)),
    )
    .size(640.0, 620.0)
    // A box in the title bar that goes straight to somebody: it offers as she types, and she
    // takes an offer by a press, or by the arrows and Enter.
    .title_bar(
        text_field(clients.go.as_str())
            .placeholder("Go to somebody")
            .name("Go to")
            .on_change(Message::Sought)
            .offers(clients.offered(), Message::Go)
            .width(280.0),
        View::empty(),
    )
}

fn main() -> Result<(), Fault> {
    let count = std::env::args()
        .nth(1)
        .and_then(|count| count.parse().ok())
        .unwrap_or(100_000);
    run(Clients::new(count), view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Clients, view};

    #[test]
    fn finding_narrows_the_rows_and_clearing_brings_them_back() -> Result<(), Missed> {
        let mut clients = Tester::new(Clients::new(5_000), view);
        assert!(clients.says("5000 of 5000"));
        clients.type_into("Find", "asha mwangi 12")?;
        assert!(clients.says("1 of 5000"), "{}", clients.stands());
        assert!(clients.says("Asha Mwangi 1296"));
        clients.type_into("Find", "")?;
        assert!(clients.says("5000 of 5000"));
        Ok(())
    }

    #[test]
    fn a_choice_is_of_people_and_stays_with_them_when_the_rows_are_ordered() -> Result<(), Missed> {
        let mut clients = Tester::new(Clients::new(200), view);
        clients.select("Clients", [0, 1])?;
        let chosen = clients.copied("Clients");
        clients.press("Owed, not ordered")?;
        // The same two people, wherever the order has put them.
        let mut before: Vec<&str> = chosen.as_deref().unwrap_or_default().lines().collect();
        let after = clients.copied("Clients").unwrap_or_default();
        let mut after: Vec<&str> = after.lines().collect();
        before.sort_unstable();
        after.sort_unstable();
        assert_eq!(before, after);
        assert_eq!(after.len(), 2);
        assert!(clients.says("2 chosen"));
        Ok(())
    }

    #[test]
    fn a_head_pressed_twice_turns_the_order_round() -> Result<(), Missed> {
        let mut clients = Tester::new(Clients::new(50), view);
        clients.press("Owed, not ordered")?;
        clients.select("Clients", [0])?;
        let least = clients.copied("Clients");
        clients.press("Owed, ordered upwards")?;
        clients.select("Clients", [49])?;
        assert_eq!(clients.copied("Clients"), least);
        Ok(())
    }

    #[test]
    fn the_box_in_the_title_bar_offers_as_she_types_and_goes_to_whom_she_takes()
    -> Result<(), Missed> {
        let mut clients = Tester::new(Clients::new(5_000), view);
        clients.type_into("Go to", "goma dir")?;
        assert!(
            clients.stands().contains("Goma Dirisha"),
            "{}",
            clients.stands()
        );
        let first = clients
            .outline()
            .find("Go to")
            .and_then(|go| go.options.first().cloned())
            .unwrap_or_default();
        clients.choose("Go to", &first)?;
        assert!(clients.says(&format!("Opened {first}")));
        // The box is empty again, and offers nothing.
        assert_eq!(
            clients.outline().find("Go to").map(|go| go.options.len()),
            Some(0)
        );
        Ok(())
    }

    #[test]
    fn opening_says_who_was_opened() -> Result<(), Missed> {
        let mut clients = Tester::new(Clients::new(50), view);
        clients.select("Clients", [3])?;
        clients.open("Clients")?;
        assert!(clients.says("Opened"));
        Ok(())
    }
}
