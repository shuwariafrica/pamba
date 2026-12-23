use super::*;

fn figure(units: i128, scale: u8) -> Order {
    Order::Figure(Figure::new(units, scale).unwrap())
}

fn words(text: &str) -> Order {
    Order::Words(text.into())
}

fn by_bytes(one: &str, other: &str) -> Ordering {
    one.cmp(other)
}

fn close(laid: &[f64], expected: &[f64]) {
    assert_eq!(laid.len(), expected.len(), "{laid:?} against {expected:?}");
    for (at, (laid, expected)) in laid.iter().zip(expected).enumerate() {
        assert!(
            (laid - expected).abs() < 1e-9,
            "column {at}: {laid} against {expected}"
        );
    }
}

#[test]
fn figures_of_different_scales_compare_exactly() {
    let one = |units, scale| Figure::new(units, scale).unwrap();
    assert_eq!(one(15, 1).compare(one(149, 2)), Ordering::Greater);
    assert_eq!(one(150, 2).compare(one(15, 1)), Ordering::Equal);
    assert_eq!(one(-5, 1).compare(one(3, 1)), Ordering::Less);
    assert_eq!(one(-15, 1).compare(one(-5, 1)), Ordering::Less);
    // Past what an f64 holds exactly: two figures one unit apart at the largest scale.
    assert_eq!(
        one(i128::MAX, 38).compare(one(i128::MAX - 1, 38)),
        Ordering::Greater
    );
    assert_eq!(one(1, 38).compare(one(0, 0)), Ordering::Greater);
}

#[test]
fn a_scale_past_thirty_eight_is_refused() {
    assert_eq!(Figure::new(1, 39), Err(Unfigured { scale: 39 }));
    assert!(Figure::new(1, 38).is_ok());
}

#[test]
fn rows_order_by_the_column_and_equal_cells_keep_the_programs_order() {
    let cells = [figure(2, 0), figure(1, 0), figure(2, 0), figure(1, 0)];
    let cells: Vec<Option<&Order>> = cells.iter().map(Some).collect();
    assert_eq!(
        ordered(&cells, Direction::Ascending, by_bytes),
        [1, 3, 0, 2]
    );
    assert_eq!(
        ordered(&cells, Direction::Descending, by_bytes),
        [0, 2, 1, 3]
    );
}

#[test]
fn a_cell_with_no_order_stands_last_either_way() {
    let cells = [figure(5, 0), figure(1, 0), figure(9, 0)];
    let cells = [
        None,
        Some(&cells[0]),
        None,
        Some(&cells[1]),
        Some(&cells[2]),
    ];
    assert_eq!(
        ordered(&cells, Direction::Ascending, by_bytes),
        [3, 1, 4, 0, 2]
    );
    assert_eq!(
        ordered(&cells, Direction::Descending, by_bytes),
        [4, 1, 3, 0, 2]
    );
}

#[test]
fn words_are_compared_as_the_platform_compares_them() {
    // By bytes "B" stands before "a": the platform's comparison is what puts it after.
    let cells = [words("b"), words("a"), words("B")];
    let cells: Vec<Option<&Order>> = cells.iter().map(Some).collect();
    let folded = |one: &str, other: &str| one.to_lowercase().cmp(&other.to_lowercase());
    assert_eq!(ordered(&cells, Direction::Ascending, folded), [1, 0, 2]);
}

#[test]
fn cells_of_different_kinds_order_by_kind() {
    let cells = [words("a"), Order::Moment(1), figure(9, 0)];
    let cells: Vec<Option<&Order>> = cells.iter().map(Some).collect();
    assert_eq!(ordered(&cells, Direction::Ascending, by_bytes), [2, 1, 0]);
}

#[test]
fn a_head_pressed_orders_ascending_then_descending_then_as_the_program_gave() {
    let mut columns = Columns::new();
    columns.pressed("taken");
    assert_eq!(columns.order(), Some(("taken", Direction::Ascending)));
    columns.pressed("taken");
    assert_eq!(columns.order(), Some(("taken", Direction::Descending)));
    columns.pressed("taken");
    assert_eq!(columns.order(), None);
    columns.pressed("taken");
    columns.pressed("means");
    assert_eq!(columns.order(), Some(("means", Direction::Ascending)));
}

#[test]
fn a_pick_from_a_heads_menu_orders_that_way_whatever_stood_before() {
    let mut columns = Columns::new();
    columns.set_order("taken", Some(Direction::Descending));
    assert_eq!(columns.order(), Some(("taken", Direction::Descending)));
    columns.set_order("means", Some(Direction::Descending));
    assert_eq!(columns.order(), Some(("means", Direction::Descending)));
    columns.set_order("means", None);
    assert_eq!(columns.order(), None);
}

#[test]
fn shares_split_what_the_fixed_columns_leave() {
    let columns = [
        Measure::new("means", Width::Fixed(100.0), 40.0),
        Measure::new("taken", Width::Share(1), 40.0),
        Measure::new("tips", Width::Share(3), 40.0),
    ];
    close(
        &laid(&columns, &Columns::new(), 500.0),
        &[100.0, 100.0, 300.0],
    );
}

#[test]
fn no_column_stands_below_its_least() {
    let columns = [
        Measure::new("means", Width::Fixed(10.0), 40.0),
        Measure::new("taken", Width::Share(1), 60.0),
    ];
    close(&laid(&columns, &Columns::new(), 50.0), &[40.0, 60.0]);
}

#[test]
fn her_width_stands_in_place_of_the_programs() {
    let columns = [
        Measure::new("means", Width::Fixed(100.0), 40.0),
        Measure::new("taken", Width::Share(1), 40.0),
        Measure::new("tips", Width::Share(1), 40.0),
    ];
    let mut left = Columns::new();
    left.widened(&columns, &[100.0, 200.0, 200.0], "taken", 50.0);
    left.widened(&columns, &[100.0, 250.0, 150.0], "means", -80.0);
    assert_eq!(left.width("taken"), Some(250.0));
    assert_eq!(left.width("means"), Some(40.0));
    close(&laid(&columns, &left, 500.0), &[40.0, 250.0, 210.0]);
}

#[test]
fn a_width_kept_beside_no_column_or_undrawable_is_passed_over() {
    let columns = [Measure::new("taken", Width::Fixed(100.0), 80.0)];
    let mut left = Columns {
        widths: vec![("gone".into(), 300.0), ("taken".into(), f64::NAN)],
        order: None,
    };
    close(&laid(&columns, &left, 500.0), &[100.0]);
    left.widths = vec![("taken".into(), 20.0)];
    close(&laid(&columns, &left, 500.0), &[80.0]);
    left.widths = vec![("taken".into(), -5.0)];
    close(&laid(&columns, &left, 500.0), &[100.0]);
}

#[test]
fn a_copy_writes_the_heads_then_a_line_per_row_with_no_break_inside_a_cell() {
    let text = tab_separated(
        &["Means", "Taken"],
        [["Cash", "5,000.00"], ["Card\tslip", "1,200.00\r\nnoted"]],
    );
    assert_eq!(
        text,
        "Means\tTaken\r\nCash\t5,000.00\r\nCard slip\t1,200.00  noted\r\n"
    );
}

#[test]
fn a_copy_as_a_table_escapes_its_words_and_aligns_figures_right() {
    let html = html(&["Means", "Taken"], &[false, true], [["A & <B>", "\"5\""]]);
    assert_eq!(
        html,
        "<table><thead><tr><th>Means</th><th style=\"text-align:right\">Taken</th></tr></thead>\
         <tbody><tr><td>A &amp; &lt;B&gt;</td><td style=\"text-align:right\">&quot;5&quot;</td></tr></tbody></table>"
    );
}

fn ways(smallest: &str, largest: &str) -> Ways {
    Ways {
        ascending: Way {
            act: smallest.into(),
            heard: Heard::new(&format!("{{head}}, {smallest}")).unwrap(),
        },
        descending: Way {
            act: largest.into(),
            heard: Heard::new(&format!("{{head}}, {largest}")).unwrap(),
        },
    }
}

fn wording() -> Wording {
    Wording {
        words: ways("a to z", "z to a"),
        figures: ways("smallest first", "largest first"),
        days: ways("earliest first", "latest first"),
        back: "Back to the list's order".into(),
        wider: "Wider".into(),
        narrower: "Narrower".into(),
    }
}

#[test]
fn a_heard_form_names_the_head_once() {
    assert_eq!(Heard::new("smallest first").unwrap_err().heads(), 0);
    assert_eq!(Heard::new("{head} by {head}").unwrap_err().heads(), 2);
    assert_eq!(
        Heard::new("Ordered by {head}, smallest first")
            .unwrap()
            .said("Taken"),
        "Ordered by Taken, smallest first"
    );
}

#[test]
fn a_head_is_heard_alone_in_the_programs_order_and_with_its_order_else() {
    let wording = wording();
    assert_eq!(wording.heard("Taken", Kind::Figures, None), "Taken");
    assert_eq!(
        wording.heard("Taken", Kind::Figures, Some(Direction::Descending)),
        "Taken, largest first"
    );
    assert_eq!(
        wording.heard("Day", Kind::Days, Some(Direction::Ascending)),
        "Day, earliest first"
    );
    assert_eq!(
        wording.heard("Means", Kind::Words, Some(Direction::Ascending)),
        "Means, a to z"
    );
}
