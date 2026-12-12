//! Item categories, catalog entries (`*.item_category.json`, D90): how the inventory groups items,
//! the sound they make by default, and whether the player may dispose of them.

use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::CatalogEntry;

/// A category of items, as weapons or quest items are.
#[derive(Asset, Reflect, Clone, Debug)]
#[reflect(Default, @DisplayName("Item category"))]
pub struct ItemCategory {
    /// What the inventory calls it.
    #[reflect(@DisplayName("Name"))]
    pub name: String,
    /// Where it comes in the inventory: lower first.
    #[reflect(@DisplayName("Order"))]
    pub order: i32,
    /// The icon's path from the assets folder.
    #[reflect(@DisplayName("Icon"))]
    pub icon: String,
    /// The sound its items make moving into or out of the player's inventory, unless an item's
    /// `ItemSound` names its own: a path from the assets folder.
    #[reflect(@DisplayName("Sound"))]
    pub sound: String,
    /// Whether the player may sell, drop or destroy its items. Scripts may, whatever it says.
    #[reflect(@DisplayName("Disposable"))]
    pub disposable: bool,
}

impl Default for ItemCategory {
    fn default() -> Self {
        Self {
            name: String::new(),
            order: 0,
            icon: String::new(),
            sound: String::new(),
            disposable: true,
        }
    }
}

impl CatalogEntry for ItemCategory {
    const EXTENSION: &'static str = "item_category.json";
}

impl ItemCategory {
    /// The category at `path` (`file#Label`), if its catalog has loaded.
    pub fn at<'a>(
        server: &AssetServer,
        categories: &'a Assets<ItemCategory>,
        path: &str,
    ) -> Option<&'a ItemCategory> {
        categories.iter().find_map(|(id, category)| {
            let found = server.get_path(id)?;
            (found.to_string() == path).then_some(category)
        })
    }
}

#[cfg(test)]
mod tests {
    use bevy::reflect::TypeRegistry;
    use panoply_exemplar::read_entries;
    use panoply_saga::FormulaQueue;

    use super::*;

    /// The categories as the loader reads them from `assets/catalog/items.item_category.json`:
    /// faery's item types, of which only quest items may not be disposed of.
    #[test]
    fn the_categories_read() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/catalog/items.item_category.json");
        let mut registry = TypeRegistry::new();
        registry.register::<ItemCategory>();
        let categories: Vec<(String, ItemCategory)> = read_entries(
            &std::fs::read(file).unwrap(),
            &registry,
            &mut FormulaQueue::default(),
        )
        .unwrap();
        assert_eq!(categories.len(), 8);
        let kept: Vec<&str> = categories
            .iter()
            .filter(|(_, category)| !category.disposable)
            .map(|(label, _)| label.as_str())
            .collect();
        assert_eq!(kept, ["Quest"]);
    }
}
