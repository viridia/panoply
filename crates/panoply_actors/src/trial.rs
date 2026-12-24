//! Trials: fights spawned on demand for an arena, by the host commands `begin_trial` and
//! `spawn_foe`, which the effects of its host's dialogue call. A trial is over once its foes are
//! dead. They stay where they lie until it is cleared: by the next trial, by the player leaving, or
//! by play ending.

use bevy::prelude::*;
use panoply_core::GameMode;
use panoply_exemplar::{CatalogServer, Exemplar};
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};
use panoply_scenery::precinct::Precinct;

use crate::{
    heading_toward, precinct_actors::actor_bundle, Actor, CombatRng, HealthState, HomePrecinct,
    PlacedAs, PlayerActor,
};

/// How far from the host's place the player may go before the trial is cleared, in m.
const TRIAL_RANGE: f32 = 20.0;

/// A foe spawned for the trial.
#[derive(Component, Reflect, Debug, Clone, Copy)]
#[reflect(Component)]
pub struct TrialFoe;

/// A foe's turn among those who act on one beat or draw their moves together, lowest first, after
/// any foes without one. Entities would not do: a despawned foe's is used again, so a trial fought
/// twice would order its foes differently.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[reflect(Component)]
pub struct FightOrder(pub u32);

/// The trial under way, or the last one, if its foes have not been cleared.
#[derive(Resource, Debug, Default)]
pub struct ArenaTrial {
    place: Option<TrialPlace>,
    /// Foes to spawn once all their exemplars have loaded.
    waiting: Vec<WaitingFoe>,
    /// How many foes it has been given.
    foes: u32,
    /// A foe is living, or yet to spawn.
    on: bool,
}

#[derive(Debug, Clone, Copy)]
struct TrialPlace {
    /// Where the host was placed, which foes' spots are from.
    center: Vec3,
    realm: Entity,
    precinct: Entity,
}

#[derive(Debug)]
struct WaitingFoe {
    exemplar: String,
    position: Vec3,
    order: FightOrder,
}

pub(crate) struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<TrialFoe>()
            .register_type::<FightOrder>()
            .init_resource::<ArenaTrial>()
            .add_systems(
                Update,
                (spawn_waiting_foes, follow_trial)
                    .chain()
                    .run_if(in_state(GameMode::Play)),
            )
            .add_systems(OnExit(GameMode::Play), clear_trial);
    }
}

/// Adds to the host, for effects to call, `begin_trial(host, seed)`, which clears the last trial and
/// begins one at `host`'s place, seeding what its foes draw; and `spawn_foe(host, exemplar, x, z)`,
/// which gives it a foe that many meters from there along the world's axes. Adds `in_trial()`,
/// whether a trial is on.
pub fn add_trial_commands(host: &mut HostState) {
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    host.add_command(
        "begin_trial",
        begin_trial_command,
        vec![
            param("host", ExprType::Entity),
            param("seed", ExprType::I32),
        ],
    );
    host.add_command(
        "spawn_foe",
        spawn_foe_command,
        vec![
            param("host", ExprType::Entity),
            param("exemplar", ExprType::String),
            param("x", ExprType::F32),
            param("z", ExprType::F32),
        ],
    );
    host.add_function("in_trial", in_trial, Vec::new(), ExprType::Boolean);
}

fn begin_trial_command(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let host: Entity = ctx.arg()?;
    let seed: i32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| begin_trial(world, host, seed as u64))
}

fn spawn_foe_command(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let _host: Entity = ctx.arg()?;
    let exemplar: String = ctx.arg()?;
    let x: f32 = ctx.arg()?;
    let z: f32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| add_foe(world, exemplar, Vec3::new(x, 0.0, z)))
}

fn in_trial(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let on = ctx.resource::<ArenaTrial>().is_some_and(|trial| trial.on);
    ctx.ret(on)
}

fn begin_trial(world: &mut World, host: Entity, seed: u64) {
    clear_trial(world);
    let place = world.get_entity(host).ok().and_then(|host| {
        Some(TrialPlace {
            center: host.get::<PlacedAs>()?.position(),
            realm: host.get::<Actor>()?.realm,
            precinct: host.get::<HomePrecinct>()?.0,
        })
    });
    if place.is_none() {
        error!("begin_trial: {host} is no actor that a precinct placed");
        return;
    }
    world.insert_resource(CombatRng::seeded(seed));
    world.insert_resource(ArenaTrial {
        place,
        on: true,
        ..default()
    });
}

fn add_foe(world: &mut World, exemplar: String, offset: Vec3) {
    let mut trial = world.resource_mut::<ArenaTrial>();
    let Some(place) = trial.place else {
        error!("spawn_foe: no trial has begun, for {exemplar}");
        return;
    };
    let order = FightOrder(trial.foes);
    trial.foes += 1;
    trial.on = true;
    trial.waiting.push(WaitingFoe {
        exemplar,
        position: place.center + offset,
        order,
    });
}

/// Ends the trial, and despawns its foes, the dead with the living.
pub(crate) fn clear_trial(world: &mut World) {
    let foes: Vec<Entity> = world
        .query_filtered::<Entity, With<TrialFoe>>()
        .iter(world)
        .collect();
    for foe in foes {
        world.despawn(foe);
    }
    world.insert_resource(ArenaTrial::default());
}

/// Spawns the foes waiting, all at once, facing the host's place.
fn spawn_waiting_foes(
    mut commands: Commands,
    mut trial: ResMut<ArenaTrial>,
    precincts: Query<&Precinct>,
    mut exemplars: CatalogServer,
) {
    if trial.waiting.is_empty() {
        return;
    }
    let Some(place) = trial.place else {
        return;
    };
    // The precinct gone, the player is far off, and the trial about to be cleared.
    let Ok(precinct) = precincts.get(place.precinct) else {
        return;
    };
    let Some(handles) =
        exemplars.get_all::<Exemplar>(trial.waiting.iter().map(|foe| &foe.exemplar))
    else {
        return;
    };
    for (foe, exemplar) in trial.waiting.drain(..).zip(handles) {
        let label = foe
            .exemplar
            .rsplit_once('#')
            .map_or(foe.exemplar.as_str(), |(_, label)| label);
        commands.spawn((
            actor_bundle(
                label,
                exemplar,
                (place.precinct, precinct),
                foe.position,
                heading_toward(foe.position, place.center),
            ),
            TrialFoe,
            foe.order,
        ));
    }
}

/// Clears the trial once the player has left it, and otherwise notes whether it is still on.
fn follow_trial(
    mut commands: Commands,
    mut trial: ResMut<ArenaTrial>,
    player: Query<(&Actor, &GlobalTransform), With<PlayerActor>>,
    foes: Query<Option<&HealthState>, With<TrialFoe>>,
) {
    let Some(place) = trial.place else {
        return;
    };
    let left = player.single().is_ok_and(|(actor, at)| {
        let distance = at.translation().xz().distance(place.center.xz());
        actor.realm != place.realm || distance > TRIAL_RANGE
    });
    if left {
        commands.queue(clear_trial);
        return;
    }
    // One just spawned has no health yet, and is living.
    let living = foes
        .iter()
        .any(|health| !health.is_some_and(HealthState::dead));
    let on = living || !trial.waiting.is_empty();
    if trial.on != on {
        trial.on = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CENTER: Vec3 = Vec3::new(85.0, 0.0, 207.0);

    /// A trial begun at `CENTER` with the player there, and its foes, spawned without exemplars.
    fn trial(foes: usize) -> (World, Entity, Vec<Entity>) {
        let mut world = World::new();
        let realm = world.spawn_empty().id();
        let player = world
            .spawn((
                PlayerActor,
                Actor {
                    exemplar: Handle::default(),
                    realm,
                },
                GlobalTransform::from_translation(CENTER),
            ))
            .id();
        world.insert_resource(ArenaTrial {
            place: Some(TrialPlace {
                center: CENTER,
                realm,
                precinct: Entity::PLACEHOLDER,
            }),
            on: true,
            ..default()
        });
        let foes = (0..foes)
            .map(|_| world.spawn((TrialFoe, HealthState { current: 50.0 })).id())
            .collect();
        (world, player, foes)
    }

    fn follow(world: &mut World) -> bool {
        world.run_system_cached(follow_trial).unwrap();
        world.resource::<ArenaTrial>().on
    }

    fn kill(world: &mut World, foe: Entity) {
        world.get_mut::<HealthState>(foe).unwrap().current = 0.0;
    }

    #[test]
    fn a_trial_is_over_with_its_last_foe_whose_body_stays() {
        let (mut world, _, foes) = trial(2);
        assert!(follow(&mut world));
        kill(&mut world, foes[0]);
        assert!(follow(&mut world), "one still stands");
        kill(&mut world, foes[1]);
        assert!(!follow(&mut world));
        assert!(foes.iter().all(|&foe| world.get_entity(foe).is_ok()));
        clear_trial(&mut world);
        assert!(foes.iter().all(|&foe| world.get_entity(foe).is_err()));
    }

    #[test]
    fn a_foe_waiting_to_spawn_keeps_a_trial_on() {
        let (mut world, ..) = trial(0);
        add_foe(&mut world, "test.exem.json#Foe".into(), Vec3::X);
        add_foe(&mut world, "test.exem.json#Foe".into(), Vec3::Z);
        assert!(follow(&mut world));
        let waiting = &world.resource::<ArenaTrial>().waiting;
        assert_eq!(waiting[0].position, CENTER + Vec3::X);
        assert!(waiting[0].order < waiting[1].order);
    }

    #[test]
    fn leaving_clears_a_trial() {
        let (mut world, player, foes) = trial(1);
        let put = |world: &mut World, off: f32| {
            let at = GlobalTransform::from_translation(CENTER + Vec3::X * off);
            world.entity_mut(player).insert(at);
            follow(world)
        };
        assert!(put(&mut world, TRIAL_RANGE - 1.0));
        assert!(!put(&mut world, TRIAL_RANGE + 1.0));
        assert!(world.get_entity(foes[0]).is_err());
    }
}
