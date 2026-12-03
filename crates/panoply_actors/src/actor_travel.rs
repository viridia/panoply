//! Body actions that move an actor (R43). Travel takes an actor through waypoints in straight
//! lines at a pace, through the character controller, so it is stopped by what is in the way.

use bevy::prelude::*;

use crate::{
    actor_control::angle_between, actor_doors::RouteSteps, ActorIntent, ActorMotion, RouteTo,
};

/// How near a waypoint, across the ground, counts as there, in m.
const ARRIVAL_DISTANCE: f32 = 0.05;

/// How far from the next leg an actor that has overshot a waypoint may be, across the ground, and
/// go on from where it is rather than turn back, in m.
const LEG_TOLERANCE: f32 = 0.2;

/// How far ahead an actor steers as it rounds a corner its route's `then` asks it to, in m: about
/// the radius of the arc it walks.
const ROUNDING_DISTANCE: f32 = 1.0;

/// How far from the next leg's heading an actor may face, in radians, and have rounded a corner.
const ROUNDED_FACING: f32 = 0.2;

/// How near a corner an actor must be to have rounded it, in m: well beyond where its arc meets
/// the next leg, but not somewhere else entirely.
const ROUNDED_NEAR: f32 = 3.0 * ROUNDING_DISTANCE;

/// Travel through `waypoints` in turn at `speed`, in m/s. Removed when the actor arrives at the
/// last, which triggers `ActionFinished`, or when something pre-empts it, which does not (R45).
/// Height is ignored: the actor stays on the ground.
#[derive(Component, Reflect, Debug, Clone)]
#[reflect(Component)]
pub struct TravelTo {
    pub waypoints: Vec<Vec3>,
    pub speed: f32,
    /// Where the leg to the first waypoint began: the waypoint before it, or where the actor stood
    /// when it set out. Set by travel.
    #[reflect(default)]
    pub from: Option<Vec3>,
}

impl TravelTo {
    /// Travel through `waypoints`.
    pub fn through(waypoints: Vec<Vec3>, speed: f32) -> Self {
        Self {
            waypoints,
            speed,
            from: None,
        }
    }

    /// Travel to one point.
    pub fn to(target: Vec3, speed: f32) -> Self {
        Self::through(vec![target], speed)
    }
}

/// Whether an actor at `at`, on its way from `from` to `waypoint` and on to `next`, is done with
/// `waypoint`: on it, or past it and near enough the next leg to go on from where it is. Seen from
/// above.
fn passed(at: Vec2, from: Vec2, waypoint: Vec2, next: Vec2) -> bool {
    if at.distance(waypoint) < ARRIVAL_DISTANCE {
        return true;
    }
    let past = (at - waypoint).dot(waypoint - from) > 0.0;
    let leg = next - waypoint;
    let t = ((at - waypoint).dot(leg) / leg.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0);
    past && at.distance(waypoint + leg * t) <= LEG_TOLERANCE
}

/// Where an actor at `position`, nearing `corner` on its way on to `then`, steers: within
/// [`ROUNDING_DISTANCE`] of the corner or beyond it, the point on the next leg that far from the
/// actor, so its heading turns as it goes and it walks an arc; short of that, the corner. Seen from
/// above.
fn rounding_target(position: Vec3, corner: Vec3, then: Vec3) -> Vec3 {
    let offset = (position - corner).xz();
    let leg = (then - corner).xz();
    let length = leg.length();
    if length < f32::EPSILON {
        return corner;
    }
    let along = offset.dot(leg / length);
    if along <= 0.0 && offset.length() >= ROUNDING_DISTANCE {
        return corner;
    }
    // Where a circle of the distance round the actor crosses the next leg, the further way; or,
    // further from the leg than that, the point on it abreast of the actor.
    let across = offset.length_squared() - along * along;
    let reach = along + (ROUNDING_DISTANCE.powi(2) - across).max(0.0).sqrt();
    corner.lerp(then, (reach / length).clamp(0.0, 1.0))
}

/// Whether an actor at `position` facing `facing` has rounded `corner` on its way on to `then`:
/// near it, beyond it along the next leg, and facing along that leg. Seen from above.
pub fn rounded(position: Vec3, facing: f32, corner: Vec3, then: Vec3) -> bool {
    let offset = (position - corner).xz();
    let near = offset.length() < ROUNDED_NEAR;
    let beyond = offset.dot((then - corner).xz()) > 0.0;
    near && beyond && angle_between(facing, heading_toward(corner, then)).abs() < ROUNDED_FACING
}

/// How far from a heading an actor may face and count as facing it, in radians.
pub const FACING_DISTANCE: f32 = 0.05;

/// The heading from `from` toward `to`, seen from above, as `ActorMotion::facing` measures it.
pub fn heading_toward(from: Vec3, to: Vec3) -> f32 {
    let offset = (to - from).xz();
    offset.x.atan2(offset.y)
}

/// Whether an actor facing `facing` faces `heading`, within `FACING_DISTANCE`.
pub fn faces(facing: f32, heading: f32) -> bool {
    angle_between(facing, heading).abs() < FACING_DISTANCE
}

/// Turn in place to face `heading`. Removed once the actor faces it, which triggers
/// `ActionFinished`, or when something pre-empts it, which does not (R45).
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct TurnTo {
    pub heading: f32,
}

/// Turns actors toward their `TurnTo` headings, one fixed tick at a time, before they move.
pub(crate) fn turn_actors(
    mut commands: Commands,
    mut actors: Query<(Entity, &TurnTo, &ActorMotion, &mut ActorIntent)>,
) {
    for (entity, turn, motion, mut intent) in &mut actors {
        if faces(motion.facing, turn.heading) {
            commands.entity(entity).remove::<TurnTo>();
            commands.trigger(ActionFinished { entity });
            continue;
        }
        *intent = ActorIntent {
            heading: turn.heading,
            speed: 0.0,
        };
    }
}

/// Triggered on an actor when its body action finishes (R45), once the action's component is
/// gone, so whatever the trigger wakes sees the action over.
#[derive(EntityEvent, Debug)]
pub struct ActionFinished {
    pub entity: Entity,
}

/// Triggered on an actor when its body action gives up short of finishing, once the action's
/// component is gone, as for [`ActionFinished`].
#[derive(EntityEvent, Debug)]
pub struct ActionFailed {
    pub entity: Entity,
}

/// Steers travelling actors toward their next waypoints, one fixed tick at a time, before they
/// move.
pub(crate) fn travel_actors(
    mut commands: Commands,
    mut actors: Query<(
        Entity,
        &mut TravelTo,
        &ActorMotion,
        &mut ActorIntent,
        Has<RouteSteps>,
        Option<&RouteTo>,
    )>,
    time: Res<Time<Fixed>>,
) {
    let dt = time.timestep().as_secs_f32();
    for (entity, mut travel, motion, mut intent, more, route) in &mut actors {
        let at = motion.position.xz();
        let near = |point: &Vec3| (*point - motion.position).xz().length() < ARRIVAL_DISTANCE;
        let mut from = *travel.from.get_or_insert(motion.position);
        while travel.waypoints.len() > 1
            && passed(
                at,
                from.xz(),
                travel.waypoints[0].xz(),
                travel.waypoints[1].xz(),
            )
        {
            from = travel.waypoints.remove(0);
            travel.from = Some(from);
        }
        // The route's last turn, a corner to round on the way on to another request's goal.
        let rounding = route
            .and_then(|route| route.then)
            .filter(|_| !more && travel.waypoints.len() == 1);
        if let (Some(then), Some(&corner)) = (rounding, travel.waypoints.first()) {
            if rounded(motion.position, motion.facing, corner, then) {
                // Walking on as it was until the next request's route comes.
                commands.entity(entity).remove::<(TravelTo, RouteTo)>();
                commands.trigger(ActionFinished { entity });
                continue;
            }
        }
        let Some(&target) = travel.waypoints.first().filter(|point| !near(point)) else {
            *intent = ActorIntent {
                heading: motion.facing,
                speed: 0.0,
            };
            // A leg of a route that goes on, past a door: `follow_route_steps` takes over.
            if more {
                commands.entity(entity).remove::<TravelTo>();
                continue;
            }
            // Travel's end is its route's too, if it has one.
            commands.entity(entity).remove::<(TravelTo, RouteTo)>();
            commands.trigger(ActionFinished { entity });
            continue;
        };
        let target = rounding.map_or(target, |then| {
            rounding_target(motion.position, target, then)
        });
        let offset = (target - motion.position).xz();
        let distance = offset.length();
        let heading = offset.x.atan2(offset.y);
        // Slowed while turning, so the actor turns toward a near target rather than circling it;
        // further off, `move_actors` turns it in place. Never past the target in one tick.
        let alignment = angle_between(motion.facing, heading).cos().max(0.0);
        let speed = (travel.speed * alignment).min(distance / dt);
        *intent = ActorIntent { heading, speed };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A right-angle corner: east from (0, 0) to (2, 0), then north to (2, 2).
    const FROM: Vec2 = Vec2::new(0.0, 0.0);
    const CORNER: Vec2 = Vec2::new(2.0, 0.0);
    const NEXT: Vec2 = Vec2::new(2.0, 2.0);

    #[test]
    fn on_the_waypoint_is_passed() {
        assert!(passed(Vec2::new(1.97, 0.02), FROM, CORNER, NEXT));
    }

    #[test]
    fn short_of_the_waypoint_is_not() {
        assert!(!passed(Vec2::new(1.9, 0.0), FROM, CORNER, NEXT));
    }

    #[test]
    fn a_slight_overshoot_goes_on() {
        assert!(passed(Vec2::new(2.1, 0.05), FROM, CORNER, NEXT));
    }

    #[test]
    fn an_overshoot_far_from_the_next_leg_turns_back() {
        assert!(!passed(Vec2::new(2.5, 0.0), FROM, CORNER, NEXT));
    }

    #[test]
    fn beside_the_next_leg_but_short_of_the_waypoint_is_not() {
        // Within the tolerance of the next leg's start, but not yet past the corner.
        assert!(!passed(Vec2::new(1.85, 0.1), FROM, CORNER, NEXT));
    }

    // The same corner in the world: east to (2, 0, 0), then on to (2, 0, 2).
    const CORNER_3D: Vec3 = Vec3::new(2.0, 0.0, 0.0);
    const THEN_3D: Vec3 = Vec3::new(2.0, 0.0, 2.0);

    #[test]
    fn short_of_rounding_steers_at_the_corner() {
        let target = rounding_target(Vec3::new(0.5, 0.0, 0.0), CORNER_3D, THEN_3D);
        assert_eq!(target, CORNER_3D);
    }

    #[test]
    fn rounding_steers_along_the_next_leg() {
        // Half its distance short of the corner: the point on the next leg that far away.
        let at = Vec3::new(2.0 - ROUNDING_DISTANCE / 2.0, 0.0, 0.0);
        let target = rounding_target(at, CORNER_3D, THEN_3D);
        assert!((target.x - 2.0).abs() < 1e-5, "{target}");
        assert!(
            ((target - at).length() - ROUNDING_DISTANCE).abs() < 1e-5,
            "{target}"
        );
    }

    #[test]
    fn rounding_starts_at_the_corner() {
        // Just inside the distance, the target has hardly left the corner, so the heading does not
        // jump.
        let at = Vec3::new(2.0 - ROUNDING_DISTANCE + 0.001, 0.0, 0.0);
        let target = rounding_target(at, CORNER_3D, THEN_3D);
        assert!((target - CORNER_3D).length() < 0.05, "{target}");
    }

    #[test]
    fn beyond_the_corner_steers_ahead_on_the_leg() {
        // Off the leg and further from the corner than the distance: still on along the leg.
        let at = Vec3::new(2.3, 0.0, 1.2);
        let target = rounding_target(at, CORNER_3D, THEN_3D);
        assert!(target.z > at.z, "{target}");
    }

    #[test]
    fn rounded_once_beyond_and_facing_the_next_leg() {
        let north = heading_toward(CORNER_3D, THEN_3D);
        assert!(rounded(Vec3::new(2.1, 0.0, 0.3), north, CORNER_3D, THEN_3D));
        // Facing east still, across the next leg.
        let east = heading_toward(Vec3::ZERO, CORNER_3D);
        assert!(!rounded(Vec3::new(2.1, 0.0, 0.3), east, CORNER_3D, THEN_3D));
        // Facing north, but short of the corner.
        assert!(!rounded(
            Vec3::new(1.5, 0.0, -0.3),
            north,
            CORNER_3D,
            THEN_3D
        ));
        // Beyond it and facing north, but far off.
        assert!(!rounded(
            Vec3::new(8.0, 0.0, 1.0),
            north,
            CORNER_3D,
            THEN_3D
        ));
    }

    #[test]
    fn headings_match_facing() {
        // Facing 0 looks along +z, as the actor's model does.
        assert!(heading_toward(Vec3::ZERO, Vec3::Z).abs() < 1e-6);
        let east = heading_toward(Vec3::ZERO, Vec3::X);
        assert!((east - std::f32::consts::FRAC_PI_2).abs() < 1e-6, "{east}");
    }

    #[test]
    fn facing_wraps_round() {
        let pi = std::f32::consts::PI;
        assert!(faces(pi - 0.01, -pi + 0.01));
        assert!(!faces(0.0, 0.1));
    }

    /// An app that turns actors, with an actor facing `facing`, turning to `heading`.
    fn turning(facing: f32, heading: f32) -> (App, Entity) {
        let mut app = App::new();
        app.add_systems(Update, turn_actors);
        let actor = app
            .world_mut()
            .spawn((
                ActorMotion::standing_at(Vec3::ZERO, facing),
                ActorIntent {
                    heading: facing,
                    speed: 0.0,
                },
                TurnTo { heading },
            ))
            .id();
        (app, actor)
    }

    #[derive(Resource, Default)]
    struct Finished(usize);

    #[test]
    fn turning_asks_for_the_heading_and_finishes_facing_it() {
        let (mut app, actor) = turning(0.0, 1.0);
        app.init_resource::<Finished>();
        app.add_observer(|_: On<ActionFinished>, mut finished: ResMut<Finished>| {
            finished.0 += 1;
        });
        app.update();
        let intent = app.world().get::<ActorIntent>(actor).unwrap();
        assert_eq!((intent.heading, intent.speed), (1.0, 0.0));
        assert_eq!(
            app.world().resource::<Finished>().0,
            0,
            "finished before turning"
        );
        // As `move_actors` would turn it.
        app.world_mut()
            .get_mut::<ActorMotion>(actor)
            .unwrap()
            .facing = 0.98;
        app.update();
        assert!(app.world().get::<TurnTo>(actor).is_none(), "still turning");
        assert_eq!(app.world().resource::<Finished>().0, 1);
    }
}
