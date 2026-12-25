//! What a person reads at a glance and does not set: how far something has come, a sign, a line
//! between two parts, something that needs saying.

use super::{Attrs, Kind, Paint, Sends, SendsOf, View, element};

/// What a [`Progress`] holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProgressSpec {
    /// How much is done, from 0 to 1; none where that is not known.
    pub(crate) done: Option<f64>,
    pub(crate) ring: bool,
}

impl ProgressSpec {
    /// How much is done as it is drawn and said: nothing where what was given is no number.
    pub(crate) fn share(self) -> Option<f64> {
        self.done.map(|done| {
            if done.is_finite() {
                done.clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
    }
}

/// How far something has come, as [`progress`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Progress<M> {
    attrs: Attrs<M>,
    spec: ProgressSpec,
}

impl<M> super::Element<M> for Progress<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Progress<M>> for View<M> {
    fn from(progress: Progress<M>) -> Self {
        Self {
            attrs: progress.attrs,
            ..Self::of(Kind::Progress(progress.spec))
        }
    }
}

/// How far something has come: a bar filled by the share `done`, from 0 to 1, or one that moves
/// without end where how far is not known. Give it a [name](super::Element::name) that says
/// what is under way; a screen reader says the share with it.
///
/// ```
/// use pamba_windows::view::{Element as _, View, progress};
///
/// fn sending(sent: usize, of: usize) -> View<()> {
///     #[allow(clippy::cast_precision_loss, reason = "a count of files")]
///     let done = (of > 0).then(|| sent as f64 / of as f64);
///     progress(done).name(format!("Sending {sent} of {of}")).into()
/// }
/// # let _ = sending(2, 5);
/// ```
pub fn progress<M>(done: Option<f64>) -> Progress<M> {
    Progress {
        attrs: Attrs::default(),
        spec: ProgressSpec { done, ring: false },
    }
}

impl<M> Progress<M> {
    /// Drawn as a ring, where a bar has no room.
    pub fn ring(mut self) -> Self {
        self.spec.ring = true;
        self
    }
}

/// A sign of Windows' own set, by what it shows. Each is a glyph of the font Windows draws its
/// own signs with, so it is drawn in her text's colour, at any size, sharp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sign(pub(crate) char);

impl Sign {
    /// A plus: add.
    pub const ADD: Self = Self('\u{E710}');
    /// A cross: close, remove, put down.
    pub const CLOSE: Self = Self('\u{E711}');
    /// A tick: done, well.
    pub const DONE: Self = Self('\u{E73E}');
    /// A magnifying glass: find.
    pub const FIND: Self = Self('\u{E721}');
    /// Three dots: more.
    pub const MORE: Self = Self('\u{E712}');
    /// A pencil: change.
    pub const EDIT: Self = Self('\u{E70F}');
    /// A bin: delete.
    pub const DELETE: Self = Self('\u{E74D}');
    /// Two sheets: copy.
    pub const COPY: Self = Self('\u{E8C8}');
    /// A printer.
    pub const PRINT: Self = Self('\u{E749}');
    /// A disk: keep.
    pub const SAVE: Self = Self('\u{E74E}');
    /// An arrow turned back: undo.
    pub const UNDO: Self = Self('\u{E7A7}');
    /// A circling arrow: again, anew.
    pub const REFRESH: Self = Self('\u{E72C}');
    /// A cog: settings.
    pub const SETTINGS: Self = Self('\u{E713}');
    /// A person.
    pub const PERSON: Self = Self('\u{E77B}');
    /// A calendar.
    pub const CALENDAR: Self = Self('\u{E787}');
    /// A clock.
    pub const CLOCK: Self = Self('\u{E823}');
    /// A triangle with a mark: care.
    pub const WARNING: Self = Self('\u{E7BA}');
    /// A disc with a mark: wrong.
    pub const ERROR: Self = Self('\u{E783}');
    /// A disc with an i: for her to know.
    pub const INFO: Self = Self('\u{E946}');
    /// A bell: something waits.
    pub const BELL: Self = Self('\u{EA8F}');
    /// An arrow to the left: back.
    pub const BACK: Self = Self('\u{E72B}');
    /// An arrow to the right: on.
    pub const FORWARD: Self = Self('\u{E72A}');
    /// A point upwards.
    pub const UP: Self = Self('\u{E70E}');
    /// A point downwards.
    pub const DOWN: Self = Self('\u{E70D}');
    /// Three lines: the whole menu.
    pub const MENU: Self = Self('\u{E700}');
    /// A house: the start.
    pub const HOME: Self = Self('\u{E80F}');
    /// A folder.
    pub const FOLDER: Self = Self('\u{E8B7}');
    /// A sheet: a document.
    pub const DOCUMENT: Self = Self('\u{E8A5}');
    /// A paper clip: something attached.
    pub const ATTACH: Self = Self('\u{E723}');
    /// A paper dart: send.
    pub const SEND: Self = Self('\u{E724}');

    /// The sign at `glyph` of Windows' own font of signs, Segoe Fluent Icons, for one this type
    /// does not name.
    #[must_use]
    pub const fn glyph(glyph: char) -> Self {
        Self(glyph)
    }
}

/// What an [`Icon`] holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct IconSpec {
    pub(crate) sign: Sign,
    pub(crate) size: f64,
    pub(crate) paint: Option<Paint>,
}

/// A sign, as [`icon`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Icon<M> {
    attrs: Attrs<M>,
    spec: IconSpec,
}

impl<M> super::Element<M> for Icon<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Icon<M>> for View<M> {
    fn from(icon: Icon<M>) -> Self {
        Self {
            attrs: icon.attrs,
            ..Self::of(Kind::Icon(Box::new(icon.spec)))
        }
    }
}

/// A sign, 16 effective pixels high unless [`Icon::size`] says otherwise. A sign beside the
/// words it stands for says nothing more to a screen reader and is passed over; a sign that
/// stands alone is given a [name](super::Element::name), or the button that holds it is.
pub fn icon<M>(sign: Sign) -> Icon<M> {
    Icon {
        attrs: Attrs::default(),
        spec: IconSpec {
            sign,
            size: 16.0,
            paint: None,
        },
    }
}

impl<M> Icon<M> {
    /// How high the sign is, in effective pixels.
    pub fn size(mut self, size: f64) -> Self {
        self.spec.size = size;
        self
    }

    /// What the sign is drawn in, in place of her text's colour.
    pub fn paint(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.paint = Some(paint.into());
        self
    }
}

/// A line between two parts of one thing, as [`divider`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Divider<M> {
    attrs: Attrs<M>,
}

impl<M> super::Element<M> for Divider<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Divider<M>> for View<M> {
    fn from(divider: Divider<M>) -> Self {
        Self {
            attrs: divider.attrs,
            ..Self::of(Kind::Divider)
        }
    }
}

/// A line between two parts of one thing, in Windows' own colour for it: across a
/// [`column`](super::column), down a [`row`](super::row).
pub fn divider<M>() -> Divider<M> {
    Divider {
        attrs: Attrs::default(),
    }
}

/// How much something that needs saying matters, which decides its colour and its sign.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Severity {
    /// For her to know.
    #[default]
    Info,
    /// It went well.
    Success,
    /// It asks for care.
    Warning,
    /// It went wrong.
    Error,
}

/// What a [`Notice`] holds.
pub(crate) struct NoticeSpec<M> {
    pub(crate) severity: Severity,
    pub(crate) title: Box<str>,
    pub(crate) words: Box<str>,
    pub(crate) close: Option<Sends<M>>,
}

element! {
    /// Something that needs saying, as [`notice`] gives it.
    Notice<M>(NoticeSpec<M>) => Notice
}

/// Something that needs saying, across the place it concerns: a bar in the colour and with the
/// sign of how much it matters, which says so without colour too, with a `title` and the
/// `words` that say what happened and what she can do. A screen reader says it as it appears.
///
/// ```
/// use pamba_windows::view::{Severity, View, notice};
///
/// #[derive(Clone)]
/// enum Message {
///     Seen,
/// }
///
/// fn away(unsent: usize) -> Option<View<Message>> {
///     (unsent > 0).then(|| {
///         notice(
///             Severity::Warning,
///             "The office cannot be reached",
///             format!("{unsent} things wait to be sent, and will be when it answers."),
///         )
///         .on_close(Message::Seen)
///         .into()
///     })
/// }
/// # let _ = away(2);
/// ```
pub fn notice<M>(severity: Severity, title: impl AsRef<str>, words: impl AsRef<str>) -> Notice<M> {
    Notice {
        attrs: Attrs::default(),
        spec: NoticeSpec {
            severity,
            title: title.as_ref().into(),
            words: words.as_ref().into(),
            close: None,
        },
    }
}

impl<M> Notice<M> {
    /// The notice has a mark that puts it down, and the program is sent this when she presses
    /// it. With none, the notice stands until the program stops drawing it.
    pub fn on_close(mut self, message: impl Into<M>) -> Self
    where
        M: Clone + 'static,
    {
        let message = message.into();
        self.spec.close = Some(std::rc::Rc::new(move || message.clone()));
        self
    }
}

/// What an [`Expander`] holds.
pub(crate) struct ExpanderSpec<M> {
    pub(crate) header: View<M>,
    pub(crate) content: View<M>,
    pub(crate) open: bool,
    pub(crate) toggle: Option<SendsOf<bool, M>>,
}

element! {
    /// A part that opens beneath its heading, as [`expander`] gives it.
    Expander<M>(ExpanderSpec<M>) => Expander
}

/// A part that opens beneath its heading: `header` always stands, and `content` beneath it
/// while `open`. She opens and shuts it by pressing the heading, and the program is told
/// through [`on_toggle`](Expander::on_toggle) and keeps which it is.
pub fn expander<M>(
    header: impl Into<View<M>>,
    content: impl Into<View<M>>,
    open: bool,
) -> Expander<M> {
    Expander {
        attrs: Attrs::default(),
        spec: ExpanderSpec {
            header: header.into(),
            content: content.into(),
            open,
            toggle: None,
        },
    }
}

impl<M> Expander<M> {
    /// What the program is sent when she opens or shuts it: what `message` makes of whether it
    /// is then open.
    pub fn on_toggle(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.spec.toggle = Some(std::rc::Rc::new(message));
        self
    }
}

/// What a [`Picture`] holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PictureSpec {
    pub(crate) bytes: std::sync::Arc<[u8]>,
    pub(crate) words: Box<str>,
}

/// A picture from bytes, as [`picture`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Picture<M> {
    attrs: Attrs<M>,
    spec: PictureSpec,
}

impl<M> super::Element<M> for Picture<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Picture<M>> for View<M> {
    fn from(picture: Picture<M>) -> Self {
        Self {
            attrs: picture.attrs,
            ..Self::of(Kind::Picture(Box::new(picture.spec)))
        }
    }
}

/// The picture `bytes` hold: a PNG, a JPEG or a WebP, as they came, called `words` by a screen
/// reader, which say what the picture shows.
///
/// The bytes may have come from outside the program. They are read by decoders that hold no
/// unsafe code, in a child of the program that can reach nothing and is ended where it takes
/// too long or too much, so a picture made to do harm does none to the program. One that cannot
/// be read is drawn as its words.
pub fn picture<M>(bytes: std::sync::Arc<[u8]>, words: impl AsRef<str>) -> Picture<M> {
    Picture {
        attrs: Attrs::default(),
        spec: PictureSpec {
            bytes,
            words: words.as_ref().into(),
        },
    }
}

/// A count on a mark, as [`badge`] gives it.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Badge<M> {
    attrs: Attrs<M>,
    count: u32,
}

impl<M> super::Element<M> for Badge<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M> From<Badge<M>> for View<M> {
    fn from(badge: Badge<M>) -> Self {
        Self {
            attrs: badge.attrs,
            ..Self::of(Kind::Badge(badge.count))
        }
    }
}

/// How many things wait, as Windows' own small filled mark: stood at the corner of a sign with
/// [`layers`](super::layers). It says a number and nothing of what is counted, so the thing it
/// stands on is given a [name](super::Element::name) that says both.
pub fn badge<M>(count: u32) -> Badge<M> {
    Badge {
        attrs: Attrs::default(),
        count,
    }
}

/// What a [`Document`] holds.
pub(crate) struct DocumentSpec<M> {
    pub(crate) html: std::sync::Arc<[u8]>,
    pub(crate) shown: Option<SendsOf<Result<(), crate::Unshown>, M>>,
}

element! {
    /// A document shown as its author wrote it, as [`document`] gives it.
    Document<M>(DocumentSpec<M>) => Document
}

/// A document the program holds, shown as its author wrote it and able to do nothing: `html` is
/// a page of HTML with whatever styles it carries in itself. No script runs in it, it asks the
/// network for nothing, it goes nowhere, and nothing of the program is within its reach, so a
/// receipt, a letter or a report that came from outside is shown safely. It fills the room it
/// is given.
///
/// Give it a [name](super::Element::name) that says what it is, and an
/// [id](super::Element::id) where it is to be [printed](crate::print).
///
/// ```
/// use std::sync::Arc;
///
/// use pamba_windows::view::{Element as _, View, document};
///
/// #[derive(Debug, PartialEq, Eq, Hash)]
/// struct Receipt;
///
/// fn receipt(html: &Arc<[u8]>) -> View<()> {
///     document(Arc::clone(html)).name("Receipt").id(Receipt).into()
/// }
/// # let _ = receipt(&Arc::from(&b"<p>Paid</p>"[..]));
/// ```
///
/// It is loaded again only when its bytes change: a program that keeps the same `Arc` from one
/// drawing to the next is compared by the pointer alone.
pub fn document<M>(html: impl Into<std::sync::Arc<[u8]>>) -> Document<M> {
    Document {
        attrs: Attrs::default(),
        spec: DocumentSpec {
            html: html.into(),
            shown: None,
        },
    }
}

impl<M> Document<M> {
    /// What the program is sent once the document stands, or cannot: what `message` makes of
    /// which.
    pub fn on_shown(mut self, message: impl Fn(Result<(), crate::Unshown>) -> M + 'static) -> Self {
        self.spec.shown = Some(std::rc::Rc::new(message));
        self
    }
}
