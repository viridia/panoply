use bevy::prelude::*;
use panoply_saga::Required;

use crate::{Goal, GoalContext, GoalEval, GoalLane, GoalOutcome};

/// Does nothing for `delay` seconds, asking to be evaluated again when they are up (R49).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(WaitState, GoalEval = GoalEval::of::<Wait>())]
pub struct Wait {
    #[reflect(@Required)]
    pub delay: f32,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct WaitState {
    /// When it began waiting.
    pub started: Option<f64>,
}

impl Goal for Wait {
    type State = WaitState;
    const LANE: GoalLane = GoalLane::Derived;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(delay) = cx.world.get::<Wait>(node).map(|wait| wait.delay) else {
            return GoalOutcome::Failed;
        };
        let now = cx.now();
        let Some(mut state) = cx.world.get_mut::<WaitState>(node) else {
            return GoalOutcome::Failed;
        };
        let end = *state.started.get_or_insert(now) + f64::from(delay);
        if now >= end {
            GoalOutcome::Satisfied
        } else {
            cx.wake_at(end);
            GoalOutcome::Waiting
        }
    }
}
