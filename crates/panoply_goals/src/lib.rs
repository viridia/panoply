//! Actors' goals ([behavior.md](../../../docs/behavior.md)): trees of goal entities, rooted at an
//! actor, that choose its body actions. A tree is evaluated when the actor's action finishes or
//! fails, or at a wake a goal asked for, never every tick (R49), and only in play. The trees are
//! declared in SAGA, by behavior packages.

use bevy::prelude::*;
use panoply_core::{GameMode, GameScreen, ResetWorld};
use panoply_saga::{ReactionPass, SagaHostBuilder};

mod approach;
mod contingent;
mod destination;
mod equip;
mod face_toward;
mod goal;
mod inspect;
mod look_at;
mod maneuver;
mod marker;
mod node_fields;
mod package;
mod park;
mod patrol;
mod pose;
mod random;
mod repeat;
mod sequence;
mod travel;
mod wait;
mod wander;

pub use approach::{Approach, ApproachState, ApproachUrgency};
pub use contingent::{Contingent, ContingentState};
pub use equip::{Equip, EquipState, Unequip, UnequipState};
pub use face_toward::{FaceToward, FaceTowardState};
pub use goal::{
    ActiveGoal, ActiveVoice, BodyAction, Goal, GoalClock, GoalContext, GoalEval, GoalLane, GoalOf,
    GoalOutcome, GoalWake, Goals, SubgoalOf, Subgoals, VoiceQuiet,
};
pub use inspect::dump_trees;
pub use look_at::{LookAt, LookAtState};
pub use maneuver::{Maneuver, ManeuverState};
pub use node_fields::{
    GoalCooldown, GoalCooldownEnded, GoalCooldownState, GoalPriority, GoalTimeout,
    GoalTimeoutState, GoalWhen, GoalWhenState,
};
pub use package::{add_goals, GoalPackage, GoalSource};
pub use park::{Park, ParkState};
pub use patrol::{Patrol, PatrolState};
pub use pose::{Pose, PoseState};
pub use random::{GoalRng, GoalWeight, Random, RandomLastPick, RandomState};
pub use repeat::{Repeat, RepeatState};
pub use sequence::{Sequence, SequenceState};
pub use travel::{GoalTarget, Travel, TravelState};
pub use wait::{Wait, WaitState};
pub use wander::{Wander, WanderState};

pub struct PanoplyGoalsPlugin;

impl Plugin for PanoplyGoalsPlugin {
    fn build(&self, app: &mut App) {
        match app.world_mut().get_resource_mut::<SagaHostBuilder>() {
            Some(mut host) => add_goals(&mut host.0),
            None => error!("PanoplyGoalsPlugin needs SagaPlugin added before it"),
        }
        app.register_type::<GoalOf>()
            .register_type::<Goals>()
            .register_type::<SubgoalOf>()
            .register_type::<Subgoals>()
            .register_type::<GoalWake>()
            .register_type::<ActiveGoal>()
            .register_type::<ActiveVoice>()
            .register_type::<VoiceQuiet>()
            .register_type::<GoalLane>()
            .register_type::<GoalPriority>()
            .register_type::<GoalWhenState>()
            .register_type::<Approach>()
            .register_type::<ApproachState>()
            .register_type::<FaceToward>()
            .register_type::<FaceTowardState>()
            .register_type::<GoalTimeout>()
            .register_type::<GoalTimeoutState>()
            .register_type::<GoalCooldown>()
            .register_type::<GoalCooldownState>()
            .register_type::<GoalCooldownEnded>()
            .register_type::<GoalPackage>()
            .register_type::<GoalSource>()
            .register_type::<Contingent>()
            .register_type::<ContingentState>()
            .register_type::<LookAt>()
            .register_type::<LookAtState>()
            .register_type::<Maneuver>()
            .register_type::<ManeuverState>()
            .register_type::<Park>()
            .register_type::<ParkState>()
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
            .register_type::<Wander>()
            .register_type::<WanderState>()
            .register_type::<Unequip>()
            .register_type::<UnequipState>()
            .register_type::<Equip>()
            .register_type::<EquipState>()
            .register_type::<GoalClock>()
            .init_resource::<GoalRng>()
            .init_resource::<GoalClock>()
            .add_systems(OnEnter(GameMode::Play), goal::start_goals)
            .add_systems(OnExit(GameMode::Play), goal::stop_goals)
            .add_systems(Startup, inspect::register)
            // Held while a screen is open; in editing, goals do not run.
            .add_systems(
                Update,
                (goal::tick_goal_clock, goal::wake_goals)
                    .chain()
                    .run_if(in_state(GameScreen::None)),
            )
            // Once the reaction pass has brought each `when` up to date.
            .add_systems(
                ReactionPass,
                goal::wake_on_when.after(panoply_saga::reactive::run_reactions),
            )
            // Every deadline is an actor's or its goals', which the reset replaces.
            .add_observer(|_: On<ResetWorld>, mut clock: ResMut<GoalClock>| {
                *clock = GoalClock::default();
            })
            .add_observer(goal::evaluate_new_tree)
            .add_observer(goal::evaluate_on_finished)
            .add_observer(goal::evaluate_on_failed)
            .add_observer(goal::wake_on_damage)
            .add_observer(package::attach_package)
            .add_observer(package::detach_package);
    }
}

#[cfg(test)]
mod tests;
