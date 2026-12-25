//! A table of rows she reads across, which Windows reads as a table: a screen reader says its rows
//! and columns, and each column's head as she moves across.

use std::cell::Cell;
use std::rc::Rc;

use windows_reactor::{
    Border, Component, ComponentContext, Grid, GridLength, ListView, TextBlock, View, ViewContext,
    VirtualSource,
};

use crate::windows::xaml::table;

/// What a table draws: its columns' heads and its rows' words, cell by cell, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Given {
    pub(crate) heads: Rc<[String]>,
    pub(crate) rows: Rc<[Vec<String>]>,
}

/// A table whose columns are headed `heads` and whose rows hold the words of `rows`, each row's in
/// the order of the heads. A row with fewer cells than heads leaves the rest empty, and a cell past
/// the last head is not drawn.
#[must_use]
pub fn data_table(
    heads: impl IntoIterator<Item = impl Into<String>>,
    rows: impl IntoIterator<Item = impl IntoIterator<Item = impl Into<String>>>,
) -> View {
    View::component::<Shown>(given(heads, rows))
}

/// What a table of `heads` and `rows` draws, each row cut or filled to the heads.
fn given(
    heads: impl IntoIterator<Item = impl Into<String>>,
    rows: impl IntoIterator<Item = impl IntoIterator<Item = impl Into<String>>>,
) -> Given {
    let heads: Rc<[String]> = heads.into_iter().map(Into::into).collect();
    let rows: Rc<[Vec<String>]> = rows
        .into_iter()
        .map(|row| {
            let mut row: Vec<String> = row.into_iter().map(Into::into).take(heads.len()).collect();
            row.resize(heads.len(), String::new());
            row
        })
        .collect();
    Given { heads, rows }
}

/// A table drawn: the border the layer builds the table in, found again by its tag.
struct Shown {
    tag: Rc<str>,
}

thread_local! {
    static TABLES: Cell<u64> = const { Cell::new(0) };
}

impl Component for Shown {
    type Input = Given;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let table = TABLES.get();
        TABLES.set(table.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-table-{table}")),
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let (tag, given) = (Rc::clone(&self.tag), input.clone());
        // Once the drawing stands; again whenever a drawing changes what the table holds.
        context.use_effect(
            "pamba-windows: a table",
            (Rc::clone(&self.tag), input.clone()),
            move || {
                table::draw(&tag, given);
                None
            },
        );
        Border::new().automation_id(&*self.tag).into()
    }
}

/// A table whose rows are a list view's, built only as Windows shows them: its columns headed
/// `heads` in the list's header, its rows holding the words of `rows`, each row's in the order of
/// the heads. Windows reads it as one table; a row not yet shown is brought into view when a screen
/// reader asks for its cell.
#[must_use]
pub fn data_list_table(
    heads: impl IntoIterator<Item = impl Into<String>>,
    rows: impl IntoIterator<Item = impl IntoIterator<Item = impl Into<String>>>,
) -> View {
    View::component::<Listed>(given(heads, rows))
}

/// A list table drawn, named by its tag.
struct Listed {
    tag: Rc<str>,
}

impl Component for Listed {
    type Input = Given;
    type Message = ();

    fn create(_input: &Self::Input, _context: &ComponentContext<'_, Self>) -> Self {
        let table = TABLES.get();
        TABLES.set(table.wrapping_add(1));
        Self {
            tag: Rc::from(format!("pamba-windows-list-table-{table}")),
        }
    }

    fn view(&self, input: &Self::Input, _context: &mut ViewContext<Self>) -> View {
        let count = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
        table::name_list_table(&self.tag, count(input.rows.len()), count(input.heads.len()));
        let columns = vec![GridLength::Star(1.0); input.heads.len()];
        let heads: Vec<View> = (0..)
            .zip(input.heads.iter())
            .map(|(column, head)| {
                TextBlock::new()
                    .text(head.as_str())
                    .automation_name(head.as_str())
                    .automation_id(table::head_tag(&self.tag, column))
                    .grid_column(column)
                    .into()
            })
            .collect();
        let (tag, rows, row_columns) = (
            Rc::clone(&self.tag),
            Rc::clone(&input.rows),
            columns.clone(),
        );
        let row = move |at: usize| -> View {
            let words = rows.get(at).cloned().unwrap_or_default();
            let cells: Vec<View> = (0..)
                .zip(words.iter())
                .map(|(column, words)| {
                    TextBlock::new()
                        .text(words.as_str())
                        .automation_name(words.as_str())
                        .automation_id(table::cell_tag(&tag, column))
                        .grid_column(column)
                        .into()
                })
                .collect();
            Grid::new()
                .columns(row_columns.clone())
                .automation_name(words.join(", "))
                .children(cells)
                .into()
        };
        ListView::new()
            .automation_id(&*self.tag)
            .header(Grid::new().columns(columns).children(heads))
            .virtual_source(VirtualSource::new(0, input.rows.len(), |at| at, row))
            .into()
    }
}
