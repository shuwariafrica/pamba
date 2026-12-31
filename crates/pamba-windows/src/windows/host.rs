use std::cell::{Cell, RefCell};
use std::error::Error;
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::num::NonZeroUsize;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::logic::arrived::{Fell, arrived_under};
use crate::logic::{Dispatcher, Loop, Lost, Performer, Program, Slip};
use windows_reactor::{
    App, Border, Callback, Component, ComponentContext, ComponentTimer, CompositionHostEvent,
    ElementObservation, ElementRef, FocusEventInfo, Grid, KeyEventInfo, LocalSender,
    RoutedCallback, View, ViewContext,
};

use crate::windows::ahead::Ended;
use crate::windows::arrive;
use crate::windows::beside::{self, WindowHandle};
use crate::windows::clock;
use crate::windows::copies;
use crate::windows::deck;
use crate::windows::document;
use crate::windows::fill::{self, Checked, LaidOut, Sequence};
use crate::windows::keys;
use crate::windows::named::{self, Came};
use crate::windows::press::{At, By, Code, Key, Paired, Put};
use crate::windows::threads::Threads;
use crate::windows::told::{Told, Unarrived, Unreached, Waiting};
use crate::windows::watch;
use crate::windows::window::Window;
use crate::windows::window_thread;
use crate::windows::xaml::typing::{self, Outcome, Typed};
use crate::windows::xaml::{self, Control};

/// Windows' number of the key that takes.
const ENTER: i32 = 13;

/// How many queued messages one turn takes, and how many pieces of work asked of the window's
/// thread one hand-over runs, before the window is drawn and its own events are seen to: a burst
/// beyond it is taken over several.
const TURN: NonZeroUsize = match NonZeroUsize::new(64) {
    Some(turn) => turn,
    None => unreachable!(),
};

/// The window could not be opened, or WinUI ended it: Windows' own code and words for why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// The `HRESULT` Windows gave.
    pub code: i32,
    /// Windows' words for it, where it has any.
    pub message: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} (0x{:08X})", self.message, self.code)
    }
}

impl Error for Fault {}

/// Turns what a control reports into a message of the program's.
pub struct Messages<M> {
    /// None in a drawing made with no window, whose callbacks send nowhere.
    sender: Option<LocalSender<Event<M>>>,
    /// How many turns had taken news from the loop's mailbox when this drawing was made.
    news: u64,
}

impl<M> Messages<M> {
    /// Messages of a drawing made with no window, whose callbacks send nowhere.
    pub(crate) fn windowless() -> Self {
        Self {
            sender: None,
            news: 0,
        }
    }

    /// The same messages, for a drawing made later from what this one was given.
    pub(crate) fn again(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            news: self.news,
        }
    }
}

impl<M: 'static> Messages<M> {
    /// What takes the message of a control whose every activation counts.
    pub(crate) fn did(&self) -> Rc<dyn Fn(M)> {
        let sender = self.sender.clone();
        Rc::new(move |message| {
            if let Some(sender) = &sender {
                let _ = sender.send(Event::Did(message));
            }
        })
    }

    /// What takes the message of a press: the program has the text she entered before it, and what
    /// she types after it is kept for the place its step asks the keyboard to.
    ///
    /// Where Windows is raising a key of hers, as for Enter in a field or a key the window
    /// answers, the press is stepped, drawn and its ask carried out before this returns. Windows
    /// hands the window her next key only then, so nothing she types after a key's press can come
    /// before it.
    pub(crate) fn pressed(&self) -> Rc<dyn Fn(M)> {
        let sender = self.sender.clone();
        Rc::new(move |message| {
            if let Some(sender) = &sender {
                let paired = xaml::clicked();
                xaml::fields::tell_now();
                pressing(sender, Event::Pressed(message, paired, clock::now()));
                let _ = windows_reactor::take_now();
            }
        })
    }

    /// What takes the message of her Enter in the field `control`, struck before the keyboard
    /// had come there: a key's press on that field, made now.
    pub(crate) fn entered(&self) -> Rc<dyn Fn(M, Option<Control>)> {
        let sender = self.sender.clone();
        Rc::new(move |message, control| {
            if let Some(sender) = &sender {
                let paired = control.map_or(Paired::Invoke, |control| Paired::Key {
                    key: Key {
                        made: clock::now(),
                        control,
                        code: Code(ENTER),
                    },
                    between: false,
                });
                pressing(sender, Event::Pressed(message, paired, clock::now()));
            }
        })
    }

    /// What is told how Windows draws: the theme's colours are resolved for it from then, and
    /// the window is drawn again.
    pub(crate) fn appeared(&self) -> Callback<crate::windows::appearance::Appearance> {
        let sender = self.sender.clone();
        Callback::new(move |appearance| {
            crate::windows::lower::appears(appearance);
            if let Some(sender) = &sender {
                let _ = sender.send(Event::Drawn);
            }
        })
    }

    /// A callback that sends what `event` makes of the value it is called with, or nothing in a
    /// drawing made with no window.
    fn sending<T, F>(&self, event: F) -> Callback<T>
    where
        F: Fn(T) -> Event<M> + 'static,
    {
        // A click of a press she cannot have seen is taken away here as it is from a control that
        // changes itself: only `press` hands such a press on, to `unseen`.
        match &self.sender {
            Some(sender) => {
                let sender = sender.clone();
                Callback::new(move |value| {
                    if !xaml::unseen_click() {
                        let _ = sender.send(event(value));
                    }
                })
            }
            None => Callback::new(|_: T| ()),
        }
    }

    /// A callback that hands the press `event` makes of the value it is called with to
    /// [`pressing`], or nothing in a drawing made with no window.
    fn pressing<T, F>(&self, event: F) -> Callback<T>
    where
        F: Fn(T) -> Event<M> + 'static,
    {
        match &self.sender {
            Some(sender) => {
                let sender = sender.clone();
                Callback::new(move |value| {
                    pressing(&sender, event(value));
                })
            }
            None => Callback::new(|_: T| ()),
        }
    }

    /// A callback that sends what `map` makes of the value a control reports, each time it is
    /// called: a control whose every activation counts is wired with this or
    /// [`message`](Self::message), and a press with [`callback_press`](Self::callback_press). What a
    /// person types before the keyboard comes where this message's step asks it is typed at
    /// nothing; only a press keeps it for that place.
    ///
    /// Give `map` no captures where the value alone says what happened: such a callback is the
    /// same one at every drawing, and its control is left as it is.
    pub fn callback<T, F>(&self, map: F) -> Callback<T>
    where
        F: Fn(T) -> M + 'static,
    {
        self.sending(move |value| Event::Did(map(value)))
    }

    /// A callback Windows asks while it still routes the event, for a key or a pointer the
    /// program may take for itself: where `map` gives a message it is sent and the event goes no
    /// further, and where it gives none the event goes on to whatever else would take it.
    pub fn routed<T, F>(&self, map: F) -> RoutedCallback<T>
    where
        F: Fn(T) -> Option<M> + 'static,
    {
        let sender = self.sender.clone();
        RoutedCallback::new(move |value| {
            map(value).is_some_and(|message| {
                sender
                    .as_ref()
                    .is_some_and(|sender| sender.send(Event::Did(message)))
            })
        })
    }

    /// A callback that sends `message` each time it is called: a control whose every activation
    /// counts, such as one that adds one at each press, is wired with this, and a press with
    /// [`press`](Self::press). What a person types before the keyboard comes where this message's
    /// step asks it is typed at nothing; only a press keeps it for that place.
    pub fn message(&self, message: M) -> Callback<()>
    where
        M: Clone,
    {
        self.sending(move |()| Event::Did(message.clone()))
    }

    /// The callback of a control's press, for its `on_click`: `message` is sent for every press, in
    /// the order she made them. What a press means where another has yet to be answered, or where
    /// a control has just come under her hand, is for the program's state to say.
    ///
    /// What she types from the instant of the press is kept until the keyboard has come where the
    /// press's step asks it, through [`focus`](crate::windows::focus), and given there.
    ///
    /// The message names the act; what the person entered is read from the state in `update`, as
    /// the step that took her entry left it. That rests on the layer: a press comes after every text
    /// she entered in a field before it. Where a field
    /// holds text the program has not yet been told of, as when the window was busy while she
    /// typed, the press waits until the field has told it. A message that carries text taken from
    /// the drawing holds the text of the drawing its callback was made by, which behind a busy
    /// window is older than what she typed.
    ///
    /// The wait covers a `TextBox`, a `PasswordBox` and an `AutoSuggestBox`, each from when it
    /// first takes the keyboard. An `AutoSuggestBox` tells its text from a timer of Windows' own,
    /// about a sixth of a second after her last key, so a press within that time waits for it with
    /// nothing busy, and what she enters in that time is told with it. The wait does not give text
    /// entered after the press behind the same busy window, which reaches the program with the
    /// telling that ends the wait; text typed into an editable `ComboBox`, which reaches no
    /// program; text in a `RichEditBox`; text put into a field that never held the keyboard, as one
    /// dropped onto it or set by an assistive tool; or a key made before any field holds the
    /// keyboard, which reaches no field. No time ends the wait: a press that has waited two seconds
    /// is told once through [`Told::Held`](crate::windows::Told::Held), and waits on.
    ///
    /// A control that changes its own look at each click, as a check box does, is wired with
    /// `message`: XAML changes it before the click is raised, so a click that is not taken would
    /// leave it showing what the program does not hold.
    ///
    /// ```no_run
    /// use pamba_windows::old::Messages;
    /// use pamba_windows::old::ui::{Button, View};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Pay,
    /// }
    ///
    /// fn pay(messages: &Messages<Message>) -> View {
    ///     Button::new()
    ///         .content("Pay")
    ///         .on_click(messages.press(Message::Pay))
    ///         .into()
    /// }
    /// ```
    pub fn press(&self, message: M) -> Callback<()>
    where
        M: Clone,
    {
        // The reactor queues the click when XAML raises it, so this runs before the mark the
        // root's release put after it: the press that raised it is still kept.
        self.pressing(move |()| Event::Pressed(message.clone(), xaml::clicked(), clock::now()))
    }

    /// As [`callback`](Self::callback), for a press that reports a value, such as a menu's chosen
    /// item: what `map` makes of the value is taken once, as [`press`](Self::press) takes a
    /// control's press, and waits as it does for what the person entered before it.
    ///
    /// ```no_run
    /// use pamba_windows::old::Messages;
    /// use pamba_windows::old::ui::{Button, Key, Menu, MenuExt as _, MenuItem, View};
    ///
    /// enum Message {
    ///     Move,
    ///     Cancel,
    /// }
    ///
    /// fn visit(messages: &Messages<Message>) -> View {
    ///     let acts = Menu::new(
    ///         [
    ///             MenuItem::item("move", "Move to another day"),
    ///             MenuItem::item("cancel", "Cancel the visit"),
    ///         ],
    ///         messages.callback_press(|item: Key| match item.as_str() {
    ///             Some("move") => Message::Move,
    ///             _ => Message::Cancel,
    ///         }),
    ///     );
    ///     Button::new().content("Visit").menu(acts)
    /// }
    /// ```
    pub fn callback_press<T, F>(&self, map: F) -> Callback<T>
    where
        F: Fn(T) -> M + 'static,
    {
        self.pressing(move |value| Event::Pressed(map(value), xaml::clicked(), clock::now()))
    }

    /// As [`routed`](Self::routed), for a key the program takes for itself where that key is a
    /// press, taken once as [`press`](Self::press) takes a control's press, and waiting as it does
    /// for what the person entered before it; a drawing wires a control's own press with `press`.
    /// A held key's repeats are taken by this callback and are no press.
    ///
    /// ```no_run
    /// use pamba_windows::old::Messages;
    /// use pamba_windows::old::ui::{Border, KeyEventInfo, View, VirtualKey};
    ///
    /// enum Message {
    ///     Pay,
    /// }
    ///
    /// fn till(messages: &Messages<Message>, basket: View) -> View {
    ///     Border::new()
    ///         .on_preview_key_down(messages.routed_press(|key: KeyEventInfo| {
    ///             (key.key == VirtualKey::ENTER).then_some(Message::Pay)
    ///         }))
    ///         .content(basket)
    ///         .into()
    /// }
    /// ```
    pub fn routed_press<F>(&self, map: F) -> RoutedCallback<KeyEventInfo>
    where
        F: Fn(KeyEventInfo) -> Option<M> + 'static,
    {
        let sender = self.sender.clone();
        RoutedCallback::new(move |key: KeyEventInfo| {
            let repeat = key.status.was_down;
            map(key).is_some_and(|message| {
                repeat
                    || sender.as_ref().is_some_and(|sender| {
                        pressing(
                            sender,
                            Event::Pressed(message, xaml::clicked(), clock::now()),
                        )
                    })
            })
        })
    }
}

/// Sends a press's event now, or holds it until every field that holds text its program has not
/// been told of has told or left the window, and tells the host that a press is held, so that it
/// counts how long. Says whether the press was held or sent.
fn pressing<M: 'static>(sender: &LocalSender<Event<M>>, event: Event<M>) -> bool {
    let sent = Rc::new(Cell::new(false));
    let sending = (sender.clone(), Rc::clone(&sent));
    let held = xaml::fields::pressed(
        Box::new(move || {
            let (sender, sent) = sending;
            sent.set(sender.send(event));
        }),
        on_the_clock(clock::now()),
    );
    if held {
        let _ = sender.send(Event::Holding);
    }
    held || sent.get()
}

/// What tells one kind of message of a program's from another: for an enum, which of its
/// variants it is, whatever the variant holds.
fn kind_of<M>(message: &M) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(message).hash(&mut hasher);
    hasher.finish()
}

/// An instant of the layer's clock as the rule of the hold reads it.
fn on_the_clock(at: At) -> Duration {
    Duration::from_micros(at.0)
}

impl<M> fmt::Debug for Messages<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Messages").finish_non_exhaustive()
    }
}

/// How long a step's ask for the keyboard waits before the window is told it still waits.
const ASK_TOLD_WAITING: Duration = Duration::from_secs(2);

pub(crate) enum Event<M> {
    /// What a person did in the window.
    Did(M),
    /// A press, with the input that raised it, the instant its callback ran, and how many turns had
    /// taken news when the drawing that made its callback was made.
    Pressed(M, Paired<Control>, At),
    /// The loop's mailbox holds messages.
    Woken,
    /// The window stands.
    Opened,
    /// The window's content is to be checked against the window.
    Check,
    /// A step's ask for the keyboard, by its name, came as it says.
    Asked(String, Came),
    /// The step's ask carried out two seconds ago, by its name, still waits.
    StillAsked(String),
    /// A hand-over of work asked of the window's thread has run.
    Ran,
    /// A press is held for what the person entered before it.
    Holding,
    /// A held press may have waited two seconds.
    Long,
    /// What the person typed ahead of the keyboard came to waits to be taken.
    Typed,
    /// Something a drawing reads has changed that is no part of the program: the window is drawn
    /// again.
    Drawn,
}

struct Parts<P: Program, W, V> {
    program: P,
    effects: Vec<P::Effect>,
    performer: W,
    view: V,
}

/// What the window's one component is made from, handed over once: `windows-reactor` asks an
/// input to be cloned and compared, and this one is the same input wherever it is the same cell.
struct Seed<P: Program, W, V>(Rc<RefCell<Option<Parts<P, W, V>>>>);

impl<P: Program, W, V> Clone for Seed<P, W, V> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<P: Program, W, V> PartialEq for Seed<P, W, V> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

struct Host<P: Program, W: Performer<P>, V> {
    running: Loop<P, W>,
    view: V,
    threads: Arc<Threads>,
    /// Told whenever a control of the window takes the keyboard; the same callback at every
    /// drawing.
    took: Callback<FocusEventInfo>,
    /// The pause before the window's content is next checked, while it runs.
    fill: Option<ComponentTimer>,
    /// The two seconds since the step's ask was carried out, while it waits: dropped, they are
    /// cancelled.
    asked: Option<ComponentTimer>,
    /// The pause until the next held press will have waited two seconds, while one is held.
    long: Option<ComponentTimer>,
    /// How many drawings have been made: the fields a drawing took out are read once it stands.
    drawings: Cell<u64>,
    /// How far the checking of the window's content has come since the window first stood.
    checked: Sequence,
    /// The layer's own element around the program's content, whose laid-out size is observed.
    laid: ElementRef<Grid>,
    /// The observation of `laid`, held for the window's life: dropped, it ends.
    _laying: ElementObservation,
    /// The last laid-out size the observation gave; none until the first.
    laid_out: Rc<Cell<Option<LaidOut>>>,
    /// Told what the checking found and what a drawing slipped on, as the latest drawing asks.
    told: RefCell<Option<Callback<Told>>>,
    /// How many drawings have slipped: the slips of the drawing that raised it are told once it
    /// stands.
    slipped: Cell<u64>,
    /// The control of the last press taken, where it is known.
    pressed: Option<Control>,
    /// The last press of her hand that was taken, as the next is judged against it.
    fell: Option<Fell<Control>>,
    /// How many turns have taken news from the loop's mailbox: each turn that stepped anything.
    news: u64,
    /// Whether the message last taken left everything the drawing reads as it was: the window
    /// is then not drawn again.
    stood: bool,
    /// How many asks of names, of arrivals and of documents had been made when the window was
    /// last drawn: an ask made since is carried out by a drawing, so one follows it.
    asks_drawn: Cell<(u64, u64, u64)>,
}

impl<P, W, V> Host<P, W, V>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P, &Messages<P::Message>) -> Window + 'static,
{
    /// Takes a press: its message is stepped, and what her hand types from the instant she made
    /// it is kept until the keyboard has come where the press's step asks it.
    fn press(&mut self, message: P::Message, paired: Paired<Control>, ran: At) {
        // A press that fell on what had just come under her hand is not hers, and is not
        // taken: the second tap of two on a table does not order the dish that came where the
        // table stood. Most such presses never reach here: a control is kept from hearing
        // them. What is judged here is a press on a control that heard it for all that, and a
        // press on what the press before it made of the thing under her hand. The press
        // before stays the one the next is held against, so that a third tap is judged from
        // the first.
        // A pointer's press alone is judged so. A key is never held back: what she types
        // ahead is hers, and a screen reader's or a voice's invoke is no hand's.
        if let Paired::Pointer {
            made, unseen: true, ..
        } = &paired
        {
            let at = xaml::went_down_at(*made).map(|(at, _)| at);
            xaml::seen::not_taken(at, None, 0);
            return;
        }
        // A press belongs to what stood under her finger as it came down: where that keyed
        // thing has left since, or another has come to stand in its place, nothing is
        // pressed.
        if let Paired::Pointer { made, .. } = &paired
            && xaml::things::became_another(*made)
        {
            let at = xaml::went_down_at(*made).map(|(at, _)| at);
            xaml::seen::not_taken(at, None, 0);
            return;
        }
        let fell = match &paired {
            Paired::Pointer {
                made,
                control,
                between,
                ..
            } => xaml::went_down_at(*made).map(|(at, stood)| {
                (
                    Fell {
                        made: made.0,
                        control: *control,
                        kind: kind_of(&message),
                        at,
                        stood,
                    },
                    *between,
                )
            }),
            Paired::Key { .. } | Paired::Invoke => None,
        };
        if let Some((fell, between)) = fell {
            let before = self
                .fell
                .as_ref()
                .filter(|before| arrived_under(before, &fell, between, clock::double_press()));
            if let Some(before) = before {
                let stood = fell.made.saturating_sub(before.made);
                xaml::seen::not_taken(Some(fell.at), None, stood);
                return;
            }
            self.fell = Some(fell);
        }
        let press = paired.press(ran, clock::double_press(), clock::KEY_GRAIN);
        let hand = press.by == By::Hand;
        let asks = named::asks();
        if hand {
            typing::pressed(press.made);
        }
        xaml::seen::making(Put::Step);
        self.running.step(message);
        self.pressed = press.control;
        xaml::taken();
        if hand {
            typing::stepped(if named::asks() == asks {
                None
            } else {
                named::asked()
            });
        }
        xaml::answered();
    }

    /// A press's ask has ended with her Enter to hand on or keys of hers to tell of: the window's
    /// log is told of what did not arrive.
    fn typed(&mut self, outcome: Outcome) {
        let Outcome {
            asked,
            ended,
            control,
        } = outcome;
        let written = || format!("{asked:?}");
        let Ended {
            taking,
            after,
            lost,
        } = ended;
        if let Some(lost) = lost {
            self.tell(Told::Lost(Unarrived {
                place: written(),
                lost,
            }));
        }
        // Her Enter, struck after what she typed and before the keyboard had come: where what
        // she typed now stands in a field that says what Enter means in it, that is done, once
        // the frame that shows the field is drawn. Enter alone, struck before what she opened
        // stood, presses nothing.
        if let Some(taking) = taking {
            let enter = asked
                .name::<crate::view::Id>()
                .filter(|_| taking.typed > 0)
                .and_then(crate::windows::lower::entered_at);
            match enter {
                Some(enter) => {
                    typing::carry(taking.made, after);
                    xaml::after_frame(move || enter(control));
                }
                None => self.tell(Told::Lost(Unarrived {
                    place: written(),
                    lost: Lost {
                        keys: after.len().saturating_add(1),
                        taking: true,
                    },
                })),
            }
        }
    }

    /// Tells the program's window what the layer found, where its latest drawing asks to be told.
    fn tell(&self, told: Told) {
        if let Some(callback) = self.told.borrow().as_ref() {
            callback.call(told);
        }
    }

    /// The pause until the next held press not yet told of will have waited two seconds, where one
    /// is held.
    fn long(context: &ComponentContext<'_, Self>) -> Option<ComponentTimer> {
        let at = xaml::fields::long_at()?;
        let now = on_the_clock(clock::now());
        Some(context.set_timeout(at.saturating_sub(now), Event::Long))
    }

    /// Starts the one task that waits for the loop's next wake.
    fn wait(threads: &Arc<Threads>, context: &ComponentContext<'_, Self>) {
        let threads = Arc::clone(threads);
        let _ = context.spawn_background(move |_| {
            threads.woken();
            Event::Woken
        });
    }

    /// How many asks of names, of arrivals and of documents have been made so far.
    fn asks_so_far() -> (u64, u64, u64) {
        (named::asks(), arrive::made(), document::asks())
    }

    /// Where work is asked of the window's thread and no hand-over waits already, queues one with
    /// the reactor, which runs a turn's worth of that work with the window's handle, in the order
    /// asked.
    fn hand(context: &ComponentContext<'_, Self>) {
        let Some(owed) = window_thread::owed() else {
            return;
        };
        // The reactor drops what it refuses, and what waits when the window goes. Either way the
        // work stays kept: the next wake offers it again, and the window's going drops it unrun.
        let _ = context.run_window(move |window| {
            let handle = WindowHandle::new(window.as_raw());
            owed.hand(TURN, |work| {
                // Work run before this in the hand-over may have closed the window. Work is
                // handed no handle Windows no longer knows as a window's: it is dropped unrun.
                if handle.is_window() {
                    work(handle);
                }
            });
            Event::Ran
        });
    }
}

impl<P, W, V> Component for Host<P, W, V>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P, &Messages<P::Message>) -> Window + 'static,
{
    type Input = Seed<P, W, V>;
    type Message = Event<P::Message>;

    fn create(input: &Self::Input, context: &ComponentContext<'_, Self>) -> Self {
        let Some(parts) = input.0.borrow_mut().take() else {
            unreachable!("a window's root is created once")
        };
        let threads = Arc::new(Threads::default());
        let dispatcher: Arc<dyn crate::logic::Dispatcher> = threads.clone();
        // Before the loop starts: an effect of the program's construction may ask where the
        // keyboard stands at the start, or for a document to be printed.
        let sender = context.sender();
        named::stands(move |asked, came| {
            match came {
                Came::Carried => typing::carried(),
                Came::Arrived => typing::arrived(asked),
                Came::GivenUp | Came::Unreached => typing::given_up(Some(asked)),
            }
            // Refused only once the window has gone, and its names with it.
            let _ = sender.send(Event::Asked(format!("{asked:?}"), came));
        });
        let sender = context.sender();
        typing::stands(move || {
            let _ = sender.send(Event::Typed);
        });
        arrive::stands();
        copies::stands();
        document::stands();
        let running = Loop::start(parts.program, parts.effects, parts.performer, dispatcher);
        Self::wait(&threads, context);
        // What Pamba reaches through Windows beside the reactor is reached for this window.
        let _ = context.run_window(|window| {
            beside::stands(&window);
            Event::Opened
        });
        // After the handle is kept: work asked before the window stood runs after it, in order.
        let waking = Arc::clone(&threads);
        window_thread::stands(move || waking.wake());
        Self::hand(context);
        watch::stands();
        let laid = ElementRef::<Grid>::new();
        let laid_out = Rc::new(Cell::new(None));
        let given = Rc::clone(&laid_out);
        let laying = laid.observe_composition_host(move |event| {
            let (CompositionHostEvent::Ready {
                width,
                height,
                scale,
                ..
            }
            | CompositionHostEvent::Metrics {
                width,
                height,
                scale,
            }) = event;
            given.set(Some(LaidOut {
                width,
                height,
                scale,
            }));
        });
        Self {
            running,
            view: parts.view,
            threads,
            took: Callback::new(|_: FocusEventInfo| named::took()),
            fill: None,
            asked: None,
            long: None,
            drawings: Cell::new(0),
            checked: Sequence::default(),
            laid,
            _laying: laying,
            laid_out,
            told: RefCell::new(None),
            slipped: Cell::new(0),
            pressed: None,
            fell: None,
            news: 0,
            stood: false,
            asks_drawn: Cell::new((0, 0, 0)),
        }
    }

    fn update(&mut self, message: Self::Message, context: &ComponentContext<'_, Self>) {
        // The window is drawn again only after what may have changed what it shows: a step of
        // the program, and Windows drawing otherwise. Everything else this takes is the window's
        // own keeping (work handed over, a wait that ended, a count of time), and until this
        // was said each of those drew the whole program again: every message drew it twice.
        // An ask made since the last drawing (the keyboard sent somewhere, an arrival, a print)
        // is carried out by the drawing that follows it, so one still draws for that.
        self.stood = !matches!(
            message,
            Event::Did(_) | Event::Pressed(..) | Event::Woken | Event::Drawn
        ) && self.asks_drawn.get() == Self::asks_so_far();
        match message {
            Event::Did(message) => {
                xaml::seen::making(Put::Step);
                self.running.step(message);
                xaml::answered();
            }
            Event::Pressed(message, paired, ran) => self.press(message, paired, ran),
            Event::Woken => {
                Self::hand(context);
                xaml::seen::making(Put::News);
                // A wake that brought nothing to step leaves the drawing as it stood.
                self.stood = self.asks_drawn.get() == Self::asks_so_far();
                if self.running.turn(TURN).stepped > 0 {
                    self.stood = false;
                    self.news = self.news.saturating_add(1);
                    xaml::news();
                    if self.threads.drawn() {
                        let (paints, rests) =
                            (Arc::clone(&self.threads), Arc::clone(&self.threads));
                        // Behind all the frame leaves to do, so that the window has rested too:
                        // what a drawing took out is let go only then.
                        xaml::after_frame(move || {
                            let painted = Arc::clone(&paints);
                            xaml::put_last(move || painted.painted());
                        });
                        xaml::put_last(move || rests.rests());
                    }
                }
                xaml::answered();
                Self::wait(&self.threads, context);
            }
            Event::Opened => {
                self.fill = Some(context.set_timeout(fill::FIRST, Event::Check));
            }
            Event::Check => {
                self.fill = match fill::check(&mut self.checked, self.laid_out.get()) {
                    Checked::Again => Some(context.set_timeout(fill::BETWEEN, Event::Check)),
                    Checked::Ended(told) => {
                        if let (Some(unfilled), Some(told)) = (told, self.told.borrow().as_ref()) {
                            told.call(Told::Unfilled(unfilled));
                        }
                        None
                    }
                };
            }
            // More may wait: a burst beyond one hand-over, or work asked from inside work.
            Event::Ran => Self::hand(context),
            Event::Asked(asked, came) => {
                self.asked = match came {
                    Came::Carried => {
                        Some(context.set_timeout(ASK_TOLD_WAITING, Event::StillAsked(asked)))
                    }
                    Came::Unreached => {
                        self.tell(Told::Unreached(Unreached { asked }));
                        None
                    }
                    Came::Arrived | Came::GivenUp => None,
                };
            }
            Event::StillAsked(asked) => {
                self.asked = None;
                self.tell(Told::Waiting(Waiting { asked }));
            }
            // Counted by a timer on the window's queue from when the press was first held, so
            // that a stall before the layer took the press does not count toward it.
            Event::Holding => {
                if self.long.is_none() {
                    self.long = Self::long(context);
                }
            }
            Event::Typed => {
                for typed in typing::take() {
                    match typed {
                        Typed::Ended(outcome) => self.typed(outcome),
                        Typed::Untaken(keys) => self.tell(Told::Lost(Unarrived {
                            place: "a field".to_owned(),
                            lost: Lost {
                                keys,
                                taking: false,
                            },
                        })),
                    }
                }
            }
            Event::Drawn => {}
            Event::Long => {
                for held in xaml::fields::waited(on_the_clock(clock::now())) {
                    if let Some(told) = self.told.borrow().as_ref() {
                        told.call(Told::Held(held));
                    }
                }
                self.long = Self::long(context);
            }
        }
    }

    fn stands(&self) -> bool {
        self.stood
    }

    fn view(&self, _input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        // The reactor applies the drawing after this returns, and the effect below runs once it
        // stands: in between, XAML moves the keyboard on from what the drawing disabled or
        // collapsed.
        // The program's own colours stand in the application's resources before anything is
        // drawn by them.
        crate::windows::own::take_in();
        xaml::seen::drawing();
        xaml::drawing_begins();
        let messages = Messages {
            sender: Some(context.sender()),
            news: self.news,
        };
        let Drawn {
            made: window,
            asks,
            arrivals,
            prints,
            slips,
        } = drawn(|| (self.view)(self.running.program(), &messages));
        self.drawings.set(self.drawings.get().wrapping_add(1));
        self.asks_drawn.set(Self::asks_so_far());
        // A field the drawing took out leaves once the drawing stands, which ends the wait of a
        // press held for it, and the keyboard lands off what the drawing took out.
        context.use_effect(
            "pamba-windows: the fields a drawing took out",
            self.drawings.get(),
            || {
                xaml::fields::drawn();
                xaml::seen::drawn();
                xaml::letters::drawn();
                xaml::drawing_stood();
                crate::windows::told::clock();
                None
            },
        );
        // The reactor runs this once this drawing stands, with every control, place and document
        // it names in place, and only where an ask of any of them was made since the drawing
        // before.
        context.use_effect(
            "pamba-windows: what was asked of a named control",
            (asks, arrivals, prints),
            || {
                arrive::carry_out();
                document::carry_out();
                None
            },
        );
        if let Some(title) = window.title {
            context.window_title(title);
        }
        crate::windows::taskbar::declare(window.needs);
        if let Some(visuals) = window.visuals {
            context.window_visuals(visuals);
        }
        if let Some(sized) = window.sized {
            context.on_window_size(sized);
        }
        // The reactor reports the colour mode alone, so the mode goes to the watch, which reads
        // what else decides how Windows draws and tells the program of the two as one fact.
        copies::told_by(window.copied);
        self.told.replace(window.told);
        crate::windows::told::hold(self.told.borrow().clone());
        crate::windows::xaml::begins_at(window.begin);
        // A program's callback sends a message, and the reactor is inside this drawing's call
        // while the view runs: a slip is told once the drawing stands.
        if !slips.is_empty() {
            self.slipped.set(self.slipped.get().wrapping_add(1));
        }
        let told = self.told.borrow().clone();
        context.use_effect(
            "pamba-windows: what the drawing slipped on",
            self.slipped.get(),
            move || {
                if let Some(told) = told {
                    for slip in slips {
                        told.call(Told::Slip(slip));
                    }
                }
                None
            },
        );
        let asks = window.appeared.is_some();
        watch::asks(window.appeared);
        if asks {
            context.on_color_scheme(Callback::new(watch::mode));
        }
        let started = (window.active.is_some(), beside::window().is_some());
        crate::windows::front::asks(window.active);
        // Its message is heard from the first drawing on a standing window, so how the window
        // stands then is read here.
        context.use_effect(
            "pamba-windows: whether she works in the window, at the start",
            started,
            || {
                if beside::window().is_some() {
                    crate::windows::front::tell(beside::active());
                }
                None
            },
        );
        if let Some(placed) = window.placed {
            context.on_window_placement(placed);
        }
        // The reactor tells of the keyboard's coming through a `Border` alone, and a control's
        // taking it is told to every element it stands in. So the content stands in one that
        // draws nothing, and the first control to take the keyboard is how the window's content
        // is known to be on the screen: an ask made before then is carried out at that.
        Border::new()
            .on_got_focus(self.took.clone())
            .content(
                Grid::new()
                    .element_ref(&self.laid)
                    .children([window.content]),
            )
            .into()
    }
}

impl<P: Program, W: Performer<P>, V> Drop for Host<P, W, V> {
    fn drop(&mut self) {
        beside::gone();
        watch::gone();
        named::gone();
        arrive::gone();
        copies::gone();
        crate::windows::clipboard::gone();
        crate::windows::taskbar::gone();
        crate::windows::around::gone();
        crate::windows::front::gone();
        keys::gone();
        window_thread::gone();
        document::gone();
        deck::gone();
        crate::windows::told::hold(None);
        self.threads.end();
    }
}

/// Opens `program`'s window and runs it until the window is closed.
///
/// `effects` are the ones the program's construction asked for. `view` is called after every
/// step, and what it returns is brought onto the screen by changing only what differs. What
/// in a drawing ends the program is in [`ui`](crate::windows::ui)'s own documentation.
///
/// Where this process is a confined child the program started to decode a picture, `run` answers
/// it and ends the process before any window. The child runs `main` up to `run` first, confined,
/// so what `main` does before it is done there too: a program that serves tasks of its own, or
/// does more than read its settings before `run`, calls
/// [`end_if_served`](pamba_host::processes::end_if_served) with [`crate::logic::TASKS`] and its own
/// tasks first.
///
/// A panic while it runs leaves its place and its first words in the report Windows keeps of the
/// process's end (the keys `Panic1At` and `Panic1Said`, then `Panic2...` for the next), and the
/// whole line with a backtrace in the debugger's output, before the panic hook that stood when
/// `run` was called, which may be the program's own, is called. A panic in a callback cannot
/// unwind through Windows, so the process then ends at that boundary, which panics a second time.
/// `run` puts the earlier hook back as it returns.
///
/// # Errors
///
/// [`Fault`] where WinUI could not start - the Windows App Runtime is neither beside the
/// executable nor installed - or ended the window itself.
pub fn run<P, W, V>(program: P, effects: Vec<P::Effect>, performer: W, view: V) -> Result<(), Fault>
where
    P: Program + 'static,
    P::Message: Send + 'static,
    W: Performer<P> + 'static,
    V: Fn(&P, &Messages<P::Message>) -> Window + 'static,
{
    pamba_host::processes::end_if_served(crate::logic::TASKS);
    let _kept = crate::windows::ended::keep();
    windows_reactor::on_refused(crate::windows::refusal::heard);
    windows_reactor::compose_flow_with(crate::windows::xaml::flow::composed);
    windows_reactor::compose_lists_with(crate::windows::xaml::table::composed_list);
    windows_reactor::compose_landmark_with(crate::windows::xaml::table::composed_landmark);
    let seed = Seed(Rc::new(RefCell::new(Some(Parts {
        program,
        effects,
        performer,
        view,
    }))));
    App::run_component::<Host<P, W, V>>(seed).map_err(|error| {
        // Where WinUI could not start, no window stood to end what was asked of it.
        window_thread::gone();
        Fault {
            code: error.code().0,
            message: error.message(),
        }
    })
}

/// The slips of one drawing of `view` over `program`, made on the calling thread with no window
/// and no WinUI: what a case calls over every state a program can be in, to show that none draws
/// so. Among them is each value the drawing declares outside the range its property takes, as a
/// [`Slip::Refused`](crate::logic::Slip::Refused) that says where it stands; a value WinUI refuses
/// inside such a range is told only by the window that writes it. Among them too is each control
/// in sight that a person reaches with no name a screen reader can say, as a
/// [`Slip::Nameless`](crate::logic::Slip::Nameless): read here alone, since the read walks the whole
/// drawing, and never by a window. Where a window of the program stands on the thread, its names, its asks and the keys its
/// drawings gave twice are left as they were. The drawing's callbacks send nowhere, and the
/// callback its window gives
/// [`on_told`](Window::on_told) is not called.
///
/// ```
/// use pamba_windows::old::ui::{Button, StackPanel};
/// use pamba_windows::old::{Messages, Nameable as _, Window, slips};
///
/// #[derive(Clone, Copy)]
/// enum Basket {
///     Empty,
///     Full,
/// }
///
/// fn view(basket: &Basket, _: &Messages<()>) -> Window {
///     let pay = Button::new().content("Pay").named("pay");
///     match basket {
///         Basket::Empty => Window::new(pay),
///         Basket::Full => {
///             let clear = Button::new().content("Clear").named("clear");
///             Window::new(StackPanel::new().children([pay, clear]))
///         }
///     }
/// }
///
/// for basket in [Basket::Empty, Basket::Full] {
///     assert_eq!(slips(&basket, view), []);
/// }
/// ```
pub fn slips<P, M: 'static>(
    program: &P,
    view: impl FnOnce(&P, &Messages<M>) -> Window,
) -> Vec<Slip> {
    drawn_slips(program, view, || ())
}

/// The slips of the drawing of `view` over `program` that follows a step's ask for the keyboard
/// at the place called `asked`, made as [`slips`] makes them: among them, where the drawing gives
/// that name to no control and no place, an [`AskedNotDrawn`](crate::logic::AskedNotDrawn) that says
/// where the case asked. What a case calls for each step a program's walk takes that asks for the
/// keyboard, with the drawing that step leads to.
///
/// ```
/// use pamba_windows::logic::Slip;
/// use pamba_windows::old::ui::{Button, StackPanel};
/// use pamba_windows::old::{Messages, Nameable as _, Window, place, slips_asking};
///
/// fn view(_: &(), _: &Messages<()>) -> Window {
///     let pay = Button::new().content("Pay").named("pay");
///     let till = place("till", Button::new().content("Till 2"));
///     Window::new(StackPanel::new().children([pay, till.into()]))
/// }
///
/// // A control and a place each hold an ask.
/// assert_eq!(slips_asking(&(), "pay", view), []);
/// assert_eq!(slips_asking(&(), "till", view), []);
/// let told = slips_asking(&(), "receipt", view);
/// let [Slip::AskedNotDrawn(missed)] = told.as_slice() else {
///     unreachable!("the drawing gives \"receipt\" to nothing");
/// };
/// assert_eq!(missed.name, "\"receipt\"");
/// ```
#[track_caller]
pub fn slips_asking<P, M: 'static, K: Hash + Eq + Debug + 'static>(
    program: &P,
    asked: K,
    view: impl FnOnce(&P, &Messages<M>) -> Window,
) -> Vec<Slip> {
    let at = Location::caller();
    drawn_slips(program, view, move || named::ask_at(asked, at))
}

/// One drawing's slips, made apart from any window on the thread, after `ask` has made whatever
/// ask the drawing follows.
fn drawn_slips<P, M: 'static>(
    program: &P,
    view: impl FnOnce(&P, &Messages<M>) -> Window,
    ask: impl FnOnce(),
) -> Vec<Slip> {
    let messages = Messages::windowless();
    apart(|| {
        ask();
        crate::windows::refusal::read(|| {
            let drawn = drawn(|| view(program, &messages));
            (drawn.made, drawn.slips)
        })
    })
}

/// What one drawing drew, the asks, arrivals and prints made up to it, and its slips, in the order
/// they are told.
pub(crate) struct Drawn<T> {
    pub(crate) made: T,
    pub(crate) asks: u64,
    pub(crate) arrivals: u64,
    pub(crate) prints: u64,
    pub(crate) slips: Vec<Slip>,
}

/// What a drawing makes, read for the controls its asks name.
pub(crate) trait Made {
    /// What it declares, where it declares the window's content.
    fn declared(&self) -> Option<&View>;
}

impl Made for Window {
    fn declared(&self) -> Option<&View> {
        Some(&self.content)
    }
}

impl Made for View {
    fn declared(&self) -> Option<&View> {
        Some(self)
    }
}

impl Made for deck::Deck {
    fn declared(&self) -> Option<&View> {
        None
    }
}

/// Makes one drawing with `draw`, which gives the window's names, places, keys, copies, documents
/// and decks.
pub(crate) fn drawn<T: Made>(draw: impl FnOnce() -> T) -> Drawn<T> {
    let (((((drawn, asks, mut slips), arrivals), keyed), (prints, documented)), fronts) =
        deck::drawing(|| {
            document::drawing(|| keys::drawing(|| arrive::drawing(|| named::drawing(draw))))
        });
    // The drawing that first follows an ask draws what it names so that it can take the keyboard.
    if let Some((reference, mut slip)) = named::judged()
        && let Some(view) = drawn.declared()
        && let Some(why) = windows_reactor::unable(view, &reference)
    {
        slip.why = cannot_take(why);
        slips.push(Slip::AskedCannotTake(slip));
    }
    slips.extend(keyed.into_iter().map(Slip::from));
    slips.extend(documented);
    slips.extend(fronts.into_iter().map(Slip::from));
    Drawn {
        made: drawn,
        asks,
        arrivals,
        prints,
        slips,
    }
}

fn cannot_take(why: windows_reactor::Unable) -> crate::logic::CannotTake {
    match why {
        windows_reactor::Unable::Disabled { at } => crate::logic::CannotTake::Disabled { at },
        windows_reactor::Unable::OutOfSight { at } => crate::logic::CannotTake::OutOfSight { at },
        windows_reactor::Unable::NothingInside => crate::logic::CannotTake::NothingInside,
    }
}

/// Runs `make` with names, places, keys, copies, documents and decks of its own, which no window
/// stands for; what a window standing on this thread holds is as it was once `make` returns, or
/// once it unwinds.
pub(crate) fn apart<T>(make: impl FnOnce() -> T) -> T {
    named::apart(|| {
        copies::apart(|| arrive::apart(|| keys::apart(|| document::apart(|| deck::apart(make)))))
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;

    use crate::logic::{GivenTo, Refused, Slip};
    use windows_reactor::{
        Border, Button, Callback, Expander, Grid, Key, KeyedView, Menu, MenuExt as _, MenuItem,
        StackPanel, TextBlock, TextBox, Thickness, View, WindowVisuals,
    };

    use super::{Messages, slips};
    use crate::windows::deck::{Part, deck};
    use crate::windows::document::document;
    use crate::windows::keys::{self, keyed};
    use crate::windows::named::{self, Nameable as _};
    use crate::windows::told::Told;
    use crate::windows::window::Window;

    fn buttons(buttons: Vec<View>) -> Window {
        Window::new(StackPanel::new().children(buttons))
    }

    /// A press called `name`.
    #[track_caller]
    fn press(name: &'static str) -> View {
        Button::new().content("Pay").named(name)
    }

    #[test]
    fn a_name_given_to_two_buttons_is_told_at_the_lines_that_gave_it() {
        let lines = Cell::new((0, 0));
        let slipped = slips(&(), |(), _: &Messages<()>| {
            let (first, at_first) = (press("pay"), line!());
            let (again, at_again) = (press("pay"), line!());
            lines.set((at_first, at_again));
            buttons(vec![first, again])
        });
        let [Slip::GivenTwice(twice)] = slipped.as_slice() else {
            panic!("one name was given twice, and nothing else slipped: {slipped:?}");
        };
        assert_eq!(
            (twice.name.as_str(), twice.to, twice.times),
            ("\"pay\"", GivenTo::Control, 2)
        );
        let (at_first, at_again) = lines.get();
        assert_eq!(
            (twice.first.file(), twice.first.line()),
            (file!(), at_first),
            "the first place told is not the drawing's"
        );
        assert_eq!(
            (twice.again.file(), twice.again.line()),
            (file!(), at_again),
            "the second place told is not the drawing's"
        );
    }

    #[test]
    fn a_name_given_to_two_documents_is_told_at_the_lines_that_gave_it() {
        let html: Arc<[u8]> = Arc::from(&b"<p>Receipt 0042</p>"[..]);
        let lines = Cell::new((0, 0));
        let slipped = slips(&(), |(), _: &Messages<()>| {
            let (first, at_first) = (document("receipt", Arc::clone(&html)), line!());
            let (again, at_again) = (document("receipt", Arc::clone(&html)), line!());
            lines.set((at_first, at_again));
            Window::new(StackPanel::new().children([View::from(first), View::from(again)]))
        });
        let [Slip::GivenTwice(twice)] = slipped.as_slice() else {
            panic!("one document's name was given twice, and nothing else slipped: {slipped:?}");
        };
        assert_eq!(
            (twice.name.as_str(), twice.to, twice.times),
            ("\"receipt\"", GivenTo::Control, 2)
        );
        let (at_first, at_again) = lines.get();
        assert_eq!(
            (twice.first.line(), twice.again.line()),
            (at_first, at_again),
            "the places told are not the drawing's"
        );
    }

    #[test]
    fn a_value_outside_its_range_is_a_slip_that_says_where_it_stands() {
        let slipped = slips(&(), |(), _: &Messages<()>| {
            Window::new(
                StackPanel::new()
                    .children((TextBlock::new().text("Total"), Grid::new().width(-8.0))),
            )
        });
        assert_eq!(
            slipped,
            [Slip::Refused(Refused {
                element: "Grid".to_owned(),
                property: "Width".to_owned(),
                value: "-8".to_owned(),
                why: "it must be finite and at least 0, or NaN for Auto".to_owned(),
                at: "StackPanel.Children[1] / Grid".to_owned(),
            })]
        );
    }

    #[test]
    fn a_value_outside_its_range_in_a_deck_part_out_of_sight_is_a_slip() {
        let slipped = slips(&(), |(), _: &Messages<()>| {
            Window::new(deck(
                "day",
                [
                    Part::new("day", TextBlock::new().text("Today")),
                    Part::new("visit", Border::new().padding(Thickness::uniform(-4.0))),
                ],
            ))
        });
        let [Slip::Refused(refused)] = slipped.as_slice() else {
            panic!("one value lay outside its range, and nothing else slipped: {slipped:?}");
        };
        assert_eq!(
            (refused.property.as_str(), refused.at.as_str()),
            ("Padding", "Deck part \"visit\" / Border")
        );
    }

    #[test]
    fn a_window_size_outside_its_range_is_a_slip() {
        let slipped = slips(&(), |(), _: &Messages<()>| {
            Window::new(TextBlock::new().text("Ready"))
                .visuals(WindowVisuals::new().client_size(f64::NAN, 600.0))
        });
        let [Slip::Refused(refused)] = slipped.as_slice() else {
            panic!("one window value lay outside its range: {slipped:?}");
        };
        assert_eq!(
            (refused.element.as_str(), refused.property.as_str()),
            ("Window", "ClientSize")
        );
    }

    /// Why the drawing `view` makes after an ask for `asked` cannot take the keyboard there, as
    /// its slips say; none where it can. `view` is called inside the drawing, where the names it
    /// gives are given.
    #[track_caller]
    fn cannot_take(
        asked: &'static str,
        view: impl FnOnce() -> View,
    ) -> Option<crate::logic::CannotTake> {
        let told = super::slips_asking(&(), asked, move |(), _: &Messages<()>| Window::new(view()));
        let mut unable = told.into_iter().filter_map(|slip| match slip {
            Slip::AskedCannotTake(unable) => Some(unable.why),
            _ => None,
        });
        let why = unable.next();
        assert!(unable.next().is_none(), "one ask was told twice");
        why
    }

    #[test]
    fn an_ask_for_a_control_declared_not_enabled_is_a_slip() {
        let why = cannot_take("pay", || {
            Button::new().content("Pay").is_enabled(false).named("pay")
        });
        assert!(
            matches!(why, Some(crate::logic::CannotTake::Disabled { .. })),
            "{why:?}"
        );
    }

    #[test]
    fn an_ask_for_a_control_inside_one_declared_not_enabled_is_a_slip_naming_the_outer() {
        let why = cannot_take("amount", || {
            Button::new()
                .is_enabled(false)
                .content(TextBox::new().named("amount"))
                .into()
        });
        let Some(crate::logic::CannotTake::Disabled { at }) = why else {
            unreachable!("{why:?}");
        };
        assert!(!at.contains("TextBox"), "the inner control was named: {at}");
    }

    #[test]
    fn an_ask_for_a_control_inside_a_collapsed_expander_is_a_slip() {
        let folded = |open: bool| -> View {
            Expander::new()
                .header("Details")
                .is_expanded(open)
                .content(TextBox::new().named("note"))
                .into()
        };
        let why = cannot_take("note", || folded(false));
        assert!(
            matches!(why, Some(crate::logic::CannotTake::OutOfSight { .. })),
            "{why:?}"
        );
        assert_eq!(cannot_take("note", || folded(true)), None);
    }

    #[test]
    fn an_ask_for_a_border_that_is_no_tab_stop_and_holds_nothing_that_takes_it_is_a_slip() {
        let stop = |is: bool| -> View { Border::new().is_tab_stop(is).named("total") };
        assert_eq!(
            cannot_take("total", || stop(false)),
            Some(crate::logic::CannotTake::NothingInside)
        );
        assert_eq!(cannot_take("total", || stop(true)), None);
    }

    #[test]
    fn an_ask_for_a_place_holding_nothing_that_takes_the_keyboard_is_a_slip() {
        let words = || crate::windows::place("till", TextBlock::new().text("Till 2")).into();
        assert_eq!(
            cannot_take("till", words),
            Some(crate::logic::CannotTake::NothingInside)
        );
        let press = || crate::windows::place("till", Button::new().content("Pay")).into();
        assert_eq!(cannot_take("till", press), None);
    }

    #[test]
    fn an_ask_for_a_control_that_takes_the_keyboard_is_no_slip() {
        assert_eq!(cannot_take("pay", || press("pay")), None);
    }

    #[test]
    fn a_drawing_that_gives_each_name_once_slips_on_nothing() {
        let slipped = slips(&(), |(), _: &Messages<()>| {
            buttons(vec![press("pay"), press("clear")])
        });
        assert_eq!(slipped, []);
    }

    #[test]
    fn a_press_wired_in_a_drawing_with_no_window_is_made() {
        let slipped = slips(&(), |(), messages: &Messages<()>| {
            Window::new(
                Button::new()
                    .content("Pay")
                    .on_click(messages.press(()))
                    .named("pay"),
            )
        });
        assert_eq!(slipped, []);
    }

    #[test]
    fn a_drawing_with_no_window_gives_its_slips_and_calls_no_callback() {
        let called = Rc::new(Cell::new(0_u32));
        let calls = Rc::clone(&called);
        let slipped = slips(&(), |(), _: &Messages<()>| {
            buttons(vec![press("pay"), press("pay")]).on_told(Callback::new(move |_: Told| {
                calls.set(calls.get() + 1);
            }))
        });
        assert_eq!(slipped.len(), 1, "the drawing's slips: {slipped:?}");
        assert_eq!(called.get(), 0, "the window's callback was called");
    }

    #[test]
    fn a_drawing_with_no_window_leaves_the_standing_window_s_names_and_asks() {
        named::stands(|_, _| ());
        let pay = || {
            let _ = press("pay");
            named::reference(&"pay")
        };
        let (kept, asks, _) = named::drawing(pay);
        named::focus("pay");
        let slipped = slips(&(), |(), _: &Messages<()>| {
            named::focus("clear");
            buttons(vec![press("pay"), press("pay"), press("clear")])
        });
        assert_eq!(slipped.len(), 1, "the drawing's slips: {slipped:?}");
        let (again, asks_after, slipped) = named::drawing(pay);
        named::gone();
        assert!(
            again.is_some() && again == kept,
            "the standing window's name lost its reference"
        );
        assert_eq!(
            asks_after,
            asks + 1,
            "the asks of the standing window changed"
        );
        assert_eq!(
            slipped,
            [],
            "the standing window was told of another drawing's slips"
        );
    }

    /// The mark the layer gave the control called `name` in the newest drawing, read back by the
    /// reference that name holds.
    fn mark_of(name: &'static str, marks: u64) -> Option<(String, named::Holds)> {
        let reference = named::reference(&name)?;
        (1..=marks).find_map(|number| {
            let mark = format!("pamba.named.{number}");
            named::marked(&mark)
                .filter(|(marked, _)| *marked == reference)
                .map(|(_, holds)| (mark, holds))
        })
    }

    #[test]
    fn a_name_keeps_its_mark_from_drawing_to_drawing_and_the_mark_finds_the_newest_control() {
        named::stands(|_, _| ());
        let draw = || {
            let _ = TextBox::new().named("phone");
            let _ = Border::new().named("summary");
            (mark_of("phone", 8), mark_of("summary", 8))
        };
        let (first, _, _) = named::drawing(draw);
        let (again, _, _) = named::drawing(draw);
        named::gone();
        let (Some((phone, phone_holds)), Some((summary, summary_holds))) = first else {
            panic!("a named control holds no mark: {first:?}");
        };
        assert_ne!(phone, summary, "two names share one mark");
        assert_eq!(
            again,
            (
                Some((phone, named::Holds::Own)),
                Some((summary, named::Holds::Content))
            ),
            "a name's mark changed from one drawing to the next, or no longer finds its control"
        );
        assert_eq!(
            (phone_holds, summary_holds),
            (named::Holds::Own, named::Holds::Content),
            "a field's mark holds what its template draws, a border's only itself"
        );
    }

    #[test]
    fn a_mark_finds_nothing_once_a_drawing_gives_its_name_to_no_control() {
        named::stands(|_, _| ());
        let (given, _, _) = named::drawing(|| {
            let _ = press("pay");
            mark_of("pay", 4)
        });
        let ((), _, _) = named::drawing(|| ());
        let Some((mark, _)) = given else {
            named::gone();
            panic!("a named control holds no mark");
        };
        let found = named::marked(&mark);
        named::gone();
        assert!(
            found.is_none(),
            "a drawing that gives the name to nothing still finds a control by its mark"
        );
    }

    #[test]
    fn a_second_control_given_a_name_carries_a_mark_of_its_own() {
        named::stands(|_, _| ());
        let (marks, _, _) = named::drawing(|| {
            let _ = press("pay");
            let _ = press("pay");
            let kept = named::reference(&"pay");
            (1..=4)
                .filter_map(|number| named::marked(&format!("pamba.named.{number}")))
                .map(|(reference, _)| Some(reference) == kept)
                .collect::<Vec<_>>()
        });
        named::gone();
        assert_eq!(
            marks,
            [true, false],
            "the second control's mark finds the name's control, which the first keeps"
        );
    }

    /// The one place what a slip tells was given at, where it gives one place twice.
    fn one_place(slipped: &[Slip]) -> (&str, GivenTo, u32, u32) {
        let [Slip::GivenTwice(twice)] = slipped else {
            panic!("one key was given twice, and nothing else slipped: {slipped:?}");
        };
        assert_eq!(twice.first, twice.again, "a key is told at one place");
        assert_eq!(
            twice.first.file(),
            file!(),
            "the place told is not the drawing's"
        );
        (
            twice.name.as_str(),
            twice.to,
            twice.times,
            twice.first.line(),
        )
    }

    #[test]
    fn a_key_given_to_two_children_is_told_at_the_line_of_the_keyed_call() {
        let line = Cell::new(0);
        let slipped = slips(&(), |(), _: &Messages<()>| {
            let ann = || ("ann", TextBlock::new());
            let (rows, at) = (keyed([ann(), ann()]), line!());
            line.set(at);
            Window::new(StackPanel::new().keyed_children(rows))
        });
        assert_eq!(
            one_place(&slipped),
            ("\"ann\"", GivenTo::Child, 2, line.get())
        );
    }

    #[test]
    fn a_key_given_to_two_items_of_one_menu_is_told_at_the_line_of_the_keyed_call() {
        let line = Cell::new(0);
        let slipped = slips(&(), |(), _: &Messages<()>| {
            let copy = || MenuItem::item("copy", "Copy");
            let (acts, at) = (keyed([copy(), copy()]), line!());
            line.set(at);
            Window::new(
                Button::new()
                    .content("Edit")
                    .menu(Menu::new(acts, Callback::new(|_: Key| ()))),
            )
        });
        assert_eq!(
            one_place(&slipped),
            ("\"copy\"", GivenTo::MenuItem, 2, line.get())
        );
    }

    /// Keys two children alike, at one place.
    fn rows() -> Vec<KeyedView> {
        keyed([(7_u64, TextBlock::new()), (7_u64, TextBlock::new())])
    }

    #[test]
    fn a_drawing_with_no_window_begins_no_run_of_the_standing_window_s() {
        let ((), told) = keys::drawing(|| drop(rows()));
        let slipped = slips(&(), |(), _: &Messages<()>| {
            Window::new(StackPanel::new().keyed_children(rows()))
        });
        keys::gone();
        assert_eq!(told.len(), 1, "the standing window's drawing: {told:?}");
        assert_eq!(
            slipped.len(),
            1,
            "a drawing with no window was told as part of the standing window's run: {slipped:?}"
        );
    }

    #[test]
    fn a_drawing_with_no_window_leaves_the_standing_window_s_runs() {
        let ((), told) = keys::drawing(|| drop(rows()));
        assert_eq!(
            told.len(),
            1,
            "the standing window's first drawing: {told:?}"
        );
        let slipped = slips(&(), |(), _: &Messages<()>| Window::new(TextBlock::new()));
        assert_eq!(slipped, []);
        let ((), told) = keys::drawing(|| drop(rows()));
        keys::gone();
        assert_eq!(told, [], "another drawing broke the standing window's run");
    }
}
