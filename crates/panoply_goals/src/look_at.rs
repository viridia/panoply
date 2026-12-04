use bevy::prelude::*;
use panoply_actors::{faces, heading_toward, ActorMotion, TurnTo};
use panoply_saga::Required;

use crate::{BodyAction, Goal, GoalContext, GoalEval, GoalOutcome, GoalTarget};

/// Turn in place to face `target`. Satisfied while the actor faces it, which is checked before
/// anything else at every evaluation; failed if its turn ends without facing it.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(LookAtState, GoalEval = GoalEval::of::<LookAt>())]
pub struct LookAt {
    #[reflect(@Required)]
    pub target: GoalTarget,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct LookAtState {
    /// Its `TurnTo` has been asked for.
    pub started: bool,
}

impl Goal for LookAt {
    type State = LookAtState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(look) = cx.world.get::<LookAt>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        // Without its motion the actor's physics has not started, and it faces nowhere yet.
        let Some(motion) = cx.world.get::<ActorMotion>(cx.actor) else {
            return GoalOutcome::Waiting;
        };
        let GoalTarget::Point(point) = look.target;
        let heading = heading_toward(motion.position, point);
        if faces(motion.facing, heading) {
            return GoalOutcome::Satisfied;
        }
        let turning = cx
            .world
            .get::<TurnTo>(cx.actor)
            .is_some_and(|turn| faces(turn.heading, heading));
        let Some(mut state) = cx.world.get_mut::<LookAtState>(node) else {
            return GoalOutcome::Failed;
        };
        if !state.started {
            state.started = true;
            GoalOutcome::Act(BodyAction::TurnTo(TurnTo { heading }))
        } else if turning {
            GoalOutcome::Waiting
        } else {
            GoalOutcome::Failed
        }
    }
}
