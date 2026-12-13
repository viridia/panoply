//! A container's entries as rows list them, the player's in the character menu and a chest's on
//! the container screen.

use bevy::{
    prelude::*,
    scene::{bsn_list, SceneList},
};
use panoply_exemplar::{interactions_of, Exemplar, OwnedAspects, ScriptedInteraction};
use panoply_game_ui::PANEL_EDGE;
use panoply_items::{
    Contents, Item, ItemCategory, ItemDefinition, ItemSound, ItemType, StackCount,
};
use panoply_saga::SagaHost;

/// An entry, as its row shows it.
pub(crate) struct RowData {
    pub(crate) entry: Entity,
    /// The category's order and name.
    pub(crate) category: (i32, String),
    pub(crate) name: String,
    pub(crate) count: u32,
    pub(crate) icon: String,
    pub(crate) description: String,
    /// What it plays moving into or out of the player's inventory: its `ItemSound`, else its
    /// category's; empty if neither names one.
    pub(crate) sound: String,
    /// The interactions its item offers now.
    pub(crate) interactions: Vec<ScriptedInteraction>,
}

/// The entries `container` holds, by name.
pub(crate) fn entry_rows(world: &mut World, container: Entity) -> Vec<RowData> {
    let entries: Vec<Entity> = world
        .get::<Contents>(container)
        .map(|contents| contents.iter().collect())
        .unwrap_or_default();
    let host = world.resource::<SagaHost>().clone();
    let server = world.resource::<AssetServer>();
    let exemplars = world.resource::<Assets<Exemplar>>();
    let categories = world.resource::<Assets<ItemCategory>>();
    let mut rows: Vec<RowData> = entries
        .into_iter()
        .filter_map(|entry| {
            let &ItemType(definition) = world.get::<ItemType>(entry)?;
            let count = world.get::<StackCount>(entry).map_or(1, |count| count.0);
            let item = world.get::<Item>(definition).cloned().unwrap_or_default();
            let path = world.get::<ItemDefinition>(definition)?;
            let name = path
                .exemplar()
                .and_then(|exemplar| Exemplar::display_name_of(exemplars, exemplar))
                .unwrap_or_else(|| path.path().rsplit('#').next().unwrap_or_default().into());
            let category = ItemCategory::at(server, categories, &item.category.0);
            let own_sound = world
                .get::<ItemSound>(definition)
                .map(|sound| sound.0 .0.clone())
                .filter(|sound| !sound.is_empty());
            let sound = own_sound
                .or_else(|| category.map(|category| category.sound.0.clone()))
                .unwrap_or_default();
            let category = category.map_or((i32::MAX, "Other".into()), |category| {
                (category.order, category.name.clone())
            });
            let interactions = world
                .get::<OwnedAspects>(definition)
                .map(|aspects| {
                    interactions_of(aspects)
                        .filter(|interaction| interaction.enabled(world, host.get(), entry))
                        .collect()
                })
                .unwrap_or_default();
            Some(RowData {
                entry,
                category,
                name,
                count,
                icon: item.icon.0,
                description: item.description,
                sound,
                interactions,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

/// The item's icon, `height` high, centred in a square box of side `side`, or the box's outline
/// where it has none.
pub(crate) fn item_icon(icon: &str, side: f32, height: f32) -> Box<dyn SceneList> {
    if icon.is_empty() {
        return Box::new(bsn_list! {
            Node {
                width: px(side),
                height: px(side),
                border: UiRect::all(px(1)),
            }
            BorderColor::all(PANEL_EDGE)
        });
    }
    let image = icon.to_owned();
    Box::new(bsn_list! {
        Node {
            width: px(side),
            height: px(side),
            flex_shrink: 0.,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            Node { height: px(height) }
            ImageNode { image: image }
        ]
    })
}

/// A count after the name, when more than one.
pub(crate) fn count_text(count: u32) -> String {
    if count > 1 {
        format!("\u{d7}{count}")
    } else {
        String::new()
    }
}
