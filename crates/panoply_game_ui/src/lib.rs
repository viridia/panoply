//! The game's dialogs, menus and reader, on the art in `assets/modals/`, and play's bottom stack.
//! Dialogs and the stack sit in the game's view, beside the editor's panel when it shows.
//!
//! A dialog's look is a style, a scene holding its frame's art, how that is sliced, and where its
//! parts sit ([`styles`]); a dialog gives the style its contents. The engine never names an image
//! outside a style.

mod button;
mod composite;
mod confirm;
mod container;
mod document;
mod modal;
mod paged_text;
mod reader;
mod screen;
mod speech;
mod stack;
pub mod styles;
mod system_menu;
mod transition;
mod writing;

use bevy::prelude::*;

pub use button::{DialogButton, DialogButtonProps};
pub use composite::CompositeLayer;
pub use confirm::{ConfirmDialog, ConfirmDialogProps, Confirmed};
pub use container::{ContainerDialogProps, ContainerDialogStyle, ContainerList, ContainerLook};
pub use document::Document;
pub use modal::{ModalBarrierOf, ModalBarriers, ModalDialog};
pub use paged_text::{KeepWithNext, PagedText, TextPage};
pub use reader::{OpenReader, ReaderPages, ReaderStyle, ReaderText};
pub use screen::ScreenDialog;
pub use speech::{speech_card, SpeechCard, SpokenLine};
pub use stack::{BottomStack, RemarkCard};
pub use styles::{PanelDialogStyle, PANEL_EDGE};
pub use system_menu::{GameMenuControl, OpenSystemMenu};
pub use transition::{CloseDialogExt, DialogStart, DialogTransition};
pub use writing::{parse_writing, Align, Block, BlockKind, Span};

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            modal::ModalPlugin,
            composite::CompositePlugin,
            transition::TransitionPlugin,
            screen::ScreenPlugin,
            speech::SpeechPlugin,
            stack::StackPlugin,
            system_menu::SystemMenuPlugin,
            paged_text::PagedTextPlugin,
            reader::ReaderPlugin,
        ))
        .register_type::<PagedText>()
        .register_type::<ReaderPages>()
        .init_asset::<Document>()
        .init_asset_loader::<document::DocumentLoader>()
        .add_systems(PostUpdate, button::show_focus.run_if(button::focus_changed));
    }
}
