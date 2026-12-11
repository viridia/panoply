//! What a fixture or actor holds as it spawns (`docs/items.md`, Saving): its `StartingContents`,
//! put into its `Contents` once every item it names has resolved.

use std::collections::BTreeMap;

use bevy::prelude::*;
use panoply_exemplar::{annotations::AspectIcon, *};
use serde::{Deserialize, Serialize};

use crate::{
    definition::{item_definition, ResolveDefinition},
    stack::{add_items, Contents},
};

/// What an actor, fixture or wall holds as it spawns: a count of each item, by its exemplar's path
/// (`file#Label`). An instance's replaces its exemplar's whole.
#[derive(Component, Debug, Reflect, Clone, Default, PartialEq, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/box.png"))]
pub struct StartingContents(pub BTreeMap<String, u32>);

impl NativeAspect for StartingContents {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        matches!(
            kind,
            InstanceKind::Actor | InstanceKind::Fixture | InstanceKind::Wall
        )
    }
}

/// Marks a container whose `StartingContents` changed, until its contents are filled from them.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub(crate) struct FillContents;

/// The `StartingContents` a container's contents were last filled from, so that reattaching the
/// same ones, as any edit to its aspects does, leaves what play changed.
#[derive(Component)]
pub(crate) struct FilledFrom(StartingContents);

/// Marks each container whose `StartingContents` changed or went, for filling.
pub(crate) fn mark_changed_contents(
    mut commands: Commands,
    changed: Query<Entity, Changed<StartingContents>>,
    mut removed: RemovedComponents<StartingContents>,
) {
    for container in changed.iter().chain(removed.read()) {
        if let Ok(mut entity) = commands.get_entity(container) {
            entity.try_insert(FillContents);
        }
    }
}

/// Fills each marked container's contents from its `StartingContents`, replacing what it held,
/// once every item they name has resolved; a container whose items are still loading waits. One
/// whose `StartingContents` went is emptied. Unless they differ from those it was last filled
/// from, it is left as it is.
pub(crate) fn fill_starting_contents(world: &mut World) {
    let marked: Vec<(Entity, Option<StartingContents>)> = world
        .query_filtered::<(Entity, Option<&StartingContents>), With<FillContents>>()
        .iter(world)
        .map(|(container, starting)| (container, starting.cloned()))
        .collect();
    for (container, starting) in marked {
        let filled = world.get::<FilledFrom>(container).map(|filled| &filled.0);
        if filled == starting.as_ref() {
            world.entity_mut(container).remove::<FillContents>();
            continue;
        }
        let items = match &starting {
            Some(starting) => resolved(world, starting),
            None => Some(Vec::new()),
        };
        let Some(items) = items else {
            continue;
        };
        empty(world, container);
        for (path, definition, count) in items {
            if let Err(err) = add_items(world, container, definition, count) {
                error!("Cannot put {count} of {path} in a container: {err}");
            }
        }
        let mut entity = world.entity_mut(container);
        entity.remove::<FillContents>();
        match starting {
            Some(starting) => entity.insert(FilledFrom(starting)),
            None => entity.remove::<FilledFrom>(),
        };
    }
}

/// Each item `starting` names with a count, with its definition, once all have resolved; `None`
/// while any is still loading. An item whose exemplar failed to load is logged and left out.
fn resolved(world: &mut World, starting: &StartingContents) -> Option<Vec<(String, Entity, u32)>> {
    let mut items = Vec::new();
    let mut waiting = false;
    for (path, &count) in starting.0.iter().filter(|(_, &count)| count > 0) {
        let definition = item_definition(world, path);
        let entity = world.entity(definition);
        // Neither resolved nor resolving: its exemplar failed to load, which
        // `resolve_definitions` logged.
        if entity.contains::<OwnedAspects>() {
            items.push((path.clone(), definition, count));
        } else if entity.contains::<ResolveDefinition>() {
            waiting = true;
        }
    }
    (!waiting).then_some(items)
}

/// Despawns every entry `container` holds.
fn empty(world: &mut World, container: Entity) {
    let entries: Vec<Entity> = world
        .get::<Contents>(container)
        .map(|contents| contents.iter().collect())
        .unwrap_or_default();
    for entry in entries {
        world.despawn(entry);
    }
}
