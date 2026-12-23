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

#[cfg(test)]
mod tests {
    use super::{Placed, Sight};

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
}
