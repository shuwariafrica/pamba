//! What is drawn and read: each kind of view, in each state that changes what is said of it.

use pamba_windows::view::{
    Angle, ButtonStyle, Column, Date, Element as _, KeyboardKey, Menu, Path, Selection, Severity,
    Shortcut, Sign, Sorted, Surface, TextStyle, ThemeColor, Track, Transform, View, badge, button,
    card, checkbox, choice, column, date_field, divider, expander, grid, icon, layers, link, list,
    notice, number_field, picker, picture, plan, progress, row, scene, scroll, secret_field, shape,
    slider, spacer, split, surface, switch, table, tabs, text, text_field, toggle_button,
};

/// One thing drawn, by what it is.
pub(crate) struct Case {
    /// What it is, which the window is titled by while it stands.
    pub(crate) name: &'static str,
    /// Draws it.
    pub(crate) view: fn() -> View<()>,
}

/// Every case, in the order drawn.
pub(crate) const ALL: &[Case] = &[
    Case {
        name: "words, and words that head others",
        view: || {
            column((
                text("Visits").style(TextStyle::Title).heading(1),
                text("Today").heading(2),
                text("3 waiting").secondary(),
                text("KES").name("Kenyan shillings"),
            ))
            .into()
        },
    },
    Case {
        name: "buttons",
        view: || {
            column((
                button("Pay").on_press(()),
                button("Not now"),
                button(row((text("Save"), spacer(), text("Ctrl+S").secondary()))).on_press(()),
                button("X").on_press(()).name("Take off Bread"),
                button("Send")
                    .on_press(())
                    .description("To everybody waiting"),
            ))
            .into()
        },
    },
    Case {
        name: "what stands in what she presses",
        view: || {
            column((
                button(column((text("Beef ribs"), text("No chilli"))))
                    .on_press(())
                    .name("Ribs are up, table 4"),
                button(column((text("Ribeye"), text("Well done"))))
                    .on_press(())
                    .name("Ribeye is up, table 10")
                    .description("Takes it off the grill"),
                button("No onions")
                    .style(ButtonStyle::Link)
                    .on_press(())
                    .name("Soup is up"),
                button(row((
                    icon(Sign::WARNING).name("Allergy: nuts"),
                    text("Cake"),
                )))
                .on_press(()),
                button(row((text("Chips"), text("Sold out").shown(false)))).on_press(()),
                button("Delete")
                    .on_press(())
                    .irreversible("This cannot be undone"),
                button("Clear")
                    .on_press(())
                    .name("Clear the bill")
                    .description("Every line of it")
                    .irreversible("This cannot be undone"),
            ))
            .into()
        },
    },
    Case {
        name: "fields",
        view: || {
            column((
                text_field("Asha").label("Name").on_change(|_| ()),
                text_field("").name("Search").on_change(|_| ()),
                text_field("07")
                    .label("Phone")
                    .error(Some("Too short"))
                    .on_change(|_| ()),
                text_field("Kept").label("Number").read_only(),
                text_field("one\rtwo")
                    .label("Notes")
                    .multiline()
                    .on_change(|_| ()),
            ))
            .into()
        },
    },
    Case {
        name: "a field of a secret",
        view: || {
            secret_field("hush")
                .label("Password")
                .on_change(|_| ())
                .into()
        },
    },
    Case {
        name: "fields that offer",
        view: || {
            let offers = || [(1_u8, "Asha Mwangi"), (2, "Asha Otieno")];
            column((
                text_field("Asha")
                    .label("Client")
                    .on_change(|_| ())
                    .offers(offers(), |_| ()),
                text_field("Zed")
                    .name("Find")
                    .placeholder("Find somebody")
                    .error(Some("Nobody is called that"))
                    .on_change(|_| ())
                    .offers([(0_u8, ""); 0], |_| ()),
            ))
            .into()
        },
    },
    Case {
        name: "what holds others, named and not",
        view: || {
            column((
                row((text("Owed"), text("5,000"))).name("Totals"),
                card(text("Bread")).name("Sold"),
                grid(
                    [Track::Fit, Track::Fill(1.0)],
                    (text("Phone"), text("0722")),
                )
                .name("Facts"),
                layers((text("Beneath"), text("Above"))).name("Badge"),
                scroll(text("Long")).height(40.0).name("Letter"),
                row((text("Loose"), button("Open").on_press(()))),
            ))
            .into()
        },
    },
    Case {
        name: "a shape, named and not",
        view: || {
            let ring = || shape(Path::circle(20.0, 20.0, 16.0)).stroke(ThemeColor::Accent, 4.0);
            row((
                ring().width(40.0).height(40.0).name("Two thirds done"),
                ring().width(40.0).height(40.0),
            ))
            .into()
        },
    },
    Case {
        name: "a plan, its things in sight and beyond it",
        view: || {
            plan((
                text("Room 1").at(0.0, 0.0).pinned_across(),
                button("A")
                    .bare()
                    .on_press(())
                    .name("Asha, 9:00")
                    .frame(1.0, 0.0, 1.0, 1.0),
                button("Baraka").on_press(()).frame(40.0, 0.0, 1.0, 1.0),
                text("Noon").at(3.0, 0.0),
            ))
            .scale(80.0, 48.0)
            .height(120.0)
            .name("Tuesday")
            .into()
        },
    },
    Case {
        name: "a scene, its things pressed and read",
        view: || {
            scene((
                surface(Surface::CARD, text("The floor"))
                    .place(0.0, 0.0, 0.0)
                    .width(200.0)
                    .height(200.0),
                button("Table 4").on_press(()).place(1.0, 0.0, 1.0),
                text("Waiting 12 minutes").place(-1.0, 1.0, 0.0),
            ))
            .name("The room")
            .height(300.0)
            .into()
        },
    },
    Case {
        name: "what is turned on and off",
        view: || {
            column((
                checkbox("Print a receipt", true).on_change(|_| ()),
                checkbox("Gift", false),
                checkbox("Short", false)
                    .on_change(|_| ())
                    .name("Send a copy"),
                switch("Sound", true).on_change(|_| ()),
                switch("Night", false),
                switch("Wi-Fi", false).on_change(|_| ()).name("Wireless"),
            ))
            .into()
        },
    },
    Case {
        name: "one of several, and a number along a range",
        view: || {
            let means = || [(1, "Cash"), (2, "Card")];
            column((
                choice(means(), Some(&2)).label("Paid by").on_choose(|_| ()),
                choice(means(), None).name("Owed by").on_choose(|_| ()),
                choice(means(), Some(&1)).label("Fixed"),
                picker(means(), Some(&1)).label("Till").on_choose(|_| ()),
                picker(means(), None).label("Drawer").on_choose(|_| ()),
                slider(30.0, 0.0..=100.0)
                    .label("Loudness")
                    .on_change(|_| ()),
                slider(2.5, 0.0..=10.0).name("Distance"),
            ))
            .into()
        },
    },
    Case {
        name: "what is read at a glance",
        view: || {
            column((
                progress(Some(0.4)).name("Sending 2 of 5"),
                progress(None).name("Waiting"),
                progress(Some(0.5)).ring().name("Half"),
                progress(None).ring().name("Finding"),
                notice(Severity::Warning, "No answer", "2 things wait.").on_close(()),
                notice(Severity::Info, "Kept", "All of it."),
                icon(Sign::BELL).name("Something waits"),
                icon(Sign::ADD),
                picture(std::sync::Arc::from(&b"torn"[..]), "The shop's sign"),
                divider(),
            ))
            .into()
        },
    },
    Case {
        name: "what opens, what leads on, and a menu",
        view: || {
            column((
                expander("More", button("Inside").on_press(()), true).on_toggle(|_| ()),
                expander("Shut", text("Not seen"), false).on_toggle(|_| ()),
                button("Help").style(ButtonStyle::Link).on_press(()),
                button("Acts").menu(Menu::new().item("Print", ())),
                text("Goma").menu(Menu::new().item("Move", ())),
            ))
            .into()
        },
    },
    Case {
        name: "rows, chosen from and pressed",
        view: || {
            let person = |at: usize| text(format!("Person {at}")).into();
            column((
                list(4, person)
                    .selected(&Selection::one(1))
                    .on_select(|_| ())
                    .name("People")
                    .height(200.0),
                list(3, person)
                    .on_press(|_| ())
                    .name("Places")
                    .height(160.0),
                list(1, |_| {
                    row((text("Bread"), button("Take off").on_press(()))).into()
                })
                .name("Sold")
                .height(60.0),
            ))
            .into()
        },
    },
    Case {
        name: "what leads elsewhere, and how many wait",
        view: || {
            row((
                link("Terms").on_press(()),
                layers((icon(Sign::BELL), badge(3))).name("3 messages wait"),
                button(layers((icon(Sign::BELL), badge(12))))
                    .on_press(())
                    .name("12 orders wait"),
                badge(4),
            ))
            .into()
        },
    },
    Case {
        name: "what is moved by hand and by keys",
        view: || {
            column((
                button("Asha, 9:00")
                    .on_press(())
                    .on_drag(|_| ())
                    .on_key(Shortcut::alt(KeyboardKey::Right), ()),
                surface(Surface::CARD, text("Baraka, 10:00"))
                    .on_drag(|_| ())
                    .name("Baraka's visit"),
            ))
            .into()
        },
    },
    Case {
        name: "a picture that can be shown",
        view: || {
            picture(
                std::sync::Arc::from(&include_bytes!("red.png")[..]),
                "A red square",
            )
            .width(40.0)
            .height(40.0)
            .into()
        },
    },
    Case {
        name: "a table, its heads pressed and not",
        view: || {
            let cells = |at: usize| {
                vec![
                    text(format!("Person {at}")).into(),
                    text("0722").into(),
                    text(format!("{}00", at + 1)).into(),
                ]
            };
            table(
                [
                    Column::new("Name").on_press(()).sorted(Some(Sorted::Up)),
                    Column::new("Phone"),
                    Column::new("Owed").figures().on_press(()),
                ],
                3,
                cells,
            )
            .selected(&Selection::one(1))
            .on_select(|_| ())
            .name("Clients")
            .height(220.0)
            .into()
        },
    },
    Case {
        name: "parts side by side, and one of several in front",
        view: || {
            let pages = || [(1_u8, "Day"), (2, "Week")];
            column((
                split(text("Everybody"), text("Asha Mwangi"))
                    .size(200.0)
                    .on_resize(|_| ())
                    .name("Width of the list")
                    .height(80.0),
                tabs(pages(), Some(&2)).on_choose(|_| ()).name("Pages"),
                text("This week"),
                row((
                    toggle_button("Bold", true).on_change(|_| ()),
                    toggle_button("Italic", false).on_change(|_| ()),
                ))
                .wrap(),
            ))
            .into()
        },
    },
    Case {
        name: "a day and a number she sets",
        view: || {
            column((
                date_field(Date::new(1990, 5, 17))
                    .label("Born")
                    .on_change(|_| ()),
                date_field(None).name("Leaves").on_change(|_| ()),
                number_field(Some(3.0))
                    .label("Visits")
                    .range(0.0..=20.0)
                    .step(1.0)
                    .on_change(|_| ()),
                number_field(None).name("Discount").on_change(|_| ()),
            ))
            .into()
        },
    },
    Case {
        name: "numbers that are no numbers, which leave the window standing",
        view: || {
            const NO: f64 = f64::NAN;
            const ENDLESS: f64 = f64::INFINITY;
            column((
                text("Sized")
                    .size(NO)
                    .width(-2.0)
                    .min_width(NO)
                    .max_height(-1.0)
                    .margin(ENDLESS)
                    .opacity(NO),
                button("Turned").on_press(()).transform(
                    Transform::new()
                        .shift(NO, ENDLESS)
                        .scale(NO)
                        .turn(Angle::degrees(NO)),
                ),
                row((text("One"), text("Two"))).spacing(NO).padding(NO),
                grid(
                    [Track::Fixed(NO), Track::Fixed(-4.0), Track::Fill(NO)],
                    (text("Cell"), text("Next"), text("Last")),
                ),
                shape(Path::circle(NO, 20.0, ENDLESS))
                    .stroke(ThemeColor::Accent, NO)
                    .height(-1.0)
                    .name("Drawn"),
                progress(Some(NO)).name("Sending"),
                slider(NO, 0.0..=10.0).name("Loudness").on_change(|_| ()),
                icon(Sign::BELL).size(-3.0).name("Bell"),
                plan(button("Placed").on_press(()).frame(NO, ENDLESS, NO, -1.0))
                    .scale(NO, 0.0)
                    .origin(NO, NO)
                    .height(40.0)
                    .name("Plan"),
                scene(button("Stood").on_press(()).place(NO, ENDLESS, 0.0))
                    .height(40.0)
                    .name("Scene"),
                scroll(text("Moved")).height(NO).name("Long"),
            ))
            .spacing(NO)
            .into()
        },
    },
    Case {
        name: "what is not drawn",
        view: || {
            column((
                text("Here"),
                text("Hidden").shown(false),
                button("Hidden too").on_press(()).shown(false),
                View::empty(),
            ))
            .into()
        },
    },
    Case {
        name: "a part of messages of its own",
        view: || {
            let part: View<u8> = column((button("Reset").on_press(1_u8), text("Clock"))).into();
            part.map(|_| ())
        },
    },
];
