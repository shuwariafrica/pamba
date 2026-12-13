//! What a program on Pamba reaches of Windows, shown on a desktop.
//!
//! It draws a line that asks Windows' pointer for a line that is dragged, takes the keyboard and
//! follows the pointer and the arrow keys; a press that copies; a block that takes the pointer
//! inside a scroller; a window that opens at a place it names and says where it stands; and the
//! keyboard stood where the program asks: at the line when the program starts and when a press
//! asks it, at a press that the drawing shows only once another has been pressed, and at a
//! field that a menu's item shows, once the menu has closed. Below them, a field that holds `12`,
//! and a press that stands the keyboard in it: the layer selects its text as the keyboard comes,
//! so what she types replaces it. The line draws no mark of its own for the keyboard: Windows
//! marks it, as it marks a control.
//! Every thing it observes is appended, a line each, to the file its first argument names.
//!
//! It is the proof a move of the reactor's commit owes. On a signed-in Windows desktop, start it
//! with the path of a log, then run `hand.ps1` with `steps.txt` (both beside this crate's
//! manifest; the steps name the screen places of a window at 300, 200 on a screen at 100 per
//! cent scale, and the process to bring to the front). The log is then `expected-log.txt` line
//! for line, and what the script read of the pointer, the clipboard and the keyboard's focus is
//! `expected-answers.txt`. Lines 18 to 21 of the log are a finger's: it drags the line, and
//! inside the scroller it is taken by the scroll before the block sees it move.
//!
//! For a proof alone, `reach <log> stand-in` draws the form's field unable to take the keyboard
//! when the menu's item first shows it, and able at the program's own next step, a fifth of a
//! second later: a stand-in for a control Windows will not yet give the keyboard to, so that the
//! first ask is refused and the ask made again is what takes the field. Without the word the field
//! is drawn as any other.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("reach shows what is reached of Windows, and runs there alone");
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
        Border, Button, FocusEventInfo, HorizontalAlignment, InputModifiers,
        InputSystemCursorShape, Key as Item, KeyEventInfo, Menu, MenuExt as _, MenuItem,
        Orientation, PointerEventInfo, ScrollViewer, StackPanel, TextBlock, TextBox, ThemeBrush,
        Thickness, View, VirtualKey, WindowPlacement, WindowVisuals,
    };
    use pamba_windows::{Fault, Messages, Nameable as _, Window};

    /// How far one press of an arrow key moves the line.
    const STEP: f64 = 10.0;

    /// How long the stand-in's field stays unable: past the layer's first try, which comes once the
    /// form's first drawing stands, and within the quarter of a second of tries that follow it.
    const ABLE_AFTER: std::time::Duration = std::time::Duration::from_millis(200);

    struct Reach {
        /// How far the line stands from the window's left edge.
        line: f64,
        /// While the line is held: where it was taken, and where it then stood.
        taken: Option<(f64, f64)>,
        focused: bool,
        copies: u32,
        /// What the figure's field holds, as it last told.
        figure: String,
        /// The moves seen since the pointer last went down in the scroller.
        moves: u32,
        /// Whether the press that opens has been pressed, so that what it opens is drawn.
        opened: bool,
        /// The form the menu's item shows.
        form: Form,
        /// Whether the form's field stands in for a control Windows will not yet give the keyboard
        /// to: drawn unable to take it when the form is first shown, for the proof alone.
        stand_in: bool,
    }

    /// The form, and whether its field can take the keyboard.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Form {
        Closed,
        Unable,
        Able,
    }

    /// The controls the program asks the keyboard to stand at.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        Line,
        Opened,
        Form,
        Figure,
    }

    #[derive(Clone, Copy, Debug)]
    enum Key {
        Left,
        Right,
        Copy,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Key(Key),
        Focus(bool),
        Taken(f64),
        At(f64),
        Let(&'static str),
        Placed(WindowPlacement),
        Pressed,
        Scroller(&'static str),
        ScrollerMoved,
        Stand,
        Open,
        Chose,
        CloseForm,
        /// The stand-in's field can take the keyboard now.
        FieldAble,
        Figure(String),
        StandFigure,
    }

    #[derive(Debug)]
    enum Effect {
        Note(String),
        Copy(String),
        /// The stand-in's field made able at the program's next step, sent from another thread
        /// [`ABLE_AFTER`] later: the layer first tries an ask at the end of the turn that drew the
        /// field, so a step sent at once would make the field able before that try.
        Able,
        Stand(Place),
    }

    fn note(said: &str) -> Vec<Effect> {
        vec![Effect::Note(said.to_owned())]
    }

    impl Reach {
        fn copy(&mut self, by: &str) -> Vec<Effect> {
            self.copies += 1;
            vec![
                Effect::Note(format!("asked to copy by {by}")),
                Effect::Copy(format!("pamba reach {}", self.copies)),
            ]
        }
    }

    impl Program for Reach {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Key(Key::Left) => {
                    self.line -= STEP;
                    note("the left arrow key")
                }
                Message::Key(Key::Right) => {
                    self.line += STEP;
                    note("the right arrow key")
                }
                Message::Key(Key::Copy) => self.copy("Ctrl+C on the line"),
                Message::Pressed => self.copy("the press"),
                Message::Focus(focused) => {
                    self.focused = focused;
                    note(if focused {
                        "the line holds the keyboard"
                    } else {
                        "the line let the keyboard go"
                    })
                }
                Message::Taken(at) => {
                    self.taken = Some((at, self.line));
                    note("the line is taken")
                }
                Message::At(at) => {
                    if let Some((from, stood)) = self.taken {
                        self.line = stood + (at - from);
                    }
                    Vec::new()
                }
                Message::Let(how) => match self.taken.take() {
                    Some(_) => vec![Effect::Note(format!(
                        "the line is let go ({how}) and stands at {:.0}",
                        self.line
                    ))],
                    None => Vec::new(),
                },
                Message::Placed(placed) => vec![Effect::Note(format!(
                    "the window stands at {} {}, {} by {}, maximized {}",
                    placed.x, placed.y, placed.width, placed.height, placed.maximized
                ))],
                Message::Scroller("pressed") => {
                    self.moves = 0;
                    note("the block in the scroller is pressed")
                }
                Message::Scroller(what) => {
                    let moved = if self.moves > 0 {
                        "having followed the pointer"
                    } else {
                        "having seen no move"
                    };
                    vec![Effect::Note(format!(
                        "the block in the scroller: {what}, {moved}"
                    ))]
                }
                Message::ScrollerMoved => {
                    self.moves += 1;
                    Vec::new()
                }
                figure @ (Message::Figure(_) | Message::StandFigure) => self.figured(figure),
                Message::Stand => vec![
                    Effect::Note("asked to stand the keyboard at the line".to_owned()),
                    Effect::Stand(Place::Line),
                ],
                Message::Open => {
                    self.opened = true;
                    vec![
                        Effect::Note(
                            "asked to open, and to stand the keyboard at what opens".to_owned(),
                        ),
                        Effect::Stand(Place::Opened),
                    ]
                }
                Message::Chose => {
                    self.form = if self.stand_in {
                        Form::Unable
                    } else {
                        Form::Able
                    };
                    let mut effects = vec![
                        Effect::Note(
                            "chose Move, and asked to stand the keyboard at the form".to_owned(),
                        ),
                        Effect::Stand(Place::Form),
                    ];
                    if self.stand_in {
                        effects.push(Effect::Able);
                    }
                    effects
                }
                Message::FieldAble => {
                    if self.form == Form::Unable {
                        self.form = Form::Able;
                    }
                    note("the stand-in: the form's field can take the keyboard now")
                }
                Message::CloseForm => {
                    self.form = Form::Closed;
                    note("the form is closed")
                }
            }
        }
    }

    impl Reach {
        /// The steps of the figure's field and of the press that stands the keyboard in it.
        fn figured(&mut self, message: Message) -> Vec<Effect> {
            match message {
                Message::Figure(figure) => {
                    let line = format!("the figure holds {figure}");
                    self.figure = figure;
                    note(&line)
                }
                Message::StandFigure => vec![
                    Effect::Note("asked to stand the keyboard at the figure".to_owned()),
                    Effect::Stand(Place::Figure),
                ],
                other => note(&format!("not the figure's message: {other:?}")),
            }
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Reach {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Hand {
        fn note(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    impl Performer<Reach> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Note(line) => self.note(&line),
                Effect::Copy(text) => {
                    let hand = Self {
                        log: self.log.clone(),
                    };
                    pamba_windows::copy(&pamba_windows::Copied::plain(&*text), move |copied| {
                        match copied {
                            Ok(()) => hand.note(&format!("copied \"{text}\"")),
                            Err(why) => hand.note(&format!("not copied: {why}")),
                        }
                    });
                }
                Effect::Stand(place) => pamba_windows::focus(place),
                Effect::Able => {
                    let sender = messages.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(ABLE_AFTER);
                        // Refused only once the window has gone.
                        let _ = sender.send(Message::FieldAble);
                    });
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// The line: dragged by the pointer, moved by the arrow keys, and a place the keyboard is
    /// stood at.
    fn line(reach: &Reach, messages: &Messages<Message>) -> View {
        Border::new()
            .width(12.0)
            .height(120.0)
            .horizontal_alignment(HorizontalAlignment::Left)
            .margin(Thickness::new(reach.line, 0.0, 0.0, 0.0))
            .background(if reach.taken.is_some() {
                ThemeBrush::Accent
            } else {
                ThemeBrush::CardStroke
            })
            .pointer_cursor(InputSystemCursorShape::SizeWestEast)
            .is_tab_stop(true)
            .automation_name("The line")
            .capture_pointer_on_press(true)
            .on_got_focus(messages.callback(|_: FocusEventInfo| Message::Focus(true)))
            .on_lost_focus(messages.callback(|_: FocusEventInfo| Message::Focus(false)))
            .on_preview_key_down(messages.routed(|key: KeyEventInfo| {
                if key.key == VirtualKey::LEFT {
                    Some(Message::Key(Key::Left))
                } else if key.key == VirtualKey::RIGHT {
                    Some(Message::Key(Key::Right))
                } else if key.key == VirtualKey::C
                    && key.modifiers.contains(InputModifiers::CONTROL)
                {
                    Some(Message::Key(Key::Copy))
                } else {
                    None
                }
            }))
            .on_pointer_pressed(
                messages.callback(|at: PointerEventInfo| Message::Taken(at.window_x)),
            )
            .on_pointer_moved(messages.callback(|at: PointerEventInfo| Message::At(at.window_x)))
            .on_pointer_released(messages.callback(|_: PointerEventInfo| Message::Let("released")))
            .on_pointer_capture_lost(messages.message(Message::Let("capture lost")))
            .on_pointer_canceled(messages.message(Message::Let("canceled")))
            .named(Place::Line)
    }

    /// A block that takes the pointer, inside a scroller that scrolls.
    fn scroller(messages: &Messages<Message>) -> ScrollViewer {
        let held = Border::new()
            .height(120.0)
            .background(ThemeBrush::CardBackground)
            .automation_name("Held in the scroller")
            .capture_pointer_on_press(true)
            .on_pointer_pressed(
                messages.callback(|_: PointerEventInfo| Message::Scroller("pressed")),
            )
            .on_pointer_moved(messages.callback(|_: PointerEventInfo| Message::ScrollerMoved))
            .on_pointer_released(
                messages.callback(|_: PointerEventInfo| Message::Scroller("released")),
            )
            .on_pointer_capture_lost(messages.message(Message::Scroller("capture lost")))
            .on_pointer_canceled(messages.message(Message::Scroller("canceled")))
            .content(TextBlock::new().text("Held in the scroller"));
        let tall = StackPanel::new().children((
            held,
            Border::new()
                .height(1200.0)
                .content(TextBlock::new().text("What the scroller scrolls")),
        ));
        ScrollViewer::new().height(200.0).content(tall)
    }

    /// The presses that ask where the keyboard stands, and what one of them opens.
    fn asks(reach: &Reach, messages: &Messages<Message>) -> StackPanel {
        let ask = |name: &'static str, message: Message| {
            Button::new()
                .width(160.0)
                .height(32.0)
                .automation_name(name)
                .on_click(messages.message(message))
                .content(name)
        };
        // What opens is drawn only once it has been asked for: the drawing that first shows it
        // is the one the keyboard is stood in. The reactor tells of the keyboard's coming for a
        // `Border` alone, so where it stands is read from Windows by the script.
        let mut pressed: Vec<View> = vec![
            ask("Stand at the line", Message::Stand).into(),
            ask("Open", Message::Open).into(),
        ];
        if reach.opened {
            pressed.push(
                Button::new()
                    .width(160.0)
                    .height(32.0)
                    .automation_name("Opened")
                    .content("Opened")
                    .named(Place::Opened),
            );
        }
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children(pressed)
    }

    /// A menu whose item first shows a field and asks the keyboard there. Windows refuses that ask
    /// while the menu closes and puts the keyboard back on the menu's press, so the field takes it
    /// only when the ask is made again; and a press that closes the form, so that it can be chosen
    /// once more.
    fn form(reach: &Reach, messages: &Messages<Message>) -> StackPanel {
        let visit = Menu::new(
            [MenuItem::item("move", "Move")],
            messages.callback_press(|_: Item| Message::Chose),
        );
        let mut row: Vec<View> = vec![
            Button::new()
                .width(160.0)
                .height(32.0)
                .automation_name("Visit")
                .content("Visit")
                .menu(visit),
            Button::new()
                .width(160.0)
                .height(32.0)
                .automation_name("Close the form")
                .on_click(messages.message(Message::CloseForm))
                .content("Close the form")
                .into(),
        ];
        if reach.form != Form::Closed {
            row.push(
                TextBox::new()
                    .width(220.0)
                    .is_enabled(reach.form == Form::Able)
                    .automation_name("Form")
                    .named(Place::Form),
            );
        }
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children(row)
    }

    /// A field that holds a value when the keyboard comes to it, and the press that asks it there.
    fn figure(reach: &Reach, messages: &Messages<Message>) -> StackPanel {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children((
                TextBox::new()
                    .width(160.0)
                    .automation_name("The figure")
                    .text(&reach.figure)
                    .on_text_changed(
                        messages
                            .callback(|text: std::rc::Rc<str>| Message::Figure(text.to_string())),
                    )
                    .named(Place::Figure),
                Button::new()
                    .width(160.0)
                    .height(32.0)
                    .automation_name("Stand at the figure")
                    .on_click(messages.message(Message::StandFigure))
                    .content("Stand at the figure"),
            ))
    }

    fn view(reach: &Reach, messages: &Messages<Message>) -> Window {
        let content = StackPanel::new()
            .spacing(12.0)
            .margin(Thickness::uniform(16.0))
            .children((
                TextBlock::new().text(format!(
                    "The line stands at {:.0}; asked to copy {} times",
                    reach.line, reach.copies
                )),
                Button::new()
                    .automation_name("Copy")
                    .on_click(messages.message(Message::Pressed))
                    .content("Copy"),
                line(reach, messages),
                scroller(messages),
                asks(reach, messages),
                form(reach, messages),
                figure(reach, messages),
            ));
        Window::new(content)
            .title("Reach")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 300,
                y: 200,
                width: 900,
                height: 640,
                maximized: false,
            }))
            .on_placement(messages.callback(Message::Placed))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let mut arguments = std::env::args_os().skip(1);
        let log = arguments
            .next()
            .map_or_else(|| PathBuf::from("reach.log"), PathBuf::from);
        let stand_in = arguments.next().is_some_and(|word| word == "stand-in");
        let hand = Hand { log };
        hand.note(if stand_in {
            "reach starts, its form's field a stand-in"
        } else {
            "reach starts"
        });
        let reach = Reach {
            line: 100.0,
            taken: None,
            focused: false,
            figure: "12".to_owned(),
            copies: 0,
            moves: 0,
            opened: false,
            form: Form::Closed,
            stand_in,
        };
        // The program starts with the keyboard at the line, which is not the first control that
        // can take it.
        pamba_windows::run(reach, vec![Effect::Stand(Place::Line)], hand, view)
    }
}
