//! What a person presses and types in.

use std::rc::Rc;

use super::{Attrs, Sends, SendsAt, SendsOf, View, element};

/// How a button is drawn, which says how much it asks to be pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonStyle {
    /// Windows' own button.
    #[default]
    Standard,
    /// Filled with the person's accent: the one press a page most asks for.
    Accent,
    /// No ground until a pointer is over it: a press among many, or a mark in a bar.
    Subtle,
    /// Words in the accent, underlined under a pointer: what takes her somewhere, as a link in
    /// a page does. A screen reader calls it a link.
    Link,
    /// Nothing of the button's own but the mark of the keyboard and a faint ground under a
    /// pointer: what it holds is the whole of what is seen, and fills it, and the button fills
    /// the room it is given across unless it says where it stands. For a thing the program
    /// draws itself that is pressed: a visit in a day, a tile, a card, a row.
    Bare,
}

/// What a [`Button`] holds.
pub(crate) struct ButtonSpec<M> {
    pub(crate) content: View<M>,
    pub(crate) press: Option<Sends<M>>,
    pub(crate) style: ButtonStyle,
    /// What is said of the press, where it cannot be undone.
    pub(crate) irreversible: Option<Box<str>>,
}

element! {
    /// Something a person presses, as [`button`] gives it.
    Button<M>(ButtonSpec<M>) => Button
}

/// Something a person presses: by a pointer, a finger, Space or Enter where the keyboard stands
/// on it, or a screen reader's command. It shows `content`, which is words or any view.
///
/// A button with no [`on_press`](Button::on_press) cannot be pressed and is drawn so. A screen
/// reader calls it by its words; a button that shows none, such as one that shows a sign alone,
/// is given a [name](super::Element::name).
///
/// ```
/// use pamba_windows::view::{View, button};
///
/// #[derive(Clone)]
/// enum Message {
///     Pay,
/// }
///
/// fn pay(owed: bool) -> View<Message> {
///     button("Pay").accent().on_press_if(owed, Message::Pay).into()
/// }
/// # let _ = pay(true);
/// ```
pub fn button<M>(content: impl Into<View<M>>) -> Button<M> {
    Button {
        attrs: Attrs::default(),
        spec: ButtonSpec {
            content: content.into(),
            press: None,
            style: ButtonStyle::Standard,
            irreversible: None,
        },
    }
}

/// Words she presses that take her somewhere: to another part of the program, or out of it. It
/// is a [`button`] drawn as a link and called one by a screen reader.
pub fn link<M>(words: impl AsRef<str>) -> Button<M> {
    button(super::text(words)).style(ButtonStyle::Link)
}

impl<M> Button<M> {
    /// What the program is sent each time the button is pressed.
    ///
    /// Every press of hers on the button is sent, in the order she made them, however fast: a
    /// button that counts takes each of two quick presses. A program in which a second press
    /// must do nothing while the first is on its way holds that in its state: `update` answers
    /// the press by what the state says.
    ///
    /// **A pointer's press she cannot have aimed is not sent.** A thing that has come to stand
    /// under her mouse, pen or finger, by a drawing and by no move of hers, takes no press of
    /// that pointer until it has stood there six tenths of her double-press time: 300
    /// milliseconds unless she changed it in Windows. So the second tap of two on a table does
    /// not order the dish that came where the table stood, and a row that slides up into the
    /// place of the one she took away is not taken away with it. The time runs from when the
    /// thing has come to stand: a thing that travels to its place, as its
    /// [`motion`](super::Element::motion) says, takes no press on its way nor for that time
    /// after. A press that is not taken is seen not to be: a ring opens where it fell, and the
    /// program's log is told ([`Trouble::PressTooSoon`](crate::Trouble::PressTooSoon)).
    ///
    /// What is hers is never slowed: the same thing pressed again, whatever a drawing wrote
    /// in it; a pointer that moved on to the thing, by more than 12 effective pixels, which
    /// was aimed at it; what her own wheel brought under her pointer; every key. One thing
    /// more is held for that time: the same view sending another kind of message, as "Begin"
    /// turned "Finished" under a finger that taps twice. Two messages are one kind where they
    /// are the same variant of the program's message, whatever the variant holds.
    ///
    /// A thing is told from another by its view: give each member of a list that comes, goes
    /// or changes order a [`key`](super::Element::key), and the row that comes into another's
    /// place is known for another row.
    pub fn on_press(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.spec.press = Some(Rc::new(move || message.clone()));
        self
    }

    /// A press she can make only while `offered`: while it is not, the button stands in its place
    /// and is drawn as one that cannot be pressed. Otherwise as [`on_press`](Self::on_press).
    pub fn on_press_if(self, offered: bool, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        if offered {
            self.on_press(message)
        } else {
            self
        }
    }

    /// The press does what cannot be undone, and `words` say so, in the program's own language:
    /// `button("Delete").on_press(Message::Delete).irreversible("This cannot be undone")`.
    ///
    /// It is said once, here, and the rest follows. The button is drawn with a warning sign, and
    /// the sign and the words in Windows' colour for what is wrong, but for a
    /// [bare](ButtonStyle::Bare) one, which the program draws itself. A screen reader says the
    /// words after its name, and they stand in what a model is told of the window. The keyboard is
    /// never brought to it as a window or a flyout opens, or as what held the keyboard goes: Enter
    /// alone does not press what she has not gone to. She goes to it by Tab, by a pointer, or where
    /// the program itself asks the keyboard there.
    ///
    /// The same is said of an act in a menu with [`Menu::irreversible`](super::Menu::irreversible)
    /// and of a dialog's with [`Dialog::irreversible`](crate::Dialog::irreversible). A button
    /// that only opens the question is none: nothing is done yet.
    pub fn irreversible(mut self, words: impl AsRef<str>) -> Self {
        self.spec.irreversible = Some(words.as_ref().into());
        self
    }

    /// How the button is drawn.
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Filled with the person's accent: [`ButtonStyle::Accent`].
    pub fn accent(self) -> Self {
        self.style(ButtonStyle::Accent)
    }

    /// No ground until a pointer is over it: [`ButtonStyle::Subtle`].
    pub fn subtle(self) -> Self {
        self.style(ButtonStyle::Subtle)
    }

    /// What it holds is the whole of what is seen: [`ButtonStyle::Bare`].
    pub fn bare(self) -> Self {
        self.style(ButtonStyle::Bare)
    }
}

/// What a [`TextField`] holds.
pub(crate) struct TextFieldSpec<M> {
    pub(crate) value: Box<str>,
    pub(crate) change: Option<SendsOf<String, M>>,
    pub(crate) submit: Option<Sends<M>>,
    pub(crate) label: Option<Box<str>>,
    pub(crate) placeholder: Option<Box<str>>,
    pub(crate) error: Option<Box<str>>,
    pub(crate) lines: bool,
    pub(crate) secret: bool,
    pub(crate) read_only: bool,
    /// What the field offers beneath itself as she types, where it offers anything.
    pub(crate) offers: Option<Rc<[Box<str>]>>,
    pub(crate) pick: Option<SendsAt<M>>,
}

element! {
    /// A field a person types in, as [`text_field`] gives it.
    TextField<M>(TextFieldSpec<M>) => TextField
}

/// A field a person types in, showing `value`, the text the program holds for it.
///
/// The program is told each change through [`on_change`](TextField::on_change) and keeps the
/// text in its state, and the next drawing gives it back as `value`. What she types is never
/// written over by an older text of the program's: while a change she made has not yet reached
/// `update`, the field stands as she left it.
///
/// ```
/// use pamba_windows::view::{View, text_field};
///
/// #[derive(Clone)]
/// enum Message {
///     Name(String),
///     Add,
/// }
///
/// fn name(held: &str, taken: bool) -> View<Message> {
///     text_field(held)
///         .label("Name")
///         .on_change(Message::Name)
///         .on_submit(Message::Add)
///         .error(taken.then_some("Somebody of this name is already here"))
///         .into()
/// }
/// # let _ = name("Asha", false);
/// ```
pub fn text_field<M>(value: impl AsRef<str>) -> TextField<M> {
    TextField {
        attrs: Attrs::default(),
        spec: TextFieldSpec {
            value: value.as_ref().into(),
            change: None,
            submit: None,
            label: None,
            placeholder: None,
            error: None,
            lines: false,
            secret: false,
            read_only: false,
            offers: None,
            pick: None,
        },
    }
}

impl<M> TextField<M> {
    /// What the program is sent whenever the text changes: what `message` makes of the text as
    /// it then stands.
    pub fn on_change(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.spec.change = Some(Rc::new(message));
        self
    }

    /// What the program is sent when she presses Enter in the field. Every change she made
    /// before it has reached the program first.
    pub fn on_submit(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.spec.submit = Some(Rc::new(move || message.clone()));
        self
    }

    /// What the field is for, shown above it and said by a screen reader as its name.
    pub fn label(mut self, label: impl AsRef<str>) -> Self {
        self.spec.label = Some(label.as_ref().into());
        self
    }

    /// Words shown in the field while it is empty.
    pub fn placeholder(mut self, words: impl AsRef<str>) -> Self {
        self.spec.placeholder = Some(words.as_ref().into());
        self
    }

    /// What is wrong with what the field holds, shown beneath it in Windows' colour for what is
    /// wrong, with a sign that says so without colour, and said by a screen reader when it
    /// appears and with the field. `None` where nothing is wrong.
    pub fn error<W: AsRef<str>>(mut self, wrong: Option<W>) -> Self {
        self.spec.error = wrong.map(|wrong| wrong.as_ref().into());
        self
    }

    /// What the field offers beneath itself as she types, as a box that finds does: each offer
    /// is the program's own value with the words she reads for it, and she takes one by a
    /// press, or by the arrows and Enter. The program is then sent what `message` makes of that
    /// offer's value.
    ///
    /// The program reckons the offers from the text it was last sent and gives them at each
    /// drawing; with none, nothing opens. A field that offers holds one line. Enter with the
    /// arrows on no offer is the field's own, as [`on_submit`](Self::on_submit) says.
    ///
    /// ```
    /// use pamba_windows::view::{Element as _, View, text_field};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Sought(String),
    ///     Open(u32),
    /// }
    ///
    /// struct Client {
    ///     number: u32,
    ///     name: String,
    /// }
    ///
    /// fn find(sought: &str, found: &[Client]) -> View<Message> {
    ///     text_field(sought)
    ///         .placeholder("Find somebody")
    ///         .name("Find")
    ///         .on_change(Message::Sought)
    ///         .offers(
    ///             found.iter().map(|client| (client.number, client.name.as_str())),
    ///             Message::Open,
    ///         )
    ///         .into()
    /// }
    /// # let _ = find("", &[]);
    /// ```
    pub fn offers<T, W>(
        mut self,
        offers: impl IntoIterator<Item = (T, W)>,
        message: impl Fn(T) -> M + 'static,
    ) -> Self
    where
        T: Clone + 'static,
        W: AsRef<str>,
    {
        let (values, words): (Vec<T>, Vec<Box<str>>) = offers
            .into_iter()
            .map(|(value, words)| (value, words.as_ref().into()))
            .unzip();
        self.spec.offers = Some(words.into());
        self.spec.pick = Some(Rc::new(move |at: usize| {
            values.get(at).map(|value| message(value.clone()))
        }));
        self
    }

    /// The field holds several lines: Enter begins a new one, and it grows to what it holds.
    pub fn multiline(mut self) -> Self {
        self.spec.lines = true;
        self
    }

    /// The text can be selected and copied and not changed.
    pub fn read_only(mut self) -> Self {
        self.spec.read_only = true;
        self
    }
}

/// A field that hides what is typed in it, as [`secret_field`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct SecretField<M>(TextField<M>);

impl<M> super::Element<M> for SecretField<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.0.attrs
    }
}

impl<M> From<SecretField<M>> for View<M> {
    fn from(field: SecretField<M>) -> Self {
        field.0.into()
    }
}

/// A field that hides what is typed in it, as for a password, showing `value` as dots. Its text
/// is never offered for copying, is read by a screen reader only as dots, and is written in no
/// log of this crate's. It holds one line and is always hers to change.
///
/// ```
/// use pamba_windows::view::{View, secret_field};
///
/// #[derive(Clone)]
/// enum Message {
///     Secret(String),
///     SignIn,
/// }
///
/// fn secret(held: &str) -> View<Message> {
///     secret_field(held)
///         .label("Password")
///         .on_change(Message::Secret)
///         .on_submit(Message::SignIn)
///         .into()
/// }
/// # let _ = secret("");
/// ```
pub fn secret_field<M>(value: impl AsRef<str>) -> SecretField<M> {
    let mut field = text_field(value);
    field.spec.secret = true;
    SecretField(field)
}

impl<M> SecretField<M> {
    /// What the program is sent whenever the text changes: what `message` makes of the text as
    /// it then stands.
    pub fn on_change(self, message: impl Fn(String) -> M + 'static) -> Self {
        Self(self.0.on_change(message))
    }

    /// What the program is sent when she presses Enter in the field.
    pub fn on_submit(self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        Self(self.0.on_submit(message))
    }

    /// What the field is for, shown above it and said by a screen reader as its name.
    pub fn label(self, label: impl AsRef<str>) -> Self {
        Self(self.0.label(label))
    }

    /// Words shown in the field while it is empty.
    pub fn placeholder(self, words: impl AsRef<str>) -> Self {
        Self(self.0.placeholder(words))
    }

    /// What is wrong with what the field holds: see [`TextField::error`].
    pub fn error<W: AsRef<str>>(self, wrong: Option<W>) -> Self {
        Self(self.0.error(wrong))
    }
}
