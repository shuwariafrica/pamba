// Pamba's addition: a value outside its range is recorded as given and read as told, not a panic.
use super::*;

/// Each value `view` declares outside its range, as property, value and range.
fn told(view: impl Into<View>) -> Vec<(String, String, Range)> {
    refused(&view.into())
        .into_iter()
        .map(|refused| {
            let Refusal::Range(range) = refused.reason else {
                panic!("a read tells a range, not WinUI's refusal");
            };
            (refused.property, refused.value, range)
        })
        .collect()
}

fn one(property: &str, value: &str, range: Range) -> Vec<(String, String, Range)> {
    vec![(property.to_owned(), value.to_owned(), range)]
}

const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

#[test]
fn sizes_are_told_below_zero_or_infinite_and_auto_is_not() {
    for value in [-8.0, f64::INFINITY, f64::NEG_INFINITY] {
        let text = value.to_string();
        assert_eq!(
            told(Grid::new().width(value)),
            one("Width", &text, Range::SizeOrAuto)
        );
        assert_eq!(
            told(Grid::new().height(value)),
            one("Height", &text, Range::SizeOrAuto)
        );
    }
    assert_eq!(told(Grid::new().width(f64::NAN).height(0.0)), []);
}

#[test]
fn a_margin_is_told_unless_finite_and_may_be_below_zero() {
    for value in NOT_FINITE {
        let margin = Thickness::new(0.0, value, 0.0, 0.0);
        assert_eq!(
            told(Grid::new().margin(margin)),
            one("Margin", &format!("(0, {value}, 0, 0)"), Range::Finite)
        );
    }
    assert_eq!(told(Grid::new().margin(Thickness::uniform(-4.0))), []);
}

#[test]
fn least_sizes_are_told_unless_finite_and_at_least_zero() {
    for value in [-1.0, f64::NAN, f64::INFINITY] {
        let text = value.to_string();
        assert_eq!(
            told(Grid::new().min_width(value)),
            one("MinWidth", &text, Range::FiniteNonNegative)
        );
        assert_eq!(
            told(Grid::new().min_height(value)),
            one("MinHeight", &text, Range::FiniteNonNegative)
        );
    }
    assert_eq!(told(Grid::new().min_width(0.0).min_height(12.0)), []);
}

#[test]
fn most_sizes_are_told_below_zero_or_unset_and_infinity_is_not() {
    for value in [-1.0, f64::NAN] {
        let text = value.to_string();
        assert_eq!(
            told(Grid::new().max_width(value)),
            one("MaxWidth", &text, Range::NonNegative)
        );
        assert_eq!(
            told(Grid::new().max_height(value)),
            one("MaxHeight", &text, Range::NonNegative)
        );
    }
    assert_eq!(
        told(Grid::new().max_width(f64::INFINITY).max_height(0.0)),
        []
    );
}

#[test]
fn backdrop_corners_are_told_unless_finite_and_at_least_zero() {
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let text = format!("({value}, {value}, {value}, {value})");
        assert_eq!(
            told(SystemBackdropElement::new().corner_radius(value)),
            one("CornerRadius", &text, Range::FiniteNonNegative)
        );
    }
    assert_eq!(told(SystemBackdropElement::new().corner_radius(0.0)), []);
}

#[test]
fn padding_is_told_where_any_side_is_outside_its_range() {
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for padding in [
            Thickness::new(value, 0.0, 0.0, 0.0),
            Thickness::new(0.0, value, 0.0, 0.0),
            Thickness::new(0.0, 0.0, value, 0.0),
            Thickness::new(0.0, 0.0, 0.0, value),
        ] {
            let Thickness {
                left,
                top,
                right,
                bottom,
            } = padding;
            let text = format!("({left}, {top}, {right}, {bottom})");
            let range = Range::FiniteNonNegative;
            assert_eq!(
                told(Button::new().padding(padding)),
                one("Padding", &text, range)
            );
            assert_eq!(
                told(TextBox::new().padding(padding)),
                one("Padding", &text, range)
            );
            assert_eq!(
                told(TextBlock::new().padding(padding)),
                one("Padding", &text, range)
            );
            assert_eq!(
                told(Border::new().padding(padding)),
                one("Padding", &text, range)
            );
        }
    }
    assert_eq!(told(Button::new().padding(0.0)), []);
}

#[test]
fn borders_and_corners_are_told_unless_finite_and_at_least_zero() {
    let range = Range::FiniteNonNegative;
    let text = "(-1, -1, -1, -1)";
    assert_eq!(
        told(TextBox::new().border_thickness(-1.0)),
        one("BorderThickness", text, range)
    );
    assert_eq!(
        told(TextBox::new().corner_radius(-1.0)),
        one("CornerRadius", text, range)
    );
    assert_eq!(
        told(Border::new().border_thickness(-1.0)),
        one("BorderThickness", text, range)
    );
    assert_eq!(
        told(Border::new().corner_radius(-1.0)),
        one("CornerRadius", text, range)
    );
    assert_eq!(
        told(
            Border::new()
                .border_thickness(1.0)
                .corner_radius(CornerRadius::uniform(4.0))
        ),
        []
    );
}

#[test]
fn scale_is_told_unless_finite_and_at_least_zero_in_single_precision() {
    for value in [
        -1.0,
        -f64::from(f32::MIN_POSITIVE),
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
    ] {
        assert_eq!(
            told(Border::new().scale(value, 1.0)),
            one("Scale", &format!("({value}, 1)"), Range::FiniteNonNegative)
        );
        assert_eq!(
            told(Border::new().scale(1.0, value)),
            one("Scale", &format!("(1, {value})"), Range::FiniteNonNegative)
        );
    }
    for (x, y) in [
        (0.0, 1.0),
        (1.0, 0.0),
        (0.25, 2.0),
        (f64::from(f32::MAX), 1.0),
    ] {
        assert_eq!(told(Border::new().scale(x, y)), []);
    }
}

#[test]
fn translation_is_told_unless_finite_in_single_precision() {
    for (x, y) in [
        (f64::NAN, 0.0),
        (0.0, f64::INFINITY),
        (f64::MAX, 0.0),
        (0.0, -f64::MAX),
    ] {
        assert_eq!(
            told(Border::new().translation(x, y)),
            one("Translation", &format!("({x}, {y})"), Range::Finite)
        );
    }
    assert_eq!(told(Border::new().translation(-12.0, 4.0)), []);
}

#[test]
fn font_sizes_are_told_unless_finite_and_above_zero() {
    for value in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let text = value.to_string();
        let range = Range::FinitePositive;
        assert_eq!(
            told(FontIcon::new().font_size(value)),
            one("FontSize", &text, range)
        );
        assert_eq!(
            told(TextBlock::new().font_size(value)),
            one("FontSize", &text, range)
        );
        assert_eq!(
            told(RichTextBlock::new().font_size(value)),
            one("FontSize", &text, range)
        );
    }
    assert_eq!(told(FontIcon::new().font_size(16.0)), []);
}

#[test]
fn text_lines_are_told_outside_their_ranges() {
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            told(TextBlock::new().line_height(value)),
            one("LineHeight", &value.to_string(), Range::FiniteNonNegative)
        );
    }
    assert_eq!(
        told(TextBlock::new().max_lines(-1)),
        one("MaxLines", "-1", Range::WholeNonNegative)
    );
    assert_eq!(told(TextBlock::new().line_height(0.0).max_lines(0)), []);
}

#[test]
fn small_change_is_told_unless_finite() {
    for value in NOT_FINITE {
        assert_eq!(
            told(NumberBox::new().small_change(value)),
            one("SmallChange", &value.to_string(), Range::Finite)
        );
    }
    for value in [-0.5, 0.0, 0.25, 2.0] {
        assert_eq!(told(NumberBox::new().small_change(value)), []);
    }
}

#[test]
fn anchor_ratios_are_told_outside_zero_to_one_and_unset_is_not() {
    for ratio in [f64::NEG_INFINITY, -0.01, 1.01, f64::INFINITY] {
        let text = ratio.to_string();
        assert_eq!(
            told(ScrollView::new().horizontal_anchor_ratio(ratio)),
            one("HorizontalAnchorRatio", &text, Range::RatioOrUnset)
        );
        assert_eq!(
            told(ScrollView::new().vertical_anchor_ratio(ratio)),
            one("VerticalAnchorRatio", &text, Range::RatioOrUnset)
        );
    }
    for ratio in [0.0, 0.5, 1.0, f64::NAN] {
        assert_eq!(
            told(
                ScrollView::new()
                    .horizontal_anchor_ratio(ratio)
                    .vertical_anchor_ratio(ratio)
            ),
            []
        );
    }
}

#[test]
fn grid_places_are_told_below_zero_and_spans_below_one() {
    let range = Range::WholeNonNegative;
    assert_eq!(
        told(Button::new().grid_row(-1)),
        one("GridRow", "-1", range)
    );
    assert_eq!(
        told(Button::new().grid_column(-1)),
        one("GridColumn", "-1", range)
    );
    for span in [-1, 0] {
        let text = span.to_string();
        assert_eq!(
            told(Button::new().grid_row_span(span)),
            one("GridRowSpan", &text, Range::WholePositive)
        );
        assert_eq!(
            told(Button::new().grid_column_span(span)),
            one("GridColumnSpan", &text, Range::WholePositive)
        );
    }
    assert_eq!(
        told(
            Button::new()
                .grid_row(0)
                .grid_column(1)
                .grid_row_span(1)
                .grid_column_span(2)
        ),
        []
    );
}

#[test]
fn grid_lengths_are_told_outside_their_range_or_out_of_order() {
    for value in [-1.0, f64::NAN, f64::INFINITY] {
        for length in [
            GridLength::Pixel(value),
            GridLength::Star(value),
            GridLength::Auto.min(value),
            GridLength::Auto.max(value),
        ] {
            assert_eq!(
                told(Grid::new().rows([GridLength::Auto, length])),
                one(
                    "GridRows",
                    &format!("[1] {length:?}"),
                    Range::FiniteNonNegative
                )
            );
            assert_eq!(
                told(Grid::new().columns([length])),
                one(
                    "GridColumns",
                    &format!("[0] {length:?}"),
                    Range::FiniteNonNegative
                )
            );
        }
    }
    for length in [
        GridLength::Auto.max(1.0).min(2.0),
        GridLength::Auto.min(2.0).max(1.0),
    ] {
        assert_eq!(
            told(Grid::new().columns([length])),
            one("GridColumns", &format!("[0] {length:?}"), Range::Ordered)
        );
    }
    assert_eq!(
        told(Grid::new().rows([
            GridLength::Auto,
            GridLength::STAR,
            GridLength::Pixel(0.0).min(0.0).max(1.0),
            GridLength::Star(2.0),
        ])),
        []
    );
}

#[test]
fn shapes_are_told_outside_their_ranges() {
    let range = Range::FiniteNonNegative;
    for value in [-1.0, f64::NAN, f64::INFINITY] {
        let text = value.to_string();
        assert_eq!(
            told(Rectangle::new().stroke_thickness(value)),
            one("StrokeThickness", &text, range)
        );
        assert_eq!(
            told(Rectangle::new().radius_x(value)),
            one("RadiusX", &text, range)
        );
        assert_eq!(
            told(Rectangle::new().radius_y(value)),
            one("RadiusY", &text, range)
        );
        assert_eq!(
            told(Ellipse::new().stroke_thickness(value)),
            one("StrokeThickness", &text, range)
        );
        assert_eq!(
            told(Line::new().stroke_thickness(value)),
            one("StrokeThickness", &text, range)
        );
    }
    for value in NOT_FINITE {
        let text = value.to_string();
        assert_eq!(told(Line::new().x1(value)), one("X1", &text, Range::Finite));
        assert_eq!(told(Line::new().y2(value)), one("Y2", &text, Range::Finite));
    }
    assert_eq!(told(Line::new().x1(-4.0).y2(8.0).stroke_thickness(1.0)), []);
}

#[test]
fn panes_steps_minutes_and_items_are_told_outside_their_ranges() {
    assert_eq!(
        told(NavigationView::new().open_pane_length(-1.0)),
        one("OpenPaneLength", "-1", Range::FiniteNonNegative)
    );
    for value in [0.0, -1.0, f64::NAN] {
        assert_eq!(
            told(Slider::new().step_frequency(value)),
            one("StepFrequency", &value.to_string(), Range::FinitePositive)
        );
        assert_eq!(
            told(VariableSizedWrapGrid::new().item_width(value)),
            one("ItemWidth", &value.to_string(), Range::FinitePositive)
        );
        assert_eq!(
            told(VariableSizedWrapGrid::new().item_height(value)),
            one("ItemHeight", &value.to_string(), Range::FinitePositive)
        );
    }
    for minutes in [-1, 60] {
        assert_eq!(
            told(TimePicker::new().minute_increment(minutes)),
            one("MinuteIncrement", &minutes.to_string(), Range::Minutes)
        );
    }
    assert_eq!(
        told(
            NavigationView::new()
                .open_pane_length(320.0)
                .content(TimePicker::new().minute_increment(59))
        ),
        []
    );
}

#[test]
fn spacings_and_opacity_are_told_unless_finite_in_single_precision() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300] {
        let text = value.to_string();
        assert_eq!(
            told(Grid::new().row_spacing(value)),
            one("RowSpacing", &text, Range::Finite)
        );
        assert_eq!(
            told(Grid::new().column_spacing(value)),
            one("ColumnSpacing", &text, Range::Finite)
        );
        assert_eq!(
            told(StackPanel::new().spacing(value)),
            one("Spacing", &text, Range::Finite)
        );
        assert_eq!(
            told(Border::new().opacity(value)),
            one("Opacity", &text, Range::Finite)
        );
    }
    assert_eq!(told(Grid::new().row_spacing(-4.0).column_spacing(8.0)), []);
    assert_eq!(told(Border::new().opacity(-1.0)), []);
}

#[test]
fn repeat_delay_is_told_below_zero_and_interval_below_one() {
    for delay in [-1, i32::MIN] {
        assert_eq!(
            told(RepeatButton::new().delay(delay)),
            one("Delay", &delay.to_string(), Range::WholeNonNegative)
        );
    }
    for interval in [0, -1, i32::MIN] {
        assert_eq!(
            told(RepeatButton::new().interval(interval)),
            one("Interval", &interval.to_string(), Range::WholePositive)
        );
    }
    assert_eq!(told(RepeatButton::new().delay(0).interval(1)), []);
}

#[test]
fn a_double_past_single_precision_is_told_as_infinite() {
    let past = f64::MAX;
    let text = past.to_string();
    assert_eq!(
        told(Grid::new().width(past)),
        one("Width", &text, Range::SizeOrAuto)
    );
    assert_eq!(
        told(Grid::new().min_height(past)),
        one("MinHeight", &text, Range::FiniteNonNegative)
    );
    assert_eq!(
        told(StackPanel::new().spacing(past)),
        one("Spacing", &text, Range::Finite)
    );
    let widest = f64::from(f32::MAX);
    assert_eq!(
        told(
            Grid::new()
                .width(widest)
                .max_width(past)
                .row_spacing(-widest)
        ),
        []
    );
}

#[test]
fn a_transition_too_long_for_a_time_span_is_told() {
    assert_eq!(
        told(Border::new().opacity_transition(Duration::MAX)),
        one(
            "OpacityTransition",
            &format!("{:?}", Duration::MAX),
            Range::TimeSpan
        )
    );
    assert_eq!(
        told(Border::new().opacity_transition(Duration::from_millis(150))),
        []
    );
}

#[test]
fn resource_thickness_and_radius_are_told_by_key() {
    let resources = ResourceOverrides::new()
        .set("Gap", Thickness::uniform(f64::NAN))
        .set("Round", CornerRadius::uniform(-2.0))
        .set("Fine", Thickness::uniform(4.0));
    let found = refused(&Button::new().resource_overrides(resources).into());
    let found: Vec<_> = found
        .iter()
        .map(|refused| (refused.property.as_str(), refused.value.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("Resources[\"Gap\"]", "(NaN, NaN, NaN, NaN)"),
            ("Resources[\"Round\"]", "(-2, -2, -2, -2)"),
        ]
    );
}

#[test]
fn a_value_is_told_where_it_stands_in_the_declaration() {
    let view = StackPanel::new().children((
        TextBlock::new().text("Total"),
        Border::new()
            .content(Grid::new().width(-8.0))
            .tooltip_with(Tooltip::rich(TextBlock::new().font_size(0.0))),
    ));
    let found: Vec<_> = refused(&view.into())
        .into_iter()
        .map(|refused| (refused.element, refused.property, refused.at))
        .collect();
    assert_eq!(
        found,
        [
            (
                "Grid".to_owned(),
                "Width".to_owned(),
                "StackPanel.Children[1] / Border.Content / Grid".to_owned()
            ),
            (
                "TextBlock".to_owned(),
                "FontSize".to_owned(),
                "StackPanel.Children[1] / Border.ToolTip / TextBlock".to_owned()
            ),
        ]
    );
}

#[test]
fn window_values_are_told_outside_their_ranges() {
    let found = |visuals: WindowVisuals| -> Vec<(String, Range)> {
        refused_visuals(&visuals)
            .into_iter()
            .map(|refused| {
                let Refusal::Range(range) = refused.reason else {
                    panic!("a read tells a range");
                };
                (refused.property, range)
            })
            .collect()
    };
    let one = |property: &str, range| vec![(property.to_owned(), range)];
    for (width, height) in [(0.0, 600.0), (800.0, f64::NAN), (-1.0, 1.0)] {
        assert_eq!(
            found(WindowVisuals::new().client_size(width, height)),
            one("ClientSize", Range::FinitePositive)
        );
    }
    let constraints = |least, most| WindowConstraints {
        min_width: Some(least),
        max_width: Some(most),
        ..Default::default()
    };
    assert_eq!(
        found(WindowVisuals::new().constraints(constraints(0.0, 10.0))),
        one("Constraints", Range::FinitePositive)
    );
    assert_eq!(
        found(WindowVisuals::new().constraints(constraints(20.0, 10.0))),
        one("Constraints", Range::Ordered)
    );
    let placement = |x, width| WindowPlacement {
        x,
        y: 0,
        width,
        height: 600,
        maximized: false,
    };
    assert_eq!(
        found(WindowVisuals::new().initial_placement(placement(0, 0))),
        one("InitialPlacement", Range::WholePositive)
    );
    assert_eq!(
        found(WindowVisuals::new().initial_placement(placement(i32::MAX, 10))),
        one("InitialPlacement", Range::Representable)
    );
    assert_eq!(
        found(
            WindowVisuals::new()
                .client_size(800.0, 600.0)
                .constraints(constraints(320.0, 1920.0))
                .initial_placement(placement(-1920, 800))
        ),
        []
    );
}

#[test]
fn a_window_policy_outside_its_range_is_applied_unset_and_told() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hearing = Rc::clone(&heard);
    on_refused(move |refused| hearing.borrow_mut().push(refused.property));
    let policy = WindowPolicy::new()
        .client_size(f64::NAN, 600.0)
        .minimum_client_size(320.0, 240.0)
        .applied();
    assert_eq!(policy.client_size, None);
    assert_eq!(policy.minimum_client_size, Some((320.0, 240.0)));
    assert_eq!(*heard.borrow(), ["ClientSize"]);
}

#[test]
fn visuals_tell_only_what_was_not_told_and_leave_unset_what_lies_outside() {
    let heard = Rc::new(RefCell::new(0_u32));
    let hearing = Rc::clone(&heard);
    on_refused(move |_| *hearing.borrow_mut() += 1);
    let visuals = WindowVisuals::new().client_size(-1.0, 600.0);
    let applied = visuals.applied(&visuals.outside());
    assert_eq!(applied.client_size, None);
    assert_eq!(*heard.borrow(), 0, "told before");
    let applied = visuals.applied(&[]);
    assert_eq!(applied.client_size, None);
    assert_eq!(*heard.borrow(), 1);
    // NaN is not equal to itself: a size holding it, declared again, is still the one told.
    let open_height = WindowVisuals::new().client_size(640.0, f64::NAN);
    let told = open_height.outside();
    let _ = open_height.applied(&told);
    assert_eq!(
        *heard.borrow(),
        1,
        "a NaN size declared again is not told again"
    );
    let _ = WindowVisuals::new()
        .client_size(640.0, f64::NAN)
        .applied(&[]);
    assert_eq!(*heard.borrow(), 2);
}

#[test]
fn initial_placement_leaves_invalid_extents_unset_but_keeps_negative_positions() {
    let placement = WindowPlacement {
        x: -1200,
        y: -600,
        width: 800,
        height: 500,
        maximized: true,
    };
    let visuals = WindowVisuals::new().initial_placement(placement);
    assert_eq!(visuals.initial_placement, Some(placement));
    for invalid in [
        WindowPlacement {
            width: 0,
            ..placement
        },
        WindowPlacement {
            height: -1,
            ..placement
        },
        WindowPlacement {
            x: i32::MAX,
            ..placement
        },
        WindowPlacement {
            y: i32::MAX,
            ..placement
        },
    ] {
        let visuals = WindowVisuals::new().initial_placement(invalid);
        assert_eq!(visuals.applied(&[]).initial_placement, None);
        assert_eq!(refused_visuals(&visuals).len(), 1);
    }
    assert_eq!(visuals.applied(&[]).initial_placement, Some(placement));
}

#[test]
fn policy_leaves_invalid_window_sizes_unset() {
    for (width, height) in [
        (0.0, 1.0),
        (1.0, -1.0),
        (f64::NAN, 1.0),
        (1.0, f64::INFINITY),
    ] {
        let policy = WindowPolicy::new()
            .client_size(width, height)
            .minimum_client_size(width, height)
            .applied();
        assert_eq!(policy.client_size, None);
        assert_eq!(policy.minimum_client_size, None);
    }
}

#[test]
fn a_drawn_path_is_told_as_a_tabs_or_a_title_bars_icon_and_no_other_icon_is() {
    let path = || Icon::path("M 0 16 L 8 0 L 16 16 Z");
    let refused = || one("IconSource", "M 0 16 L 8 0 L 16 16 Z", Range::NoPath);
    assert_eq!(told(TabViewItem::new().icon(path())), refused());
    assert_eq!(told(TitleBar::new().icon(path())), refused());
    assert_eq!(told(TabViewItem::new().icon(Symbol::Calendar)), []);
    assert_eq!(told(TabViewItem::new().icon(Icon::font("\u{E77B}"))), []);
}
