//! Thumbnails of the terrain contours, for terrain mode's contour list (D134). Each is rendered
//! once into an image, from a preview parcel in a hidden realm that lives only while it renders,
//! and re-rendered only when its contour changes, into a new image that replaces the old once
//! drawn, so that an edit never blanks it. A few render at a time, in the order the list
//! asks for them, rows in view first, so that building and drawing ninety-odd parcels never lands
//! in one frame.
//!
//! The camera looks from a parcel's −x−z corner, as terrain is edited, zoomed out, though less
//! steeply, so a thumbnail is shorter and more rows show; orthographic, so a parcel is a diamond.
//! Every thumbnail has one size and one scale, fitting the tallest contour, so their heights
//! compare at a glance; each contour is centered in it. Since that alone would show flat ground the
//! same at any elevation, ground above 0 has sides down to 0 along its two near edges, like a slice
//! of cake. A contour with neither ground nor water is a black diamond, so that it does not look
//! like one still to render.

use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

use bevy::{
    asset::RenderAssetUsages,
    camera::{visibility::RenderLayers, RenderTarget, ScalingMode},
    light::{CascadeShadowConfigBuilder, NotShadowCaster, ShadowFilteringMethod},
    mesh::{Indices, PrimitiveTopology},
    platform::collections::HashMap,
    prelude::*,
    render::{
        render_resource::{PipelineCache, TextureFormat},
        view::Tonemapping,
        ExtractSchedule, MainWorld, RenderApp,
    },
    window::PrimaryWindow,
};
use panoply_core::{
    realm::HiddenRealm, sunlight::realm_sun, Realm, RealmPhysics, ReservedLayers, ToRapier,
};
use rapier3d::prelude::{RigidBodyBuilder, RigidBodyHandle};

use crate::mode_selector::EditorMode;
use panoply_terrain::{
    compute_interpolated_mesh, compute_smoothed_mesh, FloraType, Parcel, ParcelTerrainFx,
    ParcelThumbnail, ParcelsPending, ShapeRef, SquareArray, TerrainContour, TerrainContoursHandle,
    TerrainContoursTable, TerrainContoursTableAsset, TerrainFxVertexAttr, TerrainMap,
    ADJACENT_COUNT, CENTER_SHAPE, PARCEL_CONTENT_HEIGHT, PARCEL_HEIGHT_SCALE, PARCEL_MESH_SCALE,
    PARCEL_MESH_STRIDE_U, PARCEL_SIZE_F, PARCEL_SIZE_U, PARCEL_TERRAIN_FX_AREA,
};

/// The narrowest a thumbnail gets in the list, in logical pixels, before a group's grid drops a
/// column.
pub const THUMBNAIL_MIN_WIDTH: f32 = 68.;

/// The widest a thumbnail gets, in logical pixels, which it renders at: twice the narrowest, since
/// a grid that fits as many columns as it can never makes one wider, so the list only scales
/// thumbnails down.
pub const THUMBNAIL_WIDTH: f32 = 2. * THUMBNAIL_MIN_WIDTH;

/// Thumbnails rendering at once.
const JOBS: usize = 2;

/// Distance between the preview parcels of jobs in flight, so none shows in another's view.
const SLOT_SPACING: f32 = 40.;

/// Space around a parcel in its thumbnail, in meters.
const FRAME_MARGIN: f32 = 0.5;

/// How far back the camera stands from what it looks at, in meters: beyond anything in view.
const CAMERA_DISTANCE: f32 = 100.;

/// How far down the camera looks, in degrees: less than the editor's 45°, which made thumbnails
/// tall for what they show.
const ELEVATION_DEGREES: f32 = 35.;

/// The colors of the sides at x = 0 and at z = 0: earth, one darker, so that the corner shows.
const SIDE_COLORS: [LinearRgba; 2] = [
    LinearRgba::rgb(0.20, 0.13, 0.07),
    LinearRgba::rgb(0.11, 0.07, 0.04),
];

/// The camera's direction: down at [`ELEVATION_DEGREES`], toward +x+z.
fn forward() -> Vec3 {
    let (sin, cos) = ELEVATION_DEGREES.to_radians().sin_cos();
    Vec3::new(cos * FRAC_1_SQRT_2, -sin, cos * FRAC_1_SQRT_2)
}

/// The image's up, perpendicular to [`forward`]: a point's height in the image is its dot product
/// with this.
fn screen_up() -> Vec3 {
    let (sin, cos) = ELEVATION_DEGREES.to_radians().sin_cos();
    Vec3::new(sin * FRAC_1_SQRT_2, cos, sin * FRAC_1_SQRT_2)
}

/// Every contour's thumbnail, once rendered, and the jobs rendering them.
#[derive(Resource, Default)]
pub struct ContourThumbnails {
    /// The hidden realm the preview parcels stand in, once made.
    realm: Option<(Entity, RenderLayers)>,
    /// The frame every thumbnail shares, once the contours have loaded.
    frame: Option<ThumbnailFrame>,
    /// By contour id.
    images: HashMap<usize, Thumbnail>,
    /// The contours the list shows, in the order to render them.
    wanted: Vec<usize>,
    jobs: Vec<Job>,
}

struct Thumbnail {
    image: Handle<Image>,
    /// The contour as the image shows it.
    drawn: TerrainContour,
    /// Whether the contour has changed since, so that it must render again.
    stale: bool,
}

/// One thumbnail rendering.
struct Job {
    contour: usize,
    /// The contour as it was when the job began.
    drawn: TerrainContour,
    image: Handle<Image>,
    /// Which of the [`JOBS`] places along x its parcel stands in.
    slot: usize,
    parcel: Entity,
    camera: Entity,
    /// Frames the camera has been active for, as of the last extract.
    frames: u32,
}

/// The size of every thumbnail, in meters and in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ThumbnailFrame {
    /// Meters across and up.
    size: Vec2,
    /// Physical pixels.
    pixels: UVec2,
}

impl ThumbnailFrame {
    /// A frame fitting the contour that reaches furthest up the image, `width` physical pixels
    /// wide.
    fn new(table: &TerrainContoursTable, width: u32) -> Self {
        let tallest = table
            .list()
            .iter()
            .map(image_extent)
            .map(|(low, high)| high - low)
            .fold(0., f32::max);
        let size = Vec2::new(PARCEL_SIZE_F * SQRT_2, tallest) + 2. * FRAME_MARGIN;
        let height = (width as f32 * size.y / size.x).round() as u32;
        Self {
            size,
            pixels: UVec2::new(width, height),
        }
    }

    /// The width over the height, for the list's items.
    pub fn aspect_ratio(&self) -> f32 {
        self.size.x / self.size.y
    }

    /// Where the camera stands for a contour reaching from `extent.0` to `extent.1` up the image
    /// ([`image_extent`]), on a parcel whose corner is `origin`: centered on the parcel across, and
    /// on the contour up.
    fn camera_transform(&self, origin: Vec3, extent: (f32, f32)) -> Transform {
        let (up, forward) = (screen_up(), forward());
        let center = origin + Vec3::new(PARCEL_SIZE_F, 0., PARCEL_SIZE_F) * 0.5;
        let middle = up.dot(origin) + (extent.0 + extent.1) * 0.5;
        let target = center + up * (middle - up.dot(center));
        Transform::from_translation(target - forward * CAMERA_DISTANCE).looking_to(forward, Vec3::Y)
    }
}

/// How far up the image a contour at rotation 0 reaches, lowest and highest, measured from its
/// parcel's corner: its ground, its sides ([`sides_mesh`]), and above each cell with flora, what
/// stands there.
fn image_extent(contour: &TerrainContour) -> (f32, f32) {
    let up = screen_up();
    let height = |x: usize, z: usize| contour.height.get(x, z) as f32 * PARCEL_HEIGHT_SCALE;
    let mut low = f32::MAX;
    let mut high = f32::MIN;
    for z in 0..=PARCEL_SIZE_U {
        for x in 0..=PARCEL_SIZE_U {
            let v = up.dot(Vec3::new(x as f32, height(x, z), z as f32));
            low = low.min(v);
            high = high.max(v);
            if (x == 0 || z == 0) && height(x, z) > 0. {
                low = low.min(up.dot(Vec3::new(x as f32, 0., z as f32)));
            }
        }
    }
    for z in 0..PARCEL_SIZE_U {
        for x in 0..PARCEL_SIZE_U {
            if contour.flora.get(x, z) == FloraType::None {
                continue;
            }
            let ground = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dz)| height(x + dx, z + dz))
                .into_iter()
                .fold(f32::MIN, f32::max);
            let top = Vec3::new(
                x as f32 + 0.5,
                ground + PARCEL_CONTENT_HEIGHT,
                z as f32 + 0.5,
            );
            high = high.max(up.dot(top));
        }
    }
    (low, high)
}

/// The ground's height along a thumbnail parcel's two near edges, x = 0 and then z = 0, as its
/// mesh is drawn, smoothed.
fn near_edges(contour: usize, table: &TerrainContoursTable) -> [Vec<f32>; 2] {
    let mut interpolated = SquareArray::new(PARCEL_MESH_STRIDE_U + 2, 0.);
    compute_interpolated_mesh(
        &mut interpolated,
        preview_shapes(contour),
        table,
        // As a `ParcelThumbnail`'s is.
        true,
    );
    let mut smoothed = SquareArray::new(PARCEL_MESH_STRIDE_U, 0.);
    compute_smoothed_mesh(&mut smoothed, &interpolated);
    let edge = 0..PARCEL_MESH_STRIDE_U;
    [
        edge.clone().map(|z| smoothed.get(0, z)).collect(),
        edge.map(|x| smoothed.get(x, 0)).collect(),
    ]
}

/// The sides below the ground's near edges ([`near_edges`]), down to elevation 0, each in its own
/// shade; `None` if neither edge is above 0.
fn sides_mesh(edges: &[Vec<f32>; 2]) -> Option<Mesh> {
    let mut quads = QuadMesh::default();
    for (edge, heights) in edges.iter().enumerate() {
        let point = |index: usize, y: f32| {
            let along = index as f32 * PARCEL_MESH_SCALE;
            if edge == 0 {
                Vec3::new(0., y, along)
            } else {
                Vec3::new(along, y, 0.)
            }
        };
        for (index, pair) in heights.windows(2).enumerate() {
            let (from, to) = (pair[0].max(0.), pair[1].max(0.));
            if from > 0. || to > 0. {
                let corners = [
                    point(index, 0.),
                    point(index + 1, 0.),
                    point(index + 1, to),
                    point(index, from),
                ];
                quads.add(corners, SIDE_COLORS[edge]);
            }
        }
    }
    quads.build()
}

/// The black diamond of a contour with neither ground nor water, at the height the camera centers
/// on.
fn empty_mesh(contour: &TerrainContour) -> Option<Mesh> {
    let corner = |x: usize, z: usize| {
        let y = contour.height.get(x, z) as f32 * PARCEL_HEIGHT_SCALE;
        Vec3::new(x as f32, y, z as f32)
    };
    let far = PARCEL_SIZE_U;
    let corners = [
        corner(0, 0),
        corner(far, 0),
        corner(far, far),
        corner(0, far),
    ];
    let mut quads = QuadMesh::default();
    quads.add(corners, LinearRgba::BLACK);
    quads.build()
}

/// A mesh of four-cornered faces, each of one color.
#[derive(Default)]
struct QuadMesh {
    positions: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl QuadMesh {
    /// Adds a face, its corners in order around it.
    fn add(&mut self, corners: [Vec3; 4], color: LinearRgba) {
        let first = self.positions.len() as u32;
        self.positions.extend(corners);
        self.colors.extend([color.to_f32_array(); 4]);
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }

    /// The mesh; `None` if it has no faces.
    fn build(self) -> Option<Mesh> {
        if self.positions.is_empty() {
            return None;
        }
        let normals = vec![Vec3::Y; self.positions.len()];
        Some(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices)),
        )
    }
}

impl ContourThumbnails {
    /// A contour's latest rendered thumbnail; `None` until it has first rendered.
    pub fn image(&self, contour: usize) -> Option<Handle<Image>> {
        self.images
            .get(&contour)
            .map(|thumbnail| thumbnail.image.clone())
    }

    /// Every thumbnail's width over its height, once the contours have loaded.
    pub fn aspect_ratio(&self) -> Option<f32> {
        self.frame.map(|frame| frame.aspect_ratio())
    }

    /// Sets the contours to render and their order, first first. Those rendered already, or
    /// rendering, are passed over.
    pub fn want(&mut self, contours: Vec<usize>) {
        if self.wanted != contours {
            self.wanted = contours;
        }
    }

    /// The next contour to render: the first wanted that has not rendered and is not rendering.
    fn next(&self) -> Option<usize> {
        self.wanted.iter().copied().find(|contour| {
            self.images.get(contour).is_none_or(|t| t.stale)
                && !self.jobs.iter().any(|job| job.contour == *contour)
        })
    }
}

/// Whether the render world had no pipelines compiling at its last extract, written from there.
#[derive(Resource, Default)]
struct ThumbnailPipelinesReady(bool);

pub struct ContourThumbnailsPlugin;

impl Plugin for ContourThumbnailsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ContourThumbnails>()
            .init_resource::<ThumbnailPipelinesReady>()
            // On entry too, for a change made while in another mode.
            .add_systems(OnEnter(EditorMode::Terrain), mark_stale_thumbnails)
            .add_systems(
                Update,
                (
                    mark_stale_thumbnails
                        .run_if(on_message::<AssetEvent<TerrainContoursTableAsset>>),
                    render_thumbnails,
                )
                    .chain()
                    .run_if(in_state(EditorMode::Terrain)),
            )
            .add_systems(OnExit(EditorMode::Terrain), cancel_thumbnails);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, report_pipelines_ready);
        }
    }
}

/// From the render world, as Bevy's loading screen example does: whether any pipeline is waiting
/// to compile. A camera's draws are skipped while a pipeline they need compiles, so a thumbnail
/// drawn then would come out blank.
fn report_pipelines_ready(mut main_world: ResMut<MainWorld>, pipelines: Res<PipelineCache>) {
    if let Some(mut ready) = main_world.get_resource_mut::<ThumbnailPipelinesReady>() {
        ready.0 = pipelines.waiting_pipelines().count() == 0;
    }
}

/// Leaving terrain mode drops the jobs in flight, their parcels and cameras with them, since
/// nothing finishes them until terrain mode comes back; their thumbnails start again then.
fn cancel_thumbnails(mut thumbnails: ResMut<ContourThumbnails>, mut commands: Commands) {
    for job in thumbnails.jobs.drain(..) {
        commands.entity(job.camera).despawn();
        commands.entity(job.parcel).despawn();
    }
}

/// Marks the thumbnails whose contours have changed to render again; each keeps its image until
/// then.
fn mark_stale_thumbnails(
    handle: Res<TerrainContoursHandle>,
    tables: Res<Assets<TerrainContoursTableAsset>>,
    mut thumbnails: ResMut<ContourThumbnails>,
) {
    let Some(table) = tables.get(&handle.0) else {
        return;
    };
    let table = table.0.read().unwrap();
    for (&contour, thumbnail) in &mut thumbnails.images {
        thumbnail.stale = thumbnail.drawn != *table.get(contour);
    }
}

/// Finishes the jobs whose thumbnail has drawn, and starts the next while fewer than [`JOBS`] run.
#[allow(clippy::too_many_arguments)]
fn render_thumbnails(
    mut thumbnails: ResMut<ContourThumbnails>,
    ready: Res<ThumbnailPipelinesReady>,
    pending: ParcelsPending,
    mut cameras: Query<&mut Camera>,
    mut physics: Query<&mut RealmPhysics, With<HiddenRealm>>,
    contours_handle: Res<TerrainContoursHandle>,
    contours: Res<Assets<TerrainContoursTableAsset>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut layers: ResMut<ReservedLayers>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let Some(table) = contours.get(&contours_handle.0) else {
        return;
    };
    let table = table.0.read().unwrap();
    let thumbnails = &mut *thumbnails;
    let frame = *thumbnails.frame.get_or_insert_with(|| {
        let scale = windows.iter().next().map_or(1., Window::scale_factor);
        ThumbnailFrame::new(&table, (THUMBNAIL_WIDTH * scale).round() as u32)
    });
    let (realm, layer) = thumbnails
        .realm
        .get_or_insert_with(|| spawn_realm(&mut layers, &mut commands))
        .clone();

    // A job is done once its camera has drawn a frame, after its first, that the render world
    // began with every pipeline compiled: a pipeline its first frame asked for has had a frame to
    // compile, and none it needs was waiting.
    let mut done = Vec::new();
    for (index, job) in thumbnails.jobs.iter_mut().enumerate() {
        let Ok(mut camera) = cameras.get_mut(job.camera) else {
            continue;
        };
        if camera.is_active {
            job.frames += 1;
            if job.frames >= 2 && ready.0 {
                done.push(index);
            }
        } else if pending.built(job.parcel) {
            camera.is_active = true;
        }
    }
    for index in done.into_iter().rev() {
        let job = thumbnails.jobs.swap_remove(index);
        commands.entity(job.camera).despawn();
        commands.entity(job.parcel).despawn();
        let thumbnail = Thumbnail {
            image: job.image,
            // Drawn from a contour edited since the job began, it is stale already.
            stale: job.drawn != *table.get(job.contour),
            drawn: job.drawn,
        };
        thumbnails.images.insert(job.contour, thumbnail);
    }

    // The realm spawned this frame is not there to hold a parcel's body until the next.
    let Ok(mut physics) = physics.get_mut(realm) else {
        return;
    };
    while thumbnails.jobs.len() < JOBS {
        let Some(contour) = thumbnails.next() else {
            break;
        };
        let slot = (0..JOBS)
            .find(|slot| !thumbnails.jobs.iter().any(|job| job.slot == *slot))
            .unwrap_or(0);
        let origin = Vec3::X * slot as f32 * SLOT_SPACING;
        let image = images.add(Image::new_target_texture(
            frame.pixels.x,
            frame.pixels.y,
            TextureFormat::Bgra8UnormSrgb,
            None,
        ));
        let shape = table.get(contour);
        // The ground and the trees insert their colliders on the parcel's body; the parcel's
        // removal takes the body away (`cleanup_parcel_physics`).
        let body = physics.insert_body(
            RigidBodyBuilder::fixed()
                .translation(origin.to_rapier())
                .build(),
        );
        let parcel = spawn_preview_parcel(realm, contour, shape, origin, body, &mut commands);
        let added = if shape.has_terrain {
            sides_mesh(&near_edges(contour, &table))
        } else if !shape.has_water {
            empty_mesh(shape)
        } else {
            None
        };
        if let Some(mesh) = added {
            commands.spawn((
                Name::new(format!("ContourThumbnailSides:{contour}")),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(StandardMaterial {
                    unlit: true,
                    cull_mode: None,
                    ..default()
                })),
                NotShadowCaster,
                layer.clone(),
                ChildOf(parcel),
            ));
        }
        let extent = image_extent(shape);
        let camera = commands
            .spawn((
                Name::new(format!("ContourThumbnailCamera:{contour}")),
                Camera3d::default(),
                Camera {
                    order: -2,
                    // Transparent, so the list's group color shows around the parcel.
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    // Until the parcel is built.
                    is_active: false,
                    ..default()
                },
                RenderTarget::Image(image.clone().into()),
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::Fixed {
                        width: frame.size.x,
                        height: frame.size.y,
                    },
                    far: CAMERA_DISTANCE * 2.,
                    ..OrthographicProjection::default_3d()
                }),
                frame.camera_transform(origin, extent),
                layer.clone(),
                // As the primary camera has them, so a parcel looks as it does in the world.
                Tonemapping::Linear,
                ShadowFilteringMethod::Hardware2x2,
                Msaa::Off,
            ))
            .id();
        thumbnails.jobs.push(Job {
            contour,
            drawn: shape.clone(),
            image,
            slot,
            parcel,
            camera,
            frames: 0,
        });
    }
}

/// The hidden realm the preview parcels stand in, with a sun of its own: what the terrain systems
/// need of a realm to build a parcel's ground, water and flora.
fn spawn_realm(layers: &mut ReservedLayers, commands: &mut Commands) -> (Entity, RenderLayers) {
    let realm = Realm::new("ContourThumbnails", layers.next_unused());
    let layer = realm.layer.clone();
    let realm = commands
        .spawn((
            Name::new("Realm:ContourThumbnails"),
            realm,
            HiddenRealm,
            // No map, since the preview parcels are spawned here.
            TerrainMap::default(),
            RealmPhysics::default(),
        ))
        .id();
    // One cascade, which covers the camera's distance.
    let cascades = CascadeShadowConfigBuilder {
        num_cascades: 1,
        maximum_distance: CAMERA_DISTANCE * 2.,
        ..default()
    };
    commands.spawn((
        Name::new("ContourThumbnailSun"),
        realm_sun(layer.clone(), cascades.build()),
    ));
    (realm, layer)
}

/// A preview parcel's contours: `contour` at rotation 0, and neighbors that are not read.
fn preview_shapes(contour: usize) -> [ShapeRef; ADJACENT_COUNT] {
    let mut shapes = [ShapeRef::new(); ADJACENT_COUNT];
    shapes[CENTER_SHAPE].shape = contour as u16;
    shapes
}

/// A parcel of `contour` alone, at rotation 0, its corner at `origin`.
fn spawn_preview_parcel(
    realm: Entity,
    contour: usize,
    shape: &TerrainContour,
    origin: Vec3,
    body: RigidBodyHandle,
    commands: &mut Commands,
) -> Entity {
    commands
        .spawn((
            Name::new(format!("Parcel:ContourThumbnail:{contour}")),
            Parcel {
                realm,
                coords: IVec2::ZERO,
                visible: true,
                contours: preview_shapes(contour),
                // Grass, which shows a contour's shape best.
                biomes: [0; 4],
                ground_entity: None,
                water_entity: None,
                flora_entity: None,
                terrain_fx: ParcelTerrainFx(
                    [TerrainFxVertexAttr::default(); PARCEL_TERRAIN_FX_AREA],
                ),
                physics: body,
                terrain_collider: Default::default(),
                has_terrain: shape.has_terrain,
                has_water: shape.has_water,
                flora: shape.into_flora_square(0),
            },
            ParcelThumbnail,
            Transform::from_translation(origin),
            Visibility::Inherited,
            panoply_terrain::RebuildParcelGroundMesh,
            panoply_terrain::ParcelWaterChanged,
            panoply_terrain::ParcelFloraChanged,
        ))
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A contour of `height(x, z)` meters, with flora in the cell `(0, 0)` if `flora`.
    fn contour(height: impl Fn(usize, usize) -> f32, flora: bool) -> TerrainContour {
        let mut heights = SquareArray::new(PARCEL_SIZE_U + 1, 0);
        for z in 0..=PARCEL_SIZE_U {
            for x in 0..=PARCEL_SIZE_U {
                heights.set(x, z, (height(x, z) / PARCEL_HEIGHT_SCALE) as i8);
            }
        }
        let mut cells = SquareArray::new(PARCEL_SIZE_U, FloraType::None);
        if flora {
            cells.set(0, 0, FloraType::RandomTree);
        }
        TerrainContour {
            id: 0,
            height: heights,
            flora: cells,
            has_terrain: true,
            has_water: false,
        }
    }

    /// A flat contour reaches from its near corner to its far one; rising toward the far corner
    /// adds the rise, foreshortened; a tree at the near corner adds nothing above the far corner.
    #[test]
    fn a_contour_reaches_as_its_ground_and_flora_do() {
        let up = screen_up();
        let depth = up.dot(Vec3::new(PARCEL_SIZE_F, 0., PARCEL_SIZE_F));
        let (low, high) = image_extent(&contour(|_, _| 0., false));
        assert!(
            low.abs() < 1e-4 && (high - depth).abs() < 1e-4,
            "{low} {high}"
        );
        let (_, rising) = image_extent(&contour(|x, z| (x + z) as f32 / 8., false));
        assert!((rising - depth - 4. * up.y).abs() < 1e-4, "{rising}");
        let (_, treed) = image_extent(&contour(|_, _| 0., true));
        assert!((treed - depth).abs() < 1e-4, "{treed}");
    }

    /// Flat ground above 0 reaches down to 0, where its sides end, and up by its elevation.
    #[test]
    fn a_raised_contour_reaches_down_its_sides() {
        let up = screen_up();
        let depth = up.dot(Vec3::new(PARCEL_SIZE_F, 0., PARCEL_SIZE_F));
        let (low, high) = image_extent(&contour(|_, _| 2., false));
        assert!(
            low.abs() < 1e-4 && (high - depth - 2. * up.y).abs() < 1e-4,
            "{low} {high}"
        );
    }

    /// Only ground above 0 has sides, a face for each step of an edge that is above it.
    #[test]
    fn only_raised_edges_have_sides() {
        assert!(sides_mesh(&[vec![0.; 3], vec![-5.; 3]]).is_none());
        let sides = sides_mesh(&[vec![2.; 3], vec![0., 0., 1.]]).unwrap();
        assert_eq!(sides.count_vertices(), 3 * 4);
    }

    /// The contour's middle, up the image, is the frame's middle, and the parcel's middle is
    /// centered across.
    #[test]
    fn the_camera_centers_the_contour() {
        let frame = ThumbnailFrame {
            size: Vec2::new(PARCEL_SIZE_F * SQRT_2, 20.),
            pixels: UVec2::new(256, 256),
        };
        let origin = Vec3::new(40., 0., 0.);
        let transform = frame.camera_transform(origin, (-1., 15.));
        let to_view = transform.to_matrix().inverse();
        let up = screen_up();
        let middle = origin + up * 7.;
        assert!(to_view.transform_point3(middle).y.abs() < 1e-3);
        let center = origin + Vec3::new(8., 0., 8.);
        assert!(to_view.transform_point3(center).x.abs() < 1e-3);
    }
}
