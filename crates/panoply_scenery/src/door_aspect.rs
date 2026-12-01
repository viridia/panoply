use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::{annotations::AspectIcon, *};
use serde::{Deserialize, Serialize};

/// A wall tile or fixture that opens and shuts, such as a door or a gate: whether it starts open;
/// an instance that does overrides its exemplar's with its own. A scripted aspect decides how it is
/// worked (`ManualDoor`, by hand); a door with none opens only when something else writes its
/// state, such as a mechanism.
#[derive(Component, Debug, Reflect, Clone, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/door-closed.png"))]
#[serde(default)]
pub struct Door {
    /// True if an instance starts open.
    #[reflect(@DisplayName("Open"))]
    pub open: bool,
    /// True if actors' routes may open it when shut and unlocked, as an NPC does on its way,
    /// shutting it behind; false for a door worked only by a mechanism, or by the player alone.
    /// Its scripted aspect's interactions are the player's, and routes do not read them.
    #[reflect(@DisplayName("Routes open"))]
    pub routes_open: bool,
}

impl Default for Door {
    fn default() -> Self {
        Self {
            open: false,
            routes_open: true,
        }
    }
}

impl NativeAspect for Door {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Fixture || kind == InstanceKind::Wall
    }

    fn attach_state(&self, entity: &mut EntityWorldMut) {
        entity.insert_if_new(DoorState { open: self.open });
    }

    /// Whether it is open.
    fn has_state(&self) -> bool {
        true
    }
}

/// Whether a door is open now, or opening: native, since routing reads it (D105), and written by
/// scripts as `self.door.open`. Kept apart from [`Door`] so that reapplying aspects leaves it as
/// it was. Play state, which a save holds.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Component, Default, Serialize, Deserialize)]
pub struct DoorState {
    /// True while open or opening.
    pub open: bool,
}
