use bevy::prelude::*;
use panoply_actors::{ActorMotion, Pace, RouteTo};

use crate::{destination::Destination, BodyAction, Goal, GoalContext, GoalEval, GoalOutcome};

/// A place for a goal to go to or face.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub enum GoalTarget {
    Point(Vec3),
}

impl Default for GoalTarget {
    fn default() -> Self {
        Self::Point(Vec3::ZERO)
    }
}

/// Go to `to` at `pace`, by a route. Satisfied on arrival, which is checked before anything else
/// at every evaluation; failed if no route reaches it, or the actor gives up on the way.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(TravelState, GoalEval = GoalEval::of::<Travel>())]
pub struct Travel {
    pub to: GoalTarget,
    #[reflect(default)]
    pub pace: Pace,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct TravelState {
    /// Its `RouteTo` has been asked for.
    pub started: bool,
}

impl Goal for Travel {
    type State = TravelState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(travel) = cx.world.get::<Travel>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        let GoalTarget::Point(point) = travel.to;
        let destination = Destination::at(point);
        // Without its motion the actor's physics has not started, and it is nowhere yet.
        let arrived = cx
            .world
            .get::<ActorMotion>(cx.actor)
            .is_some_and(|motion| destination.reached_from(motion.position));
        // Its own route, not one a later step of a `Contingent` asked for.
        let routing = cx
            .world
            .get::<RouteTo>(cx.actor)
            .is_some_and(|route| route.goal == destination.point);
        if arrived {
            // Near enough before the route's end: what is left of it is not this goal's.
            if routing {
                BodyAction::stop(&mut cx.world.entity_mut(cx.actor));
            }
            return GoalOutcome::Satisfied;
        }
        let Some(mut state) = cx.world.get_mut::<TravelState>(node) else {
            return GoalOutcome::Failed;
        };
        if !state.started {
            state.started = true;
            GoalOutcome::Act(BodyAction::RouteTo(RouteTo {
                must_reach: true,
                ..RouteTo::new(
                    destination.point,
                    destination.distance,
                    travel.pace.speed(),
                )
            }))
        } else if routing {
            GoalOutcome::Waiting
        } else {
            GoalOutcome::Failed
        }
    }
}
