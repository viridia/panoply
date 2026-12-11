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

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(count) = cx.world.get::<Repeat>(node).map(|repeat| repeat.count) else {
            return GoalOutcome::Failed;
        };
        let Some(&child) = subgoals(cx.world, node).first() else {
            warn!(
                "Repeat {} has nothing to repeat",
                node_label(cx.world, node)
            );
            return GoalOutcome::Failed;
        };
        let mut restarted = false;
        loop {
            let done = cx
                .world
                .get::<RepeatState>(node)
                .map_or(0, |state| state.done);
            if count.is_some_and(|count| done >= count) {
                return GoalOutcome::Satisfied;
            }
            match cx.evaluate(child) {
                GoalOutcome::Satisfied => {}
                outcome => return outcome,
            }
            if let Some(mut state) = cx.world.get_mut::<RepeatState>(node) {
                state.done += 1;
            }
            // Counted, the passes end; forever, a second pass that did nothing would be a third.
            if restarted && count.is_none() {
                warn!(
                    "Repeat {} passed through its goal without acting",
                    node_label(cx.world, node)
                );
                return GoalOutcome::Waiting;
            }
            restarted = true;
            cx.reset(child);
        }
    }
}
