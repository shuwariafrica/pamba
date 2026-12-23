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
