//! What an actor can say: its dialogue sets.

use bevy::{asset::LoadContext, prelude::*};
use panoply_actors::Talk;
use panoply_exemplar::{annotations::AspectIcon, InstanceKind, NativeAspect, ReflectAspect};
use serde::{Deserialize, Serialize};

use crate::DialogueSet;

/// A field naming a dialogue set, as `dialogue/x.dialogue.md#Label` (D45): written as that bare
/// string, and chosen in the editor from the sets in `dialogue/`.
#[derive(Debug, Reflect, Clone, Default, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
pub struct DialogueSetRef(pub String);

/// The dialogue sets an actor draws on in conversation, in order: options pool in this order, and
/// a later set's intro comes before an earlier's. Those of the quests it plays a role in follow.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Component, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/message-circle.png"))]
#[serde(default)]
pub struct Dialogues {
    pub sets: Vec<DialogueSetRef>,
    /// The sets, loaded with the catalog that names them.
    #[reflect(ignore)]
    #[serde(skip)]
    pub handles: Vec<Handle<DialogueSet>>,
}

impl NativeAspect for Dialogues {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn attach_state(&self, entity: &mut EntityWorldMut) {
        if !entity.contains::<Talk>() {
            entity.insert(Talk::default());
        }
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Actor
    }

    fn load_dependencies(&mut self, _label: &str, load_context: &mut LoadContext) {
        self.handles = self
            .sets
            .iter()
            .filter(|set| !set.0.is_empty())
            .map(|set| load_context.load(&set.0))
            .collect();
    }
}
