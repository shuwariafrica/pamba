//! How a thing of a scene answers her pointer and her press before the program has heard of
//! either: how far it rises, how much lighter it stands, and how it gets from one to the
//! other. The rules, with no platform in them.
//!
//! Nothing here is asked of the program while it happens. The window's thread says which
//! thing her pointer stands on and how that thing is to stand; the thread that draws carries
//! it there picture by picture. So a thing answers at the speed of the screen however busy
//! the program is.

use std::time::{Duration, Instant};

use super::moment::Gait;
use super::solid::{Mesh, Point};

/// How a thing of a scene answers her pointer before she has pressed, and her press before
/// the program has heard of it.
///
/// A [solid](crate::view::Solid) or a [group](crate::view::Group) that takes a press answers
/// by itself: under her pointer it rises a little and more light falls on it, on its top and
/// most of all along the edges round its top, which is what an eye finds first (of a group,
/// the edges of its great forms: a table's top, and not the seat under each guest); under her press it goes
/// down a hair beneath where it rests; and it settles back as her pointer leaves. A program says nothing to have this ([`USUAL`](Self::USUAL)), and
/// says otherwise where it has a better idea. One thing is up at a time: going from one to
/// the next, the first is on its way down as the second sets out.
///
/// How far a thing rises is said in effective pixels of the glass unless the program says a
/// measure of its own, since it is meant for her eye: a floor seen whole and one table of it
/// from near answer alike. It never rises by more than a quarter of its own height, and a
/// part of the ground ([`floor`](crate::view::Solid::floor)) does not rise at all: it only
/// takes the light. The light is reckoned as light, before a screen's curve: a dark thing
/// stays dark and a pale one bends toward white, so a thing is seen to be lit and never to
/// be fogged. For somebody who has turned Windows' animations off nothing rises, and the
/// light stands at once.
///
/// ```
/// use std::time::Duration;
///
/// use pamba_windows::view::{Element as _, Lift, View, block, scene};
///
/// #[derive(Clone)]
/// enum Message {
///     Open(u32),
/// }
///
/// // Two crates. The first answers as everything pressed does. The second is a heavy thing:
/// // it rises two hundredths of the scene's own unit, slowly.
/// fn yard() -> View<Message> {
///     scene((
///         block(1.0, 0.8, 1.0).on_press(Message::Open(1)).place(-1.0, 0.4, 0.0).key(1_u32),
///         block(1.0, 0.8, 1.0)
///             .on_press(Message::Open(2))
///             .lifts(Lift::by(0.02).within(Duration::from_millis(160), Duration::from_millis(240)))
///             .place(1.0, 0.4, 0.0)
///             .key(2_u32),
///     ))
///     .into()
/// }
/// # let _ = yard();
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lift {
    rise: Rise,
    light: f64,
    edge: f64,
    up: Duration,
    down: Duration,
}

/// How far a thing rises: by a length of the glass where it stands, or by one of the scene's.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rise {
    Glass(f64),
    Units(f64),
}

/// How long a thing takes to go down under her press, and to come back when she lets go.
const PRESSED_IN: Duration = Duration::from_millis(40);
const RELEASED_IN: Duration = Duration::from_millis(120);

/// How far beneath where it rests a thing stands under her press, in effective pixels.
const PRESSED: f64 = 1.0;

/// Fast, then settling: how a thing comes up.
const OUT: Gait = Gait::Curve(0.0, 0.0, 0.2, 1.0);

/// Eased both ways: how a thing goes back.
const BOTH: Gait = Gait::Curve(0.42, 0.0, 0.58, 1.0);

const fn finite(value: f64, otherwise: f64) -> f64 {
    if value.is_finite() { value } else { otherwise }
}

impl Lift {
    /// How anything that takes a press answers unless the program says otherwise: it rises as
    /// far as three effective pixels are where it stands, its top takes a quarter more of the
    /// light that falls on it and the edges round its top three fifths more, in 80
    /// thousandths of a second, and goes back in 140.
    pub const USUAL: Self = Self {
        rise: Rise::Glass(3.0),
        light: 0.25,
        edge: 0.60,
        up: Duration::from_millis(80),
        down: Duration::from_millis(140),
    };

    /// It stands as it stands, whatever her pointer does: for a thing whose answer the
    /// program draws itself.
    pub const STILL: Self = Self {
        rise: Rise::Units(0.0),
        light: 0.0,
        edge: 0.0,
        up: Duration::ZERO,
        down: Duration::ZERO,
    };

    /// As [`USUAL`](Self::USUAL), rising `units` of the scene's own measure: a weight, a lid,
    /// a key of an instrument, whose travel is a fact about the thing.
    #[must_use]
    pub const fn by(units: f64) -> Self {
        Self {
            rise: Rise::Units(finite(units, 0.0).max(0.0)),
            ..Self::USUAL
        }
    }

    /// As [`USUAL`](Self::USUAL), rising as far as `pixels` effective pixels are where the
    /// thing stands.
    #[must_use]
    pub const fn on_glass(pixels: f64) -> Self {
        Self {
            rise: Rise::Glass(finite(pixels, 0.0).max(0.0)),
            ..Self::USUAL
        }
    }

    /// This answer, with a face that looks up taking `more` of the light that falls on it
    /// under her pointer: at 0.25 a quarter more, from none to four times over. A face that
    /// looks sideways stays as it is.
    #[must_use]
    pub const fn lighter(mut self, more: f64) -> Self {
        self.light = finite(more, 0.0).clamp(0.0, 4.0);
        self
    }

    /// This answer, with the edges round its top taking `more` of the light that falls on
    /// its top under her pointer, from none to four times over: where a face that looks up
    /// meets one that does not. A rounded form has no such edge, and a part of the ground
    /// shows none.
    #[must_use]
    pub const fn edged(mut self, more: f64) -> Self {
        self.edge = finite(more, 0.0).clamp(0.0, 4.0);
        self
    }

    /// This answer, coming up in `up` and going back in `down`.
    #[must_use]
    pub const fn within(mut self, up: Duration, down: Duration) -> Self {
        self.up = up;
        self.down = down;
        self
    }

    /// How far it rises where one of the scene's units is `unit` effective pixels and the
    /// thing is `high` units high; a part of the ground has no height and does not rise.
    fn rises(&self, unit: f64, high: Option<f64>) -> f64 {
        let Some(high) = high else {
            return 0.0;
        };
        let asked = match self.rise {
            Rise::Units(units) => units,
            Rise::Glass(pixels) if unit > 1e-6 => pixels / unit,
            Rise::Glass(_) => 0.0,
        };
        asked.min(high.max(0.0) / 4.0)
    }

    /// How a thing that answers so stands under her pointer, where one of the scene's units
    /// is `unit` effective pixels at its place and it is `high` units high (none where it is
    /// part of the ground). `moves` says whether anything moves for her: where nothing does,
    /// it stands lighter and does not rise.
    #[must_use]
    pub fn over(&self, unit: f64, high: Option<f64>, moves: bool) -> Raised {
        Raised {
            rise: if moves { self.rises(unit, high) } else { 0.0 },
            light: self.light,
            edge: if high.is_some() { self.edge } else { 0.0 },
        }
    }

    /// How it stands under her press: a hair beneath where it rests, and as light as under
    /// her pointer. A thing that does not rise does not go down either.
    #[must_use]
    pub fn pressed(&self, unit: f64, high: Option<f64>, moves: bool) -> Raised {
        let rises = self.rises(unit, high);
        let beneath = if moves && rises > 0.0 && unit > 1e-6 {
            -(PRESSED / unit).min(rises)
        } else {
            0.0
        };
        Raised {
            rise: beneath,
            light: self.light,
            edge: if high.is_some() { self.edge } else { 0.0 },
        }
    }

    /// How long it takes to come up, and to go back.
    #[must_use]
    pub const fn lasts(&self) -> (Duration, Duration) {
        (self.up, self.down)
    }
}

impl Default for Lift {
    fn default() -> Self {
        Self::USUAL
    }
}

/// How far a thing stands above where it rests, beneath it where less than nought, in the
/// scene's units; and how much more of the light that falls on it its top takes, and the
/// edges round its top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Raised {
    pub rise: f64,
    pub light: f64,
    pub edge: f64,
}

impl Raised {
    /// At rest: where it stands, in its own paint.
    pub const REST: Self = Self {
        rise: 0.0,
        light: 0.0,
        edge: 0.0,
    };

    fn toward(self, other: Self, share: f64) -> Self {
        let mix = |from: f64, to: f64| from + (to - from) * share;
        Self {
            rise: mix(self.rise, other.rise),
            light: mix(self.light, other.light),
            edge: mix(self.edge, other.edge),
        }
    }
}

/// A thing on its way from one standing to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rising {
    pub from: Raised,
    pub to: Raised,
    pub began: Instant,
    /// How many seconds the way takes.
    pub lasts: f64,
    pub gait: Gait,
}

impl Rising {
    /// How it stands at `now`, and whether it is still on its way.
    #[must_use]
    pub fn at(&self, now: Instant) -> (Raised, bool) {
        let elapsed = now.saturating_duration_since(self.began).as_secs_f64();
        if self.lasts <= 0.0 || elapsed >= self.lasts {
            return (self.to, false);
        }
        (
            self.from
                .toward(self.to, self.gait.share(elapsed / self.lasts)),
            true,
        )
    }
}

/// The things of one scene that answer her pointer at this moment: the one it stands on, and
/// those that are still going back from when it did.
#[derive(Debug)]
pub struct Answering<K> {
    things: Vec<Answers<K>>,
    /// The thing her pointer stands on, how it stands under it, and how it answers.
    pointed: Option<(K, Raised, Lift)>,
}

#[derive(Debug)]
struct Answers<K> {
    thing: K,
    rising: Rising,
    /// How long it takes to go back.
    back: Duration,
}

impl<K> Default for Answering<K> {
    fn default() -> Self {
        Self {
            things: Vec::new(),
            pointed: None,
        }
    }
}

impl<K: Clone + PartialEq> Answering<K> {
    /// Sends `thing` on its way to standing as `to` says, from however it stands at `now`.
    fn send(
        &mut self,
        thing: &K,
        to: Raised,
        within: Duration,
        gait: Gait,
        back: Duration,
        now: Instant,
    ) {
        let lasts = within.as_secs_f64();
        if let Some(answers) = self
            .things
            .iter_mut()
            .find(|answers| answers.thing == *thing)
        {
            let (from, _) = answers.rising.at(now);
            answers.rising = Rising {
                from,
                to,
                began: now,
                lasts,
                gait,
            };
            answers.back = back;
        } else {
            self.things.push(Answers {
                thing: thing.clone(),
                rising: Rising {
                    from: Raised::REST,
                    to,
                    began: now,
                    lasts,
                    gait,
                },
                back,
            });
        }
    }

    /// Her pointer stands on `thing` at `now`, which stands under it as `over` says and
    /// answers as `lift` says; or on nothing that answers. Says whether anything changed.
    pub fn point(&mut self, thing: Option<(K, Raised, Lift)>, now: Instant) -> bool {
        let same = match (&self.pointed, &thing) {
            (Some((was, stood, _)), Some((is, stands, _))) => was == is && stood == stands,
            (None, None) => true,
            _ => false,
        };
        if same {
            return false;
        }
        // The one it stood on is on its way down as the next sets out.
        if let Some((was, _, lift)) = self.pointed.take()
            && thing.as_ref().is_none_or(|(is, ..)| *is != was)
        {
            let back = lift.lasts().1;
            self.send(&was, Raised::REST, back, BOTH, back, now);
        }
        if let Some((is, over, lift)) = thing {
            let (up, back) = lift.lasts();
            self.send(&is, over, up, OUT, back, now);
            self.pointed = Some((is, over, lift));
        }
        self.settle(now);
        true
    }

    /// She pressed the thing her pointer stands on, which stands under her press as `to`
    /// says, or let it go again. Says whether anything changed.
    pub fn press(&mut self, to: Option<Raised>, now: Instant) -> bool {
        let Some((thing, over, lift)) = self.pointed.clone() else {
            return false;
        };
        let back = lift.lasts().1;
        match to {
            Some(to) => self.send(&thing, to, PRESSED_IN, OUT, back, now),
            None => self.send(&thing, over, RELEASED_IN, BOTH, back, now),
        }
        true
    }

    /// Lets go of what has come back to rest.
    pub fn settle(&mut self, now: Instant) {
        let pointed = self.pointed.as_ref().map(|(thing, ..)| thing);
        self.things.retain(|answers| {
            pointed == Some(&answers.thing)
                || answers.rising.to != Raised::REST
                || answers.rising.at(now).1
        });
    }

    /// The thing her pointer stands on.
    #[must_use]
    pub fn pointed(&self) -> Option<&K> {
        self.pointed.as_ref().map(|(thing, ..)| thing)
    }

    /// Each thing that stands otherwise than at rest, or is on its way back to it.
    pub fn all(&self) -> impl Iterator<Item = (&K, &Rising)> {
        self.things
            .iter()
            .map(|answers| (&answers.thing, &answers.rising))
    }
}

/// The parts of what a renderer draws from `from` up to `to`, in the order it draws them:
/// each stretch that no lifted part covers, at rest, and each lifted part with how its thing
/// stands. A part is where it begins and how long it is; `lifted` gives the parts of things
/// that stand otherwise than at rest, which may lie anywhere and in any order.
#[must_use]
pub fn parts(from: u32, to: u32, lifted: &[((u32, u32), Raised)]) -> Vec<(u32, u32, Raised)> {
    let mut within: Vec<(u32, u32, Raised)> = lifted
        .iter()
        .filter_map(|((begins, long), raised)| {
            let (begins, ends) = ((*begins).max(from), begins.saturating_add(*long).min(to));
            (ends > begins).then_some((begins, ends, *raised))
        })
        .collect();
    within.sort_by_key(|(begins, ..)| *begins);
    let mut drawn = Vec::with_capacity(within.len() * 2 + 1);
    let mut at = from;
    for (begins, ends, raised) in within {
        // A part that begins inside the one before it is drawn from where that one ended.
        let begins = begins.max(at);
        if ends <= begins {
            continue;
        }
        if begins > at {
            drawn.push((at, begins - at, Raised::REST));
        }
        drawn.push((begins, ends - begins, raised));
        at = ends;
    }
    if to > at {
        drawn.push((at, to - at, Raised::REST));
    }
    drawn
}

/// The edges round the top of `mesh`, each between two of its points, about its own middle:
/// where a face that looks up meets a face that looks another way by a sixth of a turn or
/// more. They are what catches the light on a thing that answers her pointer. A flat top's own diagonal is no edge, and neither is anything on a rounded form,
/// whose faces turn away from each other by degrees.
#[must_use]
pub fn brow(mesh: &Mesh) -> Vec<(Point, Point)> {
    use std::collections::HashMap;
    /// An edge by the two places it runs between, the lesser first.
    type Edge = ([i64; 3], [i64; 3]);
    /// A point as whole numbers, so that corners written twice at one place are one.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a mesh's corners lie within some thousands of units of its middle"
    )]
    fn held(point: Point) -> [i64; 3] {
        point.map(|part| (part * 1e5).round() as i64)
    }
    // Each edge with the ways the faces that share it look. A face looks the way its
    // corners say between them, so the faces of a rounded form look nearly alike and a form
    // of flat faces keeps each face's own way.
    let mut edges: HashMap<Edge, (Point, Point, Vec<Point>)> = HashMap::new();
    let (triangles, _) = mesh.order.as_chunks::<3>();
    for triangle in triangles {
        let corner = |number: u32| {
            let number = usize::try_from(number).ok()?;
            Some((*mesh.points.get(number)?, *mesh.normals.get(number)?))
        };
        let [Some(one), Some(two), Some(three)] = triangle.map(corner) else {
            continue;
        };
        let looks = super::solid::unit([
            one.1[0] + two.1[0] + three.1[0],
            one.1[1] + two.1[1] + three.1[1],
            one.1[2] + two.1[2] + three.1[2],
        ]);
        if looks.iter().any(|part| !part.is_finite()) {
            continue;
        }
        for (from, to) in [(one.0, two.0), (two.0, three.0), (three.0, one.0)] {
            let (first, second) = (held(from), held(to));
            if first == second {
                continue;
            }
            let key = if first <= second {
                (first, second)
            } else {
                (second, first)
            };
            edges
                .entry(key)
                .or_insert_with(|| (from, to, Vec::new()))
                .2
                .push(looks);
        }
    }
    let up = |looks: &Point| looks[1] > 0.7;
    let apart = |one: &Point, other: &Point| {
        one[0] * other[0] + one[1] * other[1] + one[2] * other[2] < 0.5
    };
    let mut brow: Vec<(Point, Point)> = edges
        .into_values()
        .filter(|(_, _, faces)| {
            faces
                .iter()
                .filter(|face| up(face))
                .any(|above| faces.iter().any(|other| apart(above, other)))
        })
        .map(|(from, to, _)| (from, to))
        .collect();
    // In one order whatever order the edges were met in.
    brow.sort_by_key(|edge| (held(edge.0), held(edge.1)));
    brow
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-9
    }

    #[test]
    fn a_thing_rises_by_a_length_of_the_glass_and_never_by_more_than_a_quarter_of_itself() {
        // A table 0.75 high where a metre is 200 effective pixels: three pixels are 1.5 cm.
        let near = Lift::USUAL.over(200.0, Some(0.75), true);
        assert!(close(near.rise, 0.015));
        // The same table where a metre is 24: three pixels are 12.5 cm.
        let far = Lift::USUAL.over(24.0, Some(0.75), true);
        assert!(close(far.rise, 0.125));
        // A slab 0.1 high rises by a quarter of that and no more.
        let slab = Lift::USUAL.over(24.0, Some(0.1), true);
        assert!(close(slab.rise, 0.025));
        // A part of the ground stands lighter and does not rise.
        let ground = Lift::USUAL.over(24.0, None, true);
        assert!(close(ground.rise, 0.0) && close(ground.light, 0.25));
        // Where nothing moves for her it stands lighter at once and does not rise.
        let still = Lift::USUAL.over(200.0, Some(0.75), false);
        assert!(close(still.rise, 0.0) && close(still.light, 0.25));
        // A measure of the program's own is taken as it is said.
        assert!(close(
            Lift::by(0.02).over(24.0, Some(0.75), true).rise,
            0.02
        ));
    }

    #[test]
    fn under_a_press_it_stands_a_pixel_beneath_where_it_rests() {
        let pressed = Lift::USUAL.pressed(200.0, Some(0.75), true);
        assert!(close(pressed.rise, -0.005));
        // What does not rise does not go down.
        assert!(close(Lift::USUAL.pressed(200.0, None, true).rise, 0.0));
        assert!(close(
            Lift::STILL.pressed(200.0, Some(0.75), true).rise,
            0.0
        ));
    }

    #[test]
    fn one_thing_is_up_at_a_time_and_the_one_before_is_already_on_its_way_down() {
        let begins = Instant::now();
        let after = |thousandths: u64| begins + Duration::from_millis(thousandths);
        let over = Lift::USUAL.over(100.0, Some(1.0), true);
        let mut answering: Answering<u32> = Answering::default();
        assert!(answering.point(Some((1, over, Lift::USUAL)), begins));
        // Pointed at again and nothing changed: nothing is asked of anybody.
        assert!(!answering.point(Some((1, over, Lift::USUAL)), after(10)));
        // After its 80 thousandths it is up, and at rest there.
        let (stands, goes) = answering
            .all()
            .next()
            .map(|(_, rising)| rising.at(after(90)))
            .unwrap();
        assert!(close(stands.rise, 0.03) && !goes);
        // Her pointer goes on to the next: the first sets out down from where it is in the
        // same moment as the second sets out up.
        assert!(answering.point(Some((2, over, Lift::USUAL)), after(100)));
        let all: Vec<(u32, Raised, bool)> = answering
            .all()
            .map(|(thing, rising)| {
                let (stands, goes) = rising.at(after(140));
                (*thing, stands, goes)
            })
            .collect();
        assert_eq!(all.len(), 2);
        assert!(all.iter().all(|(_, _, goes)| *goes));
        let first = all.iter().find(|(thing, ..)| *thing == 1).unwrap();
        let second = all.iter().find(|(thing, ..)| *thing == 2).unwrap();
        assert!(first.1.rise < 0.03 && first.1.rise > 0.0);
        assert!(second.1.rise > 0.0);
        // Once the first is down it is let go; the second stays for as long as it is pointed at.
        answering.settle(after(400));
        assert_eq!(
            answering.all().map(|(thing, _)| *thing).collect::<Vec<_>>(),
            [2]
        );
        // Her pointer leaves: the second goes back and is let go in its turn.
        assert!(answering.point(None, after(500)));
        assert_eq!(answering.pointed(), None);
        answering.settle(after(700));
        assert_eq!(answering.all().count(), 0);
    }

    #[test]
    fn a_thing_caught_on_its_way_goes_on_from_where_it_is() {
        let begins = Instant::now();
        let after = |thousandths: u64| begins + Duration::from_millis(thousandths);
        let over = Lift::USUAL.over(100.0, Some(1.0), true);
        let mut answering: Answering<u32> = Answering::default();
        answering.point(Some((1, over, Lift::USUAL)), begins);
        answering.point(None, after(200));
        // Half way down she comes back to it: it rises from there, and never from rest.
        let half = answering
            .all()
            .next()
            .map(|(_, rising)| rising.at(after(270)).0)
            .unwrap();
        assert!(half.rise > 0.0 && half.rise < 0.03);
        answering.point(Some((1, over, Lift::USUAL)), after(270));
        let from = answering
            .all()
            .next()
            .map(|(_, rising)| rising.from)
            .unwrap();
        assert!(close(from.rise, half.rise));
        // Pressed, it goes beneath where it rests; let go, it comes back up under her pointer.
        assert!(answering.press(
            Some(Lift::USUAL.pressed(100.0, Some(1.0), true)),
            after(400)
        ));
        let down = answering
            .all()
            .next()
            .map(|(_, rising)| rising.at(after(450)).0)
            .unwrap();
        assert!(close(down.rise, -0.01));
        assert!(answering.press(None, after(500)));
        let up = answering
            .all()
            .next()
            .map(|(_, rising)| rising.at(after(700)).0)
            .unwrap();
        assert!(close(up.rise, 0.03));
        // With nothing under her pointer a press changes nothing.
        answering.point(None, after(800));
        assert!(!answering.press(None, after(810)));
    }

    #[test]
    fn the_light_catches_the_edges_round_a_top_and_nothing_of_a_rounded_form() {
        use crate::logic::solid;
        // A block's top has four edges: its own diagonal is none, and neither are the
        // edges of its sides and its underside.
        let block = brow(&solid::block());
        assert_eq!(block.len(), 4);
        assert!(
            block
                .iter()
                .all(|(from, to)| close(from[1], to[1]) && from[1] > 0.0)
        );
        // A cylinder's top has its rim, one edge for each side of its wall.
        let cylinder = solid::cylinder(24);
        assert_eq!(brow(&cylinder).len(), 24);
        // A ball has no edge anywhere.
        assert_eq!(brow(&solid::ball(24)), []);
        // A part of the ground takes the light on its face and shows no edge.
        assert!(close(Lift::USUAL.over(24.0, None, true).edge, 0.0));
        assert!(close(Lift::USUAL.over(24.0, Some(0.75), true).edge, 0.60));
    }

    #[test]
    fn what_is_lifted_is_drawn_apart_and_everything_else_as_it_rests() {
        let up = Raised {
            rise: 0.02,
            light: 0.1,
            edge: 0.28,
        };
        // Nothing lifted: one stretch.
        assert_eq!(parts(0, 90, &[]), [(0, 90, Raised::REST)]);
        // Two parts of one thing, given out of order, one of them reaching past the end.
        assert_eq!(
            parts(0, 90, &[((60, 60), up), ((12, 6), up)]),
            [
                (0, 12, Raised::REST),
                (12, 6, up),
                (18, 42, Raised::REST),
                (60, 30, up)
            ]
        );
        // A part that lies wholly outside is no part of this stretch; one at its very
        // beginning leaves nothing before it.
        assert_eq!(
            parts(90, 120, &[((0, 12), up), ((90, 6), up)]),
            [(90, 6, up), (96, 24, Raised::REST)]
        );
        // An empty stretch draws nothing.
        assert_eq!(parts(30, 30, &[((0, 60), up)]), []);
    }
}
