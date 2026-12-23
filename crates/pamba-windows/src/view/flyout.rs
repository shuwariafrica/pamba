//! A small panel that stands beside a view while the program gives it.

use std::rc::Rc;

use super::{Sends, View};

/// A small panel that stands beside a view, over the window, for as long as the program's
/// drawing gives it: the questions of an act, asked where she pressed; a few settings; more
/// about the thing it stands at. Given to any view with
/// [`flyout`](super::Element::flyout).
///
/// The program's state says whether it stands, so a press, a key and a model open the same
/// thing: each sends a message, and the drawing that follows gives the flyout. While it stands
/// the keyboard is inside it. She puts it down by Escape or by a press outside it, which the
/// program is told by the message the flyout was made with, and answers by no longer giving
/// it. A press outside it does nothing else: it reaches nothing beneath.
///
/// ```
/// use pamba_windows::test::Tester;
/// use pamba_windows::view::{Element as _, Flyout, button, column, text, text_field};
/// use pamba_windows::{Program, Request, Window, focus};
///
/// #[derive(Default)]
/// struct Bill {
///     refunding: Option<String>,
///     refunded: Vec<String>,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Ask,
///     Amount(String),
///     Refund,
///     Leave,
/// }
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// struct Amount;
///
/// impl Program for Bill {
///     type Message = Message;
///     type Effect = Request;
///     type Subscription = !;
///
///     fn update(&mut self, message: Message) -> Vec<Request> {
///         match message {
///             // The question opens at the press, with the keyboard in its field.
///             Message::Ask => {
///                 self.refunding = Some(String::new());
///                 return vec![focus(Amount)];
///             }
///             Message::Amount(amount) => self.refunding = Some(amount),
///             Message::Refund => self.refunded.extend(self.refunding.take()),
///             Message::Leave => self.refunding = None,
///         }
///         Vec::new()
///     }
/// }
///
/// fn view(bill: &Bill) -> Window<Message> {
///     let question = bill.refunding.as_ref().map(|amount| {
///         Flyout::new(
///             column((
///                 text_field(amount)
///                     .label("How much")
///                     .on_change(Message::Amount)
///                     .on_submit(Message::Refund)
///                     .id(Amount),
///                 button("Refund it").accent().on_press(Message::Refund),
///             )),
///             Message::Leave,
///         )
///     });
///     Window::new(
///         "Bill",
///         column((
///             text(format!("{} refunded", bill.refunded.len())),
///             button("Refund").on_press(Message::Ask).flyout(question),
///         )),
///     )
/// }
///
/// let mut bill = Tester::new(Bill::default(), view);
/// bill.press("Refund")?;
/// bill.type_text("250")?;
/// bill.enter()?;
/// assert_eq!(bill.program().refunded, ["250"]);
///
/// // Escape puts the question down and refunds nothing.
/// bill.press("Refund")?;
/// bill.escape()?;
/// assert!(bill.program().refunding.is_none());
/// # Ok::<(), pamba_windows::test::Missed>(())
/// ```
pub struct Flyout<M> {
    pub(crate) content: View<M>,
    pub(crate) close: Sends<M>,
}

impl<M> Flyout<M> {
    /// A flyout holding `content`, which is words or any view, with what the program is sent
    /// when she puts it down by Escape or by a press outside it.
    pub fn new(content: impl Into<View<M>>, close: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let close = close.into();
        Self {
            content: content.into(),
            close: Rc::new(move || close.clone()),
        }
    }
}
