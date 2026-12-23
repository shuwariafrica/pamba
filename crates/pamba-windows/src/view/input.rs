//! What a person sets: something on or off, one of several, a number along a range.

use std::ops::RangeInclusive;
use std::rc::Rc;

use super::{Attrs, Kind, SendsOf, View, element};

/// How something on or off is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ToggleLook {
    /// A box that holds a tick: something agreed to or picked out, taken with the rest of a
    /// form.
    Checkbox,
    /// A switch: a setting that holds from the moment it is turned.
    Switch,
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

fn toggle<M>(words: impl Into<Box<str>>, on: bool, look: ToggleLook) -> Toggle<M> {
    Toggle {
        attrs: Attrs::default(),
        spec: ToggleSpec {
            words: words.into(),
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
pub fn checkbox<M>(words: impl Into<Box<str>>, checked: bool) -> Toggle<M> {
    toggle(words, checked, ToggleLook::Checkbox)
}

/// A switch that stands on while `on`, called `words`: a setting a person expects to hold from
/// the moment she turns it.
pub fn switch<M>(words: impl Into<Box<str>>, on: bool) -> Toggle<M> {
    toggle(words, on, ToggleLook::Switch)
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
}

/// What a [`Choice`] holds once it is a view.
pub(crate) struct ChoiceSpec<M> {
    pub(crate) options: Rc<[Box<str>]>,
    pub(crate) chosen: Option<usize>,
    pub(crate) look: ChoiceLook,
    pub(crate) label: Option<Box<str>>,
    pub(crate) choose: Option<SendsOf<usize, M>>,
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
            kind: Kind::Choice(Box::new(choice.spec)),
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
    W: Into<Box<str>>,
{
    let (values, words): (Vec<T>, Vec<Box<str>>) = options
        .into_iter()
        .map(|(value, words)| (value, words.into()))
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
    W: Into<Box<str>>,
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
    W: Into<Box<str>>,
{
    one_of(options, chosen, ChoiceLook::Closed)
}

impl<M, T: Clone + 'static> Choice<M, T> {
    /// What the program is sent when she chooses: what `message` makes of the option's value.
    pub fn on_choose(mut self, message: impl Fn(T) -> M + 'static) -> Self {
        let values = Rc::clone(&self.values);
        self.spec.choose = Some(Rc::new(move |at: usize| {
            // An option Windows reports is one of those given it.
            let value = values.get(at).or_else(|| values.first());
            match value {
                Some(value) => message(value.clone()),
                None => unreachable!("a choice with no option reports none chosen"),
            }
        }));
        self
    }
}

impl<M, T> Choice<M, T> {
    /// What is being chosen, shown above the options and said by a screen reader as their name.
    pub fn label(mut self, label: impl Into<Box<str>>) -> Self {
        self.spec.label = Some(label.into());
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
    pub fn label(mut self, label: impl Into<Box<str>>) -> Self {
        self.spec.label = Some(label.into());
        self
    }
}
