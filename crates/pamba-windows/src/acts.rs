//! A row of acts that keeps in view as many as its width holds and folds the rest into its own
//! menu, by Windows' measure of the words at the font, scale and text size she has.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use windows_reactor::{
    AppBarButton, Border, Callback, CommandBar, Component, ComponentContext, ElementRef, Icon,
    View, ViewContext, keyed,
};

use crate::xaml::rows;

/// One act of a row: the words that name it, the press it hands back, and what else the row shows
/// of it.
#[derive(Clone, PartialEq)]
pub struct Act {
    words: Rc<str>,
    press: Callback<()>,
    sign: Option<Icon>,
    fold_order: u16,
    enabled: bool,
}

/// An act named by `words`, whose press is handed to `press` as a button's is.
#[must_use]
pub fn act(words: impl AsRef<str>, press: Callback<()>) -> Act {
    Act {
        words: Rc::from(words.as_ref()),
        press,
        sign: None,
        fold_order: 0,
        enabled: true,
    }
}

impl Act {
    /// The sign shown before its words.
    #[must_use]
    pub fn sign(mut self, sign: impl Into<Icon>) -> Self {
        self.sign = Some(sign.into());
        self
    }

    /// When it folds into the row's menu where the row is short of room. Acts given an order fold
    /// before every act given none, the lowest order first, all acts of one order together; then
    /// those given none fold from the row's end. 0 is the order of an act given none.
    #[must_use]
    pub const fn fold_order(mut self, order: u16) -> Self {
        self.fold_order = order;
        self
    }

    /// Whether it takes a press: one that does not is shown greyed, in the row or its menu alike.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn button(&self) -> AppBarButton {
        let button = AppBarButton::new()
            .label(&*self.words)
            .is_enabled(self.enabled)
            .on_click(self.press.clone());
        match &self.sign {
            Some(sign) => button.icon(sign.clone()),
            None => button,
        }
    }
}

impl fmt::Debug for Act {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Act")
            .field("words", &self.words)
            .field("fold_order", &self.fold_order)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

/// A row of acts, each its words beside its sign, in the order given. The row keeps as many acts
/// in view as its width holds and folds the rest into its own menu, by Windows' measure, again at
/// each change of its width, her scale or her text size; the menu holds the folded acts in their
/// order, then Windows' line, then the row's own items. Her keyboard stops once at the row and
/// moves among its acts by arrow, as Windows' row has it. A press of an act is handed back as a
/// button's is.
///
/// An act is known by its words: an act given words that an earlier act of the row has is not
/// shown. Its place is the reference given by [`element_ref`](Self::element_ref).
///
/// ```no_run
/// use pamba_windows::ui::{Symbol, View, act, act_row};
///
/// #[derive(Clone, Debug)]
/// enum Message {
///     Charge,
///     Refund,
///     Print,
///     Void,
/// }
///
/// // In the drawing: Charge stays longest, Print folds first, and Void is always in the menu.
/// fn acts(messages: &pamba_windows::Messages<Message>) -> View {
///     act_row([
///         act("Charge", messages.press(Message::Charge)).sign(Symbol::Accept),
///         act("Refund", messages.press(Message::Refund)),
///         act("Print", messages.press(Message::Print)).sign(Symbol::Print).fold_order(1),
///     ])
///     .menu([act("Void", messages.press(Message::Void))])
///     .automation_name("Sale")
///     .into()
/// }
/// ```
pub struct ActRow {
    given: Given,
    reference: Option<ElementRef>,
}

/// What a drawing gives the row: the input its component compares from one drawing to the next.
#[derive(Clone, PartialEq)]
struct Given {
    acts: Rc<[Act]>,
    menu: Rc<[Act]>,
    name: Option<Rc<str>>,
}

/// A row of `acts`, in the order given, with nothing in its menu but what it folds.
#[must_use]
pub fn act_row(acts: impl IntoIterator<Item = Act>) -> ActRow {
    ActRow {
        given: Given {
            acts: known(acts, &[]).into(),
            menu: Rc::from([]),
            name: None,
        },
        reference: None,
    }
}

/// The acts of `given` whose words neither an earlier one nor any of `before` has.
fn known(given: impl IntoIterator<Item = Act>, before: &[Act]) -> Vec<Act> {
    let mut kept: Vec<Act> = Vec::new();
    for act in given {
        let taken = |other: &Act| other.words == act.words;
        if !before.iter().any(taken) && !kept.iter().any(taken) {
            kept.push(act);
        }
    }
    kept
}

impl ActRow {
    /// The row's own items, after the acts it folds in its menu. An item given words that an act
    /// of the row or an earlier item has is not shown.
    #[must_use]
    pub fn menu(mut self, items: impl IntoIterator<Item = Act>) -> Self {
        self.given.menu = known(items, &self.given.acts).into();
        self
    }

    /// Gives the row the place `reference` is the reference of.
    #[must_use]
    pub fn element_ref(mut self, reference: &ElementRef) -> Self {
        self.reference = Some(reference.clone());
        self
    }

    /// What a screen reader calls the row.
    #[must_use]
    pub fn automation_name(mut self, name: impl AsRef<str>) -> Self {
        self.given.name = Some(Rc::from(name.as_ref()));
        self
    }
}

impl fmt::Debug for ActRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ActRow")
            .field("acts", &self.given.acts)
            .field("menu", &self.given.menu)
            .finish_non_exhaustive()
    }
}

impl From<ActRow> for View {
    fn from(row: ActRow) -> Self {
        let shown = Self::component::<Shown>(row.given);
        match row.reference {
            // A place's border passes the keyboard asked of it to the row's first act.
            Some(reference) => Border::new().element_ref(&reference).content(shown).into(),
            None => shown,
        }
    }
}

/// What of a row its fold reads and the reactor does not carry: each act's sign and fold order,
/// by its words.
#[derive(Clone, Debug, PartialEq)]
struct Folding {
    acts: Vec<(Rc<str>, Option<Icon>, u16)>,
}

impl Folding {
    fn of(acts: &[Act]) -> Self {
        Self {
            acts: acts
                .iter()
                .map(|act| (Rc::clone(&act.words), act.sign.clone(), act.fold_order))
                .collect(),
        }
    }

    /// Each act's fold order by its words.
    fn orders(&self) -> HashMap<Rc<str>, u16> {
        self.acts
            .iter()
            .map(|(words, _, order)| (Rc::clone(words), *order))
            .collect()
    }

    /// Whether a row that showed `self` and now shows `now` must fold again from all its acts.
    /// Windows folds again by itself where the acts it holds change, as they do where an act's
    /// words change, since an act is known by them; and folds more where the acts it keeps grow.
    /// It folds again for nothing else: an act it keeps whose sign or order changed is folded
    /// again here.
    fn refolds(&self, now: &Self) -> bool {
        now.acts.iter().any(|(words, sign, order)| {
            self.acts
                .iter()
                .find(|(was, _, _)| was == words)
                .is_some_and(|(_, was_sign, was_order)| was_sign != sign || was_order != order)
        })
    }
}

/// The row as drawn: Windows' command bar, holding the acts and the row's items, written to once
/// each drawing of it stands.
struct Shown {
    /// The tag the layer finds the row by, its own for its life.
    tag: Rc<str>,
    folding: Folding,
    /// The drawing that gave `folding` changed what Windows does not fold again by itself.
    refold: bool,
}

thread_local! {
    static ROWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl Component for Shown {
    type Input = Given;
    type Message = ();

    fn create(input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let row = ROWS.get();
        ROWS.set(row.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-row-{row}")),
            folding: Folding::of(&input.acts),
            refold: false,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, _context: &ComponentContext<'_, Self>) {
        let now = Folding::of(&input.acts);
        self.refold = self.folding.refolds(&now);
        self.folding = now;
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let keyed = |acts: &[Act]| {
            acts.iter()
                .map(|act| keyed(&*act.words, act.button()))
                .collect::<Vec<_>>()
        };
        let mut bar = CommandBar::new()
            .automation_id(&*self.tag)
            .keyed_primary_commands(keyed(&input.acts))
            .keyed_secondary_commands(keyed(&input.menu));
        if let Some(name) = &input.name {
            bar = bar.automation_name(&**name);
        }
        let (tag, orders, refold) = (Rc::clone(&self.tag), self.folding.orders(), self.refold);
        // Once the drawing stands, before Windows measures it; again whenever a drawing changes
        // what is written, which the reactor's reuse of an act would otherwise leave as it was.
        context.use_effect(
            "pamba-windows: a row's fold",
            (Rc::clone(&self.tag), self.folding.clone(), self.refold),
            move || {
                rows::fold(&tag, &orders, refold);
                None
            },
        );
        bar.into()
    }
}

#[cfg(test)]
mod tests {
    use super::{Act, Folding, act, known};
    use windows_reactor::{Callback, Symbol};

    fn acts(given: &[(&str, Option<Symbol>, u16)]) -> Vec<Act> {
        given
            .iter()
            .map(|(words, sign, order)| {
                let made = act(*words, Callback::new(|()| {})).fold_order(*order);
                match sign {
                    Some(sign) => made.sign(*sign),
                    None => made,
                }
            })
            .collect()
    }

    fn folding(given: &[(&str, Option<Symbol>, u16)]) -> Folding {
        Folding::of(&acts(given))
    }

    const ROW: &[(&str, Option<Symbol>, u16)] = &[
        ("Charge", Some(Symbol::Accept), 0),
        ("Refund", None, 2),
        ("Print", Some(Symbol::Print), 1),
    ];

    #[test]
    fn a_row_drawn_again_as_it_was_is_not_folded_again() {
        assert!(!folding(ROW).refolds(&folding(ROW)));
    }

    #[test]
    fn an_act_kept_whose_order_changed_is_folded_again() {
        let reordered = [
            ROW[0],
            ("Refund", None, 1),
            ("Print", Some(Symbol::Print), 2),
        ];
        assert!(folding(ROW).refolds(&folding(&reordered)));
        let ordered = [("Charge", Some(Symbol::Accept), 3), ROW[1], ROW[2]];
        assert!(folding(ROW).refolds(&folding(&ordered)));
    }

    #[test]
    fn an_act_kept_whose_sign_changed_is_folded_again() {
        let unsigned = [("Charge", None, 0), ROW[1], ROW[2]];
        assert!(folding(ROW).refolds(&folding(&unsigned)));
        let resigned = [("Charge", Some(Symbol::Cancel), 0), ROW[1], ROW[2]];
        assert!(folding(ROW).refolds(&folding(&resigned)));
    }

    #[test]
    fn acts_that_came_or_went_leave_the_fold_to_windows() {
        assert!(!folding(ROW).refolds(&folding(&[ROW[1], ROW[2]])));
        assert!(!folding(ROW).refolds(&folding(&[ROW[0], ROW[1], ROW[2], ("Void", None, 0)])));
        let renamed = [("Take payment", Some(Symbol::Accept), 0), ROW[1], ROW[2]];
        assert!(!folding(ROW).refolds(&folding(&renamed)));
    }

    #[test]
    fn every_act_is_written_its_own_order_by_its_words_wherever_it_now_stands() {
        let dropped = folding(&[ROW[1], ROW[2]]).orders();
        assert_eq!(dropped.len(), 2);
        assert_eq!(dropped.get("Refund"), Some(&2));
        assert_eq!(dropped.get("Print"), Some(&1));
        let unordered = folding(&[("Charge", None, 0)]).orders();
        assert_eq!(
            unordered.get("Charge"),
            Some(&0),
            "an act given no order is written 0"
        );
    }

    #[test]
    fn an_act_whose_words_an_earlier_one_has_is_not_shown() {
        let row = known(acts(&[ROW[0], ("Charge", None, 4), ROW[1]]), &[]);
        let words: Vec<&str> = row.iter().map(|act| &*act.words).collect();
        assert_eq!(words, ["Charge", "Refund"]);
        assert_eq!(
            row.first().map(|act| act.fold_order),
            Some(0),
            "the first given stands"
        );
        let menu = known(acts(&[("Refund", None, 0), ("Void", None, 0)]), &row);
        let items: Vec<&str> = menu.iter().map(|act| &*act.words).collect();
        assert_eq!(items, ["Void"], "a menu item named as an act of the row");
    }
}
