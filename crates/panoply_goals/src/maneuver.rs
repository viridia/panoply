use bevy::prelude::*;
use panoply_actors::{ActorIntent, ActorMotion, CircleStand, RouteTo};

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

/// Go to the actor's stand in the fight ([`CircleStand`]), which the circle sets for each foe with
/// threat, and follow it as it moves: by a route, and another once the stand has gone `SHIFT` from
/// where it leads, though not while at a door. Satisfied once there, or once a route has taken the
/// actor as near as it can, and from then on until the stand moves `SHIFT` away or the player is
/// out of an engaged actor's reach ([`CircleStand::must_close`]); checked first at
/// every evaluation, so a Contingent returns to it. While the actor has no stand, it stops and waits.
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
    let there = floor_distance(position, point) <= ARRIVE;
    // A route that ended short of a stand that has not moved went as near as it could.
    let ended_near = own_route.is_none()
        && state
            .goal
            .is_some_and(|goal| floor_distance(goal, point) <= SHIFT);
    if there || ended_near {
        if own_route.is_some() {
            BodyAction::stop(&mut cx.world.entity_mut(actor));
        }
        state.goal = None;
        state.settled = Some(point);
        return GoalOutcome::Satisfied;
    }

    let left = floor_distance(position, point);
    let pace = ApproachUrgency::Prompt
        .pace(left, own_route.unwrap_or(0.0))
        .speed();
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
