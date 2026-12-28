//! Body actions that move an actor (R43). Travel takes an actor through waypoints in straight
//! lines at a pace, through the character controller, so it is stopped by what is in the way.

use bevy::prelude::*;

use crate::{
    actor_control::angle_between, actor_doors::RouteSteps, actor_physics::TURN_RATE, ActorIntent,
    ActorMotion, RouteTo,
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

/// How near the end of its route an actor may be, in m, and back up to it.
const BACK_UP_DISTANCE: f32 = 3.0;

/// How far off straight behind the route's end facing the way there may run for the actor to back
/// up, in radians.
const BACK_UP_ANGLE: f32 = std::f32::consts::FRAC_PI_3;

/// The fastest an actor backs up, in m/s.
const BACK_UP_SPEED: f32 = 1.0;

/// Whether an actor backs up the last `distance` of its route, along `heading`, given the heading
/// it is to face there: if the end is near and the way there runs back from that facing, as one
/// gives ground without turning his back. One facing the other way turns round first, as it does
/// before walking anywhere, so that it looks before it goes.
fn backs_up(end_facing: Option<f32>, heading: f32, distance: f32) -> bool {
    end_facing.is_some_and(|end| {
        distance <= BACK_UP_DISTANCE
            && angle_between(end + std::f32::consts::PI, heading).abs() <= BACK_UP_ANGLE
    })
}

/// How long a sidestep takes, in seconds, however far it goes: a beat of combat. Longer, and a foe
/// would stop on the way for the next beat; shorter, and one following his stand round the player
/// would dart and stop, dart and stop, his step hardly faded in.
const SIDESTEP_SECS: f32 = 0.6;

/// The slowest and the fastest an actor sidesteps, in m/s.
const SIDESTEP_MIN_SPEED: f32 = 0.7;
const SIDESTEP_SPEED: f32 = 2.0;

/// How near the end of its route an actor may be, in m, and sidestep to it.
const SIDESTEP_DISTANCE: f32 = SIDESTEP_SPEED * SIDESTEP_SECS;

/// How far off straight to either side of the route's end facing the way there may run for the
/// actor to sidestep, and how far from that facing the actor may face as it begins, in radians.
const SIDESTEP_ANGLE: f32 = std::f32::consts::FRAC_PI_4;

/// How many times further, and further off straight, an actor already sidestepping goes on doing
/// so, so that a new route on the way does not have it turn and walk.
const SIDESTEP_SLACK: f32 = 1.3;

/// Whether an actor facing `facing` sidesteps the last `distance` of its route, along `heading`,
/// given the heading it is to face there, `end`, and whether it is `already` sidestepping: if the
/// end is near, the way there runs across that facing, and it faces nearly that way now. One
/// walking there faces the way it goes, and walks on, since to turn back it would have to stop.
fn sidesteps(end: f32, facing: f32, heading: f32, distance: f32, already: bool) -> bool {
    let slack = if already { SIDESTEP_SLACK } else { 1.0 };
    let off = angle_between(end, heading).abs();
    distance <= SIDESTEP_DISTANCE * slack
        && (off - std::f32::consts::FRAC_PI_2).abs() <= SIDESTEP_ANGLE * slack
        && angle_between(facing, end).abs() < SIDESTEP_ANGLE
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
#[derive(Component, Reflect, Debug, Clone, Default, PartialEq)]
#[reflect(Component, Default)]
pub struct TurnTo {
    pub heading: f32,
    /// Turn promptly, as to one who speaks to the actor, rather than at ease, as to glance at
    /// someone passing.
    pub brisk: bool,
}

/// How fast a turn in place goes for each radian it has left, per second: a small one slowly, its
/// turn clip played slower to match, and a large one up to the full turn rate, slowing as it
/// closes. At ease, then brisk.
const TURN_EASE: f32 = 3.0;
const BRISK_TURN_EASE: f32 = 12.0;

/// The slowest a turn in place goes, in radians per second, so it ends.
const TURN_MIN_RATE: f32 = 0.3;

/// How fast a turn in place may speed up, in radians per second per second, so it starts gently
/// rather than at its fastest, its clip with it. At ease, then brisk.
const TURN_ACCELERATION: f32 = 10.0;
const BRISK_TURN_ACCELERATION: f32 = 40.0;

/// Turns actors toward their `TurnTo` headings, one fixed tick at a time, before they move: the
/// heading they are given each tick is only as far as their eased rate takes them, a rate that
/// grows from standing by its acceleration and falls with the angle left.
pub(crate) fn turn_actors(
    mut commands: Commands,
    mut actors: Query<(Entity, &TurnTo, &ActorMotion, &mut ActorIntent)>,
    time: Res<Time<Fixed>>,
) {
    let dt = time.timestep().as_secs_f32();
    for (entity, turn, motion, mut intent) in &mut actors {
        if faces(motion.facing, turn.heading) {
            commands.entity(entity).remove::<TurnTo>();
            commands.trigger(ActionFinished { entity });
            continue;
        }
        let left = angle_between(motion.facing, turn.heading);
        // Up from its rate over the last tick, then down as it closes.
        let current = angle_between(motion.previous_facing, motion.facing).abs() / dt;
        let (ease, acceleration) = if turn.brisk {
            (BRISK_TURN_EASE, BRISK_TURN_ACCELERATION)
        } else {
            (TURN_EASE, TURN_ACCELERATION)
        };
        let rate = (ease * left.abs())
            .min(current + acceleration * dt)
            .clamp(TURN_MIN_RATE, TURN_RATE);
        let step = left.clamp(-rate * dt, rate * dt);
        *intent = ActorIntent {
            heading: (motion.facing + step).rem_euclid(std::f32::consts::TAU),
            ..default()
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
                ..default()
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
        // A route's speed may change on the way.
        let pace = route.map_or(travel.speed, |route| route.speed);
        let last = travel.waypoints.len() == 1 && !more && rounding.is_none();
        let end_facing = route.and_then(|route| route.end_facing);
        // First, since the two overlap, and a sidestep keeps to the end's facing.
        let already = intent.speed > 0.0 && intent.travel_heading.is_some();
        if let Some(end) = end_facing
            .filter(|&end| last && sidesteps(end, motion.facing, heading, distance, already))
        {
            // By the whole leg, not what is left of it, so the speed holds.
            let leg = (target - from).xz().length();
            let speed = (leg / SIDESTEP_SECS).clamp(SIDESTEP_MIN_SPEED, SIDESTEP_SPEED);
            *intent = ActorIntent {
                heading: end,
                speed: speed.min(pace).min(distance / dt),
                travel_heading: Some(heading),
            };
            continue;
        }
        if last && backs_up(end_facing, heading, distance) {
            // Facing straight away from the end, at a negative speed, which walks it backward.
            let away = (heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            let alignment = angle_between(motion.facing, away).cos().max(0.0);
            let speed = (pace.min(BACK_UP_SPEED) * alignment).min(distance / dt);
            *intent = ActorIntent {
                heading: away,
                speed: -speed,
                ..default()
            };
            continue;
        }
        // Slowed while turning, so the actor turns toward a near target rather than circling it;
        // further off, `move_actors` turns it in place. Never past the target in one tick.
        let alignment = angle_between(motion.facing, heading).cos().max(0.0);
        let speed = (pace * alignment).min(distance / dt);
        *intent = ActorIntent {
            heading,
            speed,
            ..default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A right-angle corner: east from (0, 0) to (2, 0), then north to (2, 2).
    const FROM: Vec2 = Vec2::new(0.0, 0.0);
    const CORNER: Vec2 = Vec2::new(2.0, 0.0);
    const NEXT: Vec2 = Vec2::new(2.0, 2.0);

    /// To face north (0) at an end due south (π), or nearly, and near, an actor backs up; not to an
    /// end beside it or far off, nor without an end facing.
    #[test]
    fn an_actor_backs_up_a_short_way_back_from_its_end_facing() {
        use std::f32::consts::{FRAC_PI_2, PI};
        assert!(backs_up(Some(0.0), PI, 2.5));
        assert!(backs_up(Some(0.0), PI - 0.9, 1.0));
        assert!(!backs_up(Some(0.0), FRAC_PI_2, 1.0), "sideways");
        assert!(!backs_up(Some(0.0), PI, 3.5), "far");
        assert!(!backs_up(None, PI, 1.0), "no end facing");
    }

    /// To face north (0) at a near end to its east or west, an actor sidesteps.
    #[test]
    fn an_actor_sidesteps_a_short_way_across_its_end_facing() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let begins = |end, heading, distance| sidesteps(end, end, heading, distance, false);
        assert!(begins(0.0, FRAC_PI_2, 1.0));
        assert!(begins(0.0, -FRAC_PI_2, 1.0));
        assert!(begins(PI - 0.1, -FRAC_PI_2, 1.0), "across the wrap");
        assert!(!begins(0.0, FRAC_PI_2, 1.4), "far");
        assert!(!begins(0.0, 0.3, 1.0), "ahead");
        assert!(!begins(0.0, PI, 1.0), "behind");
        assert!(sidesteps(0.0, 0.0, FRAC_PI_2, 1.4, true), "far, on its way");
    }

    /// One who has walked most of the way faces along it, and would have to stop to turn.
    #[test]
    fn an_actor_walking_to_its_end_does_not_break_off_to_sidestep() {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
        for heading in [FRAC_PI_4, FRAC_PI_2, 3.0 * FRAC_PI_4] {
            for heading in [heading, -heading] {
                assert!(!sidesteps(0.0, heading, heading, 1.0, false), "{heading}");
            }
        }
    }

    #[test]
    fn a_sidestep_keeps_its_end_facing_and_travels_across_it() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_systems(Update, travel_actors);
        let goal = Vec3::X;
        let route = RouteTo {
            end_facing: Some(0.0),
            ..RouteTo::new(goal, 0.0, 3.0)
        };
        let actor = app
            .world_mut()
            .spawn((
                ActorMotion::standing_at(Vec3::ZERO, 0.0),
                ActorIntent::default(),
                route,
                TravelTo::to(goal, 3.0),
            ))
            .id();
        app.update();
        let intent = app.world().get::<ActorIntent>(actor).unwrap();
        assert_eq!((intent.heading, intent.speed), (0.0, 1.0 / SIDESTEP_SECS));
        assert_eq!(intent.travel_heading, Some(std::f32::consts::FRAC_PI_2));
    }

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

    /// An app that turns actors, with an actor facing `facing`, turning to `heading` at ease.
    fn turning(facing: f32, heading: f32) -> (App, Entity) {
        turning_as(
            facing,
            TurnTo {
                heading,
                brisk: false,
            },
        )
    }

    fn turning_as(facing: f32, turn: TurnTo) -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_systems(Update, turn_actors);
        let actor = app
            .world_mut()
            .spawn((
                ActorMotion::standing_at(Vec3::ZERO, facing),
                ActorIntent {
                    heading: facing,
                    ..default()
                },
                turn,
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
        assert!(intent.heading > 0.0 && intent.heading < 1.0, "{intent:?}");
        assert_eq!(intent.speed, 0.0);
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

    #[test]
    fn travel_follows_its_routes_speed_as_it_changes() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_systems(Update, travel_actors);
        let goal = Vec3::Z * 10.0;
        let actor = app
            .world_mut()
            .spawn((
                ActorMotion::standing_at(Vec3::ZERO, 0.0),
                ActorIntent::default(),
                RouteTo::new(goal, 0.0, 1.5),
                TravelTo::to(goal, 1.5),
            ))
            .id();
        app.update();
        let speed = |app: &App| app.world().get::<ActorIntent>(actor).unwrap().speed;
        assert_eq!(speed(&app), 1.5);
        app.world_mut().get_mut::<RouteTo>(actor).unwrap().speed = 5.0;
        app.update();
        assert_eq!(speed(&app), 5.0);
    }

    /// The rate, in radians per second, of each tick of a turn from 0 to `heading`, the actor
    /// turned to each tick's heading as `move_actors` would, until the turn ends.
    fn rates(heading: f32) -> Vec<f32> {
        rates_as(TurnTo {
            heading,
            brisk: false,
        })
    }

    fn rates_as(turn: TurnTo) -> Vec<f32> {
        let (mut app, actor) = turning_as(0.0, turn);
        let dt = app
            .world()
            .resource::<Time<Fixed>>()
            .timestep()
            .as_secs_f32();
        let mut rates = Vec::new();
        for _ in 0..1000 {
            app.update();
            if app.world().get::<TurnTo>(actor).is_none() {
                return rates;
            }
            let heading = app.world().get::<ActorIntent>(actor).unwrap().heading;
            let mut motion = app.world_mut().get_mut::<ActorMotion>(actor).unwrap();
            rates.push(angle_between(motion.facing, heading).abs() / dt);
            motion.previous_facing = motion.facing;
            motion.facing = heading;
        }
        panic!("the turn never ended");
    }

    #[test]
    fn a_turn_speeds_up_then_eases_by_the_angle_it_has_left() {
        let quarter = rates(1.6);
        let peak = quarter.iter().copied().fold(0.0, f32::max);
        let at = quarter.iter().position(|&rate| rate == peak).unwrap();
        // It starts slowly, not at its fastest.
        assert!(quarter[0] < 1.0, "{quarter:?}");
        // Up to its peak, then down.
        assert!(
            quarter[..=at].windows(2).all(|w| w[0] <= w[1]),
            "{quarter:?}"
        );
        assert!(
            quarter[at..].windows(2).all(|w| w[0] >= w[1]),
            "{quarter:?}"
        );
        assert!(peak > 2.5 && peak <= TURN_RATE, "{peak}");
        // Either way round alike.
        let other = rates(-1.6);
        assert_eq!(other.len(), quarter.len());
        assert!(other
            .iter()
            .zip(&quarter)
            .all(|(a, b)| (a - b).abs() < 1e-3));
        // A small turn stays slow.
        let small = rates(0.3);
        assert!(small.iter().all(|&rate| rate < 1.0), "{small:?}");
        // The last of one still ends, at the slowest rate.
        assert!(rates(0.06)
            .iter()
            .all(|&rate| (rate - TURN_MIN_RATE).abs() < 1e-3));
    }

    #[test]
    fn a_brisk_turn_ends_sooner_and_still_eases() {
        let brisk = rates_as(TurnTo {
            heading: 1.6,
            brisk: true,
        });
        let at_ease = rates(1.6);
        assert!(brisk.len() * 3 < at_ease.len() * 2, "{brisk:?}");
        let peak = brisk.iter().copied().fold(0.0, f32::max);
        let at = brisk.iter().position(|&rate| rate == peak).unwrap();
        assert!(brisk[at..].windows(2).all(|w| w[0] >= w[1]), "{brisk:?}");
        assert!(peak <= TURN_RATE, "{peak}");
    }
}
