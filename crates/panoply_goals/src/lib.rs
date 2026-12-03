//! Actors' goals ([behavior.md](../../../docs/behavior.md)): trees of goal entities, rooted at an
//! actor, that choose its body actions. A tree is evaluated when the actor's action finishes or
//! fails, or at a wake a goal asked for, never every tick (R49), and only in play.

use bevy::prelude::*;
use panoply_core::GameMode;

mod contingent;
mod destination;
mod goal;
mod instance_trees;
mod look_at;
mod node_fields;
mod patrol;
mod pose;
mod random;
mod repeat;
mod sequence;
mod travel;
mod wait;

pub use contingent::{Contingent, ContingentState};
pub use goal::{
    BodyAction, Goal, GoalContext, GoalEval, GoalOf, GoalOutcome, GoalWake, Goals, SubgoalOf,
    Subgoals,
};
pub use look_at::{LookAt, LookAtState};
pub use node_fields::{
    GoalCooldown, GoalCooldownEnded, GoalCooldownState, GoalTimeout, GoalTimeoutState,
};
pub use patrol::{Patrol, PatrolState};
pub use pose::{Pose, PoseState};
pub use random::{GoalRng, GoalWeight, Random, RandomLastPick, RandomState};
pub use repeat::{Repeat, RepeatState};
pub use sequence::{Sequence, SequenceState};
pub use travel::{GoalTarget, Travel, TravelState};
pub use wait::{Wait, WaitState};

pub struct PanoplyGoalsPlugin;

impl Plugin for PanoplyGoalsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<GoalOf>()
            .register_type::<Goals>()
            .register_type::<SubgoalOf>()
            .register_type::<Subgoals>()
            .register_type::<GoalWake>()
            .register_type::<GoalTimeout>()
            .register_type::<GoalTimeoutState>()
            .register_type::<GoalCooldown>()
            .register_type::<GoalCooldownState>()
            .register_type::<GoalCooldownEnded>()
            .register_type::<Contingent>()
            .register_type::<ContingentState>()
            .register_type::<LookAt>()
            .register_type::<LookAtState>()
            .register_type::<Patrol>()
            .register_type::<PatrolState>()
            .register_type::<Pose>()
            .register_type::<PoseState>()
            .register_type::<Random>()
            .register_type::<RandomState>()
            .register_type::<RandomLastPick>()
            .register_type::<GoalWeight>()
            .register_type::<Repeat>()
            .register_type::<RepeatState>()
            .register_type::<Sequence>()
            .register_type::<SequenceState>()
            .register_type::<Travel>()
            .register_type::<TravelState>()
            .register_type::<GoalTarget>()
            .register_type::<Wait>()
            .register_type::<WaitState>()
            .init_resource::<GoalRng>()
            .add_systems(OnEnter(GameMode::Play), goal::start_goals)
            .add_systems(OnExit(GameMode::Play), goal::stop_goals)
            .add_systems(Update, goal::wake_goals.run_if(in_state(GameMode::Play)))
            .add_observer(goal::evaluate_new_tree)
            .add_observer(goal::evaluate_on_finished)
            .add_observer(goal::evaluate_on_failed)
            .add_observer(instance_trees::spawn_instance_tree);
    }
}

#[cfg(test)]
mod tests;
