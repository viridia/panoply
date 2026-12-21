use bevy::prelude::*;
use panoply_actors::{Actor, ActorIntent, ActorMotion, DoorWork, Pace, RouteSteps, RouteTo};
use panoply_saga::{Formula, Required, SagaHost};

use crate::{
    destination::floor_distance, package::node_label, BodyAction, Goal, GoalContext, GoalEval,
    GoalOutcome,
};

/// How far inside its range an actor goes before it stops, in m, so that the target's next small
/// step does not put it out of range again.
const RANGE_SLACK: f32 = 0.25;

/// How far the target goes from where the route leads before the actor takes another, in m.
const REROUTE_DISTANCE: f32 = 1.0;

/// How far short of its route's reach an actor may stop and still have followed it to its end,
/// and how far the target must have gone from there for another route to be worth taking, in m.
const ROUTE_TOLERANCE: f32 = 0.1;

/// The longest the goal goes between looks at its target, in seconds.
const LOOK_INTERVAL: f64 = 0.2;

/// How far beyond its range an actor trots, and runs, if its approach is prompt, in m.
const TROT_BEYOND: f32 = 1.0;
const RUN_BEYOND: f32 = 4.0;

/// How far inside those distances it slows again, in m, so that one keeping up with its target
/// does not go back and forth between two gaits.
const PACE_SLACK: f32 = 0.5;

/// How an [`Approach`] chooses its pace.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[reflect(Default)]
pub enum ApproachUrgency {
    /// A walk.
    Leisurely,
    /// A run from far off, a trot from nearer, and a walk for the last of the way.
    #[default]
    Prompt,
    /// A run.
    Chasing,
}

impl ApproachUrgency {
    /// The pace of an actor with `left` m to go to its range, whose speed is `speed` now.
    pub(crate) fn pace(self, left: f32, speed: f32) -> Pace {
        let beyond = |distance: f32, pace: Pace| {
            let slack = if speed >= pace.speed() {
                PACE_SLACK
            } else {
                0.0
            };
            left > distance - slack
        };
        match self {
            Self::Leisurely => Pace::Walk,
            Self::Chasing => Pace::Run,
            Self::Prompt if beyond(RUN_BEYOND, Pace::Run) => Pace::Run,
            Self::Prompt if beyond(TROT_BEYOND, Pace::Trot) => Pace::Trot,
            Self::Prompt => Pace::Walk,
        }
    }
}

/// Go to within `range` of `target`, an entity a formula names, as `player`, which may move: by a
/// route to where it is, and another each time it has gone `REROUTE_DISTANCE` from there.
/// Satisfied only within `range`: an actor on its way stops a little inside it, and holds until
/// the target is beyond it, so a Contingent returns to this once the target has moved off.
/// Failed if there is no target in the actor's realm, no route comes within `range`, or the actor
/// gives up on the way; then until reset, unless the target comes into range by itself.
#[derive(Component, Reflect, Debug, Clone)]
#[reflect(Component, Default)]
#[require(ApproachState, GoalEval = GoalEval::of::<Approach>())]
pub struct Approach {
    #[reflect(@Required)]
    pub target: Formula<Entity>,
    /// How near is near enough, in m.
    pub range: f32,
    pub urgency: ApproachUrgency,
}

impl Default for Approach {
    fn default() -> Self {
        Self {
            target: default(),
            // What an actor interacts from (R92).
            range: 1.5,
            urgency: default(),
        }
    }
}

impl Approach {
    /// How near the target the actor goes, in m.
    fn stop_distance(&self) -> f32 {
        (self.range - RANGE_SLACK).max(self.range / 2.0)
    }
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct ApproachState {
    /// Where the route it last asked for goes: where the target was. `None` in range.
    pub goal: Option<Vec3>,
    /// It has reported its target missing.
    pub reported: bool,
}

impl Goal for Approach {
    type State = ApproachState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(approach) = cx.world.get::<Approach>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let Some(mut state) = cx.world.get::<ApproachState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let outcome = advance(cx, node, &approach, &mut state);
        if let Some(mut stored) = cx.world.get_mut::<ApproachState>(node) {
            *stored = state;
        }
        outcome
    }
}

/// Evaluates `approach` on `node`, from `state`, which it updates.
fn advance(
    cx: &mut GoalContext,
    node: Entity,
    approach: &Approach,
    state: &mut ApproachState,
) -> GoalOutcome {
    let target = cx.world.get_resource::<SagaHost>().and_then(|host| {
        let target = approach
            .target
            .evaluate(cx.world, host.get(), cx.actor)
            .filter(|&target| same_realm(cx.world, cx.actor, target))?;
        Some((target, position_of(cx.world, target)?))
    });
    let Some((target, point)) = target else {
        if !state.reported {
            state.reported = true;
            warn!(
                "Approach {} has no target in its realm",
                node_label(cx.world, node)
            );
        }
        return GoalOutcome::Failed;
    };
    let actor = cx.actor;
    // Without its motion the actor's physics has not started, and it is nowhere yet.
    let Some(position) = cx
        .world
        .get::<ActorMotion>(actor)
        .map(|motion| motion.position)
    else {
        let wake = cx.now() + LOOK_INTERVAL;
        cx.wake_at(wake);
        return GoalOutcome::Waiting;
    };
    let distance = floor_distance(position, point);
    let stop = approach.stop_distance();
    // Its own route, not one a later step of a `Contingent` asked for.
    let own_route = cx
        .world
        .get::<RouteTo>(actor)
        .filter(|route| state.goal == Some(route.goal))
        .map(|route| route.speed);

    // On its way, it goes on to its stop; standing, anywhere in range will do.
    let near = if own_route.is_some() {
        stop
    } else {
        approach.range
    };
    if distance <= near {
        if own_route.is_some() {
            BodyAction::stop(&mut cx.world.entity_mut(actor));
        }
        state.goal = None;
        return GoalOutcome::Satisfied;
    }

    let pace = approach
        .urgency
        .pace(distance - approach.range, own_route.unwrap_or(0.0))
        .speed();
    let reroute = match state.goal {
        None => true,
        Some(goal) => {
            let moved = floor_distance(goal, point);
            if own_route.is_some() {
                moved >= REROUTE_DISTANCE && !at_door(cx.world, actor)
            } else {
                // The route ended. If the actor followed it to its end, the target went on
                // meanwhile; otherwise it gave up.
                let followed = floor_distance(position, goal) <= stop + ROUTE_TOLERANCE;
                if !followed || moved <= ROUTE_TOLERANCE {
                    return GoalOutcome::Failed;
                }
                true
            }
        }
    };

    // Soon enough to stop where it should, though both come on: the route leads to the target, not
    // to the edge of its range.
    let closing = pace + speed_of(cx.world, target);
    let arrival = f64::from((distance - stop) / closing);
    let wake = cx.now() + arrival.min(LOOK_INTERVAL);
    cx.wake_at(wake);

    if reroute {
        state.goal = Some(point);
        return GoalOutcome::Act(BodyAction::RouteTo(RouteTo {
            must_reach: true,
            ..RouteTo::new(point, stop, pace)
        }));
    }
    if let Some(mut route) = cx.world.get_mut::<RouteTo>(actor) {
        if route.speed != pace {
            route.speed = pace;
        }
    }
    GoalOutcome::Waiting
}

/// Whether `target` may be gone to by `actor`: not if it is an actor in another realm.
fn same_realm(world: &World, actor: Entity, target: Entity) -> bool {
    let realm = |entity| world.get::<Actor>(entity).map(|actor| actor.realm);
    match (realm(actor), realm(target)) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

/// Where `target` is: an actor by its motion, which is ahead of its transform.
fn position_of(world: &World, target: Entity) -> Option<Vec3> {
    match world.get::<ActorMotion>(target) {
        Some(motion) => Some(motion.position),
        None => world
            .get::<GlobalTransform>(target)
            .map(GlobalTransform::translation),
    }
}

/// How fast `target` is going, in m/s: 0 for anything but an actor.
fn speed_of(world: &World, target: Entity) -> f32 {
    world
        .get::<ActorIntent>(target)
        .map_or(0.0, |intent| intent.speed)
}

/// Whether `actor` is at a door on its route, or going through one it opened, where a new route
/// would leave the door half opened, or open behind it.
pub(crate) fn at_door(world: &World, actor: Entity) -> bool {
    world.get::<DoorWork>(actor).is_some()
        || world
            .get::<RouteSteps>(actor)
            .is_some_and(RouteSteps::passing_door)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_approach_slows_as_it_nears() {
        let pace = |left| ApproachUrgency::Prompt.pace(left, 0.0);
        assert_eq!(pace(5.0), Pace::Run);
        assert_eq!(pace(2.0), Pace::Trot);
        assert_eq!(pace(0.5), Pace::Walk);
    }

    #[test]
    fn a_pace_holds_a_little_inside_its_distance() {
        let pace = |left, now: Pace| ApproachUrgency::Prompt.pace(left, now.speed());
        assert_eq!(pace(3.8, Pace::Trot), Pace::Trot);
        assert_eq!(pace(3.8, Pace::Run), Pace::Run);
        assert_eq!(pace(3.4, Pace::Run), Pace::Trot);
        assert_eq!(pace(0.8, Pace::Walk), Pace::Walk);
        assert_eq!(pace(0.8, Pace::Trot), Pace::Trot);
        assert_eq!(pace(0.4, Pace::Trot), Pace::Walk);
    }

    #[test]
    fn urgency_sets_the_pace_at_any_distance() {
        for left in [0.1, 2.0, 20.0] {
            assert_eq!(ApproachUrgency::Leisurely.pace(left, 0.0), Pace::Walk);
            assert_eq!(ApproachUrgency::Chasing.pace(left, 0.0), Pace::Run);
        }
    }
}
