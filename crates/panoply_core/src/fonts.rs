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

/// The family name of a book's titles and headings; its text is in [`GAME_UI_FONT`].
pub const BOOK_HEADING_FONT: &str = "Fondamento";

/// The family name of the handwriting a parchment is written in.
pub const HANDWRITING_FONT: &str = "Felipa";

/// The family name of the plain sans for text too small for [`GAME_UI_FONT`]'s flourishes.
pub const SMALL_TEXT_FONT: &str = "Rubik";

/// Holds the game UI's fonts, so that they stay loaded and their families stay registered.
#[derive(Resource)]
pub(crate) struct GameFonts {
    _ui: Handle<Font>,
    _carved: Handle<Font>,
    _book_heading: Handle<Font>,
    _handwriting: Handle<Font>,
    _small_text: Handle<Font>,
}

impl FromWorld for GameFonts {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            _ui: assets.load("fonts/Corath/Corath-Regular.ttf"),
            _carved: assets.load("fonts/Cinzel/Cinzel-VariableFont_wght.ttf"),
            _book_heading: assets.load("fonts/Fondamento/Fondamento-Regular.ttf"),
            _handwriting: assets.load("fonts/Felipa/Felipa-Regular.ttf"),
            _small_text: assets.load("fonts/Rubik/Rubik-VariableFont_wght.ttf"),
        }
    }
}
