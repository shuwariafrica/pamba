//! A group of choices she sees all at once and takes one of: Windows' radio buttons, holding the
//! program's own values in place of their positions in the group.
//!
//! Windows' group reports a position, and reports it whatever moved the choice there: her key or
//! hand, the program's drawing, or the items changing under it. A program that hears every report
//! acts on choices she never made. The group here is told only of hers. A drawing gives the choice
//! by value, so one that changes the items keeps her choice where it now stands.

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::fmt;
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
/// by hand: a choice a drawing holds, and the items a drawing changes, tell it nothing. A value
/// offered twice is one choice, named by the words first given with it. A group offering nothing
/// draws nothing, and the keyboard does not stop at it.
///
/// Its place is the reference given by [`element_ref`](Self::element_ref). The keyboard asked of
/// that place with [`focus`](crate::focus) goes to the choice held, else to the first. Where it
/// already stands in the group, it stays where it is and nothing is chosen.
///
/// ```no_run
/// use pamba_windows::ui::{View, choice_group};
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
/// fn payment(messages: &pamba_windows::Messages<Payment>, held: Option<Payment>) -> View {
///     let offered = [(Payment::Cash, "Cash"), (Payment::Card, "Card"), (Payment::Account, "On account")];
///     let group = choice_group(offered)
///         .automation_name("Payment")
///         .element_ref(&pamba_windows::named(Place::Payment))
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

    /// Gives the group the place `reference` is the reference of.
    #[must_use]
    pub fn element_ref(mut self, reference: &ElementRef) -> Self {
        self.reference = Some(reference.clone());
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
        let Some(reference) = group.reference else {
            return if empty {
                Border::new().into()
            } else {
                Self::component::<Shown<T>>(group.given)
            };
        };
        // The border holds the place, and the layer finds it by this tag when its keyboard is
        // asked: a pass of Windows' own into the group would land on its first choice.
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

/// Which reports of Windows' group are hers: the position it last showed, given by the drawing or
/// by her, is no new choice, and neither is no position.
#[derive(Clone, Copy, Debug, Default)]
struct Hearing {
    shown: Option<usize>,
}

impl Hearing {
    /// The value she chose, where `heard` is a choice of hers among `values`, which it then shows.
    fn heard<T: Clone>(&mut self, values: &[T], heard: Option<usize>) -> Option<T> {
        let index = heard.filter(|index| Some(*index) != self.shown)?;
        let value = values.get(index).cloned()?;
        self.shown = Some(index);
        Some(value)
    }
}

/// The group as drawn: Windows' radio buttons, whose reports reach the program only where they
/// are hers.
struct Shown<T> {
    given: Given<T>,
    hearing: Hearing,
}

impl<T: Clone + PartialEq + 'static> Component for Shown<T> {
    type Input = Given<T>;
    type Message = Option<usize>;

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        Self {
            given: input.clone(),
            hearing: Hearing { shown: input.held },
        }
    }

    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        self.given = input.clone();
        self.hearing.shown = input.held;
    }

    fn update(&mut self, heard: Self::Message, _context: &ComponentContext<'_, Self>) {
        if let Some(value) = self.hearing.heard(&self.given.values, heard)
            && let Some(chosen) = &self.given.chosen
        {
            chosen.call(value);
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        // A callback of the component's own is the same one at every drawing, so Windows' group
        // keeps its handler, and a report it queued before a drawing still arrives.
        let group = RadioButtons::new()
            .items_source(input.words.iter().cloned())
            .selected_index(input.held)
            .on_selection_changed(context.callback(|heard: Option<usize>| heard));
        match &input.name {
            Some(name) => group.automation_name(&**name).into(),
            None => group.into(),
        }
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
    use super::{Hearing, choice_group};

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
        let values = [Payment::Cash, Payment::Card, Payment::Account];
        let mut hearing = Hearing { shown: Some(1) };
        assert_eq!(hearing.heard(&values, Some(1)), None);
        assert_eq!(hearing.heard(&values, None), None);
    }

    #[test]
    fn her_choice_is_told_once_by_its_value() {
        let values = [Payment::Cash, Payment::Card, Payment::Account];
        let mut hearing = Hearing { shown: Some(0) };
        assert_eq!(hearing.heard(&values, Some(1)), Some(Payment::Card));
        assert_eq!(hearing.heard(&values, Some(1)), None);
        assert_eq!(hearing.heard(&values, Some(0)), Some(Payment::Cash));
    }

    #[test]
    fn a_position_beyond_the_choices_tells_nothing() {
        let values = [Payment::Cash];
        let mut hearing = Hearing { shown: None };
        assert_eq!(hearing.heard(&values, Some(3)), None);
        assert_eq!(hearing.shown, None);
    }
}
