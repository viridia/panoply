//! The game's dialogs and menus, on the art in `assets/modals/`, in the game UI's font.
//!
//! A dialog's look is a style, a scene holding its frame's art, how that is sliced, and where its
//! parts sit ([`styles`]); a dialog gives the style its contents. The engine never names an image
//! outside a style.

mod button;
mod composite;
mod confirm;
mod modal;
mod screen;
pub mod styles;
mod system_menu;
mod transition;

use bevy::prelude::*;

pub use button::{DialogButton, DialogButtonProps};
pub use composite::CompositeLayer;
pub use confirm::{ConfirmDialog, ConfirmDialogProps, Confirmed};
pub use modal::{ModalBarrierOf, ModalBarriers, ModalDialog};
pub use screen::ScreenDialog;
pub use system_menu::{GameMenuControl, OpenSystemMenu};
pub use transition::{CloseDialogExt, DialogTransition};

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            modal::ModalPlugin,
            composite::CompositePlugin,
            transition::TransitionPlugin,
            screen::ScreenPlugin,
            system_menu::SystemMenuPlugin,
        ));
    }
}
