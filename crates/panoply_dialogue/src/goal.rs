//! `Conversation`, the scoped goal that holds an actor in conversation with the player.

use bevy::prelude::*;
use panoply_goals::{Goal, GoalContext, GoalEval, GoalLane, GoalOutcome, Subgoals};
use panoply_saga::SagaHost;

use crate::{end_conversation, open_conversation, OpenConversation};

/// Opens a conversation with its actor as the speaker, runs its child while it is open, as a
/// gesture, and is satisfied once it has closed. Ending however it ends, pre-empted among them,
/// it ends the conversation, so the actor never keeps the screen. Fails if the actor has nothing
/// to say, or another conversation is under way.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(ConversationState, GoalEval = GoalEval::of::<Conversation>())]
pub struct Conversation;

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct ConversationState {
    /// The speaker, once the conversation has opened.
    pub speaker: Option<Entity>,
}

fn open_with(world: &World, speaker: Entity) -> bool {
    world
        .get_resource::<OpenConversation>()
        .is_some_and(|open| open.speaker == speaker)
}

impl Goal for Conversation {
    type State = ConversationState;
    // Its gesture is its child's: the conversation itself needs neither lane.
    const LANE: GoalLane = GoalLane::Derived;
    const STANDS: bool = true;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let started = cx
            .world
            .get::<ConversationState>(node)
            .and_then(|state| state.speaker)
            .is_some();
        if !started {
            let Some(host) = cx.world.get_resource::<SagaHost>().cloned() else {
                return GoalOutcome::Failed;
            };
            if !open_conversation(cx.world, host.get(), cx.actor) {
                return GoalOutcome::Failed;
            }
            if let Some(mut state) = cx.world.get_mut::<ConversationState>(node) {
                state.speaker = Some(cx.actor);
            }
        } else if !open_with(cx.world, cx.actor) {
            return GoalOutcome::Satisfied;
        }
        let child = cx
            .world
            .get::<Subgoals>(node)
            .and_then(|children| children.iter().next());
        match child.map(|child| cx.evaluate(child)) {
            Some(outcome) if outcome.running() => outcome,
            _ => GoalOutcome::Waiting,
        }
    }

    fn exit(world: &mut World, node: Entity) {
        let speaker = world
            .get::<ConversationState>(node)
            .and_then(|state| state.speaker);
        if speaker.is_some_and(|speaker| open_with(world, speaker)) {
            end_conversation(world);
        }
    }
}
