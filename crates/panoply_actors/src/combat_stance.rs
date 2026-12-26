//! How actors stand while they fight (R38): on guard, armed or not, whenever nothing else moves
//! them.

// TODO(PAN125b): an `Idle` that reads combat takes this one's place.

use bevy::prelude::*;

use crate::{
    hit_reaction::shown_dead, ActorIdle, CombatMode, HealthState, PlayerActor, PlayerThreat,
    UnseenBlows,
};

/// Puts the player and each foe with threat toward them on guard while they are in combat, and has
/// them stand as usual once it is over. The dead lie as they fell, and one about to fall keeps the
/// stance he was struck in.
pub(crate) fn take_combat_stance(
    combat: Res<CombatMode>,
    mut commands: Commands,
    actors: Query<
        (
            Entity,
            Option<&ActorIdle>,
            Option<&HealthState>,
            Option<&UnseenBlows>,
            Has<PlayerActor>,
            Has<PlayerThreat>,
        ),
        Or<(With<PlayerActor>, With<PlayerThreat>, With<ActorIdle>)>,
    >,
) {
    for (entity, idle, health, unseen, player, threat) in &actors {
        let dead = health.is_some_and(HealthState::dead);
        if dead && !health.is_some_and(|health| shown_dead(health, unseen)) {
            continue;
        }
        let fights = combat.0 && (player || threat) && !dead;
        let stance = if !fights {
            ActorIdle::Stand
        } else {
            ActorIdle::CombatStance
        };
        if idle.copied().unwrap_or_default() != stance {
            commands.entity(entity).insert(stance);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_in_the_fight_stand_on_guard_until_it_ends() {
        let mut world = World::new();
        world.insert_resource(CombatMode(true));
        let player = world.spawn(PlayerActor).id();
        let foe = world.spawn(PlayerThreat).id();
        let dead = world
            .spawn((PlayerThreat, HealthState { current: 0.0 }))
            .id();
        let bystander = world.spawn(HealthState { current: 1.0 }).id();
        let idles = |world: &mut World| {
            world.run_system_cached(take_combat_stance).unwrap();
            [player, foe, dead, bystander]
                .map(|actor| world.get::<ActorIdle>(actor).copied().unwrap_or_default())
        };
        let (stand, guard) = (ActorIdle::Stand, ActorIdle::CombatStance);
        assert_eq!(idles(&mut world), [guard, guard, stand, stand]);
        world.insert_resource(CombatMode(false));
        assert_eq!(idles(&mut world), [stand; 4]);
    }
}
