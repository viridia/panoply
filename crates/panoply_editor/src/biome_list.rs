//! Terrain mode's list of biomes, each with the color of its dots (`biome_tool`), and the brush's
//! size below. A click on a biome chooses it and the biome brush at once; its row is highlighted
//! only while the brush is the tool, so that a click on it always brings the brush back.

use bevy::{
    ecs::system::SystemParam,
    feathers::{
        containers::{group, group_body},
        controls::{ButtonVariant, FeathersButton, FeathersListRow, FeathersListView},
        rounded_corners::RoundedCorners,
        theme::ThemedText,
    },
    prelude::*,
    settings::SaveSettingsDeferred,
    ui::{ScrollIntoView, ScrollIntoViewContainer, Selected},
    ui_widgets::{listbox_update_selection, ValueChange},
};
use bevy_immediate::{
    attach::{BevyImmediateAttachPlugin, ImmediateAttach},
    ui::{activated::ImmUiActivated, CapsUiFeathers},
    Imm,
};

use crate::{
    biome_tool::{BiomeBrushSettings, BiomeBrushSize, BiomeLegend},
    mode_selector::{EditorModeSettings, TerrainTool},
    shell::SAVE_DELAY,
    value_text,
};

/// The immediate-mode root that holds the rows.
#[derive(Component, Default, Clone)]
struct BiomeRows;

/// A row, holding its biome's name.
#[derive(Component, Default, Clone)]
struct BiomeRow(String);

/// The immediate-mode root that holds the size buttons.
#[derive(Component, Default, Clone)]
struct BiomeSizeButtons;

/// The size buttons: a name, a caption, and the size each chooses.
const SIZES: [(&str, &str, BiomeBrushSize); 2] = [
    ("BrushParcel", "Parcel", BiomeBrushSize::Parcel),
    ("BrushCorner", "Corner", BiomeBrushSize::Corner),
];

pub struct BiomeListPlugin;

impl Plugin for BiomeListPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            BevyImmediateAttachPlugin::<CapsUiFeathers, BiomeRows>::new(),
            BevyImmediateAttachPlugin::<CapsUiFeathers, BiomeSizeButtons>::new(),
        ))
        .add_systems(Update, highlight_biome);
    }
}

/// The list and the size buttons, sharing the panel's height with its siblings.
pub(crate) fn biome_list() -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            flex_grow: 1.0,
            min_height: px(0),
        }
        Children [
            @group()
            Node { flex_grow: 1.0, min_height: px(0) }
            Children [
                @group_body()
                Node { flex_grow: 1.0, min_height: px(0), padding: px(4) }
                Children [
                    @FeathersListView {
                        @rows: bsn_list! {
                            BiomeRows
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Stretch,
                            }
                        }
                    }
                    Node { flex_grow: 1.0, min_height: px(0) }
                    on(listbox_update_selection)
                    on(choose_biome)
                ]
            ]
            --
            BiomeSizeButtons
            Node { column_gap: px(1), flex_shrink: 0.0 }
        ]
    }
}

impl ImmediateAttach<CapsUiFeathers> for BiomeRows {
    type Params = Res<'static, BiomeLegend>;

    /// A row per biome, by name, each keyed by its color too, so that a new color builds it again.
    fn construct(ui: &mut Imm<CapsUiFeathers>, legend: &mut Res<BiomeLegend>) {
        let mut biomes: Vec<&(String, Color)> = legend.0.iter().collect();
        biomes.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, color) in biomes {
            let (label, color) = (name.clone(), *color);
            let row_name = Name::new(name.clone());
            ui.ch_id((name.as_str(), color.to_srgba().to_hex()))
                .on_spawn_apply_scene(move || row(label, color))
                .on_spawn_insert(move || row_name);
        }
    }
}

fn row(name: String, color: Color) -> impl Scene {
    let label = name.clone();
    bsn! {
        @FeathersListRow
        Node { column_gap: px(6), padding: UiRect::axes(px(6), px(2)) }
        BiomeRow({name.clone()})
        Children [
            Node {
                width: px(10),
                height: px(10),
                flex_shrink: 0.0,
                border_radius: {BorderRadius::all(px(5))},
            }
            BackgroundColor({color})
            --
            @value_text(label.clone())
        ]
    }
}

/// Observer on the list view: chooses the row's biome, and the brush.
fn choose_biome(
    change: On<ValueChange<Entity>>,
    rows: Query<&BiomeRow>,
    mut brush: ResMut<BiomeBrushSettings>,
    mut settings: ResMut<EditorModeSettings>,
    mut commands: Commands,
) {
    let Ok(row) = rows.get(change.value) else {
        return;
    };
    brush.biome = Some(row.0.clone());
    settings.terrain_tool = TerrainTool::PaintBiomes;
    commands.queue(SaveSettingsDeferred(SAVE_DELAY));
}

/// Highlights the brush's biome while the brush is the tool, and only it. One highlighted here was
/// chosen some way other than a click on it, as by Alt and a click on the ground, so it scrolls
/// into view, once layout has given it a size.
fn highlight_biome(
    settings: Res<EditorModeSettings>,
    brush: Res<BiomeBrushSettings>,
    rows: Query<(Entity, &BiomeRow, &ComputedNode, Has<Selected>)>,
    mut commands: Commands,
) {
    let chosen = brush
        .biome
        .as_ref()
        .filter(|_| settings.terrain_tool == TerrainTool::PaintBiomes);
    for (entity, row, node, highlighted) in &rows {
        let selected = chosen == Some(&row.0);
        if selected && !highlighted && node.size().y > 0. {
            commands.entity(entity).insert(Selected);
            commands.trigger(ScrollIntoView {
                entity,
                container: ScrollIntoViewContainer::Nearest,
            });
        } else if !selected && highlighted {
            commands.entity(entity).remove::<Selected>();
        }
    }
}

#[derive(SystemParam)]
struct BiomeSizeParams<'w, 's> {
    brush: ResMut<'w, BiomeBrushSettings>,
    /// The size the buttons last showed: `is_changed` would miss their own changes.
    shown: Local<'s, Option<BiomeBrushSize>>,
    commands: Commands<'w, 's>,
}

impl ImmediateAttach<CapsUiFeathers> for BiomeSizeButtons {
    type Params = BiomeSizeParams<'static, 'static>;

    /// A button per size, joined by a 1-pixel seam, the chosen one highlighted.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut BiomeSizeParams) {
        let chosen = params.brush.size;
        let changed = *params.shown != Some(chosen);
        *params.shown = Some(chosen);
        for (index, &(name, caption, size)) in SIZES.iter().enumerate() {
            let selected = size == chosen;
            let corners = if index == 0 {
                RoundedCorners::Left
            } else {
                RoundedCorners::Right
            };
            let mut button = ui
                .ch_id(name)
                .on_spawn_apply_scene(move || {
                    bsn! {
                        @FeathersButton {
                            @caption: bsn! { Text(caption) ThemedText },
                            @corners: corners,
                            @variant: ButtonVariant::selected(selected),
                        }
                        Node { flex_grow: 1.0, flex_basis: px(0), padding: px(0) }
                    }
                })
                .on_spawn_insert(move || Name::new(name))
                .on_change_insert(changed, move || ButtonVariant::selected(selected));
            if button.activated() && !selected {
                params.brush.size = size;
                params.commands.queue(SaveSettingsDeferred(SAVE_DELAY));
            }
        }
    }
}
