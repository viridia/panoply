//! The native aspects of an item exemplar (`docs/items.md`, Aspects). Each is config, held by the
//! item's definition and read by its entries through it.

use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::{
    annotations::{AspectIcon, Multiline},
    *,
};
use serde::{Deserialize, Serialize};

use crate::category::ItemCategory;

/// What every item has: the category the inventory lists it under, its icon there, and what the
/// inventory says of it.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/package-open.png"))]
#[serde(default)]
pub struct Item {
    #[reflect(@DisplayName("Category"))]
    pub category: EntryRef<ItemCategory>,
    #[reflect(@DisplayName("Icon"))]
    pub icon: IconFile,
    /// Shown in the inventory while the item's row is pointed at or has focus. Left out of a file
    /// when empty.
    #[reflect(@DisplayName("Description"), @Multiline)]
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl NativeAspect for Item {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Item
    }
}

/// An item that stacks: one entry holds up to `max` of it. An item without it holds one per
/// entry.
#[derive(Component, Debug, Reflect, Clone, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/blocks.png"))]
#[serde(default)]
pub struct Stackable {
    /// The most one entry holds.
    #[reflect(@DisplayName("Most per stack"))]
    pub max: u32,
}

impl Default for Stackable {
    fn default() -> Self {
        Self { max: 20 }
    }
}

impl NativeAspect for Stackable {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Item
    }
}

/// The sound the item makes moving into or out of the player's inventory, in place of its
/// category's.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/volume-2.png"))]
pub struct ItemSound(pub SoundFile);

impl NativeAspect for ItemSound {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Item
    }
}

/// The sound of a blow with the item landing on somebody, in place of the skill's.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/volume-2.png"))]
pub struct StrikeSound(pub SoundFile);

impl NativeAspect for StrikeSound {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Item
    }
}

/// The item's model: a `file#Scene` path to a named scene of a props glTF.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/gem.png"))]
pub struct ItemModel(pub String);

impl NativeAspect for ItemModel {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Item
    }
}

/// Where the item is held.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/backpack.png"))]
pub struct EquipSlot {
    /// The name of the bone its model attaches to (R14).
    pub slot: String,
    /// Another slot it takes up, empty while it is held, as a bow or a broom takes both hands.
    #[reflect(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excludes: Option<String>,
}

impl NativeAspect for EquipSlot {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Item
    }
}
