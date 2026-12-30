use bevy::prelude::*;

use crate::{goal::subgoals, Goal, GoalContext, GoalEval, GoalLane, GoalOutcome};

/// Its children in order, each a prerequisite of the next (R51): the steps before the one being
/// pursued are checked again at every evaluation, and a step that no longer holds is returned to,
/// it and the steps after it reset and the actor's action stopped. A step that fails fails the
/// Contingent; one skipped is passed over.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(ContingentState, GoalEval = GoalEval::of::<Contingent>())]
pub struct Contingent;

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct ContingentState {
    /// The step being pursued; those before it held when last checked.
    pub index: usize,
}

fn holds(outcome: &GoalOutcome) -> bool {
    matches!(outcome, GoalOutcome::Satisfied | GoalOutcome::Skipped)
}

impl Goal for Contingent {
    type State = ContingentState;
    const LANE: GoalLane = GoalLane::Derived;

    fn evaluate(
        &self,
        state: &mut ContingentState,
        cx: &mut GoalContext,
        node: Entity,
    ) -> GoalOutcome {
        let children = subgoals(cx.world, node);
        for (index, &child) in children.iter().enumerate() {
            let mut outcome = cx.evaluate(child);
            if index < state.index && !holds(&outcome) {
                debug!("Contingent {node} goes back to its step {index}, which no longer holds");
                cx.stop_body();
                for &step in &children[index..] {
                    cx.reset(step);
                }
                state.index = index;
                outcome = cx.evaluate(child);
            }
            if !holds(&outcome) {
                state.index = index;
                return outcome;
            }
            state.index = state.index.max(index + 1);
        }
        GoalOutcome::Satisfied
    }
}
