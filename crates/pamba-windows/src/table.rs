//! A table of rows she reads across, which Windows reads as a table: a screen reader says its rows
//! and columns, and each column's head as she moves across.

use std::cell::Cell;
use std::rc::Rc;

use windows_reactor::{Border, Component, ComponentContext, View, ViewContext};

use crate::xaml::table;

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
    let heads: Rc<[String]> = heads.into_iter().map(Into::into).collect();
    let rows: Rc<[Vec<String>]> = rows
        .into_iter()
        .map(|row| {
            let mut row: Vec<String> = row.into_iter().map(Into::into).take(heads.len()).collect();
            row.resize(heads.len(), String::new());
            row
        })
        .collect();
    View::component::<Shown>(Given { heads, rows })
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
                table::draw(&tag, &given);
                None
            },
        );
        Border::new().automation_id(&*self.tag).into()
    }
}
