use std::fmt;

use crate::mailbox::Sender;
use crate::program::Program;

/// Where a program's side effects happen on one platform: it carries out the effects the program
/// asks for and runs its subscriptions.
///
/// The loop calls every method on its own thread, between steps, so none may block: work that
/// waits is moved off the thread with [`Sender::spawn`] or the performer's own means, and its
/// outcome sent as a message. What a performer holds - handles, connections, a store - is
/// invisible to the program.
pub trait Performer<P: Program> {
    /// Carries out `effect`. Whatever comes of it, a failure included, is sent through `messages`
    /// as a message of the program's; one sent before `perform` returns is taken after the
    /// present step's remaining effects.
    fn perform(&mut self, effect: P::Effect, messages: &Sender<P::Message>);

    /// Starts `subscription`, which sends through `messages` until the [`Running`] returned is
    /// dropped. A send after that is refused with [`Unsent::Stopped`](crate::Unsent::Stopped),
    /// which tells its source to end.
    ///
    /// A source that goes on, as a connection or a clock does, runs on a thread of the
    /// performer's own making. [`Sender::spawn`] is for work that ends: a case that runs the
    /// program under [`Manual`](crate::Manual) runs such work to its end on the calling thread.
    ///
    /// A clock that ticks while something is timed. Between two timings no clock runs and the
    /// program knows no time, so what begins is timed from the clock's first tick:
    ///
    /// ```
    /// use std::sync::mpsc::{RecvTimeoutError, channel};
    /// use std::time::{Duration, Instant};
    ///
    /// use pamba::{Performer, Program, Running, Sender};
    ///
    /// const TAKES: Duration = Duration::from_secs(60);
    ///
    /// enum Oven {
    ///     Empty,
    ///     /// Since the clock's first tick, once it has come.
    ///     Bakes(Option<Instant>),
    ///     Done,
    /// }
    ///
    /// enum Message {
    ///     Start,
    ///     Now(Instant),
    /// }
    ///
    /// #[derive(Debug, PartialEq)]
    /// struct Clock;
    ///
    /// impl Program for Oven {
    ///     type Message = Message;
    ///     type Effect = !;
    ///     type Subscription = Clock;
    ///
    ///     fn update(&mut self, message: Message) -> Vec<!> {
    ///         match (message, &mut *self) {
    ///             (Message::Start, _) => *self = Self::Bakes(None),
    ///             (Message::Now(now), Self::Bakes(since)) => {
    ///                 if now - *since.get_or_insert(now) >= TAKES {
    ///                     *self = Self::Done;
    ///                 }
    ///             }
    ///             (Message::Now(_), _) => {}
    ///         }
    ///         Vec::new()
    ///     }
    ///
    ///     fn subscriptions(&self) -> Vec<Clock> {
    ///         if matches!(self, Self::Bakes(_)) { vec![Clock] } else { Vec::new() }
    ///     }
    /// }
    ///
    /// struct Kitchen;
    ///
    /// impl Performer<Oven> for Kitchen {
    ///     fn perform(&mut self, effect: !, _: &Sender<Message>) {
    ///         effect
    ///     }
    ///
    ///     fn subscribe(&mut self, _: &Clock, messages: Sender<Message>) -> Running {
    ///         let (held, stopped) = channel::<()>();
    ///         std::thread::spawn(move || {
    ///             // It ticks at once and each second after, until `held` is dropped.
    ///             while messages.send(Message::Now(Instant::now())).is_ok()
    ///                 && stopped.recv_timeout(Duration::from_secs(1)) == Err(RecvTimeoutError::Timeout)
    ///             {}
    ///         });
    ///         Running::holding(held)
    ///     }
    /// }
    ///
    /// let (mut oven, began) = (Oven::Empty, Instant::now());
    /// oven.update(Message::Start);
    /// oven.update(Message::Now(began));
    /// assert_eq!(oven.subscriptions(), [Clock]);
    /// oven.update(Message::Now(began + TAKES));
    /// assert!(matches!(oven, Oven::Done) && oven.subscriptions().is_empty());
    /// ```
    fn subscribe(
        &mut self,
        subscription: &P::Subscription,
        messages: Sender<P::Message>,
    ) -> Running;
}

/// Performs for a program that asks for no effect and holds no subscription.
impl<P> Performer<P> for ()
where
    P: Program<Effect = !, Subscription = !>,
{
    fn perform(&mut self, effect: !, _messages: &Sender<P::Message>) {
        effect
    }

    fn subscribe(&mut self, subscription: &!, _messages: Sender<P::Message>) -> Running {
        *subscription
    }
}

/// A performer made of a function, for a program that subscribes to nothing: the function is
/// called with each effect and the sender its outcome goes back through.
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use pamba::{Loop, Manual, PerformWith, Program, Sender};
///
/// #[derive(Default)]
/// struct Notes {
///     held: Vec<String>,
/// }
///
/// enum Message {
///     Loaded(Vec<String>),
/// }
///
/// enum Effect {
///     Load,
/// }
///
/// impl Program for Notes {
///     type Message = Message;
///     type Effect = Effect;
///     type Subscription = !;
///
///     fn update(&mut self, message: Message) -> Vec<Effect> {
///         match message {
///             Message::Loaded(held) => self.held = held,
///         }
///         Vec::new()
///     }
/// }
///
/// let disk = PerformWith(|effect: Effect, messages: &Sender<Message>| match effect {
///     // The loop outlives this call, so nothing refuses the notes.
///     Effect::Load => drop(messages.send(Message::Loaded(vec!["Milk".to_owned()]))),
/// });
/// let mut notes = Loop::start(Notes::default(), vec![Effect::Load], disk, Manual::new());
/// notes.turn(NonZeroUsize::MIN);
/// assert_eq!(notes.program().held, ["Milk"]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct PerformWith<F>(pub F);

impl<P, F> Performer<P> for PerformWith<F>
where
    P: Program<Subscription = !>,
    F: FnMut(P::Effect, &Sender<P::Message>),
{
    fn perform(&mut self, effect: P::Effect, messages: &Sender<P::Message>) {
        (self.0)(effect, messages);
    }

    fn subscribe(&mut self, subscription: &!, _messages: Sender<P::Message>) -> Running {
        *subscription
    }
}

/// A subscription while it runs. The loop drops it to stop the subscription.
pub struct Running {
    stop: Option<Box<dyn FnOnce()>>,
}

impl Running {
    /// A subscription stopped by `stop`, which runs once, on the loop's thread, and must neither
    /// block nor panic: it raises a signal or closes a handle, and the source ends by itself.
    #[must_use]
    pub fn new(stop: impl FnOnce() + 'static) -> Self {
        Self {
            stop: Some(Box::new(stop)),
        }
    }

    /// A subscription that runs for as long as `held` lives, and is stopped by dropping it.
    #[must_use]
    pub fn holding<T: 'static>(held: T) -> Self {
        Self::new(move || drop(held))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
    }
}

impl fmt::Debug for Running {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Running").finish_non_exhaustive()
    }
}
