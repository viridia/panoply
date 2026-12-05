use bevy::prelude::*;
use panoply_actors::{WieldedItem, Wielding};
use panoply_saga::Required;

use crate::{goal::subgoals, package::node_label, Goal, GoalContext, GoalEval, GoalOutcome};

/// Holds `item`, an item exemplar's path, while its child runs, and puts it away however the child
/// ends, or as the Wield is reset or cut short: a scoped goal. The child's outcome is its own.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(WieldState, GoalEval = GoalEval::of::<Wield>())]
pub struct Wield {
    #[reflect(@Required)]
    pub item: String,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct WieldState {
    /// The `WieldedItem` it holds, while its child runs.
    pub held: Option<Entity>,
}

impl Goal for Wield {
    type State = WieldState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(item) = cx.world.get::<Wield>(node).map(|wield| wield.item.clone()) else {
            return GoalOutcome::Failed;
        };
        let Some(&child) = subgoals(cx.world, node).first() else {
            warn!(
                "Wield {} has nothing to do holding [{item}]",
                node_label(cx.world, node)
            );
            return GoalOutcome::Failed;
        };
        let outcome = cx.evaluate(child);
        match outcome {
            GoalOutcome::Waiting | GoalOutcome::Act(_) => take_up(cx, node, item),
            GoalOutcome::Satisfied | GoalOutcome::Failed | GoalOutcome::Skipped => {
                Self::exit(cx.world, node);
            }
        }
        outcome
    }

    fn exit(world: &mut World, node: Entity) {
        let held = world
            .get_mut::<WieldState>(node)
            .and_then(|mut state| state.held.take());
        if let Some(Ok(item)) = held.map(|held| world.get_entity_mut(held)) {
            item.despawn();
        }
    }
}

/// Spawns the item the Wield on `node` holds, unless it holds it already.
fn take_up(cx: &mut GoalContext, node: Entity, item: String) {
    let held = cx
        .world
        .get::<WieldState>(node)
        .and_then(|state| state.held);
    // Its item may have been put away under it, by an `Unequip`.
    if held.is_some_and(|held| cx.world.get_entity(held).is_ok()) {
        return;
    }
    let held = cx.world.spawn(WieldedItem::held_by(cx.actor, item)).id();
    if let Some(mut state) = cx.world.get_mut::<WieldState>(node) {
        state.held = Some(held);
    }
}

/// Puts away whatever the actor holds, at once. Satisfied then.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(UnequipState, GoalEval = GoalEval::of::<Unequip>())]
pub struct Unequip;

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct UnequipState;

impl Goal for Unequip {
    type State = UnequipState;

    fn evaluate(cx: &mut GoalContext, _node: Entity) -> GoalOutcome {
        let held: Vec<Entity> = cx
            .world
            .get::<Wielding>(cx.actor)
            .map(|wielding| wielding.iter().collect())
            .unwrap_or_default();
        for item in held {
            cx.world.despawn(item);
        }
        GoalOutcome::Satisfied
    }
}
