//! Threat toward the player, and the combat it puts the player in (R62): combat starts when an
//! actor with threat is within [`THREAT_NEAR`] and ends when none is within [`THREAT_FAR`]. An
//! actor's script gives it threat, by `provoke(self)`, as a combatant's attack does, much as
//! faery's damage gave threat toward its source; it loses it when it dies.

use bevy::prelude::*;
use panoply_core::GameMode;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{Actor, HealthState, PlayerActor};

/// Within this, in meters, an actor with threat starts combat.
pub const THREAT_NEAR: f32 = 4.0;
/// Beyond this, in meters, an actor with threat no longer keeps combat going.
pub const THREAT_FAR: f32 = 10.0;

/// An actor's threat toward the player.
#[derive(Component, Reflect, Debug, Default, Clone, Copy)]
#[reflect(Component)]
pub struct PlayerThreat;

/// Whether the player is in combat. Written only by the threat around them.
#[derive(Resource, Reflect, Debug, Default, Clone, Copy, PartialEq)]
#[reflect(Resource)]
pub struct CombatMode(pub bool);

pub(crate) struct ThreatPlugin;

impl Plugin for ThreatPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PlayerThreat>()
            .register_type::<CombatMode>()
            .init_resource::<CombatMode>()
            .add_systems(Update, follow_threat.run_if(in_state(GameMode::Play)))
            .add_systems(OnExit(GameMode::Play), end_combat);
    }
}

/// Adds `provoke(actor)` to the host, for effects to call, which gives the actor threat toward the
/// player; and `in_combat()`, whether the player is in combat, as a talker's `when` reads it.
pub(crate) fn add_threat_commands(host: &mut HostState) {
    host.add_command(
        "provoke",
        provoke,
        vec![HostParam {
            name: "actor".into(),
            ty: ExprType::Entity,
        }],
    );
    host.add_function("in_combat", in_combat_now, Vec::new(), ExprType::Boolean);
}

fn in_combat_now(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let combat = ctx.resource::<CombatMode>().is_some_and(|combat| combat.0);
    ctx.ret(combat)
}

fn provoke(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let actor: Entity = ctx.arg()?;
    ctx.queue(move |world: &mut World| {
        if let Ok(mut actor) = world.get_entity_mut(actor) {
            actor.insert(PlayerThreat);
        }
    })
}

/// Whether the player is in combat, given whether they were and how far the nearest living actor
/// with threat is, if there is one; never while the player is dead.
fn in_combat(was: bool, nearest: Option<f32>, player_dead: bool) -> bool {
    match nearest {
        _ if player_dead => false,
        Some(distance) if distance <= THREAT_NEAR => true,
        Some(distance) if distance <= THREAT_FAR => was,
        _ => false,
    }
}

/// Takes threat from the dead, and puts the player in combat or out of it by the threat left.
fn follow_threat(
    player: Query<(&Actor, &GlobalTransform, Option<&HealthState>), With<PlayerActor>>,
    threats: Query<(Entity, &Actor, &GlobalTransform, Option<&HealthState>), With<PlayerThreat>>,
    mut combat: ResMut<CombatMode>,
    mut commands: Commands,
) {
    let Ok((player, player_at, player_health)) = player.single() else {
        return;
    };
    let mut nearest: Option<f32> = None;
    for (entity, actor, at, health) in &threats {
        if health.is_some_and(HealthState::dead) {
            commands.entity(entity).remove::<PlayerThreat>();
        } else if actor.realm == player.realm {
            let distance = at.translation().distance(player_at.translation());
            nearest = Some(nearest.map_or(distance, |nearest| nearest.min(distance)));
        }
    }
    let dead = player_health.is_some_and(HealthState::dead);
    combat.set_if_neq(CombatMode(in_combat(combat.0, nearest, dead)));
}

/// Leaving play ends combat, and forgets every threat.
fn end_combat(
    mut combat: ResMut<CombatMode>,
    threats: Query<Entity, With<PlayerThreat>>,
    mut commands: Commands,
) {
    combat.set_if_neq(CombatMode(false));
    for actor in &threats {
        commands.entity(actor).remove::<PlayerThreat>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_starts_near_and_ends_far() {
        // Out of combat, a threat between the two distances starts nothing; within the nearer, it
        // starts combat, which it keeps until it is beyond the farther.
        assert!(!in_combat(false, Some(6.0), false));
        assert!(in_combat(false, Some(3.0), false));
        assert!(in_combat(true, Some(9.0), false));
        assert!(!in_combat(true, Some(11.0), false));
        assert!(!in_combat(true, None, false));
        assert!(!in_combat(true, Some(1.0), true));
    }
}
