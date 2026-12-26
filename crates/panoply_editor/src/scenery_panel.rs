//! Scenery mode's panel, laid out as faery's: a grid whose left column holds the tool palette, the
//! layers' Cut ▲ ▼, then New… and Clone…; whose right column holds the chosen tool's panel, its
//! options and then the list of what it places. The palette is a segmented grid of buttons, as
//! terrain mode's is: each tool button chooses its [`SceneryTool`].

use bevy::{
    app::PropagateOver,
    ecs::system::SystemParam,
    feathers::{
        constants::{fonts, icons, size},
        controls::{ButtonVariant, FeathersButton},
        display::icon,
        rounded_corners::RoundedCorners,
        theme::ThemedText,
    },
    prelude::*,
    settings::SaveSettingsDeferred,
    text::FontSourceTemplate,
    ui::InteractionDisabled,
    ui_widgets::Activate,
};
use bevy_immediate::{
    attach::{BevyImmediateAttachPlugin, ImmediateAttach},
    ui::{activated::ImmUiActivated, text::ImmUiText, CapsUiFeathers},
    Imm,
};
use panoply_core::Realm;
use panoply_exemplar::Exemplar;
use panoply_scenery::precinct::Precinct;

use crate::{
    exemplar_edit::{new_exemplar_target, open_new_exemplar_dialog, NewExemplar},
    exemplar_list::{has_list, tool_chooser, SceneryChoices},
    floor_tool::{FloorShape, FloorToolSettings},
    instance_list::{instance_chooser, place_of},
    instance_selection::ScenerySelection,
    mode_selector::{EditorModeSettings, SceneryTool},
    rect_tool::{RectToolMode, RectToolSettings},
    scenery_pointer::{step_tier, SceneryCut, SceneryTier},
    scenery_properties::SceneryProperties,
    shell::SAVE_DELAY,
    wall_tool::{WallSnap, WallToolSettings},
};

/// The panel's root.
#[derive(Component, Default, Clone)]
pub struct SceneryPanel;

/// The root of the immediate-mode palette.
#[derive(Component, Default, Clone)]
struct SceneryPalette;

/// The immediate-mode root holding the chosen tool's panel.
#[derive(Component, Default, Clone)]
struct SceneryExemplars;

/// Each palette button's size, as terrain mode's.
const BUTTON_WIDTH: f32 = 44.0;
const BUTTON_HEIGHT: f32 = 44.0;
const COLUMNS: usize = 2;

/// The palette's buttons, in rows of two: a name, its icon and the icon's height, and the tool it
/// chooses. Each icon keeps its own aspect, at the height that fits it in 40 by 32.
const BUTTONS: [(&str, &str, f32, SceneryTool); 8] = [
    (
        "PlaceFloor",
        "editor/icons/floor-draw.png",
        28.,
        SceneryTool::PlaceFloor,
    ),
    (
        "PlaceWall",
        "editor/icons/wall-draw.png",
        32.,
        SceneryTool::PlaceWall,
    ),
    (
        "PlaceFixture",
        "editor/icons/furnishing-draw.png",
        32.,
        SceneryTool::PlaceFixture,
    ),
    (
        "PlaceActor",
        "editor/icons/actor.png",
        32.,
        SceneryTool::PlaceActor,
    ),
    (
        "DrawTerrainFx",
        "editor/icons/road-draw.png",
        28.,
        SceneryTool::DrawTerrainFx,
    ),
    (
        "SelectInstance",
        "editor/icons/machine.png",
        32.,
        SceneryTool::SelectInstance,
    ),
    (
        "Layers",
        "editor/icons/layers.png",
        32.,
        SceneryTool::Layers,
    ),
    (
        "RectSelect",
        "editor/icons/rect-select.png",
        32.,
        SceneryTool::RectSelect,
    ),
];

/// The tools' options' buttons' size, and their icons' height.
const OPTION_WIDTH: f32 = 32.0;
const OPTION_HEIGHT: f32 = 28.0;
const OPTION_ICON: f32 = 18.0;

/// The floor shape buttons, in faery's order: a name, an icon, and the shape each chooses.
const FLOOR_SHAPES: [(&str, &str, FloorShape); 5] = [
    ("FloorDraw", "editor/icons/pencil.png", FloorShape::Draw),
    ("FloorTiles", "editor/icons/tile1.png", FloorShape::Tiles),
    (
        "FloorTilesQuarter",
        "editor/icons/tile2.png",
        FloorShape::TilesQuarter,
    ),
    (
        "FloorTilesHalf",
        "editor/icons/tile3.png",
        FloorShape::TilesHalf,
    ),
    (
        "FloorOctagon",
        "editor/icons/octagon.png",
        FloorShape::Octagon,
    ),
];

/// The rect tool's mode buttons: a name, an icon, and the mode each chooses.
const RECT_MODES: [(&str, &str, RectToolMode); 2] = [
    (
        "SelectRect",
        "editor/icons/rect-select.png",
        RectToolMode::Select,
    ),
    (
        "EditCutaways",
        "editor/icons/lucide/square-scissors.png",
        RectToolMode::Cutaways,
    ),
];

/// The snap buttons: a name, an icon, and the snap each chooses.
const SNAPS: [(&str, &str, WallSnap); 3] = [
    (
        "SnapNormal",
        "editor/icons/grid-normal.png",
        WallSnap::Normal,
    ),
    (
        "SnapOffset",
        "editor/icons/grid-offset.png",
        WallSnap::Offset,
    ),
    (
        "SnapQuarter",
        "editor/icons/grid-fine.png",
        WallSnap::Quarter,
    ),
];

pub struct SceneryPanelPlugin;

impl Plugin for SceneryPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            BevyImmediateAttachPlugin::<CapsUiFeathers, SceneryPalette>::new(),
            BevyImmediateAttachPlugin::<CapsUiFeathers, SceneryExemplars>::new(),
            BevyImmediateAttachPlugin::<CapsUiFeathers, FloorToolbar>::new(),
            BevyImmediateAttachPlugin::<CapsUiFeathers, WallToolbar>::new(),
            BevyImmediateAttachPlugin::<CapsUiFeathers, RectToolbar>::new(),
        ))
        .add_systems(Update, (show_cut, enable_new_exemplar));
    }
}

/// The Cut button, shown selected while [`SceneryCut`] is on.
#[derive(Component, Default, Clone)]
struct CutButton;

fn show_cut(cut: Res<SceneryCut>, mut buttons: Query<&mut ButtonVariant, With<CutButton>>) {
    for mut variant in &mut buttons {
        variant.set_if_neq(ButtonVariant::selected(cut.on));
    }
}

/// New… or Clone…, enabled while the tool has an exemplar chosen.
#[derive(Component, Default, Clone)]
struct NewExemplarButton;

fn enable_new_exemplar(
    settings: Res<EditorModeSettings>,
    choices: Res<SceneryChoices>,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    buttons: Query<(Entity, Has<InteractionDisabled>), With<NewExemplarButton>>,
    mut commands: Commands,
) {
    let enabled = new_exemplar_target(&settings, &choices, &server, &exemplars).is_some();
    for (button, disabled) in &buttons {
        match (enabled, disabled) {
            (true, true) => {
                commands.entity(button).remove::<InteractionDisabled>();
            }
            (false, false) => {
                commands.entity(button).insert(InteractionDisabled);
            }
            _ => {}
        }
    }
}

/// The panel of a tool with a list: its options, for a tool that has some, then the list of what it
/// places, with `selected` selected.
fn tool_panel(tool: SceneryTool, selected: Option<String>) -> impl Scene {
    let options: Box<dyn SceneList> = match tool {
        SceneryTool::PlaceFloor => Box::new(bsn_list! { @options_row() FloorToolbar }),
        SceneryTool::PlaceWall => Box::new(bsn_list! { @options_row() WallToolbar }),
        _ => Box::new(bsn_list! {}),
    };
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            flex_grow: 1.0,
            min_height: px(0),
        }
        Children [
            {options}
            --
            @tool_chooser(tool, selected)
        ]
    }
}

/// The row a tool's options are in, which the tool's toolbar fills.
fn options_row() -> impl Scene {
    bsn! {
        #ToolOptions
        Node {
            height: px(32),
            flex_shrink: 0.0,
            column_gap: px(8),
            align_items: AlignItems::Center,
        }
    }
}

/// The panel, which `PanelBody` shows while in scenery mode. Grid rows: the palette, Cut ▲ ▼, New…
/// and Clone…, all beside the chosen tool's panel, then the properties, which take the rest of the
/// panel's height.
pub(crate) fn scenery_panel() -> impl Scene {
    bsn! {
        #SceneryPanel
        SceneryPanel
        Node {
            display: Display::Grid,
            grid_template_columns: {
                vec![RepeatedGridTrack::auto(1), RepeatedGridTrack::flex(1, 1.0)]
            },
            grid_template_rows: {
                vec![RepeatedGridTrack::auto(4), RepeatedGridTrack::flex(1, 1.0)]
            },
            column_gap: px(4),
            row_gap: px(4),
            flex_grow: 1.0,
            min_height: px(0),
        }
        Children [
            SceneryPalette
            Node {
                display: Display::Grid,
                grid_column: {GridPlacement::start(1)},
                grid_row: {GridPlacement::start(1)},
                grid_template_columns: {
                    vec![RepeatedGridTrack::px(COLUMNS as u16, BUTTON_WIDTH)]
                },
                // The 1-pixel seams of a segmented button.
                column_gap: px(1),
                row_gap: px(1),
                align_self: AlignSelf::Start,
            }
            --
            // Down to the bottom of Clone…. An auto row grows to the max-content height of what
            // spans it before a flexible row gets any space, so the list would push the
            // properties out; `min_height: 0` does not stop that, since it lowers only the
            // minimum. A zero height keeps the list out of the rows' sizing, and the percentage
            // minimum, resolved against the grid area once the rows are sized, fills the area.
            SceneryExemplars
            #Exemplars
            Node {
                grid_column: {GridPlacement::start(2)},
                grid_row: {GridPlacement::start_end(1, 5)},
                flex_direction: FlexDirection::Column,
                min_width: px(0),
                min_height: percent(100),
                height: px(0),
            }
            --
            // The current tier, which ▲ ▼ step, and Cut, which hides what is above it.
            Node {
                grid_column: {GridPlacement::start(1)},
                grid_row: {GridPlacement::start(2)},
                column_gap: px(1),
            }
            Children [
                @FeathersButton {
                    @caption: bsn! { Text("Cut") ThemedText },
                    @corners: RoundedCorners::Left,
                }
                #Cut
                CutButton
                Node { flex_grow: 1.0 }
                on(|_: On<Activate>, mut cut: ResMut<SceneryCut>, mut commands: Commands| {
                    cut.on = !cut.on;
                    commands.queue(SaveSettingsDeferred(SAVE_DELAY));
                })
                --
                @FeathersButton {
                    @caption: bsn! {
                        @icon(icons::CHEVRON_DOWN)
                        Node { width: px(10), height: px(10) }
                        UiTransform { rotation: {Rot2::turn_fraction(0.5)} }
                    },
                    @corners: RoundedCorners::None,
                }
                #TierUp
                on(|_: On<Activate>, mut tier: ResMut<SceneryTier>| step_tier(&mut tier, 1))
                --
                @FeathersButton {
                    @caption: bsn! {
                        @icon(icons::CHEVRON_DOWN)
                        Node { width: px(10), height: px(10) }
                    },
                    @corners: RoundedCorners::Right,
                }
                #TierDown
                on(|_: On<Activate>, mut tier: ResMut<SceneryTier>| step_tier(&mut tier, -1))
            ]
            --
            // Enabled while the tool has an exemplar chosen (`enable_new_exemplar`).
            // TODO(PAN28p): the floor and terrain effect tools' catalog entries.
            @FeathersButton { @caption: bsn! { Text("New…") ThemedText } }
            #New
            NewExemplarButton
            Node { grid_column: {GridPlacement::start(1)}, grid_row: {GridPlacement::start(3)} }
            InteractionDisabled
            on(|_: On<Activate>, mut commands: Commands| {
                commands.run_system_cached_with(open_new_exemplar_dialog, NewExemplar::New);
            })
            --
            @FeathersButton { @caption: bsn! { Text("Clone…") ThemedText } }
            #Clone
            NewExemplarButton
            Node { grid_column: {GridPlacement::start(1)}, grid_row: {GridPlacement::start(4)} }
            InteractionDisabled
            on(|_: On<Activate>, mut commands: Commands| {
                commands.run_system_cached_with(open_new_exemplar_dialog, NewExemplar::Clone);
            })
            --
            // The properties of the chosen exemplar, or in selection mode of the selected
            // instance, across both columns in the last row, which takes the rest of the panel's
            // height.
            #Properties
            SceneryProperties
            Node {
                grid_column: {GridPlacement::start_end(1, -1)},
                grid_row: {GridPlacement::start(5)},
                flex_direction: FlexDirection::Column,
                min_height: px(0),
            }
        ]
    }
}

#[derive(SystemParam)]
struct SceneryExemplarsParams<'w, 's> {
    settings: Res<'w, EditorModeSettings>,
    choices: Res<'w, SceneryChoices>,
    selection: Res<'w, ScenerySelection>,
    precincts: Query<'w, 's, &'static Precinct>,
    realms: Query<'w, 's, &'static Realm>,
}

impl ImmediateAttach<CapsUiFeathers> for SceneryExemplars {
    type Params = SceneryExemplarsParams<'static, 'static>;

    /// The chosen tool's panel, keyed by the tool, so choosing another replaces it; none for a tool
    /// that has no list, but the rect tool, whose panel is its options. In selection mode, the
    /// instance list, named by its precinct's place.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut SceneryExemplarsParams) {
        let tool = params.settings.scenery_tool;
        if tool == SceneryTool::SelectInstance {
            // The place of the precinct the list comes from, which its labelled rows do not name.
            let place = params
                .selection
                .precinct
                .and_then(|precinct| params.precincts.get(precinct).ok())
                .and_then(|precinct| place_of(&params.realms, precinct))
                .map_or_else(|| "No precinct".to_string(), |place| place.to_string());
            ui.ch_id("place")
                .on_spawn_apply_scene(|| {
                    bsn! {
                        Text("")
                        TextFont {
                            font: FontSourceTemplate::Families(fonts::SANS),
                            font_size: size::MEDIUM_FONT,
                        }
                        PropagateOver<TextFont>
                        ThemedText
                        Node { margin: UiRect::bottom(px(4)) }
                    }
                })
                .on_spawn_insert(|| Name::new("InstancePrecinct"))
                .on_hash_change_text_fn(&place, || place.clone());
            ui.ch_id(tool).on_spawn_apply_scene(instance_chooser);
            return;
        }
        if tool == SceneryTool::RectSelect {
            ui.ch_id(tool)
                .on_spawn_apply_scene(|| bsn! { @options_row() RectToolbar });
            return;
        }
        if !has_list(tool) {
            return;
        }
        let selected = params.choices.choice(tool);
        ui.ch_id(tool)
            .on_spawn_apply_scene(move || tool_panel(tool, selected));
    }
}

#[derive(SystemParam)]
struct SceneryPaletteParams<'w, 's> {
    settings: ResMut<'w, EditorModeSettings>,
    /// The tool the buttons last showed: `is_changed` would miss the palette's own changes.
    shown: Local<'s, Option<SceneryTool>>,
    commands: Commands<'w, 's>,
}

impl ImmediateAttach<CapsUiFeathers> for SceneryPalette {
    type Params = SceneryPaletteParams<'static, 'static>;

    /// A button per tool, each named for its tool, the chosen one highlighted. The grid's outer
    /// corners are rounded.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut SceneryPaletteParams) {
        // Edit a copy: writing through `ResMut` every frame would mark the settings changed every
        // frame.
        let mut settings = *params.settings;
        let changed = *params.shown != Some(settings.scenery_tool);
        *params.shown = Some(settings.scenery_tool);
        let last = BUTTONS.len() - 1;
        for (index, &(name, image, height, tool)) in BUTTONS.iter().enumerate() {
            let selected = tool == settings.scenery_tool;
            let corners = match index {
                0 => RoundedCorners::TopLeft,
                i if i == COLUMNS - 1 => RoundedCorners::TopRight,
                i if i == last + 1 - COLUMNS => RoundedCorners::BottomLeft,
                i if i == last => RoundedCorners::BottomRight,
                _ => RoundedCorners::None,
            };
            let mut button = ui
                .ch_id(name)
                .on_spawn_apply_scene(move || {
                    bsn! {
                        @FeathersButton {
                            @caption: bsn! {
                                Node { height: px(height) }
                                ImageNode { image: image }
                            },
                            @corners: corners,
                            @variant: ButtonVariant::selected(selected),
                        }
                        Node {
                            width: px(BUTTON_WIDTH),
                            height: px(BUTTON_HEIGHT),
                            padding: px(0),
                        }
                    }
                })
                .on_spawn_insert(move || Name::new(name))
                .on_change_insert(changed, move || ButtonVariant::selected(selected));
            if button.activated() {
                settings.scenery_tool = tool;
            }
        }
        if params.settings.set_if_neq(settings) {
            params.commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
    }
}

/// The floor tool's options: its shapes.
#[derive(Component, Default, Clone)]
struct FloorToolbar;

#[derive(SystemParam)]
struct FloorToolbarParams<'w, 's> {
    settings: ResMut<'w, FloorToolSettings>,
    /// The shape the buttons last showed: `is_changed` would miss the toolbar's own changes.
    shown: Local<'s, Option<FloorShape>>,
    commands: Commands<'w, 's>,
}

impl ImmediateAttach<CapsUiFeathers> for FloorToolbar {
    type Params = FloorToolbarParams<'static, 'static>;

    /// A button per shape, segmented, the chosen one highlighted.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut FloorToolbarParams) {
        let mut settings = *params.settings;
        let changed = *params.shown != Some(settings.shape);
        *params.shown = Some(settings.shape);
        ui.ch_id("shape").on_spawn_insert(segmented).add(|ui| {
            for (index, &(name, image, shape)) in FLOOR_SHAPES.iter().enumerate() {
                let corners = segment_corners(index, FLOOR_SHAPES.len());
                let selected = settings.shape == shape;
                if option_button(ui, name, image, corners, selected, changed, false) {
                    settings.shape = shape;
                }
            }
        });
        if params.settings.set_if_neq(settings) {
            params.commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
    }
}

/// The wall tool's options: the snap, Replace, and the rotate buttons.
#[derive(Component, Default, Clone)]
struct WallToolbar;

#[derive(SystemParam)]
struct WallToolbarParams<'w, 's> {
    settings: ResMut<'w, WallToolSettings>,
    /// The options the buttons last showed: `is_changed` would miss the toolbar's own changes.
    shown: Local<'s, Option<WallToolSettings>>,
    commands: Commands<'w, 's>,
}

impl ImmediateAttach<CapsUiFeathers> for WallToolbar {
    type Params = WallToolbarParams<'static, 'static>;

    /// The snap buttons, segmented, the chosen one highlighted; Replace, highlighted while on; and
    /// Rotate left and right, segmented. Each button is named for what it does.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut WallToolbarParams) {
        let mut settings = *params.settings;
        let changed = *params.shown != Some(settings);
        *params.shown = Some(settings);
        snap_buttons(ui, &mut settings.snap, changed);
        let replace = settings.replace;
        if option_button(
            ui,
            "Replace",
            "editor/icons/lucide/eraser.png",
            RoundedCorners::All,
            replace,
            changed,
            false,
        ) {
            settings.replace = !replace;
        }
        ui.ch_id("rotate").on_spawn_insert(segmented).add(|ui| {
            let left = "editor/icons/rotate-view.png";
            if option_button(
                ui,
                "RotateLeft",
                left,
                RoundedCorners::Left,
                false,
                false,
                true,
            ) {
                settings.turn(-1);
            }
            if option_button(
                ui,
                "RotateRight",
                left,
                RoundedCorners::Right,
                false,
                false,
                false,
            ) {
                settings.turn(1);
            }
        });
        if params.settings.set_if_neq(settings) {
            params.commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
    }
}

/// The rect tool's options: what its drags make, and the wall tool's snap.
#[derive(Component, Default, Clone)]
struct RectToolbar;

#[derive(SystemParam)]
struct RectToolbarParams<'w, 's> {
    rect: ResMut<'w, RectToolSettings>,
    wall: ResMut<'w, WallToolSettings>,
    /// The options the buttons last showed: `is_changed` would miss the toolbar's own changes.
    shown: Local<'s, Option<(RectToolMode, WallSnap)>>,
    commands: Commands<'w, 's>,
}

impl ImmediateAttach<CapsUiFeathers> for RectToolbar {
    type Params = RectToolbarParams<'static, 'static>;

    /// The mode buttons, then the snap's, each segmented, the chosen one highlighted.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut RectToolbarParams) {
        let (mut rect, mut wall) = (*params.rect, *params.wall);
        let showing = Some((rect.mode, wall.snap));
        let changed = *params.shown != showing;
        *params.shown = showing;
        ui.ch_id("mode").on_spawn_insert(segmented).add(|ui| {
            for (index, &(name, image, mode)) in RECT_MODES.iter().enumerate() {
                let corners = segment_corners(index, RECT_MODES.len());
                let selected = rect.mode == mode;
                if option_button(ui, name, image, corners, selected, changed, false) {
                    rect.mode = mode;
                }
            }
        });
        snap_buttons(ui, &mut wall.snap, changed);
        let rect_changed = params.rect.set_if_neq(rect);
        let wall_changed = params.wall.set_if_neq(wall);
        if rect_changed || wall_changed {
            params.commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
    }
}

/// A button per snap, segmented, the chosen one highlighted, updated when `changed`.
fn snap_buttons(ui: &mut Imm<CapsUiFeathers>, chosen: &mut WallSnap, changed: bool) {
    ui.ch_id("snap").on_spawn_insert(segmented).add(|ui| {
        for (index, &(name, image, snap)) in SNAPS.iter().enumerate() {
            let corners = segment_corners(index, SNAPS.len());
            if option_button(ui, name, image, corners, *chosen == snap, changed, false) {
                *chosen = snap;
            }
        }
    });
}

/// A row of buttons joined by 1-pixel seams.
fn segmented() -> Node {
    Node {
        column_gap: px(1),
        ..default()
    }
}

/// The rounded corners of the button at `index` of `count` in such a row.
fn segment_corners(index: usize, count: usize) -> RoundedCorners {
    match index {
        0 => RoundedCorners::Left,
        i if i == count - 1 => RoundedCorners::Right,
        _ => RoundedCorners::None,
    }
}

/// One of a toolbar's buttons, named `name`, its icon mirrored if `mirrored`, as the rotate buttons
/// share one; highlighted while `selected`, updated when `changed`. Returns whether it was clicked.
fn option_button(
    ui: &mut Imm<CapsUiFeathers>,
    name: &'static str,
    image: &'static str,
    corners: RoundedCorners,
    selected: bool,
    changed: bool,
    mirrored: bool,
) -> bool {
    let flip = if mirrored {
        UiTransform::from_scale(Vec2::new(-1.0, 1.0))
    } else {
        UiTransform::IDENTITY
    };
    ui.ch_id(name)
        .on_spawn_apply_scene(move || {
            bsn! {
                @FeathersButton {
                    @caption: bsn! {
                        Node { height: px(OPTION_ICON) }
                        ImageNode { image: image }
                        UiTransform { scale: {flip.scale}, rotation: {flip.rotation} }
                    },
                    @corners: corners,
                    @variant: ButtonVariant::selected(selected),
                }
                Node {
                    width: px(OPTION_WIDTH),
                    height: px(OPTION_HEIGHT),
                    padding: px(0),
                }
            }
        })
        .on_spawn_insert(move || Name::new(name))
        .on_change_insert(changed, move || ButtonVariant::selected(selected))
        .activated()
}
