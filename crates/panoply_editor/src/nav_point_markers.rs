//! The Show menu's Nav points: while editing, in any mode and at any zoom, the planning view's
//! too, a line rises from each nav point of the viewed realm to a dot, with the point's name to
//! its right. A marker keeps its size on screen, as the gizmo does.

use bevy::{
    app::Propagate, camera::visibility::RenderLayers, color::palettes::css,
    platform::collections::HashMap, prelude::*,
};
use panoply_core::{
    GameMode, NavPoint, NavPointsAsset, NavPointsHandleResource, PrimaryCamera, Realm,
    ShownWhilePlanning, Viewpoint, WorldAnchor, PLANNING_LAYER, PORTAL_APERTURE_LAYER,
};
use panoply_overlays::{
    AddOverlay, DrawPlane, OverlayColor, OverlayShape, PolygonOptions, ShapeBuilder,
};

use crate::{
    debug_views::DebugViews,
    instance_gizmo::{arrow_rotation, GIZMO_SCALE},
    instance_labels::view_label,
};

/// The line's height, in the gizmo's units: past the end of its up arrow, which would cover a
/// shorter one.
const POLE_HEIGHT: f32 = 1.3;
const POLE_STROKE: f32 = 0.02;

const DOT_RADIUS: f32 = 0.06;
const DOT_SEGMENTS: u32 = 16;

/// Between the dot's middle and the name, in logical pixels.
const NAME_GAP: f32 = 8.;

const MARKER_COLOR: Srgba = css::AQUA;

/// The marker of the nav point it names, at the point's place; named `NavPointMarker:` and the
/// name.
#[derive(Component)]
struct NavPointMarker(String);

/// A marker's children, each turned to face the camera.
#[derive(Component, Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[reflect(Component)]
enum NavPointPart {
    #[default]
    Pole,
    Dot,
}

impl OverlayShape for NavPointPart {
    fn draw(&self, builder: &mut ShapeBuilder) {
        builder.with_draw_plane(DrawPlane::XY);
        match self {
            NavPointPart::Pole => builder.with_stroke_width(POLE_STROKE).stroke_polygon(
                &[Vec2::ZERO, Vec2::new(0., POLE_HEIGHT)],
                PolygonOptions::default(),
            ),
            NavPointPart::Dot => builder.fill_circle(Vec2::ZERO, DOT_RADIUS, DOT_SEGMENTS),
        };
    }
}

pub(crate) struct NavPointMarkersPlugin;

impl Plugin for NavPointMarkersPlugin {
    fn build(&self, app: &mut App) {
        app.add_overlay::<NavPointPart>()
            .add_systems(Update, show_nav_points.run_if(in_state(GameMode::Edit)));
    }
}

/// Keeps a marker at each nav point of the viewed realm while the Show menu asks, following the
/// points as they are edited, and despawns the rest. A name goes with its marker (`WorldAnchor`).
fn show_nav_points(
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    handle: Res<NavPointsHandleResource>,
    assets: Res<Assets<NavPointsAsset>>,
    camera: Single<&GlobalTransform, With<PrimaryCamera>>,
    mut markers: Query<(Entity, &NavPointMarker, &mut Transform), Without<NavPointPart>>,
    mut parts: Query<(&NavPointPart, &mut Transform)>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    let realm = viewpoint
        .realm
        .filter(|_| views.nav_points)
        .and_then(|realm| realms.get(realm).ok());
    let mut wanted: HashMap<&str, &NavPoint> = realm
        .zip(assets.get(&handle.0))
        .into_iter()
        .flat_map(|(realm, points)| points.0.iter().filter(|p| p.realm == realm.name))
        .map(|point| (point.name.as_str(), point))
        .collect();
    let place = |point: &NavPoint| {
        let distance = camera.translation().distance(point.pos);
        Transform::from_translation(point.pos).with_scale(Vec3::splat(distance * GIZMO_SCALE))
    };
    for (entity, marker, mut transform) in &mut markers {
        match wanted.remove(marker.0.as_str()) {
            Some(point) => {
                transform.set_if_neq(place(point));
            }
            None => commands.entity(entity).despawn(),
        }
    }
    let part_place = |part: NavPointPart| match part {
        NavPointPart::Pole => {
            Transform::from_rotation(arrow_rotation(Vec3::Y, camera.back().as_vec3()))
        }
        NavPointPart::Dot => {
            Transform::from_xyz(0., POLE_HEIGHT, 0.).with_rotation(camera.rotation())
        }
    };
    for (&part, mut transform) in &mut parts {
        transform.set_if_neq(part_place(part));
    }
    for (name, point) in wanted {
        let marker = commands
            .spawn((
                Name::new(format!("NavPointMarker:{name}")),
                NavPointMarker(name.to_owned()),
                place(point),
                Visibility::default(),
                // The primary camera alone renders these: one zoomed in, the other in the
                // planning view.
                Propagate(RenderLayers::from_layers(&[
                    PORTAL_APERTURE_LAYER,
                    PLANNING_LAYER,
                ])),
                DespawnOnExit(GameMode::Edit),
            ))
            .id();
        let [_, dot] = [NavPointPart::Pole, NavPointPart::Dot].map(|part| {
            commands
                .spawn((
                    part,
                    OverlayColor {
                        base: MARKER_COLOR.into(),
                        underlay: 0.4,
                    },
                    part_place(part),
                    ChildOf(marker),
                ))
                .id()
        });
        commands.spawn((
            Name::new(format!("NavPointName:{name}")),
            WorldAnchor::over(dot, 0.),
            WorldAnchor::right_of_point(NAME_GAP),
            ShownWhilePlanning,
            view_label(name, MARKER_COLOR.into(), &server),
        ));
    }
}
