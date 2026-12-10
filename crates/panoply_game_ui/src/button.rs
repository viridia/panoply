//! A dialog's button, plain for now: a caption on a filled box, with no hover look, and an outline
//! while focus is visible on it.

use bevy::{
    input_focus::{
        tab_navigation::TabIndex, InputFocus, InputFocusVisible, IsFocused, IsFocusedHelper,
    },
    prelude::*,
    scene::{bsn, Scene, SceneComponent},
    text::FontSourceTemplate,
    ui::auto_directional_navigation::AutoDirectionalNavigation,
    ui_widgets::Button,
};
use panoply_core::GAME_UI_FONT;

const FILL: Color = Color::srgb(0.16, 0.33, 0.27);
const EDGE: Color = Color::srgb(0.55, 0.75, 0.6);
const FOCUS: Color = Color::WHITE;
const CAPTION_SIZE: f32 = 20.;

#[derive(Default)]
pub struct DialogButtonProps {
    pub caption: String,
}

/// A button in a dialog, activated by a click, by Enter or Space while it has focus, or by the
/// gamepad's south button. The arrows and the d-pad move focus between buttons.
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
            AutoDirectionalNavigation
            BackgroundColor(FILL)
            BorderColor::all(EDGE)
            // Colourless until focus shows, so showing it changes a colour, not the archetype.
            Outline { width: px(2), offset: px(2), color: Color::NONE }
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

/// Draws the outline on the button focus is visible on, and clears the others'.
pub(crate) fn show_focus(
    helper: IsFocusedHelper,
    mut buttons: Query<(Entity, &mut Outline), With<DialogButton>>,
) {
    for (button, mut outline) in &mut buttons {
        let color = if helper.is_focus_visible(button) {
            FOCUS
        } else {
            Color::NONE
        };
        if outline.color != color {
            outline.color = color;
        }
    }
}

/// Whether the outlines may need redrawing.
pub(crate) fn focus_changed(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    added: Query<(), Added<DialogButton>>,
) -> bool {
    focus.is_changed() || visible.is_changed() || !added.is_empty()
}
