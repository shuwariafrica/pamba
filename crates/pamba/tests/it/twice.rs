//! A name one drawing gives to more than one control or place, and a key it gives to more than
//! one child or item of a menu.

use std::panic::Location;

use pamba::{GivenTo, GivenTwice, Places, Slip};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    Opener,
    Next,
}

/// Makes references that differ: each is the next number.
struct Made(u32);

impl Made {
    fn next(&mut self) -> u32 {
        self.0 += 1;
        self.0
    }
}

/// The names given twice among a drawing's slips.
fn twice(slips: Vec<Slip>) -> Vec<GivenTwice> {
    slips
        .into_iter()
        .filter_map(|slip| match slip {
            Slip::GivenTwice(twice) => Some(twice),
            // The walk asks before drawings that give the name nothing: that ask's own slip.
            Slip::AskedNotDrawn(_) => None,
            other => unreachable!("a slip that is no name given twice: {other}"),
        })
        .collect()
}

#[test]
fn the_first_control_keeps_the_name_and_the_second_takes_a_reference_of_its_own() {
    let (mut places, mut made) = (Places::new(), Made(0));
    places.ask(Place::Opener);
    places.begin();
    let first = places.named(Place::Opener, Location::caller(), || made.next());
    let second = places.named(Place::Opener, Location::caller(), || made.next());
    let _ = places.end();
    assert_ne!(
        first, second,
        "the second control shares the first's reference"
    );
    assert_eq!(
        places.take_asked(),
        Some(first),
        "an ask of the name reaches the first"
    );
}

#[test]
fn the_end_of_the_drawing_tells_the_name_what_it_was_given_to_and_where() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let first = Location::caller();
    let again = Location::caller();
    places.begin();
    let _ = places.named(Place::Opener, first, || made.next());
    let _ = places.named(Place::Opener, again, || made.next());
    assert_eq!(
        places.end(),
        [Slip::GivenTwice(GivenTwice {
            name: "Opener".to_owned(),
            to: GivenTo::Control,
            times: 2,
            first,
            again,
        })]
    );
}

#[test]
fn a_name_given_three_times_is_told_once_with_its_count_and_its_second_place() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let first = Location::caller();
    let again = Location::caller();
    let third = Location::caller();
    places.begin();
    for at in [first, again, third] {
        let _ = places.place(Place::Next, at, || made.next());
    }
    assert_eq!(
        places.end(),
        [Slip::GivenTwice(GivenTwice {
            name: "Next".to_owned(),
            to: GivenTo::Place,
            times: 3,
            first,
            again,
        })]
    );
}

#[test]
fn a_run_of_drawings_that_give_a_name_twice_is_told_at_its_first_drawing_alone() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let here = Location::caller();
    let mut told = Vec::new();
    // Twice, twice, once, twice: two runs.
    for times in [2, 2, 1, 2] {
        places.begin();
        for _ in 0..times {
            let _ = places.named(Place::Opener, here, || made.next());
        }
        told.push(places.end().len());
    }
    assert_eq!(told, [1, 0, 0, 1]);
}

#[test]
fn the_first_control_keeps_one_reference_from_drawing_to_drawing() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let here = Location::caller();
    let mut firsts = Vec::new();
    let mut seconds = Vec::new();
    for _ in 0..3 {
        places.begin();
        firsts.push(places.named(Place::Opener, here, || made.next()));
        seconds.push(places.named(Place::Opener, here, || made.next()));
        let _ = places.end();
    }
    assert_eq!(
        firsts,
        [1, 1, 1],
        "the first control's reference changed between drawings"
    );
    assert_eq!(
        seconds,
        [2, 3, 4],
        "a second control was given a reference that is kept"
    );
}

#[test]
fn a_control_and_a_place_of_one_name_are_not_a_name_given_twice() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let here = Location::caller();
    places.begin();
    let _ = places.named(Place::Opener, here, || made.next());
    let _ = places.place(Place::Opener, here, || made.next());
    assert_eq!(places.end(), []);
}

#[test]
fn a_drawing_never_ended_tells_nothing_at_the_end_of_the_next() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let here = Location::caller();
    places.begin();
    let _ = places.named(Place::Opener, here, || made.next());
    let _ = places.named(Place::Opener, here, || made.next());
    // The drawer's drawing ended in a fault of its own, and it begins another.
    places.begin();
    let _ = places.named(Place::Opener, here, || made.next());
    assert_eq!(places.end(), []);
}

#[test]
fn where_a_name_was_first_given_is_this_drawing_s_place_and_not_an_earlier_one_s() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let earlier = Location::caller();
    let first = Location::caller();
    let again = Location::caller();
    places.begin();
    let _ = places.named(Place::Opener, earlier, || made.next());
    let _ = places.end();
    places.begin();
    let _ = places.named(Place::Opener, first, || made.next());
    let _ = places.named(Place::Opener, again, || made.next());
    let told = twice(places.end());
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].first, told[0].again), (first, again));
}

#[test]
fn a_count_is_added_to_the_telling_of_its_own_name_alone() {
    let (mut places, mut made) = (Places::new(), Made(0));
    let here = Location::caller();
    // A run begins for `Opener`, and is told.
    places.begin();
    let _ = places.named(Place::Opener, here, || made.next());
    let _ = places.named(Place::Opener, here, || made.next());
    assert_eq!(places.end().len(), 1);
    // The run goes on, untold, while another name is given twice and then `Opener` a third time.
    places.begin();
    let _ = places.named(Place::Opener, here, || made.next());
    let _ = places.named(Place::Opener, here, || made.next());
    let _ = places.named(Place::Next, here, || made.next());
    let _ = places.named(Place::Next, here, || made.next());
    let _ = places.named(Place::Opener, here, || made.next());
    let told = twice(places.end());
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].name.as_str(), told[0].times), ("Next", 2));
}

#[test]
fn the_telling_reads_as_a_line_of_a_program_s_log() {
    let told = GivenTwice {
        name: "Opener".to_owned(),
        to: GivenTo::Control,
        times: 2,
        first: Location::caller(),
        again: Location::caller(),
    };
    let line = told.to_string();
    let expected = format!(
        "one drawing gave the name Opener to 2 controls, first at {} and again at {}: the first keeps it",
        told.first, told.again
    );
    assert_eq!(line, expected);
    assert!(
        line.contains("twice.rs:"),
        "the line names no place in the program's code: {line}"
    );
    assert_eq!(
        Slip::from(told).to_string(),
        line,
        "a slip's line is its kind's own sentence"
    );
}

/// A telling of `to` at one place, `here`, where the drawing gave it all.
fn told_at_one_place(name: &str, to: GivenTo, here: &'static Location<'static>) -> String {
    GivenTwice {
        name: name.to_owned(),
        to,
        times: 2,
        first: here,
        again: here,
    }
    .to_string()
}

#[test]
fn a_name_given_twice_at_one_place_reads_with_the_place_once() {
    let here = Location::caller();
    assert_eq!(
        told_at_one_place("Opener", GivenTo::Control, here),
        format!("one drawing gave the name Opener to 2 controls at {here}: the first keeps it")
    );
}

#[test]
fn a_key_given_to_two_children_reads_as_the_first_keeping_it_and_the_others_drawn() {
    let here = Location::caller();
    assert_eq!(
        told_at_one_place("\"ann\"", GivenTo::Child, here),
        format!(
            "one drawing gave the key \"ann\" to 2 children of one element at {here}: the first \
             keeps it, and the others are drawn"
        )
    );
}

#[test]
fn a_key_given_to_two_items_of_a_menu_reads_as_the_first_keeping_it_and_the_others_left_out() {
    let here = Location::caller();
    assert_eq!(
        told_at_one_place("\"copy\"", GivenTo::MenuItem, here),
        format!(
            "one drawing gave the key \"copy\" to 2 items of one menu at {here}: the first keeps \
             it, and the others are left out"
        )
    );
}

/// Every way three drawings in a row can give one name to no, one, two or three controls and to
/// no, one, two or three places, against the rule stated over them.
#[test]
fn every_three_drawings_of_one_name_tell_and_keep_as_the_rule_says() {
    let here = Location::caller();
    let counts =
        || (0..4_u32).flat_map(|controls| (0..4_u32).map(move |places| (controls, places)));
    let mut walked = 0_u32;
    for one in counts() {
        for two in counts() {
            for three in counts() {
                let (mut places, mut made) = (Places::new(), Made(0));
                let mut before = (0_u32, 0_u32);
                let mut kept: (Option<u32>, Option<u32>) = (None, None);
                for (drawing, now) in [one, two, three].into_iter().enumerate() {
                    places.ask(Place::Opener);
                    places.begin();
                    let mut given = Vec::new();
                    // Controls and places are given turn about, so that neither kind's count
                    // rests on the other's having been given first.
                    for turn in 0..3 {
                        if turn < now.0 {
                            let reference = places.named(Place::Opener, here, || made.next());
                            given.push((GivenTo::Control, turn, reference));
                        }
                        if turn < now.1 {
                            let reference = places.place(Place::Opener, here, || made.next());
                            given.push((GivenTo::Place, turn, reference));
                        }
                    }
                    let told = twice(places.end());
                    let what = format!(
                        "drawings {one:?} {two:?} {three:?}, at drawing {}",
                        drawing + 1
                    );
                    let mut expected = Vec::new();
                    for (to, times, times_before) in [
                        (GivenTo::Control, now.0, before.0),
                        (GivenTo::Place, now.1, before.1),
                    ] {
                        if times >= 2 && times_before < 2 {
                            expected.push((to, times));
                        }
                    }
                    let mut got: Vec<_> = told.iter().map(|told| (told.to, told.times)).collect();
                    got.sort_by_key(|(to, _)| *to == GivenTo::Place);
                    assert_eq!(got, expected, "{what}: what was told");
                    // The first of a kind keeps the reference the drawing before kept for it,
                    // and every other is given one no other thing has.
                    for (to, times, slot) in [
                        (GivenTo::Control, now.0, &mut kept.0),
                        (GivenTo::Place, now.1, &mut kept.1),
                    ] {
                        let first = given
                            .iter()
                            .find(|(kind, turn, _)| *kind == to && *turn == 0)
                            .map(|(_, _, r)| *r);
                        if let (Some(first), Some(earlier)) = (first, *slot) {
                            assert_eq!(
                                first, earlier,
                                "{what}: the first {to:?} did not keep its reference"
                            );
                        }
                        assert_eq!(first.is_some(), times > 0, "{what}");
                        *slot = first;
                    }
                    let mut all: Vec<u32> =
                        given.iter().map(|(_, _, reference)| *reference).collect();
                    all.sort_unstable();
                    all.dedup();
                    assert_eq!(
                        all.len(),
                        given.len(),
                        "{what}: two things share a reference"
                    );
                    assert_eq!(
                        places.take_asked(),
                        kept.0.or(kept.1),
                        "{what}: what an ask reaches"
                    );
                    before = now;
                    walked += 1;
                }
            }
        }
    }
    assert_eq!(walked, 16 * 16 * 16 * 3);
}
