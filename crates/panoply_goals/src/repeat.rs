use bevy::prelude::*;

use crate::{
    goal::subgoals, package::node_label, Goal, GoalContext, GoalEval, GoalLane, GoalOutcome,
};

/// Its child `count` times, or forever without one, the child reset between passes (R51). A
/// failure fails it, and a skip skips it.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(RepeatState, GoalEval = GoalEval::of::<Repeat>())]
pub struct Repeat {
    #[reflect(default)]
    pub count: Option<u32>,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct RepeatState {
    /// The passes satisfied so far.
    pub done: u32,
}

impl Goal for Repeat {
    type State = RepeatState;
    const LANE: GoalLane = GoalLane::Derived;

    fn evaluate(&self, state: &mut RepeatState, cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(&child) = subgoals(cx.world, node).first() else {
            warn!(
                "Repeat {} has nothing to repeat",
                node_label(cx.world, node)
            );
            return GoalOutcome::Failed;
        };
        let mut restarted = false;
        loop {
            if self.count.is_some_and(|count| state.done >= count) {
                return GoalOutcome::Satisfied;
            }
            match cx.evaluate(child) {
                GoalOutcome::Satisfied => {}
                outcome => return outcome,
            }
            state.done += 1;
            // Counted, the passes end; forever, a second pass that did nothing would be a third. A
            // wake asked for, by a goal cooling down, ends the wait.
            if restarted && self.count.is_none() {
                if !cx.wake_pending() {
                    warn!(
                        "Repeat {} passed through its goal without acting",
                        node_label(cx.world, node)
                    );
                }
                return GoalOutcome::Waiting;
            }
            restarted = true;
            cx.reset(child);
        }
    }
}
