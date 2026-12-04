//! Where the keyboard goes when a window of Pamba's asks it of a place.
//!
//! Each press asks the keyboard, by `focus`, of a name the drawing gives: a place round a date
//! picker, which takes no name of its own; a place of words alone; a place whose first field is
//! disabled; a place round a field, asked again once the field holds the keyboard; a name given to
//! a field and to a place round another field; a place inside an expander that starts closed,
//! opened in the step that asks it; and a place the asking step draws for the first time. A place
//! of two fields is asked whenever its second takes the keyboard, so the ask finds the keyboard
//! inside the place already. Three presses ask a place two seconds after they are pressed, so
//! that what a control of a place opens can be open when the ask comes: a place of a field and a
//! combo box, asked while its list is open, a place of a field and a date picker, asked while its
//! calendar is open, and the first again while the flyout of a button outside it is open. Each
//! step and each ask is appended, a line each, to the file its first argument names.
//!
//! On a signed-in Windows desktop, start it with the path of a log, then run the reach example's
//! `hand.ps1` with `steps.txt` beside this crate's manifest. What the hand read of the keyboard's
//! focus after each step is then `expected-answers.txt`: the date picker; the press, where the
//! words hold nothing to take it; the field after the disabled one; the second of the two fields,
//! where the keyboard stood when its place was asked; the field asked twice; the field that
//! carries the shared name itself; the field inside the expander; the new field; the item the
//! open list's arrow reached, the day the arrow reached in the open calendar, which opens with the
//! keyboard on the day it holds, and the field before the list, where the keyboard stood in the outside
//! button's flyout. A place whose border carries no
//! reference of its name leaves the keyboard on the press that asked, so the first answer is the
//! first to differ.
//!
//! Started with `--given-twice` after the log's path, it gives one name to two fields and a press
//! that asks the keyboard of it, and writes what the layer tells it (`Window::on_told`) to the log
//! as a `told:` line: the name and the two places in this source that gave it. Without the layer's
//! rule it ends at its first drawing. With `steps-given-twice.txt` the hand reads the first field
//! (`expected-answers-given-twice.txt`), and the log is `expected-log-given-twice.txt`.
//!
//! Started with `--keyed-twice` instead, it gives one key to two fields of one column and to two
//! items of the menu of its Edit press, through `keyed`, and writes what it is told to the log the
//! same way. Both fields stand, and the menu holds Copy alone, whose choice is the step `Chose`.
//! With `steps-keyed-twice.txt` the hand reads `expected-answers-keyed-twice.txt`, and the log is
//! `expected-log-keyed-twice.txt`. Without the layer's rule it ends at its first drawing.
//!
//! Started with `--menus` instead, it opens menus as a program does: the Act press's own menu; a
//! thing's, a border's around "The thing", by the menu key or Shift+F10 with the keyboard inside
//! it; and Ann's in the window's title band, which ends in Sign out. Each choice is the step
//! `Chose`, written to the log.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("inside shows the keyboard asked of a place, and runs on Windows alone");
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
    use std::thread;
    use std::time::Duration;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, CalendarDatePicker, CalendarDay, ComboBox, DayPicker as _, Expander,
        Flyout, FlyoutExt as _, FocusEventInfo, Key, Menu, MenuExt as _, MenuItem, Orientation,
        StackPanel, TextBlock, TextBox, Thickness, TitleBar, View, WindowPlacement, WindowVisuals,
        keyed,
    };
    use pamba_windows::{Fault, Messages, Told, Window};

    /// How long after its press a later ask is made.
    const ASK_AFTER: Duration = Duration::from_secs(2);

    /// The names the drawing gives.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Name {
        Day,
        Words,
        Disabled,
        Pair,
        Field,
        Shared,
        Closed,
        New,
        List,
        Dated,
        GivenTwice,
    }

    struct Inside {
        log: PathBuf,
        open: bool,
        new: bool,
        twice: bool,
        names: Names,
    }

    /// What the drawing gives twice, as the switch after the log's path asks.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Names {
        Once,
        /// One name to two fields, as `--given-twice` asks.
        GivenTwice,
        /// One key to two children of one element and to two items of one menu, as
        /// `--keyed-twice` asks.
        KeyedTwice,
        /// Menus as a program opens them, as `--menus` asks: a press's, a thing's by its own menu
        /// key, and a person's in the window's title band.
        Menus,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Ask(Name),
        AskLater(Name),
        Twice,
        Open,
        Draw,
        FieldTook,
        SecondTook,
        /// The menu's item chosen, by its key's text.
        Chose(Option<String>),
        Told(Told),
    }

    #[derive(Debug)]
    enum Effect {
        Ask(Name),
        AskLater(Name),
    }

    impl Program for Inside {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            write(&self.log, &format!("step: {message:?}"));
            match message {
                Message::Ask(name) => vec![Effect::Ask(name)],
                Message::AskLater(name) => vec![Effect::AskLater(name)],
                Message::Twice => {
                    self.twice = true;
                    vec![Effect::Ask(Name::Field)]
                }
                Message::FieldTook if self.twice => {
                    self.twice = false;
                    vec![Effect::Ask(Name::Field)]
                }
                Message::FieldTook => Vec::new(),
                Message::SecondTook => vec![Effect::Ask(Name::Pair)],
                Message::Open => {
                    self.open = true;
                    vec![Effect::Ask(Name::Closed)]
                }
                Message::Draw => {
                    self.new = true;
                    vec![Effect::Ask(Name::New)]
                }
                Message::Chose(item) => {
                    write(&self.log, &format!("chose: {}", item.unwrap_or_default()));
                    Vec::new()
                }
                Message::Told(told) => {
                    write(&self.log, &format!("told: {told}"));
                    Vec::new()
                }
            }
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Inside {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Inside> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Ask(name) => {
                    write(&self.log, &format!("ask: {name:?}"));
                    pamba_windows::focus(name);
                }
                Effect::AskLater(name) => {
                    let messages = messages.clone();
                    thread::spawn(move || {
                        thread::sleep(ASK_AFTER);
                        let _ = messages.send(Message::Ask(name));
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// Appends one line to the log in one write, so that no line is torn.
    fn write(log: &PathBuf, line: &str) {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }

    fn press(name: &str, message: Message, messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name(name)
            .content(name)
            .on_click(messages.message(message))
            .into()
    }

    fn field(name: &str) -> TextBox {
        TextBox::new().automation_name(name)
    }

    /// A place of two fields, asked each time its second takes the keyboard, which then stands in
    /// the place already.
    fn pair(messages: &Messages<Message>) -> View {
        pamba_windows::place(
            Name::Pair,
            StackPanel::new().children(vec![
                field("The first of two").into(),
                Border::new()
                    .content(field("The second of two"))
                    .on_got_focus(messages.callback(|_: FocusEventInfo| Message::SecondTook))
                    .into(),
            ]),
        )
        .into()
    }

    /// The places asked while what a control opens is open, the presses that ask them later, and a
    /// button outside them whose flyout holds a field.
    fn opened(messages: &Messages<Message>) -> View {
        // A day of its own, which is not today, so that each day of the calendar is named by its
        // figure alone.
        let held = CalendarDay::new(2026, 3, 10).ok();
        StackPanel::new()
            .spacing(8.0)
            .children(vec![
                press(
                    "Ask the list in 2 s",
                    Message::AskLater(Name::List),
                    messages,
                ),
                press(
                    "Ask the date in 2 s",
                    Message::AskLater(Name::Dated),
                    messages,
                ),
                Button::new()
                    .automation_name("Needs")
                    .content("Needs")
                    .flyout_with(Flyout::rich(field("In the flyout").width(200.0))),
                pamba_windows::place(
                    Name::List,
                    StackPanel::new().spacing(4.0).children(vec![
                        field("Before the list").into(),
                        ComboBox::new()
                            .automation_name("The list")
                            .items_source(["Cash", "Card", "Mobile money"])
                            .selected_index(0)
                            .into(),
                    ]),
                )
                .into(),
                pamba_windows::place(
                    Name::Dated,
                    StackPanel::new().spacing(4.0).children(vec![
                        field("Before the date").into(),
                        CalendarDatePicker::new()
                            .automation_name("The date")
                            .days(held)
                            .into(),
                    ]),
                )
                .into(),
            ])
            .into()
    }

    fn view(inside: &Inside, messages: &Messages<Message>) -> Window {
        let mut presses = vec![
            press("Ask the day", Message::Ask(Name::Day), messages),
            press("Ask the words", Message::Ask(Name::Words), messages),
            press(
                "Ask past the disabled",
                Message::Ask(Name::Disabled),
                messages,
            ),
            press("Ask the field twice", Message::Twice, messages),
            press("Ask the shared name", Message::Ask(Name::Shared), messages),
            press("Open and ask", Message::Open, messages),
            press("Draw and ask", Message::Draw, messages),
        ];
        let mut places: Vec<View> = vec![
            pamba_windows::place(
                Name::Day,
                CalendarDatePicker::new().automation_name("The day"),
            )
            .into(),
            pamba_windows::place(Name::Words, TextBlock::new().text("Only words stand here"))
                .into(),
            pamba_windows::place(
                Name::Disabled,
                StackPanel::new().children(vec![
                    field("The disabled field").is_enabled(false).into(),
                    field("After the disabled").into(),
                ]),
            )
            .into(),
            pair(messages),
            // The field's taking the keyboard rises to the place's border, which hears it.
            pamba_windows::place(Name::Field, Border::new().content(field("The field")))
                .on_got_focus(messages.callback(|_: FocusEventInfo| Message::FieldTook))
                .into(),
            StackPanel::new()
                .children(vec![
                    field("The named field")
                        .element_ref(&pamba_windows::named(Name::Shared))
                        .into(),
                    pamba_windows::place(Name::Shared, field("The field in the place")).into(),
                ])
                .into(),
            Expander::new()
                .header(TextBlock::new().text("More"))
                .is_expanded(inside.open)
                .content(pamba_windows::place(
                    Name::Closed,
                    field("Inside the expander"),
                ))
                .into(),
        ];
        if inside.new {
            places.push(pamba_windows::place(Name::New, field("The new field")).into());
        }
        naming(inside.names, messages, &mut presses, &mut places);
        let asked = StackPanel::new().spacing(8.0).width(340.0).children(vec![
            StackPanel::new().spacing(4.0).children(presses).into(),
            StackPanel::new().spacing(8.0).children(places).into(),
        ]);
        let content: View = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(24.0)
            .margin(Thickness::uniform(16.0))
            .children(vec![asked.into(), opened(messages)])
            .into();
        let content = if inside.names == Names::Menus {
            StackPanel::new()
                .children(vec![band(messages).into(), content])
                .into()
        } else {
            content
        };
        Window::new(content)
            .title("Inside")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 200,
                y: 40,
                width: 760,
                height: 900,
                maximized: false,
            }))
            .on_told(messages.callback(Message::Told))
    }

    /// The presses and places the names the example was started with add.
    fn naming(
        names: Names,
        messages: &Messages<Message>,
        presses: &mut Vec<View>,
        places: &mut Vec<View>,
    ) {
        if names == Names::GivenTwice {
            presses.push(press(
                "Ask the name given twice",
                Message::Ask(Name::GivenTwice),
                messages,
            ));
            places.push(
                field("The first given the name")
                    .element_ref(&pamba_windows::named(Name::GivenTwice))
                    .into(),
            );
            places.push(
                field("The second given the name")
                    .element_ref(&pamba_windows::named(Name::GivenTwice))
                    .into(),
            );
        }
        if names == Names::KeyedTwice {
            let (edit, rows) = keyed_twice(messages);
            presses.push(edit);
            places.push(rows);
        }
        if names == Names::Menus {
            presses.push(menu_press(messages));
            places.push(menu_thing(messages));
        }
    }

    /// What a menu's choice says to the program: the step `Chose`.
    fn chose(messages: &Messages<Message>) -> pamba_windows::ui::Callback<Key> {
        messages.callback(|key: Key| Message::Chose(key.as_str().map(str::to_owned)))
    }

    /// A press whose menu holds two items.
    fn menu_press(messages: &Messages<Message>) -> View {
        Button::new()
            .automation_name("Act")
            .content("Act")
            .menu(Menu::new(
                [
                    MenuItem::item("copy", "Copy"),
                    MenuItem::item("paste", "Paste"),
                ],
                chose(messages),
            ))
    }

    /// A thing whose own menu, on a border, opens by the menu key or Shift+F10 where the
    /// keyboard stands inside it. What stands inside is a press: a field opens its own menu.
    fn menu_thing(messages: &Messages<Message>) -> View {
        Border::new()
            .content(
                Button::new()
                    .automation_name("The thing")
                    .content("The thing"),
            )
            .menu(Menu::new(
                [
                    MenuItem::item("open", "Open"),
                    MenuItem::item("copy", "Copy"),
                ],
                chose(messages),
            ))
    }

    /// The window's title band, holding at its right a person's mark whose menu ends in signing
    /// out, as a program's band does.
    fn band(messages: &Messages<Message>) -> TitleBar {
        let person = Button::new()
            .automation_name("Ann")
            .content("Ann")
            .menu(Menu::new(
                [
                    MenuItem::item("ben", "Ben"),
                    MenuItem::separator("above signing out"),
                    MenuItem::item("sign out", "Sign out"),
                ],
                chose(messages),
            ));
        TitleBar::new().title("Inside").right_header(person)
    }

    /// A press whose menu gives one key to two items, and a column that gives one key to two
    /// fields, each through `keyed`.
    fn keyed_twice(messages: &Messages<Message>) -> (View, View) {
        let acts = keyed([
            MenuItem::item("copy", "Copy"),
            MenuItem::item("copy", "Copy again"),
        ]);
        let edit = Button::new()
            .automation_name("Edit")
            .content("Edit")
            .menu(Menu::new(
                acts,
                messages.callback(|key: Key| Message::Chose(key.as_str().map(str::to_owned))),
            ));
        let rows = StackPanel::new()
            .keyed_children(keyed([
                ("ann", field("Ann's row")),
                ("ann", field("Ann's row again")),
            ]))
            .into();
        (edit, rows)
    }

    pub(super) fn run() -> Result<(), Fault> {
        let mut arguments = std::env::args_os().skip(1);
        let log = arguments
            .next()
            .map_or_else(|| PathBuf::from("inside.log"), PathBuf::from);
        let names = match arguments.next() {
            Some(switch) if switch == "--given-twice" => Names::GivenTwice,
            Some(switch) if switch == "--keyed-twice" => Names::KeyedTwice,
            Some(switch) if switch == "--menus" => Names::Menus,
            _ => Names::Once,
        };
        write(&log, "started");
        pamba_windows::run(
            Inside {
                log: log.clone(),
                open: false,
                new: false,
                twice: false,
                names,
            },
            Vec::new(),
            Hand { log },
            view,
        )
    }

    #[cfg(test)]
    mod tests {
        use std::path::PathBuf;

        use pamba::{GivenTo, Slip};
        use pamba_windows::slips;

        use super::{Inside, Names, view};

        fn inside(names: Names) -> Inside {
            Inside {
                log: PathBuf::new(),
                open: false,
                new: false,
                twice: false,
                names,
            }
        }

        #[test]
        fn without_its_switch_the_drawing_slips_on_nothing() {
            assert_eq!(slips(&inside(Names::Once), view), []);
        }

        #[test]
        fn with_its_switch_the_drawing_gives_one_name_to_two_fields() {
            let slipped = slips(&inside(Names::GivenTwice), view);
            let [Slip::GivenTwice(twice)] = slipped.as_slice() else {
                panic!("one name was given twice, and nothing else slipped: {slipped:?}");
            };
            assert_eq!(
                (twice.name.as_str(), twice.to, twice.times),
                ("GivenTwice", GivenTo::Control, 2)
            );
            assert_eq!((twice.first.file(), twice.again.file()), (file!(), file!()));
            assert!(
                twice.first.line() < twice.again.line(),
                "the fields' places: {twice:?}"
            );
        }

        #[test]
        fn with_its_second_switch_the_drawing_keys_two_children_and_two_items_alike() {
            let told: Vec<_> = slips(&inside(Names::KeyedTwice), view)
                .into_iter()
                .map(|slip| match slip {
                    Slip::GivenTwice(twice) => (twice.name, twice.to, twice.times),
                    other => panic!("only keys were given twice: {other:?}"),
                })
                .collect();
            assert_eq!(
                told,
                [
                    ("\"copy\"".to_owned(), GivenTo::MenuItem, 2),
                    ("\"ann\"".to_owned(), GivenTo::Child, 2),
                ]
            );
        }
    }
}
