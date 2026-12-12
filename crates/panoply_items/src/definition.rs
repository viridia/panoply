//! Item definitions: one entity per item exemplar, holding its aspects' config and no state, which
//! its entries read through (D174). A definition is a disabling component, so queries that do not
//! name `ItemDefinition` never see one: a system acting on weapons finds the weapons in the world,
//! not the definition they share.

use bevy::{platform::collections::HashMap, prelude::*};
use panoply_exemplar::{CatalogServer, Exemplar, SharedAspectConfig, UpdateAspects};

use crate::{
    aspects::{Item, Stackable},
    category::ItemCategory,
    stack::{has_state, settle_entry, spawn_entry, stack_limit, ContainedBy, ItemType, StackCount},
};

/// The definition of the item exemplar at `path`: its aspects' config, attached as on any
/// instance, and no state.
#[derive(Component, Debug)]
#[require(SharedAspectConfig)]
pub struct ItemDefinition {
    path: String,
    /// The exemplar, once its catalog has loaded.
    exemplar: Option<Handle<Exemplar>>,
}

impl ItemDefinition {
    /// The item exemplar's path, `file#Label`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The item's exemplar, once its catalog has loaded.
    pub fn exemplar(&self) -> Option<&Handle<Exemplar>> {
        self.exemplar.as_ref()
    }
}

/// Marks a definition whose aspects need resolving from its exemplar: new, or its exemplar
/// changed.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub(crate) struct ResolveDefinition;

/// Marks a definition whose aspects were just resolved, so its entries are settled against them.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub(crate) struct DefinitionResolved;

/// The definition of each item exemplar anything has asked for, by path.
#[derive(Resource, Default)]
pub struct ItemDefinitions(HashMap<String, Entity>);

impl ItemDefinitions {
    /// The definition of the item at `path`, if anything has asked for it.
    pub fn get(&self, path: &str) -> Option<Entity> {
        self.0.get(path).copied()
    }
}

/// The definition of the item at `path`, spawned the first time it is asked for. It resolves once
/// its exemplar has loaded.
pub fn item_definition(world: &mut World, path: &str) -> Entity {
    if let Some(definition) = world.resource::<ItemDefinitions>().get(path) {
        return definition;
    }
    let definition = world
        .spawn((
            ItemDefinition {
                path: path.to_string(),
                exemplar: None,
            },
            ResolveDefinition,
            Name::new(path.to_string()),
        ))
        .id();
    world
        .resource_mut::<ItemDefinitions>()
        .0
        .insert(path.to_string(), definition);
    definition
}

/// Resolves each definition waiting to, once its exemplar has loaded, as scenery's
/// `update_se_aspects` does. One whose exemplar fails to load is logged and left unresolved.
pub(crate) fn resolve_definitions(
    mut commands: Commands,
    mut definitions: Query<(Entity, &mut ItemDefinition), With<ResolveDefinition>>,
    mut catalogs: CatalogServer,
    server: Res<AssetServer>,
) {
    for (entity, mut definition) in definitions.iter_mut() {
        if definition.exemplar.is_none() {
            definition.exemplar = catalogs.get::<Exemplar>(&definition.path);
        }
        let Some(exemplar) = definition.exemplar.clone() else {
            continue;
        };
        let state = server.load_state(&exemplar);
        if state.is_failed() {
            error!("Item [{}] did not load", definition.path);
            commands.entity(entity).remove::<ResolveDefinition>();
        } else if state.is_loaded() {
            commands
                .entity(entity)
                .remove::<ResolveDefinition>()
                .queue(UpdateAspects {
                    exemplar,
                    finish: DefinitionResolved,
                });
        }
    }
}

/// Starts loading the category of each definition just given its `Item`, which the inventory groups
/// it by. The catalog stays loaded once asked for.
pub(crate) fn load_categories(
    definitions: Query<&Item, (With<ItemDefinition>, Changed<Item>)>,
    mut catalogs: CatalogServer,
) {
    for item in &definitions {
        if !item.category.0.is_empty() {
            catalogs.get::<ItemCategory>(&item.category.0);
        }
    }
}

/// Resolves again each definition whose exemplar, or one it extends, changed: edited, or reloaded
/// from its file.
pub(crate) fn resolve_changed_definitions(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Exemplar>>,
    definitions: Query<(Entity, &ItemDefinition)>,
    exemplars: Res<Assets<Exemplar>>,
) {
    let changed: Vec<AssetId<Exemplar>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    for (entity, definition) in &definitions {
        let Some(exemplar) = &definition.exemplar else {
            continue;
        };
        if changed
            .iter()
            .any(|&id| Exemplar::chain_contains(&exemplars, exemplar.id(), id))
        {
            commands.entity(entity).insert(ResolveDefinition);
        }
    }
}

/// Settles the entries of each definition just resolved against its aspects.
pub(crate) fn settle_resolved_definitions(world: &mut World) {
    let resolved: Vec<Entity> = world
        .query_filtered::<Entity, (With<ItemDefinition>, With<DefinitionResolved>)>()
        .iter(world)
        .collect();
    for definition in resolved {
        world.entity_mut(definition).remove::<DefinitionResolved>();
        settle_definition(world, definition);
    }
}

/// Settles the entries of `definition`, just resolved: each gets the state its aspects now have,
/// and one holding more than a stack now may is split, the rest going into new entries in its
/// container. A definition that stacks and has state is an error: it holds one per entry.
fn settle_definition(world: &mut World, definition: Entity) {
    let path = world
        .get::<ItemDefinition>(definition)
        .map_or_else(String::new, |definition| definition.path.clone());
    if world.get::<Stackable>(definition).is_some() && has_state(world, definition) {
        error!("Item [{path}] is Stackable and has state; it holds one per entry");
    }
    let limit = stack_limit(world, definition);
    let entries: Vec<(Entity, u32, Option<Entity>)> = world
        .query::<(Entity, &ItemType, &StackCount, Option<&ContainedBy>)>()
        .iter(world)
        .filter(|(_, item_type, _, _)| item_type.0 == definition)
        .map(|(entry, _, count, container)| (entry, count.0, container.map(|c| c.0)))
        .collect();
    for (entry, count, container) in entries {
        settle_entry(world, entry);
        if count <= limit {
            continue;
        }
        let Some(container) = container else {
            continue;
        };
        warn!("Item [{path}]: an entry of {count} splits into stacks of {limit}");
        world.entity_mut(entry).insert(StackCount(limit));
        let mut left = count - limit;
        while left > 0 {
            let split = left.min(limit);
            spawn_entry(world, container, definition, split);
            left -= split;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::ecs::system::EntityCommand;

    use super::*;

    /// Resolves `definition` from `exemplar` and settles its entries, as the systems do once the
    /// exemplar has loaded.
    pub(crate) fn resolve(world: &mut World, definition: Entity, exemplar: &Handle<Exemplar>) {
        world
            .get_mut::<ItemDefinition>(definition)
            .unwrap()
            .exemplar = Some(exemplar.clone());
        world.entity_mut(definition).remove::<ResolveDefinition>();
        UpdateAspects {
            exemplar: exemplar.clone(),
            finish: DefinitionResolved,
        }
        .apply(world.entity_mut(definition));
        settle_resolved_definitions(world);
    }
}
