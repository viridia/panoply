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

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let children = subgoals(cx.world, node);
        let pursued = |cx: &GoalContext| {
            cx.world
                .get::<ContingentState>(node)
                .map_or(0, |state| state.index)
        };
        let set_pursued = |cx: &mut GoalContext, index| {
            if let Some(mut state) = cx.world.get_mut::<ContingentState>(node) {
                state.index = index;
            }
        };
        for (index, &child) in children.iter().enumerate() {
            let mut outcome = cx.evaluate(child);
            if index < pursued(cx) && !holds(&outcome) {
                debug!("Contingent {node} goes back to its step {index}, which no longer holds");
                cx.stop_body();
                for &step in &children[index..] {
                    cx.reset(step);
                }
                set_pursued(cx, index);
                outcome = cx.evaluate(child);
            }
            if !holds(&outcome) {
                set_pursued(cx, index);
                return outcome;
            }
            let next = (index + 1).max(pursued(cx));
            set_pursued(cx, next);
        }
        GoalOutcome::Satisfied
    }
}
