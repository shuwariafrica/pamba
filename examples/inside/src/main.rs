//! Where the keyboard goes when a window of Pamba's asks it of a place.
//!
//! Each press asks the keyboard, by `focus`, of a name the drawing gives: a place round a date
//! picker, which takes no name of its own; a place of words alone; a place whose first field is
//! disabled; a place round a field, asked again once the field holds the keyboard; a name given to
//! a field and to a place round another field; a place inside an expander that starts closed,
//! opened in the step that asks it; and a place the asking step draws for the first time. Each
//! step and each ask is appended, a line each, to the file its first argument names, with Windows'
//! own answer when the field already holding the keyboard is asked it again.
//!
//! On a signed-in Windows desktop, start it with the path of a log, then run the reach example's
//! `hand.ps1` with `steps.txt` beside this crate's manifest. What the hand read of the keyboard's
//! focus after each step is then `expected-answers.txt`: the date picker; the press, where the
//! words hold nothing to take it; the field after the disabled one; the field asked twice; the
//! field that carries the shared name itself; the field inside the expander; and the new field.
//! A place whose border carries no reference of its name leaves the keyboard on the press that
//! asked, so the first answer is the first to differ.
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

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, Button, CalendarDatePicker, ElementRef, Expander, FocusEventInfo, Key, Menu,
        MenuExt as _, MenuItem, StackPanel, TextBlock, TextBox, Thickness, View, WindowPlacement,
        WindowVisuals, keyed,
    };
    use pamba_windows::{Fault, Messages, Told, Window};

    /// The names the drawing gives.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Name {
        Day,
        Words,
        Disabled,
        Field,
        Shared,
        Closed,
        New,
        GivenTwice,
    }

    struct Inside {
        log: PathBuf,
        /// A reference of the example's own, round the asked-twice field inside its place, by
        /// which Windows' own answer is read.
        round_field: ElementRef,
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
    }

    #[derive(Clone, Debug)]
    enum Message {
        Ask(Name),
        Twice,
        Open,
        Draw,
        FieldTook,
        /// The menu's item chosen, by its key's text.
        Chose(Option<String>),
        Told(Told),
    }

    #[derive(Debug)]
    enum Effect {
        Ask(Name),
        /// Windows is asked directly to stand the keyboard in the asked-twice field's place, and
        /// its answer is written.
        AnswerField,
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
                Message::Twice => {
                    self.twice = true;
                    vec![Effect::Ask(Name::Field)]
                }
                Message::FieldTook if self.twice => {
                    self.twice = false;
                    vec![Effect::AnswerField, Effect::Ask(Name::Field)]
                }
                Message::FieldTook => Vec::new(),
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
        round_field: ElementRef,
    }

    impl Performer<Inside> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, _messages: &Sender<Message>) {
            match effect {
                Effect::Ask(name) => {
                    write(&self.log, &format!("ask: {name:?}"));
                    pamba_windows::focus(name);
                }
                Effect::AnswerField => {
                    let log = self.log.clone();
                    let queued = self.round_field.request_focus_result(move |answer| {
                        write(&log, &format!("answer: the field {answer:?}"));
                    });
                    write(&self.log, &format!("answer asked: {queued}"));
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
            // The field's taking the keyboard rises to the place's border, which hears it.
            pamba_windows::place(
                Name::Field,
                Border::new()
                    .element_ref(&inside.round_field)
                    .content(field("The field")),
            )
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
        if inside.names == Names::GivenTwice {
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
        if inside.names == Names::KeyedTwice {
            let (edit, rows) = keyed_twice(messages);
            presses.push(edit);
            places.push(rows);
        }
        let content = StackPanel::new()
            .spacing(8.0)
            .margin(Thickness::uniform(16.0))
            .children(vec![
                StackPanel::new().spacing(4.0).children(presses).into(),
                StackPanel::new().spacing(8.0).children(places).into(),
            ]);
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
            _ => Names::Once,
        };
        write(&log, "started");
        let round_field = ElementRef::new();
        pamba_windows::run(
            Inside {
                log: log.clone(),
                round_field: round_field.clone(),
                open: false,
                new: false,
                twice: false,
                names,
            },
            Vec::new(),
            Hand { log, round_field },
            view,
        )
    }

    #[cfg(test)]
    mod tests {
        use std::path::PathBuf;

        use pamba::{GivenTo, Slip};
        use pamba_windows::slips;
        use pamba_windows::ui::ElementRef;

        use super::{Inside, Names, view};

        fn inside(names: Names) -> Inside {
            Inside {
                log: PathBuf::new(),
                round_field: ElementRef::new(),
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
