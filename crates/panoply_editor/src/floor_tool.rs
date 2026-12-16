//! Scenery mode's floor tool, after faery's `StampFloorTool` and `DrawFloorTool`: floors stamped or
//! drawn on the current tier, joined to floors of their type and cut out of others
//! ([`floor_stamp`](crate::floor_stamp)). The tool's shape says how:
//!
//! - Tiles: a press and drag covers whole meters, from the press to the pointer, as the wall tool's
//!   does. The shapes reach past them by a quarter or a half meter, so a floor can run under the
//!   walls around it, and the octagon's corners are cut.
//! - Drawing: each click adds a corner, on the quarter meter grid, and a click on the first closes
//!   the outline.
//!
//! The list's `(erase)` row cuts the shape out of every floor instead. Escape drops a drag or an
//! unfinished outline. A floor is one precinct's, the one the press was in, and stops at its edge.
//!
//! The pointer comes through picking (D94): the tier's level plane is one entity, which a backend
//! reports wherever the pointer's ray meets it, and whose observers note presses and releases.

use bevy::{
    app::Propagate,
    camera::visibility::RenderLayers,
    color::palettes::css,
    picking::{
        backend::{ray::RayMap, HitData, PointerHits},
        events::{PointerDragEnd, PointerPress, PointerRelease},
        pointer::PointerButton,
        PickingSystems,
    },
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};
use bevy_action_map::prelude::*;
use panoply_core::{PrimaryCamera, Realm, Viewpoint};
use panoply_exemplar::EntryCatalog;
use panoply_overlays::{
    AddOverlay, DrawPlane, OverlayColor, OverlayShape, PolygonOptions, ShapeBuilder,
};
use panoply_scenery::{precinct::Precinct, FloorSurface, PRECINCT_SIZE_F};

use crate::{
    catalog_entries::named_entries,
    exemplar_list::{SceneryChoices, ERASE},
    floor_stamp::{clip_to_precinct, stamp_floor},
    instance_gizmo::GIZMO_ORDER,
    mode_selector::SceneryTool,
    precinct_edit::PrecinctEdits,
    scenery_pointer::{SceneryPointer, SceneryPointerSystems, SceneryTier},
    terrain_cursor::level_point,
    toast::ShowToast,
    tool_readout::{clear_tool_place, ToolPlace, ToolPoint},
};

/// How the floor tool makes a floor's outline.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FloorShape {
    /// Corner by corner.
    Draw,
    /// Whole meters.
    #[default]
    Tiles,
    /// Whole meters and a quarter meter around them.
    TilesQuarter,
    /// Whole meters and a half meter around them.
    TilesHalf,
    /// As `TilesHalf`, its corners cut by a meter.
    Octagon,
}

/// How far the octagon's corners are cut along each side, in meters.
const OCTAGON_CUT: f32 = 1.;

/// The spacing of the points a drawn floor's corners snap to, in meters.
const DRAW_STEP: f32 = 0.25;

impl FloorShape {
    /// The outline covering the tiles from `anchor` to `corner`, each named by its lowest corner,
    /// cut to the precinct.
    fn outline(self, anchor: Vec2, corner: Vec2) -> Vec<Vec2> {
        let reach = match self {
            FloorShape::Draw | FloorShape::Tiles => 0.,
            FloorShape::TilesQuarter => 0.25,
            FloorShape::TilesHalf | FloorShape::Octagon => 0.5,
        };
        let min = anchor.min(corner) - reach;
        let max = anchor.max(corner) + 1. + reach;
        let cut = if self == FloorShape::Octagon {
            OCTAGON_CUT
        } else {
            0.
        };
        clip_to_precinct(&[
            Vec2::new(min.x + cut, min.y),
            Vec2::new(max.x - cut, min.y),
            Vec2::new(max.x, min.y + cut),
            Vec2::new(max.x, max.y - cut),
            Vec2::new(max.x - cut, max.y),
            Vec2::new(min.x + cut, max.y),
            Vec2::new(min.x, max.y - cut),
            Vec2::new(min.x, min.y + cut),
        ])
    }
}

/// The floor tool's options, saved between runs.
#[derive(Resource, SettingsGroup, Reflect, Clone, Copy, PartialEq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "floor_tool")]
pub struct FloorToolSettings {
    pub shape: FloorShape,
}

/// The tile at `point`, in a precinct's coordinates, kept within the precinct.
fn tile_at(point: Vec2) -> Vec2 {
    point
        .floor()
        .clamp(Vec2::ZERO, Vec2::splat(PRECINCT_SIZE_F - 1.))
}

/// The point a corner drawn at `point` snaps to, kept within the precinct.
fn corner_at(point: Vec2) -> Vec2 {
    ((point / DRAW_STEP).round() * DRAW_STEP).clamp(Vec2::ZERO, Vec2::splat(PRECINCT_SIZE_F))
}

/// A floor being made, in the precinct its first press was in; its points are in the precinct's
/// coordinates.
#[derive(Clone, PartialEq, Debug)]
struct FloorDraft {
    precinct: Entity,
    coords: IVec2,
    outline: DraftOutline,
}

#[derive(Clone, PartialEq, Debug)]
enum DraftOutline {
    /// The tiles where a drag began and where it is.
    Tiles { anchor: Vec2, corner: Vec2 },
    /// The corners drawn so far.
    Corners(Vec<Vec2>),
}

/// Whether a click at `corner` closes the outline `corners`.
fn closes(corners: &[Vec2], corner: Vec2) -> bool {
    corners.len() > 2 && corners[0] == corner
}

/// The floor being made, if any; read by `FloorDraftKeys`.
#[derive(Resource, Default)]
struct FloorDraftState(Option<FloorDraft>);

/// What the tier's plane has had from the primary button since the tool last looked.
#[derive(Resource, Default)]
struct FloorPresses {
    pressed: bool,
    released: bool,
}

/// Escape drops the floor being made. Above `AppControl`, whose Escape quits, and consumed, as the
/// wall drag's is.
#[derive(InputContext)]
#[context(path = "editor.floor_draft", tick = Render, priority = 500)]
pub struct FloorDraftKeys;

/// Drop the drag or the unfinished outline.
#[derive(InputAction)]
#[action(path = "editor.floor_draft.cancel", output = bool, intent = Button)]
pub struct CancelFloorDraft;

/// The outline a release or a closing click would stamp, as far as it goes, and the corners to
/// mark, in the world's x and z, at `height`.
#[derive(Component, Reflect, Clone, PartialEq, Default)]
#[reflect(Component)]
pub struct FloorCursor {
    outline: Vec<Vec2>,
    closed: bool,
    corners: Vec<Vec2>,
    height: f32,
}

impl OverlayShape for FloorCursor {
    fn draw(&self, builder: &mut ShapeBuilder) {
        builder
            .with_draw_plane(DrawPlane::XZ)
            .with_offset(self.height + CURSOR_LIFT)
            .with_stroke_width(CURSOR_STROKE)
            .stroke_polygon(
                &self.outline,
                PolygonOptions {
                    closed: self.closed,
                    ..default()
                },
            );
        for &corner in &self.corners {
            builder.fill_rect(Rect::from_center_half_size(
                corner,
                Vec2::splat(CORNER_HALF),
            ));
        }
    }
}

/// The cursor's stroke, in meters.
const CURSOR_STROKE: f32 = 0.08;

/// Half the side of a marked corner's square, in meters.
const CORNER_HALF: f32 = 0.1;

/// How far above the tier the cursor is drawn, so its depth does not tie with a floor's.
const CURSOR_LIFT: f32 = 0.01;

/// The current tier's level plane, as picking reports it.
#[derive(Component)]
struct FloorPlane;

pub struct FloorToolPlugin;

impl Plugin for FloorToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FloorDraftState>()
            .init_resource::<FloorPresses>()
            .register_type::<FloorToolSettings>()
            .add_overlay::<FloorCursor>()
            .add_context::<FloorDraftKeys>(|context| {
                context.active_if(|draft: Res<FloorDraftState>| draft.0.is_some());
                context.bind::<CancelFloorDraft>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("FloorDraftKeys"), FloorDraftKeys));
            })
            .add_systems(OnEnter(SceneryTool::PlaceFloor), spawn_floor_tool)
            .add_systems(
                OnExit(SceneryTool::PlaceFloor),
                (clear_draft, clear_tool_place),
            )
            .add_systems(
                PreUpdate,
                pick_floor_plane
                    .in_set(PickingSystems::Backend)
                    .run_if(in_state(SceneryTool::PlaceFloor)),
            )
            .add_systems(
                Update,
                (update_floor_tool, show_floor_cursor)
                    .chain()
                    .after(SceneryPointerSystems)
                    .run_if(in_state(SceneryTool::PlaceFloor)),
            );
    }
}

fn spawn_floor_tool(mut commands: Commands) {
    commands.spawn((
        Name::new("FloorCursor"),
        FloorCursor::default(),
        OverlayColor {
            base: css::SILVER.with_alpha(0.9).into(),
            underlay: 0.8,
        },
        Propagate(RenderLayers::none()),
        Transform::default(),
        Visibility::default(),
        DespawnOnExit(SceneryTool::PlaceFloor),
    ));
    // A release over the plane, or the end of a drag that left it.
    commands
        .spawn((
            Name::new("FloorPlane"),
            FloorPlane,
            DespawnOnExit(SceneryTool::PlaceFloor),
        ))
        .observe(
            |mut press: On<PointerPress>, mut presses: ResMut<FloorPresses>| {
                if press.button == PointerButton::Primary {
                    press.propagate(false);
                    presses.pressed = true;
                }
            },
        )
        .observe(
            |mut release: On<PointerRelease>, mut presses: ResMut<FloorPresses>| {
                if release.button == PointerButton::Primary {
                    release.propagate(false);
                    presses.released = true;
                }
            },
        )
        .observe(
            |mut end: On<PointerDragEnd>, mut presses: ResMut<FloorPresses>| {
                if end.button == PointerButton::Primary {
                    end.propagate(false);
                    presses.released = true;
                }
            },
        );
}

fn clear_draft(mut draft: ResMut<FloorDraftState>, mut presses: ResMut<FloorPresses>) {
    draft.0 = None;
    *presses = default();
}

/// A picking backend for the floor tool: reports the tier's plane wherever a pointer's ray meets
/// it, ahead of the ground and scenery, which the tool works through, and behind the view's
/// widgets.
fn pick_floor_plane(
    rays: Res<RayMap>,
    cameras: Query<&Camera, With<PrimaryCamera>>,
    tier: Res<SceneryTier>,
    planes: Query<Entity, With<FloorPlane>>,
    mut hits: MessageWriter<PointerHits>,
) {
    let Ok(plane) = planes.single() else {
        return;
    };
    for (&id, &ray) in rays.iter() {
        let Ok(camera) = cameras.get(id.camera) else {
            continue;
        };
        let Some(point) = level_point(ray, tier.height()) else {
            continue;
        };
        let hit = HitData::new(id.camera, ray.origin.distance(point), Some(point), None);
        hits.write(PointerHits::new(
            id.pointer,
            vec![(plane, hit)],
            camera.order as f32 + GIZMO_ORDER,
        ));
    }
}

/// The floor chosen in the list: its name, and its `file#Label` path, or `None` for `(erase)`.
fn chosen_floor(
    choices: &SceneryChoices,
    server: &AssetServer,
    catalogs: &Assets<EntryCatalog<FloorSurface>>,
) -> Option<(String, Option<String>)> {
    let name = choices.choice(SceneryTool::PlaceFloor)?;
    if name == ERASE {
        return Some((name, None));
    }
    let (_, id) = named_entries(server, catalogs)
        .into_iter()
        .find(|(found, _)| *found == name)?;
    let path = server.get_path(id)?.to_string();
    Some((name, Some(path)))
}

/// Follows the pointer and the tool's shape; starts, extends, drops and finishes a floor, editing
/// the precinct as it is finished.
fn update_floor_tool(
    pointer: Res<SceneryPointer>,
    tier: Res<SceneryTier>,
    settings: Res<FloorToolSettings>,
    choices: Res<SceneryChoices>,
    server: Res<AssetServer>,
    catalogs: Res<Assets<EntryCatalog<FloorSurface>>>,
    keys: ContextActions<FloorDraftKeys>,
    precincts: Query<&Precinct>,
    mut presses: ResMut<FloorPresses>,
    mut state: ResMut<FloorDraftState>,
    mut edits: PrecinctEdits,
    mut commands: Commands,
) {
    let FloorPresses { pressed, released } = std::mem::take(&mut *presses);
    let drawing = settings.shape == FloorShape::Draw;
    // A change of shape between drawing and tiles drops what the other began.
    let dropped = keys.fired::<CancelFloorDraft>()
        || state
            .0
            .as_ref()
            .is_some_and(|draft| drawing != matches!(draft.outline, DraftOutline::Corners(_)));
    if dropped {
        state.0 = None;
    }
    let local = |coords: IVec2, point: Vec3| point.xz() - coords.as_vec2() * PRECINCT_SIZE_F;

    let mut finished = false;
    match (&mut state.0, pointer.point) {
        (Some(draft), Some(point)) => {
            let point = local(draft.coords, point);
            match &mut draft.outline {
                DraftOutline::Tiles { corner, .. } => *corner = tile_at(point),
                DraftOutline::Corners(corners) if pressed => {
                    let corner = corner_at(point);
                    if closes(corners, corner) {
                        finished = true;
                    } else if corners.last() != Some(&corner) {
                        corners.push(corner);
                    }
                }
                DraftOutline::Corners(_) => {}
            }
        }
        (None, Some(point)) if pressed => {
            if chosen_floor(&choices, &server, &catalogs).is_none() {
                commands.write_message(ShowToast("Choose a floor to place".into()));
            } else if let Some((precinct, coords)) = pointer.precinct {
                let point = local(coords, point);
                let outline = if drawing {
                    DraftOutline::Corners(vec![corner_at(point)])
                } else {
                    let anchor = tile_at(point);
                    DraftOutline::Tiles {
                        anchor,
                        corner: anchor,
                    }
                };
                state.0 = Some(FloorDraft {
                    precinct,
                    coords,
                    outline,
                });
            }
        }
        _ => {}
    }
    finished |= released && !drawing;

    let Some(done) = state.0.take_if(|_| finished) else {
        return;
    };
    let outline = match done.outline {
        DraftOutline::Tiles { anchor, corner } => settings.shape.outline(anchor, corner),
        DraftOutline::Corners(corners) => corners,
    };
    let (Ok(precinct), Some((name, path))) = (
        precincts.get(done.precinct),
        chosen_floor(&choices, &server, &catalogs),
    ) else {
        return;
    };
    edits.edit_precinct(done.precinct, precinct, |asset| {
        let label = match &path {
            Some(_) => format!("Place {name}"),
            None => "Erase floor".to_string(),
        };
        stamp_floor(asset, tier.0, &outline, path).then(|| label.into())
    });
}

/// Shows the floor being made, or, hovering, the tile a click would cover or the corner it would
/// begin at; and where the pointer's tile or corner is, with the size of a drag.
fn show_floor_cursor(
    pointer: Res<SceneryPointer>,
    tier: Res<SceneryTier>,
    settings: Res<FloorToolSettings>,
    state: Res<FloorDraftState>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    mut place: ResMut<ToolPlace>,
    mut cursors: Query<(&mut FloorCursor, &mut Propagate<RenderLayers>)>,
) {
    let height = tier.height();
    let coords = state
        .0
        .as_ref()
        .map(|draft| draft.coords)
        .or(pointer.precinct.map(|(_, coords)| coords));
    let (mut cursor, mut at) = (FloorCursor::default(), None);
    if let Some((coords, point)) = coords.zip(pointer.point) {
        let origin = coords.as_vec2() * PRECINCT_SIZE_F;
        let point = point.xz() - origin;
        let mut size = None;
        let position;
        if settings.shape == FloorShape::Draw {
            let corner = corner_at(point);
            let drawn = match state.0.as_ref().map(|draft| &draft.outline) {
                Some(DraftOutline::Corners(corners)) => corners.as_slice(),
                _ => &[],
            };
            cursor.closed = closes(drawn, corner);
            cursor.outline = drawn.to_vec();
            if !cursor.closed {
                cursor.outline.push(corner);
            }
            cursor.corners = drawn.first().copied().into_iter().chain([corner]).collect();
            position = corner;
        } else {
            let (anchor, corner) = match state.0.as_ref().map(|draft| &draft.outline) {
                Some(DraftOutline::Tiles { anchor, corner }) => (*anchor, *corner),
                _ => (tile_at(point), tile_at(point)),
            };
            cursor.outline = settings.shape.outline(anchor, corner);
            cursor.closed = true;
            position = corner + 0.5;
            if state.0.is_some() {
                size = Some((corner - anchor).abs() + 1.);
            }
        }
        cursor.height = height;
        for point in cursor.outline.iter_mut().chain(&mut cursor.corners) {
            *point += origin;
        }
        at = Some(ToolPoint {
            position: (position + origin).extend(height).xzy(),
            size,
        });
    }
    place.set_if_neq(ToolPlace(at));

    let layer = viewpoint
        .realm
        .and_then(|e| realms.get(e).ok())
        .map_or(RenderLayers::none(), |r| r.layer.clone());
    for (mut shown, mut propagate) in &mut cursors {
        shown.set_if_neq(cursor.clone());
        propagate.set_if_neq(Propagate(layer.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(outline: &[Vec2]) -> Rect {
        outline
            .iter()
            .fold(Rect::EMPTY, |rect, &point| rect.union_point(point))
    }

    #[test]
    fn each_shape_reaches_past_its_tiles() {
        // Dragged up and to the left, as far as two tiles by one.
        let (anchor, corner) = (Vec2::new(11., 20.), Vec2::new(10., 20.));
        let cases = [
            (FloorShape::Tiles, 0., 4),
            (FloorShape::TilesQuarter, 0.25, 4),
            (FloorShape::TilesHalf, 0.5, 4),
            (FloorShape::Octagon, 0.5, 6),
        ];
        for (shape, reach, corners) in cases {
            let outline = shape.outline(anchor, corner);
            let expected = Rect::new(10., 20., 12., 21.).inflate(reach);
            assert_eq!(bounds(&outline), expected, "{shape:?}");
            // One tile deep, the octagon's cuts meet at its ends.
            assert_eq!(outline.len(), corners, "{shape:?}: {outline:?}");
        }
    }

    #[test]
    fn a_shape_stops_at_the_precincts_edge() {
        let outline = FloorShape::TilesHalf.outline(Vec2::ZERO, Vec2::ZERO);
        assert_eq!(bounds(&outline), Rect::new(0., 0., 1.5, 1.5));
    }

    #[test]
    fn points_snap_within_the_precinct() {
        assert_eq!(tile_at(Vec2::new(3.9, 70.)), Vec2::new(3., 63.));
        assert_eq!(corner_at(Vec2::new(3.4, 70.)), Vec2::new(3.5, 64.));
    }

    #[test]
    fn a_click_on_the_first_corner_closes_an_outline_of_three() {
        let corners = [Vec2::ZERO, Vec2::X, Vec2::Y];
        assert!(closes(&corners, Vec2::ZERO));
        assert!(!closes(&corners, Vec2::X));
        assert!(!closes(&corners[..2], Vec2::ZERO));
    }
}
