//! Which Escape a form hears after the controls inside it have had it.
//!
//! The window is one form round a combo box of 48 times with no choice, an empty one, one with no
//! choice, one with a choice, a field, a radio button and a date picker. The form hears each key going down before the controls do, through
//! `on_preview_key_down`, and writes `preview: Escape` for an Escape without taking it; it hears
//! it again after them, through `on_key_down`, only where no control inside took it, and then
//! writes `heard: Escape`. Each line is appended to the file its first argument names, so a take
//! that presses Escape on each control in turn reads, from the lines, which Escapes a control
//! took: one that closed an open list or calendar leaves `preview` alone, or nothing where the list
//! held the keyboard. With `steps.txt` the hand reads `expected-answers.txt`, and the log is
//! `expected-log.txt`.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("escape shows which Escape a form hears, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use pamba::{Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        Border, CalendarDatePicker, ComboBox, KeyEventInfo, RadioButton, StackPanel, TextBox,
        Thickness, View, VirtualKey,
    };
    use pamba_windows::{Fault, Messages, Window};

    struct Form {
        log: Rc<Path>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Heard,
    }

    impl Program for Form {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            match message {
                Message::Heard => write(&self.log, "heard: Escape"),
            }
            Vec::new()
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Form {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand;

    impl Performer<Form> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Never, _messages: &Sender<Message>) {
            match effect {}
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// Appends one line to the log in one write, so that no line is torn.
    fn write(log: &Path, line: &str) {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }

    fn view(form: &Form, messages: &Messages<Message>) -> Window {
        let log = Rc::clone(&form.log);
        let times: Vec<String> = (0..48)
            .map(|half| format!("{:02}:{:02}", half / 2, half % 2 * 30))
            .collect();
        let controls: Vec<View> = vec![
            ComboBox::new()
                .automation_name("Times")
                .items_source(times.iter().map(String::as_str))
                .into(),
            ComboBox::new()
                .automation_name("Nothing")
                .items_source(Vec::<&str>::new())
                .into(),
            ComboBox::new()
                .automation_name("No choice")
                .items_source(["Cash", "Card", "Mobile money"])
                .into(),
            ComboBox::new()
                .automation_name("A choice")
                .items_source(["Cash", "Card", "Mobile money"])
                .selected_index(1)
                .into(),
            TextBox::new().automation_name("Words").into(),
            RadioButton::new()
                .automation_name("One")
                .content("One")
                .into(),
            CalendarDatePicker::new().automation_name("The date").into(),
        ];
        let form = Border::new()
            .padding(Thickness::uniform(16.0))
            .on_preview_key_down(messages.routed(move |key: KeyEventInfo| {
                if key.key == VirtualKey::ESCAPE {
                    write(&log, "preview: Escape");
                }
                None
            }))
            .on_key_down(messages.routed(|key: KeyEventInfo| {
                (key.key == VirtualKey::ESCAPE).then_some(Message::Heard)
            }))
            .content(StackPanel::new().spacing(8.0).children(controls));
        Window::new(form).title("Escape")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log: Rc<Path> = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("escape.log"), PathBuf::from)
            .into();
        write(&log, "started");
        pamba_windows::run(Form { log }, Vec::new(), Hand, view)
    }
}
