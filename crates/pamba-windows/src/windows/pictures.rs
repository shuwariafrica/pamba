//! A picture whose bytes came from outside the program: shown in its row, and larger over the pane
//! that holds it.
//!
//! Its bytes are read by Pamba's own decoders, on a thread of their own, at the size the picture is
//! shown; Windows draws the pixels and reads none of the bytes. Nothing is written to disk.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::logic::{ConfinedFrames, Fit, Header, Picture, Undecoded};
use windows_reactor::{
    Border, Brush, Button, Callback, Component, ComponentContext, ElementRef, Grid, GridLength,
    Image, IntoUnitCallback, KeyEventInfo, Orientation, RoutedCallback, ScrollView,
    ScrollingContentOrientation, StackPanel, TextBlock, TextWrapping, ThemeBrush,
    VerticalAlignment, View, ViewContext, VirtualKey,
};

use crate::windows::clipboard::Copied;
use crate::windows::copies::copies;
use crate::windows::window_thread::WindowThread;
use crate::windows::xaml::pictures::{self as native, Told, Zoom};

/// A picture's bytes.
#[derive(Clone)]
struct Bytes(Arc<[u8]>);

impl PartialEq for Bytes {
    fn eq(&self, other: &Self) -> bool {
        // A drawing may hold the same picture in bytes of its own: read only where they are not
        // the very same ones.
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

/// The most a picture takes in its row unless the program says otherwise, in effective pixels.
const ROW_FIT: (f64, f64) = (240.0, 240.0);

thread_local! {
    /// The number of the next picture's tag.
    static NEXT: Cell<u64> = const { Cell::new(0) };
    /// What a decoding on another thread is delivered to, by its number, on the window's thread.
    static DECODINGS: RefCell<HashMap<u64, Callback<Result<Picture, Undecoded>>>> =
        RefCell::new(HashMap::new());
    /// What each moving picture playing on another thread shows its frames through, by its number,
    /// on the window's thread.
    static PLAYING: RefCell<HashMap<u64, Callback<Picture>>> = RefCell::new(HashMap::new());
    /// The tag of the picture in a row whose larger view stands, so that the keyboard goes back
    /// to it as the view closes.
    static OPENED_FROM: RefCell<Option<Rc<str>>> = const { RefCell::new(None) };
}

fn next() -> u64 {
    let number = NEXT.get();
    NEXT.set(number.wrapping_add(1));
    number
}

/// Decodes `bytes` to `fit` in a confined child, waited on from a thread of its own, and gives
/// `done` what came of it on the window's thread, where the window still stands.
fn decode(bytes: Arc<[u8]>, fit: Fit, done: Callback<Result<Picture, Undecoded>>) {
    let number = next();
    DECODINGS.with_borrow_mut(|decodings| decodings.insert(number, done));
    let window = WindowThread::current();
    let started = thread::Builder::new()
        .name("pamba-picture".to_owned())
        .spawn(move || {
            let decoded = Picture::decode_confined(&bytes, fit);
            let _ = window.run(move |_| {
                let done = DECODINGS.with_borrow_mut(|decodings| decodings.remove(&number));
                if let Some(done) = done {
                    done.call(decoded);
                }
            });
        });
    if started.is_err() {
        DECODINGS.with_borrow_mut(|decodings| decodings.remove(&number));
    }
}

/// Plays the moving picture `bytes` hold from a confined child kept while it plays, waited on from
/// a thread of its own: each frame after the first, which is shown already, is given to `shown` on
/// the window's thread once the frame before it has stood its time, and none is queued behind
/// another. Where the program has no room for the child, the picture stands still at its first
/// frame. Gives what stops it, ending its child: called as the view closes.
fn play(bytes: Arc<[u8]>, shown: Callback<Picture>) -> Box<dyn FnOnce()> {
    let number = next();
    PLAYING.with_borrow_mut(|playing| playing.insert(number, shown));
    let stopped = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stopped);
    let window = WindowThread::current();
    let started = thread::Builder::new()
        .name("pamba-moving-picture".to_owned())
        .spawn(move || {
            let Ok(frames) = ConfinedFrames::decode(&bytes, Fit::OWN) else {
                return;
            };
            for (index, frame) in frames.enumerate() {
                let Ok(frame) = frame else {
                    return;
                };
                if stopping.load(Ordering::Acquire) {
                    return;
                }
                let stands = frame.stands();
                if index > 0 {
                    let picture = frame.into_picture();
                    let given = window.run(move |_| {
                        let shown = PLAYING.with_borrow(|playing| playing.get(&number).cloned());
                        if let Some(shown) = shown {
                            shown.call(picture);
                        }
                    });
                    if given.is_err() {
                        return;
                    }
                }
                if !rested(&stopping, stands) {
                    return;
                }
            }
        });
    if started.is_err() {
        PLAYING.with_borrow_mut(|playing| playing.remove(&number));
    }
    Box::new(move || {
        stopped.store(true, Ordering::Release);
        PLAYING.with_borrow_mut(|playing| playing.remove(&number));
    })
}

/// Waits `time` unless `stopped` is set first; whether it was not.
fn rested(stopped: &AtomicBool, time: Duration) -> bool {
    let until = Instant::now() + time;
    loop {
        if stopped.load(Ordering::Acquire) {
            return false;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        thread::sleep(left.min(Duration::from_millis(50)));
    }
}

/// The size, in effective pixels, of a picture of `header` drawn within `fit` at `scale`: its
/// shape kept, never larger than its own pixels.
fn shown(header: &Header, (width, height): (f64, f64), scale: f64) -> (f64, f64) {
    let own = (
        f64::from(header.width()) / scale,
        f64::from(header.height()) / scale,
    );
    let share = (width / own.0).min(height / own.1).min(1.0);
    (own.0 * share, own.1 * share)
}

/// Whole pixels for `effective` effective pixels at `scale`, at least one.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a size on the screen, rounded, is a small whole number"
)]
fn pixels(effective: f64, scale: f64) -> u32 {
    (effective * scale).round().max(1.0) as u32
}

/// A picture in its row: a press named by the program's words, the picture within its fit.
///
/// ```no_run
/// use std::sync::Arc;
/// use pamba_windows::old::ui::{View, picture};
///
/// fn sent(bytes: &Arc<[u8]>) -> View {
///     picture(Arc::clone(bytes), "Photo from Amina, 12:04").into()
/// }
/// ```
pub struct ShownPicture {
    given: RowGiven,
}

#[derive(Clone, PartialEq)]
struct RowGiven {
    bytes: Bytes,
    words: Rc<str>,
    fit: (f64, f64),
    pressed: Option<Callback<()>>,
    undecoded: Option<Callback<Undecoded>>,
    menu: Option<native::Acts>,
    copy: Option<Copied>,
    /// Whether it is only looked at: no press, no menu, and no stop for the keyboard.
    still: bool,
}

/// The picture `bytes` hold, to be looked at.
pub(crate) fn still(bytes: Arc<[u8]>, words: impl Into<Rc<str>>) -> View {
    let mut shown = picture(bytes, words);
    shown.given.still = true;
    shown.into()
}

/// The picture `bytes` hold, in its row, named for a screen reader by `words`: what the program says
/// the picture is, such as who sent it and when.
#[must_use]
pub fn picture(bytes: Arc<[u8]>, words: impl Into<Rc<str>>) -> ShownPicture {
    ShownPicture {
        given: RowGiven {
            bytes: Bytes(bytes),
            words: words.into(),
            fit: ROW_FIT,
            pressed: None,
            undecoded: None,
            menu: None,
            copy: None,
            still: false,
        },
    }
}

impl ShownPicture {
    /// The most it takes, in effective pixels; 240 by 240 where not given.
    #[must_use]
    pub fn fit(mut self, width: f64, height: f64) -> Self {
        self.given.fit = (width, height);
        self
    }

    /// What her press on it tells: where the program opens its larger view.
    #[must_use]
    pub fn on_press(mut self, pressed: impl IntoUnitCallback) -> Self {
        self.given.pressed = Some(pressed.into_unit_callback());
        self
    }

    /// What is told where its bytes are not read; its words stand in its place then.
    #[must_use]
    pub fn on_undecoded(mut self, undecoded: Callback<Undecoded>) -> Self {
        self.given.undecoded = Some(undecoded);
        self
    }

    /// The menu its context press opens: each item's words, and what its press tells.
    #[must_use]
    pub fn menu(mut self, items: impl IntoIterator<Item = (Rc<str>, Callback<()>)>) -> Self {
        self.given.menu = Some(items.into_iter().collect());
        self
    }

    /// What Ctrl+C copies while the keyboard stands on it, such as
    /// [`Copied::protected_picture`].
    #[must_use]
    pub fn copies(mut self, copy: Copied) -> Self {
        self.given.copy = Some(copy);
        self
    }
}

impl fmt::Debug for ShownPicture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShownPicture")
            .field("words", &self.given.words)
            .field("fit", &self.given.fit)
            .finish_non_exhaustive()
    }
}

impl From<ShownPicture> for View {
    fn from(shown: ShownPicture) -> Self {
        let copy = shown.given.copy.clone();
        let row: View = Self::component::<Row>(shown.given);
        match copy {
            Some(copy) => copies(row, [copy]).into(),
            None => row,
        }
    }
}

/// What the row's picture is told.
enum RowMessage {
    Scale(f64),
    /// A decode ended, with the number of the ask it answers.
    Decoded(u64, Result<Picture, Undecoded>),
}

/// The picture in its row as drawn.
struct Row {
    tag: Rc<str>,
    image: ElementRef<Image>,
    header: Result<Header, Undecoded>,
    scale: Option<f64>,
    decoded: Option<Result<Rc<Picture>, Undecoded>>,
    /// The number of the decode last asked for; an answer to an earlier one is dropped.
    asked: u64,
    /// The bytes and the room the picture is decoded for.
    given: (Bytes, (f64, f64)),
}

impl Component for Row {
    type Input = RowGiven;
    type Message = RowMessage;

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        Self {
            tag: Rc::from(format!("pamba-windows-picture-{}", next())),
            image: ElementRef::new(),
            header: Header::read(&input.bytes.0),
            scale: None,
            decoded: None,
            asked: 0,
            given: (input.bytes.clone(), input.fit),
        }
    }

    // A program draws its rows again for every message it takes; the picture is decoded again only
    // where its bytes or the room it fits are other than the ones it was decoded for.
    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        if self.given.0 != input.bytes {
            self.header = Header::read(&input.bytes.0);
        } else if self.given.1 == input.fit {
            return;
        }
        self.given = (input.bytes.clone(), input.fit);
        self.decoded = None;
        self.asked = self.asked.wrapping_add(1);
    }

    fn update(&mut self, message: Self::Message, _context: &ComponentContext<'_, Self>) {
        match message {
            RowMessage::Scale(scale) => {
                if self
                    .scale
                    .is_some_and(|was| was.to_bits() != scale.to_bits())
                {
                    self.decoded = None;
                    self.asked = self.asked.wrapping_add(1);
                }
                self.scale = Some(scale);
            }
            RowMessage::Decoded(asked, decoded) => {
                if asked == self.asked {
                    self.decoded = Some(decoded.map(Rc::new));
                }
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let refused = match (&self.header, &self.decoded) {
            (Err(undecoded), _) | (_, Some(Err(undecoded))) => Some(undecoded.clone()),
            _ => None,
        };
        if let (Some(undecoded), Some(told)) = (refused.clone(), input.undecoded.clone()) {
            context.use_effect(
                "pamba-windows: a picture refused",
                undecoded.clone(),
                move || {
                    told.call(undecoded);
                    None
                },
            );
        }
        let image = self.image.clone();
        let scaled = context.callback(RowMessage::Scale);
        context.use_effect_guard("pamba-windows: a picture's scale", (), move || {
            image.observe_rasterization_scale(move |scale| scaled.call(scale))
        });
        if let (Ok(header), Some(scale), None) = (&self.header, self.scale, &self.decoded) {
            let size = shown(header, input.fit, scale);
            let fit = Fit::within(pixels(size.0, scale), pixels(size.1, scale));
            let asked = self.asked;
            let (bytes, done) = (
                Arc::clone(&input.bytes.0),
                context.callback(move |decoded| RowMessage::Decoded(asked, decoded)),
            );
            context.use_effect("pamba-windows: a picture decoded", asked, move || {
                decode(bytes, fit, done);
                None
            });
        }
        if let Some(Ok(picture)) = &self.decoded {
            let (image, picture) = (self.image.clone(), Rc::clone(picture));
            context.use_effect(
                "pamba-windows: a picture shown",
                Rc::as_ptr(&picture).cast::<u8>() as usize,
                move || {
                    if let Ok(source) = native::source(&picture) {
                        let _ = image.request_set_native_source(Some(source), |_| {});
                    }
                    None
                },
            );
        }
        if let Some(items) = input.menu.clone() {
            let tag = Rc::clone(&self.tag);
            context.use_effect(
                "pamba-windows: a picture's menu",
                Rc::as_ptr(&items).cast::<u8>() as usize,
                move || {
                    let forget = Rc::clone(&tag);
                    native::menu(&tag, items);
                    Some(Box::new(move || native::forget_menu(&forget)))
                },
            );
        }
        let words = || {
            TextBlock::new()
                .text(&*input.words)
                .text_wrapping(TextWrapping::Wrap)
        };
        let shown_picture: View = match (&self.header, refused) {
            (Ok(header), None) => {
                let (width, height) = shown(header, input.fit, self.scale.unwrap_or(1.0));
                // The picture stands from the start, so that the window's scale it is decoded at
                // can be read from it; until it is decoded the program's words stand over it, so
                // that a picture still coming is never an empty frame.
                let mut parts: Vec<View> = vec![
                    Image::new()
                        .width(width)
                        .height(height)
                        .element_ref(&self.image)
                        .into(),
                ];
                if !matches!(self.decoded, Some(Ok(_))) {
                    parts.push(
                        words()
                            .width(width)
                            .vertical_alignment(VerticalAlignment::Center)
                            .into(),
                    );
                }
                Grid::new().children(parts).into()
            }
            _ => words().into(),
        };
        if input.still {
            return shown_picture;
        }
        let tag = Rc::clone(&self.tag);
        let pressed = input.pressed.clone();
        Button::new()
            .content(shown_picture)
            .automation_id(&*self.tag)
            .automation_name(&*input.words)
            .on_click(move || {
                OPENED_FROM.with_borrow_mut(|opened| *opened = Some(Rc::clone(&tag)));
                if let Some(pressed) = &pressed {
                    pressed.call(());
                }
            })
            .into()
    }
}

/// A picture made larger over the pane that holds it: the program draws it in the pane's own cell,
/// over what the pane shows, while its larger view stands open.
///
/// It opens fitted to the pane, and zooms up to the picture's own size and no further: by
/// Ctrl+plus, Ctrl+minus and Ctrl+0, which fits it again, by Ctrl and the wheel, and by fingers. The
/// arrows, a drag of the mouse and a finger move a zoomed picture. Esc, its close press, or a press
/// outside the picture tell the program to close it, and the keyboard goes back to the picture in
/// its row once it has gone.
pub struct LargerPicture {
    given: LargerGiven,
}

#[derive(Clone, PartialEq)]
struct LargerGiven {
    bytes: Bytes,
    words: Rc<str>,
    close_words: Rc<str>,
    closed: Callback<()>,
    zoom_words: Words,
    acts: native::Acts,
    copy: Option<Copied>,
}

/// The words a zoom is said in, from its share of the picture's own size in hundredths.
#[derive(Clone)]
struct Words(Rc<dyn Fn(u32) -> String>);

impl PartialEq for Words {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The picture `bytes` hold, larger, named by `words`, with a press of `close_words` that tells
/// `closed`, as Esc and a press outside the picture do.
#[must_use]
pub fn larger_picture(
    bytes: Arc<[u8]>,
    words: impl Into<Rc<str>>,
    close_words: impl Into<Rc<str>>,
    closed: impl IntoUnitCallback,
) -> LargerPicture {
    LargerPicture {
        given: LargerGiven {
            bytes: Bytes(bytes),
            words: words.into(),
            close_words: close_words.into(),
            closed: closed.into_unit_callback(),
            zoom_words: Words(Rc::new(|share| format!("{share}%"))),
            acts: Rc::from([]),
            copy: None,
        },
    }
}

impl LargerPicture {
    /// The words a screen reader says as a change of the zoom ends, from its share of the picture's
    /// own size in hundredths; the share and a per cent sign where not given.
    #[must_use]
    pub fn zoom_words(mut self, words: impl Fn(u32) -> String + 'static) -> Self {
        self.given.zoom_words = Words(Rc::new(words));
        self
    }

    /// Presses beside the close press, such as "Save picture", each with its words and what it
    /// tells; the same are offered in the picture's menu.
    #[must_use]
    pub fn acts(mut self, acts: impl IntoIterator<Item = (Rc<str>, Callback<()>)>) -> Self {
        self.given.acts = acts.into_iter().collect();
        self
    }

    /// What Ctrl+C copies while the keyboard stands in it, such as
    /// [`Copied::protected_picture`].
    #[must_use]
    pub fn copies(mut self, copy: Copied) -> Self {
        self.given.copy = Some(copy);
        self
    }
}

impl fmt::Debug for LargerPicture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LargerPicture")
            .field("words", &self.given.words)
            .finish_non_exhaustive()
    }
}

impl From<LargerPicture> for View {
    fn from(larger: LargerPicture) -> Self {
        let copy = larger.given.copy.clone();
        let view: View = Self::component::<Larger>(larger.given);
        match copy {
            Some(copy) => copies(view, [copy]).into(),
            None => view,
        }
    }
}

/// What the larger view is told.
enum LargerMessage {
    Scale(f64),
    /// A decode ended, with the number of the ask it answers.
    Decoded(u64, Result<Picture, Undecoded>),
    /// A moving picture's next frame came due, with the number of the ask it plays.
    Frame(u64, Picture),
}

/// The larger view as drawn.
struct Larger {
    tag: Rc<str>,
    picture_tag: Rc<str>,
    /// The stop inside the view that the keyboard stands on while it is open.
    stop_tag: Rc<str>,
    image: ElementRef<Image>,
    header: Result<Header, Undecoded>,
    scale: Option<f64>,
    decoded: Option<Result<Rc<Picture>, Undecoded>>,
    /// The frame a moving picture shows now, past its first.
    frame: Option<Rc<Picture>>,
    /// The number of the decode last asked for; an answer to an earlier one is dropped.
    asked: u64,
    /// The bytes the picture is decoded from.
    bytes: Bytes,
    _gone: Gone,
}

/// The keyboard sent back to the picture the view was opened from, as the view goes.
struct Gone(Rc<str>);

impl Drop for Gone {
    fn drop(&mut self) {
        native::forget(&self.0);
        if let Some(from) = OPENED_FROM.with_borrow_mut(Option::take) {
            crate::windows::xaml::after_frame(move || crate::windows::xaml::focus_tagged(&from));
        }
    }
}

impl Component for Larger {
    type Input = LargerGiven;
    type Message = LargerMessage;

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = next();
        let tag: Rc<str> = Rc::from(format!("pamba-windows-larger-{number}"));
        Self {
            picture_tag: Rc::from(format!("pamba-windows-larger-picture-{number}")),
            stop_tag: Rc::from(format!("pamba-windows-larger-stop-{number}")),
            image: ElementRef::new(),
            header: Header::read(&input.bytes.0),
            scale: None,
            decoded: None,
            frame: None,
            asked: 0,
            bytes: input.bytes.clone(),
            _gone: Gone(Rc::clone(&tag)),
            tag,
        }
    }

    // Decoded again only for other bytes: a program draws the view again for every message it
    // takes, a zoom's announcement among them, and a picture decoded again is fitted again.
    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        if self.bytes == input.bytes {
            return;
        }
        self.bytes = input.bytes.clone();
        self.header = Header::read(&input.bytes.0);
        self.decoded = None;
        self.frame = None;
        self.asked = self.asked.wrapping_add(1);
    }

    fn update(&mut self, message: Self::Message, _context: &ComponentContext<'_, Self>) {
        match message {
            LargerMessage::Scale(scale) => self.scale = Some(scale),
            LargerMessage::Decoded(asked, decoded) => {
                if asked == self.asked {
                    self.decoded = Some(decoded.map(Rc::new));
                }
            }
            LargerMessage::Frame(asked, frame) => {
                if asked == self.asked {
                    self.frame = Some(Rc::new(frame));
                }
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let image = self.image.clone();
        let scaled = context.callback(LargerMessage::Scale);
        context.use_effect_guard("pamba-windows: a larger picture's scale", (), move || {
            image.observe_rasterization_scale(move |scale| scaled.call(scale))
        });
        let own = match (&self.header, self.scale) {
            (Ok(header), Some(scale)) => Some((
                f64::from(header.width()) / scale,
                f64::from(header.height()) / scale,
            )),
            _ => None,
        };
        if let (Some(_), None) = (own, &self.decoded) {
            let asked = self.asked;
            let (bytes, done) = (
                Arc::clone(&input.bytes.0),
                context.callback(move |decoded| LargerMessage::Decoded(asked, decoded)),
            );
            context.use_effect(
                "pamba-windows: a larger picture decoded",
                asked,
                move || {
                    decode(bytes, Fit::OWN, done);
                    None
                },
            );
        }
        if let (Some(Ok(picture)), Some(size)) = (&self.decoded, own) {
            let (image, picture) = (self.image.clone(), Rc::clone(picture));
            let (tag, picture_tag) = (Rc::clone(&self.tag), Rc::clone(&self.picture_tag));
            let stop = Rc::clone(&self.stop_tag);
            let words = input.zoom_words.clone();
            let closed = input.closed.clone();
            context.use_effect(
                "pamba-windows: a larger picture shown",
                Rc::as_ptr(&picture).cast::<u8>() as usize,
                move || {
                    if let Ok(source) = native::source(&picture) {
                        let _ = image.request_set_native_source(Some(source), |_| {});
                    }
                    crate::windows::xaml::after_frame(move || {
                        native::hear(
                            &tag,
                            picture_tag,
                            size,
                            Told {
                                zoomed: Callback::new(move |share| {
                                    crate::windows::announce(&(words.0)(share));
                                }),
                                outside: closed,
                            },
                        );
                        // Her keys zoom and move the picture from where she opened it.
                        crate::windows::xaml::focus_tagged(&stop);
                    });
                    None
                },
            );
        }
        self.played(input, context);
        let menu = input.acts.clone();
        if !menu.is_empty() {
            let tag = Rc::clone(&self.tag);
            context.use_effect(
                "pamba-windows: a larger picture's menu",
                Rc::as_ptr(&menu).cast::<u8>() as usize,
                move || {
                    let forget = Rc::clone(&tag);
                    native::menu(&tag, menu);
                    Some(Box::new(move || native::forget_menu(&forget)))
                },
            );
        }
        let picture = self.picture(input, own);
        let bar = bar(input);
        let tag = Rc::clone(&self.tag);
        let closed = input.closed.clone();
        let keys = RoutedCallback::new(move |key: KeyEventInfo| key_pressed(&tag, &closed, &key));
        // Only a border hears a key before its children do and stands as a stop of its own: the
        // outer one hears the layer's keys, and the inner one holds the keyboard inside the view,
        // whose arrows then move the picture.
        let layer = Grid::new()
            .rows([GridLength::Auto, GridLength::Star(1.0)])
            .background(Brush::Theme(ThemeBrush::SolidBackground))
            .children([
                bar.into(),
                ScrollView::new()
                    .automation_id(&*self.tag)
                    .content_orientation(ScrollingContentOrientation::Both)
                    .grid_row(1)
                    .content(
                        Border::new()
                            .automation_id(&*self.stop_tag)
                            .is_tab_stop(true)
                            .automation_name(&*input.words)
                            .content(picture),
                    )
                    .into(),
            ]);
        Border::new()
            .on_preview_key_down(keys)
            .content(layer)
            .into()
    }
}

impl Larger {
    /// A moving picture played once its first frame is shown, while Windows' animation effects
    /// are on, and each frame it gives shown as it comes.
    fn played(&self, input: &LargerGiven, context: &mut ViewContext<Self>) {
        let moving = self.header.as_ref().is_ok_and(Header::moving);
        if let (true, Some(Ok(_))) = (moving, &self.decoded) {
            let asked = self.asked;
            let (bytes, shown) = (
                Arc::clone(&input.bytes.0),
                context.callback(move |frame| LargerMessage::Frame(asked, frame)),
            );
            context.use_effect("pamba-windows: a moving picture played", asked, move || {
                crate::windows::motion::shown().then(|| play(bytes, shown))
            });
        }
        if let Some(frame) = &self.frame {
            let (image, frame) = (self.image.clone(), Rc::clone(frame));
            context.use_effect(
                "pamba-windows: a moving picture's frame",
                Rc::as_ptr(&frame).cast::<u8>() as usize,
                move || {
                    if let Ok(source) = native::source(&frame) {
                        let _ = image.request_set_native_source(Some(source), |_| {});
                    }
                    None
                },
            );
        }
    }

    /// The picture at its own size once that is known, or the words that stand for it where it
    /// cannot be read.
    fn picture(&self, input: &LargerGiven, own: Option<(f64, f64)>) -> View {
        match (own, &self.header) {
            (_, Err(_)) => TextBlock::new().text(&*input.words).into(),
            (Some((width, height)), Ok(_)) => Image::new()
                .width(width)
                .height(height)
                .automation_id(&*self.picture_tag)
                .automation_name(&*input.words)
                .element_ref(&self.image)
                .into(),
            (None, Ok(_)) => Image::new().element_ref(&self.image).into(),
        }
    }
}

/// The larger view's row of presses: the program's acts, then its close press.
fn bar(input: &LargerGiven) -> StackPanel {
    let closed = input.closed.clone();
    let close = Button::new()
        .content(TextBlock::new().text(&*input.close_words))
        .on_click(move || closed.call(()));
    let acts = input.acts.iter().map(|(words, told)| {
        let told = told.clone();
        View::from(
            Button::new()
                .content(TextBlock::new().text(&**words))
                .on_click(move || told.call(())),
        )
    });
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children(acts.chain([close.into()]).collect::<Vec<_>>())
}

/// Windows' codes for the keys the larger view takes.
const ESCAPE: u32 = 0x1B;
const PLUS: [u32; 2] = [0xBB, 0x6B];
const MINUS: [u32; 2] = [0xBD, 0x6D];
const NOUGHT: [u32; 2] = [0x30, 0x60];

/// A key struck in the larger view tagged `tag`: Esc closes it; Ctrl+plus, Ctrl+minus and Ctrl+0
/// zoom it. Whether the key was taken.
fn key_pressed(tag: &str, closed: &Callback<()>, key: &KeyEventInfo) -> bool {
    let VirtualKey(code) = key.key;
    let control = key
        .modifiers
        .contains(windows_reactor::InputModifiers::CONTROL);
    let step = match (control, code) {
        (false, ESCAPE) => {
            closed.call(());
            return true;
        }
        (true, code) if PLUS.contains(&code) => Zoom::In,
        (true, code) if MINUS.contains(&code) => Zoom::Out,
        (true, code) if NOUGHT.contains(&code) => Zoom::Fit,
        _ => return false,
    };
    native::zoom(tag, step);
    true
}
