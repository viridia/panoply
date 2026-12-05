//! The system menu, which Escape opens in play: Resume, and Quit, which asks first.

use bevy::{
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    ui_widgets::{Activate, RequestClose},
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, QuitRequest};

use crate::{styles::ColumnDialogStyle, CloseDialogExt, ConfirmDialog, Confirmed, DialogButton};

/// Opens the system menu.
#[derive(InputAction)]
#[action(path = "game_menu.open_system_menu", output = bool, intent = Button)]
pub struct OpenSystemMenu;

/// The game's menus, in play. Above the app's commands, so that in play Escape opens the system
/// menu rather than quitting.
#[derive(InputContext)]
#[context(path = "game_menu", tick = Render, priority = 10)]
pub struct GameMenuControl;

/// The system menu's root.
#[derive(Component, Default, Clone)]
struct SystemMenu;

pub(crate) struct SystemMenuPlugin;

impl Plugin for SystemMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_context::<GameMenuControl>(|context| {
            context.active_in_state(GameMode::Play);
            context.bind::<OpenSystemMenu>(KeyCode::Escape).consume();
        })
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Name::new("GameMenuControl"), GameMenuControl));
        })
        .add_systems(Update, open_system_menu);
    }
}

/// While a dialog is open it takes every key, so Escape closes it instead; while it closes, the
/// menu stays and is not opened again.
fn open_system_menu(
    input: ContextActions<GameMenuControl>,
    menus: Query<(), With<SystemMenu>>,
    mut commands: Commands,
) {
    if input.fired::<OpenSystemMenu>() && menus.is_empty() {
        commands.spawn_scene(system_menu());
    }
}

fn system_menu() -> impl Scene {
    bsn! {
        @ColumnDialogStyle {
            @contents: {Box::new(system_menu_buttons()) as Box<dyn SceneList>},
        }
        #SystemMenu
        SystemMenu
        on(close_requested)
    }
}

fn system_menu_buttons() -> impl SceneList {
    bsn_list! {
        @DialogButton { @caption: {String::from("Resume")} }
        #Resume
        on(resume)
        --
        @DialogButton { @caption: {String::from("Quit")} }
        #Quit
        on(ask_to_quit)
    }
}

fn quit_confirmation() -> impl Scene {
    bsn! {
        @ConfirmDialog {
            @message: {String::from("Quit the game?")},
            @cancel: {String::from("Cancel")},
            @confirm: {String::from("Quit")},
        }
        #QuitConfirmation
        on(close_requested)
        on(quit)
    }
}

fn resume(activate: On<Activate>, mut commands: Commands) {
    commands.trigger(RequestClose {
        source: activate.event_target(),
    });
}

/// The confirmation replaces the menu, so cancelling it returns to play.
fn ask_to_quit(activate: On<Activate>, mut commands: Commands) {
    commands.trigger(RequestClose {
        source: activate.event_target(),
    });
    commands.spawn_scene(quit_confirmation());
}

fn quit(_confirmed: On<Confirmed>, mut requests: MessageWriter<QuitRequest>) {
    requests.write(QuitRequest);
}

/// Observes a dialog's root, where its `RequestClose` arrives.
fn close_requested(close: On<RequestClose>, mut commands: Commands) {
    commands.entity(close.event_target()).close_dialog();
}
