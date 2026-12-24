//! What a person sets: something on or off, one of several, a number along a range.

use std::ops::RangeInclusive;
use std::rc::Rc;

use super::{Attrs, Kind, SendsAt, SendsOf, View, element};

/// How something on or off is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ToggleLook {
    /// A box that holds a tick: something agreed to or picked out, taken with the rest of a
    /// form.
    Checkbox,
    /// A switch: a setting that holds from the moment it is turned.
    Switch,
    /// A button that stays pressed: something on while she works, as bold in a line of marks.
    Button,
}

/// What a [`Toggle`] holds.
pub(crate) struct ToggleSpec<M> {
    pub(crate) words: Box<str>,
    pub(crate) on: bool,
    pub(crate) look: ToggleLook,
    pub(crate) change: Option<SendsOf<bool, M>>,
}

element! {
    /// Something on or off, as [`checkbox`] and [`switch`] give it.
    Toggle<M>(ToggleSpec<M>) => Toggle
}

fn toggle<M>(words: impl AsRef<str>, on: bool, look: ToggleLook) -> Toggle<M> {
    Toggle {
        attrs: Attrs::default(),
        spec: ToggleSpec {
            words: words.as_ref().into(),
            on,
            look,
            change: None,
        },
    }
}

/// A box that holds a tick while `checked`, with `words` beside it: something agreed to or
/// picked out, which a person expects to be taken with the rest of a form.
///
/// ```
/// use pamba_windows::view::{View, checkbox};
///
/// fn receipt(wanted: bool) -> View<bool> {
///     checkbox("Print a receipt", wanted).on_change(|wanted| wanted).into()
/// }
/// # let _ = receipt(true);
/// ```
pub fn checkbox<M>(words: impl AsRef<str>, checked: bool) -> Toggle<M> {
    toggle(words, checked, ToggleLook::Checkbox)
}

/// A switch that stands on while `on`, called `words`: a setting a person expects to hold from
/// the moment she turns it.
pub fn switch<M>(words: impl AsRef<str>, on: bool) -> Toggle<M> {
    toggle(words, on, ToggleLook::Switch)
}

/// A button that stays pressed while `on`, showing `words`: something that is on while she
/// works and is turned by a press, as bold is among the marks over a text. A screen reader says
/// whether it is pressed.
pub fn toggle_button<M>(words: impl AsRef<str>, on: bool) -> Toggle<M> {
    toggle(words, on, ToggleLook::Button)
}

impl<M> Toggle<M> {
    /// What the program is sent when she turns it: what `message` makes of how it then stands.
    /// With none, it cannot be turned and is drawn so.
    pub fn on_change(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.spec.change = Some(Rc::new(message));
        self
    }
}

/// How one of several is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ChoiceLook {
    /// Every option in sight.
    Open,
    /// The chosen option alone, and the rest in a list that opens.
    Closed,
    /// Each option a tab in a strip, the chosen one drawn as in front.
    Tabs,
}

/// What a [`Choice`] holds once it is a view.
pub(crate) struct ChoiceSpec<M> {
    pub(crate) options: Rc<[Box<str>]>,
    pub(crate) chosen: Option<usize>,
    pub(crate) look: ChoiceLook,
    pub(crate) label: Option<Box<str>>,
    pub(crate) choose: Option<SendsAt<M>>,
    /// What closing a tab sends, where she may close tabs.
    pub(crate) close: Option<SendsAt<M>>,
}

/// One of several, as [`choice`] and [`picker`] give it. `T` is the program's own value for an
/// option.
#[must_use = "a view is drawn only where it is given to a window or to another view"]
pub struct Choice<M, T> {
    attrs: Attrs<M>,
    values: Rc<[T]>,
    spec: ChoiceSpec<M>,
}

impl<M, T> super::Element<M> for Choice<M, T> {
    fn attrs(&mut self) -> &mut Attrs<M> {
        &mut self.attrs
    }
}

impl<M, T> From<Choice<M, T>> for View<M> {
    fn from(choice: Choice<M, T>) -> Self {
        Self {
            attrs: choice.attrs,
            ..Self::of(Kind::Choice(Box::new(choice.spec)))
        }
    }
}

fn one_of<M, T, W>(
    options: impl IntoIterator<Item = (T, W)>,
    chosen: Option<&T>,
    look: ChoiceLook,
) -> Choice<M, T>
where
    T: PartialEq,
    W: AsRef<str>,
{
    let (values, words): (Vec<T>, Vec<Box<str>>) = options
        .into_iter()
        .map(|(value, words)| (value, words.as_ref().into()))
        .unzip();
    let chosen = chosen.and_then(|chosen| values.iter().position(|value| value == chosen));
    Choice {
        attrs: Attrs::default(),
        values: values.into(),
        spec: ChoiceSpec {
            options: words.into(),
            chosen,
            look,
            label: None,
            choose: None,
            close: None,
        },
    }
}

/// One of several, every option in sight: each is the program's own value with the words she
/// reads for it, and `chosen` is the one that stands chosen, where any does. For a few options
/// she should compare before she chooses.
///
/// ```
/// use pamba_windows::view::{View, choice};
///
/// #[derive(Clone, Copy, PartialEq)]
/// enum Means {
///     Cash,
///     Card,
/// }
///
/// fn means(chosen: Option<Means>) -> View<Means> {
///     choice([(Means::Cash, "Cash"), (Means::Card, "Card")], chosen.as_ref())
///         .label("Paid by")
///         .on_choose(|means| means)
///         .into()
/// }
/// # let _ = means(None);
/// ```
///
/// A `chosen` that is none of the options is drawn as none chosen.
pub fn choice<M, T, W>(
    options: impl IntoIterator<Item = (T, W)>,
    chosen: Option<&T>,
) -> Choice<M, T>
where
    T: PartialEq,
    W: AsRef<str>,
{
    one_of(options, chosen, ChoiceLook::Open)
}

/// One of several, shown as the chosen option alone with the rest in a list that opens: for
/// many options, or little room. As [`choice`] otherwise.
pub fn picker<M, T, W>(
    options: impl IntoIterator<Item = (T, W)>,
    chosen: Option<&T>,
) -> Choice<M, T>
where
    T: PartialEq,
    W: AsRef<str>,
{
    one_of(options, chosen, ChoiceLook::Closed)
}

/// One of several as tabs in a strip: each option is the program's own value with the words on
/// its tab, and `chosen` is the tab in front. The program draws beneath the strip what the
/// chosen tab holds, so only that is built.
///
/// She moves among tabs by a press, by the arrows where the keyboard stands on the strip, and
/// by Ctrl+Tab. With [`on_close`](Choice::on_close) each tab has a mark that closes it.
///
/// ```
/// use pamba_windows::view::{View, column, tabs, text};
///
/// #[derive(Clone, Copy, PartialEq)]
/// enum Page {
///     Day,
///     Week,
/// }
///
/// fn pages(page: Page) -> View<Page> {
///     column((
///         tabs([(Page::Day, "Day"), (Page::Week, "Week")], Some(&page)).on_choose(|page| page),
///         match page {
///             Page::Day => text("Today's visits"),
///             Page::Week => text("This week's visits"),
///         },
///     ))
///     .into()
/// }
/// # let _ = pages(Page::Day);
/// ```
pub fn tabs<M, T, W>(options: impl IntoIterator<Item = (T, W)>, chosen: Option<&T>) -> Choice<M, T>
where
    T: PartialEq,
    W: AsRef<str>,
{
    one_of(options, chosen, ChoiceLook::Tabs)
}

impl<M, T: Clone + 'static> Choice<M, T> {
    /// She may close a tab, and the program is sent what `message` makes of that tab's value.
    /// The tab stands until the program stops giving it. For [`tabs`] alone.
    pub fn on_close(mut self, message: impl Fn(T) -> M + 'static) -> Self {
        let values = Rc::clone(&self.values);
        self.spec.close = Some(Rc::new(move |at: usize| {
            values.get(at).map(|value| message(value.clone()))
        }));
        self
    }

    /// What the program is sent when she chooses: what `message` makes of the option's value.
    pub fn on_choose(mut self, message: impl Fn(T) -> M + 'static) -> Self {
        let values = Rc::clone(&self.values);
        self.spec.choose = Some(Rc::new(move |at: usize| {
            values.get(at).map(|value| message(value.clone()))
        }));
        self
    }
}

impl<M, T> Choice<M, T> {
    /// What is being chosen, shown above the options and said by a screen reader as their name.
    pub fn label(mut self, label: impl AsRef<str>) -> Self {
        self.spec.label = Some(label.as_ref().into());
        self
    }
}

/// What a [`Slider`] holds.
pub(crate) struct SliderSpec<M> {
    pub(crate) value: f64,
    pub(crate) least: f64,
    pub(crate) most: f64,
    pub(crate) step: Option<f64>,
    pub(crate) label: Option<Box<str>>,
    pub(crate) change: Option<SendsOf<f64, M>>,
}

impl<M> SliderSpec<M> {
    /// Where the thumb stands: at the nearer end for a value outside the range, and at its
    /// beginning for one that is no number.
    pub(crate) fn stands(&self) -> f64 {
        if self.value.is_finite() {
            self.value.max(self.least).min(self.most)
        } else {
            self.least
        }
    }
}

element! {
    /// A number along a range, as [`slider`] gives it.
    Slider<M>(SliderSpec<M>) => Slider
}

/// A number she sets by moving a thumb along `range`, standing at `value`: for an amount whose
/// feel matters more than its figure, such as how loud or how far.
pub fn slider<M>(value: f64, range: RangeInclusive<f64>) -> Slider<M> {
    Slider {
        attrs: Attrs::default(),
        spec: SliderSpec {
            value,
            least: *range.start(),
            most: *range.end(),
            step: None,
            label: None,
            change: None,
        },
    }
}

impl<M> Slider<M> {
    /// What the program is sent as she moves it: what `message` makes of where it then stands.
    pub fn on_change(mut self, message: impl Fn(f64) -> M + 'static) -> Self {
        self.spec.change = Some(Rc::new(message));
        self
    }

    /// The thumb stands only at multiples of `step` from the range's start.
    pub fn step(mut self, step: f64) -> Self {
        self.spec.step = Some(step);
        self
    }

    /// What the number is, shown above the slider and said by a screen reader as its name.
    pub fn label(mut self, label: impl AsRef<str>) -> Self {
        self.spec.label = Some(label.as_ref().into());
        self
    }
}

/// A day of the calendar, by its year, its month from 1 to 12 and its day of the month: a
/// booking's day, a birthday. It holds no time and no place, so it is the same day wherever the
/// computer is.
///
/// ```
/// use pamba_windows::view::Date;
///
/// assert!(Date::new(2028, 2, 29).is_some());
/// assert!(Date::new(2027, 2, 29).is_none());
/// assert!(Date::new(2027, 1, 31) < Date::new(2027, 2, 1));
/// assert_eq!(Date::new(2027, 3, 9).map(|day| day.to_string()).as_deref(), Some("2027-03-09"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// The day of that year, month and day of the month, where the calendar has such a day
    /// between the years 1602 and 9999, which are the days Windows' own calendar shows.
    #[must_use]
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if year < 1602 || year > 9999 || month < 1 || month > 12 || day < 1 {
            return None;
        }
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if day > days {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Its year.
    #[must_use]
    pub const fn year(self) -> i32 {
        self.year
    }

    /// Its month, from 1 to 12.
    #[must_use]
    pub const fn month(self) -> u8 {
        self.month
    }

    /// Its day of the month, from 1.
    #[must_use]
    pub const fn day(self) -> u8 {
        self.day
    }
}

/// A day as `2027-03-09`: its year, month and day of the month, each in figures.
impl std::fmt::Display for Date {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

/// What a [`DateField`] holds.
pub(crate) struct DateSpec<M> {
    pub(crate) value: Option<Date>,
    pub(crate) first: Option<Date>,
    pub(crate) last: Option<Date>,
    pub(crate) label: Option<Box<str>>,
    pub(crate) placeholder: Option<Box<str>>,
    pub(crate) change: Option<SendsOf<Option<Date>, M>>,
}

element! {
    /// A day she picks from a calendar, as [`date_field`] gives it.
    DateField<M>(DateSpec<M>) => Date
}

/// A day she picks from a calendar that opens beneath the field, holding `value` or no day.
/// The calendar is Windows' own, in her language, her calendar and her first day of the week.
///
/// ```
/// use pamba_windows::view::{Date, View, date_field};
///
/// fn born(held: Option<Date>) -> View<Option<Date>> {
///     date_field(held).label("Born").on_change(|day| day).into()
/// }
/// # let _ = born(Date::new(1990, 5, 17));
/// ```
pub fn date_field<M>(value: Option<Date>) -> DateField<M> {
    DateField {
        attrs: Attrs::default(),
        spec: DateSpec {
            value,
            first: None,
            last: None,
            label: None,
            placeholder: None,
            change: None,
        },
    }
}

impl<M> DateField<M> {
    /// What the program is sent when she picks a day or clears the field: what `message` makes
    /// of the day it then holds.
    pub fn on_change(mut self, message: impl Fn(Option<Date>) -> M + 'static) -> Self {
        self.spec.change = Some(Rc::new(message));
        self
    }

    /// The days she may pick: none before the first of `days` and none after the last. A value
    /// outside them is shown as no day.
    pub fn range(mut self, days: RangeInclusive<Date>) -> Self {
        self.spec.first = Some(*days.start());
        self.spec.last = Some(*days.end());
        self
    }

    /// What the day is, shown above the field and said by a screen reader as its name.
    pub fn label(mut self, label: impl AsRef<str>) -> Self {
        self.spec.label = Some(label.as_ref().into());
        self
    }

    /// Words shown in the field while it holds no day.
    pub fn placeholder(mut self, words: impl AsRef<str>) -> Self {
        self.spec.placeholder = Some(words.as_ref().into());
        self
    }
}

/// What a [`NumberField`] holds.
pub(crate) struct NumberSpec<M> {
    pub(crate) value: Option<f64>,
    pub(crate) least: Option<f64>,
    pub(crate) most: Option<f64>,
    pub(crate) step: Option<f64>,
    pub(crate) label: Option<Box<str>>,
    pub(crate) change: Option<SendsOf<Option<f64>, M>>,
}

element! {
    /// A number she types or steps, as [`number_field`] gives it.
    NumberField<M>(NumberSpec<M>) => Number
}

/// A number she types, holding `value` or nothing: Windows' own field for one, which takes
/// figures in her own way of writing them, and with [`step`](NumberField::step) is moved by the
/// arrows and by marks of its own.
///
/// The program is told when she leaves the field or presses Enter in it, and not at each key:
/// what she has half typed is no number yet. A key of the window's, an answer to a dialog and a
/// closing of the window take what stands typed as that number first.
pub fn number_field<M>(value: Option<f64>) -> NumberField<M> {
    NumberField {
        attrs: Attrs::default(),
        spec: NumberSpec {
            value,
            least: None,
            most: None,
            step: None,
            label: None,
            change: None,
        },
    }
}

impl<M> NumberField<M> {
    /// What the program is sent when the number changes: what `message` makes of the number it then
    /// holds, or of none where she cleared it. Typing that is no number, such as `12a` or `1 500`,
    /// is not taken: the field shows the number it held before, and nothing is sent.
    pub fn on_change(mut self, message: impl Fn(Option<f64>) -> M + 'static) -> Self {
        self.spec.change = Some(Rc::new(message));
        self
    }

    /// The least and the most the number may be: one outside them is brought to the nearer.
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.spec.least = Some(*range.start());
        self.spec.most = Some(*range.end());
        self
    }

    /// The arrows up and down, and two marks in the field, move the number by `step`.
    pub fn step(mut self, step: f64) -> Self {
        self.spec.step = Some(step);
        self
    }

    /// What the number is, shown above the field and said by a screen reader as its name.
    pub fn label(mut self, label: impl AsRef<str>) -> Self {
        self.spec.label = Some(label.as_ref().into());
        self
    }
}
