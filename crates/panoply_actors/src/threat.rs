//! Threat toward the player, and the combat it puts the player in (R62): combat starts when an
//! actor with threat is within [`THREAT_NEAR`] and ends when none is within [`THREAT_FAR`]. The
//! player's attack gives its target threat, much as faery's damage gave threat toward its source;
//! so does coming within a foe's aggro radius, and a script's `provoke(self)`. An actor loses it
//! when it dies.

use bevy::prelude::*;
use panoply_core::GameMode;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    Actor, ActorMotion, AppliedStatus, CircleStand, CombatClock, CombatMoves, Engaged, HealthState,
    PlayerActor, PlayerSkills, WindUp,
};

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
            .add_systems(
                Update,
                (draw_aggro, follow_threat)
                    .chain()
                    .run_if(in_state(GameMode::Play)),
            )
            .add_systems(OnExit(GameMode::Play), end_combat);
    }
}

/// Adds `provoke(actor)` to the host, for effects to call, which gives the actor threat toward the
/// player; `actor.has_threat()`, whether it has any, as a foe's goals read it; and `in_combat()`,
/// whether the player is in combat, as a talker's `when` reads it.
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
    host.get_host_type_mut::<Entity>()
        .expect("HostState::new adds Entity")
        .add_method("has_threat", has_threat, Vec::new(), ExprType::Boolean);
}

fn has_threat(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let actor: Entity = ctx.arg()?;
    let has_threat = ctx.component::<PlayerThreat>(actor).is_some();
    ctx.ret(has_threat)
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

/// Whether an actor with threat `distance` away puts the player in combat, given whether they were
/// in it. One whose `aggro_radius` is beyond [`THREAT_NEAR`] starts it from there.
fn in_combat(was: bool, distance: f32, aggro_radius: f32) -> bool {
    let near = THREAT_NEAR.max(aggro_radius);
    distance <= near || (was && distance <= THREAT_FAR.max(near))
}

/// Gives threat to each living foe the player has come within the aggro radius of. One being put
/// somewhere has no motion yet, and is nowhere.
fn draw_aggro(
    player: Query<
        (&Actor, &GlobalTransform, Option<&HealthState>),
        (With<PlayerActor>, With<ActorMotion>),
    >,
    foes: Query<
        (
            Entity,
            &Actor,
            &GlobalTransform,
            &CombatMoves,
            Option<&HealthState>,
        ),
        (
            With<ActorMotion>,
            Without<PlayerThreat>,
            Without<PlayerActor>,
        ),
    >,
    mut commands: Commands,
) {
    let Ok((player, player_at, player_health)) = player.single() else {
        return;
    };
    if player_health.is_some_and(HealthState::dead) {
        return;
    }
    for (entity, actor, at, moves, health) in &foes {
        let distance = at.translation().distance(player_at.translation());
        if actor.realm == player.realm
            && distance <= moves.aggro_radius
            && !health.is_some_and(HealthState::dead)
        {
            commands.entity(entity).insert(PlayerThreat);
        }
    }
}

/// Takes threat from the dead, and puts the player in combat or out of it by the threat left.
fn follow_threat(
    player: Query<(&Actor, &GlobalTransform, Option<&HealthState>), With<PlayerActor>>,
    threats: Query<
        (
            Entity,
            &Actor,
            &GlobalTransform,
            Option<&CombatMoves>,
            Option<&HealthState>,
        ),
        With<PlayerThreat>,
    >,
    mut combat: ResMut<CombatMode>,
    mut commands: Commands,
) {
    let Ok((player, player_at, player_health)) = player.single() else {
        return;
    };
    let mut fighting = false;
    for (entity, actor, at, moves, health) in &threats {
        if health.is_some_and(HealthState::dead) {
            commands.entity(entity).remove::<PlayerThreat>();
        } else if actor.realm == player.realm {
            let distance = at.translation().distance(player_at.translation());
            let aggro_radius = moves.map_or(0.0, |moves| moves.aggro_radius);
            fighting |= in_combat(combat.0, distance, aggro_radius);
        }
    }
    let dead = player_health.is_some_and(HealthState::dead);
    combat.set_if_neq(CombatMode(fighting && !dead));
}

/// Leaving play ends combat, and forgets every threat, every status and every beat counted.
fn end_combat(
    mut combat: ResMut<CombatMode>,
    mut clock: ResMut<CombatClock>,
    mut skills: ResMut<PlayerSkills>,
    threats: Query<Entity, With<PlayerThreat>>,
    statuses: Query<Entity, With<AppliedStatus>>,
    mut commands: Commands,
) {
    for status in &statuses {
        commands.entity(status).despawn();
    }
    combat.set_if_neq(CombatMode(false));
    clock.set_if_neq(CombatClock::default());
    skills.set_if_neq(PlayerSkills::default());
    for actor in &threats {
        commands
            .entity(actor)
            .remove::<(PlayerThreat, WindUp, Engaged, CircleStand)>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_starts_near_and_ends_far() {
        // Out of combat, a threat between the two distances starts nothing; within the nearer, it
        // starts combat, which it keeps until it is beyond the farther.
        assert!(!in_combat(false, 6.0, 0.0));
        assert!(in_combat(false, 3.0, 0.0));
        assert!(in_combat(true, 9.0, 0.0));
        assert!(!in_combat(true, 11.0, 0.0));
        // One that turns on the player from farther off starts it from there.
        assert!(in_combat(false, 6.0, 7.0));
    }
}
