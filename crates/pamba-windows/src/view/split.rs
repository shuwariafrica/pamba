//! Two things side by side with an edge she moves.

use std::ops::RangeInclusive;
use std::rc::Rc;

use super::{
    Align, AttrSet, Attrs, Drag, Element, KeyboardKey, SendsOf, Shortcut, Surface, ThemeColor,
    Track, View, button, grid, surface,
};

/// How wide the edge between the two is to a pointer and a finger, in effective pixels. The line
/// drawn in it is one pixel.
const EDGE: f64 = 8.0;
/// How far one press of an arrow moves the edge, in effective pixels.
const NUDGE: f64 = 16.0;

/// Two things side by side with an edge she moves, as [`split`] gives them.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Split<M> {
    attrs: Attrs<M>,
    first: View<M>,
    second: View<M>,
    size: f64,
    least: f64,
    most: f64,
    down: bool,
    resize: Option<SendsOf<f64, M>>,
}

/// `first` and `second` side by side, with an edge between them that she moves: by a pointer,
/// a pen or a finger, and by the arrows where the keyboard stands on the edge. `first` is as
/// wide as [`size`](Split::size) says and `second` takes the rest.
///
/// The program keeps how wide the first is: it is sent the width her hand makes through
/// [`on_resize`](Split::on_resize), keeps it in its state and gives it back, and so the edge
/// stands where she left it for as long as the program remembers. The name a split is
/// [given](Element::name) is its edge's, which a screen reader says: "Width of the list".
///
/// ```
/// use pamba_windows::view::{Element as _, View, split, text};
///
/// #[derive(Clone)]
/// enum Message {
///     ListWidth(f64),
/// }
///
/// fn clients(list_width: f64) -> View<Message> {
///     split(text("Everybody"), text("Asha Mwangi"))
///         .size(list_width)
///         .limits(160.0..=480.0)
///         .on_resize(Message::ListWidth)
///         .name("Width of the list")
///         .into()
/// }
/// # let _ = clients(280.0);
/// ```
pub fn split<M>(first: impl Into<View<M>>, second: impl Into<View<M>>) -> Split<M> {
    Split {
        attrs: Attrs::default(),
        first: first.into(),
        second: second.into(),
        size: 280.0,
        least: 80.0,
        most: f64::INFINITY,
        down: false,
        resize: None,
    }
}

impl<M> Split<M> {
    /// How wide the first is, in effective pixels, or how high where the two stand one above
    /// the other. It is 280 unless this says otherwise.
    pub fn size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    /// The least and the most the first may be made by her hand.
    pub fn limits(mut self, sizes: RangeInclusive<f64>) -> Self {
        self.least = *sizes.start();
        self.most = *sizes.end();
        self
    }

    /// The two stand one above the other, and the edge between them moves up and down.
    pub fn down(mut self) -> Self {
        self.down = true;
        self
    }

    /// She may move the edge, and the program is sent what `message` makes of the size the
    /// first then has. With none, the edge is a line and cannot be moved.
    pub fn on_resize(mut self, message: impl Fn(f64) -> M + 'static) -> Self {
        self.resize = Some(Rc::new(message));
        self
    }
}

impl<M> Element<M> for Split<M> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

/// A size her hand asks for, held within the least and the most.
fn held(size: f64, least: f64, most: f64) -> f64 {
    let least = if least.is_finite() {
        least.max(0.0)
    } else {
        0.0
    };
    let most = if most.is_nan() {
        f64::INFINITY
    } else {
        most.max(least)
    };
    if size.is_finite() {
        size.clamp(least, most)
    } else {
        least
    }
}

impl<M: 'static> From<Split<M>> for View<M> {
    fn from(split: Split<M>) -> Self {
        let Split {
            attrs,
            first,
            second,
            size,
            least,
            most,
            down,
            resize,
        } = split;
        let size = held(size, least, most);
        let mut said = attrs.0.map_or_else(AttrSet::default, |said| *said);
        // The name a split is given is its edge's: the two it holds have their own.
        let (name, description) = (said.name.take(), said.description.take());
        let line = surface(Surface::new().ground(ThemeColor::Divider), View::empty());
        let line = if down {
            line.height(1.0).align_y(Align::Center)
        } else {
            line.width(1.0).align_x(Align::Center)
        };
        let mut edge: View<M> = button(line).bare().into();
        // The edge takes a press anywhere in its room, along the whole of the two it parts.
        let mut of_edge = AttrSet {
            name,
            description,
            align_x: Some(Align::Fill),
            align_y: Some(Align::Fill),
            ..AttrSet::default()
        };
        if let Some(resize) = resize {
            // The size as she took hold is the one this drawing holds: a drag is told to what
            // listened when it began, so each move is reckoned from where the edge then stood.
            let moved = Rc::clone(&resize);
            of_edge.drag = Some(Rc::new(move |drag: Drag| {
                let by = if down { drag.by.1 } else { drag.by.0 };
                moved(held(size + by, least, most))
            }));
            let (back, on) = if down {
                (KeyboardKey::Up, KeyboardKey::Down)
            } else {
                (KeyboardKey::Left, KeyboardKey::Right)
            };
            for (key, by) in [(back, -NUDGE), (on, NUDGE)] {
                let nudged = Rc::clone(&resize);
                of_edge.keys.push((
                    Shortcut::key(key),
                    Rc::new(move || nudged(held(size + by, least, most))),
                ));
            }
        }
        edge.attrs = Attrs(Some(Box::new(of_edge)));
        let (tracks, whole) = (
            [Track::Fixed(size), Track::Fixed(EDGE), Track::Fill(1.0)],
            [Track::Fill(1.0)],
        );
        let laid = if down {
            grid(whole, (first, edge, second)).rows(tracks)
        } else {
            grid(tracks, (first, edge, second)).rows(whole)
        };
        let mut made: Self = laid.spacing(0.0, 0.0).into();
        made.attrs = Attrs(Some(Box::new(said)));
        made
    }
}
