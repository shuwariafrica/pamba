//! Where a plan's children stand on the screen, and what her hand makes of what is in view: the
//! rules, with no platform in them.

/// A child of a plan, as the plan places it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placed {
    /// Where its top left corner stands, in the plan's units.
    pub at: (f64, f64),
    /// How far it reaches, in the plan's units; none where it is as large as it needs.
    pub extent: Option<(f64, f64)>,
    /// The least it is wide and high, in effective pixels.
    pub least: (f64, f64),
    /// The room kept clear inside its place at the left, top, right and bottom, in effective
    /// pixels.
    pub inset: (f64, f64, f64, f64),
    /// Whether it keeps its place across, and down, whatever is in sight: along such a way its
    /// place and its length are effective pixels from the plan's own edge.
    pub pinned: (bool, bool),
}

/// What of a plan is in sight: the scale each way and the unit at its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// Effective pixels to one unit, across and down.
    pub scale: (f64, f64),
    /// The plan's own measure at its top left corner.
    pub origin: (f64, f64),
}

/// What of a plan's size on the screen is clear of what is painted over it at its left and top
/// edges, such as the names of its lanes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clear {
    /// Where the clear part begins, across and down, in effective pixels from the plan's corner.
    pub from: (f64, f64),
    /// Where it ends: the plan's size.
    pub to: (f64, f64),
}

impl Clear {
    /// What is clear in a plan of `size` under what is pinned over it `across` and `down`, each
    /// as its start and end along the way it is pinned. What stands away from the edge covers
    /// nothing at the edge.
    #[must_use]
    pub fn under(size: (f64, f64), across: &[(f64, f64)], down: &[(f64, f64)]) -> Self {
        let edge = |over: &[(f64, f64)], length: f64| {
            let mut over = over.to_vec();
            over.sort_by(|one, other| one.0.total_cmp(&other.0));
            let covered = over.iter().fold(0.0_f64, |covered, (start, end)| {
                if *start <= covered {
                    covered.max(*end)
                } else {
                    covered
                }
            });
            // What covers the plan whole is no edge of it.
            if covered < length { covered } else { 0.0 }
        };
        Self {
            from: (edge(across, size.0), edge(down, size.1)),
            to: size,
        }
    }
}

/// The least and most a scale may be made, where her hand may make it.
pub type Limits = Option<(f64, f64)>;

fn finite(value: f64, otherwise: f64) -> f64 {
    if value.is_finite() { value } else { otherwise }
}

impl Sight {
    /// A sight whose numbers Windows can lay out by: a scale that is not a number or not above
    /// nought is 1, and an origin that is not a number is 0.
    #[must_use]
    pub fn sound(self) -> Self {
        let scale = |scale: f64| {
            if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            }
        };
        Self {
            scale: (scale(self.scale.0), scale(self.scale.1)),
            origin: (finite(self.origin.0, 0.0), finite(self.origin.1, 0.0)),
        }
    }

    /// The room a child that reaches `extent` is measured in, in effective pixels: its length
    /// under the scale less its inset, and no less than its least.
    #[must_use]
    pub fn room(&self, placed: &Placed, extent: (f64, f64)) -> (f64, f64) {
        let (left, top, right, bottom) = placed.inset;
        let (across, down) = self.scales(placed);
        (
            (finite(extent.0, 0.0) * across - left - right)
                .max(placed.least.0)
                .max(0.0),
            (finite(extent.1, 0.0) * down - top - bottom)
                .max(placed.least.1)
                .max(0.0),
        )
    }

    /// The scale a child's lengths are under each way: the sight's, or 1 along a way it is
    /// pinned.
    fn scales(&self, placed: &Placed) -> (f64, f64) {
        (
            if placed.pinned.0 { 1.0 } else { self.scale.0 },
            if placed.pinned.1 { 1.0 } else { self.scale.1 },
        )
    }

    /// Where a child stands on the screen, from the plan's top left corner, in effective pixels:
    /// its left, its top, its width and its height. `desired` is the size it asked for, which a
    /// child with no extent of its own is given.
    #[must_use]
    pub fn rect(&self, placed: &Placed, desired: (f64, f64)) -> (f64, f64, f64, f64) {
        let (width, height) = match placed.extent {
            Some(extent) => self.room(placed, extent),
            None => desired,
        };
        let along = |at: f64, origin: f64, scale: f64, pinned: bool| {
            if pinned {
                finite(at, 0.0)
            } else {
                (finite(at, 0.0) - origin) * scale
            }
        };
        (
            along(placed.at.0, self.origin.0, self.scale.0, placed.pinned.0) + placed.inset.0,
            along(placed.at.1, self.origin.1, self.scale.1, placed.pinned.1) + placed.inset.1,
            width,
            height,
        )
    }

    /// The plan's own measure at a point of the screen, given from the plan's top left corner
    /// in effective pixels.
    #[must_use]
    pub fn unit_at(&self, point: (f64, f64)) -> (f64, f64) {
        (
            self.origin.0 + point.0 / self.scale.0,
            self.origin.1 + point.1 / self.scale.1,
        )
    }

    /// Where a room of the plan lies on the screen: `room` gives its top left corner and its
    /// extent in the plan's own measure, and what comes back is the same in effective pixels
    /// from the plan's top left corner.
    #[must_use]
    pub fn room_of(&self, room: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
        (
            (room.0 - self.origin.0) * self.scale.0,
            (room.1 - self.origin.1) * self.scale.1,
            room.2 * self.scale.0,
            room.3 * self.scale.1,
        )
    }

    /// The sight made `by` times nearer about `point` of the screen, each way her hand may make
    /// it so: the unit under the point stays under it. A way with no limits keeps its scale.
    #[must_use]
    pub fn zoomed(self, by: f64, point: (f64, f64), across: Limits, down: Limits) -> Self {
        let by = if by.is_finite() && by > 0.0 { by } else { 1.0 };
        let one = |scale: f64, origin: f64, at: f64, limits: Limits| match limits {
            Some((least, most)) if least <= most => {
                let made = (scale * by).clamp(least, most);
                (made, origin + at / scale - at / made)
            }
            _ => (scale, origin),
        };
        let (scale_x, origin_x) = one(self.scale.0, self.origin.0, point.0, across);
        let (scale_y, origin_y) = one(self.scale.1, self.origin.1, point.1, down);
        Self {
            scale: (scale_x, scale_y),
            origin: (origin_x, origin_y),
        }
    }

    /// The sight moved the least that shows whole, in `clear`, what stands at `rect`, each way
    /// it may be moved. Of a thing longer than the clear part its start is shown, and one that
    /// already fills the clear part leaves the sight as it is.
    #[must_use]
    pub fn revealing(
        self,
        rect: (f64, f64, f64, f64),
        clear: Clear,
        across: bool,
        down: bool,
    ) -> Self {
        let by = |start: f64, length: f64, from: f64, to: f64| {
            let end = start + length;
            if start <= from && end >= to {
                0.0
            } else if start < from || length > to - from {
                from - start
            } else if end > to {
                to - end
            } else {
                0.0
            }
        };
        self.panned(
            (
                by(rect.0, rect.2, clear.from.0, clear.to.0),
                by(rect.1, rect.3, clear.from.1, clear.to.1),
            ),
            across,
            down,
        )
    }

    /// The sight moved so that what stood at a point of the screen stands `by` effective pixels
    /// to the right of it and beneath it, each way her hand may move it.
    #[must_use]
    pub fn panned(self, by: (f64, f64), across: bool, down: bool) -> Self {
        Self {
            scale: self.scale,
            origin: (
                if across {
                    self.origin.0 - finite(by.0, 0.0) / self.scale.0
                } else {
                    self.origin.0
                },
                if down {
                    self.origin.1 - finite(by.1, 0.0) / self.scale.1
                } else {
                    self.origin.1
                },
            ),
        }
    }
}

/// What two fingers have made of what they lie on: `by` times nearer about `about`, and then
/// moved by `then`, both given from the plan's top left corner in effective pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    /// How many times nearer.
    pub by: f64,
    /// The point between the fingers before they moved.
    pub about: (f64, f64),
    /// How far that point has moved.
    pub then: (f64, f64),
}

/// The fingers down on a plan, wherever in it each went down: Windows gives each finger to the
/// thing beneath it, so two that lie on two things are one gesture only here.
#[derive(Debug, Default)]
pub struct Fingers {
    down: Vec<(u32, (f64, f64))>,
    pinching: bool,
}

impl Fingers {
    /// `finger` went down at `at`.
    pub fn went_down(&mut self, finger: u32, at: (f64, f64)) {
        self.lifted(finger);
        self.pinching = !self.down.is_empty();
        self.down.push((finger, at));
    }

    /// `finger` was lifted, or went where the plan hears nothing of it.
    pub fn lifted(&mut self, finger: u32) {
        self.down.retain(|(down, _)| *down != finger);
    }

    /// Whether two fingers have been down together since the first of them went down: until each
    /// is lifted and another goes down, one finger alone moves nothing.
    #[must_use]
    pub fn pinching(&self) -> bool {
        self.pinching
    }

    /// `finger` moved to `at`: what the first two fingers down have made by it, where it is one
    /// of them.
    pub fn moved(&mut self, finger: u32, at: (f64, f64)) -> Option<Pinch> {
        let two = |down: &[(u32, (f64, f64))]| match down {
            [(_, one), (_, other), ..] => Some((*one, *other)),
            _ => None,
        };
        let before = two(&self.down);
        let held = self.down.iter_mut().find(|(down, _)| *down == finger)?;
        held.1 = at;
        let (before, after) = (before?, two(&self.down)?);
        if before == after {
            return None;
        }
        let apart = |((x, y), (other_x, other_y)): ((f64, f64), (f64, f64))| {
            (other_x - x).hypot(other_y - y)
        };
        let between = |((x, y), (other_x, other_y)): ((f64, f64), (f64, f64))| {
            (f64::midpoint(x, other_x), f64::midpoint(y, other_y))
        };
        let (about, now) = (between(before), between(after));
        Some(Pinch {
            by: if apart(before) > 0.0 {
                apart(after) / apart(before)
            } else {
                1.0
            },
            about,
            then: (now.0 - about.0, now.1 - about.1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Clear, Fingers, Placed, Sight};

    const DAY: Sight = Sight {
        scale: (120.0, 48.0),
        origin: (8.0, 0.0),
    };

    fn near(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-9
    }

    #[test]
    fn a_child_stands_by_the_scale_from_the_origin_and_inside_its_inset() {
        let visit = Placed {
            at: (9.5, 2.0),
            extent: Some((1.5, 1.0)),
            least: (8.0, 0.0),
            inset: (1.0, 2.0, 1.0, 2.0),
            pinned: (false, false),
        };
        assert_eq!(DAY.rect(&visit, (0.0, 0.0)), (181.0, 98.0, 178.0, 44.0));
    }

    #[test]
    fn a_short_child_keeps_its_least_length_at_every_scale() {
        let moment = Placed {
            at: (9.0, 0.0),
            extent: Some((1.0 / 60.0, 1.0)),
            least: (8.0, 0.0),
            ..Placed::default()
        };
        let (_, _, width, _) = DAY.rect(&moment, (0.0, 0.0));
        assert!(
            near(width, 8.0),
            "a minute at 120 to the hour is 2 wide, held to 8: {width}"
        );
    }

    #[test]
    fn a_pinned_child_keeps_its_place_and_length_along_the_way_it_is_pinned() {
        // A lane's name: 120 pixels wide at the plan's left edge, one lane high in its lane.
        let name = Placed {
            at: (0.0, 2.0),
            extent: Some((120.0, 1.0)),
            pinned: (true, false),
            ..Placed::default()
        };
        assert_eq!(DAY.rect(&name, (0.0, 0.0)), (0.0, 96.0, 120.0, 48.0));
        let later = Sight {
            origin: (14.0, 1.0),
            ..DAY
        };
        assert_eq!(later.rect(&name, (0.0, 0.0)), (0.0, 48.0, 120.0, 48.0));
    }

    #[test]
    fn a_child_with_no_extent_is_as_large_as_it_asked() {
        let mark = Placed {
            at: (10.0, 1.0),
            ..Placed::default()
        };
        assert_eq!(DAY.rect(&mark, (30.0, 12.0)), (240.0, 48.0, 30.0, 12.0));
    }

    /// Where a thing an hour long stands once a plan 600 by 200, whose lanes' names take 100 at
    /// its left, has been moved to show it, in whole pixels.
    fn shown(hour: f64, hours: f64, lane: f64) -> (f64, f64) {
        let thing = Placed {
            at: (hour, lane),
            extent: Some((hours, 1.0)),
            ..Placed::default()
        };
        let clear = Clear::under((600.0, 200.0), &[(0.0, 100.0)], &[]);
        let sight = DAY.revealing(DAY.rect(&thing, (0.0, 0.0)), clear, true, true);
        let (left, top, _, _) = sight.rect(&thing, (0.0, 0.0));
        (left.round(), top.round())
    }

    #[test]
    fn a_thing_out_of_sight_is_shown_whole_by_the_least_move() {
        assert_eq!(shown(20.0, 1.0, 0.0), (480.0, 0.0), "at the right edge");
        assert_eq!(shown(10.0, 1.0, 9.0), (240.0, 152.0), "at the bottom edge");
        assert_eq!(
            shown(7.0, 1.0, 0.0),
            (100.0, 0.0),
            "clear of the names at the left"
        );
        assert_eq!(shown(10.0, 1.0, 1.0), (240.0, 48.0), "in sight already");
    }

    #[test]
    fn a_thing_longer_than_the_clear_part_shows_its_start_unless_it_fills_it() {
        assert_eq!(shown(12.0, 9.0, 0.0), (100.0, 0.0));
        assert_eq!(shown(6.0, 12.0, 0.0), (-240.0, 0.0));
    }

    #[test]
    fn a_way_that_may_not_be_moved_stays() {
        let clear = Clear::under((600.0, 200.0), &[], &[]);
        let far = (900.0, 900.0, 120.0, 48.0);
        let sight = DAY.revealing(far, clear, false, true);
        assert!(near(sight.origin.0, DAY.origin.0));
        assert!(!near(sight.origin.1, DAY.origin.1));
    }

    #[test]
    fn only_what_reaches_the_edge_covers_it_and_what_covers_all_is_no_edge() {
        let from = |over: &[(f64, f64)]| Clear::under((600.0, 200.0), over, &[]).from.0;
        assert!(near(from(&[(90.0, 130.0), (0.0, 100.0)]), 130.0));
        assert!(near(from(&[(300.0, 340.0)]), 0.0));
        assert!(near(from(&[(0.0, 600.0)]), 0.0));
    }

    #[test]
    fn a_zoom_keeps_the_unit_under_the_point_under_it() {
        let point = (300.0, 100.0);
        let before = DAY.unit_at(point);
        let nearer = DAY.zoomed(1.5, point, Some((20.0, 2000.0)), None);
        assert!(near(nearer.scale.0, 180.0));
        assert!(
            near(nearer.scale.1, 48.0),
            "a way with no limits keeps its scale"
        );
        let after = nearer.unit_at(point);
        assert!(near(before.0, after.0), "{before:?} became {after:?}");
        assert!(near(before.1, after.1));
    }

    #[test]
    fn a_zoom_stops_at_its_limits_and_still_keeps_the_point() {
        let point = (240.0, 0.0);
        let nearest = DAY.zoomed(100.0, point, Some((20.0, 600.0)), None);
        assert!(near(nearest.scale.0, 600.0));
        assert!(near(nearest.unit_at(point).0, DAY.unit_at(point).0));
    }

    #[test]
    fn a_pan_moves_only_the_ways_it_may() {
        let moved = DAY.panned((-240.0, 96.0), true, false);
        assert!(
            near(moved.origin.0, 10.0),
            "two hours on: {:?}",
            moved.origin
        );
        assert!(near(moved.origin.1, 0.0));
    }

    #[test]
    fn a_sight_that_is_no_number_is_laid_out_as_one_to_one_from_nought() {
        let broken = Sight {
            scale: (f64::NAN, -3.0),
            origin: (f64::INFINITY, 2.0),
        };
        assert_eq!(
            broken.sound(),
            Sight {
                scale: (1.0, 1.0),
                origin: (0.0, 2.0)
            }
        );
    }

    /// What `moves` of the fingers make of `sight`, zoomed and moved across alone.
    fn pinched(fingers: &mut Fingers, sight: Sight, moves: &[(u32, (f64, f64))]) -> Sight {
        moves.iter().fold(sight, |sight, (finger, at)| {
            fingers.moved(*finger, *at).map_or(sight, |pinch| {
                sight
                    .zoomed(pinch.by, pinch.about, Some((1.0, 1_000.0)), None)
                    .panned(pinch.then, true, false)
            })
        })
    }

    #[test]
    fn what_lies_under_each_of_two_fingers_stays_under_it_as_they_part() {
        let sight = Sight {
            scale: (120.0, 56.0),
            origin: (7.5, 0.0),
        };
        let under = |sight: Sight, x: f64| sight.unit_at((x, 100.0)).0;
        let (left, right) = (under(sight, 450.0), under(sight, 650.0));
        let mut fingers = Fingers::default();
        fingers.went_down(1, (450.0, 100.0));
        fingers.went_down(2, (650.0, 100.0));
        let made = pinched(
            &mut fingers,
            sight,
            &[
                (1, (400.0, 100.0)),
                (2, (700.0, 100.0)),
                (1, (350.0, 100.0)),
                (2, (750.0, 100.0)),
            ],
        );
        assert!((made.scale.0 - 240.0).abs() < 1e-9);
        assert!((under(made, 350.0) - left).abs() < 1e-9);
        assert!((under(made, 750.0) - right).abs() < 1e-9);
    }

    #[test]
    fn a_finger_left_down_after_a_pinch_moves_nothing_until_all_are_lifted() {
        let mut fingers = Fingers::default();
        fingers.went_down(1, (0.0, 0.0));
        assert!(!fingers.pinching(), "one finger alone was taken for two");
        fingers.went_down(2, (100.0, 0.0));
        fingers.lifted(1);
        assert!(fingers.pinching());
        assert_eq!(fingers.moved(2, (140.0, 0.0)), None);
        fingers.lifted(2);
        fingers.went_down(3, (0.0, 0.0));
        assert!(
            !fingers.pinching(),
            "a new finger went on with the last pinch"
        );
    }
}
