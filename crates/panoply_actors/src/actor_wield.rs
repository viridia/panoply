use std::{
    cmp::Reverse,
    sync::atomic::{AtomicU64, Ordering},
};

use bevy::{
    gltf::Gltf, platform::collections::HashSet, prelude::*, world_serialization::WorldAssetRoot,
};
use panoply_exemplar::{CatalogServer, Exemplar, SoundFile};
use panoply_items::{EquipSlot, ItemModel, StrikeSound};

use super::{actor_aspect::WieldedItems, ActorBody};

/// An item the actor holds (R14): the actor's own state, which outlives its body. Its model is an
/// entity of its own under the bone its `EquipSlot` names, which goes with the body when the body
/// is rebuilt, and is spawned again on the new one.
#[derive(Debug, Component)]
#[require(Name = Name::new("WieldedItem"))]
pub struct WieldedItem {
    /// The item's exemplar path.
    item: String,
    /// When it was taken up, against the actor's other items: of two needing one hand, the later
    /// stays.
    order: u64,
    /// What its exemplar gives it, once that has loaded.
    source: Option<ItemSource>,
}

/// Counts items taken up, for `WieldedItem::order`.
static TAKEN_UP: AtomicU64 = AtomicU64::new(0);

impl WieldedItem {
    /// `item`, an item exemplar's path, held by `actor`, which puts away what the hands it takes
    /// held.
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

    /// The sound of a blow with it, if it has one and its exemplar has loaded.
    pub(crate) fn strike_sound<'a>(
        &self,
        exemplars: &'a Assets<Exemplar>,
    ) -> Option<&'a SoundFile> {
        let source = self.source.as_ref()?;
        Exemplar::find_aspect::<StrikeSound>(exemplars, &source.exemplar).map(|sound| &sound.0)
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
struct ItemSource {
    exemplar: Handle<Exemplar>,
    gltf: Handle<Gltf>,
    scene: String,
    slot: EquipSlot,
    #[expect(dead_code, reason = "keeps its strike sound loaded, ready to play")]
    sound: Option<Handle<AudioSource>>,
}

impl ItemSource {
    /// The slots the item takes: its own, and the one it excludes.
    fn takes(&self) -> [Option<&str>; 2] {
        [Some(&self.slot.slot), self.slot.excludes.as_deref()]
    }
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
/// old model with it. Of two items that take one hand, the earlier is put away. The root `Gltf` is
/// loaded, not the scene by label (D28).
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
        let sound = Exemplar::find_aspect::<StrikeSound>(&exemplars, &exemplar)
            .filter(|sound| !sound.0.path().is_empty())
            .map(|sound| server.load(sound.0.path().to_owned()));
        wielded.source = Some(ItemSource {
            gltf: server.load(file.to_owned()),
            scene: scene.to_owned(),
            slot: slot.clone(),
            sound,
            exemplar,
        });
    }

    let put_away = earlier_in_a_hand(items.iter().filter_map(|(entity, wielded, actor, _)| {
        let source = wielded.source.as_ref()?;
        Some((entity, actor.0, source.takes(), wielded.order))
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
        // Whatever its case: the dabori's rig has `weapon.r` for the others' `weapon.R`.
        let bone = body
            .iter()
            .flat_map(|body| actors.iter_descendants(*body))
            .find(|entity| {
                names
                    .get(*entity)
                    .is_ok_and(|name| name.eq_ignore_ascii_case(&source.slot.slot))
            });
        let Some(bone) = bone else {
            error!(
                "Wielded item bone [{}] not found in the body",
                source.slot.slot
            );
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

/// Of the items given as (item, actor, slots taken, order), those that take a slot an item the same
/// actor took up later takes.
fn earlier_in_a_hand<'a>(
    items: impl Iterator<Item = (Entity, Entity, [Option<&'a str>; 2], u64)>,
) -> HashSet<Entity> {
    let mut items: Vec<_> = items.collect();
    items.sort_by_key(|&(.., order)| Reverse(order));
    let mut taken: HashSet<(Entity, &str)> = HashSet::default();
    let mut put_away = HashSet::default();
    for (item, actor, slots, _) in items {
        let slots = slots.into_iter().flatten().map(|slot| (actor, slot));
        if slots.clone().any(|slot| taken.contains(&slot)) {
            put_away.insert(item);
        } else {
            taken.extend(slots);
        }
    }
    put_away
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: [Option<&str>; 2] = [Some("weapon.L"), None];
    const RIGHT: [Option<&str>; 2] = [Some("weapon.R"), None];

    #[test]
    fn the_later_item_holds_a_hand() {
        let mut world = World::new();
        let [actor, other, sword, tongs, spoon, knife] =
            std::array::from_fn(|_| world.spawn_empty().id());
        let put_away = earlier_in_a_hand(
            [
                (tongs, actor, LEFT, 3),
                (sword, actor, LEFT, 1),
                (spoon, actor, RIGHT, 2),
                (knife, other, LEFT, 0),
            ]
            .into_iter(),
        );
        assert_eq!(put_away, HashSet::from_iter([sword]));
    }

    #[test]
    fn an_item_taking_both_hands_shares_neither() {
        let mut world = World::new();
        let [actor, broom, knife] = std::array::from_fn(|_| world.spawn_empty().id());
        let both = [Some("weapon.L"), Some("weapon.R")];
        for (broom_order, knife_order, earlier) in [(0, 1, broom), (1, 0, knife)] {
            let put_away = earlier_in_a_hand(
                [
                    (broom, actor, both, broom_order),
                    (knife, actor, RIGHT, knife_order),
                ]
                .into_iter(),
            );
            assert_eq!(put_away, HashSet::from_iter([earlier]));
        }
    }
}
