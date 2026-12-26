//! Every place a business has and everything it runs on there, as one ground: the computers and
//! telephones its people work at, the printers, drawers and scales beside them, the machine its
//! records are kept on, and the lines between.
//!
//! **From afar** each place is a plot with its rooms on it and a sign over it. A place that is
//! well says its name and no more. One that is not says what it stops, in words, and a mast
//! stands over the thing that is wrong, so that it is seen before anything is read and from
//! whichever side she looks. **Nearer,** each thing is a body that looks like what it is, with
//! its screen lit where it is heard now and dark where it is not; whoever is at it stands before
//! it. **A thing opens where it stands,** as a card over it with what may be done about it, and
//! several stand open at once.
//!
//! **She takes hold of the ground:** a drag turns it, the wheel draws near, a press on a place
//! brings the eye to it and "Whole" brings everything back. **Many are chosen at once:** with
//! "Choose" a drag pulls out a rectangle on the ground and a press adds one thing or takes it
//! away, a group is chosen by its name, and what she holds stays held while she turns.
//!
//! Nobody has drawn a plan of any of it: the ground is laid from what stands in which room.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(
    clippy::cast_precision_loss,
    reason = "a business has some hundreds of things at most"
)]
#![allow(
    clippy::indexing_slicing,
    reason = "places, rooms and things are numbered as this program itself says and lays them"
)]
#![allow(
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "one drawing of a ground, from its plots to the bar at its foot"
)]

mod laid;
mod said;

use std::collections::BTreeSet;
use std::time::Duration;

use pamba_windows::view::{
    Angle, Camera, Color, Ease, Element as _, Mesh, Motion, Paint, Span, Surface, TextStyle,
    ThemeColor, View, block, button, choice, column, cylinder, each, group, lamp, ring, row, scene,
    solid, spacer, surface, text,
};
use pamba_windows::{Fault, Placement, Program, Window, run};

use crate::laid::{Laid, laid};
use crate::said::{Form, Heard, Place, Thing};

/// What a drag on the ground does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    /// It turns the ground, and a press opens a thing.
    Look,
    /// It pulls out a rectangle, and a press chooses a thing.
    Choose,
}

/// A thing, by its place and its number there.
type Of = (usize, usize);

struct Sites {
    business: &'static str,
    hour: &'static str,
    places: Vec<Place>,
    laid: Laid,
    /// A person's piece, made once.
    piece: Mesh,
    hand: Hand,
    /// The place the eye is near, where it is near one.
    near: Option<usize>,
    /// The things that stand open.
    open: Vec<Of>,
    /// The things she holds.
    chosen: BTreeSet<Of>,
    /// What became of the last act, by thing.
    did: Vec<(Of, String)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Hand(Hand),
    Near(usize),
    Whole,
    Thing(Of),
    Find(Of),
    Marked(Span),
    All(Form),
    Clear,
    Act(Of, &'static str),
    ActOnChosen(&'static str),
}

impl Program for Sites {
    type Message = Message;
    type Effect = !;
    type Subscription = !;

    fn update(&mut self, message: Message) -> Vec<!> {
        match message {
            Message::Hand(hand) => self.hand = hand,
            Message::Near(place) => self.near = (self.near != Some(place)).then_some(place),
            Message::Whole => self.near = None,
            Message::Thing(of) => match self.hand {
                Hand::Look => {
                    if let Some(at) = self.open.iter().position(|open| *open == of) {
                        self.open.remove(at);
                    } else {
                        self.open.push(of);
                    }
                }
                Hand::Choose => {
                    if !self.chosen.remove(&of) {
                        self.chosen.insert(of);
                    }
                }
            },
            // What is said at the head brings the eye to the thing and opens it there.
            Message::Find(of) => {
                self.near = Some(of.0);
                if !self.open.contains(&of) {
                    self.open.push(of);
                }
            }
            Message::Marked(span) => {
                let (least, most) = span.corners();
                for (place, stood) in self.laid.places.iter().enumerate() {
                    for (thing, at) in stood.things.iter().enumerate() {
                        if (least.0..=most.0).contains(&at.0) && (least.1..=most.1).contains(&at.1)
                        {
                            self.chosen.insert((place, thing));
                        }
                    }
                }
            }
            Message::All(form) => {
                for (place, stood) in self.places.iter().enumerate() {
                    for (thing, it) in stood.things.iter().enumerate() {
                        if it.form == form {
                            self.chosen.insert((place, thing));
                        }
                    }
                }
            }
            Message::Clear => self.chosen.clear(),
            Message::Act(of, act) => {
                self.did.retain(|(done, _)| *done != of);
                self.did
                    .push((of, format!("{act}: asked at {}", self.hour)));
            }
            Message::ActOnChosen(act) => {
                for of in self.chosen.clone() {
                    self.did.retain(|(done, _)| *done != of);
                    self.did
                        .push((of, format!("{act}: asked at {}", self.hour)));
                }
            }
        }
        Vec::new()
    }
}

// The ground's own materials, each said for her light colours and for her dark ones.
const GROUND: Paint = Paint::colors(Color::hex(0xD3_CE_C3), Color::hex(0x16_17_1A));
const PLOT: Paint = Paint::colors(Color::hex(0xE4_DF_D5), Color::hex(0x22_24_29));
const PLOT_RESTS: Paint = Paint::colors(Color::hex(0xC4_C0_B7), Color::hex(0x1B_1C_20));
const FLOOR: Paint = Paint::colors(Color::hex(0xF4_F1_EB), Color::hex(0x2D_30_37));
const FLOOR_RESTS: Paint = Paint::colors(Color::hex(0xD2_CE_C6), Color::hex(0x23_25_2A));
const WALL: Paint = Paint::colors(Color::hex(0xBF_B8_AB), Color::hex(0x3B_3E_46));
const DESK: Paint = Paint::colors(Color::hex(0xC9_B4_92), Color::hex(0x5C_52_46));
const CASE: Paint = Paint::colors(Color::hex(0x34_37_3E), Color::hex(0x0E_0F_11));
const PALE: Paint = Paint::colors(Color::hex(0xE9_E7_E2), Color::hex(0x8D_91_99));
const METAL: Paint = Paint::colors(Color::hex(0xAE_B3_BC), Color::hex(0x78_7D_87));
const LIT: Paint = Paint::colors(Color::hex(0x7C_D0_FF), Color::hex(0x69_C4_FF));
const DARK: Paint = Paint::colors(Color::hex(0x4A_4D_55), Color::hex(0x24_26_2B));
const PAPER: Paint = Paint::colors(Color::hex(0xFF_FF_FF), Color::hex(0xE8_E8_E8));
const CABLE: Paint = Paint::colors(Color::hex(0x8E_93_9C), Color::hex(0x5A_5F_69));
const PERSON: Paint = Paint::colors(Color::hex(0x2F_6F_5E), Color::hex(0x6F_C9_B0));

const SIGN: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(2.0)
    .padding_xy(10.0, 5.0)
    .depth(4.0);
const SIGN_WRONG: Surface = Surface::new()
    .ground(ThemeColor::CriticalGround)
    .edge(ThemeColor::Critical, 2.0)
    .corners(2.0)
    .padding_xy(12.0, 7.0)
    .depth(8.0);
const SIGN_ASKS: Surface = Surface::new()
    .ground(ThemeColor::CautionGround)
    .edge(ThemeColor::Caution, 2.0)
    .corners(2.0)
    .padding_xy(12.0, 7.0)
    .depth(8.0);
const TAG: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .corners(2.0)
    .padding_xy(6.0, 2.0);
const CARD: Surface = Surface::new()
    .ground(ThemeColor::Card)
    .edge(ThemeColor::CardEdge, 1.0)
    .corners(4.0)
    .padding(12.0)
    .depth(16.0);

/// How high a mast stands over a thing that is wrong.
const MAST: f64 = 2.7;

/// One solid of a thing's body, at its place over the thing's foot.
fn at(
    solid: pamba_windows::view::Solid<Message>,
    right: f64,
    up: f64,
    towards: f64,
) -> View<Message> {
    solid.place(right, up, towards).into()
}

/// A screen standing at `up`, so wide and so high, leaning back so far: its case, and its face
/// lit where the thing is heard now.
fn screen(wide: f64, high: f64, up: f64, towards: f64, lean: f64, lit: bool) -> [View<Message>; 2] {
    let back = Angle::degrees(-lean);
    [
        at(
            block(wide, high, 0.05)
                .paint(CASE)
                .turned_about((1.0, 0.0, 0.0), back),
            0.0,
            up + high / 2.0,
            towards,
        ),
        at(
            block(wide - 0.08, high - 0.08, 0.02)
                .paint(if lit { LIT } else { DARK })
                .exact()
                .no_shade()
                .turned_about((1.0, 0.0, 0.0), back),
            0.0,
            up + high / 2.0,
            towards + 0.035,
        ),
    ]
}

/// What a thing stands on, where it stands on something: how high its top is.
const fn stand(form: Form) -> f64 {
    match form {
        Form::Office | Form::Screen | Form::Telephone => 0.0,
        Form::Line => 0.3,
        _ => 0.5,
    }
}

/// A thing's body: what it looks like, standing on what it stands on.
fn body(form: Form, heard: Heard) -> Vec<View<Message>> {
    let lit = heard == Heard::Now;
    let top = stand(form);
    let mut parts: Vec<View<Message>> = Vec::new();
    if top > 0.0 {
        let (wide, deep) = if form == Form::Line {
            (0.7, 0.5)
        } else {
            (1.2, 0.8)
        };
        parts.push(at(block(wide, top, deep).paint(DESK), 0.0, top / 2.0, 0.0));
    }
    match form {
        // A computer at a counter: a screen on a foot.
        Form::Counter => {
            parts.push(at(
                block(0.42, 0.03, 0.26).paint(CASE),
                0.0,
                top + 0.015,
                -0.05,
            ));
            parts.push(at(
                block(0.06, 0.22, 0.05).paint(CASE),
                0.0,
                top + 0.13,
                -0.1,
            ));
            parts.extend(screen(0.86, 0.54, top + 0.2, -0.06, 6.0, lit));
        }
        // A laptop: its keys lying, its lid open.
        Form::Laptop => {
            parts.push(at(
                block(0.66, 0.035, 0.44).paint(METAL).polish(0.4),
                0.0,
                top + 0.018,
                0.08,
            ));
            parts.extend(screen(0.66, 0.42, top + 0.02, -0.17, 14.0, lit));
        }
        // A telephone: a slab in its rest, as tall as a hand.
        Form::Telephone => {
            parts.push(at(cylinder(0.2, 0.9).paint(PALE), 0.0, 0.45, 0.0));
            parts.extend(screen(0.26, 0.5, 0.9, 0.0, 10.0, lit));
        }
        Form::Tablet => {
            parts.extend(screen(0.56, 0.4, top, 0.0, 24.0, lit));
        }
        // A printer: a case with its paper standing out of it.
        Form::Printer => {
            parts.push(at(block(0.46, 0.34, 0.5).paint(CASE), 0.0, top + 0.17, 0.0));
            parts.push(at(
                block(0.3, 0.3, 0.012).paint(PAPER).exact(),
                0.0,
                top + 0.42,
                -0.02,
            ));
            parts.push(at(
                block(0.06, 0.02, 0.02)
                    .paint(if lit { LIT } else { DARK })
                    .exact()
                    .no_shade(),
                0.15,
                top + 0.12,
                0.26,
            ));
        }
        // A drawer for money: wide and low, its front a little out.
        Form::Drawer => {
            parts.push(at(block(0.9, 0.2, 0.7).paint(CASE), 0.0, top + 0.1, 0.0));
            parts.push(at(
                block(0.82, 0.12, 0.1).paint(METAL).polish(0.5),
                0.0,
                top + 0.09,
                0.38,
            ));
        }
        // A scale: a plate on a foot, and its figures on a stalk.
        Form::Scale => {
            parts.push(at(
                block(0.62, 0.1, 0.56).paint(PALE),
                0.0,
                top + 0.05,
                0.05,
            ));
            parts.push(at(
                block(0.56, 0.02, 0.5).paint(METAL).polish(0.8),
                0.0,
                top + 0.12,
                0.05,
            ));
            parts.push(at(
                cylinder(0.025, 0.42).paint(METAL),
                0.0,
                top + 0.21,
                -0.3,
            ));
            parts.extend(screen(0.3, 0.16, top + 0.4, -0.3, 0.0, lit));
        }
        Form::Reader => {
            parts.push(at(block(0.2, 0.08, 0.36).paint(CASE), 0.0, top + 0.04, 0.0));
            parts.extend(screen(0.16, 0.14, top + 0.07, -0.1, 60.0, lit));
        }
        // A screen that a bench reads from where its people stand: wide, on a post.
        Form::Screen => {
            parts.push(at(cylinder(0.05, 1.25).paint(METAL), 0.0, 0.625, -0.1));
            parts.push(at(cylinder(0.3, 0.05).paint(METAL), 0.0, 0.025, -0.1));
            parts.extend(screen(1.2, 0.68, 0.95, -0.02, 0.0, lit));
        }
        // Where the place's line comes in: a small box with two aerials.
        Form::Line => {
            parts.push(at(block(0.5, 0.08, 0.32).paint(PALE), 0.0, top + 0.04, 0.0));
            for side in [-0.2, 0.2] {
                parts.push(at(
                    cylinder(0.018, 0.32).paint(CASE),
                    side,
                    top + 0.24,
                    -0.12,
                ));
            }
            parts.push(at(
                block(0.3, 0.02, 0.02)
                    .paint(if lit { LIT } else { DARK })
                    .exact()
                    .no_shade(),
                0.0,
                top + 0.04,
                0.17,
            ));
        }
        // The machine the business's records are kept on: a cabinet taller than anything else.
        Form::Office => {
            parts.push(at(block(0.7, 1.5, 0.9).paint(CASE), 0.0, 0.75, 0.0));
            for level in [0.5, 0.8, 1.1] {
                parts.push(at(
                    block(0.56, 0.05, 0.02)
                        .paint(if lit { LIT } else { DARK })
                        .exact()
                        .no_shade(),
                    0.0,
                    level,
                    0.46,
                ));
            }
        }
    }
    parts
}

/// How a thing is said to a screen reader and in its tag: its name, then how it stands.
fn stands(thing: &Thing) -> String {
    match thing.heard {
        Heard::Now => thing
            .who
            .as_ref()
            .map_or_else(|| "Connected".to_owned(), |who| format!("{who} is at it")),
        Heard::Rests => thing.since.map_or_else(
            || "Off".to_owned(),
            |since| format!("Off since {since}, as usual"),
        ),
        Heard::Silent => format!("Not heard since {}", thing.since.unwrap_or("it was added")),
        Heard::Asks => "Asks to be let in".to_owned(),
    }
}

impl Sites {
    fn new(places: Vec<Place>, business: &'static str, hour: &'static str) -> Self {
        let laid = laid(&places);
        Self {
            business,
            hour,
            places,
            laid,
            piece: Mesh::turned([
                (0.0, 0.0),
                (0.17, 0.0),
                (0.19, 0.05),
                (0.13, 0.3),
                (0.1, 0.58),
                (0.06, 0.64),
                (0.13, 0.72),
                (0.15, 0.83),
                (0.1, 0.93),
                (0.0, 0.97),
            ]),
            hand: Hand::Look,
            near: None,
            open: Vec::new(),
            chosen: BTreeSet::new(),
            did: Vec::new(),
        }
    }

    /// Whether a place's things are drawn as bodies: where the eye is near it, and wherever the
    /// whole ground is few enough things to carry.
    fn bodies(&self, place: usize) -> bool {
        let things: usize = self.places.iter().map(|place| place.things.len()).sum();
        things <= 60 || self.near == Some(place)
    }

    /// Whether each thing of a place says its name: where the eye is near it, or it stands alone.
    fn named(&self, place: usize) -> bool {
        self.near == Some(place) || self.places.len() == 1
    }

    /// The corners the eye holds in sight.
    fn sight(&self) -> ((f64, f64, f64), (f64, f64, f64)) {
        match self.near.and_then(|at| self.laid.places.get(at)) {
            Some(place) => (
                (place.corner.0 - 0.6, 0.0, place.corner.1 - 0.6),
                (
                    place.corner.0 + place.size.0 + 0.6,
                    2.4,
                    place.corner.1 + place.size.1 + 0.6,
                ),
            ),
            None => (
                (self.laid.least.0, 0.0, self.laid.least.1),
                (self.laid.most.0, 1.6, self.laid.most.1),
            ),
        }
    }

    /// Everything that is not as usual, the first of each place first: what it stops, and whose
    /// it is.
    fn wrong(&self) -> Vec<(Of, &Place, &Thing)> {
        self.places
            .iter()
            .enumerate()
            .flat_map(|(at, place)| {
                place
                    .things
                    .iter()
                    .enumerate()
                    .filter(|(_, thing)| thing.stops.is_some())
                    .map(move |(thing, it)| ((at, thing), place, it))
            })
            .collect()
    }
}

/// A place's plot and its rooms, which a press brings the eye to.
fn plot(sites: &Sites, at: usize) -> Vec<View<Message>> {
    let (place, stood) = (&sites.places[at], &sites.laid.places[at]);
    let rests = place.closed.is_some();
    let mut parts: Vec<View<Message>> = vec![
        block(stood.size.0, 0.12, stood.size.1)
            .paint(if rests { PLOT_RESTS } else { PLOT })
            .floor()
            .on_press(Message::Near(at))
            .name(&place.name)
            .place(
                stood.corner.0 + stood.size.0 / 2.0,
                0.0,
                stood.corner.1 + stood.size.1 / 2.0,
            )
            .key(format!("plot {at}"))
            .into(),
    ];
    let bodies = sites.bodies(at);
    for (number, room) in stood.rooms.iter().enumerate() {
        let (wide, deep) = room.size;
        let (left, far) = room.corner;
        let floor = if rests { FLOOR_RESTS } else { FLOOR };
        if bodies {
            parts.push(
                block(wide, 0.05, deep)
                    .paint(floor)
                    .floor()
                    .place(left + wide / 2.0, 0.085, far + deep / 2.0)
                    .key(format!("floor {at}.{number}"))
                    .into(),
            );
            // A low wall at the room's far side and at its left, which hide nothing from her.
            parts.push(
                block(wide, 0.55, 0.08)
                    .paint(WALL)
                    .place(left + wide / 2.0, 0.33, far + 0.04)
                    .key(format!("far wall {at}.{number}"))
                    .into(),
            );
            parts.push(
                block(0.08, 0.55, deep)
                    .paint(WALL)
                    .place(left + 0.04, 0.33, far + deep / 2.0)
                    .key(format!("left wall {at}.{number}"))
                    .into(),
            );
        } else {
            // From afar a room is one low body, as high as it has things.
            let high = 0.25 + 0.12 * room.things as f64;
            parts.push(
                block(wide - 0.1, high, deep - 0.1)
                    .paint(floor)
                    .place(left + wide / 2.0, 0.06 + high / 2.0, far + deep / 2.0)
                    .key(format!("room {at}.{number}"))
                    .into(),
            );
            // On it, a light for each thing people work at: lit where it is heard now, so a
            // place at work is seen to be at work, as windows are at dusk.
            for (thing, it) in place.things.iter().enumerate() {
                if it.room != number || !it.form.worked_at() {
                    continue;
                }
                let (right, towards) = stood.things[thing];
                parts.push(
                    block(0.62, 0.05, 0.62)
                        .paint(match it.heard {
                            Heard::Now => LIT,
                            Heard::Rests => DARK,
                            Heard::Silent => ThemeColor::Critical.into(),
                            Heard::Asks => ThemeColor::Caution.into(),
                        })
                        .exact()
                        .no_shade()
                        .place(right, 0.09 + high, towards)
                        .key(format!("light of {at}.{thing}"))
                        .into(),
                );
            }
        }
    }
    parts
}

/// The things of a place as bodies, each pressed where it stands, with whoever is at it before
/// it, light under what is wrong and a mast over it.
fn things(sites: &Sites, at: usize) -> Vec<View<Message>> {
    let (place, stood) = (&sites.places[at], &sites.laid.places[at]);
    let mut parts: Vec<View<Message>> = Vec::new();
    for (number, thing) in place.things.iter().enumerate() {
        let (right, towards) = stood.things[number];
        let of = (at, number);
        let wrong = thing.stops.is_some();
        if wrong {
            parts.push(
                lamp(2.2, 2.0)
                    .paint(if thing.heard == Heard::Asks {
                        ThemeColor::Caution
                    } else {
                        ThemeColor::Critical
                    })
                    .strength(0.9)
                    .place(right, 0.12, towards)
                    .key(format!("light {at}.{number}"))
                    .into(),
            );
        }
        if sites.bodies(at) {
            if sites.chosen.contains(&of) {
                parts.push(
                    ring(0.86, 0.74, 0.05)
                        .paint(ThemeColor::Accent)
                        .exact()
                        .no_shade()
                        .place(right, 0.14, towards)
                        .key(format!("held {at}.{number}"))
                        .into(),
                );
            }
            parts.push(
                group(body(thing.form, thing.heard))
                    .on_press(Message::Thing(of))
                    .name(format!("{}, {}", thing.name, stands(thing)))
                    .place(right, 0.11, towards)
                    .key(format!("thing {at}.{number}"))
                    .into(),
            );
            if thing.who.is_some() && thing.heard == Heard::Now {
                parts.push(
                    solid(&sites.piece)
                        .paint(PERSON)
                        .place(right + 0.1, 0.11, towards + 0.62)
                        .key(format!("who {at}.{number}"))
                        .into(),
                );
            }
        }
        if wrong {
            let paint = if thing.heard == Heard::Asks {
                ThemeColor::Caution
            } else {
                ThemeColor::Critical
            };
            parts.push(
                cylinder(0.035, MAST)
                    .paint(paint)
                    .exact()
                    .no_shade()
                    .place(right - 0.5, 0.12 + MAST / 2.0, towards - 0.3)
                    .key(format!("mast {at}.{number}"))
                    .into(),
            );
        }
    }
    parts
}

/// The lines between: from each thing to what it hangs on, along the floor. A line to a thing
/// that is not heard is drawn broken, in the tone of what is wrong.
fn lines(sites: &Sites, at: usize) -> Vec<View<Message>> {
    let (place, stood) = (&sites.places[at], &sites.laid.places[at]);
    let mut parts: Vec<View<Message>> = Vec::new();
    for (number, thing) in place.things.iter().enumerate() {
        let Some(on) = thing.on else { continue };
        let (from, to) = (stood.things[number], stood.things[on]);
        let broken = thing.heard == Heard::Silent;
        let paint: Paint = if broken {
            ThemeColor::Critical.into()
        } else {
            CABLE
        };
        // Along the far side of both, then across.
        let far = from.1.min(to.1) - 0.52;
        let legs = [
            (
                (from.0, f64::midpoint(from.1, far)),
                (0.05, (from.1 - far).abs()),
            ),
            (
                (f64::midpoint(from.0, to.0), far),
                ((from.0 - to.0).abs() + 0.05, 0.05),
            ),
            ((to.0, f64::midpoint(to.1, far)), (0.05, (to.1 - far).abs())),
        ];
        for (leg, ((right, towards), (wide, deep))) in legs.into_iter().enumerate() {
            if wide < 0.01 || deep < 0.01 {
                continue;
            }
            // A broken line is drawn in pieces with room between them.
            let pieces = if broken && wide > 0.3 { 4_u8 } else { 1 };
            for piece in 0..pieces {
                let share = wide / f64::from(pieces);
                let middle = right - wide / 2.0 + share * (f64::from(piece) + 0.5);
                parts.push(
                    block(if pieces > 1 { share * 0.55 } else { wide }, 0.03, deep)
                        .paint(paint.clone())
                        .no_shade()
                        .place(middle, 0.125, towards)
                        .key(format!("line {at}.{number}.{leg}.{piece}"))
                        .into(),
                );
            }
        }
    }
    parts
}

/// Where a line that leaves `from` for `to` crosses the edge of the plot `from` stands on.
fn leaves(plot: &crate::laid::LaidPlace, from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    let (across, away) = (to.0 - from.0, to.1 - from.1);
    let share = |by: f64, least: f64, most: f64, at: f64| {
        if by > 0.0 {
            (most - at) / by
        } else if by < 0.0 {
            (least - at) / by
        } else {
            f64::INFINITY
        }
    };
    let by = share(across, plot.corner.0, plot.corner.0 + plot.size.0, from.0)
        .min(share(
            away,
            plot.corner.1,
            plot.corner.1 + plot.size.1,
            from.1,
        ))
        .clamp(0.0, 1.0);
    (from.0 + across * by, from.1 + away * by)
}

/// The line from each place to the machine the business's records are kept on, across the open
/// ground between their plots: broken where nothing of the place is heard while it works, pale
/// where the place is closed. Where there are many places only a broken line is drawn, since
/// forty lines that are well say nothing.
fn ways(sites: &Sites) -> Vec<View<Message>> {
    let Some(office) = sites
        .places
        .iter()
        .position(|place| place.things.iter().any(|thing| thing.form == Form::Office))
    else {
        return Vec::new();
    };
    // A place's line begins where its line comes in, or at its middle.
    let begins = |at: usize| {
        let (place, stood) = (&sites.places[at], &sites.laid.places[at]);
        place
            .things
            .iter()
            .position(|thing| thing.form == Form::Line)
            .map_or(
                (
                    stood.corner.0 + stood.size.0 / 2.0,
                    stood.corner.1 + stood.size.1 / 2.0,
                ),
                |line| stood.things[line],
            )
    };
    let mut parts: Vec<View<Message>> = Vec::new();
    for (at, place) in sites.places.iter().enumerate() {
        let silent = place.closed.is_none()
            && place
                .things
                .iter()
                .all(|thing| thing.heard == Heard::Silent);
        if at == office || (sites.places.len() > 8 && !silent) {
            continue;
        }
        let from = leaves(&sites.laid.places[at], begins(at), begins(office));
        let to = leaves(&sites.laid.places[office], begins(office), begins(at));
        let (across, away) = (to.0 - from.0, to.1 - from.1);
        let paint: Paint = if silent {
            ThemeColor::Critical.into()
        } else if place.closed.is_some() {
            WALL
        } else {
            CABLE
        };
        parts.push(
            block(across.hypot(away), 0.03, if silent { 0.14 } else { 0.09 })
                .paint(paint)
                .no_shade()
                .turned(Angle::radians(-away.atan2(across)))
                .place(from.0 + across / 2.0, 0.02, from.1 + away / 2.0)
                .key(format!("way {at}"))
                .into(),
        );
    }
    parts
}

/// What a place says over itself: its name, and where it is not as usual, what that stops.
fn sign(sites: &Sites, at: usize) -> View<Message> {
    let (place, stood) = (&sites.places[at], &sites.laid.places[at]);
    let wrong = place.things.iter().find(|thing| thing.stops.is_some());
    let held = sites.chosen.iter().filter(|of| of.0 == at).count();
    let name = text(place.name.to_uppercase()).caption().strong();
    let held = (held > 0).then(|| {
        text(format!("{held} chosen"))
            .caption()
            .paint(ThemeColor::AccentText)
    });
    let face: View<Message> = match (wrong, place.closed) {
        (Some(thing), _) => surface(
            if thing.heard == Heard::Asks {
                SIGN_ASKS
            } else {
                SIGN_WRONG
            },
            column((
                name,
                text(thing.stops.clone().unwrap_or_default()).strong(),
                held,
            ))
            .spacing(0.0),
        )
        .into(),
        (None, Some(until)) => surface(
            SIGN,
            column((
                name.secondary(),
                text(format!("Closed until {until}")).caption().secondary(),
                held,
            ))
            .spacing(0.0),
        )
        .into(),
        (None, None) if sites.places.len() > 12 => surface(
            TAG,
            column((text(&place.name).caption(), held)).spacing(0.0),
        )
        .into(),
        (None, None) => surface(SIGN, column((name, held)).spacing(0.0)).into(),
    };
    // Over the thing that is wrong, at the head of its mast; else low at the plot's near edge,
    // where it hides nothing of the place behind.
    let stands = place
        .things
        .iter()
        .position(|thing| thing.stops.is_some())
        .map_or(
            (
                stood.corner.0 + stood.size.0 / 2.0,
                0.5,
                stood.corner.1 + stood.size.1 - 0.4,
            ),
            |wrong| {
                let (right, towards) = stood.things[wrong];
                (right - 0.5, 0.12 + MAST + 0.3, towards - 0.3)
            },
        );
    group_flat(face)
        .place(stands.0, stands.1, stands.2)
        .key(format!("sign {at}"))
        .into()
}

/// A flat thing as it stands in a scene.
fn group_flat(face: View<Message>) -> pamba_windows::view::Line<Message> {
    column(face)
}

/// What each room is called and what each thing is, where the eye is near.
fn tags(sites: &Sites, at: usize) -> Vec<View<Message>> {
    let (place, stood) = (&sites.places[at], &sites.laid.places[at]);
    let mut parts: Vec<View<Message>> = Vec::new();
    for (number, room) in stood.rooms.iter().enumerate() {
        parts.push(
            text(place.rooms[number].to_uppercase())
                .caption()
                .secondary()
                .place(
                    room.corner.0 + room.size.0 / 2.0,
                    0.75,
                    room.corner.1 + 0.05,
                )
                .key(format!("room name {at}.{number}"))
                .into(),
        );
    }
    for (number, thing) in place.things.iter().enumerate() {
        let of = (at, number);
        if sites.open.contains(&of) {
            continue;
        }
        let (right, towards) = stood.things[number];
        let second = match (&thing.who, thing.version, thing.heard) {
            (Some(who), Some(version), Heard::Now) => format!("{who} · {version}"),
            (None, Some(version), Heard::Now) => version.to_owned(),
            _ => stands(thing),
        };
        parts.push(
            surface(
                TAG,
                column((
                    text(&thing.name).caption().strong(),
                    text(second).caption().secondary(),
                ))
                .spacing(0.0),
            )
            .place(right, stand(thing.form) + 1.25, towards - 0.2)
            .key(format!("tag {at}.{number}"))
            .into(),
        );
    }
    parts
}

/// A thing opened where it stands: what the business holds of it, what it stops and why as far
/// as that is known, who is beside it, and what may be done about it.
fn card(sites: &Sites, of: Of) -> Option<View<Message>> {
    let (place, stood) = (sites.places.get(of.0)?, sites.laid.places.get(of.0)?);
    let (thing, (right, towards)) = (place.things.get(of.1)?, *stood.things.get(of.1)?);
    let on = thing.on.and_then(|on| place.things.get(on));
    let did = sites
        .did
        .iter()
        .find(|(done, _)| *done == of)
        .map(|(_, did)| did.clone());
    let acts: Vec<View<Message>> = thing
        .form
        .acts(thing.heard)
        .iter()
        .enumerate()
        .map(|(number, act)| {
            let press = button(text(*act)).on_press(Message::Act(of, act));
            if number == 0 { press.accent() } else { press }.into()
        })
        .collect();
    Some(
        surface(
            CARD,
            column((
                row((
                    column((
                        text(&thing.name).strong(),
                        text(format!(
                            "{} · {} · {}",
                            thing.form.called(),
                            place.rooms[thing.room],
                            place.name
                        ))
                        .caption()
                        .secondary(),
                    ))
                    .spacing(0.0),
                    spacer(),
                    button(text("Close")).subtle().on_press(Message::Thing(of)),
                ))
                .spacing(8.0),
                thing
                    .stops
                    .as_ref()
                    .map(|stops| text(stops).strong().paint(ThemeColor::Critical)),
                thing.why.as_ref().map(text),
                text(stands(thing)).caption(),
                on.map(|on| {
                    text(format!("Plugged into {}: {}", on.name, stands(on)))
                        .caption()
                        .secondary()
                }),
                thing
                    .version
                    .map(|version| text(format!("Runs {version}")).caption().secondary()),
                row(each(acts)).spacing(6.0).wrap(),
                did.map(|did| text(did).caption().paint(ThemeColor::AccentText)),
            ))
            .spacing(6.0),
        )
        .width(330.0)
        .place(right + 0.2, stand(thing.form) + 2.3, towards - 0.3)
        .key(format!("card {}.{}", of.0, of.1))
        .into(),
    )
}

fn view(sites: &Sites) -> Window<Message> {
    let all = 0..sites.places.len();
    let (least, most) = sites.sight();
    let mut ground = scene((
        each(ways(sites)),
        each(all.clone().flat_map(|at| plot(sites, at))),
        each(
            all.clone()
                .filter(|at| sites.bodies(*at))
                .flat_map(|at| lines(sites, at)),
        ),
        each(all.clone().flat_map(|at| things(sites, at))),
        each(all.clone().map(|at| sign(sites, at))),
        each(
            all.clone()
                .filter(|at| sites.named(*at) && sites.bodies(*at))
                .flat_map(|at| tags(sites, at)),
        ),
        each(sites.open.iter().filter_map(|of| card(sites, *of))),
    ))
    .ground(GROUND)
    .camera(
        Camera::FIRST
            .turned(Angle::degrees(24.0))
            .tilted(Angle::degrees(if sites.near.is_some() {
                34.0
            } else {
                42.0
            })),
    )
    .lens(Angle::degrees(24.0))
    .frames(least, most, (36.0, 96.0, 36.0, 36.0))
    .shade(0.4)
    .motion(Motion::travel(Duration::from_millis(480)).ease(Ease::SETTLES))
    .name("Everything the business runs on")
    .grow(1.0);
    if sites.hand == Hand::Choose {
        ground = ground.on_span(|_| "Choose what stands here".to_owned(), Message::Marked);
    }
    let wrong = sites.wrong();
    let things: usize = sites.places.iter().map(|place| place.things.len()).sum();
    let heard = sites
        .places
        .iter()
        .flat_map(|place| &place.things)
        .filter(|thing| thing.heard == Heard::Now)
        .count();
    let head = row((
        column((
            text(sites.business).style(TextStyle::Subtitle),
            text(format!(
                "{} places · {things} things · {heard} heard now · {}",
                sites.places.len(),
                sites.hour
            ))
            .caption()
            .secondary(),
        ))
        .spacing(0.0),
        if wrong.is_empty() {
            Some(text("All is well.").strong().into())
        } else {
            None::<View<Message>>
        },
        each(
            wrong
                .iter()
                .take(3)
                .map(|(of, place, thing)| -> View<Message> {
                    button(
                        column((
                            text(thing.stops.clone().unwrap_or_default()).strong(),
                            text(format!("{} · {}", place.name, thing.name))
                                .caption()
                                .secondary(),
                        ))
                        .spacing(0.0),
                    )
                    .on_press(Message::Find(*of))
                    .name(format!(
                        "{}: {}",
                        place.name,
                        thing.stops.clone().unwrap_or_default()
                    ))
                    .into()
                }),
        ),
        spacer(),
        choice(
            [(Hand::Look, "Look"), (Hand::Choose, "Choose")],
            Some(&sites.hand),
        )
        .on_choose(Message::Hand)
        .name("What a drag does"),
        button(text("Whole")).on_press(Message::Whole),
    ))
    .spacing(14.0)
    .padding((16.0, 10.0));
    let foot = (sites.hand == Hand::Choose).then(|| {
        let places: BTreeSet<usize> = sites.chosen.iter().map(|of| of.0).collect();
        row((
            text(if sites.chosen.is_empty() {
                "Nothing chosen. Pull out a rectangle, press a thing, or choose all of a kind:"
                    .to_owned()
            } else {
                format!(
                    "{} chosen at {} {}",
                    sites.chosen.len(),
                    places.len(),
                    if places.len() == 1 { "place" } else { "places" }
                )
            })
            .strong(),
            button(text("Every computer at a counter")).on_press(Message::All(Form::Counter)),
            button(text("Every printer")).on_press(Message::All(Form::Printer)),
            spacer(),
            (!sites.chosen.is_empty()).then(|| {
                row((
                    button(text("Bring up to date tonight"))
                        .accent()
                        .on_press(Message::ActOnChosen("Bring up to date tonight")),
                    button(text("Print a line")).on_press(Message::ActOnChosen("Print a line")),
                    button(text("Shut out…")).on_press(Message::ActOnChosen("Shut out")),
                    button(text("Clear")).subtle().on_press(Message::Clear),
                ))
                .spacing(6.0)
            }),
        ))
        .spacing(10.0)
        .padding((16.0, 8.0))
    });
    Window::new("Sites", column((head, ground, foot)).spacing(0.0))
        .size(1600.0, 900.0)
        .placement(Placement {
            x: 0,
            y: 0,
            width: 1600,
            height: 900,
            maximized: true,
        })
}

fn main() -> Result<(), Fault> {
    let mut said: Vec<String> = std::env::args().skip(1).collect();
    let chain = said.iter().any(|word| word == "chain");
    said.retain(|word| word != "chain");
    let mut sites = if chain {
        Sites::new(
            said::chain(),
            "Pwani Hardware · 40 branches",
            "Tuesday 08:40",
        )
    } else {
        Sites::new(
            said::family(),
            "The Mwamba family · 3 companies",
            "Friday 19:10",
        )
    };
    // What a picture of the program is taken with: a place to be near, "choose", "open".
    for word in said {
        if word == "choose" {
            sites.hand = Hand::Choose;
            let _ = sites.update(Message::All(Form::Printer));
        } else if word == "open" {
            if let Some((of, _, _)) = sites.wrong().first() {
                let of = *of;
                let _ = sites.update(Message::Find(of));
            }
        } else if let Some(at) = sites.places.iter().position(|place| place.name == word) {
            sites.near = Some(at);
        }
    }
    run(sites, view)
}

#[cfg(test)]
mod tests {
    use pamba_windows::test::{Missed, Tester};

    use super::{Sites, said, view};

    #[test]
    fn what_is_wrong_is_said_at_the_head_and_a_press_on_it_opens_the_thing_where_it_stands()
    -> Result<(), Missed> {
        let mut sites = Tester::new(
            Sites::new(said::family(), "The Mwamba family", "Friday 19:10"),
            view,
        );
        assert!(sites.says("Tickets do not print in the kitchen"));
        assert!(!sites.says("Print a line"));
        sites.press("Mwamba Nyali: Tickets do not print in the kitchen")?;
        assert!(sites.says("Print a line"));
        assert_eq!(sites.program().near, Some(0));
        Ok(())
    }

    #[test]
    fn forty_branches_are_laid_with_no_two_things_on_one_spot() {
        let sites = Sites::new(said::chain(), "Pwani Hardware", "Tuesday 08:40");
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a spot on a ground some tens of units across, in hundredths"
        )]
        let mut spots: Vec<(i64, i64)> = sites
            .laid
            .places
            .iter()
            .flat_map(|place| &place.things)
            .map(|at| ((at.0 * 100.0).round() as i64, (at.1 * 100.0).round() as i64))
            .collect();
        let many = spots.len();
        spots.sort_unstable();
        spots.dedup();
        assert_eq!(spots.len(), many);
        assert!(many > 200);
    }
}
