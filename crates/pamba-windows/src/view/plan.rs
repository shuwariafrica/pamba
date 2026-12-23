//! Things placed by measure: a plan of a room, a day drawn as time, a chart.

use std::ops::RangeInclusive;
use std::rc::Rc;

use super::{Attrs, SendsOf, View, Views, collected, element};

/// What of a plan is in view: the scale each way, the unit at its top left corner, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanView {
    /// Effective pixels to one unit, across and down.
    pub scale: (f64, f64),
    /// The plan's own measure at its top left corner, across and down.
    pub origin: (f64, f64),
    /// The plan's size on the screen, in effective pixels, across and down.
    pub size: (f64, f64),
}

impl PlanView {
    /// How many units are in view across, and how many down.
    #[must_use]
    pub fn span(&self) -> (f64, f64) {
        (self.size.0 / self.scale.0, self.size.1 / self.scale.1)
    }
}

/// What a [`Plan`] holds.
pub(crate) struct PlanSpec<M> {
    pub(crate) children: Vec<View<M>>,
    pub(crate) scale: (f64, f64),
    pub(crate) origin: (f64, f64),
    /// The least and the most the scale across may be made by her hand, where she may make it.
    pub(crate) zoom_across: Option<(f64, f64)>,
    pub(crate) zoom_down: Option<(f64, f64)>,
    /// Whether her hand moves the plan across, and down.
    pub(crate) pans: (bool, bool),
    pub(crate) press: Option<SendsOf<(f64, f64), M>>,
    pub(crate) viewed: Option<SendsOf<PlanView, M>>,
}

element! {
    /// Things placed by measure, as [`plan`] gives them.
    Plan<M>(PlanSpec<M>) => Plan
}

/// Things placed by measure. Each child says where it stands in the plan's own units with
/// [`at`](super::Element::at) or [`frame`](super::Element::frame): hours and lanes, metres of a
/// room, whatever the program counts in. The plan says how many effective pixels a unit is, each
/// way, and which unit stands at its top left corner.
///
/// Only a child's place and its length follow the scale. What it holds, its words among it, is
/// drawn at its own size. A child's [least width and height](super::Element::min_width) and its
/// [margin](super::Element::margin) are effective pixels, so a thing of five minutes can still
/// be pressed and a hair's room stands between one thing and the next at every scale. Children
/// are painted in the order given, the last on top, and read in that order.
///
/// ```
/// use pamba_windows::view::{Element as _, View, button, each, plan};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(usize),
///     Book(f64, f64),
/// }
///
/// struct Visit {
///     who: String,
///     lane: f64,
///     from: f64,
///     hours: f64,
/// }
///
/// // A day: hours across at 120 pixels each, lanes down at 48, from eight o'clock.
/// fn day(visits: &[Visit]) -> View<Message> {
///     plan(each(visits.iter().enumerate().map(|(at, visit)| {
///         button(visit.who.as_str())
///             .on_press(Message::Open(at))
///             .frame(visit.from, visit.lane, visit.hours, 1.0)
///             .min_width(8.0)
///             .margin(1.0)
///             .key(at)
///     })))
///     .scale(120.0, 48.0)
///     .origin(8.0, 0.0)
///     .on_press_at(|hour, lane| Message::Book(hour, lane.floor()))
///     .into()
/// }
/// # let _ = day(&[]);
/// ```
///
/// **Her hand.** Where [`zoom_across`](Plan::zoom_across) or [`zoom_down`](Plan::zoom_down)
/// allows it, Ctrl with the wheel, a pinch on a touchpad and a pinch on the screen make the plan
/// nearer or further about the point under them; where [`pan`](Plan::pan) allows it, the wheel,
/// a drag of a finger and its throw move it. The plan follows her hand by itself, laying its
/// children anew at each move with no drawing made, and when the gesture ends it tells the
/// program what is now in view, once, through [`on_view`](Plan::on_view). The program keeps what
/// it is told and draws with it.
///
/// **The keyboard.** A child that takes the keyboard by Tab or by the program's asking is brought
/// into sight, whole and clear of what is pinned over it, by the least move of the ways
/// [`pan`](Plan::pan) allows, and the program is told as it is of a move of her hand.
pub fn plan<M>(children: impl Views<M>) -> Plan<M> {
    Plan {
        attrs: Attrs::default(),
        spec: PlanSpec {
            children: collected(children),
            scale: (1.0, 1.0),
            origin: (0.0, 0.0),
            zoom_across: None,
            zoom_down: None,
            pans: (false, false),
            press: None,
            viewed: None,
        },
    }
}

impl<M> Plan<M> {
    /// How many effective pixels one unit is, across and down. Each is 1 unless this says
    /// otherwise.
    pub fn scale(mut self, across: f64, down: f64) -> Self {
        self.spec.scale = (across, down);
        self
    }

    /// The plan's own measure at its top left corner, across and down.
    pub fn origin(mut self, across: f64, down: f64) -> Self {
        self.spec.origin = (across, down);
        self
    }

    /// She may make the plan nearer and further across, between these scales.
    pub fn zoom_across(mut self, scales: RangeInclusive<f64>) -> Self {
        self.spec.zoom_across = Some((*scales.start(), *scales.end()));
        self
    }

    /// She may make the plan nearer and further down, between these scales.
    pub fn zoom_down(mut self, scales: RangeInclusive<f64>) -> Self {
        self.spec.zoom_down = Some((*scales.start(), *scales.end()));
        self
    }

    /// She may move the plan with the wheel and with a finger: `across`, `down`, or both.
    pub fn pan(mut self, across: bool, down: bool) -> Self {
        self.spec.pans = (across, down);
        self
    }

    /// What the program is sent when she presses the plan's own ground, where no child took the
    /// press: what `message` makes of the place she pressed, in the plan's units.
    pub fn on_press_at(mut self, message: impl Fn(f64, f64) -> M + 'static) -> Self {
        self.spec.press = Some(Rc::new(move |(across, down)| message(across, down)));
        self
    }

    /// What the program is sent when what is in view has changed by her hand and the gesture has
    /// ended, and when the plan's size changes, the first time it is laid out among them.
    pub fn on_view(mut self, message: impl Fn(PlanView) -> M + 'static) -> Self {
        self.spec.viewed = Some(Rc::new(message));
        self
    }
}
