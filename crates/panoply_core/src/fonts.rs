//! The game UI's fonts: dialogs, menus, signs. The editor uses feathers' own.

use bevy::{
    asset::{AssetServer, Handle},
    prelude::{FromWorld, Resource, World},
    text::Font,
};

/// The family name of the game UI's font, for `FontSource::Family`. Text naming it renders once the
/// font has loaded.
pub const GAME_UI_FONT: &str = "Corath";

/// The family name of the carved serif that signs and plaques are lettered in.
pub const CARVED_FONT: &str = "Cinzel";

/// Holds the game UI's fonts, so that they stay loaded and their families stay registered.
#[derive(Resource)]
pub(crate) struct GameFonts {
    _ui: Handle<Font>,
    _carved: Handle<Font>,
}

impl FromWorld for GameFonts {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            _ui: assets.load("fonts/Corath/Corath-Regular.ttf"),
            _carved: assets.load("fonts/Cinzel/Cinzel-VariableFont_wght.ttf"),
        }
    }
}
