use bevy::prelude::*;
use panoply_actors::PlayClip;
use panoply_saga::Required;

use crate::{BodyAction, Goal, GoalContext, GoalEval, GoalOutcome};

/// Play `clip` once, or looped for `hold` seconds. Satisfied when it ends.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(PoseState, GoalEval = GoalEval::of::<Pose>())]
pub struct Pose {
    #[reflect(@Required)]
    pub clip: String,
    #[reflect(default)]
    pub hold: Option<f32>,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct PoseState {
    /// Its `PlayClip` has been asked for.
    pub started: bool,
    /// Its clip has ended: it stays satisfied, whatever plays later.
    pub done: bool,
}

impl Goal for Pose {
    type State = PoseState;

    fn evaluate(&self, state: &mut PoseState, cx: &mut GoalContext, _node: Entity) -> GoalOutcome {
        if state.done {
            GoalOutcome::Satisfied
        } else if !state.started {
            state.started = true;
            GoalOutcome::Act(BodyAction::PlayClip(PlayClip {
                clip: self.clip.clone(),
                hold: self.hold,
                ..default()
            }))
        } else if cx.world.get::<PlayClip>(cx.actor).is_some() {
            GoalOutcome::Waiting
        } else {
            state.done = true;
            GoalOutcome::Satisfied
        }
    }
}
