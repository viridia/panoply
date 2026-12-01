//! Terrain mode's contour list: a thumbnail of each contour, in the groups and order of
//! `terrain.groups.json`, each group on its color, hidden groups left out. The selected parcel's
//! contour is outlined, and a click gives the selected parcel the contour clicked, keeping its
//! rotation. A line above the list names the selected parcel's contour, which the list may not
//! hold.
//!
//! Contours are placed many to a session, zoomed out, so the list is laid out to scan: each group
//! is a grid of as many columns as fit, its thumbnails sharing the width, and a selection scrolls
//! the list only when its contour is out of view.

use bevy::{
    ecs::{system::SystemParam, template::EntityTemplate},
    feathers::{
        constants::fonts,
        controls::FeathersScrollbar,
        theme::{ThemeBorderColor, ThemedText},
        tokens,
    },
    picking::{events::PointerClick, pointer::PointerButton},
    prelude::*,
    text::{FontSize, FontSourceTemplate},
    ui::{ScrollIntoView, ScrollIntoViewContainer, UiGlobalTransform},
    ui_widgets::{ControlOrientation, ScrollArea},
};
use bevy_immediate::{
    attach::{BevyImmediateAttachPlugin, ImmediateAttach},
    ui::{text::ImmUiText, CapsUiFeathers},
    Imm,
};
use panoply_terrain::{
    ShapeRef, TerrainGroupsAsset, TerrainGroupsHandle, TerrainGroupsLoader, TerrainGroupsTable,
};

use crate::{
    contour_thumbnails::{ContourThumbnails, THUMBNAIL_MIN_WIDTH},
    parcel_selection::SelectedParcelEdits,
};

/// The contour a new map is filled with: a parcel left empty. Selecting one does not scroll the
/// list, which would jump away from the group being worked in.
const EMPTY_CONTOUR: u16 = 0;

/// The list's root, which `terrain_panel` places.
#[derive(Component, Default, Clone)]
pub(crate) struct ContourChooser;

/// The scrolling column of groups.
#[derive(Component)]
struct ContourScroll;

/// A contour's thumbnail in the list, and whether its image has rendered (reflected, for plans:
/// `ImageNode` does not serialize).
#[derive(Component, Reflect)]
#[reflect(Component)]
struct ContourItem {
    contour: usize,
    rendered: bool,
}

/// A thumbnail that became outlined, to scroll into view once laid out.
#[derive(Component)]
struct ScrollToContour;

pub struct ContourChooserPlugin;

impl Plugin for ContourChooserPlugin {
    fn build(&self, app: &mut App) {
        app.register_asset_loader(TerrainGroupsLoader)
            .init_asset::<TerrainGroupsAsset>()
            .init_resource::<TerrainGroupsHandle>()
            .register_type::<ContourItem>()
            .add_plugins(BevyImmediateAttachPlugin::<CapsUiFeathers, ContourChooser>::new())
            .add_systems(Update, scroll_to_contour);
    }
}

/// The contours the list shows, group by group: each visible group's color and contours.
fn shown_groups(table: &TerrainGroupsTable) -> Vec<(Srgba, Vec<usize>)> {
    table
        .0
        .iter()
        .filter(|group| group.visible)
        .map(|group| (group.color, group.contours.clone()))
        .collect()
}

#[derive(SystemParam)]
pub(crate) struct ContourChooserParams<'w, 's> {
    groups_handle: Res<'w, TerrainGroupsHandle>,
    groups: Res<'w, Assets<TerrainGroupsAsset>>,
    thumbnails: ResMut<'w, ContourThumbnails>,
    parcel: SelectedParcelEdits<'w, 's>,
    items: Query<
        'w,
        's,
        (
            &'static ContourItem,
            &'static ComputedNode,
            &'static UiGlobalTransform,
        ),
    >,
    scroll: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<ContourScroll>>,
    /// The contour outlined last frame, so a change re-outlines only the two it concerns.
    outlined: Local<'s, Option<usize>>,
}

impl ImmediateAttach<CapsUiFeathers> for ContourChooser {
    type Params = ContourChooserParams<'static, 'static>;

    /// The line naming the selected contour, then the groups' grids in a scrolling column with its
    /// scrollbar. Asks for the thumbnails in view first, then the rest in list order.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut ContourChooserParams) {
        let shape = params.parcel.shape();
        let caption = caption(shape);
        ui.ch_id("caption")
            .on_spawn_apply_scene(|| {
                bsn! {
                    Text("")
                    TextFont {
                        font: FontSourceTemplate::Families(fonts::SANS),
                        font_size: FontSize::Px(13.0),
                    }
                    ThemedText
                    Node { margin: UiRect::bottom(px(4)) }
                }
            })
            .on_spawn_insert(|| Name::new("ContourCaption"))
            .on_hash_change_text_fn(&caption, || caption.clone());

        let Some(groups) = params.groups.get(&params.groups_handle.0) else {
            return;
        };
        let groups = shown_groups(&groups.0.read().unwrap());
        let selected = shape.map(|shape| shape.shape as usize);
        let previous = std::mem::replace(&mut *params.outlined, selected);
        let aspect_ratio = params.thumbnails.aspect_ratio().unwrap_or(1.);

        let scroll = ui
            .ch_id("scroll")
            .on_spawn_insert(|| {
                (
                    Name::new("ContourScroll"),
                    ContourScroll,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        flex_grow: 1.0,
                        min_height: px(0),
                        overflow: Overflow::scroll_y(),
                        // Room for the scrollbar, beside the grids rather than over them.
                        padding: UiRect::right(px(8)),
                        ..default()
                    },
                    ScrollArea,
                )
            })
            .add(|ui| {
                for (index, (color, contours)) in groups.iter().enumerate() {
                    let color = *color;
                    ui.ch_id(("group", index))
                        .on_spawn_insert(move || group_grid(color))
                        .add(|ui| {
                            for &contour in contours {
                                let image = params.thumbnails.image(contour);
                                let is_selected = selected == Some(contour);
                                let changed = previous != selected
                                    && (previous == Some(contour) || is_selected);
                                thumbnail(ui, contour, image, aspect_ratio, is_selected, changed);
                            }
                        });
                }
            });
        let target = scroll.entity();
        ui.ch_id("scrollbar").on_spawn_apply_scene(move || {
            bsn! {
                @FeathersScrollbar {
                    @target: {EntityTemplate::Entity(target)},
                    @orientation: {ControlOrientation::Vertical}
                }
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    top: px(0),
                    bottom: px(0),
                    width: px(6),
                }
            }
        });

        let order: Vec<usize> = groups.iter().flat_map(|(_, c)| c.iter().copied()).collect();
        params
            .thumbnails
            .want(in_view_first(order, &params.items, &params.scroll));
    }
}

/// "Contour 12, turned twice", or that no parcel is selected.
fn caption(shape: Option<ShapeRef>) -> String {
    let Some(shape) = shape else {
        return "No parcel selected".to_string();
    };
    let turned = match shape.rotation {
        0 => "",
        1 => ", turned once",
        2 => ", turned twice",
        _ => ", turned three times",
    };
    format!("Contour {}{turned}", shape.shape)
}

/// A group's grid: columns at least [`THUMBNAIL_MIN_WIDTH`] wide, as many as fit, sharing the
/// width, on the group's color.
fn group_grid(color: Srgba) -> impl Bundle {
    (
        Node {
            display: Display::Grid,
            grid_template_columns: vec![RepeatedGridTrack::minmax(
                GridTrackRepetition::AutoFill,
                MinTrackSizingFunction::Px(THUMBNAIL_MIN_WIDTH),
                MaxTrackSizingFunction::Fraction(1.0),
            )],
            column_gap: px(2),
            row_gap: px(2),
            padding: UiRect::all(px(2)),
            ..default()
        },
        BackgroundColor(color.into()),
    )
}

/// A contour's item: its thumbnail once rendered, its id at the bottom right, outlined while it is
/// the selected parcel's contour. A click gives the selected parcel this contour.
fn thumbnail(
    ui: &mut Imm<CapsUiFeathers>,
    contour: usize,
    image: Option<Handle<Image>>,
    aspect_ratio: f32,
    selected: bool,
    changed: bool,
) {
    let shown = image.as_ref().map(Handle::id);
    let mut item = ui
        .ch_id(contour)
        .on_spawn_insert(move || {
            (
                Name::new(format!("Contour{contour}")),
                Node {
                    aspect_ratio: Some(aspect_ratio),
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BorderColor::all(Color::NONE),
            )
        })
        .on_spawn_observe(
            move |mut click: On<PointerClick>, mut parcel: SelectedParcelEdits| {
                click.propagate(false);
                if click.button == PointerButton::Primary {
                    parcel.set_contour(contour as u16);
                }
            },
        )
        // Transparent until rendered: an image node with no image draws white.
        .on_hash_change_insert("image", &shown, move || {
            (
                ImageNode {
                    image: image.clone().unwrap_or_default(),
                    color: if image.is_some() {
                        Color::WHITE
                    } else {
                        Color::NONE
                    },
                    ..default()
                },
                ContourItem {
                    contour,
                    rendered: image.is_some(),
                },
            )
        });
    let outline = item.will_be_spawned() || changed;
    item = item.at_this_moment_apply_commands_if(
        move |commands| {
            if selected {
                commands.insert((ThemeBorderColor(tokens::FOCUS_RING), ScrollToContour));
                if contour as u16 == EMPTY_CONTOUR {
                    commands.remove::<ScrollToContour>();
                }
            } else {
                commands
                    .remove::<ThemeBorderColor>()
                    .insert(BorderColor::all(Color::NONE));
            }
        },
        || outline,
    );
    item.add(|ui| {
        ui.ch_id("id").on_spawn_apply_scene(move || {
            bsn! {
                Text({contour.to_string()})
                TextFont {
                    font: FontSourceTemplate::Families(fonts::SANS),
                    font_size: FontSize::Px(11.0),
                }
                ThemedText
                Node {
                    position_type: PositionType::Absolute,
                    right: px(3),
                    bottom: px(1),
                }
            }
        });
    });
}

/// `order` with the contours whose items are in view of the scrolling column moved to the front,
/// each part keeping its order.
fn in_view_first(
    order: Vec<usize>,
    items: &Query<(&ContourItem, &ComputedNode, &UiGlobalTransform)>,
    scroll: &Query<(&ComputedNode, &UiGlobalTransform), With<ContourScroll>>,
) -> Vec<usize> {
    let Ok((node, transform)) = scroll.single() else {
        return order;
    };
    let view = Rect::from_center_size(transform.translation, node.size());
    let in_view: Vec<usize> = items
        .iter()
        .filter(|(_, node, transform)| {
            let item = Rect::from_center_size(transform.translation, node.size());
            !view.intersect(item).is_empty()
        })
        .map(|(item, ..)| item.contour)
        .collect();
    let (mut first, rest): (Vec<_>, Vec<_>) = order
        .into_iter()
        .partition(|contour| in_view.contains(contour));
    first.extend(rest);
    first
}

/// Scrolls each thumbnail that became outlined into view, once layout has given it a size, and
/// only as far as it is out of view.
fn scroll_to_contour(
    items: Query<(Entity, &ComputedNode), With<ScrollToContour>>,
    mut commands: Commands,
) {
    for (item, node) in &items {
        if node.size().y > 0.0 {
            commands.entity(item).remove::<ScrollToContour>();
            commands.trigger(ScrollIntoView {
                entity: item,
                container: ScrollIntoViewContainer::Nearest,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use panoply_terrain::TerrainGroup;

    fn group(name: &str, visible: bool, contours: &[usize]) -> TerrainGroup {
        TerrainGroup {
            name: name.to_string(),
            visible,
            color: Srgba::BLACK,
            contours: contours.to_vec(),
        }
    }

    /// Groups keep their order and their contours' order; a hidden group is left out.
    #[test]
    fn hidden_groups_are_left_out() {
        let table = TerrainGroupsTable(vec![
            group("default", true, &[0, 3, 7]),
            group("test", false, &[1, 2]),
            group("river", true, &[31, 32]),
        ]);
        let shown: Vec<_> = shown_groups(&table).into_iter().map(|(_, c)| c).collect();
        assert_eq!(shown, vec![vec![0, 3, 7], vec![31, 32]]);
    }

    #[test]
    fn the_caption_names_the_contour_and_its_turns() {
        assert_eq!(caption(None), "No parcel selected");
        let shape = |shape, rotation| Some(ShapeRef { shape, rotation });
        assert_eq!(caption(shape(12, 0)), "Contour 12");
        assert_eq!(caption(shape(12, 2)), "Contour 12, turned twice");
    }
}
