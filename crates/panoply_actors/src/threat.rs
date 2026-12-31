//! Threat toward the player, and the combat it puts the player in (R62): combat starts when an
//! actor with threat is within [`THREAT_NEAR`] and ends when none is within [`THREAT_FAR`]. The
//! player's attack gives its target threat, much as faery's damage gave threat toward its source;
//! so does coming within a foe's aggro radius, and a script's `provoke(self)`. Each brings in the
//! foe's allies near it ([`give_threat`]). An actor loses it when it dies.

use bevy::prelude::*;
use panoply_core::GameMode;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    trial::clear_trial, Actor, ActorMotion, Ally, AppliedStatus, CircleStand, CombatClock,
    CombatDebug, CombatMoves, Engaged, HealthState, PlayerActor, PlayerSkills, WindUp,
};

/// Within this, in meters, an actor with threat starts combat.
pub const THREAT_NEAR: f32 = 4.0;
/// Beyond this, in meters, an actor with threat no longer keeps combat going.
pub const THREAT_FAR: f32 = 10.0;
/// Within this, in meters, of an actor given threat, its allies join it.
const ALLY_RANGE: f32 = 12.0;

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
        app.init_resource::<CombatMode>()
            .add_systems(
                Update,
                (
                    draw_aggro,
                    clear_threat.run_if(|debug: Res<CombatDebug>| debug.no_threat),
                    follow_threat,
                )
                    .chain()
                    .run_if(in_state(GameMode::Play)),
            )
            // Once the trial's foes are gone, so that no command names one.
            .add_systems(OnExit(GameMode::Play), end_combat.after(clear_trial));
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
    ctx.queue(move |world: &mut World| give_threat(world, actor))
}

/// Gives `foe` threat toward the player, and with it each living [`Ally`] near it that can fight.
/// Their own allies do not follow, so one foe does not bring in a whole camp; but a foe who has
/// threat already still brings in those near it, as when the player strikes an ally who joined.
/// Does nothing while [`CombatDebug`] rules threat out.
pub(crate) fn give_threat(world: &mut World, foe: Entity) {
    if world
        .get_resource::<CombatDebug>()
        .is_some_and(|debug| debug.no_threat)
    {
        return;
    }
    let Ok(mut provoked) = world.get_entity_mut(foe) else {
        return;
    };
    provoked.insert(PlayerThreat);
    let (Some(ally), Some(actor), Some(at)) = (
        provoked.get::<Ally>().filter(|ally| !ally.0.is_empty()),
        provoked.get::<Actor>(),
        provoked.get::<GlobalTransform>(),
    ) else {
        return;
    };
    let (ally, realm, at) = (ally.clone(), actor.realm, at.translation());
    let joining: Vec<Entity> = world
        .query_filtered::<(
            Entity,
            &Ally,
            &Actor,
            &GlobalTransform,
            Option<&HealthState>,
        ), (
            With<CombatMoves>,
            With<ActorMotion>,
            Without<PlayerThreat>,
            Without<PlayerActor>,
        )>()
        .iter(world)
        .filter(|(_, other, actor, other_at, health)| {
            **other == ally
                && actor.realm == realm
                && other_at.translation().distance(at) <= ALLY_RANGE
                && !health.is_some_and(HealthState::dead)
        })
        .map(|(entity, ..)| entity)
        .collect();
    for entity in joining {
        world.entity_mut(entity).insert(PlayerThreat);
    }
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
            commands.queue(move |world: &mut World| give_threat(world, entity));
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

/// Takes threat from every foe, and what it gave each of a part in the fight.
fn clear_threat(threats: Query<Entity, With<PlayerThreat>>, mut commands: Commands) {
    for actor in &threats {
        commands
            .entity(actor)
            .remove::<(PlayerThreat, WindUp, Engaged, CircleStand)>();
    }
}

/// Leaving play ends combat, and forgets every threat, every status and every beat counted.
fn end_combat(
    mut combat: ResMut<CombatMode>,
    mut clock: ResMut<CombatClock>,
    mut skills: ResMut<PlayerSkills>,
    statuses: Query<Entity, With<AppliedStatus>>,
    mut commands: Commands,
) {
    commands.run_system_cached(clear_threat);
    for status in &statuses {
        commands.entity(status).despawn();
    }
    combat.set_if_neq(CombatMode(false));
    clock.set_if_neq(CombatClock::default());
    skills.set_if_neq(PlayerSkills::default());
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

    /// Spawns a foe that can fight, `x` meters along, allied by `ally` if it is given.
    fn spawn_foe(world: &mut World, realm: Entity, x: f32, ally: Option<&str>) -> Entity {
        let at = Vec3::new(x, 0.0, 0.0);
        let mut foe = world.spawn((
            Actor {
                exemplar: Handle::default(),
                realm,
            },
            GlobalTransform::from_translation(at),
            ActorMotion::standing_at(at, 0.0),
            CombatMoves::default(),
            HealthState { current: 10.0 },
        ));
        if let Some(ally) = ally {
            foe.insert(Ally(ally.into()));
        }
        foe.id()
    }

    #[test]
    fn allies_near_a_foe_given_threat_join_it() {
        let mut world = World::new();
        let realm = world.spawn_empty().id();
        let elsewhere = world.spawn_empty().id();
        let struck = spawn_foe(&mut world, realm, 0.0, Some("kreekin"));
        let near = spawn_foe(&mut world, realm, 10.0, Some("kreekin"));
        let beyond = spawn_foe(&mut world, realm, 20.0, Some("kreekin"));
        let others = [
            spawn_foe(&mut world, realm, 1.0, Some("undead")),
            spawn_foe(&mut world, realm, 1.0, None),
            spawn_foe(&mut world, elsewhere, 1.0, Some("kreekin")),
        ];
        let dead = spawn_foe(&mut world, realm, 1.0, Some("kreekin"));
        world.entity_mut(dead).insert(HealthState { current: 0.0 });
        let unarmed = spawn_foe(&mut world, realm, 1.0, Some("kreekin"));
        world.entity_mut(unarmed).remove::<CombatMoves>();
        let threatens = |world: &World, foe| world.get::<PlayerThreat>(foe).is_some();

        give_threat(&mut world, struck);
        assert!(threatens(&world, struck));
        assert!(threatens(&world, near));
        // In reach of the ally who joined, but not of the one struck.
        assert!(!threatens(&world, beyond));
        for foe in others.into_iter().chain([dead, unarmed]) {
            assert!(!threatens(&world, foe));
        }

        // The ally has threat already, and struck in turn brings in the one near it.
        give_threat(&mut world, near);
        assert!(threatens(&world, beyond));
    }

    #[test]
    fn with_threat_switched_off_what_there_is_clears_and_none_is_given() {
        let mut world = World::new();
        let realm = world.spawn_empty().id();
        let foe = spawn_foe(&mut world, realm, 0.0, None);
        give_threat(&mut world, foe);
        world.entity_mut(foe).insert(Engaged);

        world.insert_resource(CombatDebug {
            no_threat: true,
            ..default()
        });
        world.run_system_cached(clear_threat).unwrap();
        assert!(world.get::<PlayerThreat>(foe).is_none());
        assert!(world.get::<Engaged>(foe).is_none());
        give_threat(&mut world, foe);
        assert!(world.get::<PlayerThreat>(foe).is_none());
    }

    #[test]
    fn foes_with_no_ally_or_an_empty_one_fight_alone() {
        for ally in [None, Some("")] {
            let mut world = World::new();
            let realm = world.spawn_empty().id();
            let struck = spawn_foe(&mut world, realm, 0.0, ally);
            let beside = spawn_foe(&mut world, realm, 1.0, ally);
            give_threat(&mut world, struck);
            assert!(world.get::<PlayerThreat>(struck).is_some());
            assert!(world.get::<PlayerThreat>(beside).is_none());
        }
    }
}
