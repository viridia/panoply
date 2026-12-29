//! Dialogue ([dialogue.md](../../../docs/dialogue.md)): sets read from `*.dialogue.md` files and
//! checked as they load, and conversations with actors on them, opened by the `Conversation`
//! goal.

mod aspect;
mod controller;
pub mod format;
mod goal;
mod pacing;
mod remark;
mod roles;
mod screen;
mod set;

use bevy::prelude::*;
use panoply_core::{GameMode, GameScreen, ResetWorld, ScreenExempt};
use panoply_saga::{SagaHost, SagaHostBuilder};

pub use aspect::{DialogueSetRef, Dialogues};
pub use controller::{
    choose, choose_exit, end_conversation, next_line, open_conversation, ConversationChanged,
    ConversationEnded, DialogueMemory, OpenConversation, ShownOption,
};
pub use goal::{Conversation, ConversationState};
pub use pacing::{reading_time, DialogueControl, DialogueSettings, SkipLine};
pub use remark::{Speak, SpeakState, SpeechFloor, Unfinished, FLOOR_PAUSE, REMARK_COOLDOWN};
pub use screen::{ConversationCard, ConversationContents, ConversationDialog, OptionButton};
pub use set::{
    compile_sets, read_sets, DialogueFile, DialogueLoader, DialogueLoaderError, DialogueOption,
    DialogueSet, DialogueState, Remark,
};

/// Editing frees the floor, dropping a remark it was finishing: the voices' resets as play ends
/// leave theirs to it.
fn clear_floor(mut floor: ResMut<SpeechFloor>) {
    *floor = SpeechFloor::default();
}

/// Resetting the world cuts off whoever is speaking, and forgets what has been said. In that order:
/// ending a conversation gives up the floor it held, which writes when it is next free.
fn reset_dialogue(world: &mut World) {
    end_conversation(world);
    world.insert_resource(SpeechFloor::default());
    world.insert_resource(DialogueMemory::default());
}

/// Dialogue sets, the `Dialogues` aspect, the `Conversation` and `Speak` goals, the speech floor
/// and the conversation's screen. Add it after `PanoplyGoalsPlugin`.
pub struct PanoplyDialoguePlugin;

impl Plugin for PanoplyDialoguePlugin {
    fn build(&self, app: &mut App) {
        match app.world_mut().get_resource_mut::<SagaHostBuilder>() {
            Some(mut host) => {
                host.0.add_goal::<Conversation>("Conversation");
                host.0.add_goal::<Speak>("Speak");
            }
            None => error!("PanoplyDialoguePlugin needs SagaPlugin added before it"),
        }
        let host = app.world().resource::<SagaHost>().clone();
        app.init_asset::<DialogueFile>()
            .init_asset::<DialogueSet>()
            .register_asset_loader(DialogueLoader { host })
            .register_type::<DialogueSetRef>()
            .register_type::<Dialogues>()
            .register_type::<Conversation>()
            .register_type::<ConversationState>()
            .register_type::<Speak>()
            .register_type::<SpeakState>()
            .register_type::<ScreenExempt>()
            .init_resource::<DialogueMemory>()
            .init_resource::<SpeechFloor>()
            .add_systems(
                Update,
                (
                    remark::finish_remarks.run_if(in_state(GameScreen::None)),
                    remark::show_remark,
                )
                    .chain(),
            )
            .add_systems(Update, roles::load_role_lines)
            .add_systems(OnEnter(GameMode::Edit), clear_floor)
            .add_observer(|_: On<ResetWorld>, mut commands: Commands| {
                commands.queue(reset_dialogue);
            })
            .add_plugins((screen::ConversationScreenPlugin, pacing::PacingPlugin));
    }
}
