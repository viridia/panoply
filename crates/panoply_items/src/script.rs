//! What scripts ask of a container's items, and do to them. An item is named by its exemplar's
//! path, `file#Label`, and matched exactly: one that extends it is another item.

use bevy::prelude::*;
use panoply_exemplar::OwnedAspects;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    definition::{item_definition, ItemDefinition, ItemDefinitions, ResolveDefinition},
    stack::{add_items, remove_items, Contents, ItemType},
};

/// Items given to a container before their definitions resolved, each with its count.
#[derive(Component, Debug, Default)]
pub(crate) struct WaitingGifts(Vec<(Entity, u32)>);

/// Adds to the host `has_item(holder, item)`, whether a container, such as an actor, holds any of
/// an item; and, for effects to call, `give_item(holder, item, count)`, which creates the items in
/// it, and `take_item(holder, item, count)`, which destroys them. Neither moves an item from one
/// holder to another: a quest item exists only while the player has it, so the character who gives
/// it or is handed it never holds it, and a save need not record that they do.
pub fn add_item_functions(host: &mut HostState) {
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    let holder_and_item = || {
        vec![
            param("holder", ExprType::Entity),
            param("item", ExprType::String),
        ]
    };
    let with_count = || {
        let mut params = holder_and_item();
        params.push(param("count", ExprType::I32));
        params
    };
    host.add_function("has_item", has_item, holder_and_item(), ExprType::Boolean);
    host.add_command("give_item", give_item_command, with_count());
    host.add_command("take_item", take_item_command, with_count());
}

fn has_item(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let holder: Entity = ctx.arg()?;
    let item: String = ctx.arg()?;
    // Both reads are made whatever the first finds, so that a formula false for want of either
    // runs again once it is there.
    let definition = ctx
        .resource::<ItemDefinitions>()
        .and_then(|definitions| definitions.get(&item));
    let contents = ctx.component::<Contents>(holder);
    let held = match (definition, contents) {
        (Some(definition), Some(contents)) => contents
            .iter()
            .any(|entry| ctx.component::<ItemType>(entry) == Some(&ItemType(definition))),
        _ => false,
    };
    ctx.ret(held)
}

fn give_item_command(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let holder: Entity = ctx.arg()?;
    let item: String = ctx.arg()?;
    let count: i32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| give_item(world, holder, &item, count))
}

fn take_item_command(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let holder: Entity = ctx.arg()?;
    let item: String = ctx.arg()?;
    let count: i32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| take_item(world, holder, &item, count))
}

/// Gives `holder` the items at once if their definition has resolved, or else leaves them waiting
/// for it.
fn give_item(world: &mut World, holder: Entity, item: &str, count: i32) {
    let Some(count) = checked_count("give_item", item, count) else {
        return;
    };
    if world.get_entity(holder).is_err() {
        error!("give_item: {holder}, to be given {item}, is gone");
        return;
    }
    let definition = item_definition(world, item);
    world
        .entity_mut(holder)
        .entry::<WaitingGifts>()
        .or_default()
        .into_mut()
        .0
        .push((definition, count));
    hand_over(world, holder);
}

/// Takes the items from `holder`, or as many as it has, with a warning if they are too few.
fn take_item(world: &mut World, holder: Entity, item: &str, count: i32) {
    let Some(count) = checked_count("take_item", item, count) else {
        return;
    };
    let taken = match world.resource::<ItemDefinitions>().get(item) {
        Some(definition) => remove_items(world, holder, definition, count),
        None => 0,
    };
    if taken < count {
        warn!("take_item: {holder} had {taken} of the {count} {item} to take");
    }
}

/// `count`, if it is one or more; an error is logged if not.
fn checked_count(command: &str, item: &str, count: i32) -> Option<u32> {
    let checked = u32::try_from(count).ok().filter(|&count| count > 0);
    if checked.is_none() {
        error!("{command}: {count} is no number of {item}");
    }
    checked
}

/// Hands over each waiting gift whose definition has resolved.
pub(crate) fn hand_over_gifts(world: &mut World) {
    let holders: Vec<Entity> = world
        .query_filtered::<Entity, With<WaitingGifts>>()
        .iter(world)
        .collect();
    for holder in holders {
        hand_over(world, holder);
    }
}

/// Puts into `holder` its waiting gifts whose definitions have resolved, leaving the rest waiting.
/// One whose exemplar failed to load is logged and dropped.
fn hand_over(world: &mut World, holder: Entity) {
    let Some(WaitingGifts(gifts)) = world.entity_mut(holder).take::<WaitingGifts>() else {
        return;
    };
    let mut waiting = Vec::new();
    for (definition, count) in gifts {
        let entity = world.entity(definition);
        if entity.contains::<OwnedAspects>() {
            if let Err(err) = add_items(world, holder, definition, count) {
                error!("give_item: {err}");
            }
        } else if entity.contains::<ResolveDefinition>() {
            waiting.push((definition, count));
        } else {
            let path = entity.get::<ItemDefinition>().map(ItemDefinition::path);
            error!(
                "give_item: {} did not load, for {holder}",
                path.unwrap_or("an item")
            );
        }
    }
    if !waiting.is_empty() {
        world.entity_mut(holder).insert(WaitingGifts(waiting));
    }
}
