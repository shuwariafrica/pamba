//! Pictures read from bytes in memory, on a desktop: a thread of them in their rows, and one made
//! larger over the thread's pane while a bill stands beside it.
//!
//! Each file the arguments after the first name is read whole into memory, as the bytes a server
//! fetched would be, and shown in a row of the thread; the pane beside it holds a bill. A press on
//! a picture opens it larger over the thread's pane alone. "Save picture" saves its bytes as they
//! were sent, through Windows' own dialog. Each step, and what came of it, is appended, a line
//! each, to the file the first argument names.
//!
//! ```text
//! pictures <log> <picture>...
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("pictures runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
mod shown {
    use std::fs::{self, OpenOptions};
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::Arc;

    use pamba::{
        FileType, Format, Never, Performer, Pressed, Program, Running, Save, Sender, Unchosen,
        Undecoded,
    };
    use pamba_windows::ui::{
        Grid, GridLength, StackPanel, TextBlock, Thickness, View, larger_picture, picture,
    };
    use pamba_windows::{Copied, Fault, Messages, Told, Window};

    struct Thread {
        /// Each picture's bytes, as sent, and what it is called.
        sent: Vec<(Arc<[u8]>, String)>,
        /// The picture made larger, by its place in the thread.
        larger: Option<usize>,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Open(usize),
        Close,
        Save(usize),
        Saved(usize, Result<Option<PathBuf>, Unchosen>),
        Undecoded(usize, Undecoded),
        /// A zoom of the larger picture ended at this share of its own size, in hundredths.
        Zoomed(u32),
        Told(String),
    }

    enum Effect {
        Save(usize, Save),
        Write(PathBuf, Arc<[u8]>),
        Log(String),
    }

    impl Program for Thread {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            match message {
                Message::Open(index) => {
                    self.larger = Some(index);
                    vec![Effect::Log(format!("opened {index}"))]
                }
                Message::Close => {
                    self.larger = None;
                    vec![Effect::Log("closed".to_owned())]
                }
                Message::Save(index) => {
                    let Some((bytes, _)) = self.sent.get(index) else {
                        return Vec::new();
                    };
                    let format = Format::of(bytes).unwrap_or(Format::Png);
                    let name = format!("Picture {}.{}", index + 1, format.extension());
                    vec![Effect::Save(
                        index,
                        Save::new(name)
                            .file_type(FileType::new(format.media_type(), [format.extension()])),
                    )]
                }
                Message::Saved(index, Ok(Some(path))) => match self.sent.get(index) {
                    Some((bytes, _)) => vec![Effect::Write(path, Arc::clone(bytes))],
                    None => Vec::new(),
                },
                Message::Saved(_, Ok(None)) => vec![Effect::Log("save chose nothing".to_owned())],
                Message::Saved(_, Err(why)) => vec![Effect::Log(format!("save not shown: {why}"))],
                Message::Undecoded(index, why) => {
                    vec![Effect::Log(format!("picture {index} not read: {why}"))]
                }
                Message::Zoomed(share) => vec![Effect::Log(format!("zoomed {share}"))],
                Message::Told(told) => vec![Effect::Log(format!("told: {told}"))],
            }
        }
    }

    // Each press's step holds what it comes to.
    impl Pressed for Thread {
        type Place = Never;

        fn answered(&self) -> bool {
            true
        }
    }

    struct Hand {
        log: PathBuf,
    }

    impl Hand {
        fn log(&self, line: &str) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    impl Performer<Thread> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Save(index, save) => {
                    let messages = messages.clone();
                    pamba_windows::save_file(&save, move |saved| {
                        let _ = messages.send(Message::Saved(index, saved));
                    });
                }
                Effect::Write(path, bytes) => match fs::write(&path, &*bytes) {
                    Ok(()) => self.log(&format!(
                        "wrote {} bytes to {}",
                        bytes.len(),
                        path.display()
                    )),
                    Err(error) => self.log(&format!("not written: {error}")),
                },
                Effect::Log(line) => self.log(&line),
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    fn view(thread: &Thread, messages: &Messages<Message>) -> Window {
        let rows: Vec<View> = thread
            .sent
            .iter()
            .enumerate()
            .map(|(index, (bytes, words))| {
                let save: Rc<str> = Rc::from("Save picture");
                picture(Arc::clone(bytes), words.as_str())
                    .on_press(messages.press(Message::Open(index)))
                    .on_undecoded(
                        messages.callback(move |why: Undecoded| Message::Undecoded(index, why)),
                    )
                    .menu([(save, messages.press(Message::Save(index)))])
                    .copies(Copied::protected_picture(Arc::clone(bytes), words.as_str()))
                    .into()
            })
            .collect();
        let mut pane: Vec<View> = vec![
            StackPanel::new()
                .spacing(8.0)
                .margin(Thickness::uniform(16.0))
                .children(rows)
                .into(),
        ];
        if let Some((index, (bytes, words))) = thread
            .larger
            .and_then(|index| thread.sent.get(index).map(|sent| (index, sent)))
        {
            pane.push(
                larger_picture(
                    Arc::clone(bytes),
                    words.as_str(),
                    "Close",
                    messages.press(Message::Close),
                )
                .zoom_words({
                    let zoomed = messages.callback(Message::Zoomed);
                    move |share| {
                        zoomed.call(share);
                        format!("{share} per cent")
                    }
                })
                .acts([(
                    Rc::from("Save picture"),
                    messages.press(Message::Save(index)),
                )])
                .copies(Copied::protected_picture(Arc::clone(bytes), words.as_str()))
                .into(),
            );
        }
        let bill = StackPanel::new()
            .spacing(8.0)
            .margin(Thickness::uniform(16.0))
            .grid_column(1)
            .children(vec![
                TextBlock::new().text("Bill 0412").into(),
                TextBlock::new()
                    .text("Massage, 60 minutes   4,500.00")
                    .into(),
                TextBlock::new().text("Due   4,500.00").into(),
            ]);
        Window::new(
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Star(1.0)])
                .children(vec![Grid::new().children(pane).into(), bill.into()]),
        )
        .title("Pictures")
        .on_told(messages.callback(|told: Told| Message::Told(told.to_string())))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let mut arguments = std::env::args_os().skip(1);
        let log = arguments
            .next()
            .map_or_else(|| PathBuf::from("pictures.log"), PathBuf::from);
        let sent = arguments
            .filter_map(|path| {
                let bytes = fs::read(&path).ok()?;
                let name = PathBuf::from(&path)
                    .file_name()?
                    .to_string_lossy()
                    .into_owned();
                Some((Arc::from(bytes), format!("Picture {name}")))
            })
            .collect();
        pamba_windows::run(
            Thread { sent, larger: None },
            Vec::new(),
            Hand { log },
            view,
        )
    }
}
