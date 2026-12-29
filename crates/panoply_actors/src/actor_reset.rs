//! Resetting the world's actors, the player among them, and combat ([`ResetWorld`]).

use bevy::prelude::*;
use panoply_core::{Realm, ResetWorld, Viewpoint};
use panoply_precinct::PrecinctAsset;
use panoply_scenery::precinct::Precinct;

use crate::{
    actor_probe::ProbedInteraction, combat_cries::CryDraw, combat_restart::CombatBeganAt,
    player_actor, precinct_actors::ReadPrecinctActors, trial::clear_trial, Actor, CombatClock,
    CombatMode, PlayerActor, PlayerSkills, PlayerTarget, PrecinctActors,
};

/// Spawns each precinct's actors again from its asset, a trial's foes going with them. One still
/// loading spawns them once it has loaded.
pub(crate) fn reset_precinct_actors(
    _: On<ResetWorld>,
    precincts: Query<(Entity, &Precinct, Option<&PrecinctActors>)>,
    assets: Res<Assets<PrecinctAsset>>,
    mut commands: Commands,
) {
    for (entity, precinct, actors) in &precincts {
        for actor in actors.into_iter().flat_map(|actors| actors.iter()) {
            commands.entity(actor).despawn();
        }
        if precinct.asset_in(&assets).is_some() {
            commands.entity(entity).insert(ReadPrecinctActors);
        }
    }
}

/// Replaces the player's actor with a new one where it stands, so that whatever play put on it is
/// gone: wounds, statuses, what it carries. The view, if it followed the old one, follows the new.
/// Like any new actor, it waits for the ground there, whose fixtures are being spawned again too.
pub(crate) fn reset_player(
    _: On<ResetWorld>,
    players: Query<(Entity, &Actor, &Transform), With<PlayerActor>>,
    realms: Query<&Realm>,
    mut viewpoint: ResMut<Viewpoint>,
    mut commands: Commands,
) {
    let Ok((old, actor, transform)) = players.single() else {
        return;
    };
    let Ok(realm) = realms.get(actor.realm) else {
        return;
    };
    commands.entity(old).despawn();
    let new = commands
        .spawn(player_actor(
            actor.exemplar.clone(),
            (actor.realm, realm),
            *transform,
        ))
        .id();
    if viewpoint.follow == Some(old) {
        viewpoint.follow = Some(new);
    }
}

/// Ends combat and any trial, and forgets what they noted.
pub(crate) fn reset_combat(_: On<ResetWorld>, mut commands: Commands) {
    commands.queue(clear_trial);
    commands.insert_resource(CombatMode::default());
    commands.insert_resource(CombatClock::default());
    commands.insert_resource(PlayerSkills::default());
    commands.insert_resource(PlayerTarget::default());
    commands.insert_resource(CombatBeganAt::default());
    commands.insert_resource(CryDraw::default());
    commands.insert_resource(ProbedInteraction::default());
}

#[cfg(test)]
mod tests {
    use bevy::camera::visibility::RenderLayers;
    use panoply_exemplar::InstanceAspects;
    use rapier3d::prelude::RigidBodyHandle;

    use super::*;
    use crate::{ActorIntent, HealthState, HomePrecinct, TrialFoe};

    /// A world that resets its actors, a precinct whose asset has loaded, and its realm.
    fn world() -> (World, Entity, Entity) {
        let mut world = World::new();
        world.init_resource::<Viewpoint>();
        world.init_resource::<Assets<PrecinctAsset>>();
        world.add_observer(reset_precinct_actors);
        world.add_observer(reset_player);
        world.add_observer(reset_combat);
        let asset = world
            .resource_mut::<Assets<PrecinctAsset>>()
            .add(PrecinctAsset::default());
        let realm = world
            .spawn(Realm {
                layer_index: 1,
                layer: RenderLayers::layer(1),
                name: "test".into(),
                lighting: default(),
                parcel_bounds: default(),
                precinct_bounds: default(),
            })
            .id();
        let precinct = world
            .spawn(Precinct {
                realm,
                render_layer: RenderLayers::default(),
                coords: IVec2::ZERO,
                visible: true,
                asset: Some(asset),
                physics: RigidBodyHandle::invalid(),
            })
            .id();
        (world, realm, precinct)
    }

    #[test]
    fn a_reset_despawns_a_precincts_actors_to_be_read_again() {
        let (mut world, _, precinct) = world();
        let villager = world.spawn(HomePrecinct(precinct)).id();
        let foe = world.spawn((HomePrecinct(precinct), TrialFoe)).id();
        world.insert_resource(CombatMode(true));

        world.trigger(ResetWorld);
        world.flush();
        assert!(world.get_entity(villager).is_err());
        assert!(world.get_entity(foe).is_err());
        assert!(world.get::<ReadPrecinctActors>(precinct).is_some());
        assert_eq!(*world.resource::<CombatMode>(), CombatMode(false));
    }

    #[test]
    fn a_reset_replaces_the_player_where_they_stand() {
        let (mut world, realm, _) = world();
        let stood = Transform::from_xyz(3., 1., 5.).with_rotation(Quat::from_rotation_y(1.2));
        let old = world
            .spawn((
                PlayerActor,
                Actor {
                    exemplar: Handle::default(),
                    realm,
                },
                stood,
                HealthState { current: 0. },
            ))
            .id();
        world.resource_mut::<Viewpoint>().follow = Some(old);

        world.trigger(ResetWorld);
        world.flush();
        let mut players =
            world.query_filtered::<(Entity, &Actor, &Transform, &ActorIntent), With<PlayerActor>>();
        let (new, actor, at, intent) = players.single(&world).unwrap();
        assert_ne!(new, old);
        assert_eq!((actor.realm, *at), (realm, stood));
        // It keeps facing its way, rather than turning to heading 0.
        assert!((intent.heading - 1.2).abs() < 1e-4);
        // Its health and what it carries come from its aspects, as at first.
        assert!(world.get::<HealthState>(new).is_none());
        assert!(world.get::<InstanceAspects>(new).is_some());
        assert_eq!(world.resource::<Viewpoint>().follow, Some(new));
    }
}
