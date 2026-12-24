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
use crate::windows::drawn::moved::{Perspective, Posed, Travelling};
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
        // What cannot be drawn in colours that run takes the first of them.
        Paint::Gradient(gradient) => Brush::Solid(
            gradient
                .stops
                .first()
                .map_or(EngineColor::transparent(), |(_, first)| colour(*first)),
        ),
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
}

/// What every view takes, written to the element `engine` declares.
/// `lift` is how far its kind stands it above what is beneath it.
fn common<M: 'static>(
    engine: Engine,
    attrs: Option<&AttrSet<M>>,
    stood: Stood,
    lift: f64,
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
    // up to its most.
    let capped = match (said.max_width.filter(|_| said.width.is_none()), wants) {
        (Some(most), None | Some(Align::Start)) => Some((most, false)),
        (Some(most), Some(Align::End)) => Some((most, true)),
        _ => None,
    };
    // Windows stands a thing of a stated size in the middle of a larger room. A program that
    // states a size and no place means the start, where every other thing there stands.
    let align_x = match capped {
        Some(_) => None,
        None => wants.or(said.width.map(|_| Align::Start)),
    };
    let shortened = said.height.is_some() || said.max_height.is_some();
    let align_y = said
        .align_y
        .or(stood.down)
        .or(shortened.then_some(Align::Start));
    let nothing = attrs.is_none()
        && lift <= 0.0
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
    let engine = match (said.transform, lift > 0.0) {
        (None, false) => engine,
        (transform, _) => engine.setting(Posed {
            transform: transform.unwrap_or_default(),
            lift,
        }),
    };
    let engine = match said.motion {
        Some(motion) => engine.setting(Travelling(motion)),
        None => engine,
    };
    let engine = match said.perspective {
        Some(eye) => engine.setting(Perspective { eye }),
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
    let engine = match &said.accepts {
        Some(accepts) => {
            let (accepts, did) = (Rc::clone(accepts), Rc::clone(&lowering.did));
            engine.setting(crate::windows::accepting::Accepting(Rc::new(
                move |carried: &dyn std::any::Any| {
                    let did = Rc::clone(&did);
                    accepts(carried)
                        .map(|message| -> Box<dyn FnOnce()> { Box::new(move || did(message)) })
                },
            )))
        }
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
    element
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
    let menu = attrs.as_deref_mut().and_then(|said| said.menu.take());
    let flyout = attrs.as_deref_mut().and_then(|said| said.flyout.take());
    let opens = menu.is_some();
    // One press does one thing: a button with a press of its own opens its menu as any other view
    // does.
    let presses = matches!(&kind, Kind::Button(button) if button.press.is_some());
    let said = attrs.as_deref();
    let id = said.and_then(|said| said.id.clone());
    let mut lift = 0.0;
    // The press of a button she can also move is heard with the drag, which knows the one from
    // the other.
    let mut moved_press = None;
    let made = match kind {
        // A solid is drawn by the scene it stands in, face by face: alone it is nothing.
        Kind::Empty | Kind::Solid(_) => Border::new().width(0.0).height(0.0).into(),
        Kind::Shape(shape) => {
            let drawn = crate::windows::drawn::shape::lowered(*shape);
            let named = said.is_some_and(|said| said.name.is_some());
            placed(id, if named { picture(drawn) } else { drawn })
        }
        Kind::Plan(plan) => placed(id, plan_of(*plan, lowering)),
        Kind::Scene(scene) => placed(id, scene_of(*scene, lowering)),
        Kind::Text(text) => placed(id, words(&text)),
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
        Kind::Surface(spec) => {
            lift = spec.surface.depth;
            surface_of(*spec, id, lowering)
        }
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
    common(made, said, stood, lift, lowering, moved_press)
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
fn words(text: &crate::view::text::TextSpec) -> Engine {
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
    block.into()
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
        // own setting of it does not do.
        crate::view::ButtonStyle::Bare => control
            .style(windows_reactor::ButtonStyle::Subtle)
            .resource_overrides(square(
                windows_reactor::ResourceOverrides::new()
                    .set("ButtonPadding", Thickness::uniform(0.0)),
            ))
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
            Stood {
                column: Some(index),
                // What stands beside other things stands in the middle of their height.
                down: Some(line.across.unwrap_or(Align::Center)),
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

/// Where a thing of a scene stands: to her right, up and towards her, in the scene's units.
type Spot = (f64, f64, f64);

/// What stands in a scene: a view, or one face of a solid with what it is made of and, on its
/// first face, what the solid is called.
enum Standing<M> {
    View(View<M>),
    Face(crate::logic::scene::Face, Paint, Option<Box<str>>),
}

/// One face of a solid, drawn flat at its own size: its paint, and over it as much shade as it
/// does not take of the scene's light. Under a contrast theme it is its paint alone with an
/// edge, since a shade would take from the contrast she asked for.
fn face_of(
    face: &crate::logic::scene::Face,
    paint: &Paint,
    light: f64,
    unit: f64,
    called: Option<Box<str>>,
) -> Engine {
    let unit = if unit.is_finite() && unit > 0.0 {
        unit
    } else {
        48.0
    };
    let (wide, high) = (face.size.0 * unit, face.size.1 * unit);
    let corners = CornerRadius::uniform(if face.round { wide / 2.0 } else { 0.0 });
    let contrast = matches!(APPEARANCE.get(), Appearance::Contrast(_));
    let mut body = Border::new()
        .width(wide)
        .height(high)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .corner_radius(corners)
        .background(brush(paint));
    if contrast {
        body = body
            .border_brush(brush(&Paint::Theme(ThemeColor::Text)))
            .border_thickness(Thickness::uniform(1.0));
    } else {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a share of light is held between nought and one"
        )]
        let shade = ((1.0 - light.clamp(0.0, 1.0)) * 0.7 * 255.0) as u8;
        body = body.content(
            Border::new()
                .corner_radius(corners)
                .background(Brush::Solid(EngineColor::argb(shade, 0, 0, 0))),
        );
    }
    match called {
        Some(called) => picture(body.into()).common(|solid| solid.automation_name(&*called)),
        None => body.into(),
    }
}

/// The side of the square a thing of a scene stands in the middle of, which lets it be turned
/// and placed about its own centre before Windows has measured it.
const AROUND: f64 = 4096.0;

/// Things placed in depth: each stands in the middle of a square of its own at the scene's
/// centre and is drawn by a matrix that turns, places and narrows it, the nearer over the
/// further.
fn scene_of<M: 'static>(scene: crate::view::scene::SceneSpec<M>, lowering: &Lowering<M>) -> Engine {
    use crate::logic::scene::Seen;
    use crate::windows::scene::{Spotted, Turning};
    let seen = Seen::new(scene.camera, scene.unit);
    // What stands in the scene, each with the place it is ranked by: a view as it is, and a
    // solid as each of its faces.
    let mut stand_in: Vec<(windows_reactor::Key, Spot, Standing<M>)> = Vec::new();
    // How far the farthest corner of each stands, which they are painted in the order of.
    let mut farthest: Vec<f64> = Vec::new();
    let mut given = HashSet::new();
    for child in scene.children {
        let key = keyed(key_of(&child), &child.place, &mut given);
        let said = child.attrs.get();
        let spot = said.and_then(|said| said.spot).unwrap_or((0.0, 0.0, 0.0));
        if let Kind::Solid(solid) = &child.kind {
            let name = said.and_then(|said| said.name.clone());
            let faces = match solid.form {
                crate::view::scene::Form::Block(wide, high, deep) => {
                    crate::logic::scene::block(spot, (wide, high, deep)).to_vec()
                }
                crate::view::scene::Form::Cylinder(radius, high) => {
                    crate::logic::scene::cylinder(spot, radius, high)
                }
            };
            for (at, face) in faces.into_iter().enumerate() {
                // The solid is called by its first face, which is its top.
                let called = name.clone().filter(|_| at == 0);
                let size = (face.size.0 * scene.unit, face.size.1 * scene.unit);
                farthest.push(seen.farthest(face.spot, face.stance, size));
                // Each face of a solid stands where the solid does, by its number.
                let key = windows_reactor::Key::from(format!("{key:?} {at}"));
                stand_in.push((
                    key,
                    face.spot,
                    Standing::Face(face, solid.paint.clone(), called),
                ));
            }
        } else {
            // A view is as large as it says it is; one that says nothing is ranked by
            // its middle.
            let size = said.map_or((0.0, 0.0), |said| {
                (said.width.unwrap_or(0.0), said.height.unwrap_or(0.0))
            });
            let stance = said.map_or_default(|said| said.stance);
            farthest.push(seen.farthest(spot, stance, size));
            stand_in.push((key, spot, Standing::View(child)));
        }
    }
    // Each thing's rank by how far its farthest corner stands: the farthest is painted first.
    let mut nearness: Vec<(usize, f64)> = farthest.iter().copied().enumerate().collect();
    nearness.sort_by(|one, other| one.1.total_cmp(&other.1));
    let mut ranks = vec![0_i32; nearness.len()];
    for (rank, (at, _)) in nearness.iter().enumerate() {
        if let Some(held) = ranks.get_mut(*at) {
            *held = i32::try_from(rank).unwrap_or(i32::MAX);
        }
    }
    let half = AROUND / 2.0;
    // A canvas alone lets a thing be larger than its room uncut.
    let things: Vec<KeyedView> = stand_in
        .into_iter()
        .enumerate()
        .map(|(at, (key, spot, standing))| {
            let (stance, shown, takes, drawn) = match standing {
                Standing::View(child) => {
                    let stance = child.attrs.get().map_or_default(|said| said.stance);
                    let stood = Stood {
                        across: Some(Align::Center),
                        down: Some(Align::Center),
                        ..Stood::default()
                    };
                    (stance, true, true, stand(child, lowering, stood))
                }
                Standing::Face(face, paint, called) => {
                    let shown = seen.faces_her(face.spot, face.stance);
                    let light = seen.light(face.stance);
                    let drawn = face_of(&face, &paint, light, scene.unit, called);
                    (face.stance, shown, false, drawn)
                }
            };
            // About the square's middle, where the thing's own centre stands.
            let matrix = crate::logic::scene::about_middle(&seen.matrix(spot, stance), half);
            // What stands at her eye or behind it, and a face turned from her, is not drawn
            // and takes no press.
            let seen_at_all = shown && seen.scale(spot).is_some();
            let thing = Grid::new()
                .width(AROUND)
                .height(AROUND)
                .canvas_left(-half)
                .canvas_top(-half)
                .canvas_z_index(ranks.get(at).copied().unwrap_or(0))
                .opacity(if seen_at_all { 1.0 } else { 0.0 })
                .is_hit_test_visible(seen_at_all && takes)
                .children([drawn])
                .setting(Spotted(matrix));
            KeyedView::new(key, thing)
        })
        .collect();
    let centre = windows_reactor::Canvas::new()
        .width(0.0)
        .height(0.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(things);
    let did = Rc::clone(&lowering.did);
    let turned = scene.turned.map(|turned| -> crate::windows::scene::Turns {
        Rc::new(move |camera| did(turned(camera)))
    });
    Grid::new().children([centre.into()]).setting(Turning {
        camera: scene.camera,
        turned,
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
fn plan_of<M: 'static>(plan: crate::view::plan::PlanSpec<M>, lowering: &Lowering<M>) -> Engine {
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
        let did = Rc::clone(&did);
        Rc::new(move |at| did(press(at)))
    });
    let viewed = plan
        .viewed
        .map(|viewed| -> Rc<dyn Fn(crate::view::PlanView)> {
            Rc::new(move |view| did(viewed(view)))
        });
    windows_reactor::Element::new(crate::windows::plan::KIND)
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
        })
}

/// A ground with an edge, beneath what it holds.
fn surface_of<M: 'static>(
    spec: crate::view::surface::SurfaceSpec<M>,
    id: Option<crate::view::Id>,
    lowering: &Lowering<M>,
) -> Engine {
    let surface = spec.surface;
    // Where the program asked for square corners, a surface's are square: see `plain`.
    let corners = if plain() { 0.0 } else { surface.corners };
    let mut border = Border::new()
        .corner_radius(CornerRadius::uniform(corners))
        .padding(thickness(surface.padding))
        .content(view_of(spec.content, lowering));
    if let Some(ground) = surface.ground {
        border = border.background(brush(&ground.into()));
    }
    if let Some((edge, thick)) = surface.edge {
        border = border
            .border_brush(brush(&edge.into()))
            .border_thickness(Thickness::uniform(thick));
    }
    match id {
        Some(id) => known(id, border),
        None => border.into(),
    }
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
        .is_read_only(field.read_only);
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
