//! What shows a number or a stretch of time as it stands at every moment: a bar, a ring, a
//! figure that runs to its new value, words that tell time by themselves.

use std::fmt;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use super::text::Text;
use super::{Attrs, Paint, ThemeColor, View, element, text};
use crate::logic::moment;

/// How much of a whole there is: a number from 0 to 1, or a stretch of time that runs by
/// itself.
///
/// A share of time is given as the fact it is made from, when it began or ends and how long it
/// lasts, and never as how far it has come. So a drawing reads no clock, the same state always
/// gives the same drawing, and the bar or the ring that shows it goes on by itself while the
/// program does nothing and draws nothing.
///
/// **Whose clock.** The window reckons how far a share has come by the time it is, and unless
/// the program says otherwise that is this computer's clock. Where the moments a program
/// hands over come from somewhere else, as an order's from the office's server, the two
/// clocks may stand apart: a computer whose battery has died may be minutes or days out, and
/// a ring then shows a wait nobody had. A program whose times come from elsewhere says what
/// time it is there, once it knows and again whenever it hears: see
/// [`time_is`](crate::time_is). The window's log is told where it can see that the clocks
/// stand apart ([`Trouble::ClockBehind`](crate::Trouble::ClockBehind)).
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use pamba_windows::view::Share;
///
/// let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(43_200);
/// // An order sent at noon and promised in ten minutes.
/// let waited = Share::passed(noon, Duration::from_secs(600));
/// assert_eq!(waited.at(noon + Duration::from_secs(150)), 0.25);
/// // What is left of the same ten minutes.
/// let left = Share::left(noon + Duration::from_secs(600), Duration::from_secs(600));
/// assert_eq!(left.at(noon + Duration::from_secs(150)), 0.75);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share(Held);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Stands(f64),
    Fills { began: SystemTime, lasts: Duration },
    Drains { ends: SystemTime, lasts: Duration },
}

impl Share {
    /// How much has passed of `lasts` since `began`: it fills as time goes, and is full when
    /// all of it has passed.
    #[must_use]
    pub const fn passed(began: SystemTime, lasts: Duration) -> Self {
        Self(Held::Fills { began, lasts })
    }

    /// How much is left of `lasts` until `ends`: it empties as time goes.
    #[must_use]
    pub const fn left(ends: SystemTime, lasts: Duration) -> Self {
        Self(Held::Drains { ends, lasts })
    }

    /// The share as it is at `now`, from 0 to 1. What is no number is nought.
    #[must_use]
    pub fn at(self, now: SystemTime) -> f64 {
        let of = |part: Duration, lasts: Duration| {
            if lasts.is_zero() {
                1.0
            } else {
                (part.as_secs_f64() / lasts.as_secs_f64()).clamp(0.0, 1.0)
            }
        };
        match self.0 {
            Held::Stands(share) if share.is_finite() => share.clamp(0.0, 1.0),
            Held::Fills { began, lasts } => of(moment::between(began, now), lasts),
            Held::Drains { ends, lasts } if !lasts.is_zero() => {
                of(moment::between(now, ends), lasts)
            }
            // What is no number, and what is left of a stretch of no length.
            Held::Stands(_) | Held::Drains { .. } => 0.0,
        }
    }

    /// The share as it is now. A stretch that began after now, or of which more is left than
    /// the whole, says that the program's clock and this window's stand apart: see
    /// [`time_is`](crate::time_is).
    pub(crate) fn now(self) -> f64 {
        match self.0 {
            Held::Fills { began, .. } => drop(moment::since(began)),
            Held::Drains { ends, lasts } => drop(moment::until(ends, lasts)),
            Held::Stands(_) => {}
        }
        self.at(moment::now())
    }

    /// Whether the share goes on by itself.
    pub(crate) const fn runs(self) -> bool {
        !matches!(self.0, Held::Stands(_))
    }
}

impl From<f64> for Share {
    fn from(share: f64) -> Self {
        Self(Held::Stands(share))
    }
}

impl From<f32> for Share {
    fn from(share: f32) -> Self {
        Self(Held::Stands(f64::from(share)))
    }
}

/// How a [`Level`] is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lies {
    /// A bar that fills from the left.
    Across,
    /// A bar that fills from its foot.
    Upright,
    /// A ring that fills with the clock, from the top.
    Round,
}

/// What a [`Level`] holds.
pub(crate) struct LevelSpec<M> {
    pub(crate) share: Share,
    pub(crate) lies: Lies,
    pub(crate) paint: Paint,
    pub(crate) full: Option<Paint>,
    pub(crate) track: Paint,
    pub(crate) thick: f64,
    pub(crate) mark: Option<f64>,
    /// What stands within a ring.
    pub(crate) content: Option<View<M>>,
}

impl<M> LevelSpec<M> {
    /// How much there is, as a screen reader says it.
    pub(crate) fn said(&self) -> String {
        format!("{:.0}%", self.share.now() * 100.0)
    }
}

element! {
    /// How much of a whole there is, drawn as a bar or a ring, as [`level`] and [`dial`] give it.
    Level<M>(LevelSpec<M>) => Level
}

/// How much of a whole there is, as a bar that fills across: how full a shelf is, how much of a
/// bill is paid, how much of a promised time has passed. `share` is a number from 0 to 1, or a
/// [`Share`] of time that runs by itself.
///
/// Where a later drawing gives another number the bar's end travels there; Windows moves it, so
/// it goes evenly however busy the program is. Give it a [`name`](super::Element::name): a
/// screen reader says the name and how much there is.
///
/// ```
/// use pamba_windows::view::{Element as _, ThemeColor, View, column, level, row, text};
///
/// // A shelf: how full it is, and the line beneath which it is filled again.
/// fn shelf(name: &str, full: f64) -> View<()> {
///     column((
///         text(name),
///         level(full)
///             .mark(0.2)
///             .paint(if full < 0.2 { ThemeColor::Caution } else { ThemeColor::Success })
///             .name(name),
///     ))
///     .into()
/// }
/// # let _ = shelf("Flour", 0.6);
/// ```
pub fn level<M>(share: impl Into<Share>) -> Level<M> {
    Level {
        attrs: Attrs::default(),
        spec: LevelSpec {
            share: share.into(),
            lies: Lies::Across,
            paint: Paint::Theme(ThemeColor::Accent),
            full: None,
            track: Paint::Theme(ThemeColor::Divider),
            thick: 6.0,
            mark: None,
            content: None,
        },
    }
}

/// How much of a whole there is, as a ring that fills with the clock from the top, about
/// `content`: a time that runs out round the minutes it has run, a share round its figure. It is
/// 36 effective pixels across unless its [`width`](super::Element::width) says otherwise.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use pamba_windows::view::{Element as _, Share, ThemeColor, View, dial, elapsed};
///
/// // How long an order has waited against the quarter of an hour it was promised in. The ring
/// // fills and the minutes count by themselves: nothing is drawn again for them.
/// fn waiting(table: u32, sent: SystemTime) -> View<()> {
///     dial(
///         Share::passed(sent, Duration::from_secs(900)),
///         elapsed(sent, |waited| format!("{}m", waited.as_secs() / 60)).caption(),
///     )
///     .once_full(ThemeColor::Caution)
///     .name(format!("Table {table} has waited"))
///     .into()
/// }
/// # let _ = waiting(4, SystemTime::now());
/// ```
pub fn dial<M>(share: impl Into<Share>, content: impl Into<View<M>>) -> Level<M> {
    let mut dial = level(share);
    dial.spec.lies = Lies::Round;
    dial.spec.thick = 4.0;
    dial.spec.content = Some(content.into());
    dial
}

impl<M> Level<M> {
    /// The bar stands upright and fills from its foot.
    pub fn upright(mut self) -> Self {
        if self.spec.lies == Lies::Across {
            self.spec.lies = Lies::Upright;
        }
        self
    }

    /// What there is, is drawn in: the accent unless this says otherwise.
    pub fn paint(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.paint = paint.into();
        self
    }

    /// What it is drawn in once it is full, in place of its own paint: a time that has run
    /// past what was promised.
    pub fn once_full(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.full = Some(paint.into());
        self
    }

    /// What the rest of the whole is drawn in.
    pub fn track(mut self, paint: impl Into<Paint>) -> Self {
        self.spec.track = paint.into();
        self
    }

    /// How thick the bar or the ring is, in effective pixels: 6 for a bar and 4 for a ring
    /// unless this says otherwise.
    pub fn thick(mut self, thick: f64) -> Self {
        self.spec.thick = thick;
        self
    }

    /// A line across the bar at this share: what it should be, where it is filled again, what
    /// is usual.
    pub fn mark(mut self, share: f64) -> Self {
        self.spec.mark = Some(share);
        self
    }
}

/// What writes the words of a number.
pub(crate) type Writes<T> = Rc<dyn Fn(T) -> String>;

/// What words follow by themselves.
#[derive(Clone)]
pub(crate) enum Follows {
    /// A number: the words run to a new one.
    Figure(f64, Writes<f64>),
    /// How long it is since then.
    Since(SystemTime, Writes<Duration>),
    /// How long it is until then.
    Until(SystemTime, Writes<Duration>),
}

impl Follows {
    /// The words as they stand now.
    pub(crate) fn words(&self) -> String {
        match self {
            Self::Figure(value, write) => write(*value),
            Self::Since(began, write) => write(moment::since(*began)),
            Self::Until(ends, write) => write(moment::between(moment::now(), *ends)),
        }
    }
}

// What writes the words is made anew at each drawing: two follow the same where what they
// follow is the same.
impl PartialEq for Follows {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Figure(one, _), Self::Figure(other, _)) => one == other,
            (Self::Since(one, _), Self::Since(other, _))
            | (Self::Until(one, _), Self::Until(other, _)) => one == other,
            _ => false,
        }
    }
}

impl fmt::Debug for Follows {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Figure(value, _) => write!(formatter, "Figure({value})"),
            Self::Since(began, _) => write!(formatter, "Since({began:?})"),
            Self::Until(ends, _) => write!(formatter, "Until({ends:?})"),
        }
    }
}

fn following<M>(follows: Follows) -> Text<M> {
    let mut words = text(follows.words());
    words.spec.follows = Some(follows);
    words
}

/// A number written by `write`, which runs to its new value where a later drawing gives
/// another: what a till has taken, how many are waiting. It is a [`Text`], and takes all that
/// one takes.
///
/// `write` is given every number on the way, so it writes a count with no part after the
/// point. A test and a screen reader read the number it comes to.
///
/// ```
/// use pamba_windows::view::{TextStyle, View, figure};
///
/// fn taken(shillings: u32) -> View<()> {
///     figure(shillings, |now| format!("KES {now:.0}")).style(TextStyle::Title).into()
/// }
/// # let _ = taken(4250);
/// ```
pub fn figure<M>(value: impl Into<f64>, write: impl Fn(f64) -> String + 'static) -> Text<M> {
    following(Follows::Figure(value.into(), Rc::new(write)))
}

/// How long it is since `began`, as `write` writes it: the words change by themselves as time
/// goes, a second at a time, and the program draws nothing for it. The time it is is this
/// computer's unless the program has said what it is: see [`time_is`](crate::time_is).
///
/// ```
/// use std::time::SystemTime;
///
/// use pamba_windows::view::{View, elapsed};
///
/// fn waited(since: SystemTime) -> View<()> {
///     elapsed(since, |passed| format!("{} min", passed.as_secs() / 60)).into()
/// }
/// # let _ = waited(SystemTime::now());
/// ```
pub fn elapsed<M>(began: SystemTime, write: impl Fn(Duration) -> String + 'static) -> Text<M> {
    following(Follows::Since(began, Rc::new(write)))
}

/// How long it is until `ends`, as `write` writes it, and nought once it has come: the words
/// change by themselves as time goes. The time it is is this computer's unless the program has
/// said what it is: see [`time_is`](crate::time_is).
pub fn remaining<M>(ends: SystemTime, write: impl Fn(Duration) -> String + 'static) -> Text<M> {
    following(Follows::Until(ends, Rc::new(write)))
}

#[cfg(test)]
mod tests {
    use super::Share;
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_share_stays_between_nothing_and_the_whole() {
        let same = |one: f64, other: f64| (one - other).abs() < 1e-12;
        let noon = SystemTime::UNIX_EPOCH + Duration::from_hours(12);
        let hour = Duration::from_hours(1);
        assert!(same(Share::from(1.7).at(noon), 1.0));
        assert!(same(Share::from(f64::NAN).at(noon), 0.0));
        let fills = Share::passed(noon, hour);
        assert!(same(fills.at(noon - hour), 0.0) && same(fills.at(noon + hour * 3), 1.0));
        let drains = Share::left(noon, hour);
        assert!(same(drains.at(noon - hour * 3), 1.0) && same(drains.at(noon + hour), 0.0));
        // A stretch of no length has passed whole, and nothing of it is left.
        assert!(same(Share::passed(noon, Duration::ZERO).at(noon), 1.0));
        assert!(same(Share::left(noon, Duration::ZERO).at(noon), 0.0));
    }
}
