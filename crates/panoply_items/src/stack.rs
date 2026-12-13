//! Entries: what a container holds, each a stack of one item type, reading its config through
//! its definition and holding its own state (D174).

use std::sync::Arc;

use bevy::{platform::collections::HashMap, prelude::*};
use panoply_exemplar::{part_from_json, Aspect, OwnedAspects, ScriptedAspect};
use panoply_saga::scripted;
use serde_json::Value;

use crate::{aspects::Stackable, definition::ItemDefinition};

/// The definition an entry is a stack of. It never changes: an entry of another type is another
/// entry.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq)]
#[component(immutable)]
#[reflect(Component)]
pub struct ItemType(pub Entity);

/// How many of its item an entry holds: one, for an item that cannot stack.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq)]
#[reflect(Component)]
pub struct StackCount(pub u32);

/// The container holding an entry: an actor, a chest, a pile.
#[derive(Component, Reflect, Debug)]
#[relationship(relationship_target = Contents)]
#[reflect(Component)]
pub struct ContainedBy(pub Entity);

/// What a container holds, its entries, which go with it.
#[derive(Component, Reflect, Debug, Default)]
#[relationship_target(relationship = ContainedBy, linked_spawn)]
#[reflect(Component)]
pub struct Contents(Vec<Entity>);

/// Saved state an entry restored before its definition resolved waits in, by aspect key, until
/// the definition's declarations can read it.
#[derive(Component, Debug)]
pub(crate) struct PendingState(pub(crate) HashMap<String, Value>);

/// The most one entry of `definition` holds: its `Stackable`'s, or one. An item with state never
/// stacks, `Stackable` or not.
pub fn stack_limit(world: &World, definition: Entity) -> u32 {
    if has_state(world, definition) {
        return 1;
    }
    world
        .get::<Stackable>(definition)
        .map_or(1, |stackable| stackable.max.max(1))
}

/// Whether any of the resolved aspects of `definition` has state.
pub(crate) fn has_state(world: &World, definition: Entity) -> bool {
    world
        .get::<OwnedAspects>(definition)
        .is_some_and(|owned| owned.iter().any(|aspect| aspect.has_state()))
}

/// The entries of `definition` in `container`, in order.
pub fn entries_of(world: &World, container: Entity, definition: Entity) -> Vec<Entity> {
    let Some(contents) = world.get::<Contents>(container) else {
        return Vec::new();
    };
    contents
        .iter()
        .filter(|&entry| world.get::<ItemType>(entry) == Some(&ItemType(definition)))
        .collect()
}

/// Puts `count` of `definition` into `container`: into its entries of that item, each up to the
/// most a stack holds, then into new ones. The definition must have resolved, since how far an
/// entry fills depends on its aspects.
pub fn add_items(
    world: &mut World,
    container: Entity,
    definition: Entity,
    count: u32,
) -> Result<(), BevyError> {
    if !world.entity(definition).contains::<OwnedAspects>() {
        let path = world
            .get::<ItemDefinition>(definition)
            .map_or("an item", ItemDefinition::path);
        return Err(format!("{path} is not loaded yet").into());
    }
    let limit = stack_limit(world, definition);
    let mut left = count;
    for entry in entries_of(world, container, definition) {
        if left == 0 {
            break;
        }
        let mut held = world
            .get_mut::<StackCount>(entry)
            .expect("an entry has a count");
        let added = limit.saturating_sub(held.0).min(left);
        held.0 += added;
        left -= added;
    }
    while left > 0 {
        let added = left.min(limit);
        spawn_entry(world, container, definition, added);
        left -= added;
    }
    Ok(())
}

/// Takes up to `count` of `definition` from `container`, from its last entries of that item
/// first, despawning those it empties. Returns how many it took.
pub fn remove_items(world: &mut World, container: Entity, definition: Entity, count: u32) -> u32 {
    let mut taken = 0;
    for entry in entries_of(world, container, definition).into_iter().rev() {
        if taken == count {
            break;
        }
        let held = world
            .get::<StackCount>(entry)
            .expect("an entry has a count")
            .0;
        let took = held.min(count - taken);
        if took == held {
            world.despawn(entry);
        } else {
            world.entity_mut(entry).insert(StackCount(held - took));
        }
        taken += took;
    }
    taken
}

/// Moves `entry` whole into `container`: into its entries of the same item as `add_items` does,
/// despawning `entry`, or, for an item that holds one per entry, as itself, keeping its state.
pub fn move_entry(world: &mut World, entry: Entity, container: Entity) -> Result<(), BevyError> {
    let Some(&ItemType(definition)) = world.get::<ItemType>(entry) else {
        return Err(format!("{entry} is not an entry").into());
    };
    if stack_limit(world, definition) == 1 {
        world.entity_mut(entry).insert(ContainedBy(container));
        return Ok(());
    }
    let count = world.get::<StackCount>(entry).map_or(1, |count| count.0);
    add_items(world, container, definition, count)?;
    world.despawn(entry);
    Ok(())
}

/// Spawns an entry of `count` of `definition` in `container`, with its state if the definition
/// has resolved; if not, the definition gives it its state as it resolves.
pub(crate) fn spawn_entry(
    world: &mut World,
    container: Entity,
    definition: Entity,
    count: u32,
) -> Entity {
    let entry = world
        .spawn((
            ItemType(definition),
            StackCount(count),
            ContainedBy(container),
        ))
        .id();
    settle_entry(world, entry);
    entry
}

/// Gives `entry` the state of its definition's aspects: first any it was restored with, then each
/// it still lacks at its authored value. Nothing, while the definition has not resolved.
pub(crate) fn settle_entry(world: &mut World, entry: Entity) {
    let Some(ItemType(definition)) = world.get::<ItemType>(entry).copied() else {
        return;
    };
    let Some(aspects) = world
        .get::<OwnedAspects>(definition)
        .map(OwnedAspects::to_vec)
    else {
        return;
    };
    if let Some(PendingState(saved)) = world.entity_mut(entry).take::<PendingState>() {
        restore_state(world, entry, definition, &aspects, saved);
    }
    let mut entity = world.entity_mut(entry);
    for aspect in &aspects {
        aspect.attach_state(&mut entity);
    }
}

/// Inserts on `entry` the state `saved` holds, by aspect key, for the scripted aspects of
/// `definition` among `aspects`. A key no aspect has, or state that does not read, is logged and
/// left out, so the aspect starts from its authored state.
fn restore_state(
    world: &mut World,
    entry: Entity,
    definition: Entity,
    aspects: &[Arc<dyn Aspect>],
    saved: HashMap<String, Value>,
) {
    let path = world
        .get::<ItemDefinition>(definition)
        .map_or_else(String::new, |definition| definition.path().to_string());
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry = registry.read();
    for (key, value) in saved {
        let decl = aspects
            .iter()
            .find(|aspect| aspect.key() == key)
            .and_then(|aspect| aspect.as_any().downcast_ref::<ScriptedAspect>())
            .map(|aspect| aspect.decl().clone());
        let Some(decl) = decl else {
            warn!("{path}: saved state of {key}, which it no longer has; dropping it");
            continue;
        };
        match part_from_json(&decl, true, &value, &registry, &path) {
            Ok(fields) => scripted::insert(&mut world.entity_mut(entry), fields),
            Err(err) => warn!("{err}; {key} starts from its authored state"),
        }
    }
}
