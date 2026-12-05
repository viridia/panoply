//! A dialog's button, plain for now: a caption on a filled box, with no hover or focus look.

use bevy::{
    input_focus::tab_navigation::TabIndex,
    prelude::*,
    scene::{bsn, Scene, SceneComponent},
    text::FontSourceTemplate,
    ui_widgets::Button,
};
use panoply_core::GAME_UI_FONT;

const FILL: Color = Color::srgb(0.16, 0.33, 0.27);
const EDGE: Color = Color::srgb(0.55, 0.75, 0.6);
const CAPTION_SIZE: f32 = 20.;

#[derive(Default)]
pub struct DialogButtonProps {
    pub caption: String,
}

/// A button in a dialog, activated by a click, or by Enter or Space while it has focus.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(DialogButtonProps)]
#[reflect(Component, Clone, Default)]
pub struct DialogButton;

impl DialogButton {
    pub fn scene(props: DialogButtonProps) -> impl Scene {
        bsn! {
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(16), px(6)),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(4)),
            }
            Button
            TabIndex(0)
            BackgroundColor(FILL)
            BorderColor::all(EDGE)
            Children [
                Text({props.caption})
                TextFont {
                    font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                    font_size: FontSize::Px(CAPTION_SIZE),
                }
                TextColor(Color::WHITE)
            ]
        }
    }
}
