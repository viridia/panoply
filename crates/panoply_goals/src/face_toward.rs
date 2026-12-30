use bevy::prelude::*;
use panoply_actors::{angle_between, faces, heading_toward, ActorMotion, TurnTo};
use panoply_saga::{Formula, Required, SagaHost};

use crate::{
    goal::MOTION_RETRY, package::node_label, BodyAction, Goal, GoalContext, GoalEval, GoalOutcome,
};

/// How far off its target, in radians, a satisfied `FaceToward` may come before it no longer
/// holds, so a Contingent going back to it does not turn for every step the target takes.
const SLACK: f32 = 0.3;

/// Turn in place to face `target`, an entity a formula names, as `player`. Satisfied once the
/// actor faces it, and from then on until it is `SLACK` off; checked first at every evaluation, so
/// a Contingent returns to it once the target has moved. A turn that ends short of a target that
/// moved meanwhile is followed by another. Failed only when there is no target to face. `brisk`
/// turns promptly, as to one who speaks to the actor, rather than at ease (`TurnTo`).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(FaceTowardState, GoalEval = GoalEval::of::<FaceToward>())]
pub struct FaceToward {
    #[reflect(@Required)]
    pub target: Formula<Entity>,
    pub brisk: bool,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct FaceTowardState {
    /// It has faced its target, and holds until the target is `SLACK` off.
    pub faced: bool,
    /// It has reported its target missing.
    pub reported: bool,
}

impl Goal for FaceToward {
    type State = FaceTowardState;

    fn evaluate(
        &self,
        state: &mut FaceTowardState,
        cx: &mut GoalContext,
        node: Entity,
    ) -> GoalOutcome {
        // Without its motion the actor's physics has not started, and it faces nowhere yet.
        let Some((position, facing)) = cx
            .world
            .get::<ActorMotion>(cx.actor)
            .map(|motion| (motion.position, motion.facing))
        else {
            return cx.wait_for(MOTION_RETRY);
        };
        let target = cx.world.get_resource::<SagaHost>().and_then(|host| {
            let target = self.target.evaluate(cx.world, host.get(), cx.actor)?;
            cx.world.get::<GlobalTransform>(target)
        });
        let Some(point) = target.map(GlobalTransform::translation) else {
            if !state.reported {
                state.reported = true;
                warn!(
                    "FaceToward {} has no target to face",
                    node_label(cx.world, node)
                );
            }
            return GoalOutcome::Failed;
        };
        let heading = heading_toward(position, point);
        let off = angle_between(facing, heading).abs();
        state.faced = faces(facing, heading) || (state.faced && off <= SLACK);
        if state.faced {
            return GoalOutcome::Satisfied;
        }
        let turning = cx
            .world
            .get::<TurnTo>(cx.actor)
            .is_some_and(|turn| faces(turn.heading, heading));
        if turning {
            GoalOutcome::Waiting
        } else {
            // First, or again for a target that moved on while it turned or since it faced it.
            GoalOutcome::Act(BodyAction::TurnTo(TurnTo {
                heading,
                brisk: self.brisk,
            }))
        }
    }
}
