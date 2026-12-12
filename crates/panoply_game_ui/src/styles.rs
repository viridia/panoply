//! Dialog styles: each a modal scene, its frame centred on the game's view over a barrier, the
//! contents a dialog gives laid out inside the frame; or, for the stack's style, no frame.
//!
//! The art is exported at 192 dpi, twice the logical pixel, so each piece is drawn at half its size
//! in pixels, and a sliced frame's corners at half scale (`max_corner_scale`). Each piece carries
//! its drop shadow, blurred about 15 pixels past its edges.

use bevy::{
    prelude::*,
    scene::{bsn, bsn_list, Scene, SceneComponent, SceneList},
    sprite::{BorderRect, TextureSlicer},
    ui::widget::NodeImageMode,
};

use panoply_core::{PROMPT_HEIGHT, SLOT_GAP};

use crate::{
    stack::{STACK_BOTTOM, STACK_SIDE},
    DialogTransition, ModalBarriers, ModalDialog,
};

/// Logical pixels per pixel of the art.
const ART_SCALE: f32 = 0.5;

/// Above the game's UI, and one below feathers' menus, as feathers' own dialogs are. A screen
/// under another steps down below it (`screen`).
pub(crate) const DIALOG_Z: i32 = 99;
/// Below its dialog.
pub(crate) const BARRIER_Z: i32 = 98;

/// The column frame's middle, nine-sliced: `column-dialog-middle.png`, 672 by 660 pixels.
const COLUMN_FRAME: &str = "modals/column-dialog-middle.png";
const COLUMN_FRAME_SIZE: Vec2 = Vec2::new(672., 660.);
/// Its corners in pixels: the pillars, whole, and the bars' ends. Between the pillars lies a band
/// with nothing in it, which is what stretches as the column grows.
const COLUMN_SLICES: BorderRect = BorderRect::axes(90., 290.);
/// From the frame's edges to its inside, between the pillars and the bars, in logical pixels.
const COLUMN_INSIDE: Vec2 = Vec2::new(45., 21.);

/// The flourishes centred above and below the column, unsliced, so they neither stretch nor
/// repeat.
const COLUMN_TOP: &str = "modals/column-dialog-top.png";
const COLUMN_TOP_SIZE: Vec2 = Vec2::new(272., 97.);
const COLUMN_BOTTOM: &str = "modals/column-dialog-bottom.png";
const COLUMN_BOTTOM_SIZE: Vec2 = Vec2::new(272., 99.);
/// How far a flourish overlaps the frame, in logical pixels: their shadows, 7.5 on each, less the
/// 4 pixel gap faery left between a flourish's bar and the frame's.
const FLOURISH_OVERLAP: f32 = 11.;

/// The confirmation's frame, unsliced: `confirm-modal.png`, 1084 by 508 pixels.
const CONFIRM_FRAME: &str = "modals/confirm-modal.png";
const CONFIRM_FRAME_SIZE: Vec2 = Vec2::new(1084., 508.);
/// From the frame's edges to its contents, in logical pixels: 48 to its inner panel, then 16.
const CONFIRM_PADDING: f32 = 64.;

/// The column's inner panel, behind its contents.
const COLUMN_PANEL_COLOR: Color = Color::srgba(0., 0., 0., 0.67);
/// Between the column's contents, and around them.
const COLUMN_GAP: f32 = 6.;

/// What a style holds: the dialog's contents.
pub struct DialogStyleProps {
    pub contents: Box<dyn SceneList>,
}

impl Default for DialogStyleProps {
    fn default() -> Self {
        Self {
            contents: Box::new(bsn_list! {}),
        }
    }
}

/// A tall frame between two pillars, with a flourish above and below: the system menu's. Its
/// contents stack, evenly spaced, as wide as the column.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(DialogStyleProps)]
#[reflect(Component, Clone, Default)]
pub struct ColumnDialogStyle;

impl ColumnDialogStyle {
    pub fn scene(props: DialogStyleProps) -> impl Scene {
        let size = COLUMN_FRAME_SIZE * ART_SCALE;
        let top = COLUMN_TOP_SIZE * ART_SCALE;
        let bottom = COLUMN_BOTTOM_SIZE * ART_SCALE;
        bsn! {
            @modal()
            Children [
                // The frame is never smaller than its art, which would shrink its corners.
                Node {
                    flex_direction: FlexDirection::Column,
                    width: px(size.x),
                    min_height: px(size.y),
                    padding: UiRect::axes(px(COLUMN_INSIDE.x), px(COLUMN_INSIDE.y)),
                }
                ImageNode {
                    image: COLUMN_FRAME,
                    image_mode: {NodeImageMode::Sliced(TextureSlicer {
                        border: COLUMN_SLICES,
                        max_corner_scale: ART_SCALE,
                        ..default()
                    })},
                }
                Children [
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        top: px(FLOURISH_OVERLAP - top.y),
                        justify_content: JustifyContent::Center,
                    }
                    Children [
                        Node { width: px(top.x), height: px(top.y) }
                        ImageNode { image: COLUMN_TOP }
                    ]
                    --
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        bottom: px(FLOURISH_OVERLAP - bottom.y),
                        justify_content: JustifyContent::Center,
                    }
                    Children [
                        Node { width: px(bottom.x), height: px(bottom.y) }
                        ImageNode { image: COLUMN_BOTTOM }
                    ]
                    --
                    Node {
                        flex_grow: 1.,
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceEvenly,
                        align_items: AlignItems::Stretch,
                        padding: UiRect::all(px(COLUMN_GAP)),
                        row_gap: px(COLUMN_GAP),
                    }
                    BackgroundColor(COLUMN_PANEL_COLOR)
                    Children [ {props.contents} ]
                ]
            ]
        }
    }
}

/// A fixed-size panel with notched corners: the generic confirmation's. Its contents stack, the
/// first at the top and the last at the bottom.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(DialogStyleProps)]
#[reflect(Component, Clone, Default)]
pub struct ConfirmDialogStyle;

impl ConfirmDialogStyle {
    pub fn scene(props: DialogStyleProps) -> impl Scene {
        let size = CONFIRM_FRAME_SIZE * ART_SCALE;
        bsn! {
            @modal()
            Children [
                Node {
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    width: px(size.x),
                    height: px(size.y),
                    padding: UiRect::all(px(CONFIRM_PADDING)),
                }
                ImageNode { image: CONFIRM_FRAME }
                Children [ {props.contents} ]
            ]
        }
    }
}

/// A plain bordered panel, with no art: a wireframe for a screen whose layout is still changing, the
/// character menu's. Its contents stack, the first at the top, filling it.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(DialogStyleProps)]
#[reflect(Component, Clone, Default)]
pub struct PanelDialogStyle;

/// The panel's size, in logical pixels.
const PANEL_SIZE: Vec2 = Vec2::new(720., 560.);
const PANEL_COLOR: Color = Color::srgba(0.05, 0.06, 0.05, 0.92);
/// Its border; the wireframe's lines inside it take the same colour.
pub const PANEL_EDGE: Color = Color::srgb(0.55, 0.75, 0.6);
const PANEL_PADDING: f32 = 16.;

impl PanelDialogStyle {
    pub fn scene(props: DialogStyleProps) -> impl Scene {
        bsn! {
            @modal()
            Children [
                Node {
                    flex_direction: FlexDirection::Column,
                    width: px(PANEL_SIZE.x),
                    height: px(PANEL_SIZE.y),
                    padding: UiRect::all(px(PANEL_PADDING)),
                    row_gap: px(PANEL_PADDING / 2.),
                    border: UiRect::all(px(2)),
                }
                BackgroundColor(PANEL_COLOR)
                BorderColor::all(PANEL_EDGE)
                Children [ {props.contents} ]
            ]
        }
    }
}

/// No frame: the contents take play's bottom stack above its prompt slot, which shows through
/// (`ScreenPrompt`), laid out in a row across it: the conversation's. It fades in and out without scaling, as the stack's
/// parts sit still. The empty action bar slot below the prompt adds a gap.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(DialogStyleProps)]
#[reflect(Component, Clone, Default)]
pub struct StackDialogStyle;

impl StackDialogStyle {
    pub fn scene(props: DialogStyleProps) -> impl Scene {
        bsn! {
            @modal()
            Node {
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Stretch,
                padding: UiRect {
                    left: px(STACK_SIDE),
                    right: px(STACK_SIDE),
                    bottom: px(STACK_BOTTOM + SLOT_GAP + PROMPT_HEIGHT + SLOT_GAP),
                    top: px(0),
                },
            }
            // Focus stays on the dialog, which takes Escape, while its contents change.
            DialogTransition { start_scale: 1., focus_start: false }
            Children [
                // Aligned at the bottom, so each part grows upward and none moves with another's
                // height: a taller card or more options leave the rest where it was.
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::FlexEnd,
                }
                Pickable::IGNORE
                Children [ {props.contents} ]
            ]
        }
    }
}

/// The root of every style: sized to the game's view (`modal`), centring the frame, letting clicks
/// outside the frame through to its barrier, which is clear, keeping clicks from the game and
/// closing the dialog when clicked. Both start hidden; the transition shows them.
pub(crate) fn modal() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        ModalDialog
        DialogTransition
        GlobalZIndex(DIALOG_Z)
        Pickable::IGNORE
        Visibility::Hidden
        ModalBarriers [
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
            }
            GlobalZIndex(BARRIER_Z)
            Visibility::Hidden
        ]
    }
}
