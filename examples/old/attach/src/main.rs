//! Files attached to a reply, on a desktop: by Windows' own dialog ("Attach files"), by a drop on
//! the area beneath, and by a paste into the reply's box, a copied picture written as PNG. "Open
//! each" opens every attachment again as a program does at Send, and says what came of it. Copies
//! of what has no path of its own go into `attach copies` in the system's temporary folder. Each
//! step is appended, a line each, to the file the first argument names.
//!
//! ```text
//! attach <log>
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("attach runs on Windows alone");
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
    use std::rc::Rc;

    use pamba::{
        Attachment, Never, Open, Performer, Pressed, Program, Running, Sender, Unattached,
    };
    use pamba_windows::ui::{
        Border, Button, StackPanel, TextBlock, TextBox, ThemeBrush, Thickness, View,
    };
    use pamba_windows::{Attached, Fault, Messages, Told, Window};

    struct Reply {
        copies: PathBuf,
        attached: Vec<Attachment>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Pick,
        Picked(Result<Vec<Attachment>, Unattached>),
        Dropped(Attached),
        Pasted(Attached),
        Typed(String),
        OpenEach,
        Told(String),
    }

    enum Effect {
        Pick,
        Log(String),
    }

    fn listed(how: &str, attached: &Attached) -> String {
        match attached {
            Ok(attachments) => {
                let each: Vec<String> = attachments
                    .iter()
                    .map(|attachment| {
                        format!(
                            "'{}' {} {} bytes at '{}'",
                            attachment.name(),
                            attachment.media().as_str(),
                            attachment.size(),
                            attachment.kept().path().display()
                        )
                    })
                    .collect();
                format!("{how}: {} [{}]", attachments.len(), each.join("; "))
            }
            Err(why) => format!("{how}: refused: {why} ({why:?})"),
        }
    }

    impl Reply {
        fn take(&mut self, how: &str, attached: Attached) -> Vec<Effect> {
            let line = listed(how, &attached);
            if let Ok(attachments) = attached {
                self.attached.extend(attachments);
            }
            vec![Effect::Log(line)]
        }
    }

    impl Program for Reply {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Pick => vec![Effect::Log("pick asked".to_owned()), Effect::Pick],
                Message::Picked(picked) => self.take("picked", picked),
                Message::Dropped(dropped) => self.take("dropped", dropped),
                Message::Pasted(pasted) => self.take("pasted", pasted),
                Message::Typed(text) => vec![Effect::Log(format!("reply holds '{text}'"))],
                Message::OpenEach => self
                    .attached
                    .iter()
                    .map(|attachment| {
                        Effect::Log(match attachment.kept().open() {
                            Ok(opened) => format!(
                                "opened '{}' as {}",
                                attachment.name(),
                                opened.media().as_str()
                            ),
                            Err(why) => format!("not opened '{}': {why:?}", attachment.name()),
                        })
                    })
                    .collect(),
                Message::Told(told) => vec![Effect::Log(format!("told: {told}"))],
            }
        }
    }

    // Each press's step holds what it comes to.
    impl Pressed for Reply {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Performer<Reply> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Pick => {
                    let messages = messages.clone();
                    pamba_windows::attach_files(&Open::new(0), move |picked| {
                        let _ = messages.send(Message::Picked(picked));
                    });
                }
                Effect::Log(line) => {
                    if let Ok(mut file) =
                        OpenOptions::new().create(true).append(true).open(&self.log)
                    {
                        let _ = writeln!(file, "{line}");
                    }
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn press(messages: &Messages<Message>, name: &'static str, message: Message) -> View {
        Button::new()
            .height(32.0)
            .automation_name(name)
            .on_click(messages.press(message))
            .content(name)
            .into()
    }

    fn view(reply: &Reply, messages: &Messages<Message>) -> Window {
        let box_ = TextBox::new()
            .automation_name("Reply")
            .on_text_changed(messages.callback(|text: Rc<str>| Message::Typed(text.to_string())));
        let drop_area = Border::new()
            .automation_name("Drop files here")
            .height(160.0)
            .background(ThemeBrush::SolidBackground)
            .content(TextBlock::new().text("Drop files here"));
        let count = format!("{} attached", reply.attached.len());
        Window::new(
            StackPanel::new()
                .spacing(12.0)
                .margin(Thickness::uniform(16.0))
                .children(vec![
                    press(messages, "Attach files", Message::Pick),
                    pamba_windows::pasting(
                        box_,
                        reply.copies.clone(),
                        "Pasted picture",
                        messages.callback(Message::Pasted),
                    )
                    .into(),
                    pamba_windows::dropping(
                        drop_area,
                        "Attach",
                        reply.copies.clone(),
                        messages.callback(Message::Dropped),
                    )
                    .into(),
                    press(messages, "Open each", Message::OpenEach),
                    TextBlock::new().automation_name(&count).text(&count).into(),
                ]),
        )
        .title("Attach")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("attach.log"), PathBuf::from);
        let copies = std::env::temp_dir().join("attach copies");
        pamba_windows::run(
            Reply {
                copies,
                attached: Vec::new(),
            },
            Vec::new(),
            Hand { log },
            view,
        )
    }
}
