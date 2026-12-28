//! Where a goal that travels is going, and whether its actor is there.

use bevy::prelude::*;
use panoply_scenery::SAME_FLOOR;

/// How much further than its distance an actor may stop and still have arrived, in m, as faery's
/// route planner allowed.
pub const ARRIVAL_TOLERANCE: f32 = 0.25;

/// How far from a stand point a route found an actor may stop and still have arrived, in m: a
/// fixture's marks are placed so that its clips reach it from there.
pub const STAND_TOLERANCE: f32 = 0.1;

/// How much further than its distance an actor that has arrived may be pushed and still be there,
/// in m, so that a jostle does not send it back.
pub const LEAVE_SLACK: f32 = 0.5;

/// What a height difference off one floor adds to it, in m, so that the floor above or below is
/// never near.
const OTHER_FLOOR: f32 = 5.0;

/// A place to go: within `distance` of `point`, give or take `tolerance`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Destination {
    pub point: Vec3,
    pub distance: f32,
    pub tolerance: f32,
}

impl Destination {
    /// At `point` itself.
    pub fn at(point: Vec3) -> Self {
        Self {
            point,
            distance: 0.0,
            tolerance: ARRIVAL_TOLERANCE,
        }
    }

    /// At `point`, found by a route, which the actor stands on closely.
    pub fn stand(point: Vec3) -> Self {
        Self {
            point,
            distance: 0.0,
            tolerance: STAND_TOLERANCE,
        }
    }

    /// Whether an actor at `position` has arrived.
    pub fn reached_from(&self, position: Vec3) -> bool {
        floor_distance(position, self.point) <= self.distance + self.tolerance
    }

    /// Whether an actor at `position` is still there, having arrived: it may have been pushed as
    /// far as [`LEAVE_SLACK`] beyond the distance.
    pub fn kept_from(&self, position: Vec3) -> bool {
        floor_distance(position, self.point) <= self.distance + LEAVE_SLACK
    }
}

/// The distance from `a` to `b`, in which height counts for nothing on one floor, and for more than
/// it is off it: faery's `distanceWithElevation`. So a step or a ramp's rise does not keep an
/// actor from arriving, and standing under a balcony is not being on it.
pub fn floor_distance(a: Vec3, b: Vec3) -> f32 {
    let rise = (a.y - b.y).abs();
    let rise = if rise < SAME_FLOOR {
        0.0
    } else {
        rise + OTHER_FLOOR
    };
    Vec3::new(a.x - b.x, rise, a.z - b.z).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_on_one_floor_counts_for_nothing() {
        let destination = Destination::at(Vec3::ZERO);
        assert!(destination.reached_from(Vec3::new(0.2, 0.9, 0.0)));
    }

    #[test]
    fn beyond_the_tolerance_is_not_there() {
        let destination = Destination::at(Vec3::ZERO);
        assert!(!destination.reached_from(Vec3::new(0.3, 0.0, 0.0)));
    }

    #[test]
    fn the_floor_above_is_far() {
        let destination = Destination::at(Vec3::ZERO);
        assert!(!destination.reached_from(Vec3::new(0.0, 1.0, 0.0)));
        assert_eq!(floor_distance(Vec3::Y, Vec3::ZERO), 6.0);
    }

    #[test]
    fn having_arrived_it_keeps_within_the_slack() {
        let destination = Destination::stand(Vec3::ZERO);
        let jostled = Vec3::new(0.4, 0.0, 0.0);
        assert!(!destination.reached_from(jostled));
        assert!(destination.kept_from(jostled));
        assert!(!destination.kept_from(Vec3::new(0.6, 0.0, 0.0)));
    }

    #[test]
    fn distance_widens_arrival() {
        let destination = Destination {
            distance: 1.0,
            ..Destination::at(Vec3::ZERO)
        };
        assert!(destination.reached_from(Vec3::new(0.0, 0.0, 1.2)));
        assert!(!destination.reached_from(Vec3::new(0.0, 0.0, 1.3)));
    }
}
