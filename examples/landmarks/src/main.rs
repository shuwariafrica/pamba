//! A window's regions as landmarks: a band holding a find box, a rail, the work holding two panes,
//! and a strip. Narrator names each as the keyboard or its landmark keys come into it.
//!
//! With the argument `red` the same window is drawn with no landmark, so a screen reader finds
//! none of its regions.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("landmarks draws a Windows window, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use pamba::{Never, Pressed, Program};
    use pamba_windows::ui::{
        Button, Grid, GridLength, Landmark, StackPanel, TextBlock, TextBox, View, landmark,
    };
    use pamba_windows::{Fault, Messages, Window};

    /// What the window holds: the visit's note as typed, and how many times a press was made.
    struct Shell {
        red: bool,
        note: String,
        pressed: u32,
    }

    #[derive(Clone)]
    enum Message {
        Typed(String),
        Pressed,
    }

    impl Program for Shell {
        type Message = Message;
        type Effect = Never;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
            match message {
                Message::Typed(note) => self.note = note,
                Message::Pressed => self.pressed += 1,
            }
            Vec::new()
        }
    }

    // No control here is wired as a press, so no press waits on what it asked for.
    impl Pressed for Shell {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    fn view(shell: &Shell, messages: &Messages<Message>) -> Window {
        let region = |kind: Landmark, name: &str, content: View| -> View {
            if shell.red {
                content
            } else {
                landmark(kind, name, content)
            }
        };
        let pane = |name: &str, field: &str| -> View {
            region(
                Landmark::Custom("pane".to_owned()),
                name,
                StackPanel::new()
                    .spacing(8.0)
                    .children((
                        TextBox::new()
                            .header(field)
                            .text(shell.note.as_str())
                            .on_text_changed(messages.callback(|text: std::rc::Rc<str>| {
                                Message::Typed(text.to_string())
                            })),
                        Button::new()
                            .on_click(messages.message(Message::Pressed))
                            .content("Save"),
                    ))
                    .into(),
            )
        };
        let find = region(
            Landmark::Search,
            "Find",
            TextBox::new().header("Find a client").into(),
        );
        let band = region(
            Landmark::Custom("band".to_owned()),
            "Title band",
            StackPanel::new()
                .spacing(16.0)
                .children((TextBlock::new().text("Desk"), find))
                .into(),
        );
        let rail = region(
            Landmark::Navigation,
            "Clients",
            StackPanel::new()
                .spacing(4.0)
                .children((
                    Button::new().content("Amina"),
                    Button::new().content("Baraka"),
                ))
                .into(),
        );
        let work = region(
            Landmark::Main,
            "Work",
            StackPanel::new()
                .spacing(16.0)
                .children((pane("Visit", "Note"), pane("Notes", "Reminder")))
                .into(),
        );
        let strip = region(
            Landmark::Custom("strip".to_owned()),
            "Status",
            TextBlock::new()
                .text(format!("Saved {} times", shell.pressed))
                .into(),
        );
        let body = Grid::new()
            .columns([GridLength::Pixel(200.0), GridLength::Star(1.0)])
            .children((rail, StackPanel::new().grid_column(1).children(vec![work])));
        let content = Grid::new()
            .rows([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
            .children((
                band,
                Grid::new().grid_row(1).children(vec![View::from(body)]),
                Grid::new().grid_row(2).children(vec![strip]),
            ));
        Window::new(content).title("Landmarks")
    }

    pub(super) fn run() -> Result<(), Fault> {
        let red = std::env::args().skip(1).any(|argument| argument == "red");
        let shell = Shell {
            red,
            note: String::new(),
            pressed: 0,
        };
        pamba_windows::run(shell, Vec::new(), (), view)
    }
}
