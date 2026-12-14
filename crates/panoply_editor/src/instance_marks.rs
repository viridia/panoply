//! Marks (`SceneryMarks`) in the view, in scenery mode: each a small sphere where it is, drawn over
//! everything, with its name to its right, so a fixture's marks, and the props that go with them,
//! can be placed by eye. Those of the selected instance; or, with none selected while the panel
//! shows an exemplar, those of each loaded instance of it, or of one that extends it, in the
//! viewpoint's realm, so an exemplar's marks are seen as they are edited.

use bevy::{
    camera::visibility::RenderLayers,
    color::palettes::css,
    prelude::*,
    ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide},
};
use panoply_core::{Viewpoint, WorldAnchor, PORTAL_APERTURE_LAYER};
use panoply_exemplar::Exemplar;
use panoply_scenery::{precinct::Precinct, scenery_element::SceneryElement, SceneryMarks};

use crate::{
    instance_labels::view_label, instance_selection::ScenerySelection, mode_selector::EditorMode,
    properties::edit::InspectedRoots, scenery_properties::exemplar_of,
};

/// A mark's sphere, in meters.
const MARK_RADIUS: f32 = 0.05;

/// Between a mark's sphere and its name, in logical pixels.
const NAME_GAP: f32 = 6.;

const MARK_COLOR: Srgba = css::ORANGE;

/// Gizmos for marks, on the apertures' layer, which only the primary camera renders.
#[derive(GizmoConfigGroup, Reflect, Default)]
struct MarkGizmos;

/// The name shown beside the `index`th mark called `name` of the anchor's instance; named
/// `ShownMark:`, the name and the index.
#[derive(Component)]
struct ShownMark {
    name: String,
    index: usize,
}

pub(crate) struct InstanceMarksPlugin;

impl Plugin for InstanceMarksPlugin {
    fn build(&self, app: &mut App) {
        app.insert_gizmo_config(
            MarkGizmos,
            GizmoConfig {
                render_layers: RenderLayers::layer(PORTAL_APERTURE_LAYER),
                // Over everything: a mark is often inside the fixture, as one at a table's top.
                depth_bias: -1.,
                ..default()
            },
        )
        .add_systems(
            Update,
            show_instance_marks.run_if(in_state(EditorMode::Scenery)),
        );
    }
}

/// The instances whose marks are shown: the selected one, or, with none, the instances of the
/// exemplar the panel shows in the viewpoint's realm's loaded precincts. Not the selected
/// precinct's alone, since choosing an exemplar from a catalog selects no precinct.
fn marked_instances(
    selection: &ScenerySelection,
    roots: &InspectedRoots,
    server: &AssetServer,
    exemplars: &Assets<Exemplar>,
    realm: Option<Entity>,
    precincts: &Query<(&Precinct, &Children)>,
    elements: &Query<&SceneryElement>,
) -> Vec<Entity> {
    if let Some(instance) = selection.instance {
        return vec![instance];
    }
    let Some(shown) = roots
        .roots
        .iter()
        .find_map(|root| exemplar_of(root.as_ref(), server))
    else {
        return Vec::new();
    };
    precincts
        .iter()
        .filter(|(precinct, _)| Some(precinct.realm) == realm)
        .flat_map(|(_, children)| children.iter())
        .filter(|&child| {
            elements.get(child).is_ok_and(|element| {
                Exemplar::chain_contains(exemplars, element.exemplar.id(), shown)
            })
        })
        .collect()
}

/// Draws the marks of the [`marked_instances`] and keeps a name beside each, despawning those of
/// marks that went, or of instances no longer marked. A name goes with its instance
/// (`WorldAnchor`), and with scenery mode.
fn show_instance_marks(
    selection: Res<ScenerySelection>,
    roots: Res<InspectedRoots>,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    viewpoint: Res<Viewpoint>,
    precincts: Query<(&Precinct, &Children)>,
    elements: Query<&SceneryElement>,
    marked: Query<(&SceneryMarks, &GlobalTransform)>,
    shown: Query<(Entity, &WorldAnchor, &ShownMark)>,
    mut gizmos: Gizmos<MarkGizmos>,
    mut commands: Commands,
) {
    let instances = marked_instances(
        &selection,
        &roots,
        &server,
        &exemplars,
        viewpoint.realm,
        &precincts,
        &elements,
    );
    // Each mark's instance and offset from its origin, in world space, turned as the instance is,
    // as the game places marks (`FoundScenery::place`), not scaled.
    let mut wanted: Vec<(Entity, &str, usize, Vec3)> = Vec::new();
    for instance in instances {
        let Ok((marks, transform)) = marked.get(instance) else {
            continue;
        };
        let rotation = transform.rotation();
        for (name, points) in &marks.0 {
            for (index, &local) in points.iter().enumerate() {
                let offset = rotation * local;
                gizmos.sphere(
                    Isometry3d::from_translation(transform.translation() + offset),
                    MARK_RADIUS,
                    MARK_COLOR,
                );
                wanted.push((instance, name, index, offset));
            }
        }
    }
    for (entity, anchor, mark) in &shown {
        let found = wanted.iter().position(|(instance, name, index, _)| {
            *instance == anchor.target && *name == mark.name && *index == mark.index
        });
        match found {
            Some(at) => {
                // A relationship is immutable: a mark moved, or its instance turned, is anchored
                // again.
                let (_, _, _, offset) = wanted.swap_remove(at);
                if anchor.offset != offset {
                    commands.entity(entity).insert(WorldAnchor {
                        target: anchor.target,
                        offset,
                    });
                }
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (target, name, index, offset) in wanted {
        commands.spawn((
            Name::new(format!("ShownMark:{name}:{index}")),
            ShownMark {
                name: name.to_owned(),
                index,
            },
            WorldAnchor { target, offset },
            Popover {
                positions: vec![PopoverPlacement {
                    side: PopoverSide::Right,
                    align: PopoverAlign::Center,
                    gap: NAME_GAP,
                }],
                window_margin: 0.,
            },
            view_label(name, MARK_COLOR.into(), &server),
        ));
    }
}
