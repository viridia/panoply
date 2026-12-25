use bevy::prelude::*;
use panoply_actors::{ActorIntent, ActorMotion, CircleStand, Pace, RouteTo};

use crate::{
    approach::{at_door, ApproachUrgency},
    destination::floor_distance,
    BodyAction, Goal, GoalContext, GoalEval, GoalOutcome,
};

/// How near its stand an actor stops, in m: less than the stand is inside its reach
/// (`REACH_SLACK`), or it would stop short of reaching the player.
const ARRIVE: f32 = 0.2;

/// How far its stand moves from where it settled, or from where its route leads, before the actor
/// goes again, in m.
const SHIFT: f32 = 0.5;

/// The longest the goal goes between looks at the stand, in seconds.
const LOOK_INTERVAL: f64 = 0.2;

/// How far ahead of the stand of an actor following a retreating player his route leads, in seconds
/// of the player's walking: farther than they go between two routes, `SHIFT` and a look, at a walk.
const FOLLOW_LEAD: f32 = 1.0;

/// How fast a player must go to be retreating, in m/s, and the cosine of how far off straight away
/// from the actor.
const RETREAT_SPEED: f32 = 0.5;
const RETREAT_COS: f32 = 0.5;

/// Go to the actor's stand in the fight ([`CircleStand`]), which the circle sets for each foe with
/// threat, and follow it as it moves: by a route, and another once the stand has gone `SHIFT` from
/// where it leads, though not while at a door. While the player retreats it does not stop there, but
/// keeps up with them. Satisfied once there, or once a route has taken the actor as near as it can,
/// and from then on until the stand moves `SHIFT` away or the player is out of an engaged actor's
/// reach ([`CircleStand::must_close`]); checked first at every evaluation, so a Contingent returns
/// to it. While the actor has no stand, it stops and waits.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(ManeuverState, GoalEval = GoalEval::of::<Maneuver>())]
pub struct Maneuver;

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct ManeuverState {
    /// Where the route it last asked for goes.
    pub goal: Option<Vec3>,
    /// Where the stand was when it got there.
    pub settled: Option<Vec3>,
    /// It was following a player on the move as of its last look.
    pub following: bool,
}

impl Goal for Maneuver {
    type State = ManeuverState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(mut state) = cx.world.get::<ManeuverState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let outcome = advance(cx, &mut state);
        if let Some(mut stored) = cx.world.get_mut::<ManeuverState>(node) {
            *stored = state;
        }
        outcome
    }
}

/// How near its stand an actor that runs slows to a trot, in m: well inside where it began to run,
/// or after a player who jogs, faster than a trot, it would go back and forth between the two.
const RUN_UNTIL: f32 = 2.5;

/// The pace of an actor with `left` m to go to its stand, whose speed is `speed` now: as an
/// [`Approach`](crate::Approach)'s, but holding each pace long enough for its gait to fade in. So
/// one who trots does so until he arrives: a walk this close to the stand would be over too soon.
fn closing_pace(left: f32, speed: f32) -> Pace {
    if speed >= Pace::Run.speed() && left > RUN_UNTIL {
        return Pace::Run;
    }
    match ApproachUrgency::Prompt.pace(left, speed) {
        Pace::Walk if speed >= Pace::Trot.speed() => Pace::Trot,
        pace => pace,
    }
}

fn advance(cx: &mut GoalContext, state: &mut ManeuverState) -> GoalOutcome {
    let wake = cx.now() + LOOK_INTERVAL;
    cx.wake_at(wake);
    let actor = cx.actor;
    let stand = cx.world.get::<CircleStand>(actor).copied();
    let position = cx
        .world
        .get::<ActorMotion>(actor)
        .map(|motion| motion.position);
    let (Some(stand), Some(position)) = (stand, position) else {
        state.settled = None;
        if let Some(goal) = state.goal.take() {
            let mut body = cx.world.entity_mut(actor);
            if body
                .get::<RouteTo>()
                .is_some_and(|route| route.goal == goal)
            {
                // Only the route: a swing begun as the fight ended plays on.
                body.remove::<RouteTo>();
                if let Some(mut intent) = body.get_mut::<ActorIntent>() {
                    intent.speed = 0.0;
                }
            }
        }
        return GoalOutcome::Waiting;
    };
    let point = stand.point;
    if let Some(settled) = state.settled {
        if floor_distance(settled, point) <= SHIFT && !stand.must_close {
            return GoalOutcome::Satisfied;
        }
        state.settled = None;
    }
    // Its own route, not one a later step of a `Contingent` asked for.
    let own_route = cx
        .world
        .get::<RouteTo>(actor)
        .filter(|route| state.goal == Some(route.goal))
        .map(|route| route.speed);
    let left = floor_distance(position, point);
    if let Some(retreat) = retreat(&stand) {
        state.following = true;
        // Where the stand will be, so that he does not come to the end of his route and stop.
        let ahead = point + retreat * FOLLOW_LEAD;
        let behind = (point - position).dot(retreat.normalize());
        let speed = if behind <= ARRIVE {
            retreat.length()
        } else {
            closing_pace(left, own_route.unwrap_or(0.0)).speed()
        };
        return go(cx, state, &stand, ahead, own_route, speed);
    }
    // Following until the player stopped, he may be a little off his stand, and rests there.
    let followed = std::mem::take(&mut state.following);
    let near_enough = if followed && !stand.must_close {
        SHIFT
    } else {
        ARRIVE
    };
    // A route that ended short of a stand that has not moved went as near as it could.
    let ended_near = own_route.is_none()
        && state
            .goal
            .is_some_and(|goal| floor_distance(goal, point) <= SHIFT);
    if left <= near_enough || ended_near {
        if own_route.is_some() {
            BodyAction::stop(&mut cx.world.entity_mut(actor));
        }
        state.goal = None;
        state.settled = Some(point);
        return GoalOutcome::Satisfied;
    }

    let pace = closing_pace(left, own_route.unwrap_or(0.0)).speed();
    go(cx, state, &stand, point, own_route, pace)
}

/// The player's velocity across the ground, if they are moving away from the actor who has
/// `stand`, whose facing there is toward them.
fn retreat(stand: &CircleStand) -> Option<Vec3> {
    let velocity = stand.player_velocity.with_y(0.0);
    let speed = velocity.length();
    let away = Quat::from_rotation_y(stand.facing()) * Vec3::Z;
    (speed > RETREAT_SPEED && velocity.dot(away) > speed * RETREAT_COS).then_some(velocity)
}

/// Goes to `point` at `pace`, on the route it has at `own_route`'s speed, if that leads near there,
/// or by another.
fn go(
    cx: &mut GoalContext,
    state: &mut ManeuverState,
    stand: &CircleStand,
    point: Vec3,
    own_route: Option<f32>,
    pace: f32,
) -> GoalOutcome {
    let actor = cx.actor;
    let reroute = match (own_route, state.goal) {
        (Some(_), Some(goal)) => floor_distance(goal, point) >= SHIFT && !at_door(cx.world, actor),
        _ => true,
    };
    if reroute {
        state.goal = Some(point);
        // Facing the player there, so that a short way back is backed up, not turned round for.
        return GoalOutcome::Act(BodyAction::RouteTo(RouteTo {
            end_facing: Some(stand.facing()),
            ..RouteTo::new(point, ARRIVE, pace)
        }));
    }
    if let Some(mut route) = cx.world.get_mut::<RouteTo>(actor) {
        if route.speed != pace {
            route.speed = pace;
        }
    }
    GoalOutcome::Waiting
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long a gait takes to fade in, in seconds: one kept for less never shows whole.
    const FADE: f32 = 0.3;

    /// The paces of an actor going to a stand `left` m off that moves away at `fleeing` m/s, and how
    /// long it keeps each, in seconds, until it arrives or 20 s have passed. It first looks again
    /// after `first_look` s.
    fn paces(mut left: f32, fleeing: f32, first_look: f32) -> Vec<(Pace, f32)> {
        const TICK: f32 = 1.0 / 64.0;
        let mut kept = vec![(closing_pace(left, 0.0), 0.0)];
        let mut look = first_look;
        for _ in 0..(20.0 / TICK) as u32 {
            let (pace, secs) = kept.last_mut().unwrap();
            *secs += TICK;
            left += (fleeing - pace.speed()) * TICK;
            look -= TICK;
            if left <= ARRIVE {
                break;
            }
            if look <= 0.0 {
                look += LOOK_INTERVAL as f32;
                let next = closing_pace(left, pace.speed());
                if next != *pace {
                    kept.push((next, 0.0));
                }
            }
        }
        kept
    }

    /// Whenever it happens to look, from a foe's first notice of the player or from farther.
    #[test]
    fn an_actor_keeps_each_pace_long_enough_to_show() {
        for look in 1..=10 {
            let first_look = look as f32 * 0.02;
            for left in [1.5, 2.2, 3.0, 4.5, 6.0, 9.0] {
                let kept = paces(left, 0.0, first_look);
                assert!(
                    kept.iter().all(|&(_, secs)| secs >= FADE),
                    "arriving from {left} m: {kept:?}"
                );
            }
        }
    }

    /// After a player who jogs away, faster than a trot and slower than a run.
    #[test]
    fn a_chase_does_not_flicker_between_trot_and_run() {
        for look in 1..=10 {
            let kept = paces(3.0, Pace::Jog.speed(), look as f32 * 0.02);
            // The last is cut off by the end.
            let (_, whole) = kept.split_last().unwrap();
            assert!(
                !whole.is_empty() && whole.iter().all(|&(_, secs)| secs >= 2.0 * FADE),
                "{kept:?}"
            );
        }
    }
}
