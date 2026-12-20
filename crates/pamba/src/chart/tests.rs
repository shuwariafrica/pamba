use super::*;

fn figure(units: i128) -> Amount {
    Amount::Figure(Figure::new(units, 0).unwrap())
}

fn close(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() < 1e-9,
        "{value} against {expected}"
    );
}

fn points(path: &str) -> Vec<(f64, f64)> {
    path.split(' ')
        .filter(|part| part.contains(','))
        .map(|part| {
            let (x, y) = part.split_once(',').unwrap();
            (x.parse().unwrap(), y.parse().unwrap())
        })
        .collect()
}

#[test]
fn six_kinds_or_fewer_each_stand_on_their_own_in_the_programs_order() {
    let totals: Vec<Vec<Amount>> = (1..=6).map(|units| vec![figure(units)]).collect();
    assert_eq!(gathered(&totals), Pattern::ALL.map(Stands::Own).to_vec());
}

#[test]
fn past_six_kinds_the_smallest_gather_and_the_rest_keep_patterns_in_order() {
    // The fourth kind is the smallest across the band, though not in every bar.
    let totals = vec![
        vec![figure(50)],
        vec![figure(40)],
        vec![figure(30)],
        vec![figure(1), figure(2)],
        vec![figure(20)],
        vec![figure(10)],
        vec![figure(5)],
    ];
    assert_eq!(
        gathered(&totals),
        [
            Stands::Own(Pattern::Solid),
            Stands::Own(Pattern::Rising),
            Stands::Own(Pattern::Falling),
            Stands::Gathered,
            Stands::Own(Pattern::Crossing),
            Stands::Own(Pattern::Dots),
            Stands::Own(Pattern::Upright),
        ]
    );
}

#[test]
fn a_kind_with_a_withheld_amount_is_never_gathered() {
    let mut totals: Vec<Vec<Amount>> = (10..=16).map(|units| vec![figure(units)]).collect();
    totals[0] = vec![Amount::Withheld];
    let stands = gathered(&totals);
    assert!(matches!(stands[0], Stands::Own(_)), "{stands:?}");
    assert_eq!(stands[1], Stands::Gathered, "{stands:?}");
}

#[test]
fn a_band_is_scaled_by_its_largest_stack_mark_or_faint_figure() {
    let stands = [Stands::Own(Pattern::Solid), Stands::Own(Pattern::Rising)];
    let bars = [
        Bar::new([Some(figure(30)), Some(figure(10))]),
        Bar::new([Some(figure(10)), None]).before(figure(80)),
    ];
    let laid = laid(&bars, &stands, 200.0);
    // The faint figure behind the second bar, 80, fills the extent.
    close(laid[0].segments[0].length, 75.0);
    close(laid[0].segments[1].start, 75.0);
    close(laid[0].segments[1].length, 25.0);
    close(laid[1].before.unwrap(), 200.0);
}

#[test]
fn a_withheld_amount_takes_no_length_and_marks_its_bar() {
    let stands = [Stands::Own(Pattern::Solid), Stands::Own(Pattern::Rising)];
    let bars = [Bar::new([Some(Amount::Withheld), Some(figure(10))])];
    let laid = laid(&bars, &stands, 100.0);
    assert_eq!(laid[0].segments.len(), 1, "{laid:?}");
    assert_eq!(laid[0].segments[0].stands, Stands::Own(Pattern::Rising));
    close(laid[0].segments[0].start, 0.0);
    assert!(laid[0].withheld);
}

#[test]
fn the_gathered_kinds_stand_last_as_one_segment() {
    let stands = [
        Stands::Gathered,
        Stands::Own(Pattern::Solid),
        Stands::Gathered,
    ];
    let bars = [Bar::new([
        Some(figure(10)),
        Some(figure(20)),
        Some(figure(30)),
    ])];
    let laid = laid(&bars, &stands, 60.0);
    let segments = &laid[0].segments;
    assert_eq!(segments.len(), 2, "{segments:?}");
    assert_eq!(segments[0].stands, Stands::Own(Pattern::Solid));
    close(segments[0].length, 20.0);
    assert_eq!(segments[1].stands, Stands::Gathered);
    close(segments[1].start, 20.0);
    close(segments[1].length, 40.0);
}

#[test]
fn the_untied_part_of_a_segment_is_never_longer_than_it() {
    let stands = [Stands::Own(Pattern::Solid)];
    let untied = |units| Figure::new(units, 0).unwrap();
    let bars = [
        Bar::new([Some(figure(10))]).untied([Some(untied(4))]),
        Bar::new([Some(figure(10))]).untied([Some(untied(25))]),
    ];
    let laid = laid(&bars, &stands, 100.0);
    close(laid[0].segments[0].untied, 40.0);
    close(laid[1].segments[0].untied, 100.0);
}

#[test]
fn the_tone_stands_alone_where_a_segment_is_narrower_than_a_period() {
    assert_eq!(marks(Pattern::Rising, 7.9, 20.0, 8.0), None);
    assert_eq!(marks(Pattern::Rising, 20.0, 7.9, 8.0), None);
    assert_eq!(marks(Pattern::Solid, 40.0, 40.0, 8.0), None);
    // A period below four is taken as four, so a segment three wide stays bare.
    assert_eq!(marks(Pattern::Dots, 3.0, 40.0, 1.0), None);
    assert!(marks(Pattern::Dots, 4.0, 40.0, 1.0).is_some());
}

#[test]
fn every_mark_lies_inside_its_segment() {
    for pattern in Pattern::ALL {
        let Some(path) = marks(pattern, 37.5, 13.0, 6.0) else {
            assert_eq!(pattern, Pattern::Solid);
            continue;
        };
        let points = points(&path);
        assert!(!points.is_empty(), "{pattern:?}: {path}");
        for (x, y) in points {
            assert!(
                (0.0..=37.5).contains(&x) && (0.0..=13.0).contains(&y),
                "{pattern:?}: ({x}, {y}) outside"
            );
        }
    }
}

#[test]
fn rising_lines_cover_the_segment_once_a_period() {
    // A 40 by 10 segment at a period of 10 meets the lines x + y = c for c from -10 to 40.
    let path = marks(Pattern::Rising, 40.0, 10.0, 10.0).unwrap();
    assert_eq!(path.matches('M').count(), 5, "{path}");
}

#[test]
fn crossing_marks_are_filled_where_they_cross() {
    let path = marks(Pattern::Crossing, 20.0, 20.0, 5.0).unwrap();
    assert!(path.starts_with("F1 "), "{path}");
    let rising = marks(Pattern::Rising, 20.0, 20.0, 5.0).unwrap();
    let falling = marks(Pattern::Falling, 20.0, 20.0, 5.0).unwrap();
    assert_eq!(
        path.matches('M').count(),
        rising.matches('M').count() + falling.matches('M').count()
    );
}
