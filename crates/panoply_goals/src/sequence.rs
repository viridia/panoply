use bevy::prelude::*;

use crate::{
    goal::subgoals, package::node_label, Goal, GoalContext, GoalEval, GoalLane, GoalOutcome,
};

/// Each child once, in order, never back (R51); with `looping`, from the first again once the last
/// is satisfied, the children reset. A child that fails fails the sequence; one skipped is passed
/// over.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(SequenceState, GoalEval = GoalEval::of::<Sequence>())]
pub struct Sequence {
    pub looping: bool,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct SequenceState {
    /// The child being pursued.
    pub index: usize,
}

impl Goal for Sequence {
    type State = SequenceState;
    const LANE: GoalLane = GoalLane::Derived;

    fn evaluate(
        &self,
        state: &mut SequenceState,
        cx: &mut GoalContext,
        node: Entity,
    ) -> GoalOutcome {
        let children = subgoals(cx.world, node);
        let mut wrapped = false;
        loop {
            let Some(&child) = children.get(state.index) else {
                if !self.looping {
                    return GoalOutcome::Satisfied;
                }
                // A second pass in one evaluation would be a third, and so on: nothing in the
                // loop waits or acts. A wake asked for, by a goal cooling down, ends the wait.
                if wrapped {
                    if !cx.wake_pending() {
                        warn!(
                            "Looping sequence {} passed through its goals without acting",
                            node_label(cx.world, node)
                        );
                    }
                    return GoalOutcome::Waiting;
                }
                wrapped = true;
                for &child in &children {
                    cx.reset(child);
                }
                state.index = 0;
                continue;
            };
            match cx.evaluate(child) {
                GoalOutcome::Satisfied | GoalOutcome::Skipped => state.index += 1,
                outcome => return outcome,
            }
        }
    }
}
