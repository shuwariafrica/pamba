//! What is said of two businesses: a family's three companies at five places on a Friday evening,
//! and a chain of forty branches on a Tuesday morning.

/// What a thing looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// A computer that stands at a counter and is shared.
    Counter,
    Laptop,
    Telephone,
    Tablet,
    Printer,
    Drawer,
    Scale,
    Reader,
    /// A screen a bench reads from where its people stand.
    Screen,
    /// Where a place's line comes in.
    Line,
    /// The machine the business's records are kept on.
    Office,
}

impl Form {
    pub(crate) const fn called(self) -> &'static str {
        match self {
            Self::Counter => "Shared computer",
            Self::Laptop => "Laptop",
            Self::Telephone => "Telephone",
            Self::Tablet => "Tablet",
            Self::Printer => "Printer",
            Self::Drawer => "Drawer",
            Self::Scale => "Scale",
            Self::Reader => "Card reader",
            Self::Screen => "Screen",
            Self::Line => "Internet",
            Self::Office => "The office's own machine",
        }
    }

    /// Whether somebody works at a thing of this form.
    pub(crate) const fn worked_at(self) -> bool {
        matches!(
            self,
            Self::Counter | Self::Laptop | Self::Telephone | Self::Tablet | Self::Screen
        )
    }

    /// What may be done about a thing of this form as it stands, the likeliest first.
    pub(crate) const fn acts(self, heard: Heard) -> &'static [&'static str] {
        match (self, heard) {
            (_, Heard::Asks) => &["Let in", "Not ours"],
            (Self::Printer, Heard::Silent) => &[
                "Print here instead: Bar printer",
                "Ask Salim to look",
                "Print a line",
            ],
            (Self::Printer, _) => &["Print a line", "Move", "Rename"],
            (Self::Drawer, _) => &["Open the drawer", "Move", "Rename"],
            (Self::Scale, _) => &["Weigh something", "Move", "Rename"],
            (Self::Line | Self::Office, _) => &["Rename"],
            (_, Heard::Silent) => &["Shut out", "Ask who is beside it", "Move"],
            _ => &[
                "Bring up to date tonight",
                "Give it a printer",
                "Move",
                "Shut out",
            ],
        }
    }
}

/// Whether the office hears a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// It is heard now.
    Now,
    /// It is not heard and none of it is expected: its place is closed, or it is switched off as
    /// it is every night.
    Rests,
    /// It has not been heard since a time, while its place works.
    Silent,
    /// It asks to be let in.
    Asks,
}

pub(crate) struct Thing {
    pub(crate) name: String,
    pub(crate) form: Form,
    pub(crate) heard: Heard,
    /// The room it stands in, by its number at its place.
    pub(crate) room: usize,
    /// The thing of its place it is plugged into.
    pub(crate) on: Option<usize>,
    /// Who is at it.
    pub(crate) who: Option<String>,
    pub(crate) version: Option<&'static str>,
    /// Since when it has stood as it stands.
    pub(crate) since: Option<&'static str>,
    /// What it stops, where it is not as usual.
    pub(crate) stops: Option<String>,
    /// Why, as far as that is known.
    pub(crate) why: Option<String>,
}

pub(crate) struct Place {
    pub(crate) name: String,
    pub(crate) rooms: Vec<String>,
    pub(crate) things: Vec<Thing>,
    /// Until when it is closed, where it is.
    pub(crate) closed: Option<&'static str>,
}

fn thing(name: &str, form: Form, room: usize) -> Thing {
    Thing {
        name: name.to_owned(),
        form,
        heard: Heard::Now,
        room,
        on: None,
        who: None,
        version: matches!(
            form,
            Form::Counter | Form::Laptop | Form::Telephone | Form::Tablet | Form::Screen
        )
        .then_some("0.4.1"),
        since: None,
        stops: None,
        why: None,
    }
}

impl Thing {
    fn on(mut self, on: usize) -> Self {
        self.on = Some(on);
        self
    }

    fn who(mut self, who: &str) -> Self {
        self.who = Some(who.to_owned());
        self
    }

    fn rests(mut self, since: &'static str) -> Self {
        self.heard = Heard::Rests;
        self.since = Some(since);
        self
    }

    fn silent(mut self, since: &'static str, stops: &str, why: &str) -> Self {
        self.heard = Heard::Silent;
        self.since = Some(since);
        self.stops = Some(stops.to_owned());
        self.why = Some(why.to_owned());
        self
    }

    fn asks(mut self, stops: &str, why: &str) -> Self {
        self.heard = Heard::Asks;
        self.version = None;
        self.stops = Some(stops.to_owned());
        self.why = Some(why.to_owned());
        self
    }

    fn runs(mut self, version: &'static str) -> Self {
        self.version = Some(version);
        self
    }
}

fn place(name: &str, rooms: &[&str], things: Vec<Thing>) -> Place {
    Place {
        name: name.to_owned(),
        rooms: rooms.iter().map(|room| (*room).to_owned()).collect(),
        things,
        closed: None,
    }
}

/// A family's three companies at five places, at ten past seven on a Friday evening.
pub(crate) fn family() -> Vec<Place> {
    let mut works = place(
        "Mwamba Works",
        &["Workshop", "Yard gate"],
        vec![
            thing("Workshop computer", Form::Counter, 0).rests("17:32"),
            thing("Workshop printer", Form::Printer, 0)
                .on(0)
                .rests("17:32"),
            thing("Gate telephone", Form::Telephone, 1).who("Juma"),
        ],
    );
    works.closed = Some("07:30");
    let mut preparing = place(
        "Preparing Kitchen",
        &["Bench", "Store"],
        vec![
            thing("Bench computer", Form::Counter, 0).rests("16:05"),
            thing("Label printer", Form::Printer, 0)
                .on(0)
                .rests("16:05"),
            thing("Bench scale", Form::Scale, 0).on(0).rests("16:05"),
            thing("Store tablet", Form::Tablet, 1).rests("15:48"),
        ],
    );
    preparing.closed = Some("05:00");
    vec![
        place(
            "Mwamba Nyali",
            &["Door", "Bar", "Kitchen", "Back office"],
            vec![
                thing("Door computer", Form::Counter, 0).who("Rukia"),
                thing("Bar computer", Form::Counter, 1).who("Omari"),
                thing("Bar printer", Form::Printer, 1).on(1),
                thing("Bar drawer", Form::Drawer, 1).on(2),
                thing("Kitchen screen", Form::Screen, 2).who("Salim"),
                thing("Kitchen printer", Form::Printer, 2).on(4).silent(
                    "19:04",
                    "Tickets do not print in the kitchen",
                    "The kitchen screen is heard and says its printer does not answer. The printer is switched off, out of paper, or its cable is out.",
                ),
                thing("Subira's telephone", Form::Telephone, 0).who("Subira"),
                thing("Zubeda's laptop", Form::Laptop, 3).rests("18:10"),
                thing("Nyali internet", Form::Line, 3),
                thing("The office", Form::Office, 3).on(8),
            ],
        ),
        place(
            "Mwamba Old Town",
            &["Counter", "Kitchen", "Floor"],
            vec![
                thing("Counter computer", Form::Counter, 0).who("Latifa"),
                thing("Counter printer", Form::Printer, 0).on(0),
                thing("Counter drawer", Form::Drawer, 0).on(1),
                thing("Card reader", Form::Reader, 0).on(0),
                thing("Kitchen printer", Form::Printer, 1),
                thing("Bakari's telephone", Form::Telephone, 2).who("Bakari"),
                thing("A new computer", Form::Laptop, 2).asks(
                    "A computer asks to be let in",
                    "It shows the mark 7K2 9QD. Let it in only if somebody of yours stands before it and reads you that mark.",
                ),
            ],
        ),
        preparing,
        place(
            "Upepo Homes",
            &["Desk", "Flats"],
            vec![
                thing("Desk laptop", Form::Laptop, 0).who("Halima").runs("0.4.0"),
                thing("Desk printer", Form::Printer, 0).on(0),
                thing("Mwanaisha's telephone", Form::Telephone, 1).who("Mwanaisha"),
            ],
        ),
        works,
    ]
}

/// A chain of forty branches on a Tuesday morning, with a new version out.
pub(crate) fn chain() -> Vec<Place> {
    const TOWNS: [&str; 40] = [
        "Kisumu",
        "Nakuru",
        "Eldoret",
        "Thika",
        "Nyeri",
        "Meru",
        "Embu",
        "Kitale",
        "Malindi",
        "Kilifi",
        "Naivasha",
        "Machakos",
        "Kakamega",
        "Kericho",
        "Bungoma",
        "Garissa",
        "Voi",
        "Lamu",
        "Isiolo",
        "Nanyuki",
        "Westlands",
        "Karen",
        "Kilimani",
        "Lavington",
        "Eastleigh",
        "Gikomba",
        "Ngara",
        "South B",
        "Langata",
        "Ruaka",
        "Rongai",
        "Kitengela",
        "Athi River",
        "Juja",
        "Ruiru",
        "Limuru",
        "Kiambu",
        "Mombasa Road",
        "Nyali",
        "Likoni",
    ];
    // Its records are kept away from every branch, by whoever hosts them.
    let office = place(
        "The office",
        &["Hosted"],
        vec![thing("The office", Form::Office, 0)],
    );
    std::iter::once(office)
        .chain(TOWNS.iter().enumerate().map(|(at, town)| {
            // Two or three counters in the shop, each with its printer, and a laptop at the back.
            let counters = 2 + usize::from(at % 3 == 0);
            let new = at % 4 != 1;
            let version = if new { "0.4.1" } else { "0.4.0" };
            let mut things = Vec::new();
            for counter in 0..counters {
                let first = things.len();
                let mut computer = thing(&format!("Counter {}", counter + 1), Form::Counter, 0)
                    .runs(version)
                    .who(["Amina", "Baraka", "Chiku", "Daudi", "Esther"][(at + counter) % 5]);
                if *town == "Kisumu" && counter == 2 {
                    computer.who = None;
                    computer = computer.silent(
                        "Saturday 13:20",
                        "Counter 3 has not been heard since Saturday",
                        "Counters 1 and 2 at Kisumu are heard, so the branch's line is up. It is switched off, broken or gone. Nobody has said which.",
                    );
                }
                things.push(computer);
                things.push(thing(&format!("Printer {}", counter + 1), Form::Printer, 0).on(first));
                if counter == 0 {
                    things.push(thing("Drawer", Form::Drawer, 0).on(first + 1));
                }
            }
            things.push(thing("Manager's laptop", Form::Laptop, 1).runs(version));
            things.push(thing("Internet", Form::Line, 1));
            if *town == "Voi" {
                things.push(thing("A new computer", Form::Counter, 0).asks(
                    "A computer asks to be let in",
                    "It shows the mark 4MX 8RT.",
                ));
            }
            place(town, &["Shop", "Back"], things)
        }))
        .collect()
}
