//! A group of choices she sees all at once and takes one of: Windows' radio buttons, holding the
//! program's own values in place of their positions in the group.
//!
//! Windows' group reports a position, and reports it whatever moved the choice there: her key or
//! hand, the program's drawing, or the items changing under it. A program that hears every report
//! acts on choices she never made. The group here is told only of hers. A drawing gives the choice
//! by value, so one that changes the items keeps her choice where it now stands.

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;

use windows_reactor::{
    Border, Callback, Component, ComponentContext, ElementRef, RadioButtons, View, ViewContext,
};

/// Choices for a person to take one of, all in view, with one stop for the keyboard among them:
/// Windows' radio buttons, each choice named by its words. Her arrow keys move among them and
/// choose as they move, as Windows' group does.
///
/// Each choice is a value of the program's, and the program is told of the value she takes,
/// never of a position. [`on_chosen`](Self::on_chosen) is told only of a choice of hers, by key or
/// by hand: a choice a drawing holds, and the items a drawing changes, tell it nothing. Her choice
/// is told by the value she saw, even where a drawing made since no longer offers it. A value
/// offered twice is one choice, named by the words first given with it. A group offering nothing
/// draws nothing, and the keyboard does not stop at it.
///
/// Its place is the name given by [`named`](Self::named). The keyboard asked of
/// that place with [`focus`](crate::windows::focus) goes to the choice held, else to the first. Where it
/// already stands in the group, it stays where it is and nothing is chosen.
///
/// ```no_run
/// use pamba_windows::old::ui::{View, choice_group};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Place {
///     Payment,
/// }
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// enum Payment {
///     Cash,
///     Card,
///     Account,
/// }
///
/// // In the drawing: the payment held, if any, and a message of the program's for hers.
/// fn payment(messages: &pamba_windows::old::Messages<Payment>, held: Option<Payment>) -> View {
///     let offered = [(Payment::Cash, "Cash"), (Payment::Card, "Card"), (Payment::Account, "On account")];
///     let group = choice_group(offered)
///         .automation_name("Payment")
///         .named(Place::Payment)
///         .on_chosen(messages.callback(|payment| payment));
///     match group.choosing(held) {
///         Ok(group) => group.into(),
///         // The program says the payment it holds in words of its own beside the group.
///         Err(refused) => refused.offered().into(),
///     }
/// }
/// ```
pub struct ChoiceGroup<T> {
    given: Given<T>,
    reference: Option<ElementRef>,
}

/// What a drawing gives the group: the input its component compares from one drawing to the next.
#[derive(Clone)]
struct Given<T> {
    values: Rc<[T]>,
    words: Rc<[Rc<str>]>,
    held: Option<usize>,
    chosen: Option<Callback<T>>,
    name: Option<Rc<str>>,
}

impl<T: PartialEq> PartialEq for Given<T> {
    fn eq(&self, other: &Self) -> bool {
        self.values == other.values
            && self.words == other.words
            && self.held == other.held
            && self.chosen == other.chosen
            && self.name == other.name
    }
}

/// A group of `offered` choices, each a value of the program's and the words that name it, holding
/// no choice. A value given twice is one choice, with the first words given for it.
#[must_use]
pub fn choice_group<T: Clone + PartialEq + 'static>(
    offered: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> ChoiceGroup<T> {
    let mut values = Vec::new();
    let mut words = Vec::new();
    for (value, word) in offered {
        if !values.contains(&value) {
            values.push(value);
            words.push(Rc::from(word.into()));
        }
    }
    ChoiceGroup {
        given: Given {
            values: values.into(),
            words: words.into(),
            held: None,
            chosen: None,
            name: None,
        },
        reference: None,
    }
}

impl<T: Clone + PartialEq + 'static> ChoiceGroup<T> {
    /// The group holding `held`, or holding no choice.
    ///
    /// # Errors
    ///
    /// [`ChoiceNotOffered`] where `held` is a value the group does not offer. It carries the value
    /// and the same group holding no choice, for the program to draw with the value said in words
    /// of its own beside it.
    pub fn choosing(mut self, held: impl Into<Option<T>>) -> Result<Self, ChoiceNotOffered<T>> {
        let Some(value) = held.into() else {
            self.given.held = None;
            return Ok(self);
        };
        if let Some(index) = self
            .given
            .values
            .iter()
            .position(|offered| *offered == value)
        {
            self.given.held = Some(index);
            Ok(self)
        } else {
            self.given.held = None;
            Err(ChoiceNotOffered {
                held: value,
                offered: self,
            })
        }
    }

    /// Tells `chosen` the value of each choice she makes, by key or by hand, once for each.
    #[must_use]
    pub fn on_chosen(mut self, chosen: Callback<T>) -> Self {
        self.given.chosen = Some(chosen);
        self
    }

    /// The group as the one this drawing calls `name`, as
    /// [`Nameable::named`](crate::windows::Nameable::named) names a control.
    #[must_use]
    #[track_caller]
    pub fn named<K: Hash + Eq + Debug + 'static>(mut self, name: K) -> Self {
        self.reference = Some(crate::windows::named::component(name, Location::caller()));
        self
    }

    /// What a screen reader calls the group.
    #[must_use]
    pub fn automation_name(mut self, name: impl AsRef<str>) -> Self {
        self.given.name = Some(Rc::from(name.as_ref()));
        self
    }
}

impl<T> fmt::Debug for ChoiceGroup<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChoiceGroup")
            .field("words", &self.given.words)
            .field("held", &self.given.held)
            .finish_non_exhaustive()
    }
}

impl<T: Clone + PartialEq + 'static> From<ChoiceGroup<T>> for View {
    fn from(group: ChoiceGroup<T>) -> Self {
        let empty = group.given.values.is_empty();
        if crate::windows::refusal::reading() && !empty {
            let read = named(
                RadioButtons::new().items_source(group.given.words.iter().cloned()),
                &group.given,
            );
            crate::windows::refusal::inside(|| "Choice group".to_owned(), &read, true);
        }
        let Some(reference) = group.reference else {
            return if empty {
                Border::new().into()
            } else {
                Self::component::<Shown<T>>(group.given)
            };
        };
        // The border holds the place, and the layer finds it by this tag when its keyboard is
        // asked: a pass of Windows' own into the group would land on its first choice.
        if crate::windows::again::kept() {
            let reference = reference.clone();
            crate::windows::again::keep(move || {
                tag(&reference);
            });
        }
        let border = Border::new()
            .element_ref(&reference)
            .automation_id(&*tag(&reference));
        if empty {
            border.into()
        } else {
            border
                .content(Self::component::<Shown<T>>(group.given))
                .into()
        }
    }
}

/// Why a group could not hold a choice: the value is not among those it offers.
///
/// It is neither `Send` nor `Sync`, as the standard asks of an error, since it carries the group
/// it refused, whose callback belongs to the window's thread. It is made and read in the drawing,
/// on that thread, and has nowhere else to go.
pub struct ChoiceNotOffered<T> {
    held: T,
    offered: ChoiceGroup<T>,
}

impl<T> ChoiceNotOffered<T> {
    /// The value the group does not offer.
    #[must_use]
    pub const fn held(&self) -> &T {
        &self.held
    }

    /// The same group, holding no choice: what a program draws where it says the value it holds
    /// in words of its own beside the group.
    #[must_use]
    pub fn offered(self) -> ChoiceGroup<T> {
        self.offered
    }
}

impl<T: fmt::Debug> fmt::Debug for ChoiceNotOffered<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChoiceNotOffered")
            .field("held", &self.held)
            .field("offered", &self.offered)
            .finish()
    }
}

impl<T: fmt::Debug> fmt::Display for ChoiceNotOffered<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:?} is not among the choices offered",
            self.held
        )
    }
}

impl<T: fmt::Debug> Error for ChoiceNotOffered<T> {}

/// A report of Windows' group: the position it now shows, among the items of the drawing whose
/// callback it held when it raised the report.
struct Report<T> {
    position: Option<usize>,
    offered: Rc<[T]>,
}

/// The reports of a group showing `offered`, each told against those items. Windows' group raises
/// a report to the callback it holds at that moment, which a later drawing does not replace.
fn reporting<T>(offered: Rc<[T]>) -> impl Fn(Option<usize>) -> Report<T> {
    move |position| Report {
        position,
        offered: Rc::clone(&offered),
    }
}

/// Which reports of Windows' group are hers: the choice it last showed, held by the drawing or
/// told as hers, is no new choice, and neither is no choice.
struct Hearing<T> {
    shown: Option<T>,
}

impl<T: Clone + PartialEq> Hearing<T> {
    /// The value she chose, where `report` names a choice of hers, which the group then shows.
    fn heard(&mut self, report: &Report<T>) -> Option<T> {
        let value = report.offered.get(report.position?)?;
        if self.shown.as_ref() == Some(value) {
            return None;
        }
        self.shown = Some(value.clone());
        Some(value.clone())
    }
}

/// The group as drawn: Windows' radio buttons, whose reports reach the program only where they
/// are hers.
struct Shown<T> {
    given: Given<T>,
    hearing: Hearing<T>,
    /// The callback Windows' group reports to, made for the items now given.
    reports: Callback<Option<usize>>,
}

impl<T: Clone + PartialEq> Shown<T> {
    /// The choice the drawing `given` holds, if any.
    fn held(given: &Given<T>) -> Option<T> {
        given
            .held
            .and_then(|index| given.values.get(index))
            .cloned()
    }

    /// A drawing gives the group `input`. Returns whether it offers other items than the drawing
    /// before, whose reports are then told against items no longer shown.
    fn take(&mut self, input: &Given<T>) -> bool {
        let offered = *self.given.values != *input.values;
        self.given = input.clone();
        self.hearing.shown = Self::held(input);
        offered
    }

    /// The value she chose, where `report` names a choice of hers: told against the items the
    /// report was raised against, which a drawing made since may no longer offer.
    fn hear(&mut self, report: &Report<T>) -> Option<T> {
        self.hearing.heard(report)
    }
}

impl<T: Clone + PartialEq + 'static> Component for Shown<T> {
    type Input = Given<T>;
    type Message = Report<T>;

    fn create(input: &Self::Input, context: &ComponentContext<'_, Self>) -> Self {
        Self {
            given: input.clone(),
            hearing: Hearing {
                shown: Self::held(input),
            },
            reports: context.callback(reporting(Rc::clone(&input.values))),
        }
    }

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<'_, Self>) {
        if self.take(input) {
            self.reports = context.callback(reporting(Rc::clone(&input.values)));
        }
    }

    fn update(&mut self, report: Self::Message, _context: &ComponentContext<'_, Self>) {
        if let Some(value) = self.hear(&report)
            && let Some(chosen) = &self.given.chosen
        {
            chosen.call(value);
        }
    }

    fn view(&self, input: &Self::Input, _context: &mut ViewContext<Self>) -> View {
        // The callback is the same one until the items change, so Windows' group keeps its
        // handler, and a report it raised before a drawing still arrives, told against the items
        // it was raised against.
        named(
            RadioButtons::new()
                .items_source(input.words.iter().cloned())
                .selected_index(input.held)
                .on_selection_changed(self.reports.clone()),
            input,
        )
    }
}

/// `group` with the name a screen reader says for the group drawn of `given`, and its choices,
/// each by its words: what a reading of a drawing reads in place of the component's own view.
fn named<T>(group: RadioButtons, given: &Given<T>) -> View {
    match &given.name {
        Some(name) => group.automation_name(&**name).into(),
        None => group.into(),
    }
}

thread_local! {
    /// Each choice group's place and the tag its border holds, with whether the newest drawing
    /// drew it.
    static TAGS: RefCell<Vec<(ElementRef, Rc<str>, bool)>> = const { RefCell::new(Vec::new()) };
    /// The number of the next tag.
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// The tag of the border that holds the place `reference`, the same at every drawing that draws
/// it.
fn tag(reference: &ElementRef) -> Rc<str> {
    TAGS.with_borrow_mut(|tags| {
        if let Some((_, tag, drawn)) = tags.iter_mut().find(|(held, _, _)| held == reference) {
            *drawn = true;
            return Rc::clone(tag);
        }
        let number = NEXT.get();
        NEXT.set(number + 1);
        let tag: Rc<str> = Rc::from(format!("pamba-choice-group-{number}"));
        tags.push((reference.clone(), Rc::clone(&tag), true));
        tag
    })
}

/// The tag of the choice group whose place `reference` is, where a recent drawing drew one.
pub(crate) fn tag_of(reference: &ElementRef) -> Option<Rc<str>> {
    TAGS.with_borrow(|tags| {
        tags.iter()
            .find(|(held, _, _)| held == reference)
            .map(|(_, tag, _)| Rc::clone(tag))
    })
}

/// A drawing begins: the places the drawing before it did not draw are let go, so the places kept
/// are those of the two newest drawings at most.
pub(crate) fn drawing() {
    TAGS.with_borrow_mut(|tags| {
        tags.retain(|(_, _, drawn)| *drawn);
        for (_, _, drawn) in tags.iter_mut() {
            *drawn = false;
        }
    });
}

/// The window has gone.
pub(crate) fn gone() {
    TAGS.with_borrow_mut(Vec::clear);
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use windows_reactor::Callback;

    use super::{Given, Hearing, Report, Shown, choice_group, reporting};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Payment {
        Cash,
        Card,
        Account,
    }

    fn three() -> [(Payment, &'static str); 3] {
        [
            (Payment::Cash, "Cash"),
            (Payment::Card, "Card"),
            (Payment::Account, "On account"),
        ]
    }

    /// The group as a drawing gives it, shown with no callback of a program's.
    fn shown(given: &Given<Payment>) -> Shown<Payment> {
        Shown {
            given: given.clone(),
            hearing: Hearing {
                shown: Shown::held(given),
            },
            reports: Callback::new(|_| {}),
        }
    }

    fn report(offered: &[Payment], position: Option<usize>) -> Report<Payment> {
        reporting(Rc::from(offered))(position)
    }

    #[test]
    fn a_value_offered_twice_is_one_choice_named_by_its_first_words() {
        let group = choice_group([
            (Payment::Cash, "Cash"),
            (Payment::Card, "Card"),
            (Payment::Cash, "Notes"),
        ]);
        assert_eq!(&*group.given.values, &[Payment::Cash, Payment::Card]);
        assert_eq!(group.given.words.len(), 2);
        assert_eq!(&*group.given.words[0], "Cash");
    }

    #[test]
    fn a_group_offering_nothing_holds_no_choice() {
        let group = choice_group(Vec::<(Payment, &str)>::new());
        assert!(group.given.values.is_empty());
        assert_eq!(group.given.held, None);
    }

    #[test]
    fn a_held_value_is_held_at_its_place_in_the_group() {
        let group = choice_group(three()).choosing(Payment::Account).unwrap();
        assert_eq!(group.given.held, Some(2));
        let none = choice_group(three()).choosing(None).unwrap();
        assert_eq!(none.given.held, None);
    }

    #[test]
    fn a_held_value_not_offered_is_refused_with_the_group_holding_no_choice() {
        let offered = [(Payment::Cash, "Cash"), (Payment::Card, "Card")];
        let refused = choice_group(offered)
            .choosing(Payment::Account)
            .unwrap_err();
        assert_eq!(*refused.held(), Payment::Account);
        let group = refused.offered();
        assert_eq!(group.given.held, None);
        assert_eq!(&*group.given.values, &[Payment::Cash, Payment::Card]);
    }

    #[test]
    fn a_drawing_that_changes_the_items_keeps_her_choice_where_it_now_stands() {
        let before = choice_group(three()).choosing(Payment::Card).unwrap();
        assert_eq!(before.given.held, Some(1));
        let after = choice_group([
            (Payment::Account, "On account"),
            (Payment::Cash, "Cash"),
            (Payment::Card, "Card"),
        ])
        .choosing(Payment::Card)
        .unwrap();
        assert_eq!(after.given.held, Some(2));
    }

    #[test]
    fn the_choice_a_drawing_holds_tells_nothing() {
        let given = choice_group(three()).choosing(Payment::Card).unwrap().given;
        let mut group = shown(&given);
        assert_eq!(group.hear(&report(&given.values, Some(1))), None);
    }

    #[test]
    fn a_report_naming_no_choice_tells_nothing_and_leaves_the_choice_shown() {
        let given = choice_group(three()).choosing(Payment::Card).unwrap().given;
        let mut group = shown(&given);
        assert_eq!(group.hear(&report(&given.values, None)), None);
        assert_eq!(group.hearing.shown, Some(Payment::Card));
        assert_eq!(group.hear(&report(&given.values, Some(1))), None);
    }

    #[test]
    fn her_choice_is_told_once_by_its_value() {
        let given = choice_group(three()).choosing(Payment::Cash).unwrap().given;
        let mut group = shown(&given);
        let card = report(&given.values, Some(1));
        assert_eq!(group.hear(&card), Some(Payment::Card));
        assert_eq!(group.hear(&card), None);
        let cash = report(&given.values, Some(0));
        assert_eq!(group.hear(&cash), Some(Payment::Cash));
    }

    #[test]
    fn a_position_beyond_the_choices_tells_nothing() {
        let mut hearing = Hearing { shown: None };
        assert_eq!(hearing.heard(&report(&[Payment::Cash], Some(3))), None);
        assert_eq!(hearing.shown, None);
    }

    #[test]
    fn her_choice_is_told_against_the_items_shown_when_she_made_it() {
        let first = choice_group(three()).given;
        let mut group = shown(&first);
        let account = report(&first.values, Some(2));
        let reordered = choice_group([
            (Payment::Account, "On account"),
            (Payment::Cash, "Cash"),
            (Payment::Card, "Card"),
        ])
        .choosing(Payment::Cash)
        .unwrap()
        .given;
        assert!(group.take(&reordered));
        assert_eq!(group.hear(&account), Some(Payment::Account));
    }

    #[test]
    fn her_choice_is_told_where_a_later_drawing_no_longer_offers_it() {
        let first = choice_group(three()).given;
        let mut group = shown(&first);
        let account = report(&first.values, Some(2));
        let withdrawn = choice_group([(Payment::Cash, "Cash"), (Payment::Card, "Card")]).given;
        assert!(group.take(&withdrawn));
        assert_eq!(group.hear(&account), Some(Payment::Account));
    }

    #[test]
    fn her_choice_where_a_later_drawing_holds_another_at_its_position_is_told() {
        let first = choice_group(three()).given;
        let mut group = shown(&first);
        let account = report(&first.values, Some(2));
        let moved = choice_group([
            (Payment::Cash, "Cash"),
            (Payment::Account, "On account"),
            (Payment::Card, "Card"),
        ])
        .choosing(Payment::Card)
        .unwrap()
        .given;
        assert!(group.take(&moved));
        assert_eq!(group.hear(&account), Some(Payment::Account));
    }

    #[test]
    fn a_drawing_that_offers_the_same_items_keeps_the_callback() {
        let first = choice_group(three()).given;
        let mut group = shown(&first);
        let held = choice_group(three()).choosing(Payment::Card).unwrap().given;
        assert!(!group.take(&held));
        assert_eq!(group.hearing.shown, Some(Payment::Card));
    }
}
