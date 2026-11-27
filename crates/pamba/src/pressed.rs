use crate::program::Program;

/// A program a person presses in a window: what it says of her presses beside its logic.
///
/// A press she makes before the window has shown her what it should have shown her is early. It
/// never reaches [`update`](Program::update) itself: [`again`](Self::again) or
/// [`early`](Self::early) says what is taken in its place.
pub trait Pressed: Program {
    /// Whether the state holds what the person's last press came to.
    ///
    /// The window counts her next press only from the first frame it draws of a state that
    /// answers true, and reads this after every step. A program whose every press changes the
    /// state in its own step answers true. A program whose press asks for work answers false from
    /// the step that takes the press until the step that takes the work's outcome. It answers true
    /// as soon as the state shows her what the press came to, which for work that runs long is
    /// that the work has begun. A program that never answers true again leaves every later press
    /// early.
    ///
    /// ```
    /// use pamba::{Never, Pressed, Program};
    ///
    /// enum Message {
    ///     Pay,
    ///     Paid,
    /// }
    ///
    /// #[derive(Debug, PartialEq)]
    /// enum Effect {
    ///     Journal,
    /// }
    ///
    /// #[derive(Default)]
    /// struct Till {
    ///     paying: bool,
    /// }
    ///
    /// impl Program for Till {
    ///     type Message = Message;
    ///     type Effect = Effect;
    ///     type Subscription = Never;
    ///     type Moment = ();
    ///
    ///     fn update(&mut self, message: Message, _now: &()) -> Vec<Effect> {
    ///         match message {
    ///             Message::Pay => {
    ///                 self.paying = true;
    ///                 vec![Effect::Journal]
    ///             }
    ///             Message::Paid => {
    ///                 self.paying = false;
    ///                 Vec::new()
    ///             }
    ///         }
    ///     }
    /// }
    ///
    /// impl Pressed for Till {
    ///     fn answered(&self) -> bool {
    ///         !self.paying
    ///     }
    /// }
    ///
    /// let mut till = Till::default();
    /// assert_eq!(till.update(Message::Pay, &()), [Effect::Journal]);
    /// // The journal has not written the payment: a press now is early.
    /// assert!(!till.answered());
    /// till.update(Message::Paid, &());
    /// assert!(till.answered());
    /// ```
    fn answered(&self) -> bool;

    /// What is taken in place of `press`, an early press other than one made again on the control
    /// pressed last; nothing is taken where it returns `None`. It reads the state as the press's
    /// own step would have read it.
    ///
    /// It is handed three kinds of press: one on another control than the one she pressed last,
    /// made before the window had shown her what that press came to; one on any control that is
    /// early only because the window had not yet shown her news the program took, or only
    /// because the program is unanswered for another reason than her last press; and an invoke,
    /// such as a screen reader's, made early.
    ///
    /// The press never reaches [`update`](Program::update) itself: what this returns does, as a
    /// step of its own. The default takes nothing, which is safe for a press whose message says
    /// only "yes". A program returns the same message where taking it twice does no harm, and
    /// another one where the person must be told her press was not made:
    ///
    /// ```
    /// use pamba::{Never, Pressed, Program};
    ///
    /// #[derive(Clone, Copy)]
    /// enum Message {
    ///     ShowBasket,
    ///     Add(u32),
    ///     NotAdded(u32),
    ///     Pay,
    /// }
    ///
    /// struct Till;
    ///
    /// impl Program for Till {
    ///     type Message = Message;
    ///     type Effect = Never;
    ///     type Subscription = Never;
    ///     type Moment = ();
    ///
    ///     fn update(&mut self, _message: Message, _now: &()) -> Vec<Never> {
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// impl Pressed for Till {
    ///     fn answered(&self) -> bool {
    ///         true
    ///     }
    ///
    ///     fn early(&self, press: Message) -> Option<Message> {
    ///         match press {
    ///             Message::ShowBasket => Some(press),
    ///             Message::Add(item) => Some(Message::NotAdded(item)),
    ///             Message::NotAdded(_) | Message::Pay => None,
    ///         }
    ///     }
    /// }
    ///
    /// assert!(matches!(Till.early(Message::Add(7)), Some(Message::NotAdded(7))));
    /// assert!(Till.early(Message::Pay).is_none());
    /// ```
    fn early(&self, press: Self::Message) -> Option<Self::Message> {
        let _ = press;
        None
    }

    /// What is taken in place of `press`, a press the person made again on the control she
    /// pressed last, before the window had shown her what that press came to; nothing is taken
    /// where it returns `None`. It reads the state as the press's own step would have read it.
    ///
    /// The press never reaches [`update`](Program::update) itself: what this returns does, as a
    /// step of its own. The default takes nothing: it is the same press. A program whose press
    /// carries what she entered returns, where `press` holds something else than the press on its
    /// way, the message that tells her the second was not made. One whose press takes what she
    /// entered out of the state returns the press itself where its step leaves nothing of the
    /// entry to take twice: made again with nothing entered since, it takes nothing, and made
    /// after she entered the next, it is that entry's press.
    ///
    /// ```
    /// use pamba::{Never, Pressed, Program};
    ///
    /// #[derive(Clone, Copy, Debug, PartialEq)]
    /// enum Message {
    ///     Scan,
    ///     Pay,
    /// }
    ///
    /// #[derive(Default)]
    /// struct Till {
    ///     entry: String,
    ///     basket: Vec<String>,
    /// }
    ///
    /// impl Program for Till {
    ///     type Message = Message;
    ///     type Effect = Never;
    ///     type Subscription = Never;
    ///     type Moment = ();
    ///
    ///     fn update(&mut self, message: Message, _now: &()) -> Vec<Never> {
    ///         if message == Message::Scan && !self.entry.is_empty() {
    ///             self.basket.push(std::mem::take(&mut self.entry));
    ///         }
    ///         Vec::new()
    ///     }
    /// }
    ///
    /// impl Pressed for Till {
    ///     fn answered(&self) -> bool {
    ///         true
    ///     }
    ///
    ///     fn again(&self, press: Message) -> Option<Message> {
    ///         match press {
    ///             Message::Scan => Some(press),
    ///             // A payment made again is paid twice.
    ///             Message::Pay => None,
    ///         }
    ///     }
    /// }
    ///
    /// let mut till = Till {
    ///     entry: "4006381333931".into(),
    ///     ..Till::default()
    /// };
    /// till.update(Message::Scan, &());
    /// assert_eq!(till.again(Message::Scan), Some(Message::Scan));
    /// till.update(Message::Scan, &());
    /// assert_eq!(till.basket, ["4006381333931"]);
    /// assert_eq!(till.again(Message::Pay), None);
    /// ```
    fn again(&self, press: Self::Message) -> Option<Self::Message> {
        let _ = press;
        None
    }
}
