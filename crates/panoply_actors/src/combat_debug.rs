//! Switches that take the danger out of combat, for testing what foes stand in the way of. A
//! development aid, set in the entity inspector or by a plan: nothing in the game sets them.

use bevy::prelude::*;

use crate::{health::DamageCause, PlayerActor};

/// Which combat debug switches are on. Never saved, so that no later run is tuned with one on
/// unnoticed.
#[derive(Resource, Reflect, Debug, Default, Clone, Copy, PartialEq)]
#[reflect(Resource, Default)]
pub struct CombatDebug {
    /// The player loses no health, whatever the cause.
    pub player_unharmed: bool,
    /// No foe gains threat toward the player, and any there is clears.
    pub no_threat: bool,
    /// Any blow of the player's that does damage kills, whatever defends its target.
    pub blows_kill: bool,
}

/// What the switches make of `amount` damage to `target`, once its statuses have met it.
pub(crate) fn debug_damage(world: &World, target: Entity, cause: &DamageCause, amount: f32) -> f32 {
    let debug = world
        .get_resource::<CombatDebug>()
        .copied()
        .unwrap_or_default();
    let is_player = |actor| world.get::<PlayerActor>(actor).is_some();
    if debug.player_unharmed && is_player(target) {
        return 0.0;
    }
    match cause {
        DamageCause::Blow { striker, .. } if debug.blows_kill && is_player(*striker) => {
            f32::INFINITY
        }
        _ => amount,
    }
}

#[cfg(test)]
mod tests {
    use panoply_exemplar::SoundFile;

    use super::*;
    use crate::{
        combat_skill::BlowInterceptor, ActorStatus, AppliedStatus, BlowSwing, Damage, HealthState,
        StatusOf,
    };

    const FULL: f32 = 50.0;

    /// A world with `debug`'s switches, the player and a foe.
    fn world(debug: CombatDebug) -> (World, Entity, Entity) {
        let mut world = World::new();
        world.insert_resource(debug);
        let player = world
            .spawn((PlayerActor, HealthState { current: FULL }))
            .id();
        let foe = world.spawn(HealthState { current: FULL }).id();
        (world, player, foe)
    }

    /// The health `target` has left after 10 damage.
    fn health_after(world: &mut World, target: Entity, cause: DamageCause) -> f32 {
        Damage {
            target,
            amount: 10.0,
            cause,
        }
        .apply(world);
        world.get::<HealthState>(target).unwrap().current
    }

    fn blow(striker: Entity) -> DamageCause {
        DamageCause::Blow {
            striker,
            swing: BlowSwing::default(),
            skill_sound: SoundFile::default(),
        }
    }

    #[test]
    fn an_unharmed_player_loses_no_health_but_a_foe_does() {
        let (mut world, player, foe) = world(CombatDebug {
            player_unharmed: true,
            ..default()
        });
        assert_eq!(health_after(&mut world, player, blow(foe)), FULL);
        assert_eq!(health_after(&mut world, player, DamageCause::Script), FULL);
        assert_eq!(health_after(&mut world, foe, blow(player)), FULL - 10.0);
    }

    #[test]
    fn one_blow_of_the_players_kills_even_a_defended_foe() {
        let (mut world, player, foe) = world(CombatDebug {
            blows_kill: true,
            ..default()
        });
        let guard = ActorStatus {
            interceptors: vec![BlowInterceptor::ReduceBlow { share: 1.0 }],
            ..default()
        };
        world.spawn((StatusOf(foe), AppliedStatus::new(guard)));
        assert_eq!(health_after(&mut world, player, blow(foe)), FULL - 10.0);
        assert_eq!(
            health_after(&mut world, foe, DamageCause::Script),
            FULL - 10.0
        );
        assert_eq!(health_after(&mut world, foe, blow(player)), 0.0);
    }

    #[test]
    fn with_no_switch_on_damage_is_as_it_was() {
        let (mut world, player, foe) = world(CombatDebug::default());
        assert_eq!(health_after(&mut world, player, blow(foe)), FULL - 10.0);
        assert_eq!(health_after(&mut world, foe, blow(player)), FULL - 10.0);
    }
}
