use std::sync::atomic::{AtomicU64, Ordering};

use bevy::{
    gltf::Gltf,
    platform::collections::{hash_map::Entry, HashMap, HashSet},
    prelude::*,
    world_serialization::WorldAssetRoot,
};
use panoply_exemplar::{CatalogServer, Exemplar};

use super::{
    actor_aspect::WieldedItems,
    item_aspect::{EquipSlot, ItemModel},
    ActorBody,
};

/// An item the actor holds (R14): the actor's own state, which outlives its body. Its model is an
/// entity of its own under the bone its `EquipSlot` names, which goes with the body when the body
/// is rebuilt, and is spawned again on the new one.
#[derive(Debug, Component)]
#[require(Name = Name::new("WieldedItem"))]
pub struct WieldedItem {
    /// The item's exemplar path.
    item: String,
    /// When it was taken up, against the actor's other items: of two in one hand, the later stays.
    order: u64,
    /// The item's model and slot, once its exemplar has loaded.
    source: Option<ModelSource>,
}

/// Counts items taken up, for `WieldedItem::order`.
static TAKEN_UP: AtomicU64 = AtomicU64::new(0);

impl WieldedItem {
    /// `item`, an item exemplar's path, held by `actor`, which puts away what that hand held.
    pub fn held_by(actor: Entity, item: impl Into<String>) -> impl Bundle {
        (
            Self {
                item: item.into(),
                order: TAKEN_UP.fetch_add(1, Ordering::Relaxed),
                source: None,
            },
            WieldedBy(actor),
        )
    }

    /// The item's exemplar path.
    pub fn item(&self) -> &str {
        &self.item
    }
}

/// The actor holding a `WieldedItem`.
#[derive(Component, Debug)]
#[relationship(relationship_target = Wielding)]
pub struct WieldedBy(pub Entity);

/// The items an actor holds, put away as it despawns.
#[derive(Component, Debug, Default)]
#[relationship_target(relationship = WieldedBy, linked_spawn)]
pub struct Wielding(Vec<Entity>);

/// The model of the `WieldedItem` it names: its scene, a child of a bone of the actor's body.
#[derive(Component, Debug)]
#[relationship(relationship_target = WieldedModel)]
#[require(Name = Name::new("WieldedModel"))]
pub(crate) struct WieldedModelOf(Entity);

/// A `WieldedItem`'s model, while the actor's body has it.
#[derive(Component, Debug)]
#[relationship_target(relationship = WieldedModelOf, linked_spawn)]
pub(crate) struct WieldedModel(Entity);

#[derive(Debug)]
struct ModelSource {
    gltf: Handle<Gltf>,
    scene: String,
    slot: String,
}

/// Takes up the items of the actor's `WieldedItems` that it does not hold, as the aspect is applied.
pub fn take_up_wielded_items(
    insert: On<Insert<WieldedItems>>,
    mut commands: Commands,
    actors: Query<(&WieldedItems, Option<&Wielding>)>,
    items: Query<&WieldedItem>,
) {
    let Ok((wielded, wielding)) = actors.get(insert.entity) else {
        return;
    };
    let held: Vec<&str> = wielding
        .into_iter()
        .flat_map(|wielding| wielding.iter())
        .filter_map(|held| items.get(held).ok())
        .map(WieldedItem::item)
        .collect();
    for item in wielded
        .0
        .iter()
        .filter(|item| !held.contains(&item.as_str()))
    {
        commands.spawn(WieldedItem::held_by(insert.entity, item.clone()));
    }
}

/// Puts away whatever `actor` holds, and takes up its `WieldedItems` again: it is put back as it
/// was placed.
pub(crate) fn put_back_wielded_items(
    commands: &mut Commands,
    actor: Entity,
    wielded: Option<&WieldedItems>,
) {
    commands.entity(actor).despawn_related::<Wielding>();
    for item in wielded.into_iter().flat_map(|wielded| wielded.0.iter()) {
        commands.spawn(WieldedItem::held_by(actor, item.clone()));
    }
}

/// Gives each held item a model, attached to its slot's bone, once the item's exemplar and the
/// model's file have loaded, and the actor's body has spawned; again when a rebuilt body took the
/// old model with it. Of two items in one hand, the earlier is put away. The root `Gltf` is loaded,
/// not the scene by label (D28).
pub fn attach_wielded_items(
    mut commands: Commands,
    mut items: Query<(Entity, &mut WieldedItem, &WieldedBy, Has<WieldedModel>)>,
    mut exemplar_server: CatalogServer,
    exemplars: Res<Assets<Exemplar>>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    actors: Query<&Children>,
    bodies: Query<(), With<ActorBody>>,
    names: Query<&Name>,
) {
    for (entity, mut wielded, _, _) in items.iter_mut() {
        if wielded.source.is_some() {
            continue;
        }
        let Some(exemplar) = exemplar_server.get::<Exemplar>(&wielded.item) else {
            continue;
        };
        if !exemplars.contains(&exemplar) {
            continue;
        }
        let model = Exemplar::find_aspect::<ItemModel>(&exemplars, &exemplar);
        let slot = Exemplar::find_aspect::<EquipSlot>(&exemplars, &exemplar);
        let Some(((file, scene), slot)) = model.and_then(|m| m.0.split_once('#')).zip(slot) else {
            error!("Wielded item [{}] has no model or slot", wielded.item);
            commands.entity(entity).despawn();
            continue;
        };
        wielded.source = Some(ModelSource {
            gltf: server.load(file.to_owned()),
            scene: scene.to_owned(),
            slot: slot.0.clone(),
        });
    }

    let put_away = earlier_in_each_hand(items.iter().filter_map(|(entity, wielded, actor, _)| {
        let source = wielded.source.as_ref()?;
        Some((entity, actor.0, source.slot.as_str(), wielded.order))
    }));
    for &entity in &put_away {
        commands.entity(entity).despawn();
    }

    for (entity, wielded, actor, has_model) in items.iter() {
        if has_model || put_away.contains(&entity) {
            continue;
        }
        let Some(source) = wielded.source.as_ref() else {
            continue;
        };
        let Some(gltf) = gltfs.get(&source.gltf) else {
            continue;
        };
        let Some(scene) = gltf.named_scenes.get(source.scene.as_str()) else {
            error!("Wielded item model [{}] not found", source.scene);
            commands.entity(entity).despawn();
            continue;
        };
        // A body whose scene has not spawned has no children yet; an item taken up as the actor
        // appeared, or as its body is rebuilt, waits for it.
        let body: Vec<Entity> = actors
            .get(actor.0)
            .into_iter()
            .flatten()
            .filter(|child| bodies.contains(**child) && actors.contains(**child))
            .copied()
            .collect();
        if body.is_empty() {
            continue;
        }
        let bone = body
            .iter()
            .flat_map(|body| actors.iter_descendants(*body))
            .find(|entity| {
                names
                    .get(*entity)
                    .is_ok_and(|name| name.as_str() == source.slot)
            });
        let Some(bone) = bone else {
            error!("Wielded item bone [{}] not found in the body", source.slot);
            commands.entity(entity).despawn();
            continue;
        };
        commands.spawn((
            WieldedModelOf(entity),
            WorldAssetRoot(scene.clone()),
            ChildOf(bone),
        ));
    }
}

/// Of the items given as (item, actor, slot, order), those another item taken up later holds the
/// same hand against.
fn earlier_in_each_hand<'a>(
    items: impl Iterator<Item = (Entity, Entity, &'a str, u64)>,
) -> HashSet<Entity> {
    let mut hands: HashMap<(Entity, &str), (u64, Entity)> = HashMap::default();
    let mut put_away = HashSet::default();
    for (item, actor, slot, order) in items {
        match hands.entry((actor, slot)) {
            Entry::Vacant(hand) => {
                hand.insert((order, item));
            }
            Entry::Occupied(mut hand) => {
                if hand.get().0 < order {
                    put_away.insert(hand.insert((order, item)).1);
                } else {
                    put_away.insert(item);
                }
            }
        }
    }
    put_away
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_later_item_holds_a_hand() {
        let mut world = World::new();
        let [actor, other, sword, broom, spoon, knife] =
            std::array::from_fn(|_| world.spawn_empty().id());
        let put_away = earlier_in_each_hand(
            [
                (broom, actor, "weapon.L", 3),
                (sword, actor, "weapon.L", 1),
                (spoon, actor, "weapon.R", 2),
                (knife, other, "weapon.L", 0),
            ]
            .into_iter(),
        );
        assert_eq!(put_away, HashSet::from_iter([sword]));
    }
}
