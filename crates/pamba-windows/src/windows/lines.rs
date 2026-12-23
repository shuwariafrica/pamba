//! A line whose fact stands whole: beside its lead where Windows measures that it fits, beneath it
//! where it does not.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use windows_reactor::{
    Border, Component, ComponentContext, Grid, GridLength, TextBlock, TextTrimming, TextWrapping,
    View, ViewContext, keyed,
};

use crate::windows::xaml::lines;

/// A line of parts: its lead, such as a client's name, then its fact, such as who performs, then
/// its fixed parts in their order, such as a time, an act and a mark. The lead and each fixed part
/// take the width they ask. The fact is never cut: it stands beside the lead, on one line, where
/// its whole width, as Windows measures its words at her font, scale and text size, is no more
/// than what the line leaves it once the other parts have theirs; else it stands beneath the lead,
/// across the lead's room and its own up to the fixed parts, and wraps there where even that is
/// short. The line grows by the fact's height then.
///
/// The line measures again whenever its size changes, and after a drawing that changes what it is
/// given. None of the other parts' widths depends on where the fact stands, so the fact does not
/// move back and forth. It moves by its row and column in one grid, never drawn anew, so the
/// keyboard stays where it was and a screen reader reads the parts in the same order.
///
/// ```no_run
/// use pamba_windows::old::ui::{TextBlock, View, fact_line};
///
/// // In the drawing: who performs beside the client's name, beneath it where the pane is narrow.
/// fn line() -> View {
///     fact_line(
///         TextBlock::new().text("Amina Said"),
///         TextBlock::new().text("with Joseph, room 2"),
///         [TextBlock::new().text("10:30").into()],
///     )
///     .spacing(12.0)
///     .into()
/// }
/// ```
pub struct FactLine {
    given: Given,
}

/// What a drawing gives the line: the input its component compares from one drawing to the next.
#[derive(Clone, PartialEq)]
struct Given {
    lead: View,
    fact: TextBlock,
    fixed: Rc<[View]>,
    spacing: f64,
}

/// A line of `lead`, then `fact`, then each of `fixed`, with nothing between its parts. The line
/// sets how `fact` wraps, trims and how many lines it takes.
#[must_use]
pub fn fact_line(
    lead: impl Into<View>,
    fact: TextBlock,
    fixed: impl IntoIterator<Item = View>,
) -> FactLine {
    FactLine {
        given: Given {
            lead: lead.into(),
            fact,
            fixed: fixed.into_iter().collect(),
            spacing: 0.0,
        },
    }
}

impl FactLine {
    /// The room between one part of the line and the next, in effective pixels.
    #[must_use]
    pub const fn spacing(mut self, spacing: f64) -> Self {
        self.given.spacing = spacing;
        self
    }
}

impl fmt::Debug for FactLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FactLine")
            .field("fixed", &self.given.fixed.len())
            .field("spacing", &self.given.spacing)
            .finish_non_exhaustive()
    }
}

impl From<FactLine> for View {
    fn from(line: FactLine) -> Self {
        if crate::windows::refusal::reading() {
            let given = &line.given;
            let parts: Vec<View> = [given.lead.clone(), given.fact.clone().into()]
                .into_iter()
                .chain(given.fixed.iter().cloned())
                .collect();
            crate::windows::refusal::inside(
                || "Fact line".to_owned(),
                &Grid::new().children(parts).into(),
                true,
            );
        }
        Self::component::<Shown>(line.given)
    }
}

/// The fact as drawn where it stands: beside the lead on one line in its own column, or beneath it
/// across the lead's column and its own, wrapping. Never trimmed: beside, it stands only where it
/// fits; beneath, a word wider than the room breaks rather than runs past it.
fn drawn(fact: &TextBlock, beneath: bool) -> TextBlock {
    let wrapping = if beneath {
        TextWrapping::Wrap
    } else {
        TextWrapping::NoWrap
    };
    let (row, column, span) = cell(beneath);
    fact.clone()
        .text_wrapping(wrapping)
        .text_trimming(TextTrimming::None)
        .max_lines(0)
        .grid_row(row)
        .grid_column(column)
        .grid_column_span(span)
}

/// The row, the column and the columns spanned of a fact beside its lead or beneath it.
const fn cell(beneath: bool) -> (i32, i32, i32) {
    if beneath { (1, 0, 2) } else { (0, 1, 1) }
}

thread_local! {
    /// The number of the next line's tag.
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// The line as drawn: a grid of the lead's column, the fact's and one for each fixed part, over
/// two rows, the second the fact's where it stands beneath.
struct Shown {
    tag: Rc<str>,
    beneath: bool,
}

impl Component for Shown {
    type Input = Given;
    type Message = bool;

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let number = NEXT.get();
        NEXT.set(number.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-line-{number}")),
            beneath: false,
        }
    }

    fn update(&mut self, beneath: Self::Message, _context: &ComponentContext<'_, Self>) {
        self.beneath = beneath;
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, told) = (
            Rc::clone(&self.tag),
            context.callback(|beneath: bool| beneath),
        );
        // Once, as the line first stands: its size is heard for the line's life.
        context.use_effect(
            "pamba-windows: a line's size",
            Rc::clone(&self.tag),
            move || {
                lines::hear(&tag, told);
                None
            },
        );
        let tag = Rc::clone(&self.tag);
        // A drawing that changes the line can change its parts' widths and not its own.
        context.use_effect("pamba-windows: a line's parts", input.clone(), move || {
            crate::windows::xaml::after_frame(move || lines::measure(&tag));
            None
        });
        let fixed = input.fixed.iter().enumerate().map(|(index, part)| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap,
                reason = "a line holds a handful of parts"
            )]
            let column = index as i32 + 2;
            keyed(
                format!("fixed-{index}"),
                Border::new().grid_column(column).content(part.clone()),
            )
        });
        let children = [
            keyed("lead", Border::new().content(input.lead.clone())),
            keyed("fact", drawn(&input.fact, self.beneath)),
        ]
        .into_iter()
        .chain(fixed);
        Grid::new()
            .automation_id(&*self.tag)
            .columns(
                [GridLength::Auto, GridLength::STAR]
                    .into_iter()
                    .chain(input.fixed.iter().map(|_| GridLength::Auto)),
            )
            .rows([GridLength::Auto, GridLength::Auto])
            .column_spacing(input.spacing)
            .keyed_children(children)
            .into()
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        lines::gone(&self.tag);
    }
}

#[cfg(test)]
mod tests {
    use super::cell;

    #[test]
    fn a_fact_beside_takes_its_own_column_and_beneath_spans_the_leads_and_its_own() {
        assert_eq!(cell(false), (0, 1, 1));
        assert_eq!(cell(true), (1, 0, 2));
    }
}
