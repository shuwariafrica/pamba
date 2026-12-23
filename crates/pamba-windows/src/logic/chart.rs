//! What a chart of amounts stacked by kind keeps that names no platform: which kinds stand on their
//! own and which gather as one, the length each amount takes on its band's scale, and the shape of
//! each kind's pattern inside its segment.
//!
//! A platform's layer draws the bars, the patterns in the shapes given here, the legend and the
//! table a screen reader reads; everything here is arithmetic over what the program gave.

use std::fmt::Write as _;

use crate::logic::table::Figure;

/// How many kinds a band tells apart by their own patterns; past it, the smallest gather as one.
const OWN: usize = 6;

/// The narrowest period a pattern is drawn at, in effective pixels: narrower, its marks run
/// together.
const LEAST_PERIOD: f64 = 4.0;

/// One of the six patterns a kind is told apart by beside its tone, given to the kinds in the
/// program's order. Under a contrast theme, where every tone gives way to the theme's own colours,
/// the patterns alone tell the kinds apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pattern {
    /// The tone alone.
    Solid,
    /// Lines rising from left to right.
    Rising,
    /// Lines falling from left to right.
    Falling,
    /// Both, crossing.
    Crossing,
    /// Dots in rows.
    Dots,
    /// Upright lines.
    Upright,
}

impl Pattern {
    /// The patterns in the order the kinds take them.
    pub const ALL: [Self; OWN] = [
        Self::Solid,
        Self::Rising,
        Self::Falling,
        Self::Crossing,
        Self::Dots,
        Self::Upright,
    ];
}

/// An amount in a bar: a figure, or one withheld from her, which is drawn as the program's words
/// in its place and takes no length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    /// A figure.
    Figure(Figure),
    /// Withheld from her.
    Withheld,
}

impl Amount {
    fn length(self) -> f64 {
        match self {
            Self::Figure(figure) => figure.approximate().max(0.0),
            Self::Withheld => 0.0,
        }
    }
}

/// Where a kind stands in the bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// On its own, in its pattern.
    Own(Pattern),
    /// Gathered with the others past six.
    Gathered,
}

/// Which kind, of those the program named in its order, stands where: on its own in a pattern, or
/// gathered.
///
/// `totals` holds each kind's amounts across the band, in the program's order of kinds. Past six
/// kinds, six keep their own patterns: first those with an amount withheld in any bar, whose words
/// are then never folded into the gathered figure, then those with the largest totals; ties keep
/// the program's order.
#[must_use]
pub fn gathered(totals: &[Vec<Amount>]) -> Vec<Stands> {
    let withheld: Vec<bool> = totals
        .iter()
        .map(|amounts| amounts.contains(&Amount::Withheld))
        .collect();
    let mut own = vec![totals.len() <= OWN; totals.len()];
    if totals.len() > OWN {
        let mut ranked: Vec<(usize, f64)> = totals
            .iter()
            .enumerate()
            .map(|(kind, amounts)| (kind, amounts.iter().map(|amount| amount.length()).sum()))
            .collect();
        ranked.sort_by(|(one, one_total), (other, other_total)| {
            withheld
                .get(*other)
                .cmp(&withheld.get(*one))
                .then(other_total.total_cmp(one_total))
                .then(one.cmp(other))
        });
        for &(kind, _) in ranked.iter().take(OWN) {
            if let Some(stands) = own.get_mut(kind) {
                *stands = true;
            }
        }
    }
    let mut patterns = Pattern::ALL.iter().copied();
    own.into_iter()
        .map(|own| {
            if own {
                patterns.next().map_or(Stands::Gathered, Stands::Own)
            } else {
                Stands::Gathered
            }
        })
        .collect()
}

/// A bar as the program gave it: each kind's amount in the program's order of kinds, or none, and
/// the part of a kind's amount not yet tied, with the mark across it and the faint figure behind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bar {
    taken: Vec<Option<Amount>>,
    untied: Vec<Option<Figure>>,
    charged: Option<Amount>,
    before: Option<Amount>,
}

impl Bar {
    /// A bar holding `taken`, each kind's amount in the program's order of kinds.
    #[must_use]
    pub fn new(taken: impl IntoIterator<Item = Option<Amount>>) -> Self {
        Self {
            taken: taken.into_iter().collect(),
            ..Self::default()
        }
    }

    /// The part of each kind's amount not yet tied, in the same order, drawn outlined at its
    /// segment's end.
    #[must_use]
    pub fn untied(mut self, untied: impl IntoIterator<Item = Option<Figure>>) -> Self {
        self.untied = untied.into_iter().collect();
        self
    }

    /// The figure marked across the bar.
    #[must_use]
    pub const fn charged(mut self, charged: Amount) -> Self {
        self.charged = Some(charged);
        self
    }

    /// The figure drawn faint behind the bar.
    #[must_use]
    pub const fn before(mut self, before: Amount) -> Self {
        self.before = Some(before);
        self
    }

    fn stacked(&self) -> f64 {
        self.taken
            .iter()
            .flatten()
            .map(|amount| amount.length())
            .sum()
    }
}

/// A part of a laid bar: where it stands, where it starts and how long it is along the bar, and
/// how much of its end is not yet tied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// Where its kind stands.
    pub stands: Stands,
    /// Its start along the bar, from the bar's foot.
    pub start: f64,
    /// Its length along the bar.
    pub length: f64,
    /// The length at its end not yet tied, never more than the segment.
    pub untied: f64,
}

/// A bar laid on its band's scale: its segments from the foot, kinds standing on their own in the
/// program's order and the gathered last; the mark and the faint figure at their lengths; and
/// whether any amount in it is withheld, whose words the layer draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// Its segments, from the foot.
    pub segments: Vec<Segment>,
    /// Where the charged mark stands along the bar.
    pub charged: Option<f64>,
    /// The faint figure's length.
    pub before: Option<f64>,
    /// Whether any amount in it is withheld.
    pub withheld: bool,
}

/// The bars of one band, laid along `extent` effective pixels: the band's largest of a bar's stack,
/// its mark and its faint figure fills the extent, so bands of different currencies are each on
/// their own scale. A kind past those `stands` names is gathered.
#[must_use]
pub fn laid(bars: &[Bar], stands: &[Stands], extent: f64) -> Vec<Laid> {
    let top = bars
        .iter()
        .flat_map(|bar| {
            [
                bar.stacked(),
                bar.charged.map_or(0.0, Amount::length),
                bar.before.map_or(0.0, Amount::length),
            ]
        })
        .fold(0.0, f64::max);
    let scale = if top > 0.0 && extent.is_finite() && extent > 0.0 {
        extent / top
    } else {
        0.0
    };
    bars.iter().map(|bar| lay(bar, stands, scale)).collect()
}

fn lay(bar: &Bar, stands: &[Stands], scale: f64) -> Laid {
    let mut segments = Vec::new();
    let mut start = 0.0;
    let mut gathered = 0.0;
    for (kind, amount) in bar.taken.iter().enumerate() {
        let Some(amount) = amount else { continue };
        let length = amount.length() * scale;
        match stands.get(kind).copied().unwrap_or(Stands::Gathered) {
            Stands::Gathered => gathered += length,
            own @ Stands::Own(_) => {
                if length > 0.0 {
                    let untied = bar
                        .untied
                        .get(kind)
                        .copied()
                        .flatten()
                        .map_or(0.0, |untied| {
                            (untied.approximate() * scale).clamp(0.0, length)
                        });
                    segments.push(Segment {
                        stands: own,
                        start,
                        length,
                        untied,
                    });
                    start += length;
                }
            }
        }
    }
    if gathered > 0.0 {
        segments.push(Segment {
            stands: Stands::Gathered,
            start,
            length: gathered,
            untied: 0.0,
        });
    }
    Laid {
        segments,
        charged: bar.charged.map(|charged| charged.length() * scale),
        before: bar.before.map(|before| before.length() * scale),
        withheld: bar
            .taken
            .iter()
            .chain([&bar.charged, &bar.before])
            .any(|amount| *amount == Some(Amount::Withheld)),
    }
}

/// The marks of `pattern` inside a segment `width` by `height` effective pixels, as path data in
/// XAML's path markup, its points measured from the segment's top left: filled shapes, each clipped
/// to the segment, drawn over the segment's tone in the ground's colour. None where the pattern is
/// the tone alone, or the segment is narrower or lower than one period, where the tone alone is
/// drawn. A period below four is taken as four.
#[must_use]
pub fn marks(pattern: Pattern, width: f64, height: f64, period: f64) -> Option<String> {
    let period = if period.is_finite() {
        period.max(LEAST_PERIOD)
    } else {
        LEAST_PERIOD
    };
    if pattern == Pattern::Solid
        || !(width.is_finite() && height.is_finite())
        || width < period
        || height < period
    {
        return None;
    }
    let mark = period / 3.0;
    let mut shapes: Vec<Vec<(f64, f64)>> = Vec::new();
    let box_ = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
    // A line `x + y = c` rises; `x - y = c` falls. Each band between two of them, clipped to the box,
    // is one mark; the bands start one period before the box so its corner is covered.
    let lines = |shapes: &mut Vec<Vec<(f64, f64)>>, a: f64, b: f64, from: f64, to: f64| {
        let thick = mark * std::f64::consts::SQRT_2;
        let mut c = from - period;
        while c < to {
            let clipped = clip(&clip(&box_, -a, -b, -c), a, b, c + thick);
            if clipped.len() >= 3 {
                shapes.push(clipped);
            }
            c += period;
        }
    };
    match pattern {
        Pattern::Solid => {}
        Pattern::Rising => lines(&mut shapes, 1.0, 1.0, 0.0, width + height),
        Pattern::Falling => lines(&mut shapes, 1.0, -1.0, -height, width),
        Pattern::Crossing => {
            lines(&mut shapes, 1.0, 1.0, 0.0, width + height);
            lines(&mut shapes, 1.0, -1.0, -height, width);
        }
        Pattern::Upright => {
            let mut x = (period - mark) / 2.0;
            while x < width {
                let clipped = clip(&clip(&box_, -1.0, 0.0, -x), 1.0, 0.0, x + mark);
                if clipped.len() >= 3 {
                    shapes.push(clipped);
                }
                x += period;
            }
        }
        Pattern::Dots => {
            let mut y = (period - mark) / 2.0;
            while y + mark <= height {
                let mut x = (period - mark) / 2.0;
                while x + mark <= width {
                    shapes.push(vec![
                        (x, y),
                        (x + mark, y),
                        (x + mark, y + mark),
                        (x, y + mark),
                    ]);
                    x += period;
                }
                y += period;
            }
        }
    }
    if shapes.is_empty() {
        return None;
    }
    // Filled by the non-zero rule, so where two marks cross, the crossing stays filled.
    let mut path = String::from("F1");
    for shape in shapes {
        for (at, (x, y)) in shape.into_iter().enumerate() {
            let _ = write!(
                path,
                " {} {},{}",
                if at == 0 { 'M' } else { 'L' },
                short(x),
                short(y)
            );
        }
        path.push_str(" Z");
    }
    Some(path)
}

/// The part of the convex polygon `shape` where `a * x + b * y <= limit`.
fn clip(shape: &[(f64, f64)], a: f64, b: f64, limit: f64) -> Vec<(f64, f64)> {
    let inside = |&(x, y): &(f64, f64)| a * x + b * y <= limit;
    let mut kept = Vec::with_capacity(shape.len() + 1);
    for (at, point) in shape.iter().enumerate() {
        let Some(next) = shape.get((at + 1) % shape.len()) else {
            continue;
        };
        if inside(point) {
            kept.push(*point);
        }
        if inside(point) != inside(next) {
            let (from, to) = (a * point.0 + b * point.1, a * next.0 + b * next.1);
            let t = (limit - from) / (to - from);
            kept.push((
                point.0 + t * (next.0 - point.0),
                point.1 + t * (next.1 - point.1),
            ));
        }
    }
    kept
}

/// A coordinate to two places, without a trailing zero, as path markup takes it.
fn short(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests;
