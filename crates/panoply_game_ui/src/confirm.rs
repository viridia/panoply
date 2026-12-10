//! The generic confirmation: a question, a button that cancels and one that confirms. Focus starts
//! on the cancelling one.
//!
//! Its owner observes [`Confirmed`] and `RequestClose` on it, as both bubble up to its root: the
//! confirming button sends both, the cancelling one and Escape only `RequestClose`, which the owner
//! answers by closing it (`CloseDialogExt`).

use bevy::{
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneComponent, SceneList},
    text::FontSourceTemplate,
    ui_widgets::{Activate, RequestClose},
};
use panoply_core::GAME_UI_FONT;

use crate::{styles::ConfirmDialogStyle, DialogButton, DialogStart};

const MESSAGE_SIZE: f32 = 22.;
const BUTTON_GAP: f32 = 12.;

/// The confirming button was activated.
#[derive(EntityEvent, Clone, Debug)]
#[entity_event(propagate, auto_propagate)]
pub struct Confirmed {
    /// The confirming button.
    #[event_target]
    pub source: Entity,
}

#[derive(Default)]
pub struct ConfirmDialogProps {
    /// The question.
    pub message: String,
    /// The cancelling button's caption.
    pub cancel: String,
    /// The confirming button's caption.
    pub confirm: String,
}

/// A modal question, in the confirmation's style.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(ConfirmDialogProps)]
#[reflect(Component, Clone, Default)]
pub struct ConfirmDialog;

impl ConfirmDialog {
    pub fn scene(props: ConfirmDialogProps) -> impl Scene {
        bsn! {
            @ConfirmDialogStyle {
                @contents: {Box::new(contents(props)) as Box<dyn SceneList>},
            }
        }
    }
}

fn contents(props: ConfirmDialogProps) -> impl SceneList {
    bsn_list! {
        Text({props.message})
        Node { align_self: AlignSelf::Center }
        TextFont {
            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
            font_size: FontSize::Px(MESSAGE_SIZE),
        }
        TextColor(Color::WHITE)
        --
        Node {
            justify_content: JustifyContent::FlexEnd,
            column_gap: px(BUTTON_GAP),
        }
        Children [
            @DialogButton { @caption: {props.cancel} }
            #Cancel
            DialogStart
            on(cancel)
            --
            @DialogButton { @caption: {props.confirm} }
            #Confirm
            on(confirm)
        ]
    }
}

fn cancel(activate: On<Activate>, mut commands: Commands) {
    commands.trigger(RequestClose {
        source: activate.event_target(),
    });
}

fn confirm(activate: On<Activate>, mut commands: Commands) {
    let source = activate.event_target();
    commands.trigger(Confirmed { source });
    commands.trigger(RequestClose { source });
}
