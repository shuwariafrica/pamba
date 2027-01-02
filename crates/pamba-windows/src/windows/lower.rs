//! A view made the engine's: each kind of [`View`] turned into the declaration the engine draws,
//! with what a person does to it sent on as the program's messages.
//!
//! This is the one place that knows both vocabularies. A kind added to `view` is added here, and
//! the compiler says so: every match on [`Kind`] is whole.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use windows_reactor::{
    Border, Brush, Callback, Color as EngineColor, CornerRadius, Element, ElementKind, FontIcon,
    FontWeight, Grid, GridLength, HorizontalAlignment, KeyEventInfo, KeyedView, MenuExt as _,
    PasswordBox, RoutedCallback, ScrollBarVisibility, SettingExt as _, TextAlignment, TextBlock,
    TextBox, TextTrimming, TextWrapping, ThemeBrush, Thickness, TooltipExt as _, VerticalAlignment,
    View as Engine, VirtualKey,
};

use crate::view::{
    Align, AttrSet, Color, Edges, Key, KeyValue, Kind, Live, Paint, Place, ThemeColor, Track, View,
    Weight,
};
use crate::windows::appearance::{Appearance, FillColor};
use crate::windows::drawn::moved::{Moved, Perspective};
use crate::windows::named::{Nameable, named_at};
use crate::windows::native::{Hidden, Padded};

thread_local! {
    /// How Windows draws now, as the window was last told: what a colour of its theme is
    /// resolved by.
    static APPEARANCE: Cell<Appearance> = const { Cell::new(Appearance::Light) };
}

/// What does her Enter in a field, given the control the keyboard came to.
type Entered = Rc<dyn Fn(Option<crate::windows::xaml::Control>)>;

thread_local! {
    /// What Enter means in each field the latest drawing gave an id and a press of its own, by
    /// that id: what the window does with an Enter she struck before the keyboard had come to
    /// the field.
    static ENTERED: std::cell::RefCell<std::collections::HashMap<crate::view::Id, Entered>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// Whether the program asked for every corner to be drawn square.
    static PLAIN: Cell<bool> = const { Cell::new(false) };
}

/// From now corners are drawn square, or as Windows draws them: what the program said with
/// `App::square_corners`.
pub(crate) fn draw_plainly(square: bool) {
    PLAIN.set(square);
}

/// Whether corners are drawn square, because the program asked.
///
/// Where Windows draws with no graphics card it keeps a picture of its own for every thing
/// drawn with round corners: measured on such a machine, three hundred buttons held 158 MB
/// with round corners and 45 MB with square ones, and three hundred surfaces 116 MB against
/// 33 MB.
pub(crate) fn plain() -> bool {
    PLAIN.get()
}

/// A drawing begins: what the one before said of its fields is forgotten.
pub(crate) fn begins() {
    crate::windows::motion::drawing();
    TABLES.set(0);
    ENTERED.with_borrow_mut(std::collections::HashMap::clear);
}

/// What Enter does in the field the latest drawing calls `id`, where it does anything.
pub(crate) fn entered_at(id: &crate::view::Id) -> Option<Entered> {
    ENTERED.with_borrow(|entered| entered.get(id).cloned())
}

/// From now a drawing resolves the theme's colours for `appearance`.
pub(crate) fn appears(appearance: Appearance) {
    APPEARANCE.set(appearance);
}

/// How Windows draws now, as a drawing resolves the theme's colours.
pub(crate) fn appearance() -> Appearance {
    APPEARANCE.get()
}

/// Where the messages of what is being lowered go.
pub(crate) struct Lowering<M> {
    /// Takes the message of a control whose every activation counts.
    did: Rc<dyn Fn(M)>,
    /// Takes the message of a press: what she types after it is kept for the place its step asks
    /// the keyboard to.
    pressed: Rc<dyn Fn(M)>,
    /// Takes the message of her Enter in a field, struck before the keyboard had come there.
    entered: Rc<dyn Fn(M, Option<crate::windows::xaml::Control>)>,
}

impl<M> Clone for Lowering<M> {
    fn clone(&self) -> Self {
        Self {
            did: Rc::clone(&self.did),
            pressed: Rc::clone(&self.pressed),
            entered: Rc::clone(&self.entered),
        }
    }
}

impl<M: 'static> Lowering<M> {
    pub(crate) fn new(messages: &crate::windows::host::Messages<M>) -> Self {
        Self {
            did: messages.did(),
            pressed: messages.pressed(),
            entered: messages.entered(),
        }
    }

    /// What takes the message of a press.
    pub(crate) fn presses(&self) -> Rc<dyn Fn(M)> {
        Rc::clone(&self.pressed)
    }

    /// Where a part's messages go: to where the whole's do, each as `wrap` makes of it.
    pub(crate) fn part<N: 'static>(&self, wrap: impl Fn(N) -> M + 'static) -> Lowering<N> {
        let wrap = Rc::new(wrap);
        let (did, pressed, entered) = (
            Rc::clone(&self.did),
            Rc::clone(&self.pressed),
            Rc::clone(&self.entered),
        );
        let (for_did, for_pressed, for_entered) = (Rc::clone(&wrap), Rc::clone(&wrap), wrap);
        Lowering {
            did: Rc::new(move |message| did(for_did(message))),
            pressed: Rc::new(move |message| pressed(for_pressed(message))),
            entered: Rc::new(move |message, control| entered(for_entered(message), control)),
        }
    }
}

fn thickness(edges: Edges) -> Thickness {
    Thickness::new(edges.left, edges.top, edges.right, edges.bottom)
}

const fn colour(color: Color) -> EngineColor {
    EngineColor::argb(color.alpha, color.red, color.green, color.blue)
}

/// `paint` as the engine draws it, a colour of the theme resolved for how Windows draws now.
pub(crate) fn brush(paint: &Paint) -> Brush {
    let fill = |fill| APPEARANCE.get().brush(fill);
    match paint {
        Paint::Color(color) => Brush::Solid(colour(*color)),
        Paint::Colors { light, dark } => Brush::Solid(colour(if APPEARANCE.get().dark_ground() {
            *dark
        } else {
            *light
        })),
        // What cannot be drawn in colours that run takes the first of them.
        Paint::Gradient(gradient) => Brush::Solid(
            gradient
                .stops
                .first()
                .map_or(EngineColor::transparent(), |(_, first)| colour(*first)),
        ),
        // What the program states for a key of the theme stands in Windows' place.
        Paint::Theme(theme)
            if let Some(own) = crate::windows::own::colour(theme.key(), APPEARANCE.get()) =>
        {
            Brush::Solid(own)
        }
        Paint::Theme(theme) => match theme {
            ThemeColor::Text => ThemeBrush::PrimaryText.into(),
            ThemeColor::TextSecondary => fill(FillColor::TextSecondary),
            ThemeColor::TextTertiary => fill(FillColor::TextTertiary),
            ThemeColor::TextDisabled => fill(FillColor::TextDisabled),
            // Windows' own brush for it is the window's ground under a contrast theme.
            ThemeColor::Accent => APPEARANCE.get().accent().fill,
            ThemeColor::OnAccent => APPEARANCE.get().accent().words,
            ThemeColor::AccentText => ThemeBrush::AccentText.into(),
            ThemeColor::Ground => ThemeBrush::SolidBackground.into(),
            ThemeColor::GroundSecondary => fill(FillColor::SolidBackgroundSecondary),
            ThemeColor::Card => ThemeBrush::CardBackground.into(),
            ThemeColor::CardEdge => ThemeBrush::CardStroke.into(),
            ThemeColor::Divider => fill(FillColor::DividerStroke),
            ThemeColor::Success => fill(FillColor::SystemSuccess),
            ThemeColor::SuccessGround => fill(FillColor::SystemSuccessBackground),
            ThemeColor::Caution => fill(FillColor::SystemCaution),
            ThemeColor::CautionGround => fill(FillColor::SystemCautionBackground),
            ThemeColor::Critical => ThemeBrush::SystemCritical.into(),
            ThemeColor::CriticalGround => ThemeBrush::SystemCriticalBackground.into(),
            ThemeColor::Neutral => fill(FillColor::SystemNeutral),
            ThemeColor::NeutralGround => fill(FillColor::SystemNeutralBackground),
        },
    }
}

const fn across(align: Align) -> HorizontalAlignment {
    match align {
        Align::Start => HorizontalAlignment::Left,
        Align::Center => HorizontalAlignment::Center,
        Align::End => HorizontalAlignment::Right,
        Align::Fill => HorizontalAlignment::Stretch,
    }
}

const fn down(align: Align) -> VerticalAlignment {
    match align {
        Align::Start => VerticalAlignment::Top,
        Align::Center => VerticalAlignment::Center,
        Align::End => VerticalAlignment::Bottom,
        Align::Fill => VerticalAlignment::Stretch,
    }
}

const fn weight(weight: Weight) -> FontWeight {
    match weight {
        Weight::Light => FontWeight::LIGHT,
        Weight::Regular => FontWeight::NORMAL,
        Weight::Semibold => FontWeight::SEMI_BOLD,
        Weight::Bold => FontWeight::BOLD,
    }
}

/// Where a parent stands a child, said after the child is lowered.
#[derive(Clone, Copy, Default)]
struct Stood {
    row: Option<i32>,
    column: Option<i32>,
    rows: Option<i32>,
    columns: Option<i32>,
    /// Where the child stands across and down unless it says for itself.
    across: Option<Align>,
    down: Option<Align>,
    /// Whether what holds the child lays its children beside one another.
    beside: bool,
    /// How far forward the child is painted among its neighbours: what stands higher above its
    /// page stands over them, and its shadow falls on them.
    forward: i32,
}

/// What every view takes, written to the element `engine` declares.
fn common<M: 'static>(
    engine: Engine,
    attrs: Option<&AttrSet<M>>,
    stood: Stood,
    lowering: &Lowering<M>,
    press: Option<crate::view::Sends<M>>,
) -> Engine {
    let none = AttrSet::default();
    let said = attrs.unwrap_or(&none);
    tell_wrong(&said.wrong);
    let wants = said.align_x.or(stood.across);
    // A view with a most it may be wide fills its room up to that, from the side it stands at.
    // Windows has no such place: it stands what stretches in the middle, and what stands at a
    // side only as wide as it needs. So such a view is stood in a column of its own that fills
    // up to its most. But in a row, what does not grow has a track as wide as it needs: nothing is
    // there to fill, and Windows measures it with no end to its room, so that words in such a
    // column would take all they ask and be written over what stands beside them. There the view
    // keeps to its most itself.
    let most = said.max_width.filter(|_| said.width.is_none());
    let as_needed = stood.beside && said.grow.is_none();
    let capped = match (most.filter(|_| !as_needed), wants) {
        (Some(most), None | Some(Align::Start)) => Some((most, false)),
        (Some(most), Some(Align::End)) => Some((most, true)),
        _ => None,
    };
    // Windows stands a thing of a stated size in the middle of a larger room. A program that
    // states a size and no place means the start, where every other thing there stands.
    let align_x = match capped {
        Some(_) => None,
        None => wants.or(said.width.or(most).map(|_| Align::Start)),
    };
    let shortened = said.height.is_some() || said.max_height.is_some();
    let align_y = said
        .align_y
        .or(stood.down)
        .or(shortened.then_some(Align::Start));
    let nothing = attrs.is_none()
        && stood.forward == 0
        && align_x.is_none()
        && align_y.is_none()
        && stood.row.is_none()
        && stood.column.is_none()
        && stood.rows.is_none()
        && stood.columns.is_none();
    if nothing {
        return engine;
    }
    let engine = engine.common(|element| own(element, said, capped.is_some(), align_x));
    let engine = match &said.tooltip {
        Some(words) => engine.tooltip(words),
        None => engine,
    };
    let engine = if said.transform.is_some() || said.motion.is_some() {
        engine.setting(Moved {
            transform: said.transform.unwrap_or_default(),
            motion: said.motion,
        })
    } else if said.key.is_some() {
        // A view told from its neighbours by a key is seen to go where a drawing moves it,
        // with nothing said: the window knows that it moved, and from where.
        engine.setting(crate::windows::drawn::moved::Travelling)
    } else {
        engine
    };
    let engine = match said.perspective {
        Some(eye) => engine.setting(Perspective { eye }),
        None => engine,
    };
    // What a key tells apart is marked as that thing, so that a press which began on it is
    // never given to another that came to stand in its place.
    let engine = match &said.key {
        Some(key) => engine.setting(crate::windows::xaml::things::Thing::of(key)),
        None => engine,
    };
    let engine = by_hand(engine, said, lowering, press);
    let engine = match capped {
        Some((most, false)) => Grid::new()
            .columns([GridLength::Star(1.0).max(most)])
            .children([engine])
            .into(),
        Some((most, true)) => Grid::new()
            .columns([GridLength::STAR, GridLength::Star(1.0e6).max(most)])
            .children([engine.common(|element| element.grid_column(1))])
            .into(),
        None => engine,
    };
    // Where it stands in what holds it is said of the outermost element it is drawn as.
    let engine = engine.common(|element| held(element, said.margin, align_y, stood));
    if said.hidden {
        engine.setting(Hidden)
    } else {
        engine
    }
}

/// What a length that is none is told as given to: the vocabulary's own refusal, apart from
/// what Windows refuses of an element.
pub(crate) const A_VIEW: &str = "view";

thread_local! {
    /// The places in the program's source whose wrong length the window's log was told of:
    /// each is told once while the window stands, and not at every drawing.
    static TOLD_WRONG: std::cell::RefCell<HashSet<(&'static str, u32, u32)>> =
        std::cell::RefCell::new(HashSet::new());
}

/// Tells the window's log of each length said of a view that is none, once for each place it
/// was said at.
fn tell_wrong(wrong: &[crate::view::Wrong]) {
    for wrong in wrong {
        let place = (wrong.at.file(), wrong.at.line(), wrong.at.column());
        if TOLD_WRONG.with_borrow_mut(|told| told.insert(place)) {
            crate::windows::told::now(crate::windows::Told::Slip(crate::logic::Slip::Refused(
                crate::logic::Refused {
                    element: A_VIEW.to_owned(),
                    property: wrong.what.to_owned(),
                    value: wrong.value.to_string(),
                    why: "it is below nought or no number".to_owned(),
                    at: wrong.at.to_string(),
                },
            )));
        }
    }
}

/// What her hand does with a view, asked of its element: moving it, carrying it onto another,
/// taking what is carried onto it, and the keys it answers.
fn by_hand<M: 'static>(
    engine: Engine,
    said: &AttrSet<M>,
    lowering: &Lowering<M>,
    press: Option<crate::view::Sends<M>>,
) -> Engine {
    let engine = if said.drag.is_some() || said.carried.is_some() {
        let told: crate::windows::dragged::Drags = match &said.drag {
            Some(drag) => {
                let (drag, did) = (Rc::clone(drag), Rc::clone(&lowering.did));
                Rc::new(move |moved| did(drag(moved)))
            }
            None => Rc::new(|_| {}),
        };
        let press = press.map(|press| -> Rc<dyn Fn()> {
            let pressed = Rc::clone(&lowering.pressed);
            Rc::new(move || pressed(press()))
        });
        engine.setting(crate::windows::dragged::Dragged {
            told,
            press,
            carried: said.carried.clone(),
        })
    } else {
        engine
    };
    let engine = match &said.focus_in {
        Some(comes) => {
            let (comes, did) = (Rc::clone(comes), Rc::clone(&lowering.did));
            engine.setting(crate::windows::entered::Entered(Rc::new(move || {
                did(comes());
            })))
        }
        None => engine,
    };
    let engine = match &said.sized {
        Some(sized) => {
            let (sized, did) = (Rc::clone(sized), Rc::clone(&lowering.did));
            engine.setting(crate::windows::sized::DrawnAt(Rc::new(move |size| {
                did(sized(size));
            })))
        }
        None => engine,
    };
    let engine = if said.walked {
        engine.setting(crate::windows::walked::Walked)
    } else {
        engine
    };
    let engine = match &said.pointed {
        Some(pointed) => {
            let (pointed, did) = (Rc::clone(pointed), Rc::clone(&lowering.did));
            engine.setting(crate::windows::pointed::Pointed(Rc::new(move |over| {
                did(pointed(over));
            })))
        }
        None => engine,
    };
    let engine = match &said.accepts {
        Some(accepts) => engine.setting(accepting(accepts, lowering, false)),
        None => engine,
    };
    let engine = if said.files.is_some() || said.words_in.is_some() {
        let files = said.files.clone().map(|files| -> Rc<dyn Fn(Vec<_>)> {
            let did = Rc::clone(&lowering.did);
            Rc::new(move |paths| did(files(paths)))
        });
        let words = said.words_in.clone().map(|words| -> Rc<dyn Fn(String)> {
            let did = Rc::clone(&lowering.did);
            Rc::new(move |given| did(words(given)))
        });
        crate::windows::outside::taking(engine, files, words)
    } else {
        engine
    };
    if said.keys.is_empty() {
        engine
    } else {
        let answers: Vec<(crate::view::Shortcut, Rc<dyn Fn()>)> = said
            .keys
            .iter()
            .map(|(shortcut, sends)| {
                let (sends, pressed) = (Rc::clone(sends), Rc::clone(&lowering.pressed));
                let answer: Rc<dyn Fn()> = Rc::new(move || pressed(sends()));
                (*shortcut, answer)
            })
            .collect();
        engine.setting(crate::windows::struck::Struck(answers.into()))
    }
}

/// What a view that takes what she carries onto it asks of its element. `plan` says that the
/// element is a plan's own, which is told a place in its units.
fn accepting<M: 'static>(
    accepts: &crate::view::Accepts<M>,
    lowering: &Lowering<M>,
    plan: bool,
) -> crate::windows::accepting::Accepting {
    let (accepts, did) = (Rc::clone(accepts), Rc::clone(&lowering.did));
    crate::windows::accepting::Accepting {
        takes: Rc::new(
            move |carried: &dyn std::any::Any, landed: crate::view::Landed| {
                let answer = accepts(carried, landed);
                // The thing is none of this view's business.
                if answer.message.is_none() && !answer.refused {
                    return None;
                }
                let did = Rc::clone(&did);
                Some(crate::windows::accepting::Offered {
                    does: answer
                        .message
                        .map(|message| -> Box<dyn FnOnce()> { Box::new(move || did(message)) }),
                    stands: answer.stands,
                    says: answer.says,
                    refused: answer.refused,
                })
            },
        ),
        plan,
    }
}

/// What a view says of itself, written to its own element. `capped` says that its greatest
/// width is held by a column around it and not by itself.
fn own<M>(
    mut element: windows_reactor::Common,
    said: &AttrSet<M>,
    capped: bool,
    align_x: Option<Align>,
) -> windows_reactor::Common {
    if let Some(width) = said.width {
        element = element.width(width);
    }
    if let Some(height) = said.height {
        element = element.height(height);
    }
    if let Some(width) = said.min_width {
        element = element.min_width(width);
    }
    if let (Some(width), false) = (said.max_width, capped) {
        element = element.max_width(width);
    }
    if let Some(height) = said.min_height {
        element = element.min_height(height);
    }
    if let Some(height) = said.max_height {
        element = element.max_height(height);
    }
    if let Some(align) = align_x {
        element = element.horizontal_alignment(across(align));
    }
    if let Some(opacity) = said.opacity {
        element = element.opacity(opacity);
    }
    if let Some(mode) = said.mode {
        element = element.requested_theme(match mode {
            crate::view::Mode::Light => windows_reactor::WindowTheme::Light,
            crate::view::Mode::Dark => windows_reactor::WindowTheme::Dark,
        });
    }
    if let Some(key) = said.access_key {
        element = element.access_key(match key {
            crate::view::AltKey::Named(key) => Some(key),
            crate::view::AltKey::Withheld => None,
        });
    }
    if let Some(name) = &said.name {
        element = element.automation_name(name);
    }
    if let Some(description) = &said.description {
        element = element.automation_help_text(description);
    }
    if let Some(level) = said.heading {
        element = element.automation_heading_level(heading(level));
    }
    if let Some(live) = said.live {
        element = element.automation_live_setting(match live {
            Live::Polite => windows_reactor::AutomationLiveSetting::Polite,
            Live::Assertive => windows_reactor::AutomationLiveSetting::Assertive,
        });
    }
    element
}

/// Where a view stands in what holds it, written to the outermost element it is drawn as.
fn held(
    mut element: windows_reactor::Common,
    margin: Option<Edges>,
    align_y: Option<Align>,
    stood: Stood,
) -> windows_reactor::Common {
    if let Some(margin) = margin {
        element = element.margin(thickness(margin));
    }
    if let Some(align) = align_y {
        element = element.vertical_alignment(down(align));
    }
    if let Some(row) = stood.row {
        element = element.grid_row(row);
    }
    if let Some(column) = stood.column {
        element = element.grid_column(column);
    }
    if let Some(rows) = stood.rows {
        element = element.grid_row_span(rows);
    }
    if let Some(columns) = stood.columns {
        element = element.grid_column_span(columns);
    }
    if stood.forward > 0 {
        element = element.canvas_z_index(stood.forward);
    }
    element
}

/// How far forward `view` is painted among its neighbours, by how high the surface it is, or
/// that its press shows, stands above its page.
pub(crate) fn forward<M>(view: &View<M>) -> i32 {
    match &view.kind {
        Kind::Surface(spec) => {
            let surface = &spec.surface;
            let above = if surface.depth.is_finite() {
                surface.depth.clamp(0.0, 128.0)
            } else {
                0.0
            };
            #[allow(
                clippy::cast_possible_truncation,
                reason = "held between nought and 128 before it is narrowed"
            )]
            let above = above.ceil() as i32;
            above + i32::from(surface.lamp.is_some() || surface.shadow.is_some())
        }
        Kind::Button(button) if button.style == crate::view::ButtonStyle::Bare => {
            forward(&button.content)
        }
        Kind::Mapped(mapped) => mapped.forward(),
        _ => 0,
    }
}

const fn heading(level: u8) -> windows_reactor::AutomationHeadingLevel {
    use windows_reactor::AutomationHeadingLevel as Level;
    match level {
        0 | 1 => Level::Level1,
        2 => Level::Level2,
        3 => Level::Level3,
        4 => Level::Level4,
        5 => Level::Level5,
        6 => Level::Level6,
        7 => Level::Level7,
        8 => Level::Level8,
        _ => Level::Level9,
    }
}

/// `grid` with `padding` inside its edge, where there is any.
fn padded(grid: Grid, padding: Edges) -> Engine {
    if padding == Edges::NONE {
        grid.into()
    } else {
        grid.setting(Padded(padding))
    }
}

/// The engine's key for a child: its own where it gave one no sibling before it gave, else where
/// the drawing wrote it among its siblings. A key a child gives is never taken for a place.
fn keyed(key: Option<&Key>, place: &Place, given: &mut HashSet<Key>) -> windows_reactor::Key {
    match key {
        Some(key) if given.insert(key.clone()) => match &key.0 {
            KeyValue::Number(number) => windows_reactor::Key::from(format!("#{number}")),
            KeyValue::Words(words) => windows_reactor::Key::from(format!("={words}")),
        },
        _ => match place.0.as_slice() {
            [] => windows_reactor::Key::from(0_u64),
            [at] => windows_reactor::Key::from(u64::from(*at)),
            levels => {
                let levels: Vec<String> = levels.iter().map(u32::to_string).collect();
                windows_reactor::Key::from(levels.join("/"))
            }
        },
    }
}

/// `view` as the engine draws it.
pub(crate) fn view<M: 'static>(view: View<M>, lowering: &Lowering<M>) -> Engine {
    stand(view, lowering, Stood::default())
}

/// `view` as the engine draws it, stood by its parent as `stood` says.
#[allow(
    clippy::too_many_lines,
    reason = "one arm for each kind of view, in one match that is whole, so that a kind added is a kind drawn"
)]
fn stand<M: 'static>(view: View<M>, lowering: &Lowering<M>, mut stood: Stood) -> Engine {
    stood.forward = forward(&view);
    let View { attrs, kind, .. } = view;
    let mut attrs = attrs.0;
    // A field stands inside other elements, and only the field itself is what a screen reader
    // calls by them.
    let (name, description) = match (&kind, attrs.as_deref_mut()) {
        (Kind::TextField(_), Some(said)) => (said.name.take(), said.description.take()),
        _ => (None, None),
    };
    // A name says what a press does. The words that stand in what is pressed are said after it,
    // and then what the program says more of it.
    if let (Kind::Button(button), Some(said)) = (&kind, attrs.as_deref_mut())
        && let Some(name) = &said.name
    {
        let mut words = String::new();
        crate::outline::words_of(&button.content, &mut words);
        if !words.is_empty() && words != **name {
            said.description = more_of(Some(&words), said.description.as_deref());
        }
    }
    // That a press cannot be undone is said straight after what it is called by.
    if let Kind::Button(button) = &kind
        && let Some(cannot) = &button.irreversible
    {
        let said = attrs.get_or_insert_default();
        said.description = more_of(Some(cannot), said.description.as_deref());
    }
    // Windows puts its own word for busy before the name of a bar that moves without end, with no
    // space between them.
    if let (Kind::Progress(progress), Some(said)) = (&kind, attrs.as_deref_mut())
        && progress.done.is_none()
        && !progress.ring
    {
        said.name = said.name.take().map(|name| format!(" {name}").into());
    }
    // A ring is as high as it is wide, and 36 across where nothing is said.
    if matches!(&kind, Kind::Level(level) if level.lies == crate::view::live::Lies::Round) {
        let said = attrs.get_or_insert_default();
        let across = said.width.or(said.height).unwrap_or(36.0);
        said.width.get_or_insert(across);
        said.height.get_or_insert(across);
    }
    // A plan that takes what she carries onto it is told where in its own units, which only
    // its own panel knows: the panel is asked, and not whatever stands about it.
    let plan_takes = attrs
        .as_deref_mut()
        .filter(|_| matches!(kind, Kind::Plan(_)))
        .and_then(|said| said.accepts.take());
    let menu = attrs.as_deref_mut().and_then(|said| said.menu.take());
    let flyout = attrs.as_deref_mut().and_then(|said| said.flyout.take());
    let opens = menu.is_some();
    // One press does one thing: a button with a press of its own opens its menu as any other view
    // does.
    let presses = matches!(&kind, Kind::Button(button) if button.press.is_some());
    let said = attrs.as_deref();
    let id = said.and_then(|said| said.id.clone());
    // The press of a button she can also move is heard with the drag, which knows the one from
    // the other.
    let mut moved_press = None;
    let made = match kind {
        // A solid is drawn by the scene it stands in, face by face: alone it is nothing.
        Kind::Empty | Kind::Solid(_) | Kind::Group(_) | Kind::Lamp(_) => {
            Border::new().width(0.0).height(0.0).into()
        }
        Kind::Shape(shape) => {
            let moves = said.and_then(|said| said.motion);
            let drawn = crate::windows::drawn::shape::lowered(
                *shape,
                travels(moves, crate::windows::composed::moving::Travel::USUAL),
            );
            let named = said.is_some_and(|said| said.name.is_some());
            placed(id, if named { picture(drawn) } else { drawn })
        }
        Kind::Plan(plan) => placed(id, plan_of(*plan, plan_takes.as_ref(), lowering)),
        Kind::Scene(scene) => {
            let moves = said.and_then(|said| said.motion);
            let name = said.and_then(|said| said.name.as_deref().map(Rc::from));
            placed(id, scene_of(*scene, moves, name, lowering))
        }
        Kind::Text(text) => {
            let moves = said.and_then(|said| said.motion);
            placed(id, words(&text, moves))
        }
        Kind::Button(mut button) => {
            let named = said.is_some_and(|said| said.name.is_some());
            let by_hand = |said: &AttrSet<M>| said.drag.is_some() || said.carried.is_some();
            if said.is_some_and(by_hand) {
                moved_press = button.press.take();
            }
            // A button with no press of its own is still used where she moves it or it
            // answers keys, as the edge between two panes does.
            let used = opens
                || moved_press.is_some()
                || said.is_some_and(|said| by_hand(said) || !said.keys.is_empty());
            // What a bare button holds is the whole of what is seen, so it takes its whole
            // room, as what it holds would: a card that is a press is as wide as a card.
            if button.style == crate::view::ButtonStyle::Bare {
                stood.across = stood.across.or(Some(Align::Fill));
                stood.down = stood.down.or(Some(Align::Fill));
            }
            pressed(*button, named, used, id, lowering)
        }
        Kind::Toggle(toggle) => toggle_of(*toggle, id, lowering),
        Kind::Choice(choice) => choice_of(*choice, id, lowering),
        Kind::Slider(slider) => slider_of(*slider, id, lowering),
        Kind::Date(field) => placed(id, date_of(*field, lowering)),
        Kind::Number(field) => number_of(*field, id, lowering),
        Kind::Progress(progress) => placed(id, progress_of(progress)),
        Kind::Level(level) => {
            let moves = said.and_then(|said| said.motion);
            placed(id, level_of(*level, moves, lowering))
        }
        Kind::Icon(icon) => {
            let mut sign = FontIcon::new()
                .glyph(icon.sign.0.to_string())
                .font_size(icon.size);
            if let Some(paint) = &icon.paint {
                sign = sign.foreground(brush(paint));
            }
            let named = said.is_some_and(|said| said.name.is_some());
            placed(
                id,
                if named {
                    picture(sign.into())
                } else {
                    sign.into()
                },
            )
        }
        Kind::Picture(shown) => {
            let words = shown.words;
            let drawn = picture(crate::windows::pictures::still(shown.bytes, &*words));
            placed(id, drawn.common(|element| element.automation_name(words)))
        }
        Kind::Badge(count) => placed(
            id,
            // At the corner of what it stands over, unless the drawing says otherwise.
            windows_reactor::InfoBadge::new()
                .value(i32::try_from(count).unwrap_or(i32::MAX))
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Top)
                .into(),
        ),
        Kind::Document(shown) => {
            // A document is known by the program's id for it, by which it is printed, and
            // else by its place among the drawing's documents.
            let known_by = id.clone().unwrap_or_else(|| {
                crate::view::Id::new(format!(
                    "pamba-document-{}",
                    TABLES.replace(TABLES.get() + 1)
                ))
            });
            let mut made = crate::windows::document::document(known_by, shown.html);
            if let Some(name) = said.and_then(|said| said.name.as_deref()) {
                made = made.automation_name(name);
            }
            if let Some(told) = shown.shown {
                let did = Rc::clone(&lowering.did);
                made = made.on_shown(Callback::new(move |stands: Result<(), crate::Unshown>| {
                    did(told(stands));
                }));
            }
            made.into()
        }
        Kind::Divider => {
            let line = Border::new().background(brush(&Paint::Theme(ThemeColor::Divider)));
            // Down a row, across anything else.
            let line = if stood.beside {
                line.width(1.0)
                    .vertical_alignment(VerticalAlignment::Stretch)
            } else {
                line.height(1.0)
            };
            placed(id, line.into())
        }
        Kind::Notice(notice) => {
            // Windows gives the bar no name of its own, only its words inside it.
            let mut bar = windows_reactor::InfoBar::new()
                .title(&*notice.title)
                .automation_name(&*notice.title)
                .message(&*notice.words)
                .severity(match notice.severity {
                    crate::view::Severity::Info => windows_reactor::InfoBarSeverity::Informational,
                    crate::view::Severity::Success => windows_reactor::InfoBarSeverity::Success,
                    crate::view::Severity::Warning => windows_reactor::InfoBarSeverity::Warning,
                    crate::view::Severity::Error => windows_reactor::InfoBarSeverity::Error,
                })
                .is_open(true)
                .is_closable(notice.close.is_some());
            if let Some(close) = notice.close {
                let did = Rc::clone(&lowering.did);
                bar = bar.on_closed(Callback::new(move |()| did(close())));
            }
            placed(id, bar.into())
        }
        Kind::Expander(expander) => {
            let mut part = windows_reactor::Expander::new()
                .header(view_of(expander.header, lowering))
                .content(view_of(expander.content, lowering))
                .is_expanded(expander.open)
                .horizontal_content_alignment(HorizontalAlignment::Stretch);
            if let Some(toggle) = expander.toggle {
                let did = Rc::clone(&lowering.did);
                part =
                    part.on_is_expanded_changed(Callback::new(move |open: bool| did(toggle(open))));
            }
            placed(id, part.into())
        }
        Kind::TextField(field) => {
            let called = Called {
                name: name.or_else(|| field.label.clone()),
                more: more_of(field.error.as_deref(), description.as_deref()),
            };
            text_field(*field, &called, id, lowering)
        }
        Kind::Line(line) => placed(id, line_of(*line, lowering)),
        Kind::Layers(layers) => {
            let mut given = HashSet::new();
            let children: Vec<KeyedView> = layers
                .into_iter()
                .map(|child| {
                    let key = keyed(key_of(&child), &child.place, &mut given);
                    KeyedView::new(key, stand(child, lowering, Stood::default()))
                })
                .collect();
            placed(id, Grid::new().keyed_children(children).into())
        }
        Kind::Grid(grid) => placed(id, grid_of(*grid, lowering)),
        Kind::Scroll(area) => {
            let show = |moves: bool| {
                if moves {
                    ScrollBarVisibility::Auto
                } else {
                    ScrollBarVisibility::Disabled
                }
            };
            if area.at_end {
                use crate::windows::scroll::{EndAnchor as _, InsetContent as _};
                let scrolled = windows_reactor::ScrollView::new()
                    .inset_content(view_of(area.content, lowering))
                    .anchored_at_end();
                placed(id, scrolled.into())
            } else {
                let scrolled = crate::windows::scroll::ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(show(area.across))
                    .vertical_scroll_bar_visibility(show(area.down))
                    .content(view_of(area.content, lowering));
                placed(id, scrolled.into())
            }
        }
        Kind::List(rows) => list_of(*rows, id, lowering),
        Kind::Table(table) => table_of(*table, id, lowering),
        Kind::Spacer(_) => placed(id, Border::new().into()),
        Kind::Surface(spec) => surface_of(*spec, id, lowering),
        Kind::Mapped(mapped) => placed(id, mapped.lower(lowering)),
        Kind::Old(old) => placed(id, *old),
    };
    // A menu is the element's own: it opens beside what she pressed.
    let made = match menu {
        Some(menu) => made.menu(menu_of(menu, lowering).beside_press(presses)),
        None => made,
    };
    // What stands beside it while the program gives it, shown and shut by the drawing. Her
    // putting it down is told as any act is.
    let made = match flyout {
        Some(flyout) => {
            use windows_reactor::FlyoutExt as _;
            let crate::view::Flyout { content, close } = *flyout;
            let did = Rc::clone(&lowering.did);
            made.flyout_with(
                windows_reactor::Flyout::rich(view_of(content, lowering))
                    .placement(windows_reactor::FlyoutPlacement::BottomEdgeAlignedLeft)
                    .standing()
                    .on_closed(Callback::new(move |()| did(close()))),
            )
        }
        None => made,
    };
    common(made, said, stood, lowering, moved_press)
}

/// `drawn` as something a screen reader calls by the name it is given.
fn picture(drawn: Engine) -> Engine {
    const KIND: ElementKind = ElementKind {
        name: "pamba.picture",
        make: crate::windows::xaml::table::composed_picture,
    };
    Element::new(KIND).children([drawn]).into()
}

/// The key a child gives, where it gives one.
fn key_of<M>(child: &View<M>) -> Option<&Key> {
    child.attrs.get().and_then(|said| said.key.as_ref())
}

/// Words.
fn words(text: &crate::view::text::TextSpec, motion: Option<crate::view::Motion>) -> Engine {
    let mut block = TextBlock::new()
        .text(&*text.words)
        .font_size(text.size.unwrap_or(text.style.size()))
        .font_weight(weight(text.weight.unwrap_or(text.style.weight())));
    block = match text.lines {
        None => block.text_wrapping(TextWrapping::Wrap),
        Some(1) => block
            .text_wrapping(TextWrapping::NoWrap)
            .text_trimming(TextTrimming::CharacterEllipsis),
        Some(lines) => block
            .text_wrapping(TextWrapping::Wrap)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .max_lines(i32::try_from(lines).unwrap_or(i32::MAX)),
    };
    if let Some(typeface) = &text.typeface {
        block = block.font_family(&**typeface);
    }
    if let Some(paint) = &text.paint {
        block = block.foreground(brush(paint));
    }
    if let Some(selectable) = text.selectable {
        block = block.is_text_selection_enabled(selectable);
    }
    if text.centered {
        block = block.text_alignment(TextAlignment::Center);
    }
    match &text.follows {
        Some(follows) => block.setting(crate::windows::follows::Following {
            follows: follows.clone(),
            words: text.words.clone(),
            travel: travels(motion, crate::windows::composed::moving::Travel::READ),
        }),
        None => block.into(),
    }
}

/// How what changes of a view that moves by itself gets there: as its `motion` says, `usual`
/// where it says nothing, and at once where she has turned movement off or it is told to.
/// Where it says nothing it also stands at once while the program draws oftener than an eye
/// follows: see [`crate::logic::calm`].
fn travels(
    motion: Option<crate::view::Motion>,
    usual: crate::windows::composed::moving::Travel,
) -> Option<crate::windows::composed::moving::Travel> {
    use crate::windows::composed::moving::Travel;
    match motion {
        None => crate::windows::motion::by_itself().then_some(usual),
        Some(motion) => {
            let how = Travel {
                lasts: motion.travel?,
                gait: motion.ease.0,
                after: motion.after,
                over: motion.over,
            };
            crate::windows::motion::shown().then_some(how)
        }
    }
}

/// How much of a whole there is, as a bar or a ring: an element read as a bar of progress, with
/// the drawing behind and what stands within a ring in its middle.
fn level_of<M: 'static>(
    level: crate::view::live::LevelSpec<M>,
    motion: Option<crate::view::Motion>,
    lowering: &Lowering<M>,
) -> Engine {
    use crate::view::live::Lies;
    use crate::windows::composed::colour;
    use crate::windows::composed::level::Drawn;
    use crate::windows::composed::moving::Travel;
    const KIND: ElementKind = ElementKind {
        name: "pamba.level",
        make: crate::windows::xaml::table::composed_level,
    };
    let appearance = APPEARANCE.get();
    let contrast = matches!(appearance, Appearance::Contrast(_));
    let round = level.lies == Lies::Round;
    let thick = if level.thick.is_finite() {
        level.thick.max(1.0)
    } else {
        4.0
    };
    // Under a contrast theme no colour of the program's is drawn: what there is stands in the
    // theme's words, and the whole it is of is a thin line.
    let (paint, full, track) = if contrast {
        let words = colour::theme(ThemeColor::Text, appearance);
        let page = colour::theme(ThemeColor::Ground, appearance);
        (words, None, if round { words } else { page })
    } else {
        (
            colour::of(&level.paint, appearance),
            level.full.as_ref().map(|full| colour::of(full, appearance)),
            colour::of(&level.track, appearance),
        )
    };
    let mut bar = Border::new().setting(Drawn {
        share: level.share,
        lies: level.lies,
        paint,
        full,
        track,
        track_thick: if contrast { 1.0 } else { thick },
        thick,
        mark: level.mark.filter(|_| !round),
        mark_paint: colour::theme(ThemeColor::Text, appearance),
        travel: travels(motion, Travel::READ),
    });
    bar = match level.lies {
        Lies::Across => bar.common(|bar| {
            bar.height(thick)
                .vertical_alignment(VerticalAlignment::Center)
        }),
        Lies::Upright => bar.common(|bar| {
            bar.width(thick)
                .horizontal_alignment(HorizontalAlignment::Center)
        }),
        Lies::Round => bar,
    };
    let mut parts = vec![KeyedView::new("drawn", bar)];
    if contrast && !round {
        let edge = Border::new()
            .border_brush(brush(&Paint::Theme(ThemeColor::Text)))
            .border_thickness(Thickness::uniform(1.0));
        let edge: Engine = if level.lies == Lies::Upright {
            edge.width(thick)
                .horizontal_alignment(HorizontalAlignment::Center)
                .into()
        } else {
            edge.height(thick)
                .vertical_alignment(VerticalAlignment::Center)
                .into()
        };
        parts.push(KeyedView::new("edge", edge));
    }
    if let Some(content) = level.content {
        let within = Stood {
            across: Some(Align::Center),
            down: Some(Align::Center),
            ..Stood::default()
        };
        parts.push(KeyedView::new("within", stand(content, lowering, within)));
    }
    Element::new(KIND)
        .keyed_children(parts)
        .setting(crate::windows::xaml::table::Shows(level.share))
}

/// Something she presses. `named` says whether the program gave it a name of its own, and
/// `opens` whether its press opens a menu.
fn pressed<M: 'static>(
    button: crate::view::control::ButtonSpec<M>,
    named: bool,
    opens: bool,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    if button.style == crate::view::ButtonStyle::Link {
        return link_of(button, named, id, lowering);
    }
    let mut words = String::new();
    crate::outline::words_of(&button.content, &mut words);
    // A bare press that holds nothing is a place that takes a press where something else is
    // drawn, as the room of a solid: nothing of it is drawn, in any theme.
    let unseen = button.style == crate::view::ButtonStyle::Bare
        && matches!(button.content.kind, Kind::Empty);
    let warned = button.irreversible.is_some() && button.style != crate::view::ButtonStyle::Bare;
    let content = view_of(
        if warned {
            // On her accent, and where it cannot be pressed, the button's own colour is the one
            // that is legible.
            let plain = button.style == crate::view::ButtonStyle::Accent || button.press.is_none();
            warned_of(button.content, (!plain).then_some(ThemeColor::Critical))
        } else {
            button.content
        },
        lowering,
    );
    let mut control = windows_reactor::Button::new().content(content);
    if let Some(cannot) = &button.irreversible {
        // How the layer knows the press from others: see `xaml::cannot_be_undone`.
        control = control.automation_full_description(cannot);
    }
    // Where the program asked for square corners, a button's are square: see `plain`.
    let square = |overrides: windows_reactor::ResourceOverrides| {
        if plain() {
            overrides.set("ControlCornerRadius", CornerRadius::uniform(0.0))
        } else {
            overrides
        }
    };
    let squared = |control: windows_reactor::Button| {
        if plain() {
            control.resource_overrides(square(windows_reactor::ResourceOverrides::new()))
        } else {
            control
        }
    };
    control = match button.style {
        // A link is drawn by `link_of`, which returned above.
        crate::view::ButtonStyle::Standard | crate::view::ButtonStyle::Link => squared(control),
        crate::view::ButtonStyle::Accent => {
            squared(control.style(windows_reactor::ButtonStyle::Accent))
        }
        crate::view::ButtonStyle::Subtle => {
            squared(control.style(windows_reactor::ButtonStyle::Subtle))
        }
        // Windows' own padding is taken off by the resource its style reads, which a button's
        // own setting of it does not do. Its corners are square: Windows cuts what a button
        // with round corners holds at its edge, and what a bare button holds may cast a
        // shadow and a light beyond it.
        crate::view::ButtonStyle::Bare => control
            .style(windows_reactor::ButtonStyle::Subtle)
            .resource_overrides({
                let mut overrides = windows_reactor::ResourceOverrides::new()
                    .set("ButtonPadding", Thickness::uniform(0.0))
                    .set("ControlCornerRadius", CornerRadius::uniform(0.0));
                if unseen {
                    // Under a contrast theme Windows gives every button a face and an edge:
                    // right for what is drawn as a press, and a black box over a solid.
                    for state in ["", "PointerOver", "Pressed", "Disabled"] {
                        for part in ["SubtleButtonBackground", "SubtleButtonBorderBrush"] {
                            overrides =
                                overrides.set(format!("{part}{state}"), EngineColor::transparent());
                        }
                    }
                }
                overrides
            })
            .padding(Thickness::uniform(0.0))
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .vertical_content_alignment(VerticalAlignment::Stretch),
    };
    // A press whose words are drawn as views of their own is still called by them.
    if !named && !words.is_empty() {
        control = control.automation_name(words);
    }
    control = match button.press {
        Some(press) => {
            let pressed = Rc::clone(&lowering.pressed);
            control.on_click(Callback::new(move |()| pressed(press())))
        }
        None if opens => control,
        None => control.is_enabled(false),
    };
    match id {
        Some(id) => known(id, control),
        None => control.into(),
    }
}

/// `content` behind the sign of an act that cannot be undone, both in `colour` where one is given:
/// words the program painted itself keep their own.
fn warned_of<M>(mut content: View<M>, colour: Option<ThemeColor>) -> View<M> {
    use crate::view::{Element as _, Sign, icon, row};
    let mut sign = icon(Sign::WARNING).size(14.0).align_y(Align::Center);
    if let Some(colour) = colour {
        sign = sign.paint(colour);
        if let Kind::Text(text) = &mut content.kind {
            text.paint.get_or_insert_with(|| colour.into());
        }
    }
    row((sign, content)).spacing(8.0).into()
}

/// A dialog's `content` with what is said of its act beneath, where that cannot be undone.
pub(crate) fn cannot_be_undone<M: 'static>(content: View<M>, cannot: &str) -> View<M> {
    use crate::view::{Element as _, column, text};
    column((
        content,
        warned_of(text(cannot).into(), Some(ThemeColor::Critical)).align_x(Align::Start),
    ))
    .spacing(12.0)
    .into()
}

/// Words she presses that take her somewhere.
fn link_of<M: 'static>(
    button: crate::view::control::ButtonSpec<M>,
    named: bool,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let mut words = String::new();
    crate::outline::words_of(&button.content, &mut words);
    let content = if button.irreversible.is_some() {
        let colour = button.press.is_some().then_some(ThemeColor::Critical);
        warned_of(button.content, colour)
    } else {
        button.content
    };
    let mut control = windows_reactor::HyperlinkButton::new().content(view_of(content, lowering));
    if let Some(cannot) = &button.irreversible {
        control = control.automation_full_description(cannot);
    }
    if !named && !words.is_empty() {
        control = control.automation_name(words);
    }
    control = match button.press {
        Some(press) => {
            let pressed = Rc::clone(&lowering.pressed);
            control.on_click(Callback::new(move |()| pressed(press())))
        }
        None => control.is_enabled(false),
    };
    match id {
        Some(id) => known(id, control),
        None => control.into(),
    }
}

/// Something on or off.
fn toggle_of<M: 'static>(
    toggle: crate::view::input::ToggleSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let did = Rc::clone(&lowering.did);
    match toggle.look {
        crate::view::input::ToggleLook::Checkbox => {
            let mut control = windows_reactor::CheckBox::new()
                .content(&*toggle.words)
                .is_checked(toggle.on);
            control =
                match toggle.change {
                    Some(change) => control.on_is_checked_changed(Callback::new(
                        move |checked: Option<bool>| did(change(checked.unwrap_or(false))),
                    )),
                    None => control.is_enabled(false),
                };
            match id {
                Some(id) => known(id, control),
                None => control.into(),
            }
        }
        crate::view::input::ToggleLook::Button => {
            let mut control = windows_reactor::ToggleButton::new()
                .content(&*toggle.words)
                .is_checked(toggle.on);
            control =
                match toggle.change {
                    Some(change) => control.on_is_checked_changed(Callback::new(
                        move |checked: Option<bool>| did(change(checked.unwrap_or(false))),
                    )),
                    None => control.is_enabled(false),
                };
            match id {
                Some(id) => known(id, control),
                None => control.into(),
            }
        }
        crate::view::input::ToggleLook::Switch => {
            let mut control = windows_reactor::ToggleSwitch::new()
                .header(&*toggle.words)
                .automation_name(&*toggle.words)
                .is_on(toggle.on);
            control = match toggle.change {
                Some(change) => control.on_toggled(Callback::new(move |on: bool| did(change(on)))),
                None => control.is_enabled(false),
            };
            match id {
                Some(id) => known(id, control),
                None => control.into(),
            }
        }
    }
}

/// One of several.
fn choice_of<M: 'static>(
    choice: crate::view::input::ChoiceSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let did = Rc::clone(&lowering.did);
    let options = choice.options.iter().map(|words| Rc::<str>::from(&**words));
    let chosen = choice.choose.map(|choose| {
        Callback::new(move |at: Option<usize>| {
            // Windows tells of no option chosen as its list is given anew: that is no choice of
            // hers.
            if let Some(message) = at.and_then(|at| choose(at)) {
                did(message);
            }
        })
    });
    match choice.look {
        crate::view::input::ChoiceLook::Open => {
            let mut control = windows_reactor::RadioButtons::new()
                .items_source(options)
                .selected_index(choice.chosen);
            if let Some(label) = &choice.label {
                control = control.header(&**label).automation_name(&**label);
            }
            control = match chosen {
                Some(chosen) => control.on_selection_changed(chosen),
                None => control.is_enabled(false),
            };
            placed(id, control.into())
        }
        crate::view::input::ChoiceLook::Tabs => {
            let closes = choice.close.is_some();
            // A tab is known by its place in the strip.
            let items = choice.options.iter().enumerate().map(|(at, words)| {
                KeyedView::new(
                    format!("{at}"),
                    windows_reactor::TabViewItem::new()
                        .header(&**words)
                        .is_closable(closes),
                )
            });
            let mut control = windows_reactor::TabView::new()
                .keyed_tab_items(items)
                .selected_index(choice.chosen)
                .is_add_tab_button_visible(false)
                .can_reorder_tabs(false);
            if let Some(label) = &choice.label {
                control = control.automation_name(&**label);
            }
            if let Some(chosen) = chosen {
                control = control.on_selection_changed(chosen);
            }
            if let Some(close) = choice.close {
                let pressed = Rc::clone(&lowering.pressed);
                control =
                    control.on_close_requested(Callback::new(move |tab: windows_reactor::Key| {
                        let at = tab.as_str().and_then(|at| at.parse::<usize>().ok());
                        if let Some(message) = at.and_then(|at| close(at)) {
                            pressed(message);
                        }
                    }));
            }
            placed(id, control.into())
        }
        crate::view::input::ChoiceLook::Closed => {
            let mut control = windows_reactor::ComboBox::new()
                .items_source(options)
                .selected_index(choice.chosen);
            if let Some(label) = &choice.label {
                control = control.header(&**label).automation_name(&**label);
            }
            control = match chosen {
                Some(chosen) => control.on_selection_changed(chosen),
                None => control.is_enabled(false),
            };
            match id {
                Some(id) => known(id, control),
                None => control.into(),
            }
        }
    }
}

/// A number along a range.
fn slider_of<M: 'static>(
    slider: crate::view::input::SliderSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let did = Rc::clone(&lowering.did);
    let mut control = windows_reactor::Slider::new()
        .minimum(slider.least)
        .maximum(slider.most)
        .value(slider.stands());
    if let Some(step) = slider.step {
        control = control.step_frequency(step);
    }
    if let Some(label) = &slider.label {
        control = control.header(&**label).automation_name(&**label);
    }
    control = match slider.change {
        Some(change) => {
            control.on_value_changed(Callback::new(move |value: f64| did(change(value))))
        }
        None => control.is_enabled(false),
    };
    match id {
        Some(id) => known(id, control),
        None => control.into(),
    }
}

/// A day she picks: Windows' own picker, which holds an instant, given and asked a day.
fn date_of<M: 'static>(field: crate::view::input::DateSpec<M>, lowering: &Lowering<M>) -> Engine {
    use crate::windows::days::{CalendarDay, DayPicker as _, Days};
    let day = |date: crate::view::Date| {
        CalendarDay::new(i64::from(date.year()), date.month(), date.day()).ok()
    };
    let (first, last) = (field.first.and_then(day), field.last.and_then(day));
    let held = field.value.and_then(day);
    // A day outside those offered is shown as no day.
    let days = match (first, last) {
        (Some(first), Some(last)) => Days::within(held, first..=last),
        (Some(first), None) => Days::within(held, first..),
        (None, Some(last)) => Days::within(held, ..=last),
        (None, None) => Ok(Days::any(held)),
    }
    .unwrap_or_else(crate::windows::days::NotOffered::offered);
    let mut control = windows_reactor::CalendarDatePicker::new().days(days);
    if let Some(label) = &field.label {
        control = control.header(&**label).automation_name(&**label);
    }
    if let Some(words) = &field.placeholder {
        control = control.placeholder_text(words);
    }
    control = match field.change {
        Some(change) => {
            let did = Rc::clone(&lowering.did);
            control.on_day_changed(Callback::new(move |picked: Option<CalendarDay>| {
                let picked = picked.and_then(|day| {
                    crate::view::Date::new(i32::from(day.year()), day.month(), day.day())
                });
                did(change(picked));
            }))
        }
        None => control.is_enabled(false),
    };
    control.into()
}

/// A number she types or steps: Windows' own box for one.
fn number_of<M: 'static>(
    field: crate::view::input::NumberSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let mut control =
        windows_reactor::NumberBox::new().value(field.value.filter(|number| number.is_finite()));
    if let Some(least) = field.least {
        control = control.minimum(least);
    }
    if let Some(most) = field.most {
        control = control.maximum(most);
    }
    if let Some(step) = field.step {
        control = control
            .small_change(step)
            .spin_button_placement_mode(windows_reactor::NumberBoxSpinButtonPlacementMode::Inline);
    }
    if let Some(label) = &field.label {
        control = control.header(&**label).automation_name(&**label);
    }
    control = match field.change {
        Some(change) => {
            let did = Rc::clone(&lowering.did);
            control.on_value_changed(Callback::new(move |number: Option<f64>| {
                did(change(number.filter(|number| number.is_finite())));
            }))
        }
        None => control.is_enabled(false),
    };
    match id {
        Some(id) => known(id, control),
        None => control.into(),
    }
}

/// How far something has come.
fn progress_of(progress: crate::view::show::ProgressSpec) -> Engine {
    let done = progress.share();
    if progress.ring {
        let ring = windows_reactor::ProgressRing::new().is_active(true);
        match done {
            Some(done) => ring
                .is_indeterminate(false)
                .minimum(0.0)
                .maximum(1.0)
                .value(done),
            None => ring.is_indeterminate(true),
        }
        .into()
    } else {
        let bar = windows_reactor::ProgressBar::new();
        match done {
            Some(done) => bar
                .is_indeterminate(false)
                .minimum(0.0)
                .maximum(1.0)
                .value(done),
            None => bar.is_indeterminate(true),
        }
        .into()
    }
}

/// `menu` as the engine holds one: each act known by its place in the menu, which finds what it
/// sends when she takes it.
fn menu_of<M: 'static>(
    menu: crate::view::Menu<M>,
    lowering: &Lowering<M>,
) -> windows_reactor::Menu {
    use crate::view::menu::MenuLine;
    fn items<M>(
        lines: Vec<MenuLine<M>>,
        under: &str,
        sends: &mut Vec<(String, crate::view::Sends<M>)>,
    ) -> Vec<windows_reactor::MenuItem> {
        lines
            .into_iter()
            .enumerate()
            .map(|(at, line)| {
                let key = format!("{under}{at}");
                match line {
                    MenuLine::Item {
                        words,
                        press: Some(press),
                        irreversible,
                    } => {
                        sends.push((key.clone(), press));
                        match irreversible {
                            Some(cannot) => {
                                windows_reactor::MenuItem::irreversible(key, &*words, &*cannot)
                            }
                            None => windows_reactor::MenuItem::item(key, &*words),
                        }
                    }
                    MenuLine::Item {
                        words, press: None, ..
                    } => windows_reactor::MenuItem::disabled(key, &*words),
                    MenuLine::Separator => windows_reactor::MenuItem::separator(key),
                    MenuLine::Submenu { words, lines } => {
                        let inner = items(lines, &format!("{key}/"), sends);
                        windows_reactor::MenuItem::submenu(key, &*words, inner)
                    }
                }
            })
            .collect()
    }
    let mut sends = Vec::new();
    let items = items(menu.lines, "", &mut sends);
    let pressed = Rc::clone(&lowering.pressed);
    windows_reactor::Menu::new(
        items,
        Callback::new(move |taken: windows_reactor::Key| {
            let sent = taken
                .as_str()
                .and_then(|taken| sends.iter().find(|(key, _)| key == taken));
            if let Some((_, press)) = sent {
                pressed(press());
            }
        }),
    )
}

/// Views one after another: a grid of one row or one column, each child in a track as large as
/// it needs, or a share of what the others leave where it grows.
fn line_of<M: 'static>(line: crate::view::layout::LineSpec<M>, lowering: &Lowering<M>) -> Engine {
    if line.wraps && !line.down {
        return wrapped(line, lowering);
    }
    let mut tracks = Vec::with_capacity(line.children.len());
    let mut children = Vec::with_capacity(line.children.len());
    let mut given = HashSet::new();
    for child in line.children {
        let grows = child.attrs.get().and_then(|said| said.grow);
        let fixed = match &child.kind {
            Kind::Spacer(spacer) => Some(spacer.length),
            _ => None,
        };
        // What is not drawn takes no track, whose spacing would be room left for it.
        let drawn = !matches!(child.kind, Kind::Empty)
            && !child.attrs.get().is_some_and(|said| said.hidden);
        let track = match (fixed, grows) {
            (Some(Some(length)), _) => GridLength::Pixel(length),
            (Some(None), grows) => GridLength::Star(grows.unwrap_or(1.0)),
            (None, Some(share)) => GridLength::Star(share),
            (None, None) => GridLength::Auto,
        };
        if drawn {
            tracks.push(track);
        }
        let index = i32::try_from(tracks.len().saturating_sub(1)).unwrap_or(i32::MAX);
        let key = keyed(key_of(&child), &child.place, &mut given);
        let stood = if line.down {
            Stood {
                row: Some(index),
                across: line.across,
                ..Stood::default()
            }
        } else {
            // What has no height of its own, as a scene, a plan, a list and what scrolls,
            // takes the row's: in the middle of it at the height it needs, it would be
            // drawn nowhere.
            let roomy = matches!(
                child.kind,
                Kind::Scene(_)
                    | Kind::Plan(_)
                    | Kind::List(_)
                    | Kind::Table(_)
                    | Kind::Scroll(_)
                    | Kind::Document(_)
            ) && child.attrs.get().is_none_or(|said| said.height.is_none());
            Stood {
                column: Some(index),
                // What stands beside other things stands in the middle of their height.
                down: Some(
                    line.across
                        .unwrap_or(if roomy { Align::Fill } else { Align::Center }),
                ),
                beside: true,
                ..Stood::default()
            }
        };
        children.push(KeyedView::new(key, stand(child, lowering, stood)));
    }
    let grid = if line.down {
        Grid::new().rows(tracks).row_spacing(line.spacing)
    } else {
        Grid::new().columns(tracks).column_spacing(line.spacing)
    };
    padded(grid.keyed_children(children), line.padding)
}

/// A row whose children go on to a further row where one does not hold them: the crate's own
/// panel, which lays each by Windows' measure of it.
fn wrapped<M: 'static>(line: crate::view::layout::LineSpec<M>, lowering: &Lowering<M>) -> Engine {
    let stood = Stood {
        down: Some(line.across.unwrap_or(Align::Center)),
        beside: true,
        ..Stood::default()
    };
    let mut given = HashSet::new();
    let parts: Vec<crate::windows::flow::FlowPart> = line
        .children
        .into_iter()
        // What is not drawn takes no place, whose gap would be room left for it.
        .filter(|child| {
            !matches!(child.kind, Kind::Empty)
                && !child.attrs.get().is_some_and(|said| said.hidden)
        })
        .map(|child| {
            let key = keyed(key_of(&child), &child.place, &mut given);
            crate::windows::flow::FlowPart::keyed(key, stand(child, lowering, stood))
        })
        .collect();
    let flow: Engine = crate::windows::flow::flow(parts)
        .gaps(line.spacing, line.spacing)
        .into();
    if line.padding == Edges::NONE {
        flow
    } else {
        Border::new()
            .padding(thickness(line.padding))
            .content(flow)
            .into()
    }
}

/// Views in rows and columns, each in the cell it names or the next no child before it took.
fn grid_of<M: 'static>(grid: crate::view::layout::GridSpec<M>, lowering: &Lowering<M>) -> Engine {
    let columns = grid.columns.len().max(1);
    let mut taken: Vec<Vec<bool>> = Vec::new();
    let mut children = Vec::with_capacity(grid.children.len());
    let mut given = HashSet::new();
    let mut next = (0_usize, 0_usize);
    let whole = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    for child in grid.children {
        let said = child.attrs.get();
        let (rows, across) = said
            .and_then(|said| said.span)
            .map_or((1, 1), |(rows, across)| {
                (usize::from(rows.max(1)), usize::from(across.max(1)))
            });
        let (row, column) = if let Some((row, column)) = said.and_then(|said| said.cell) {
            (usize::from(row), usize::from(column))
        } else {
            let free = |at: (usize, usize)| {
                !taken
                    .get(at.0)
                    .and_then(|row: &Vec<bool>| row.get(at.1))
                    .copied()
                    .unwrap_or(false)
            };
            while !free(next) {
                next = if next.1 + 1 < columns {
                    (next.0, next.1 + 1)
                } else {
                    (next.0 + 1, 0)
                };
            }
            next
        };
        for row in row..row + rows {
            if taken.len() <= row {
                taken.resize_with(row + 1, || vec![false; columns]);
            }
            for column in column..(column + across).min(columns) {
                if let Some(cell) = taken.get_mut(row).and_then(|row| row.get_mut(column)) {
                    *cell = true;
                }
            }
        }
        let key = keyed(
            said.and_then(|said| said.key.as_ref()),
            &child.place,
            &mut given,
        );
        let stood = Stood {
            row: Some(whole(row)),
            column: Some(whole(column)),
            rows: (rows > 1).then(|| whole(rows)),
            columns: (across > 1).then(|| whole(across)),
            ..Stood::default()
        };
        children.push(KeyedView::new(key, stand(child, lowering, stood)));
    }
    let track = |track: &Track| match *track {
        Track::Fit => GridLength::Auto,
        Track::Fill(share) => GridLength::Star(share),
        Track::Fixed(length) => GridLength::Pixel(length),
    };
    let rows: Vec<GridLength> = (0..taken.len().max(grid.rows.len()))
        .map(|row| grid.rows.get(row).map_or(GridLength::Auto, track))
        .collect();
    let columns: Vec<GridLength> = grid.columns.iter().map(track).collect();
    let made = Grid::new()
        .columns(columns)
        .rows(rows)
        .column_spacing(grid.spacing.0)
        .row_spacing(grid.spacing.1)
        .keyed_children(children);
    padded(made, grid.padding)
}

/// What a scene's children are sorted into as they are lowered.
struct Sorted<'a, M> {
    lowering: &'a Lowering<M>,
    appearance: Appearance,
    /// The ground the scene's own colours are judged against under a contrast theme.
    against: crate::windows::composed::colour::Stated,
    unit: f64,
    flats: Vec<crate::windows::staged::Flat>,
    bodies: Vec<crate::windows::composed::solids::Body>,
    lamps: Vec<crate::windows::composed::solids::Lamp>,
    /// How many things a list of views gave with no key: each is known by its number alone.
    unkeyed: usize,
    /// Whether the scene stands behind something else as a picture of the place: nothing of it
    /// then takes a press or is named, and only its solids and lamps are made.
    backdrop: bool,
}

/// Where a group stands and how it is turned: what the places of the things in it are told
/// from.
#[derive(Clone, Copy)]
struct Frame {
    place: [f64; 3],
    turn: crate::logic::gathered::Turn,
    /// How many times its own size everything in it is drawn, and how many times as far from
    /// the frame's place each thing in it stands.
    size: f64,
    /// How what stands in it travels, where the group says and the thing itself does not.
    motion: Option<crate::view::Motion>,
}

impl Frame {
    /// The scene's own frame: at its centre, unturned, each thing at its own size.
    const SCENE: Self = Self {
        place: [0.0; 3],
        turn: crate::logic::gathered::UNTURNED,
        size: 1.0,
        motion: None,
    };

    /// Where a thing stands that says `spot` inside this frame.
    fn at(&self, spot: (f64, f64, f64)) -> (f64, f64, f64) {
        let [right, up, towards] = crate::logic::gathered::within(
            self.place,
            self.turn,
            self.size,
            [spot.0, spot.1, spot.2],
        );
        (right, up, towards)
    }
}

/// A size a group says, as it is taken: one for a size that is no size (nought, less, or no
/// number), so that a slip of a program's arithmetic draws the group as written and not at
/// all or inside out.
fn sized(by: f64) -> f64 {
    if by.is_finite() && by > 0.0 { by } else { 1.0 }
}

/// The group a solid is part of, where the group takes a press: her press on the solid is the
/// group's, and her pointer on it marks the whole group.
#[derive(Clone)]
struct Owner {
    key: windows_reactor::Key,
    press: Rc<dyn Fn()>,
    /// What is told that her pointer rests on any solid of the group.
    pointed: Option<Rc<dyn Fn(bool)>>,
    /// How the group answers her pointer, every solid of it as one thing.
    lift: crate::view::Lift,
}

/// A turn about the upright axis and then about a line, as one turn.
fn turn_of(
    turn: crate::view::Angle,
    lean: Option<((f64, f64, f64), crate::view::Angle)>,
) -> crate::logic::gathered::Turn {
    use crate::logic::gathered::{about, and_then};
    let upright = about([0.0, 1.0, 0.0], turn.as_radians());
    match lean {
        Some(((right, up, towards), by)) => {
            and_then(upright, about([right, up, towards], by.as_radians()))
        }
        None => upright,
    }
}

impl<M: 'static> Sorted<'_, M> {
    /// What a person meets of a solid or a group that takes a press or has a name: a press
    /// with nothing drawn, or a picture where it takes none, standing where the thing does
    /// and as large as it is seen from its side. The keyboard stands on a press and a screen
    /// reader reads either; a pointer passes through it to the solid itself, which is pressed
    /// where it is drawn.
    fn met(
        &mut self,
        key: &windows_reactor::Key,
        mut attrs: crate::view::Attrs<M>,
        written: Place,
        press: Option<crate::view::Sends<M>>,
        middle: (f64, f64, f64),
        room: (f64, f64, f64),
    ) {
        use crate::view::Stance;
        let size = (
            (room.0.max(room.2) * self.unit).max(8.0),
            (room.1 * self.unit).max(8.0),
        );
        let said = attrs.0.get_or_insert_with(Box::default);
        said.width = Some(size.0);
        said.height = Some(size.1);
        said.opacity = None;
        said.spot = None;
        let kind = match press {
            Some(press) => Kind::Button(Box::new(crate::view::control::ButtonSpec {
                content: View::empty(),
                press: Some(press),
                style: crate::view::ButtonStyle::Bare,
                irreversible: None,
            })),
            None => Kind::Shape(Box::new(
                crate::view::shape::<M>(crate::view::Path::new()).spec,
            )),
        };
        let met = View {
            attrs,
            kind,
            place: written,
            listed: false,
        };
        let centred = Stood {
            across: Some(Align::Center),
            down: Some(Align::Center),
            ..Stood::default()
        };
        self.flats.push(crate::windows::staged::Flat {
            key: windows_reactor::Key::from(format!("{key:?} met")),
            drawn: stand(met, self.lowering, centred),
            place: middle,
            stance: Stance::Facing,
            size,
            under: false,
            passes: true,
            scaled: true,
            forward: 0,
            gives: None,
        });
    }

    /// Sorts `children`, which stand in `frame`, into what Windows draws each by.
    #[allow(
        clippy::too_many_lines,
        reason = "one pass over a scene's children, which sorts each into what Windows draws it by"
    )]
    fn stand_in(
        &mut self,
        children: Vec<View<M>>,
        frame: Frame,
        within: Option<&windows_reactor::Key>,
        owner: Option<&Owner>,
    ) {
        use crate::logic::gathered::and_then;
        use crate::view::Stance;
        use crate::windows::composed::colour;
        use crate::windows::composed::solids::{Body, Lamp, Look};
        let mut given = HashSet::new();
        for child in children {
            if child.listed && key_of(&child).is_none() {
                self.unkeyed += 1;
            }
            let own = keyed(key_of(&child), &child.place, &mut given);
            let key = match within {
                Some(within) => windows_reactor::Key::from(format!("{within:?}/{own:?}")),
                None => own,
            };
            let (spot, stance, hidden, seen, size) = child.attrs.get().map_or(
                ((0.0, 0.0, 0.0), Stance::Facing, false, 1.0, (0.0, 0.0)),
                |said| {
                    (
                        said.spot.unwrap_or((0.0, 0.0, 0.0)),
                        said.stance,
                        said.hidden,
                        said.opacity.unwrap_or(1.0),
                        (said.width.unwrap_or(0.0), said.height.unwrap_or(0.0)),
                    )
                },
            );
            let yields = child.attrs.get().and_then(|said| said.gives);
            let pointed = child
                .attrs
                .get()
                .and_then(|said| said.pointed.clone())
                .filter(|_| !self.backdrop)
                .map(|pointed| -> Rc<dyn Fn(bool)> {
                    let did = Rc::clone(&self.lowering.did);
                    Rc::new(move |over| did(pointed(over)))
                });
            // How it travels: as it says itself, else as the group it stands in says.
            let motion = child
                .attrs
                .get()
                .and_then(|said| said.motion)
                .or(frame.motion);
            let place = frame.at(spot);
            let View {
                attrs,
                kind,
                place: written,
                ..
            } = child;
            match kind {
                Kind::Solid(solid) => {
                    if hidden {
                        continue;
                    }
                    let solid = *solid;
                    let mut colour = colour::of(&solid.paint, self.appearance);
                    let through = if solid.solid.is_finite() {
                        solid.solid.clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    colour[3] *= through * seen;
                    // Under a contrast theme it is a line drawing in the theme's own colours,
                    // and whole wherever anything of it is seen.
                    let lined =
                        colour::lined(&solid.paint, solid.exact, self.appearance, self.against);
                    // What is seen through is its outline there, with what it holds seen whole.
                    let hollow = lined.is_some() && colour[3] > 0.0 && colour[3] < 1.0;
                    let edge = lined.map(|(fill, line, filled)| {
                        use crate::windows::composed::solids::Lines;
                        let (fill, line, how) = match (hollow, filled) {
                            (true, true) => (line, fill, Lines::Hollow),
                            (true, false) => (fill, line, Lines::Hollow),
                            (false, true) => (fill, line, Lines::Filled),
                            (false, false) => (fill, line, Lines::Empty),
                        };
                        colour = [fill[0], fill[1], fill[2], f64::from(colour[3] > 0.0)];
                        (line, how)
                    });
                    // Behind something else it is seen and nothing more: no press, no name.
                    let taken = solid.press.clone().filter(|_| !self.backdrop);
                    let pressed = taken.map(|press| -> Rc<dyn Fn()> {
                        let pressed = Rc::clone(&self.lowering.pressed);
                        Rc::new(move || pressed(press()))
                    });
                    let named =
                        !self.backdrop && attrs.get().is_some_and(|said| said.name.is_some());
                    let look = Look {
                        form: solid.form,
                        size: frame.size,
                        place,
                        turn: and_then(turn_of(solid.turn, solid.lean), frame.turn),
                        colour,
                        polish: solid.polish,
                        exact: solid.exact,
                        glows: solid.glows,
                        edge,
                        casts: solid.casts,
                        floor: solid.floor,
                        travel: travels(motion, crate::windows::composed::moving::Travel::USUAL),
                    };
                    // Where the room it takes stands, and how far it reaches from there.
                    let (middle, reach) = (look.middle(), look.reach());
                    if pressed.is_some() || named {
                        let room = (2.0 * reach.0, 2.0 * reach.1, 2.0 * reach.2);
                        self.met(&key, attrs, written, solid.press, middle, room);
                    }
                    if let Some(lamp) = &solid.lamp {
                        let about = reach.0.hypot(reach.2) + 0.9 * frame.size;
                        self.lamps.push(Lamp {
                            key: key.clone(),
                            at: (middle.0, middle.2),
                            high: middle.1 - reach.1,
                            reach: (about, about),
                            colour: colour::calls(lamp, self.appearance, self.against)
                                .unwrap_or_else(|| colour::of(lamp, self.appearance)),
                            travel: travels(
                                motion,
                                crate::windows::composed::moving::Travel::USUAL,
                            ),
                        });
                    }
                    // A solid with a press of its own answers her pointer by itself; one that
                    // has none answers with the group whose press it takes.
                    let (press, pointed, thing, lift) = match (pressed, owner) {
                        (Some(press), _) => (
                            Some(press),
                            pointed,
                            Some(key.clone()),
                            solid.lift.unwrap_or_default(),
                        ),
                        (None, Some(owner)) => (
                            Some(Rc::clone(&owner.press)),
                            owner.pointed.clone(),
                            Some(owner.key.clone()),
                            owner.lift,
                        ),
                        (None, None) => (None, None, None, crate::view::Lift::STILL),
                    };
                    self.bodies.push(Body {
                        key,
                        look,
                        press,
                        pointed,
                        thing,
                        by_top: solid.found == crate::view::scene::Found::Top,
                        lift,
                    });
                }
                Kind::Group(group) => {
                    if hidden {
                        continue;
                    }
                    let group = *group;
                    let taken = group.press.clone().filter(|_| !self.backdrop);
                    let pressed = taken.map(|press| -> Rc<dyn Fn()> {
                        let pressed = Rc::clone(&self.lowering.pressed);
                        Rc::new(move || pressed(press()))
                    });
                    let inner = Frame {
                        place: [place.0, place.1, place.2],
                        turn: and_then(turn_of(group.turn, group.lean), frame.turn),
                        size: frame.size * sized(group.size),
                        motion,
                    };
                    let mine = pressed.map(|press| Owner {
                        key: key.clone(),
                        press,
                        pointed,
                        lift: group.lift.unwrap_or_default(),
                    });
                    let first = self.bodies.len();
                    self.stand_in(group.children, inner, Some(&key), mine.as_ref().or(owner));
                    // The room its solids stand in, as far as each reaches however it is
                    // turned.
                    let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                    for body in self.bodies.get(first..).unwrap_or_default() {
                        let at = body.look.middle();
                        let at = [at.0, at.1, at.2];
                        let reach = body.look.reach();
                        let reach = [reach.0, reach.1, reach.2];
                        for axis in 0..3 {
                            if let (Some(least), Some(most), Some(at), Some(reach)) = (
                                least.get_mut(axis),
                                most.get_mut(axis),
                                at.get(axis),
                                reach.get(axis),
                            ) {
                                *least = least.min(at - reach);
                                *most = most.max(at + reach);
                            }
                        }
                    }
                    let stands = least.iter().all(|least| least.is_finite());
                    let (middle, room) = if stands {
                        (
                            (
                                f64::midpoint(least[0], most[0]),
                                f64::midpoint(least[1], most[1]),
                                f64::midpoint(least[2], most[2]),
                            ),
                            (most[0] - least[0], most[1] - least[1], most[2] - least[2]),
                        )
                    } else {
                        (place, (0.0, 0.0, 0.0))
                    };
                    if let Some(lamp) = &group.lamp {
                        let about = room.0.hypot(room.2) / 2.0 + 0.9 * inner.size;
                        self.lamps.push(Lamp {
                            key: key.clone(),
                            at: (middle.0, middle.2),
                            high: middle.1 - room.1 / 2.0,
                            reach: (about, about),
                            colour: colour::calls(lamp, self.appearance, self.against)
                                .unwrap_or_else(|| colour::of(lamp, self.appearance)),
                            travel: travels(
                                motion,
                                crate::windows::composed::moving::Travel::USUAL,
                            ),
                        });
                    }
                    let named =
                        !self.backdrop && attrs.get().is_some_and(|said| said.name.is_some());
                    if mine.is_some() || named {
                        self.met(&key, attrs, written, group.press, middle, room);
                    }
                }
                Kind::Lamp(lamp) => {
                    if hidden {
                        continue;
                    }
                    // A light of its own: as strong at its middle as its paint is solid and
                    // it is said to be.
                    let mut colour = colour::of(&lamp.paint, self.appearance);
                    colour[3] *= lamp.strength.clamp(0.0, 4.0) * seen;
                    // Under a contrast theme it is a ring, whole wherever it is lit at all.
                    if let Some(ring) = colour::calls(&lamp.paint, self.appearance, self.against) {
                        colour = [ring[0], ring[1], ring[2], f64::from(colour[3] > 0.0)];
                    }
                    // A lamp in a group drawn at another size reaches that many times as far.
                    let reach = (lamp.reach.0 * frame.size, lamp.reach.1 * frame.size);
                    self.lamps.push(Lamp {
                        key: key.clone(),
                        at: (place.0, place.2),
                        high: place.1,
                        reach,
                        colour,
                        travel: travels(motion, crate::windows::composed::moving::Travel::USUAL),
                    });
                    let named =
                        !self.backdrop && attrs.get().is_some_and(|said| said.name.is_some());
                    if named {
                        let room = (2.0 * reach.0, 0.0, 2.0 * reach.1);
                        self.met(&key, attrs, written, None, place, room);
                    }
                }
                // Behind something else a word is not made: it is a thing to read, and what
                // lies behind her work is not read.
                _ if self.backdrop => {}
                kind => {
                    // A flat thing that lies at the ground or beneath it lies under the solids.
                    let under = matches!(stance, Stance::Flat) && place.1 <= 0.0;
                    let centred = Stood {
                        across: Some(Align::Center),
                        down: Some(Align::Center),
                        ..Stood::default()
                    };
                    let child = View {
                        attrs,
                        kind,
                        place: written,
                        listed: false,
                    };
                    // What answers no pointer lets one through to what stands behind it: the
                    // name written on a solid is where a hand lands first, and a press there
                    // is a press on the solid.
                    let passes = !child.answers_a_pointer();
                    self.flats.push(crate::windows::staged::Flat {
                        key,
                        // What stands higher above its page is painted over what stands
                        // lower, wherever each stands in the scene.
                        forward: forward(&child),
                        drawn: stand(child, self.lowering, centred),
                        place,
                        stance,
                        size,
                        under,
                        passes,
                        scaled: false,
                        gives: yields,
                    });
                }
            }
        }
    }
}

/// The corners between which a scene's solids and its flat things stand: what a scene that
/// says no measure of its own is fitted to its room by. None where nothing stands.
fn reach_of(
    bodies: &[crate::windows::composed::solids::Body],
    flats: &[crate::windows::staged::Flat],
) -> Option<([f64; 3], [f64; 3])> {
    let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut takes = |at: (f64, f64, f64), reach: (f64, f64, f64)| {
        for (axis, (at, reach)) in [(at.0, reach.0), (at.1, reach.1), (at.2, reach.2)]
            .into_iter()
            .enumerate()
        {
            if let (Some(least), Some(most)) = (least.get_mut(axis), most.get_mut(axis))
                && at.is_finite()
                && reach.is_finite()
            {
                *least = least.min(at - reach);
                *most = most.max(at + reach);
            }
        }
    };
    for body in bodies {
        takes(body.look.middle(), body.look.reach());
    }
    // Where solids stand, they alone say how large the place is: a name that comes over one
    // and goes does not make the whole place larger and smaller. A scene of flat things alone
    // is as large as where they stand.
    if bodies.is_empty() {
        for flat in flats.iter().filter(|flat| !flat.scaled) {
            takes(flat.place, (0.0, 0.0, 0.0));
        }
    }
    least
        .iter()
        .all(|least| least.is_finite())
        .then_some((least, most))
}

/// What tells the program where her hand has left a scene's camera: the camera itself, and how
/// the scene is seen from it, each to whichever the scene asked for.
fn told_of<M: 'static>(
    turned: Option<crate::view::SendsOf<crate::view::Camera, M>>,
    seen: Option<crate::view::SendsOf<crate::view::Framing, M>>,
    did: &Rc<dyn Fn(M)>,
) -> Option<crate::windows::composed::stage::Told> {
    if turned.is_none() && seen.is_none() {
        return None;
    }
    let did = Rc::clone(did);
    let told: crate::windows::composed::stage::Told = Rc::new(move |camera, framing| {
        if let Some(turned) = &turned {
            did(turned(camera));
        }
        if let Some(seen) = &seen {
            did(seen(framing));
        }
    });
    Some(told)
}

/// What tells the program that a scene's camera has come to rest, where the scene asks.
fn arrived_of<M: 'static>(
    rested: Option<crate::view::Sends<M>>,
    did: &Rc<dyn Fn(M)>,
) -> Option<crate::windows::composed::stage::Arrived> {
    let did = Rc::clone(did);
    rested.map(|rested| -> crate::windows::composed::stage::Arrived {
        Rc::new(move || did(rested()))
    })
}

/// What a scene's camera holds in sight, as the stage reckons with it: the two corners in
/// order, and no margin less than nothing.
fn framed_of(frames: crate::view::scene::Frames) -> crate::logic::scene::Framed {
    let corner = |a: f64, b: f64| (a.min(b), a.max(b));
    let (right, up, towards) = (
        corner(frames.least.0, frames.most.0),
        corner(frames.least.1, frames.most.1),
        corner(frames.least.2, frames.most.2),
    );
    crate::logic::scene::Framed {
        least: [right.0, up.0, towards.0],
        most: [right.1, up.1, towards.1],
        margins: (
            frames.margins.left.max(0.0),
            frames.margins.top.max(0.0),
            frames.margins.right.max(0.0),
            frames.margins.bottom.max(0.0),
        ),
    }
}

/// What lies beneath and about a scene's solids: its ground, what a shadow is drawn in and how
/// far it falls, and what marks the thing under her pointer.
fn around_of(
    ground: Option<&Paint>,
    shade: Option<f64>,
    light: Option<crate::view::Light>,
    plan: bool,
    appearance: Appearance,
) -> crate::windows::composed::solids::Around {
    use crate::windows::composed::colour;
    use crate::windows::composed::solids::{Around, REACH, REACH_ON_PLAN};
    // A shadow on a ground is that ground's own colour a step darker, which covers; on no
    // ground it is a darkening that lets the page through.
    let dark = appearance == Appearance::Dark;
    let contrast = matches!(appearance, Appearance::Contrast(_));
    let ground = ground.map(|ground| {
        let page = colour::theme(ThemeColor::Ground, appearance);
        // Under a contrast theme the ground is the theme's own, whatever the scene's is.
        if contrast {
            page
        } else {
            colour::laid(colour::of(ground, appearance), page)
        }
    });
    let shadow = match ground {
        Some(ground) => {
            let keeps = if dark { 0.62 } else { 0.86 };
            [ground[0] * keeps, ground[1] * keeps, ground[2] * keeps, 1.0]
        }
        None => [0.0, 0.0, 0.0, if dark { 0.34 } else { 0.14 }],
    };
    Around {
        ground,
        shade: shadow,
        contrast,
        // The stage says how thick a line is, which knows how near the camera stands.
        line: 0.0,
        mark: colour::mark(appearance),
        reach: shade.unwrap_or(if plan { REACH_ON_PLAN } else { REACH }),
        light: light.unwrap_or_default(),
        lit: light.is_some(),
    }
}

/// Things placed in depth: solids, which Windows' scene renderer draws, and flat things among
/// them, each a view in a square of its own that the scene's camera draws.
fn scene_of<M: 'static>(
    scene: crate::view::scene::SceneSpec<M>,
    motion: Option<crate::view::Motion>,
    name: Option<Rc<str>>,
    lowering: &Lowering<M>,
) -> Engine {
    use crate::windows::composed::colour;
    use crate::windows::staged::{Given, Staged};
    let appearance = APPEARANCE.get();
    let said = scene.unit.filter(|unit| unit.is_finite() && *unit > 0.0);
    let unit = said.unwrap_or(48.0);
    let mut sorted = Sorted {
        lowering,
        appearance,
        against: colour::against(scene.ground.as_ref()),
        unit,
        flats: Vec::new(),
        bodies: Vec::new(),
        lamps: Vec::new(),
        unkeyed: 0,
        backdrop: scene.backdrop,
    };
    sorted.stand_in(scene.children, Frame::SCENE, None, None);
    let Sorted {
        flats,
        bodies,
        lamps,
        unkeyed,
        ..
    } = sorted;
    let reach = said.is_none().then(|| reach_of(&bodies, &flats)).flatten();
    // A plan casts short where the scene says nothing: see `Scene::shade`.
    let plan = scene.camera.is_none() || scene.rise.is_some();
    let around = around_of(
        scene.ground.as_ref(),
        scene.shade,
        scene.light,
        plan,
        appearance,
    );
    let told = told_of(scene.turned, scene.seen, &lowering.did);
    let did = Rc::clone(&lowering.did);
    let viewed = scene
        .viewed
        .map(|viewed| -> crate::windows::composed::stage::Viewed {
            Rc::new(move |view| did(viewed(view)))
        });
    let arrived = arrived_of(scene.rested, &lowering.did);
    // A rectangle she pulls out on the ground is drawn in her accent, let through.
    let did = Rc::clone(&lowering.did);
    let span = scene
        .span
        .filter(|_| !scene.backdrop)
        .map(|(says, message)| {
            let accent = crate::windows::composed::colour::theme(ThemeColor::Accent, appearance);
            crate::windows::composed::stage::Spans {
                says,
                took: Rc::new(move |span| did(message(span))),
                colour: [accent[0], accent[1], accent[2], 0.3],
            }
        });
    // A scene is a plan unless it says its camera; one that says both is a plan seen from as
    // far off, and turned, as its camera says.
    let (camera, rise) = match (scene.camera, scene.rise) {
        (Some(camera), rise) => (camera, rise),
        (None, rise) => (
            crate::view::Camera::ABOVE,
            rise.or(Some(crate::logic::scene::RISE)),
        ),
    };
    Engine::component::<Staged>(Given {
        flats,
        bodies: bodies.into(),
        lamps: lamps.into(),
        camera,
        unit,
        told,
        // What stands behind something else is not turned by her hand either.
        still: scene.still || scene.backdrop,
        crosses: scene.crosses,
        clear: (
            scene.clear.left,
            scene.clear.top,
            scene.clear.right,
            scene.clear.bottom,
        ),
        around,
        eye: match (scene.eye, scene.lens) {
            (Some(pixels), _) => crate::logic::scene::Eye::Pixels(pixels),
            (None, Some(lens)) => crate::logic::scene::Eye::Lens(lens.as_degrees()),
            (None, None) => crate::logic::scene::Eye::default(),
        },
        rests: scene.rests,
        reach,
        viewed,
        arrived,
        // And a screen reader is told nothing of it.
        name: name.filter(|_| !scene.backdrop),
        frames: scene.frames.map(framed_of),
        rise,
        unkeyed,
        span,
        // How the scene is brought to another camera, where it says: a motion that travels
        // nothing brings it there at once.
        brought: motion.map(|motion| {
            crate::windows::composed::moving::Travel::of(
                motion.travel.unwrap_or_default(),
                motion.ease.0,
            )
        }),
    })
}

/// Rows built only as Windows shows them: Windows' own list, which keeps its keys, its choosing
/// and its mark of the keyboard.
fn list_of<M: 'static>(
    list: crate::view::list::ListSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    use windows_reactor::{ListView, VirtualSource};
    let (row, rows) = (Rc::clone(&list.row), lowering.clone());
    // A row is known by its place, so the rows in sight are drawn anew at each drawing and no
    // row's key is asked for but when the list's length changes.
    let source = VirtualSource::new(
        0,
        list.len,
        |at| at as u64,
        move |at| {
            let built = row(at);
            // A row is called by its words, as a screen reader says it on coming to it.
            let named = built.attrs.get().is_some_and(|said| said.name.is_some());
            let mut words = String::new();
            if !named {
                crate::outline::words_of(&built, &mut words);
            }
            let drawn = view(built, &rows);
            if words.is_empty() {
                drawn
            } else {
                drawn.common(|row| row.automation_name(words))
            }
        },
    );
    let made = ListView::new().virtual_source(source);
    listed(made, list, id, lowering)
}

/// A list of Windows' own, chosen from, pressed, opened and copied as `list` says.
fn listed<M: 'static>(
    mut made: windows_reactor::ListView,
    list: crate::view::list::ListSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    use windows_reactor::ListViewSelectionMode;
    made = match (&list.selection, &list.press) {
        (Some(_), _) => made.selection_mode(ListViewSelectionMode::Extended),
        (None, _) => made.selection_mode(ListViewSelectionMode::None),
    };
    if let Some(press) = list.press {
        let pressed = Rc::clone(&lowering.pressed);
        made = made.on_item_invoked(Callback::new(
            move |row: windows_reactor::ItemInvokedInfo| pressed(press(row.index)),
        ));
    }
    let made = match id {
        Some(id) => crate::windows::arrive::place_at(id.clone(), made, id.at()).into(),
        None => made.into(),
    };
    let Some(chosen) = list.selection else {
        return made;
    };
    let did = Rc::clone(&lowering.did);
    let select = list.select.map(|select| -> crate::windows::list::Selected {
        let did = Rc::clone(&did);
        Rc::new(move |chosen| did(select(chosen)))
    });
    let pressed = Rc::clone(&lowering.pressed);
    let open = list
        .open
        .map(|open| -> crate::windows::list::AtRow { Rc::new(move |at| pressed(open(at))) });
    made.setting(crate::windows::list::Listed {
        chosen,
        select,
        open,
        copy: list.copy,
    })
}

thread_local! {
    /// How many tables the drawing being made has drawn: each is told from the others by its
    /// place among them.
    static TABLES: Cell<u32> = const { Cell::new(0) };
}

/// The room between two columns of a table, so that a figure at one column's end never meets
/// the words that begin the next.
const BETWEEN: f64 = 16.0;

/// Rows she reads across under heads: Windows' own list with its heads above it, which the
/// crate's peers have Windows read as one table.
fn table_of<M: 'static>(
    table: crate::view::table::TableSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    use crate::windows::xaml::table as peers;
    use windows_reactor::{ListView, VirtualSource};
    let tag: Rc<str> = Rc::from(format!("pamba-table-{}", TABLES.replace(TABLES.get() + 1)));
    let whole = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    peers::name_list_table(&tag, whole(table.list.len), whole(table.columns.len()));
    let tracks: Vec<GridLength> = table
        .columns
        .iter()
        .map(|column| match column.track {
            Track::Fixed(width) => GridLength::Pixel(width),
            Track::Fill(share) => GridLength::Star(share),
            // A column as wide as its widest cell would stand differently in each row.
            Track::Fit => GridLength::Star(1.0),
        })
        .collect();
    let figures: Rc<[bool]> = table.columns.iter().map(|column| column.figures).collect();
    let heads: Vec<Engine> = (0..)
        .zip(table.columns)
        .map(|(at, column)| head_of(column, &tag, at, lowering))
        .collect();
    let (cells, rows, row_tag, row_tracks) = (
        table.cells,
        lowering.clone(),
        Rc::clone(&tag),
        tracks.clone(),
    );
    let source = VirtualSource::new(
        0,
        table.list.len,
        |at| at as u64,
        move |at| {
            let mut said = Vec::with_capacity(figures.len());
            let drawn: Vec<Engine> = (0..)
                .zip(cells(at))
                .zip(figures.iter())
                .map(|((column, cell), figures)| {
                    let mut words = String::new();
                    crate::outline::words_of(&cell, &mut words);
                    let stood = Stood {
                        column: Some(column),
                        across: figures.then_some(Align::End),
                        down: Some(Align::Center),
                        ..Stood::default()
                    };
                    let mark = peers::cell_tag(&row_tag, column);
                    let drawn = stand(cell, &rows, stood).common(|cell| {
                        let cell = cell.automation_id(mark);
                        if words.is_empty() {
                            cell
                        } else {
                            cell.automation_name(&*words)
                        }
                    });
                    said.push(words);
                    drawn
                })
                .collect();
            Engine::from(
                Grid::new()
                    .columns(row_tracks.clone())
                    .column_spacing(BETWEEN)
                    .automation_name(said.join(", "))
                    .children(drawn),
            )
        },
    );
    // A list's rows stand in from its edge by Windows' own measure, and its heads with them.
    let header = Grid::new()
        .columns(tracks)
        .column_spacing(BETWEEN)
        .margin(Thickness::new(16.0, 0.0, 12.0, 4.0))
        .children(heads);
    let made = ListView::new()
        .automation_id(&*tag)
        .header(header)
        .virtual_source(source);
    listed(made, table.list, id, lowering)
}

/// The head of a table's column: a press where the program orders by it, and words alone where
/// not, with the mark of its order beside them.
fn head_of<M: 'static>(
    column: crate::view::Column<M>,
    tag: &str,
    at: i32,
    lowering: &Lowering<M>,
) -> Engine {
    let secondary = || brush(&Paint::Theme(ThemeColor::TextSecondary));
    let words = TextBlock::new()
        .text(&*column.head)
        .font_size(12.0)
        .foreground(secondary());
    let content: Engine = match column.sorted {
        None => words.into(),
        Some(sorted) => {
            let mark = FontIcon::new()
                .glyph(match sorted {
                    crate::view::Sorted::Up => "\u{E70E}",
                    crate::view::Sorted::Down => "\u{E70D}",
                })
                .font_size(10.0)
                .foreground(secondary())
                .grid_column(1);
            Grid::new()
                .columns([GridLength::Auto, GridLength::Auto])
                .column_spacing(4.0)
                .children([words.into(), mark.into()])
                .into()
        }
    };
    let name = column.name.unwrap_or(column.head);
    let mark = crate::windows::xaml::table::head_tag(tag, at);
    let side = if column.figures {
        HorizontalAlignment::Right
    } else {
        HorizontalAlignment::Left
    };
    let made: Engine = match column.press {
        Some(press) => {
            let pressed = Rc::clone(&lowering.pressed);
            windows_reactor::Button::new()
                .content(content)
                .style(windows_reactor::ButtonStyle::Subtle)
                .resource_overrides(
                    windows_reactor::ResourceOverrides::new()
                        .set("ButtonPadding", Thickness::new(0.0, 2.0, 0.0, 2.0)),
                )
                .padding(Thickness::new(0.0, 2.0, 0.0, 2.0))
                .on_click(Callback::new(move |()| pressed(press())))
                .into()
        }
        None => content,
    };
    made.common(|head| {
        head.automation_name(&*name)
            .automation_id(mark)
            .grid_column(at)
            .horizontal_alignment(side)
            .vertical_alignment(VerticalAlignment::Center)
    })
}

/// Things placed by measure: a panel of the crate's own, given where each child stands in the
/// plan's units, which it lays by itself.
fn plan_of<M: 'static>(
    plan: crate::view::plan::PlanSpec<M>,
    takes: Option<&crate::view::Accepts<M>>,
    lowering: &Lowering<M>,
) -> Engine {
    use crate::logic::plan::{Placed, Sight};
    let mut places = Vec::with_capacity(plan.children.len());
    let mut children = Vec::with_capacity(plan.children.len());
    let mut given = HashSet::new();
    for mut child in plan.children {
        // Its least size and the room around it are the plan's to lay by, in effective pixels,
        // and no part of what the child says of itself.
        let place = child
            .attrs
            .0
            .as_deref_mut()
            .map_or_else(Placed::default, |said| {
                let inset = said.margin.take().unwrap_or(Edges::NONE);
                Placed {
                    at: said.at.unwrap_or((0.0, 0.0)),
                    extent: said.extent,
                    least: (
                        said.min_width.take().unwrap_or(0.0),
                        said.min_height.take().unwrap_or(0.0),
                    ),
                    inset: (inset.left, inset.top, inset.right, inset.bottom),
                    pinned: said.pinned,
                }
            });
        // A child that reaches a stated length fills it, unless it says where it stands in it.
        let stood = if place.extent.is_some() {
            Stood {
                across: Some(Align::Fill),
                down: Some(Align::Fill),
                ..Stood::default()
            }
        } else {
            Stood::default()
        };
        places.push(place);
        let key = keyed(key_of(&child), &child.place, &mut given);
        children.push(KeyedView::new(key, stand(child, lowering, stood)));
    }
    let did = Rc::clone(&lowering.did);
    let press = plan.press.map(|press| -> crate::windows::plan::Pressed {
        // A press on the plan's own ground is a press of hers as any other is.
        let pressed = Rc::clone(&lowering.pressed);
        Rc::new(move |at| pressed(press(at)))
    });
    let viewed = plan
        .viewed
        .map(|viewed| -> Rc<dyn Fn(crate::view::PlanView)> {
            Rc::new(move |view| did(viewed(view)))
        });
    let made = windows_reactor::Element::new(crate::windows::plan::KIND)
        .keyed_children(children)
        .setting(crate::windows::plan::Planned {
            placed: places.into(),
            sight: Sight {
                scale: plan.scale,
                origin: plan.origin,
            },
            zoom_across: plan.zoom_across,
            zoom_down: plan.zoom_down,
            pans: plan.pans,
            press,
            viewed,
        });
    match takes {
        Some(takes) => made.setting(accepting(takes, lowering, true)),
        None => made,
    }
}

/// A ground with an edge, beneath what it holds, over what it casts on its page: its shadow
/// and its lamp, which an element behind it draws, so that a surface that comes to stand above
/// its page, or lies flush again, stays the element it was.
fn surface_of<M: 'static>(
    spec: crate::view::surface::SurfaceSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    use crate::windows::composed::cast::{Cast, Fall, of_depth};
    use crate::windows::composed::colour;
    let surface = spec.surface;
    let appearance = APPEARANCE.get();
    let contrast = matches!(appearance, Appearance::Contrast(_));
    // Where the program asked for square corners, a surface's are square: see `plain`.
    let corners = if plain() { 0.0 } else { surface.corners };
    let mut border = Border::new()
        .corner_radius(CornerRadius::uniform(corners))
        .padding(thickness(surface.padding))
        .content(view_of(spec.content, lowering));
    let stands = surface.depth.is_finite() && surface.depth > 0.0 || surface.shadow.is_some();
    // What a surface casts would show through a ground that lets the page through: one that
    // casts is drawn in the same colour made solid.
    let solid = surface.ground.map(|ground| {
        let page = colour::theme(ThemeColor::Ground, appearance);
        colour::laid(colour::of(&ground.into(), appearance), page)
    });
    // Under a contrast theme a ground of the program's own colour is the theme's ground with
    // the theme's edge about it: she asked for her theme's colours, and words on a colour
    // that is none of them are read only on a plate Windows lays behind each.
    let own_ground = contrast
        && matches!(
            surface.ground,
            Some(
                crate::view::surface::SurfacePaint::Color(_)
                    | crate::view::surface::SurfacePaint::Colors(..)
            )
        );
    if let Some(ground) = surface.ground {
        border = border.background(match solid {
            _ if own_ground => brush(&Paint::Theme(ThemeColor::Ground)),
            Some(solid) if !contrast && (stands || surface.lamp.is_some()) => {
                Brush::Solid(colour::engine(solid))
            }
            _ => brush(&ground.into()),
        });
    }
    match (surface.edge, contrast) {
        // Under a contrast theme nothing is cast: what stands above its page has a heavier
        // edge the higher it stands, and what has a lamp the heaviest, in the theme's colour
        // for what stands out.
        (edge, true) if stands || surface.lamp.is_some() || own_ground => {
            let thick = edge.map_or(0.0, |(_, thick)| thick);
            let (paint, heavy) = if surface.lamp.is_some() {
                (ThemeColor::Accent, 3.0)
            } else {
                (
                    ThemeColor::Text,
                    1.0 + (surface.depth / 12.0).clamp(0.0, 2.0),
                )
            };
            border = border
                .border_brush(brush(&Paint::Theme(paint)))
                .border_thickness(Thickness::uniform(thick.max(heavy)));
        }
        (Some((edge, thick)), _) => {
            border = border
                .border_brush(brush(&edge.into()))
                .border_thickness(Thickness::uniform(thick));
        }
        (None, _) => {}
    }
    let drawn: Engine = match id {
        Some(id) => known(id, border),
        None => border.into(),
    };
    let dark = appearance == Appearance::Dark;
    let shadow = match surface.shadow {
        Some(shadow) => {
            let stated = shadow
                .color
                .map_or([0.0, 0.0, 0.0, if dark { 0.42 } else { 0.22 }], |color| {
                    colour::of(&Paint::Color(color), appearance)
                });
            Some(Fall {
                offset: shadow.offset,
                soft: shadow.soft,
                beyond: 0.0,
                colour: stated,
            })
        }
        None => of_depth(surface.depth, dark),
    };
    let lamp = surface.lamp.map(|(paint, reach)| Fall {
        offset: (0.0, 0.0),
        // Half of a blur falls within what casts it: a light that is to be seen `reach` beyond
        // the edge is cast by a shape a third of the way out.
        soft: reach,
        beyond: reach / 3.0,
        colour: colour::of(&paint.into(), appearance),
    });
    let cast = Cast {
        shadow: shadow.filter(|_| !contrast),
        lamp: lamp.filter(|_| !contrast),
        ground: solid.unwrap_or_else(|| colour::theme(ThemeColor::Ground, appearance)),
        corners,
    };
    // What comes to stand higher is seen to rise: once, and then it rests at its own size.
    let rises = crate::windows::composed::moving::Rises(
        surface.depth.max(0.0) + if surface.lamp.is_some() { 1.0 } else { 0.0 },
    );
    Grid::new()
        .keyed_children([
            KeyedView::new("cast", Border::new().setting(cast).setting(rises)),
            KeyedView::new("face", drawn.setting(rises)),
        ])
        .into()
}

/// `view` as the engine draws it, as the one thing another holds.
fn view_of<M: 'static>(view: View<M>, lowering: &Lowering<M>) -> Engine {
    stand(view, lowering, Stood::default())
}

/// `control` as the control the program calls `id`.
fn known(id: crate::view::Id, control: impl Nameable) -> Engine {
    let at = id.at();
    named_at(id, control, at)
}

/// `made`, as the place the program calls `id` where it calls it anything: what it asks to be
/// brought into sight, and where the keyboard goes to the first thing inside that takes it.
fn placed(id: Option<crate::view::Id>, made: Engine) -> Engine {
    match id {
        Some(id) => crate::windows::arrive::place_at(id.clone(), made, id.at()).into(),
        None => made,
    }
}

/// What a screen reader calls a control, and what it says more of it.
struct Called {
    name: Option<Box<str>>,
    more: Option<Box<str>>,
}

/// What a screen reader says more of a control: what the window shows of it, such as what is
/// wrong in a field, and then what the program says.
fn more_of(shown: Option<&str>, description: Option<&str>) -> Option<Box<str>> {
    match (shown, description) {
        (Some(shown), Some(description)) => Some(format!("{shown} {description}").into()),
        (shown, description) => shown.or(description).map(Box::from),
    }
}

/// A field she types in.
fn text_field<M: 'static>(
    field: crate::view::control::TextFieldSpec<M>,
    called: &Called,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    // Enter in a field of one line is the field's own press. What it means is also kept by the
    // field's id, for an Enter she strikes before the keyboard has come.
    let submit = field.submit.clone().filter(|_| !field.lines);
    if let (Some(id), Some(submit)) = (&id, &submit) {
        let (entered, submit) = (Rc::clone(&lowering.entered), Rc::clone(submit));
        ENTERED.with_borrow_mut(|kept| {
            kept.insert(
                id.clone(),
                Rc::new(move |control| entered(submit(), control)),
            );
        });
    }
    let wrong = field.error.clone();
    // A field that offers hears her Enter from Windows' own box, with the text as it then stands.
    let offering = field.offers.is_some() && !field.secret;
    let by_key = submit.clone().filter(|_| !offering);
    let made = if offering {
        offering_box(field, called, id, submit, lowering)
    } else if field.secret {
        secret_box(field, called, id, lowering)
    } else {
        text_box(field, called, id, lowering)
    };
    // Enter in a field of one line is the field's own press. The field stands in the same two
    // elements whether or not it has a press or anything wrong, so that neither appearing takes
    // the keyboard from it.
    let pressed = Rc::clone(&lowering.pressed);
    let made = Border::new()
        .on_key_down(RoutedCallback::new(move |key: KeyEventInfo| {
            let taken = key.key == VirtualKey::ENTER && !key.status.was_down;
            match (&by_key, taken) {
                (Some(submit), true) => {
                    pressed(submit());
                    true
                }
                _ => false,
            }
        }))
        .content(made);
    let mut parts = vec![KeyedView::new("field", made)];
    parts.extend(wrong.as_deref().map(wrong_beneath));
    // The box takes whatever height the field is given beyond what it needs, so that a field
    // of several lines is as high as the program says; what is wrong keeps its own.
    Grid::new()
        .rows([GridLength::STAR, GridLength::Auto])
        .row_spacing(if wrong.is_some() { 4.0 } else { 0.0 })
        .keyed_children(parts)
        .into()
}

/// What tells the program each change of a field's text.
fn told_changes<M: 'static>(
    change: Option<crate::view::SendsOf<String, M>>,
    lowering: &Lowering<M>,
) -> Option<Callback<Rc<str>>> {
    change.map(|change| {
        let did = Rc::clone(&lowering.did);
        Callback::new(move |text: Rc<str>| did(change(text.to_string())))
    })
}

/// A field whose text is hidden: Windows' own box for a password.
fn secret_box<M: 'static>(
    field: crate::view::control::TextFieldSpec<M>,
    called: &Called,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let mut control = PasswordBox::new().password(&*field.value);
    if let Some(label) = field.label.as_deref() {
        control = control.header(label);
    }
    if let Some(words) = &field.placeholder {
        control = control.placeholder_text(words);
    }
    if let Some(name) = &called.name {
        control = control.automation_name(name);
    }
    if let Some(more) = &called.more {
        control = control.automation_help_text(more);
    }
    if let Some(changed) = told_changes(field.change, lowering) {
        control = control.on_password_changed(changed);
    }
    match id {
        Some(id) => known(id, control),
        None => control.into(),
    }
}

/// A field of one line or of several: Windows' own text box.
fn text_box<M: 'static>(
    field: crate::view::control::TextFieldSpec<M>,
    called: &Called,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let mut control = TextBox::new()
        .text(&*field.value)
        .is_read_only(field.read_only)
        // A field of one line holds a name, a code or a time, which no dictionary knows; one of
        // several holds prose.
        .is_spell_check_enabled(field.lines);
    if plain() {
        control = control.corner_radius(CornerRadius::uniform(0.0));
    }
    if field.lines {
        control = control
            .accepts_return(true)
            .text_wrapping(TextWrapping::Wrap);
    }
    if let Some(label) = field.label.as_deref() {
        control = control.header(label);
    }
    if let Some(words) = &field.placeholder {
        control = control.placeholder_text(words);
    }
    if let Some(name) = &called.name {
        control = control.automation_name(name);
    }
    if let Some(more) = &called.more {
        control = control.automation_help_text(more);
    }
    if let Some(changed) = told_changes(field.change, lowering) {
        control = control.on_text_changed(changed);
    }
    match id {
        Some(id) => known(id, control),
        None => control.into(),
    }
}

/// A field that offers what she may mean: Windows' own box that suggests, told which offer she
/// takes and what she submits by [`offers`](crate::windows::offers).
fn offering_box<M: 'static>(
    field: crate::view::control::TextFieldSpec<M>,
    called: &Called,
    id: Option<crate::view::Id>,
    submit: Option<crate::view::Sends<M>>,
    lowering: &Lowering<M>,
) -> Engine {
    let offers = field.offers.unwrap_or_else(|| Rc::from(Vec::new()));
    let mut control = windows_reactor::AutoSuggestBox::new()
        .text(&*field.value)
        .items_source(offers.iter().map(|words| Rc::<str>::from(&**words)));
    if let Some(label) = field.label.as_deref() {
        control = control.header(label);
    }
    if let Some(words) = &field.placeholder {
        control = control.placeholder_text(words);
    }
    if let Some(name) = &called.name {
        control = control.automation_name(name);
    }
    if let Some(more) = &called.more {
        control = control.automation_help_text(more);
    }
    if let Some(changed) = told_changes(field.change, lowering) {
        control = control.on_text_changed(changed);
    }
    let took = field.pick.map(|pick| -> Rc<dyn Fn(usize)> {
        let pressed = Rc::clone(&lowering.pressed);
        Rc::new(move |at| {
            if let Some(message) = pick(at) {
                pressed(message);
            }
        })
    });
    let submitted = submit.map(|submit| -> Rc<dyn Fn()> {
        let pressed = Rc::clone(&lowering.pressed);
        Rc::new(move || pressed(submit()))
    });
    let made = match id {
        Some(id) => known(id, control),
        None => control.into(),
    };
    made.setting(crate::windows::offers::Offering {
        offers,
        took,
        submitted,
    })
    .setting(crate::windows::offers::Told {
        name: called.name.clone(),
        more: called.more.clone(),
    })
}

/// What is wrong in a field, as it stands beneath the field: in Windows' colour for what is
/// wrong, with a sign that says so without colour, and said by a screen reader as it appears.
fn wrong_beneath(wrong: &str) -> KeyedView {
    let sign = FontIcon::new()
        .glyph("\u{E783}")
        .font_size(14.0)
        .foreground(ThemeBrush::SystemCritical)
        .vertical_alignment(VerticalAlignment::Top)
        .margin(Thickness::new(0.0, 2.0, 0.0, 0.0));
    let words = TextBlock::new()
        .text(wrong)
        .font_size(12.0)
        .foreground(ThemeBrush::SystemCritical)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(windows_reactor::AutomationLiveSetting::Assertive)
        .grid_column(1);
    let said = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(6.0)
        .grid_row(1)
        .keyed_children([KeyedView::new("sign", sign), KeyedView::new("words", words)]);
    KeyedView::new("wrong", said)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use windows_reactor::{Brush, Color, nameless};

    use super::{Appearance, Lowering, appears, brush, keyed, view};
    use crate::Outline;
    use crate::view::{
        Element as _, Key, Paint, ThemeColor, View, button, column, row, secret_field, text,
        text_field,
    };
    use crate::windows::contrast::{Contrast, Page, Pair};

    fn drawn(given: View<()>) -> windows_reactor::View {
        view(
            given,
            &Lowering::new(&crate::windows::host::Messages::windowless()),
        )
    }

    /// A chart's bar and a ring are drawn with it, and stand on the window's ground.
    #[test]
    fn the_accent_and_what_stands_on_it_are_a_contrast_themes_own_pair() {
        let of = |lightness| Color::rgb(lightness, lightness, lightness);
        let pair = |ground, words| Pair {
            ground: of(ground),
            words: of(words),
        };
        let theme = Contrast {
            page: Page {
                ground: of(0),
                words: of(255),
                link: of(200),
                inactive: of(100),
            },
            control: pair(10, 250),
            highlight: pair(180, 20),
        };
        appears(Appearance::Contrast(theme));
        let [drawn, on_it] =
            [ThemeColor::Accent, ThemeColor::OnAccent].map(|colour| brush(&Paint::Theme(colour)));
        appears(Appearance::Light);
        assert_eq!(drawn, Brush::Solid(theme.highlight.ground));
        assert_eq!(on_it, Brush::Solid(theme.highlight.words));
    }

    /// The engine ends the program where two children of one parent hold one key.
    #[test]
    fn a_key_two_children_give_is_the_first_ones_and_the_second_stands_by_its_place() {
        let mut given = HashSet::new();
        let key = Key::from("asha");
        let children = [Some(&key), Some(&key), None].into_iter().zip(0..);
        let keys: Vec<_> = children
            .map(|(key, at)| keyed(key, &crate::view::Place(vec![at]), &mut given))
            .collect();
        let apart: HashSet<_> = keys.iter().collect();
        assert_eq!(apart.len(), keys.len(), "{keys:?}");
    }

    #[test]
    fn a_control_the_outline_calls_by_a_name_is_called_so_by_a_screen_reader() {
        let named = || -> [View<()>; 5] {
            [
                text_field("").name("Search").into(),
                secret_field("").name("Password").into(),
                text_field("").label("Name").into(),
                button(row((text("Save"), text("Ctrl+S"))))
                    .on_press(())
                    .into(),
                button(column(())).on_press(()).name("More").into(),
            ]
        };
        for (given, again) in named().into_iter().zip(named()) {
            assert_eq!(Outline::of_view(&given).problems(), []);
            assert_eq!(nameless(&drawn(again)), []);
        }
    }
}
