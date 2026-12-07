use bevy::prelude::*;
use panoply_actors::{faces, heading_toward, ActorMotion, TurnTo};
use panoply_saga::Required;

use crate::{
    marker::{await_marker, find_scenery},
    package::node_label,
    BodyAction, Goal, GoalContext, GoalEval, GoalOutcome, GoalTarget,
};

/// Turn in place to face `target`, a point or a fixture; a mark is no place to face. Satisfied
/// while the actor faces it, which is checked before anything else at every evaluation; failed if
/// its turn ends without facing it. `brisk` turns promptly rather than at ease (`TurnTo`).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(LookAtState, GoalEval = GoalEval::of::<LookAt>())]
pub struct LookAt {
    #[reflect(@Required)]
    pub target: GoalTarget,
    pub brisk: bool,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct LookAtState {
    /// Its `TurnTo` has been asked for.
    pub started: bool,
    /// It has reported its fixture missing.
    pub reported: bool,
}

impl Goal for LookAt {
    type State = LookAtState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(look) = cx.world.get::<LookAt>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        // Without its motion the actor's physics has not started, and it faces nowhere yet.
        let Some((position, facing)) = cx
            .world
            .get::<ActorMotion>(cx.actor)
            .map(|motion| (motion.position, motion.facing))
        else {
            return GoalOutcome::Waiting;
        };
        let point = match &look.target {
            GoalTarget::Point(point) => *point,
            GoalTarget::Scenery(label) => match find_scenery(cx.world, cx.actor, label) {
                Some(found) => found.position,
                None => {
                    let mut reported = cx
                        .world
                        .get::<LookAtState>(node)
                        .is_some_and(|state| state.reported);
                    let outcome = await_marker(cx, node, "fixture", label, &mut reported);
                    if let Some(mut state) = cx.world.get_mut::<LookAtState>(node) {
                        state.reported = reported;
                    }
                    return outcome;
                }
            },
            GoalTarget::Mark(..) => {
                warn!(
                    "LookAt {} faces a mark, which it cannot",
                    node_label(cx.world, node)
                );
                return GoalOutcome::Failed;
            }
        };
        let heading = heading_toward(position, point);
        if faces(facing, heading) {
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
            GoalOutcome::Act(BodyAction::TurnTo(TurnTo {
                heading,
                brisk: look.brisk,
            }))
        } else if turning {
            GoalOutcome::Waiting
        } else {
            GoalOutcome::Failed
        }
    }
}
