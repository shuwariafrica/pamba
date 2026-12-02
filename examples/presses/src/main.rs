//! What Windows gives a press's handler, taken on a desktop.
//!
//! It draws a press and counts its drawings: the press's callbacks carry the number of the drawing
//! they were made in. Each thing the program hears is a line in the file its first argument names,
//! with three clocks beside it: microseconds since the program started, Windows' tick count in
//! milliseconds since the computer started (`tick`), and the time Windows gives the message being
//! handled, on the same clock (`message`). The press is heard four ways: its click, a pointer going
//! down on it and a key going down or up on it while Windows routes them, and a double tap.
//!
//! Beside it: presses that arm the next press of the press to stop the window's thread for two
//! seconds, alone, or with the press removed or disabled by the drawing after; one that brings the
//! press back; one that makes twenty drawings one after another, each written as its step ends,
//! as the reactor reports an ask made at that moment done, and at the next frame XAML renders; and
//! one that keeps the window's thread busy for two seconds once its step ends, with work of its own
//! that puts itself on the window's dispatcher queue again at normal priority each time it runs;
//! "Busy soon" does the same 600 ms after its step, with work put on the window's queue and no
//! message through the program's loop, so that the keyboard can be moved into a field before the
//! thread is busy and the stall is neither a press nor news.
//!
//! The press is wired as a press, taken once, or with `message`, as the program's wiring says.
//! Three more are wired as presses: "Another", a second control; "Quiet", whose step changes
//! nothing drawn; and "Visit", the reactor's own menu of two items. Each step is a line beginning
//! `step:`, and each press the layer hands to the program's `early` is a step of its own,
//! `step: early`.
//!
//! "Send" is a press whose outcome comes later: its step asks for work, whose outcome is sent after
//! one second or three, as "Answer after one second" and "Answer after three seconds" set, and the
//! program is not answered between. It carries the number "Change the number" counts up, and a
//! press of "Send" made again before the outcome is told where its number differs from the one on
//! its way, `step: not sent`. "Begin" asks for the same work and shows at once that it has begun,
//! so the program stays answered; its outcome comes as news, and the drawing after it puts another
//! act on "Act", whose click writes which act its callback carried. "Hold the window" stops the
//! window's thread for two seconds.
//!
//! Beside them, what the person enters: the field "Entry", wired with `callback`, and two presses
//! that carry its text as the drawing held it, Enter in the field and "Take the entry"; and "Show
//! the row", wired with `message`, which shows a row holding "In the row" above "Moved", so that
//! "Moved" moves down.
//!
//! Beside those, a field of each kind the layer waits for at a press, each wired with `callback`:
//! "Second entry", which "Remove the second entry" takes out of the drawing and brings back, and
//! "Secret", a password box, one after the other in the keyboard's order; "Suggest", a suggesting
//! box; "Choice", an editable list, whose typed text the reactor tells no program; and "Set by the
//! program", whose text "Set the text" sets in its step. Enter in any of them, or "Take the
//! fields", is a press whose step writes every field as the program's state holds it.
//!
//! Below them, "Scanned entry", a text box, and "Scanned suggest", a suggesting box, whose texts
//! the drawing declares, as a counter's field for one scanned code at a time: Enter in either is a
//! press whose step writes both as the state holds them, empties both, and keeps the window's
//! thread busy for two seconds, so that the next code is entered behind the stall. Below them,
//! "Quick scan", a text box whose Enter is a press whose step writes it, empties it and keeps
//! nothing busy, for codes entered one after another at a counter's pace.
//!
//! Last, "Open the till form" opens a form whose step asks the keyboard to its one field, "Till
//! figure", and "Open the till form, busy" does the same and keeps the window's thread busy for two
//! seconds once its step ends. What the person types before the keyboard arrives is given there by
//! the layer. Her Enter made then takes the figure where she typed one before it, `step: till
//! taken`, and nothing where she did not; keys that did not arrive are a step of their own, `step:
//! unarrived`. Enter in the field takes the figure as well.
//!
//! Beside the till, "Pay the card" draws "Confirm the card" where it stood, of the same size, and
//! "Confirm the card" draws "Pay the card" back: a double click on the first lands its second press
//! on the confirmation, which the program answers with nothing, `step: confirm unseen`.
//!
//! On a signed-in Windows desktop, start it with the path of a log, then run `facts.ps1` beside
//! this crate's manifest with a steps file, which writes its own acts into the same log.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    println!("presses takes facts of Windows' input, and runs on Windows alone");
}

#[cfg(windows)]
fn main() -> Result<(), pamba_windows::Fault> {
    shown::run()
}

#[cfg(windows)]
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    dead_code,
    elided_lifetimes_in_paths,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    trivial_casts,
    unreachable_pub,
    unsafe_code,
    reason = "written by Microsoft's generator from XAML's own metadata: see `tools/bind`"
)]
#[rustfmt::skip]
mod bindings;

#[cfg(windows)]
mod shown {
    use std::cell::{Cell, RefCell};
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::thread;
    use std::time::{Duration, Instant};

    use pamba::{Lost, Never, Performer, Pressed, Program, Running, Sender};
    use pamba_windows::ui::{
        AutoSuggestBox, Border, Button, Callback, ComboBox, ElementObservation, ElementRef, Key,
        KeyEventInfo, Menu, MenuExt as _, MenuItem, Orientation, PasswordBox, PointerEventInfo,
        StackPanel, SwapChainPanel, SwapChainPanelEvent, TextBlock, TextBox, Thickness, View,
        VirtualKey, WindowPlacement, WindowVisuals, keyed,
    };
    use pamba_windows::{Fault, Messages, Told, Window};

    use crate::bindings::{DispatcherQueue, DispatcherQueueHandler, DispatcherQueuePriority};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetMessageTime() -> i32;
        fn GetDoubleClickTime() -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount64() -> u64;
    }

    /// How many drawings make the chain of B3.
    const CHAIN: u32 = 20;
    /// How long an armed press stops the window's thread, and how long "Keep busy" keeps it busy.
    const FREEZE: Duration = Duration::from_secs(2);
    /// How long after its step "Busy soon" makes the thread busy.
    const SOON: Duration = Duration::from_millis(600);

    thread_local! {
        static LOG: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
        static STARTED: Instant = Instant::now();
        /// The number of the drawing being made, counted as the view is asked for one.
        static DRAWING: Cell<u64> = const { Cell::new(0) };
        static PANEL: ElementRef<SwapChainPanel> = ElementRef::new();
        static RENDERING: RefCell<Option<ElementObservation>> = const { RefCell::new(None) };
        /// The step of the chain whose first rendered frame is awaited, and the sender to ask the
        /// next one with.
        static AWAITED: RefCell<Option<(u32, Sender<Message>)>> = const { RefCell::new(None) };
    }

    /// Appends one line to the log, with the three clocks read now.
    fn write(what: &str) {
        let micros = STARTED.with(Instant::elapsed).as_micros();
        // SAFETY: GetTickCount64 takes nothing and reads a counter.
        let tick = unsafe { GetTickCount64() };
        // SAFETY: GetMessageTime takes nothing and reads the thread's last message's time.
        let message = unsafe { GetMessageTime() };
        // One write for the whole line: the hand appends to the same file, and a line written in
        // pieces can be torn by its line.
        let line = format!("t={micros} tick={tick} message={message} {what}\n");
        LOG.with_borrow(|log| {
            if let Some(log) = log
                && let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log)
            {
                let _ = file.write_all(line.as_bytes());
            }
        });
    }

    fn double_click_time() -> u32 {
        // SAFETY: GetDoubleClickTime takes nothing and reads a setting.
        unsafe { GetDoubleClickTime() }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Arm {
        Nothing,
        Freeze,
        Remove,
        Disable,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Shown {
        Enabled,
        Disabled,
        Removed,
    }

    /// How the press is wired.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Wiring {
        Press,
        Message,
    }

    /// What a press was made on.
    #[derive(Clone, Debug)]
    enum On {
        Press,
        Another,
        Quiet,
        Item(Chosen),
        Send(u32),
        Begin,
        /// "Act", whichever act its callback carried: the click writes that.
        Act,
        Entry(String),
        InTheRow,
        Moved,
    }

    impl On {
        fn name(&self) -> String {
            match self {
                Self::Item(item) => format!("item {item:?}"),
                Self::Send(number) => format!("Send {number}"),
                Self::Entry(text) => format!("entry {text:?}"),
                Self::InTheRow => "In the row".to_owned(),
                other => format!("{other:?}"),
            }
        }
    }

    /// How far the work "Begin" asks for has come.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Work {
        NotBegun,
        Begun,
        Done,
    }

    /// What "Act" does: it is changed by the drawing after the work's outcome.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Act {
        CancelTheWork,
        PrintTheReceipt,
    }

    /// An item of the menu.
    #[derive(Clone, Copy, Debug)]
    enum Chosen {
        Move,
        Cancel,
    }

    struct Presses {
        armed: Arm,
        shown: Shown,
        wiring: Wiring,
        /// Every step but the quiet press's, shown, so that the quiet press's step draws nothing.
        steps: u32,
        /// What "Send" carries.
        number: u32,
        /// The number sent whose outcome has not come.
        sending: Option<u32>,
        /// How long the outcome of work takes.
        answer: Duration,
        work: Work,
        /// What the field holds, as its last change told.
        entry: String,
        /// "In the row" is shown above "Moved".
        row: bool,
        /// The fields beside the entry, each as its last change told.
        second: String,
        secret: String,
        suggest: String,
        told_set: String,
        chosen: Option<usize>,
        /// What the program itself sets "Set by the program" to.
        set: String,
        /// "Second entry" is drawn.
        second_shown: bool,
        /// The scanned fields, each as its last change told, and emptied by the step of Enter.
        scanned: String,
        /// "Quick scan", as its last change told, and emptied by the step of Enter.
        quick: String,
        /// The till form is open, its figure as its last change told.
        till: Option<String>,
        /// "Confirm the card" stands where "Pay the card" stood.
        confirming: bool,
        scanned_suggest: String,
    }

    #[derive(Clone, Debug)]
    enum Message {
        Pressed {
            drawing: u64,
        },
        Doubled {
            drawing: u64,
        },
        Armed(Arm),
        Restored,
        Chained(u32),
        Wired(Wiring),
        Other {
            drawing: u64,
        },
        Quiet {
            drawing: u64,
        },
        Chose {
            item: Chosen,
            drawing: u64,
        },
        /// A press the layer handed to the program's `early`.
        Early {
            on: On,
            drawing: u64,
        },
        Busy,
        BusySoon,
        Send {
            number: u32,
            drawing: u64,
        },
        /// The outcome of sending this number.
        Sent(u32),
        /// A press of "Send" made again before the outcome, with another number than the one on
        /// its way.
        NotSent {
            number: u32,
            on_way: u32,
        },
        Changed,
        Held,
        AnswerAfter(Duration),
        Begin {
            drawing: u64,
        },
        /// The outcome of the work "Begin" asked for.
        Done,
        Act {
            act: Act,
            drawing: u64,
        },
        /// The field's text changed to this.
        Typed(String),
        /// A press that carries the field's text as the drawing held it.
        Entered {
            text: String,
            by: &'static str,
            drawing: u64,
        },
        Row,
        InTheRow {
            drawing: u64,
        },
        Moved {
            drawing: u64,
        },
        TypedSecond(String),
        TypedSecret(String),
        TypedSuggest(String),
        TypedSet(String),
        Chosen(Option<usize>),
        SetText,
        RemoveSecond,
        EnteredIn {
            by: &'static str,
            drawing: u64,
        },
        TypedScanned(String),
        TypedScannedSuggest(String),
        /// Enter in a scanned field.
        Scanned {
            drawing: u64,
        },
        TypedQuick(String),
        /// Enter in "Quick scan".
        QuickScanned {
            drawing: u64,
        },
        /// The till form is opened, with the thread kept busy after its step or not.
        OpenTill {
            busy: bool,
        },
        TypedTill(String),
        /// The till's figure is taken: by Enter in its field, or by her Enter made ahead.
        Tilled {
            by: &'static str,
        },
        /// Keys of hers did not arrive at the till's figure.
        Unarrived {
            keys: usize,
            taking: bool,
        },
        PayCard,
        ConfirmCard,
        /// A press of the card the layer handed to the program's `unseen`, which it did not take.
        Unseen(&'static str),
    }

    /// Where the program asks the keyboard to stand.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Place {
        TillFigure,
    }

    #[derive(Debug)]
    enum Effect {
        Freeze,
        Chain(u32),
        Busy,
        BusySoon,
        Send { number: u32, after: Duration },
        Work { after: Duration },
        Focus(Place),
    }

    impl Program for Presses {
        type Message = Message;
        type Effect = Effect;
        type Subscription = Never;
        type Moment = ();

        fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
            let now = DRAWING.get();
            if !matches!(message, Message::Quiet { .. }) {
                self.steps += 1;
            }
            match message {
                Message::Pressed { drawing } => {
                    write(&format!(
                        "step: pressed, carried drawing {drawing}, now drawing {now}, armed {:?}",
                        self.armed
                    ));
                    let armed = std::mem::replace(&mut self.armed, Arm::Nothing);
                    match armed {
                        Arm::Nothing => Vec::new(),
                        Arm::Freeze => vec![Effect::Freeze],
                        Arm::Remove => {
                            self.shown = Shown::Removed;
                            vec![Effect::Freeze]
                        }
                        Arm::Disable => {
                            self.shown = Shown::Disabled;
                            vec![Effect::Freeze]
                        }
                    }
                }
                Message::Doubled { drawing } => {
                    write(&format!(
                        "heard: double tap, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                Message::Armed(arm) => {
                    write(&format!("step: armed {arm:?}"));
                    self.armed = arm;
                    Vec::new()
                }
                Message::Restored => {
                    write("step: restored");
                    self.shown = Shown::Enabled;
                    Vec::new()
                }
                Message::Chained(step) => vec![Effect::Chain(step)],
                Message::Wired(wiring) => {
                    write(&format!("step: wired {wiring:?}"));
                    self.wiring = wiring;
                    Vec::new()
                }
                Message::Other { drawing } => {
                    write(&format!(
                        "step: another, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                Message::Quiet { drawing } => {
                    write(&format!(
                        "step: quiet, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                Message::Chose { item, drawing } => {
                    write(&format!(
                        "step: chose {item:?}, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                Message::Early { on, drawing } => {
                    write(&format!(
                        "step: early, {}, carried drawing {drawing}, now drawing {now}",
                        on.name()
                    ));
                    Vec::new()
                }
                Message::Busy => {
                    write("step: busy");
                    vec![Effect::Busy]
                }
                Message::BusySoon => {
                    write("step: busy soon");
                    vec![Effect::BusySoon]
                }
                till @ (Message::OpenTill { .. }
                | Message::TypedTill(_)
                | Message::Tilled { .. }
                | Message::Unarrived { .. }) => self.till(till),
                Message::PayCard => {
                    write("step: pay the card");
                    self.confirming = true;
                    Vec::new()
                }
                Message::ConfirmCard => {
                    write("step: confirm the card");
                    self.confirming = false;
                    Vec::new()
                }
                Message::Unseen(what) => {
                    write(&format!("step: {what} unseen"));
                    Vec::new()
                }
                later => self.later(later, now),
            }
        }
    }

    impl Presses {
        /// The steps of the till form and of what the person typed ahead of it.
        fn till(&mut self, message: Message) -> Vec<Effect> {
            match message {
                Message::OpenTill { busy } => {
                    write(&format!("step: till form opens, busy {busy}"));
                    self.till = Some(String::new());
                    let mut effects = vec![Effect::Focus(Place::TillFigure)];
                    if busy {
                        effects.push(Effect::Busy);
                    }
                    effects
                }
                Message::TypedTill(text) => {
                    write(&format!("state: till {text:?}"));
                    if self.till.is_some() {
                        self.till = Some(text);
                    }
                    Vec::new()
                }
                Message::Tilled { by } => {
                    write(&format!("step: till taken {:?} by {by}", self.till.take()));
                    Vec::new()
                }
                Message::Unarrived { keys, taking } => {
                    write(&format!(
                        "step: unarrived {keys} keys at the till's figure, enter among them {taking}"
                    ));
                    Vec::new()
                }
                other => {
                    write(&format!("till: not the till's message {other:?}"));
                    Vec::new()
                }
            }
        }

        /// The steps of the fields beside the entry and of the presses that take them.
        fn fields(&mut self, message: Message, now: u64) -> Vec<Effect> {
            match message {
                Message::TypedSecond(text) => {
                    write(&format!("state: second {text:?}"));
                    self.second = text;
                    Vec::new()
                }
                Message::TypedSecret(text) => {
                    write(&format!("state: secret {text:?}"));
                    self.secret = text;
                    Vec::new()
                }
                Message::TypedSuggest(text) => {
                    write(&format!("state: suggest {text:?}"));
                    self.suggest = text;
                    Vec::new()
                }
                Message::TypedSet(text) => {
                    write(&format!("state: set {text:?}"));
                    self.told_set = text;
                    Vec::new()
                }
                Message::Chosen(index) => {
                    write(&format!("state: chosen {index:?}"));
                    self.chosen = index;
                    Vec::new()
                }
                Message::SetText => {
                    "set by the step".clone_into(&mut self.set);
                    write(&format!("step: set the text to {:?}", self.set));
                    Vec::new()
                }
                Message::RemoveSecond => {
                    self.second_shown = !self.second_shown;
                    write(&format!("step: second entry drawn {}", self.second_shown));
                    Vec::new()
                }
                Message::EnteredIn { by, drawing } => {
                    write(&format!(
                        "step: entered in the fields by {by}, state entry {:?}, second {:?}, secret {:?}, \
                         suggest {:?}, set {:?}, chosen {:?}, carried drawing {drawing}, now drawing {now}",
                        self.entry,
                        self.second,
                        self.secret,
                        self.suggest,
                        self.told_set,
                        self.chosen
                    ));
                    Vec::new()
                }
                Message::TypedScanned(text) => {
                    write(&format!("state: scanned {text:?}"));
                    self.scanned = text;
                    Vec::new()
                }
                Message::TypedScannedSuggest(text) => {
                    write(&format!("state: scanned suggest {text:?}"));
                    self.scanned_suggest = text;
                    Vec::new()
                }
                Message::Scanned { drawing } => {
                    write(&format!(
                        "step: scanned, state scanned {:?}, scanned suggest {:?}, carried drawing \
                         {drawing}, now drawing {now}; both emptied, the thread kept busy",
                        self.scanned, self.scanned_suggest
                    ));
                    self.scanned.clear();
                    self.scanned_suggest.clear();
                    vec![Effect::Busy]
                }
                Message::TypedQuick(text) => {
                    write(&format!("state: quick {text:?}"));
                    self.quick = text;
                    Vec::new()
                }
                Message::QuickScanned { drawing } => {
                    write(&format!(
                        "step: quick scan, state quick {:?}, carried drawing {drawing}, now drawing \
                         {now}; emptied, nothing kept busy",
                        self.quick
                    ));
                    self.quick.clear();
                    Vec::new()
                }
                other => {
                    write(&format!("fields: not a field's message {other:?}"));
                    Vec::new()
                }
            }
        }

        /// The steps of item 18's facts: work whose outcome comes later, and what the person
        /// enters.
        #[expect(
            clippy::too_many_lines,
            reason = "one match holds each step of the work and of what the person enters"
        )]
        fn later(&mut self, message: Message, now: u64) -> Vec<Effect> {
            match message {
                Message::Send { number, drawing } => {
                    write(&format!(
                        "step: send {number}, carried drawing {drawing}, now drawing {now}"
                    ));
                    self.sending = Some(number);
                    vec![Effect::Send {
                        number,
                        after: self.answer,
                    }]
                }
                Message::Sent(number) => {
                    write(&format!("step: sent {number}"));
                    if self.sending == Some(number) {
                        self.sending = None;
                    }
                    Vec::new()
                }
                Message::NotSent { number, on_way } => {
                    write(&format!(
                        "step: not sent, {number} differs from {on_way} on its way"
                    ));
                    Vec::new()
                }
                Message::Changed => {
                    self.number += 1;
                    write(&format!("step: number {}", self.number));
                    Vec::new()
                }
                Message::Held => {
                    write("step: hold");
                    vec![Effect::Freeze]
                }
                Message::AnswerAfter(after) => {
                    write(&format!("step: answer after {} ms", after.as_millis()));
                    self.answer = after;
                    Vec::new()
                }
                Message::Begin { drawing } => {
                    write(&format!(
                        "step: begin, carried drawing {drawing}, now drawing {now}"
                    ));
                    self.work = Work::Begun;
                    vec![Effect::Work { after: self.answer }]
                }
                Message::Done => {
                    write("step: done");
                    self.work = Work::Done;
                    Vec::new()
                }
                Message::Act { act, drawing } => {
                    write(&format!(
                        "step: act {act:?}, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                Message::Typed(text) => {
                    write(&format!("state: entry {text:?}"));
                    self.entry = text;
                    Vec::new()
                }
                Message::Entered { text, by, drawing } => {
                    write(&format!(
                        "step: entered by {by}, carried {text:?}, state {:?}, carried drawing \
                     {drawing}, now drawing {now}",
                        self.entry
                    ));
                    Vec::new()
                }
                Message::Row => {
                    write("step: row");
                    self.row = !self.row;
                    Vec::new()
                }
                Message::InTheRow { drawing } => {
                    write(&format!(
                        "step: in the row, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                Message::Moved { drawing } => {
                    write(&format!(
                        "step: moved, carried drawing {drawing}, now drawing {now}"
                    ));
                    Vec::new()
                }
                field @ (Message::TypedSecond(_)
                | Message::TypedSecret(_)
                | Message::TypedSuggest(_)
                | Message::TypedSet(_)
                | Message::Chosen(_)
                | Message::SetText
                | Message::RemoveSecond
                | Message::EnteredIn { .. }
                | Message::TypedScanned(_)
                | Message::TypedScannedSuggest(_)
                | Message::Scanned { .. }
                | Message::TypedQuick(_)
                | Message::QuickScanned { .. }) => self.fields(field, now),
                // Stepped by `update` itself.
                Message::PayCard
                | Message::ConfirmCard
                | Message::Unseen(_)
                | Message::OpenTill { .. }
                | Message::TypedTill(_)
                | Message::Tilled { .. }
                | Message::Unarrived { .. }
                | Message::Pressed { .. }
                | Message::Doubled { .. }
                | Message::Armed(_)
                | Message::Restored
                | Message::Chained(_)
                | Message::Wired(_)
                | Message::Other { .. }
                | Message::Quiet { .. }
                | Message::Chose { .. }
                | Message::Early { .. }
                | Message::Busy
                | Message::BusySoon => Vec::new(),
            }
        }
    }

    impl Pressed for Presses {
        type Place = Place;

        // As a counter takes a figure: Enter ends an entry, and alone takes nothing.
        fn ahead(&self, place: &Place, typed: usize) -> Option<Message> {
            (*place == Place::TillFigure && typed > 0).then_some(Message::Tilled { by: "ahead" })
        }

        // An affirmation she cannot have seen is taken nothing of; the press that only opens it is.
        fn unseen(&self, press: Message) -> Option<Message> {
            match press {
                Message::ConfirmCard => Some(Message::Unseen("confirm")),
                Message::PayCard => Some(Message::PayCard),
                other => Some(Message::Unseen(match other {
                    Message::Tilled { .. } => "till",
                    _ => "another press",
                })),
            }
        }

        fn lost(&self, place: &Place, lost: Lost) -> Option<Message> {
            (*place == Place::TillFigure).then_some(Message::Unarrived {
                keys: lost.keys,
                taking: lost.taking,
            })
        }

        fn answered(&self) -> bool {
            self.sending.is_none()
        }

        fn again(&self, press: Message) -> Option<Message> {
            match (press, self.sending) {
                (Message::Send { number, .. }, Some(on_way)) if number != on_way => {
                    Some(Message::NotSent { number, on_way })
                }
                // Its step takes the scanned entry out of the state, so one made again with
                // nothing entered since finds nothing to take, and one made after the next scan is
                // that scan's press.
                (press @ Message::Scanned { .. }, _) => Some(press),
                _ => None,
            }
        }

        fn early(&self, press: Message) -> Option<Message> {
            let (on, drawing) = match press {
                Message::Pressed { drawing } => (On::Press, drawing),
                Message::Other { drawing } => (On::Another, drawing),
                Message::Quiet { drawing } => (On::Quiet, drawing),
                Message::Chose { item, drawing } => (On::Item(item), drawing),
                Message::Send { number, drawing } => (On::Send(number), drawing),
                Message::Begin { drawing } => (On::Begin, drawing),
                Message::Act { drawing, .. } => (On::Act, drawing),
                Message::Entered { text, drawing, .. } => (On::Entry(text), drawing),
                Message::InTheRow { drawing } => (On::InTheRow, drawing),
                Message::Moved { drawing } => (On::Moved, drawing),
                _ => return None,
            };
            Some(Message::Early { on, drawing })
        }
    }

    /// Work that puts itself on the window's dispatcher queue again at normal priority each time
    /// it runs, until `until`, so that the queue never empties at that priority meanwhile.
    fn busy(until: Instant, runs: u64) {
        let handler = DispatcherQueueHandler::new(move || {
            if Instant::now() < until {
                busy(until, runs + 1);
            } else {
                write(&format!("busy: ends after {runs} runs"));
            }
            Ok(())
        });
        match DispatcherQueue::GetForCurrentThread().and_then(|queue| {
            queue.TryEnqueueWithPriority(DispatcherQueuePriority::Normal, &handler)
        }) {
            Ok(true) => {}
            Ok(false) => write("busy: refused, the queue is shutting down"),
            Err(error) => write(&format!("busy: not put: {error}")),
        }
    }

    struct Hand;

    impl Performer<Presses> for Hand {
        fn moment(&mut self) {}

        fn perform(&mut self, effect: Effect, messages: &Sender<Message>) {
            match effect {
                Effect::Freeze => {
                    write("freeze: begins");
                    thread::sleep(FREEZE);
                    write("freeze: ends");
                }
                Effect::Busy => {
                    write("busy: begins");
                    busy(Instant::now() + FREEZE, 1);
                }
                // A step the loop takes from its mailbox is news, so the pause runs on a thread of
                // its own and the busy work is put on the window's queue.
                Effect::BusySoon => match DispatcherQueue::GetForCurrentThread() {
                    Ok(queue) => {
                        thread::spawn(move || {
                            thread::sleep(SOON);
                            let handler = DispatcherQueueHandler::new(|| {
                                write("busy: begins");
                                busy(Instant::now() + FREEZE, 1);
                                Ok(())
                            });
                            // Refused only while the queue shuts down with the window, when there
                            // is nothing left to keep busy.
                            let _ = queue
                                .TryEnqueueWithPriority(DispatcherQueuePriority::Normal, &handler);
                        });
                    }
                    Err(error) => write(&format!("busy: not put: {error}")),
                },
                Effect::Send { number, after } => messages.spawn(move || {
                    thread::sleep(after);
                    Message::Sent(number)
                }),
                Effect::Work { after } => messages.spawn(move || {
                    thread::sleep(after);
                    Message::Done
                }),
                Effect::Focus(place) => pamba_windows::focus(place),
                Effect::Chain(step) => {
                    write(&format!("chain {step}: step ended"));
                    AWAITED.with_borrow_mut(|awaited| *awaited = Some((step, messages.clone())));
                    let asked = PANEL.with(|panel| {
                        panel.request_surface_frame(move |done| {
                            write(&format!("chain {step}: ask done {done:?}"));
                        })
                    });
                    if !asked {
                        write(&format!("chain {step}: ask refused"));
                    }
                }
            }
        }

        fn subscribe(&mut self, subscription: &Never, _messages: Sender<Message>) -> Running {
            match *subscription {}
        }
    }

    /// The first frame XAML renders after a step of the chain: written, and the next step asked.
    fn rendered(event: SwapChainPanelEvent) {
        if event != SwapChainPanelEvent::Rendering {
            return;
        }
        let Some((step, messages)) = AWAITED.with_borrow_mut(Option::take) else {
            return;
        };
        write(&format!("chain {step}: frame rendered"));
        if step < CHAIN {
            let _ = messages.send(Message::Chained(step + 1));
        }
    }

    /// What item 13's expected files press beside the press: how the press is wired, a second
    /// control, a press whose step draws nothing, and the reactor's own menu.
    fn taken(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> Vec<View> {
        let rewire = match presses.wiring {
            Wiring::Press => ("Wire with message", Wiring::Message),
            Wiring::Message => ("Wire with press", Wiring::Press),
        };
        let visit = Menu::new(
            keyed([
                MenuItem::item("move", "Move"),
                MenuItem::item("cancel", "Cancel"),
            ]),
            messages.callback_press(move |item: Key| {
                write(&format!("menu click: {item:?}, drawing {drawing}"));
                let item = match item.as_str() {
                    Some("move") => Chosen::Move,
                    _ => Chosen::Cancel,
                };
                Message::Chose { item, drawing }
            }),
        );
        vec![
            TextBlock::new()
                .text(format!("Step {}", presses.steps))
                .into(),
            Button::new()
                .automation_name(rewire.0)
                .on_click(messages.message(Message::Wired(rewire.1)))
                .content(rewire.0)
                .into(),
            Button::new()
                .automation_name("Another")
                .on_click(messages.press(Message::Other { drawing }))
                .content("Another")
                .into(),
            Button::new()
                .automation_name("Quiet")
                .on_click(messages.press(Message::Quiet { drawing }))
                .content("Quiet")
                .into(),
            Button::new()
                .automation_name("Visit")
                .content("Visit")
                .menu(visit),
        ]
    }

    /// What item 18's expected files press: a press whose outcome comes later, what it carries,
    /// how long its outcome takes, and a way to stop the window's thread across that outcome.
    fn sending(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> View {
        let button = |name: &'static str, message: Message| {
            Button::new()
                .automation_name(name)
                .on_click(messages.message(message))
                .content(name)
                .into()
        };
        let send: View = Button::new()
            .automation_name("Send")
            .on_click(messages.press(Message::Send {
                number: presses.number,
                drawing,
            }))
            .content("Send")
            .into();
        let row = |children: Vec<View>| -> View {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(12.0)
                .children(children)
                .into()
        };
        StackPanel::new()
            .spacing(12.0)
            .children([
                row(vec![
                    TextBlock::new()
                        .text(format!("Number {}", presses.number))
                        .into(),
                    send,
                    button("Change the number", Message::Changed),
                    button("Hold the window", Message::Held),
                ]),
                row(vec![
                    button(
                        "Answer after one second",
                        Message::AnswerAfter(Duration::from_secs(1)),
                    ),
                    button(
                        "Answer after three seconds",
                        Message::AnswerAfter(Duration::from_secs(3)),
                    ),
                ]),
            ])
            .into()
    }

    /// Work whose outcome comes as news, and what the person enters: "Begin" and "Act", the field
    /// with its two presses, and the row that moves "Moved" down.
    fn later(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> View {
        let act = if presses.work == Work::Done {
            Act::PrintTheReceipt
        } else {
            Act::CancelTheWork
        };
        let wired = |name: &'static str, message: Message| -> View {
            Button::new()
                .automation_name(name)
                .on_click(messages.press(message))
                .content(name)
                .into()
        };
        let entry = presses.entry.clone();
        let entered = presses.entry.clone();
        let field = Border::new()
            .on_preview_key_down(messages.routed_press(move |key: KeyEventInfo| {
                (key.key == VirtualKey::ENTER).then(|| {
                    write(&format!(
                        "enter click: carries {entry:?}, drawing {drawing}"
                    ));
                    Message::Entered {
                        text: entry.clone(),
                        by: "Enter",
                        drawing,
                    }
                })
            }))
            .content(
                TextBox::new()
                    .width(240.0)
                    .automation_name("Entry")
                    .on_text_changed(
                        messages.callback(|text: Rc<str>| Message::Typed(text.to_string())),
                    ),
            );
        let take = Button::new()
            .automation_name("Take the entry")
            .on_click(messages.callback_press(move |()| {
                write(&format!(
                    "take click: carries {entered:?}, drawing {drawing}"
                ));
                Message::Entered {
                    text: entered.clone(),
                    by: "pointer",
                    drawing,
                }
            }))
            .content("Take the entry");
        let mut moved: Vec<View> = vec![
            Button::new()
                .automation_name("Show the row")
                .on_click(messages.message(Message::Row))
                .content("Show the row")
                .into(),
        ];
        if presses.row {
            moved.push(
                Button::new()
                    .automation_name("In the row")
                    .on_click(messages.callback_press(move |()| {
                        write(&format!("row click: In the row, drawing {drawing}"));
                        Message::InTheRow { drawing }
                    }))
                    .content("In the row")
                    .into(),
            );
        }
        moved.push(
            Button::new()
                .automation_name("Moved")
                .on_click(messages.callback_press(move |()| {
                    write(&format!("row click: Moved, drawing {drawing}"));
                    Message::Moved { drawing }
                }))
                .content("Moved")
                .into(),
        );
        StackPanel::new()
            .spacing(12.0)
            .width(360.0)
            .children([
                wired("Begin", Message::Begin { drawing }),
                TextBlock::new()
                    .text(format!("Work {:?}", presses.work))
                    .into(),
                Button::new()
                    .automation_name("Act")
                    .on_click(messages.callback_press(move |()| {
                        write(&format!("act click: {act:?}, drawing {drawing}"));
                        Message::Act { act, drawing }
                    }))
                    .content(format!("Act: {act:?}"))
                    .into(),
                field.into(),
                take.into(),
                StackPanel::new().spacing(12.0).children(moved).into(),
            ])
            .into()
    }

    /// The press, and the border around it that hears what rises to it from the press.
    fn heard(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> Border {
        let clicked = move |()| {
            write(&format!(
                "click: drawing {drawing}, double-click time {}",
                double_click_time()
            ));
            Message::Pressed { drawing }
        };
        let press = Button::new()
            .width(200.0)
            .automation_name("Press")
            .is_enabled(presses.shown == Shown::Enabled)
            .on_click(match presses.wiring {
                Wiring::Press => messages.callback_press(clicked),
                Wiring::Message => messages.callback(clicked),
            })
            .content("Press");
        // The reactor gives a button no handler for a pointer going down, a key or a double tap,
        // so the border around the press hears what rises to it from the press, and a key going
        // down before the press does.
        Border::new()
            .on_double_tapped(messages.callback(move |()| {
                write(&format!("double tap: drawing {drawing}"));
                Message::Doubled { drawing }
            }))
            .on_pointer_pressed(messages.routed(move |pointer: PointerEventInfo| {
                write(&format!(
                    "pointer down: drawing {drawing}, pointer {}, left {}",
                    pointer.pointer_id, pointer.is_left_button_pressed
                ));
                None
            }))
            .on_preview_key_down(messages.routed(move |key: KeyEventInfo| {
                write(&format!(
                    "key down: drawing {drawing}, {:?}, {:?}",
                    key.key, key.status
                ));
                None
            }))
            .on_key_up(messages.routed(move |key: KeyEventInfo| {
                write(&format!(
                    "key up: drawing {drawing}, {:?}, {:?}",
                    key.key, key.status
                ));
                None
            }))
            .content(press)
    }

    /// "Quick scan", whose Enter empties it and keeps nothing busy.
    fn quick(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> View {
        Border::new()
            .on_preview_key_down(messages.routed_press(move |key: KeyEventInfo| {
                (key.key == VirtualKey::ENTER).then(|| {
                    write(&format!("enter in quick scan, drawing {drawing}"));
                    Message::QuickScanned { drawing }
                })
            }))
            .content(
                TextBox::new()
                    .width(240.0)
                    .automation_name("Quick scan")
                    .text(&presses.quick)
                    .on_text_changed(
                        messages.callback(|text: Rc<str>| Message::TypedQuick(text.to_string())),
                    ),
            )
            .into()
    }

    /// The scanned fields, whose Enter empties both and keeps the thread busy.
    fn scanned(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> View {
        Border::new()
            .on_preview_key_down(messages.routed_press(move |key: KeyEventInfo| {
                (key.key == VirtualKey::ENTER).then(|| {
                    write(&format!("enter in a scanned field, drawing {drawing}"));
                    Message::Scanned { drawing }
                })
            }))
            .content(
                StackPanel::new().spacing(12.0).children([
                    TextBox::new()
                        .width(240.0)
                        .automation_name("Scanned entry")
                        .text(&presses.scanned)
                        .on_text_changed(
                            messages
                                .callback(|text: Rc<str>| Message::TypedScanned(text.to_string())),
                        )
                        .into(),
                    AutoSuggestBox::new()
                        .width(240.0)
                        .automation_name("Scanned suggest")
                        .text(&presses.scanned_suggest)
                        .on_text_changed(messages.callback(|text: Rc<str>| {
                            Message::TypedScannedSuggest(text.to_string())
                        }))
                        .into(),
                ]),
            )
            .into()
    }

    /// A field of each kind beside the entry, and the presses that take them.
    fn fields(presses: &Presses, messages: &Messages<Message>, drawing: u64) -> View {
        let mut fields: Vec<View> = Vec::new();
        if presses.second_shown {
            fields.push(
                TextBox::new()
                    .width(240.0)
                    .automation_name("Second entry")
                    .on_text_changed(
                        messages.callback(|text: Rc<str>| Message::TypedSecond(text.to_string())),
                    )
                    .into(),
            );
        }
        fields.extend([
            PasswordBox::new()
                .width(240.0)
                .automation_name("Secret")
                .on_password_changed(
                    messages.callback(|text: Rc<str>| Message::TypedSecret(text.to_string())),
                )
                .into(),
            AutoSuggestBox::new()
                .width(240.0)
                .automation_name("Suggest")
                .on_text_changed(
                    messages.callback(|text: Rc<str>| Message::TypedSuggest(text.to_string())),
                )
                .into(),
            ComboBox::new()
                .width(240.0)
                .automation_name("Choice")
                .is_editable(true)
                .items_source(["Apple", "Banana"])
                .on_selection_changed(messages.callback(Message::Chosen))
                .into(),
            TextBox::new()
                .width(240.0)
                .automation_name("Set by the program")
                .text(&presses.set)
                .on_text_changed(
                    messages.callback(|text: Rc<str>| Message::TypedSet(text.to_string())),
                )
                .into(),
        ]);
        StackPanel::new()
            .spacing(12.0)
            .width(280.0)
            .children([
                Border::new()
                    .on_preview_key_down(messages.routed_press(move |key: KeyEventInfo| {
                        (key.key == VirtualKey::ENTER).then(|| {
                            write(&format!("enter in the fields, drawing {drawing}"));
                            Message::EnteredIn {
                                by: "Enter",
                                drawing,
                            }
                        })
                    }))
                    .content(StackPanel::new().spacing(12.0).children(fields))
                    .into(),
                Button::new()
                    .automation_name("Take the fields")
                    .on_click(messages.callback_press(move |()| {
                        write(&format!("fields click, drawing {drawing}"));
                        Message::EnteredIn {
                            by: "pointer",
                            drawing,
                        }
                    }))
                    .content("Take the fields")
                    .into(),
                Button::new()
                    .automation_name("Set the text")
                    .on_click(messages.message(Message::SetText))
                    .content("Set the text")
                    .into(),
                Button::new()
                    .automation_name("Remove the second entry")
                    .on_click(messages.message(Message::RemoveSecond))
                    .content("Remove the second entry")
                    .into(),
                scanned(presses, messages, drawing),
                quick(presses, messages, drawing),
            ])
            .into()
    }

    /// The till form's opening presses, and the form while it is open.
    fn till(presses: &Presses, messages: &Messages<Message>) -> View {
        let open = |name: &'static str, busy: bool| -> View {
            Button::new()
                .automation_name(name)
                .on_click(messages.press(Message::OpenTill { busy }))
                .content(name)
                .into()
        };
        let card = if presses.confirming {
            ("Confirm the card", Message::ConfirmCard)
        } else {
            ("Pay the card", Message::PayCard)
        };
        let mut children = vec![
            open("Open the till form", false),
            open("Open the till form, busy", true),
            Button::new()
                .width(200.0)
                .height(40.0)
                .automation_name(card.0)
                .on_click(messages.press(card.1))
                .content(card.0)
                .into(),
        ];
        if let Some(figure) = &presses.till {
            children.push(
                Border::new()
                    .on_preview_key_down(messages.routed_press(|key: KeyEventInfo| {
                        (key.key == VirtualKey::ENTER).then_some(Message::Tilled { by: "enter" })
                    }))
                    .content(
                        TextBox::new()
                            .width(200.0)
                            .automation_name("Till figure")
                            .text(figure)
                            .element_ref(&pamba_windows::named(Place::TillFigure))
                            .on_text_changed(
                                messages
                                    .callback(|text: Rc<str>| Message::TypedTill(text.to_string())),
                            ),
                    )
                    .into(),
            );
        }
        StackPanel::new().spacing(12.0).children(children).into()
    }

    fn view(presses: &Presses, messages: &Messages<Message>) -> Window {
        let drawing = DRAWING.get() + 1;
        DRAWING.set(drawing);
        RENDERING.with_borrow_mut(|rendering| {
            if rendering.is_none() {
                *rendering = Some(PANEL.with(|panel| panel.observe_surface(rendered)));
            }
        });
        let press = heard(presses, messages, drawing);
        let arm = |name: &'static str, arm: Arm| {
            Button::new()
                .automation_name(name)
                .on_click(messages.message(Message::Armed(arm)))
                .content(name)
        };
        let mut children = taken(presses, messages, drawing);
        children.push(sending(presses, messages, drawing));
        children.extend::<[View; 8]>([
            arm("Arm a freeze", Arm::Freeze).into(),
            arm("Arm a removal", Arm::Remove).into(),
            arm("Arm a disabling", Arm::Disable).into(),
            Button::new()
                .automation_name("Bring the press back")
                .on_click(messages.message(Message::Restored))
                .content("Bring the press back")
                .into(),
            Button::new()
                .automation_name("Twenty drawings")
                .on_click(messages.message(Message::Chained(1)))
                .content("Twenty drawings")
                .into(),
            Button::new()
                .automation_name("Keep busy")
                .on_click(messages.message(Message::Busy))
                .content("Keep busy")
                .into(),
            Button::new()
                .automation_name("Busy soon")
                .on_click(messages.message(Message::BusySoon))
                .content("Busy soon")
                .into(),
            SwapChainPanel::new()
                .width(8.0)
                .height(8.0)
                .element_ref(&PANEL.with(Clone::clone))
                .into(),
        ]);
        // The press stands last, so that removing it moves nothing else: a press waiting in the
        // queue then lands where the press stood, not on a control that moved into its place.
        if presses.shown != Shown::Removed {
            children.push(press.into());
        }
        let content = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(24.0)
            .margin(Thickness::uniform(16.0))
            .children([
                StackPanel::new()
                    .spacing(12.0)
                    .width(660.0)
                    .children(children)
                    .into(),
                later(presses, messages, drawing),
                fields(presses, messages, drawing),
                till(presses, messages),
            ]);
        Window::new(content)
            .on_told(Callback::new(|told: Told| write(&format!("told: {told}"))))
            .title("Presses")
            .visuals(WindowVisuals::new().initial_placement(WindowPlacement {
                x: 300,
                y: 120,
                width: 1440,
                height: 820,
                maximized: false,
            }))
    }

    pub(super) fn run() -> Result<(), Fault> {
        let log = std::env::args_os()
            .nth(1)
            .map_or_else(|| PathBuf::from("presses.log"), PathBuf::from);
        LOG.with_borrow_mut(|held| *held = Some(log));
        STARTED.with(|_| ());
        write("started");
        pamba_windows::run(
            Presses {
                armed: Arm::Nothing,
                shown: Shown::Enabled,
                wiring: Wiring::Press,
                steps: 0,
                number: 1,
                sending: None,
                answer: Duration::from_secs(1),
                work: Work::NotBegun,
                entry: String::new(),
                row: false,
                second: String::new(),
                secret: String::new(),
                suggest: String::new(),
                told_set: String::new(),
                chosen: None,
                set: String::new(),
                second_shown: true,
                scanned: String::new(),
                scanned_suggest: String::new(),
                quick: String::new(),
                till: None,
                confirming: false,
            },
            Vec::new(),
            Hand,
            view,
        )
    }
}
