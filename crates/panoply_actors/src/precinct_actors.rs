//! The actors precincts place (D24): spawned when their home precinct's asset loads, and
//! despawned with it.

use bevy::{app::Propagate, prelude::*};
use panoply_exemplar::{CatalogServer, Exemplar, InstanceAspects};
use panoply_precinct::{ActorInstanceData, InstanceLabel, PrecinctAsset, SceneryInstanceId};
use panoply_scenery::precinct::Precinct;

use crate::{
    actor_aspect::WieldedItems, actor_wield::put_back_wielded_items, Actor, ActorIntent,
    ActorMotion, ActorParking, ActorRebuildAspects, HealthMax, HealthState, RouteTo, TravelTo,
};

/// The precinct that placed an actor, which owns it: the actor despawns with the precinct.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
#[relationship(relationship_target = PrecinctActors)]
pub struct HomePrecinct(pub Entity);

/// The actors a precinct placed.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component)]
#[relationship_target(relationship = HomePrecinct, linked_spawn)]
pub struct PrecinctActors(Vec<Entity>);

/// Marks a precinct whose asset loaded or changed, until its actors are spawned.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub(crate) struct ReadPrecinctActors;

pub(crate) fn mark_precinct_actors(
    mut commands: Commands,
    precincts: Query<(Entity, &Precinct)>,
    mut events: MessageReader<AssetEvent<PrecinctAsset>>,
) {
    for event in events.read() {
        // `Added` is an asset the editor made for a precinct that has no file yet.
        let (AssetEvent::LoadedWithDependencies { id }
        | AssetEvent::Modified { id }
        | AssetEvent::Added { id }) = event
        else {
            continue;
        };
        if let Some((entity, _)) = precincts.iter().find(|(_, p)| p.has_asset(*id)) {
            commands.entity(entity).insert(ReadPrecinctActors);
        }
    }
}

/// What placed an actor: its entry in its precinct's asset, without its label. An edit to the
/// precinct that leaves the entry as it was leaves the actor alone.
#[derive(Component, Debug, Clone)]
pub struct PlacedAs {
    iid: SceneryInstanceId,
    exemplar: String,
    position: Vec3,
    facing: f32,
    aspects: InstanceAspects,
}

impl PartialEq for PlacedAs {
    fn eq(&self, other: &Self) -> bool {
        self.iid == other.iid
            && self.exemplar == other.exemplar
            && self.position == other.position
            && self.facing == other.facing
            && self.aspects.same_as(&other.aspects)
    }
}

impl PlacedAs {
    /// The actor's identity.
    pub fn iid(&self) -> &SceneryInstanceId {
        &self.iid
    }

    /// The actor's exemplar, a `file#Label` path.
    pub fn exemplar(&self) -> &str {
        &self.exemplar
    }

    /// Where the actor was placed, in the world.
    pub fn position(&self) -> Vec3 {
        self.position
    }

    fn of(data: &ActorInstanceData) -> Self {
        Self {
            iid: data.iid.clone(),
            exemplar: data.exemplar.clone(),
            position: data.position,
            facing: data.facing,
            aspects: data.aspects.clone(),
        }
    }
}

/// Leaving play puts each precinct actor back where its precinct places it, as a play in the
/// editor restarts the world, so an actor edited is where it was placed, not where play left it.
/// It stops whatever it was doing and starts its physics again there, as when it spawned, holding
/// what its `WieldedItems` give it, in full health.
pub(crate) fn put_back_precinct_actors(
    mut commands: Commands,
    mut actors: Query<(
        Entity,
        &PlacedAs,
        &mut Transform,
        Option<&WieldedItems>,
        Option<(&mut HealthState, &HealthMax)>,
    )>,
) {
    for (entity, placed, mut transform, wielded, health) in &mut actors {
        put_back_actor(&mut commands, entity, placed, &mut transform, wielded);
        if let Some((mut health, max)) = health {
            health.current = max.value;
        }
    }
}

/// Puts one actor back where its precinct places it.
pub(crate) fn put_back_actor(
    commands: &mut Commands,
    entity: Entity,
    placed: &PlacedAs,
    transform: &mut Transform,
    wielded: Option<&WieldedItems>,
) {
    put_back_wielded_items(commands, entity, wielded);
    let facing = placed.facing.to_radians();
    *transform =
        Transform::from_translation(placed.position).with_rotation(Quat::from_rotation_y(facing));
    commands
        .entity(entity)
        .remove::<(ActorMotion, ActorParking, TravelTo, RouteTo)>()
        .insert(ActorIntent {
            heading: facing,
            ..default()
        });
}

/// An actor owned by the precinct `home`, standing at `position` in the world, `facing` in radians.
/// Its body and the rest come from its aspects, once they are applied.
pub(crate) fn actor_bundle(
    name: &str,
    exemplar: Handle<Exemplar>,
    home: (Entity, &Precinct),
    position: Vec3,
    facing: f32,
) -> impl Bundle {
    let (entity, precinct) = home;
    (
        Name::new(format!("Actor:{name}")),
        Actor {
            exemplar,
            realm: precinct.realm,
        },
        HomePrecinct(entity),
        // Without an intent, an actor would turn to heading 0.
        ActorIntent {
            heading: facing,
            ..default()
        },
        ActorRebuildAspects,
        Transform::from_translation(position).with_rotation(Quat::from_rotation_y(facing)),
        Visibility::default(),
        Propagate(precinct.render_layer.clone()),
    )
}

/// Spawns a marked precinct's actors once their exemplar catalogs have loaded. When the asset
/// changes, an actor whose entry changed, or is gone, is replaced, so it starts again where the
/// asset places it; the others are left as they are, so an edit elsewhere in the precinct does not
/// restart them. Those replaced despawn before their replacements spawn, so a key passes from one
/// to the other rather than being on both at once (`KeyedInstances`).
pub(crate) fn spawn_precinct_actors(
    mut commands: Commands,
    precincts: Query<(Entity, &Precinct, Option<&PrecinctActors>), With<ReadPrecinctActors>>,
    placed: Query<&PlacedAs>,
    assets: Res<Assets<PrecinctAsset>>,
    mut exemplars: CatalogServer,
) {
    for (entity, precinct, actors) in &precincts {
        let Some(asset) = precinct.asset_in(&assets) else {
            continue;
        };
        let Some(handles) =
            exemplars.get_all::<Exemplar>(asset.actors.iter().map(|actor| &actor.exemplar))
        else {
            continue;
        };
        commands.entity(entity).remove::<ReadPrecinctActors>();
        let mut existing: Vec<(Entity, &PlacedAs)> = actors
            .into_iter()
            .flat_map(|actors| actors.iter())
            .filter_map(|actor| Some((actor, placed.get(actor).ok()?)))
            .collect();
        let mut spawned = Vec::new();
        for (data, exemplar) in asset.actors.iter().zip(handles) {
            let placement = PlacedAs::of(data);
            if let Some(index) = existing.iter().position(|(_, p)| **p == placement) {
                let (actor, _) = existing.swap_remove(index);
                match &data.label {
                    Some(label) => commands.entity(actor).insert(InstanceLabel(label.clone())),
                    None => commands.entity(actor).remove::<InstanceLabel>(),
                };
            } else {
                spawned.push((data, exemplar, placement));
            }
        }
        for (actor, _) in existing {
            commands.entity(actor).despawn();
        }
        for (data, exemplar, placement) in spawned {
            let facing = data.facing.to_radians();
            // Named by its own label, so one actor of several from an exemplar can be found;
            // without one, by its exemplar's.
            let name = data.label.as_deref().unwrap_or_else(|| {
                data.exemplar
                    .rsplit_once('#')
                    .map_or(data.exemplar.as_str(), |(_, label)| label)
            });
            let key = data.iid.key();
            let mut actor = commands.spawn((
                actor_bundle(name, exemplar, (entity, precinct), data.position, facing),
                placement,
                data.aspects.clone(),
            ));
            if let Some(key) = key {
                actor.insert(key);
            }
            if let Some(label) = &data.label {
                actor.insert(InstanceLabel(label.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_play_puts_an_actor_back_healed() {
        let mut world = World::new();
        let placed = PlacedAs {
            iid: SceneryInstanceId::default(),
            exemplar: "test.exem.json#Foe".into(),
            position: Vec3::new(3., 0., 5.),
            facing: 90.,
            aspects: InstanceAspects::default(),
        };
        let slain = world
            .spawn((
                placed.clone(),
                Transform::default(),
                HealthState { current: 0. },
                HealthMax { value: 40. },
            ))
            .id();
        let unhurtable = world.spawn((placed, Transform::default())).id();
        world.run_system_cached(put_back_precinct_actors).unwrap();
        assert_eq!(world.get::<HealthState>(slain).unwrap().current, 40.);
        for actor in [slain, unhurtable] {
            let at = world.get::<Transform>(actor).unwrap().translation;
            assert_eq!(at, Vec3::new(3., 0., 5.));
        }
    }
}
