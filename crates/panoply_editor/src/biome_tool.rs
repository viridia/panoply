//! Terrain mode's biome brush. The terrain map holds a biome for each corner of the parcel grid, and
//! the ground and plants mix between a parcel's four, so the brush paints corners: the four of the
//! parcel under the pointer, or the nearest one alone. It is chosen by choosing a biome
//! (`biome_list`), and needs no parcel selected.
//!
//! While it is chosen, a dot at each corner in view shows its biome's color, and a ring marks each
//! corner that a press would paint. A drag is one edit, which Escape takes back. With Alt held, a
//! press takes the biome of the nearest corner instead.

use bevy::{
    app::Propagate,
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    picking::{
        events::{PointerDragEnd, PointerMove, PointerPress, PointerRelease},
        hover::HoverMap,
        pointer::{PointerButton, PointerId},
    },
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsDeferred, SettingsGroup},
};
use bevy_action_map::prelude::*;
use panoply_core::{realm_physics::collision_groups, Realm, RealmPhysics, Viewpoint};
use panoply_overlays::{AddOverlay, DrawPlane, OverlayColor, OverlayShape, ShapeBuilder};
use panoply_terrain::{
    BiomesAsset, BiomesHandle, Parcel, TerrainMap, TerrainMapAsset, PARCEL_SIZE_F, WATER_HEIGHT,
};

use crate::{
    mode_selector::TerrainTool,
    shell::SAVE_DELAY,
    terrain_map_edit::TerrainMapEdits,
    tool_readout::{ToolPlace, ToolPlaceName, ToolPoint},
    undo::UndoStack,
};

/// A dot's radius, and that of the ring around one the brush would paint, in meters.
const DOT_RADIUS: f32 = 0.45;
const RING_RADIUS: f32 = 0.9;
const RING_STROKE: f32 = 0.2;
const SEGMENTS: u32 = 20;

/// How far above the ground they are drawn, so that a gentle slope does not cut into them.
const DOT_LIFT: f32 = 0.1;

/// The height a corner's ground is looked for from, and how far down, in meters: past the highest
/// and lowest ground.
const PROBE_TOP: f32 = 200.;
const PROBE_RANGE: f32 = 400.;

/// How far apart a drag's path is painted at, in meters: well within a parcel, so that a quick drag
/// leaves no gaps.
const STROKE_STEP: f32 = 4.;

/// The corners a press paints.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BiomeBrushSize {
    /// The four of the parcel under the pointer.
    #[default]
    Parcel,
    /// The one nearest the pointer.
    Corner,
}

impl BiomeBrushSize {
    /// The corners painted at `point`, in the world's coordinates, each named by the parcel it is
    /// the (0, 0) corner of.
    fn corners(self, point: Vec3) -> Vec<IVec2> {
        match self {
            Self::Parcel => {
                let parcel = (point.xz() / PARCEL_SIZE_F).floor().as_ivec2();
                [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE]
                    .map(|corner| parcel + corner)
                    .to_vec()
            }
            Self::Corner => vec![nearest_corner(point)],
        }
    }
}

fn nearest_corner(point: Vec3) -> IVec2 {
    (point.xz() / PARCEL_SIZE_F).round().as_ivec2()
}

/// The points a drag from `from` to `to` paints at, both included.
fn stroke_points(from: Vec3, to: Vec3) -> impl Iterator<Item = Vec3> {
    let steps = (from.xz().distance(to.xz()) / STROKE_STEP).ceil().max(1.) as u32;
    (0..=steps).map(move |i| from.lerp(to, i as f32 / steps as f32))
}

/// The brush's options, saved between runs.
#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "biome_brush")]
pub struct BiomeBrushSettings {
    /// The biome painted, by name.
    pub biome: Option<String>,
    pub size: BiomeBrushSize,
}

/// Each biome's name and color, in the order of the indices a terrain map holds. A copy, since
/// building parcels holds the biomes table's lock.
#[derive(Resource, Clone, PartialEq, Debug, Default)]
pub(crate) struct BiomeLegend(pub Vec<(String, Color)>);

impl BiomeLegend {
    /// The index of the biome called `name`.
    fn index(&self, name: &str) -> Option<u8> {
        let index = self.0.iter().position(|(found, _)| found == name)?;
        u8::try_from(index).ok()
    }
}

/// A drag in progress.
#[derive(Clone, Copy, PartialEq, Debug)]
struct BiomeStroke {
    biome: u8,
    /// Where the pointer last was, in the world's coordinates.
    point: Vec3,
    /// Whether it has changed the map.
    changed: bool,
}

/// The brush's drag, while there is one.
#[derive(Resource, Default)]
struct BiomePainting {
    stroke: Option<BiomeStroke>,
    /// Counts the drags, so that each is one edit in the history.
    gesture: u32,
}

impl BiomePainting {
    /// Paints from where the pointer last was to `point`.
    fn paint_to(&mut self, point: Vec3, size: BiomeBrushSize, edits: &mut TerrainMapEdits) {
        let gesture = self.gesture;
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        let from = std::mem::replace(&mut stroke.point, point);
        let biome = stroke.biome;
        stroke.changed |= edits.edit_in_gesture("Paint biome", gesture, |map| {
            let mut changed = false;
            for corner in stroke_points(from, point).flat_map(|at| size.corners(at)) {
                changed |= map.set_biome_at(corner, biome);
            }
            changed
        });
    }
}

/// The dots at the corners that have one biome, in the world's coordinates.
#[derive(Component, Clone, PartialEq, Default)]
struct BiomeDots {
    /// The biome's index in the [`BiomeLegend`].
    biome: usize,
    corners: Vec<Vec3>,
}

impl OverlayShape for BiomeDots {
    fn draw(&self, builder: &mut ShapeBuilder) {
        builder.with_draw_plane(DrawPlane::XZ);
        for corner in &self.corners {
            builder
                .with_offset(corner.y + DOT_LIFT)
                .fill_circle(corner.xz(), DOT_RADIUS, SEGMENTS);
        }
    }
}

/// The rings around the corners a press would paint, or take the biome of, in the world's
/// coordinates.
#[derive(Component, Clone, PartialEq, Default)]
struct BiomeBrushCursor(Vec<Vec3>);

impl OverlayShape for BiomeBrushCursor {
    fn draw(&self, builder: &mut ShapeBuilder) {
        builder
            .with_draw_plane(DrawPlane::XZ)
            .with_stroke_width(RING_STROKE);
        for corner in &self.0 {
            builder.with_offset(corner.y + DOT_LIFT).stroke_circle(
                corner.xz(),
                RING_RADIUS,
                SEGMENTS,
            );
        }
    }
}

/// The brush's modifier.
#[derive(InputContext)]
#[context(path = "editor.biome_tool", tick = Render)]
pub struct BiomeToolKeys;

/// While held, a press takes the biome of the nearest corner, rather than painting.
#[derive(InputAction)]
#[action(path = "editor.biome_tool.pick", output = bool, intent = Button)]
pub struct PickBiome;

/// Escape, during a drag. Above `AppControl`, whose Escape quits, and consumed, as the wall drag's
/// is.
#[derive(InputContext)]
#[context(path = "editor.biome_stroke", tick = Render, priority = 500)]
pub struct BiomeStrokeKeys;

/// Take back the drag.
#[derive(InputAction)]
#[action(path = "editor.biome_stroke.cancel", output = bool, intent = Button)]
pub struct CancelBiomeStroke;

pub struct BiomeToolPlugin;

impl Plugin for BiomeToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BiomePainting>()
            .init_resource::<BiomeLegend>()
            .add_overlay::<BiomeDots>()
            .add_overlay::<BiomeBrushCursor>()
            .add_context::<BiomeToolKeys>(|context| {
                context.active_in_state(TerrainTool::PaintBiomes);
                context.bind::<PickBiome>(KeyCode::AltLeft);
                context.bind::<PickBiome>(KeyCode::AltRight);
            })
            .add_context::<BiomeStrokeKeys>(|context| {
                context.active_if(|painting: Res<BiomePainting>| painting.stroke.is_some());
                context.bind::<CancelBiomeStroke>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("BiomeToolKeys"), BiomeToolKeys));
                commands.spawn((Name::new("BiomeStrokeKeys"), BiomeStrokeKeys));
            })
            .add_systems(OnEnter(TerrainTool::PaintBiomes), spawn_biome_tool)
            .add_systems(OnExit(TerrainTool::PaintBiomes), clear_biome_tool)
            .add_systems(
                Update,
                (
                    read_legend,
                    (cancel_stroke, (show_dots, show_cursor))
                        .chain()
                        .run_if(in_state(TerrainTool::PaintBiomes)),
                )
                    .chain(),
            );
    }
}

/// Copies the biomes table's names and colors as it loads or reloads.
fn read_legend(
    mut events: MessageReader<AssetEvent<BiomesAsset>>,
    handle: Res<BiomesHandle>,
    assets: Res<Assets<BiomesAsset>>,
    mut legend: ResMut<BiomeLegend>,
) {
    if events.read().count() == 0 {
        return;
    }
    if let Some(biomes) = assets.get(&handle.0) {
        let table = biomes.0.lock().unwrap();
        let entries = table
            .biomes
            .iter()
            .map(|biome| (biome.name.clone(), biome.map_color.into()))
            .collect();
        legend.set_if_neq(BiomeLegend(entries));
    }
}

fn spawn_biome_tool(mut commands: Commands) {
    let in_tool = || DespawnOnExit(TerrainTool::PaintBiomes);
    commands.spawn((
        Name::new("BiomeBrushCursor"),
        BiomeBrushCursor::default(),
        OverlayColor {
            base: Color::WHITE,
            underlay: 0.6,
        },
        Propagate(RenderLayers::none()),
        Transform::default(),
        in_tool(),
    ));
    commands.spawn((
        Name::new("BeginBiomeStroke"),
        Observer::new(begin_stroke),
        in_tool(),
    ));
    commands.spawn((
        Name::new("ExtendBiomeStroke"),
        Observer::new(extend_stroke),
        in_tool(),
    ));
    // A press that never moved ends with a release, a drag that left the ground with its end.
    commands.spawn((
        Name::new("EndBiomeStroke"),
        Observer::new(
            |release: On<PointerRelease>, mut painting: ResMut<BiomePainting>| {
                if release.button == PointerButton::Primary {
                    painting.stroke = None;
                }
            },
        ),
        in_tool(),
    ));
    commands.spawn((
        Name::new("EndBiomeDrag"),
        Observer::new(
            |end: On<PointerDragEnd>, mut painting: ResMut<BiomePainting>| {
                if end.button == PointerButton::Primary {
                    painting.stroke = None;
                }
            },
        ),
        in_tool(),
    ));
}

fn clear_biome_tool(
    mut painting: ResMut<BiomePainting>,
    mut place: ResMut<ToolPlace>,
    mut name: ResMut<ToolPlaceName>,
) {
    painting.stroke = None;
    place.set_if_neq(ToolPlace(None));
    name.set_if_neq(ToolPlaceName(None));
}

/// Observer: a press on the ground begins a drag, painting there; or with Alt takes the biome of
/// the nearest corner.
fn begin_stroke(
    mut press: On<PointerPress>,
    keys: ContextActions<BiomeToolKeys>,
    legend: Res<BiomeLegend>,
    parcels: Query<(), With<Parcel>>,
    mut brush: ResMut<BiomeBrushSettings>,
    mut painting: ResMut<BiomePainting>,
    mut edits: TerrainMapEdits,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary || !parcels.contains(press.event_target()) {
        return;
    }
    let Some(point) = press.hit.position else {
        return;
    };
    press.propagate(false);
    if keys.value::<PickBiome>() {
        let picked = edits
            .map()
            .and_then(|map| legend.0.get(map.biome_at(nearest_corner(point)) as usize));
        if let Some((name, _)) = picked {
            brush.biome = Some(name.clone());
            commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
        return;
    }
    let Some(biome) = brush.biome.as_ref().and_then(|name| legend.index(name)) else {
        return;
    };
    painting.gesture = painting.gesture.wrapping_add(1);
    painting.stroke = Some(BiomeStroke {
        biome,
        point,
        changed: false,
    });
    painting.paint_to(point, brush.size, &mut edits);
}

/// Observer: during a drag, paints where the pointer passes.
fn extend_stroke(
    mut moved: On<PointerMove>,
    brush: Res<BiomeBrushSettings>,
    parcels: Query<(), With<Parcel>>,
    mut painting: ResMut<BiomePainting>,
    mut edits: TerrainMapEdits,
) {
    if painting.stroke.is_none() || !parcels.contains(moved.event_target()) {
        return;
    }
    if let Some(point) = moved.hit.position {
        moved.propagate(false);
        painting.paint_to(point, brush.size, &mut edits);
    }
}

/// Escape ends the drag, and undoes what it painted.
fn cancel_stroke(
    keys: ContextActions<BiomeStrokeKeys>,
    mut painting: ResMut<BiomePainting>,
    mut commands: Commands,
) {
    if !keys.fired::<CancelBiomeStroke>() {
        return;
    }
    if painting.stroke.take().is_some_and(|stroke| stroke.changed) {
        commands.queue(|world: &mut World| {
            world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
        });
    }
}

/// The view realm's map and ground.
#[derive(SystemParam)]
struct BiomeGround<'w, 's> {
    viewpoint: Res<'w, Viewpoint>,
    realms: Query<'w, 's, (&'static Realm, &'static TerrainMap, &'static RealmPhysics)>,
    maps: Res<'w, Assets<TerrainMapAsset>>,
}

impl BiomeGround<'_, '_> {
    /// `None` in the planning view, where the ground is not loaded and the pointer meets nothing.
    fn get(&self) -> Option<(&TerrainMapAsset, &RealmPhysics)> {
        if self.viewpoint.is_planning() {
            return None;
        }
        let (_, terrain, physics) = self.realms.get(self.viewpoint.realm?).ok()?;
        Some((self.maps.get(&terrain.handle)?, physics))
    }

    fn layer(&self) -> RenderLayers {
        self.viewpoint
            .realm
            .and_then(|realm| self.realms.get(realm).ok())
            .map_or(RenderLayers::none(), |(realm, ..)| realm.layer.clone())
    }
}

/// Where a corner is in the world: on the ground, or on the water's surface over it, as the pointer
/// meets them.
fn corner_place(corner: IVec2, physics: &RealmPhysics) -> Vec3 {
    let at = corner.as_vec2() * PARCEL_SIZE_F;
    // A little inside the parcel, not on the seam between four.
    let origin = Vec3::new(at.x + 0.01, PROBE_TOP, at.y + 0.01);
    let ray = Ray3d::new(origin, Dir3::NEG_Y);
    let ground = physics
        .pick(ray, PROBE_RANGE, collision_groups::TERRAIN, |_| true)
        .map_or(WATER_HEIGHT, |(_, distance)| PROBE_TOP - distance);
    Vec3::new(at.x, ground.max(WATER_HEIGHT), at.y)
}

/// Puts a dot at each corner loaded in detail, on an overlay for each biome, since an overlay has
/// one color. The ground is probed every frame, as parcels load and change under the dots.
fn show_dots(
    ground: BiomeGround,
    legend: Res<BiomeLegend>,
    mut dots: Query<(
        &mut BiomeDots,
        &mut OverlayColor,
        &mut Propagate<RenderLayers>,
    )>,
    mut commands: Commands,
) {
    let spawned = dots.iter().len();
    for (biome, (name, _)) in legend.0.iter().enumerate().skip(spawned) {
        commands.spawn((
            Name::new(format!("BiomeDots:{name}")),
            BiomeDots { biome, ..default() },
            Propagate(RenderLayers::none()),
            Transform::default(),
            DespawnOnExit(TerrainTool::PaintBiomes),
        ));
    }
    let mut corners = vec![Vec::new(); legend.0.len()];
    if let Some((map, physics)) = ground.get() {
        let cells = ground.viewpoint.detailed_cells(PARCEL_SIZE_F);
        for z in cells.min.y..=cells.max.y {
            for x in cells.min.x..=cells.max.x {
                let corner = IVec2::new(x, z);
                if !map.contains_pt(corner) {
                    continue;
                }
                if let Some(places) = corners.get_mut(map.biome_at(corner) as usize) {
                    places.push(corner_place(corner, physics));
                }
            }
        }
    }
    let layer = ground.layer();
    for (mut shown, mut color, mut propagate) in &mut dots {
        let biome = shown.biome;
        let corners = corners
            .get_mut(biome)
            .map(std::mem::take)
            .unwrap_or_default();
        shown.set_if_neq(BiomeDots { biome, corners });
        if let Some(&(_, base)) = legend.0.get(biome) {
            color.set_if_neq(OverlayColor {
                base,
                underlay: 0.5,
            });
        }
        propagate.set_if_neq(Propagate(layer.clone()));
    }
}

/// Rings the corners a press would paint, in the color of the biome it would paint them, or with
/// Alt the one whose biome it would take, in white; and names the nearest corner's biome in the
/// readout.
fn show_cursor(
    ground: BiomeGround,
    keys: ContextActions<BiomeToolKeys>,
    legend: Res<BiomeLegend>,
    brush: Res<BiomeBrushSettings>,
    hovers: Res<HoverMap>,
    parcels: Query<(), With<Parcel>>,
    mut place: ResMut<ToolPlace>,
    mut place_name: ResMut<ToolPlaceName>,
    mut cursor: Single<(
        &mut BiomeBrushCursor,
        &mut OverlayColor,
        &mut Propagate<RenderLayers>,
    )>,
) {
    let point = hovers.get(&PointerId::Mouse).and_then(|hits| {
        hits.iter()
            .find_map(|(&e, hit)| parcels.contains(e).then_some(hit.position)?)
    });
    let brush_color = brush
        .biome
        .as_ref()
        .and_then(|name| legend.index(name))
        .map(|biome| legend.0[biome as usize].1);
    let (size, color) = if keys.value::<PickBiome>() {
        (BiomeBrushSize::Corner, Some(Color::WHITE))
    } else {
        (brush.size, brush_color)
    };
    let mut rings = Vec::new();
    let mut nearest = None;
    if let Some(((map, physics), point)) = ground.get().zip(point) {
        if color.is_some() {
            rings = size
                .corners(point)
                .into_iter()
                .filter(|&corner| map.contains_pt(corner))
                .map(|corner| corner_place(corner, physics))
                .collect();
        }
        let corner = nearest_corner(point);
        nearest = map.contains_pt(corner).then(|| {
            let name = legend.0.get(map.biome_at(corner) as usize);
            (
                corner_place(corner, physics),
                name.map(|(name, _)| name.clone()),
            )
        });
    }
    let (shown, overlay, propagate) = &mut *cursor;
    shown.set_if_neq(BiomeBrushCursor(rings));
    if let Some(base) = color {
        overlay.set_if_neq(OverlayColor {
            base,
            underlay: 0.6,
        });
    }
    propagate.set_if_neq(Propagate(ground.layer()));

    let (position, name) = nearest.unzip();
    place.set_if_neq(ToolPlace(position.map(|position| ToolPoint {
        position,
        size: None,
    })));
    place_name.set_if_neq(ToolPlaceName(name.flatten()));
}

#[cfg(test)]
mod tests {
    use bevy::platform::collections::HashSet;

    use super::*;

    #[test]
    fn the_brush_paints_a_parcels_corners_or_the_nearest() {
        let point = Vec3::new(-3., 5., 30.);
        assert_eq!(
            BiomeBrushSize::Parcel.corners(point),
            [
                IVec2::new(-1, 1),
                IVec2::new(0, 1),
                IVec2::new(-1, 2),
                IVec2::new(0, 2)
            ]
        );
        assert_eq!(BiomeBrushSize::Corner.corners(point), [IVec2::new(0, 2)]);
    }

    #[test]
    fn a_quick_drag_paints_every_corner_it_passes() {
        let (from, to) = (Vec3::new(1., 0., 1.), Vec3::new(97., 0., 1.));
        let painted: HashSet<IVec2> = stroke_points(from, to)
            .flat_map(|point| BiomeBrushSize::Corner.corners(point))
            .collect();
        let passed: HashSet<IVec2> = (0..=6).map(|x| IVec2::new(x, 0)).collect();
        assert_eq!(painted, passed);
        assert_eq!(stroke_points(from, from).last(), Some(from));
    }
}
