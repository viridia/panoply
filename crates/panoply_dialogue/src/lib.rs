//! Dialogue ([dialogue.md](../../../docs/dialogue.md)): sets read from `*.dialogue.md` files and
//! checked as they load, and conversations with actors on them, opened by the `Conversation`
//! goal.

mod aspect;
mod controller;
pub mod format;
mod goal;
mod pacing;
mod screen;
mod set;

use bevy::prelude::*;
use panoply_core::ScreenExempt;
use panoply_saga::{SagaHost, SagaHostBuilder};

pub use aspect::Dialogues;
pub use controller::{
    choose, choose_exit, end_conversation, next_line, open_conversation, ConversationChanged,
    ConversationEnded, DialogueMemory, OpenConversation, ShownOption,
};
pub use goal::{Conversation, ConversationState};
pub use pacing::{reading_time, DialogueControl, DialogueSettings, SkipLine};
pub use screen::{ConversationCard, ConversationContents, ConversationDialog, OptionButton};
pub use set::{
    read_sets, DialogueFile, DialogueLoader, DialogueLoaderError, DialogueOption, DialogueSet,
    DialogueState,
};

/// Dialogue sets, the `Dialogues` aspect, the `Conversation` goal and its screen. Add it after
/// `PanoplyGoalsPlugin`.
pub struct PanoplyDialoguePlugin;

impl Plugin for PanoplyDialoguePlugin {
    fn build(&self, app: &mut App) {
        match app.world_mut().get_resource_mut::<SagaHostBuilder>() {
            Some(mut host) => host.0.add_goal::<Conversation>("Conversation"),
            None => error!("PanoplyDialoguePlugin needs SagaPlugin added before it"),
        }
        let host = app.world().resource::<SagaHost>().clone();
        app.init_asset::<DialogueFile>()
            .init_asset::<DialogueSet>()
            .register_asset_loader(DialogueLoader { host })
            .register_type::<Dialogues>()
            .register_type::<Conversation>()
            .register_type::<ConversationState>()
            .register_type::<ScreenExempt>()
            .init_resource::<DialogueMemory>()
            .add_plugins((screen::ConversationScreenPlugin, pacing::PacingPlugin));
    }
}
