//! The container screen's style: a frame per kind of container, its name on the plate at the top,
//! beside a button that closes it, and what it holds on the panel below.

use bevy::{
    picking::events::{PointerEnter, PointerLeave},
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneComponent, SceneList},
    text::FontSourceTemplate,
    ui_widgets::{Activate, Button, RequestClose, ScrollArea},
};
use panoply_core::GAME_UI_FONT;

use crate::{styles::modal, ModalDialog};

/// The frame a container's contents show on, which its `Container` aspect names.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Reflect)]
pub enum ContainerLook {
    /// Carved wood and brass: a chest's.
    #[default]
    Chest,
    /// Dressed stone: a sarcophagus's.
    Stone,
}

impl ContainerLook {
    /// The look a script names, as `"stone"`.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "chest" => Some(Self::Chest),
            "stone" => Some(Self::Stone),
            _ => None,
        }
    }

    fn frame(self) -> &'static Frame {
        match self {
            Self::Chest => &CHEST,
            Self::Stone => &STONE,
        }
    }

    /// The colour of the text on the panel.
    pub fn text_color(self) -> Color {
        self.frame().list_text
    }
}

/// A frame's art and where its parts sit, in logical pixels: the art's pixels halved
/// (`styles`).
struct Frame {
    image: &'static str,
    size: Vec2,
    /// The plate's inside, which the name and the close button fill.
    plate: Rect,
    name: Color,
    /// From the frame's edges to the list: the panel's, and 8 more.
    list: UiRect,
    list_text: Color,
    /// The close button: its side, fill, edge, fill while pointed at, and its cross.
    button: f32,
    fill: Color,
    edge: Color,
    hover: Color,
    cross: Color,
}

const CHEST: Frame = Frame {
    image: "modals/containers/chest.png",
    size: Vec2::new(415., 515.),
    plate: Rect {
        min: Vec2::new(107., 17.),
        max: Vec2::new(308., 43.),
    },
    name: Color::srgb_u8(0x3b, 0x2f, 0x12),
    list: UiRect {
        left: Val::Px(96.),
        right: Val::Px(96.),
        top: Val::Px(96.),
        bottom: Val::Px(96.),
    },
    list_text: Color::WHITE,
    button: 20.,
    // faery's.
    fill: Color::srgb_u8(0xbb, 0xa6, 0x51),
    edge: Color::srgb_u8(0x50, 0x47, 0x21),
    hover: Color::srgb_u8(0xe0, 0xc8, 0x65),
    cross: Color::srgb_u8(0x3b, 0x2f, 0x12),
};

const STONE: Frame = Frame {
    image: "modals/containers/stone.png",
    size: Vec2::new(431., 531.),
    plate: Rect {
        min: Vec2::new(107., 32.),
        max: Vec2::new(324., 54.),
    },
    name: Color::srgb_u8(0xdf, 0xe5, 0xe8),
    list: UiRect {
        left: Val::Px(106.),
        right: Val::Px(106.),
        top: Val::Px(106.),
        bottom: Val::Px(106.),
    },
    list_text: Color::WHITE,
    button: 18.,
    // faery's.
    fill: Color::srgb_u8(0x6d, 0x76, 0x8a),
    edge: Color::srgb_u8(0x27, 0x2d, 0x3a),
    hover: Color::srgb_u8(0x76, 0x80, 0x94),
    cross: Color::WHITE,
};

const NAME_SIZE: f32 = 14.;
/// Between the plate's ends and what it holds.
const PLATE_PADDING: f32 = 6.;

/// What the style holds: the look, the container's name, and the list.
pub struct ContainerDialogProps {
    pub look: ContainerLook,
    pub name: String,
    pub contents: Box<dyn SceneList>,
}

impl Default for ContainerDialogProps {
    fn default() -> Self {
        Self {
            look: ContainerLook::default(),
            name: String::new(),
            contents: Box::new(bsn_list! {}),
        }
    }
}

/// A container's frame, its name on the plate beside a close button, and its list on the panel,
/// scrolling.
#[derive(SceneComponent, Default, Clone, Reflect)]
#[scene(ContainerDialogProps)]
#[reflect(Component, Clone, Default)]
pub struct ContainerDialogStyle;

/// Marks the node holding a container's list.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ContainerList;

/// The close button's fill, and its fill while pointed at.
#[derive(Component, Default, Clone, Copy)]
struct CloseFills {
    fill: Color,
    hover: Color,
}

impl ContainerDialogStyle {
    pub fn scene(props: ContainerDialogProps) -> impl Scene {
        let frame = props.look.frame();
        let image = frame.image;
        let plate = frame.plate;
        let (name, cross) = (frame.name, frame.cross);
        let (fill, edge, hover) = (frame.fill, frame.edge, frame.hover);
        let (button, list) = (frame.button, frame.list);
        bsn! {
            @modal()
            Children [
                Node {
                    width: px(frame.size.x),
                    height: px(frame.size.y),
                }
                ImageNode { image: image }
                Children [
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(plate.min.x),
                        top: px(plate.min.y),
                        width: px(plate.width()),
                        height: px(plate.height()),
                        align_items: AlignItems::Center,
                        column_gap: px(PLATE_PADDING),
                        padding: UiRect::horizontal(px(PLATE_PADDING)),
                    }
                    Children [
                        Text({props.name})
                        Node { flex_grow: 1., min_width: px(0), overflow: Overflow::clip_x() }
                        TextFont {
                            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                            font_size: FontSize::Px(NAME_SIZE),
                        }
                        TextColor(name)
                        --
                        #Close
                        Node {
                            width: px(button),
                            height: px(button),
                            flex_shrink: 0.,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(3)),
                        }
                        Button
                        BackgroundColor(fill)
                        BorderColor::all(edge)
                        CloseFills { fill: fill, hover: hover }
                        on(close_clicked)
                        on(close_entered)
                        on(close_left)
                        Children [
                            Text({String::from("\u{d7}")})
                            TextFont {
                                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                                font_size: FontSize::Px(button),
                            }
                            TextColor(cross)
                            Pickable::IGNORE
                        ]
                    ]
                    --
                    #ContainerList
                    ContainerList
                    Node {
                        position_type: PositionType::Absolute,
                        left: {list.left},
                        right: {list.right},
                        top: {list.top},
                        bottom: {list.bottom},
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                    }
                    ScrollArea
                    Children [ {props.contents} ]
                ]
            ]
        }
    }
}

/// Asks the dialog the close button is in to close, as Escape does.
fn close_clicked(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    dialogs: Query<(), With<ModalDialog>>,
    mut commands: Commands,
) {
    let dialog = parents
        .iter_ancestors(activate.event_target())
        .find(|&entity| dialogs.contains(entity));
    if let Some(dialog) = dialog {
        commands.trigger(RequestClose { source: dialog });
    }
}

fn close_entered(
    mut enter: On<PointerEnter>,
    mut buttons: Query<(&CloseFills, &mut BackgroundColor)>,
) {
    if let Ok((fills, mut background)) = buttons.get_mut(enter.event_target()) {
        enter.propagate(false);
        background.0 = fills.hover;
    }
}

fn close_left(
    mut leave: On<PointerLeave>,
    mut buttons: Query<(&CloseFills, &mut BackgroundColor)>,
) {
    if let Ok((fills, mut background)) = buttons.get_mut(leave.event_target()) {
        leave.propagate(false);
        background.0 = fills.fill;
    }
}
