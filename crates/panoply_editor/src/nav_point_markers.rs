//! The Show menu's Nav points: while editing, in any mode and at any zoom, the planning view's
//! too, a line rises from each nav point of the viewed realm to a dot, with the point's name to
//! its right. A marker keeps its size on screen, as the gizmo does. In realm mode, the marker of
//! the point selected in the panel's list is lit, and `nav_point_gizmo` moves it.

use bevy::{
    app::Propagate,
    camera::visibility::RenderLayers,
    color::palettes::css,
    picking::{events::PointerClick, pointer::PointerButton},
    platform::collections::HashMap,
    prelude::*,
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
    nav_point_gizmo::NavPointDrag,
    realm_panel::PanelList,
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
const SELECTED_COLOR: Srgba = css::YELLOW;

/// The marker of the nav point it names, at the point's place; named `NavPointMarker:` and the
/// name.
#[derive(Component)]
pub(crate) struct NavPointMarker(String);

/// A marker's children, each turned to face the camera.
#[derive(Component, Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[reflect(Component)]
pub(crate) enum NavPointPart {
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

/// The viewed realm, while the Show menu asks for its nav points' markers.
pub(crate) fn marked_realm<'a>(
    views: &DebugViews,
    viewpoint: &Viewpoint,
    realms: &'a Query<&Realm>,
) -> Option<&'a Realm> {
    viewpoint
        .realm
        .filter(|_| views.nav_points)
        .and_then(|realm| realms.get(realm).ok())
}

/// Two layers that the primary camera alone renders: one zoomed in, the other in the planning view.
pub(crate) fn marker_layers() -> RenderLayers {
    RenderLayers::from_layers(&[PORTAL_APERTURE_LAYER, PLANNING_LAYER])
}

/// Observer on a marker's dot, which picking reports in realm mode alone: selects its point.
fn select_clicked(
    mut click: On<PointerClick>,
    parents: Query<&ChildOf>,
    markers: Query<&NavPointMarker>,
    mut list: PanelList,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    let marker = parents
        .get(click.entity)
        .and_then(|child_of| markers.get(child_of.parent()));
    if let Ok(marker) = marker {
        list.select(Some(marker.0.clone()));
    }
}

/// Keeps a marker at each nav point of the viewed realm while the Show menu asks, following the
/// points as they are edited or dragged, and despawns the rest. A name goes with its marker
/// (`WorldAnchor`).
pub(crate) fn show_nav_points(
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    handle: Res<NavPointsHandleResource>,
    assets: Res<Assets<NavPointsAsset>>,
    camera: Single<&GlobalTransform, With<PrimaryCamera>>,
    mut markers: Query<(Entity, &NavPointMarker, &mut Transform), Without<NavPointPart>>,
    mut parts: Query<(&NavPointPart, &ChildOf, &mut Transform, &mut OverlayColor)>,
    list: PanelList,
    drag: Res<NavPointDrag>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    let mut wanted: HashMap<&str, &NavPoint> = marked_realm(&views, &viewpoint, &realms)
        .zip(assets.get(&handle.0))
        .into_iter()
        .flat_map(|(realm, points)| points.0.iter().filter(|p| p.realm == realm.name))
        .map(|point| (point.name.as_str(), point))
        .collect();
    let place = |point: &NavPoint| {
        let pos = drag.pos_of(&point.name).unwrap_or(point.pos);
        let distance = camera.translation().distance(pos);
        Transform::from_translation(pos).with_scale(Vec3::splat(distance * GIZMO_SCALE))
    };
    let selected = list.selected();
    let mut lit = None;
    for (entity, marker, mut transform) in &mut markers {
        if selected.as_ref() == Some(&marker.0) {
            lit = Some(entity);
        }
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
    for (&part, child_of, mut transform, mut color) in &mut parts {
        transform.set_if_neq(part_place(part));
        let base = if lit == Some(child_of.parent()) {
            SELECTED_COLOR
        } else {
            MARKER_COLOR
        };
        if color.base != base.into() {
            color.base = base.into();
        }
    }
    for (name, point) in wanted {
        let marker = commands
            .spawn((
                Name::new(format!("NavPointMarker:{name}")),
                NavPointMarker(name.to_owned()),
                place(point),
                Visibility::default(),
                Propagate(marker_layers()),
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
        commands.entity(dot).observe(select_clicked);
        commands.spawn((
            Name::new(format!("NavPointName:{name}")),
            WorldAnchor::over(dot, 0.),
            WorldAnchor::right_of_point(NAME_GAP),
            ShownWhilePlanning,
            view_label(name, MARKER_COLOR.into(), &server),
        ));
    }
}
