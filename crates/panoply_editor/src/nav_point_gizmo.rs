//! Moving nav points in realm mode, at any zoom, while the Show menu's Nav points shows their
//! markers (`nav_point_markers`). A click on a marker's dot selects its point in the panel's list,
//! and the selected point has the fixtures' gizmo (`instance_gizmo`), its arrows alone, since a
//! point has no facing. A drag shows the marker where the point would go and commits at the
//! release, as one edit; Escape cancels it. Moves snap as a fixture's do, and Shift held moves
//! freely. A level move keeps the point's height: a traveler arrives on the ground below it.

use bevy::{
    picking::{
        backend::{HitData, PointerHits},
        PickingSystems,
    },
    prelude::*,
};
use bevy_action_map::prelude::*;
use panoply_core::{PrimaryCamera, Realm, Viewpoint};

use crate::{
    debug_views::DebugViews,
    instance_gizmo::{
        clear_gizmo, dragged, spawn_handles, CancelGizmoDrag, GizmoDisplay, GizmoDragKeys,
        GizmoPose, HandleDrag, HandlePress, GIZMO_ORDER, HIT_PIXELS,
    },
    mode_selector::EditorMode,
    nav_point_markers::{marked_realm, marker_layers, show_nav_points, NavPointPart},
    planning_view::ViewRays,
    realm_panel::{NavPointChange, NavPointEdits, PanelList},
    tool_readout::{clear_tool_place, ToolPlace, ToolPoint},
};

/// Over what the view draws, and under the gizmo, whose handles a neighbor's dot may overlap.
const DOT_ORDER: f32 = GIZMO_ORDER - 0.05;

pub(crate) struct NavPointGizmoPlugin;

impl Plugin for NavPointGizmoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NavPointDrag>()
            .add_context::<NavPointGizmoKeys>(|context| {
                context.active_in_state(EditorMode::Realm);
                context.bind::<FreeNavPointMove>(KeyCode::ShiftLeft);
                context.bind::<FreeNavPointMove>(KeyCode::ShiftRight);
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("NavPointGizmoKeys"), NavPointGizmoKeys));
            })
            .add_systems(OnEnter(EditorMode::Realm), |mut commands: Commands| {
                spawn_handles(&mut commands, DespawnOnExit(EditorMode::Realm));
            })
            .add_systems(
                OnExit(EditorMode::Realm),
                (drop_drag, clear_gizmo, clear_tool_place),
            )
            .add_systems(
                PreUpdate,
                pick_dots
                    .in_set(PickingSystems::Backend)
                    .run_if(in_state(EditorMode::Realm)),
            )
            .add_systems(
                Update,
                (drag_nav_point, show_gizmo)
                    .chain()
                    .before(show_nav_points)
                    .run_if(in_state(EditorMode::Realm)),
            );
    }
}

/// The gizmo's keys in realm mode.
#[derive(InputContext)]
#[context(path = "editor.nav_point_gizmo", tick = Render)]
struct NavPointGizmoKeys;

/// Held, moves without snapping.
#[derive(InputAction)]
#[action(path = "editor.nav_point_gizmo.free", output = bool, intent = Button)]
struct FreeNavPointMove;

/// The drag of a nav point in progress, if any.
#[derive(Resource, Default)]
pub(crate) struct NavPointDrag(Option<DraggedPoint>);

struct DraggedPoint {
    name: String,
    handle: HandleDrag,
    /// Where the drag puts the point.
    pos: Vec3,
}

impl NavPointDrag {
    /// Where the drag puts the point called `name`, if it is the one dragged.
    pub(crate) fn pos_of(&self, name: &str) -> Option<Vec3> {
        let drag = self.0.as_ref()?;
        (drag.name == name).then_some(drag.pos)
    }
}

/// A picking backend: reports the marker's dot nearest each pointer, within reach.
fn pick_dots(
    rays: ViewRays,
    cameras: Query<(&Camera, &GlobalTransform), With<PrimaryCamera>>,
    parts: Query<(Entity, &NavPointPart, &GlobalTransform)>,
    mut hits: MessageWriter<PointerHits>,
) {
    for (id, ray) in rays.iter() {
        let Ok((camera, camera_transform)) = cameras.get(id.camera) else {
            continue;
        };
        let project = |point: Vec3| camera.world_to_viewport(camera_transform, point).ok();
        // Any point along the ray is where the pointer is on the screen.
        let Some(cursor) = project(ray.get_point(1.)) else {
            continue;
        };
        let nearest = parts
            .iter()
            .filter(|(_, part, _)| **part == NavPointPart::Dot)
            .filter_map(|(entity, _, at)| {
                Some((entity, project(at.translation())?.distance(cursor)))
            })
            .filter(|(_, distance)| *distance <= HIT_PIXELS)
            .min_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((dot, _)) = nearest {
            hits.write(PointerHits::new(
                id.pointer,
                vec![(dot, HitData::new(id.camera, 0., None, None))],
                camera.order as f32 + DOT_ORDER,
            ));
        }
    }
}

/// Where the selected point is, if its marker shows, and its name.
fn selected_point(
    views: &DebugViews,
    viewpoint: &Viewpoint,
    realms: &Query<&Realm>,
    list: &PanelList,
    edits: &NavPointEdits,
) -> Option<(String, Vec3)> {
    let realm = marked_realm(views, viewpoint, realms)?;
    let name = list.selected()?;
    let point = edits.point(&name)?;
    (point.realm == realm.name).then_some((name, point.pos))
}

/// Starts, follows, cancels and ends drags of the selected point.
fn drag_nav_point(
    mut press: HandlePress,
    keys: ContextActions<NavPointGizmoKeys>,
    drag_keys: ContextActions<GizmoDragKeys>,
    rays: ViewRays,
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    list: PanelList,
    mut edits: NavPointEdits,
    mut drag: ResMut<NavPointDrag>,
    mut place: ResMut<ToolPlace>,
) {
    let (pressed, just_pressed) = press.read();
    let ray = rays.mouse();
    let selected = selected_point(&views, &viewpoint, &realms, &list, &edits);

    // A drag whose point went, or is no longer selected, as when an undo took it out.
    let name = selected.as_ref().map(|(name, _)| name);
    if drag.0.as_ref().is_some_and(|drag| Some(&drag.name) != name)
        || drag_keys.fired::<CancelGizmoDrag>()
    {
        drag.0 = None;
    }

    if let (Some(part), true, Some((name, pos)), Some(ray)) =
        (pressed, just_pressed, &selected, ray)
    {
        drag.0 = HandleDrag::new(part, ray, *pos, 0.).map(|handle| DraggedPoint {
            name: name.clone(),
            handle,
            pos: *pos,
        });
    }

    if let Some(current) = drag.0.as_mut() {
        let free = keys.value::<FreeNavPointMove>();
        if let Some((pos, _)) = ray.and_then(|ray| dragged(&current.handle, ray, free)) {
            current.pos = pos;
        }
    }

    if pressed.is_none() {
        if let (Some(done), Some((_, from))) = (drag.0.take(), selected) {
            if done.pos != from {
                edits.make(NavPointChange::Move {
                    name: done.name,
                    pos: done.pos,
                });
            }
        }
    }

    place.set_if_neq(ToolPlace(drag.0.as_ref().map(|drag| ToolPoint {
        position: drag.pos,
        size: None,
    })));
}

/// Puts the gizmo on the selected point, or where a drag shows it.
fn show_gizmo(
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    list: PanelList,
    edits: NavPointEdits,
    drag: Res<NavPointDrag>,
    mut display: GizmoDisplay,
) {
    let pose =
        selected_point(&views, &viewpoint, &realms, &list, &edits).map(|(name, pos)| GizmoPose {
            origin: drag.pos_of(&name).unwrap_or(pos),
            facing: None,
        });
    let held = drag.0.as_ref().map(|drag| drag.handle.part);
    display.show(pose, held, marker_layers());
}

fn drop_drag(mut drag: ResMut<NavPointDrag>) {
    drag.0 = None;
}
