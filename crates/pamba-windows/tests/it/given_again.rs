//! A name a drawing gives again from a drawing before, as a drawer does for a part it does not
//! make anew.

use std::panic::Location;

use pamba_windows::logic::{Places, Slip};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    Pay,
    Find,
}

/// Makes references that differ: each is the next number.
struct Made(u32);

impl Made {
    fn next(&mut self) -> u32 {
        self.0 += 1;
        self.0
    }
}

#[test]
fn a_name_given_again_keeps_its_reference_and_an_ask_of_it_is_drawn() {
    let (mut places, mut made) = (Places::new(), Made(0));
    places.begin();
    let (pay, giving) = places.named_giving(Place::Pay, Location::caller(), || made.next());
    assert_eq!(places.end(), []);
    // The drawing after the ask gives the name only again, as a part made in a drawing before.
    places.ask(Place::Pay);
    places.begin();
    let again = places.give_again(&giving);
    let told = places.end();
    assert_eq!(again, pay, "the name given again took another reference");
    assert!(
        told.is_empty(),
        "the ask of a name given again was told as drawn nowhere: {told:?}"
    );
    assert_eq!(
        places.take_asked(),
        Some(pay),
        "the ask did not reach the name given again"
    );
}

#[test]
fn a_drawing_that_gives_a_part_again_is_told_what_making_the_part_would_tell() {
    let inside = Location::caller();
    let outside = Location::caller();
    // Two windows with one history: in the first the part is made at each drawing, in the
    // second it is made once and given again.
    let (mut made, mut kept) = (Places::new(), Places::new());
    let (mut making, mut keeping) = (Made(0), Made(0));
    made.begin();
    let _ = made.named(Place::Pay, inside, || making.next());
    kept.begin();
    let (_, giving) = kept.named_giving(Place::Pay, inside, || keeping.next());
    assert_eq!(made.end(), kept.end());
    // The next drawing also gives the part's name outside it, after the part, and follows an ask
    // of a name no drawing gives.
    let asked = Location::caller();
    made.ask_at(Place::Find, asked);
    kept.ask_at(Place::Find, asked);
    made.begin();
    let first = made.named(Place::Pay, inside, || making.next());
    let second = made.named(Place::Pay, outside, || making.next());
    kept.begin();
    let first_again = kept.give_again(&giving);
    let second_kept = kept.named(Place::Pay, outside, || keeping.next());
    let (told_made, told_kept) = (made.end(), kept.end());
    assert_eq!(
        (first_again, second_kept),
        (first, second),
        "the part given again holds another reference than the part made"
    );
    assert!(
        told_made
            .iter()
            .any(|slip| matches!(slip, Slip::GivenTwice(_)))
            && told_made
                .iter()
                .any(|slip| matches!(slip, Slip::AskedNotDrawn(_))),
        "the case's own drawing tells no name twice and no ask drawn nowhere: {told_made:?}"
    );
    assert_eq!(
        told_kept, told_made,
        "the part given again is told otherwise than the part made"
    );
}
