//! Items, as designed in `docs/items.md`: each item exemplar spawned once as a definition holding
//! its aspects' config, and what a container holds as entries, each a stack of one item with its
//! own state, reading the rest through its definition (D174).

use bevy::prelude::*;
use panoply_exemplar::CatalogEntryAppExt;
use panoply_saga::SagaHostBuilder;

mod aspects;
mod category;
mod definition;
mod save;
mod script;
mod stack;
mod starting;
#[cfg(test)]
mod tests;

pub use aspects::{EquipSlot, Item, ItemModel, ItemSound, Stackable, StrikeSound};
pub use category::ItemCategory;
pub use definition::{item_definition, ItemDefinition, ItemDefinitions};
pub use save::{restore_contents, save_contents, EntryExtras, ItemTypeTable, SavedEntry};
pub use script::add_item_functions;
pub use stack::{
    add_items, entries_of, move_entry, remove_items, stack_limit, ContainedBy, Contents, ItemType,
    StackCount,
};
pub use starting::StartingContents;

pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.register_catalog_entry::<ItemCategory>()
            .register_type::<Item>()
            .register_type::<Stackable>()
            .register_type::<ItemSound>()
            .register_type::<StrikeSound>()
            .register_type::<ItemModel>()
            .register_type::<EquipSlot>()
            .register_type::<ItemType>()
            .register_type::<StackCount>()
            .register_type::<ContainedBy>()
            .register_type::<Contents>()
            .register_type::<StartingContents>()
            .init_resource::<ItemDefinitions>()
            .add_systems(
                Update,
                (
                    definition::resolve_changed_definitions,
                    starting::mark_changed_contents,
                    // Before resolving, so that a definition a fill asks for starts resolving
                    // the same frame.
                    starting::fill_starting_contents,
                    definition::resolve_definitions,
                    definition::settle_resolved_definitions,
                    script::hand_over_gifts,
                    definition::load_categories,
                )
                    .chain(),
            );
        app.world_mut()
            .register_disabling_component::<ItemDefinition>();
        let host = &mut app.world_mut().resource_mut::<SagaHostBuilder>().0;
        host.set_read_through(read_through_definition);
        add_item_functions(host);
    }
}

/// Where a script's read of an entry goes when the entry lacks what it reads: its definition.
fn read_through_definition(world: &World, entity: Entity) -> Option<Entity> {
    world.get::<ItemType>(entity).map(|item_type| item_type.0)
}
