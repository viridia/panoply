use bevy::prelude::*;
use panoply_actors::{WieldedItem, Wielding};
use panoply_saga::Required;

use crate::{Goal, GoalContext, GoalEval, GoalOutcome};

/// Takes up `item`, an item exemplar's path, unless the actor holds it, putting away what that
/// hand held. It stays in hand until an `Unequip`, or an `Equip` into its hand, puts it away.
/// Satisfied once it has run, until it is reset, whatever the actor holds since, so an `Unequip`
/// after it does not send a `Contingent` back to it.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(EquipState, GoalEval = GoalEval::of::<Equip>())]
pub struct Equip {
    #[reflect(@Required)]
    pub item: String,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct EquipState {
    /// Whether it has run since it was last reset.
    pub done: bool,
}

impl Goal for Equip {
    type State = EquipState;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(item) = cx.world.get::<Equip>(node).map(|equip| equip.item.clone()) else {
            return GoalOutcome::Failed;
        };
        let Some(mut state) = cx.world.get_mut::<EquipState>(node) else {
            return GoalOutcome::Failed;
        };
        if std::mem::replace(&mut state.done, true) {
            return GoalOutcome::Satisfied;
        }
        let held = cx
            .world
            .get::<Wielding>(cx.actor)
            .into_iter()
            .flat_map(|wielding| wielding.iter())
            .filter_map(|held| cx.world.get::<WieldedItem>(held))
            .any(|held| held.item() == item);
        if !held {
            cx.world.spawn(WieldedItem::held_by(cx.actor, item));
        }
        GoalOutcome::Satisfied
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
        cx.world
            .entity_mut(cx.actor)
            .despawn_related::<Wielding>();
        GoalOutcome::Satisfied
    }
}
