//! The system menu, which Escape opens in play: Resume, New Game, and Quit, which asks first.

use bevy::{
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    ui_widgets::{Activate, RequestClose},
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, GameScreen, QuitRequest, ResetWorld};

use crate::{
    styles::ColumnDialogStyle, CloseDialogExt, ConfirmDialog, Confirmed, DialogButton, DialogStart,
    ScreenDialog,
};

/// Opens the system menu.
#[derive(InputAction)]
#[action(path = "game_menu.open_system_menu", output = bool, intent = Button)]
pub struct OpenSystemMenu;

/// The game's menus, in play. Above the app's commands, so that in play Escape opens the system
/// menu rather than quitting.
#[derive(InputContext)]
#[context(path = "game_menu", tick = Render, priority = 10)]
pub struct GameMenuControl;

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
        .add_systems(Update, open_system_menu.run_if(in_state(GameScreen::None)));
    }
}

/// Only with no screen open: an open dialog takes every key, so Escape closes it instead, and one
/// closing holds its screen until it has faded.
fn open_system_menu(input: ContextActions<GameMenuControl>, mut commands: Commands) {
    if input.fired::<OpenSystemMenu>() {
        commands.spawn_scene(system_menu());
    }
}

fn system_menu() -> impl Scene {
    bsn! {
        @ColumnDialogStyle {
            @contents: {Box::new(system_menu_buttons()) as Box<dyn SceneList>},
        }
        #SystemMenu
        ScreenDialog({GameScreen::SystemMenu})
        on(close_requested)
    }
}

fn system_menu_buttons() -> impl SceneList {
    bsn_list! {
        @DialogButton { @caption: {String::from("Resume")} }
        #Resume
        DialogStart
        on(resume)
        --
        @DialogButton { @caption: {String::from("New Game")} }
        #NewGame
        on(new_game)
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
        ScreenDialog({GameScreen::QuitConfirmation})
        on(close_requested)
        on(quit)
    }
}

fn resume(activate: On<Activate>, mut commands: Commands) {
    commands.trigger(RequestClose {
        source: activate.event_target(),
    });
}

/// Resets the world around the player where they stand, for testing, without asking first. The reset
/// closes the menu.
///
/// TODO(X287): goes once a main menu starts games.
fn new_game(_activate: On<Activate>, mut commands: Commands) {
    commands.trigger(ResetWorld);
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
