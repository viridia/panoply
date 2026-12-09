//! Portraits: an actor's head and shoulders, drawn by a camera of its own into an image, from a copy
//! of the actor on a render layer no other camera draws. The copy has the actor's looks (skin,
//! features, colors, scale) and none of its life: no physics, goals or saving, only its idle clip.
//! Its materials are replaced by `PortraitMaterial`s and its outlines by a thinner one, and its
//! lights, ambient light and color grading are the portraits' own, all set by [`PortraitStyle`].
//!
//! The camera frames the copy's `head` bone once the idle clip has posed it, and stays there.

use bevy::{
    annotations::{Step, Unit, ValueRange},
    app::Propagate,
    asset::UntypedAssetId,
    camera::{visibility::RenderLayers, RenderTarget},
    platform::collections::HashMap,
    prelude::*,
    render::{
        render_resource::{PipelineCache, TextureFormat},
        view::{ColorGrading, ColorGradingGlobal, ColorGradingSection, Tonemapping},
        ExtractSchedule, MainWorld, RenderApp,
    },
};
use panoply_core::ReservedLayers;
use panoply_render::{
    HairMaterial, MaterialExtrasSystems, MetalMaterial, OutlineMaterial, PortraitExtension,
    PortraitMaterial,
};

use crate::{
    actor_animation::{ActorArmature, ActorClips},
    actor_aspect::{Armature, ClipNames, Colors, Features},
    ActorRebuildModels, ActorScale, Skin,
};

/// Distance between portrait copies, so that none shows in another's view.
const SLOT_SPACING: f32 = 20.;

/// Frames from a copy's first pose to its framing, for its features to spawn and bind.
const FRAMING_DELAY: u32 = 3;

/// The height of the head of a species without a `head` bone, as faery's `portraitHeight`.
const DEFAULT_HEAD_HEIGHT: f32 = 1.5;

/// A portrait of `actor`, drawn into the image this entity is given as [`PortraitImage`].
/// Despawning or removing it takes its copy and camera away.
#[derive(Component, Debug, Clone)]
pub struct ActorPortrait {
    pub actor: Entity,
    /// Which side of the screen it stands on: each looks a little toward the middle.
    pub side: PortraitSide,
    pub updates: PortraitUpdates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
pub enum PortraitSide {
    #[default]
    Left,
    Right,
}

/// How often a portrait is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
pub enum PortraitUpdates {
    /// Once; then its copy and camera are despawned, and the image stays.
    #[default]
    Once,
    /// Every frame, its copy playing its idle clip.
    EveryFrame,
    /// In turn with the other `Shared` portraits, one a frame.
    Shared,
}

/// The image an [`ActorPortrait`] is drawn into, inserted with its copy.
#[derive(Component, Debug, Clone)]
pub struct PortraitImage(pub Handle<Image>);

/// Everything a portrait's look is made of, tuned live over BRP. A change applies to the
/// portraits there are, except `size`, `pixels_per_point` and `msaa`, which apply to those started
/// after.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct PortraitStyle {
    /// A portrait's size on screen in logical pixels; faery's were 82 by 80.
    #[reflect(@Step(1.0))]
    pub size: Vec2,
    /// Image pixels per logical pixel of `size`; faery drew at 4 and scaled down.
    pub pixels_per_point: f32,
    /// 4x MSAA, in place of drawing larger.
    pub msaa: bool,
    /// The camera's vertical field of view, in degrees; narrow, which flattens the face.
    #[reflect(@Unit("°"))]
    pub fov: f32,
    /// How far the camera stands from what it looks at, in meters.
    #[reflect(@Step(0.1), @Unit("m"))]
    pub distance: f32,
    /// How far above what it looks at the camera stands, in meters.
    #[reflect(@Step(0.02), @Unit("m"))]
    pub rise: f32,
    /// How far round from the actor's front the camera stands, toward the screen's middle, in
    /// degrees.
    #[reflect(@Unit("°"))]
    pub turn: f32,
    /// What the camera looks at, from the head bone, in the actor's space and meters.
    #[reflect(@Step(0.01))]
    pub aim: Vec3,
    pub key: PortraitLight,
    pub fill: PortraitLight,
    pub back: PortraitLight,
    pub ambient: Color,
    #[reflect(@Step(25.0))]
    pub ambient_brightness: f32,
    /// What the ambient light is multiplied by: the color of the side no light reaches.
    pub shade: Color,
    pub rim: Color,
    /// The rim's strength at the silhouette: it is added to the lit color, not lit itself.
    #[reflect(@Step(0.01))]
    pub rim_strength: f32,
    /// How fast the rim falls off from the silhouette inward: higher is thinner.
    #[reflect(@Step(0.1))]
    pub rim_power: f32,
    /// How far past the terminator a light reaches, in `N·L`.
    #[reflect(@Step(0.01), @ValueRange(0.0..=1.0))]
    pub wrap: f32,
    /// Where on the wrapped `N·L` a light's band ends.
    #[reflect(@Step(0.01), @ValueRange(0.0..=1.0))]
    pub threshold: f32,
    /// Half the width of a band's soft edge: 0 is a hard cel edge.
    #[reflect(@Step(0.005), @ValueRange(0.0..=1.0))]
    pub softness: f32,
    pub outline: Color,
    /// In the mesh's units, as `OutlineMaterial::width`.
    #[reflect(@Step(0.0005))]
    pub outline_width: f32,
    /// Added to the dark end of every color grading section: raises blacks toward the paper.
    #[reflect(@Step(0.01))]
    pub lift: f32,
    /// Saturation after grading: below 1 toward pastel.
    #[reflect(@Step(0.01))]
    pub saturation: f32,
}

/// A directional light of the portraits', in the actor's space: the actor faces +z.
#[derive(Reflect, Debug, Clone)]
pub struct PortraitLight {
    pub color: Color,
    #[reflect(@Step(50.0))]
    pub illuminance: f32,
    /// The way the light travels.
    #[reflect(@Step(0.05))]
    pub direction: Vec3,
}

impl Default for PortraitStyle {
    fn default() -> Self {
        Self {
            size: Vec2::new(82.0, 80.0),
            pixels_per_point: 4.0,
            msaa: false,
            fov: 10.0,
            // About 0.46 m of height in view: crown to shoulders.
            distance: 2.6,
            rise: 0.2,
            turn: 27.0,
            // The head bone is at the base of the skull.
            aim: Vec3::new(0.0, -0.00489, 0.0),
            key: PortraitLight {
                color: Srgba::hex("fff0d8").unwrap().into(),
                illuminance: 1400.0,
                direction: Vec3::new(-0.6, -0.7, -0.8),
            },
            fill: PortraitLight {
                color: Srgba::hex("c8d0ff").unwrap().into(),
                illuminance: 400.0,
                direction: Vec3::new(0.9, -0.2, -0.5),
            },
            back: PortraitLight {
                color: Srgba::hex("ffd8f0").unwrap().into(),
                illuminance: 900.0,
                direction: Vec3::new(0.2, -0.5, 1.0),
            },
            ambient: Srgba::hex("fff1dc").unwrap().into(),
            ambient_brightness: 350.0,
            shade: Srgba::hex("c8b8e8").unwrap().into(),
            rim: Srgba::hex("ffe8c0").unwrap().into(),
            rim_strength: 0.15,
            rim_power: 3.0,
            wrap: 0.5,
            threshold: 0.4,
            softness: 0.05,
            outline: Color::BLACK,
            outline_width: 0.0065,
            lift: 0.0,
            saturation: 1.1,
        }
    }
}

impl PortraitStyle {
    fn extension(&self) -> PortraitExtension {
        PortraitExtension {
            shade: self.shade.into(),
            rim: (LinearRgba::from(self.rim) * self.rim_strength).with_alpha(1.0),
            rim_power: self.rim_power,
            wrap: self.wrap,
            threshold: self.threshold,
            softness: self.softness,
        }
    }

    fn outline_material(&self) -> OutlineMaterial {
        OutlineMaterial {
            color: self.outline.into(),
            width: self.outline_width,
        }
    }

    fn ambient_light(&self) -> AmbientLight {
        AmbientLight {
            color: self.ambient,
            brightness: self.ambient_brightness,
            ..default()
        }
    }

    fn grading(&self) -> ColorGrading {
        let section = ColorGradingSection {
            lift: self.lift,
            ..default()
        };
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: self.saturation,
                ..default()
            },
            shadows: section,
            midtones: section,
            highlights: section,
        }
    }

    fn projection(&self) -> Projection {
        Projection::Perspective(PerspectiveProjection {
            fov: self.fov.to_radians(),
            near: 0.1,
            far: self.distance * 2.0,
            ..default()
        })
    }

    /// The camera's place, for a copy at `origin` whose head bone is at `head`. A camera to the
    /// actor's right (-x, as it faces +z) sees it turned to the screen's right.
    fn camera_transform(&self, origin: Vec3, head: Vec3, side: PortraitSide) -> Transform {
        let turn = match side {
            PortraitSide::Left => -self.turn,
            PortraitSide::Right => self.turn,
        }
        .to_radians();
        let target = head + self.aim;
        let eye = target + Quat::from_rotation_y(turn) * Vec3::new(0.0, self.rise, self.distance);
        Transform::from_translation(origin + eye).looking_at(origin + target, Vec3::Y)
    }
}

/// The layer the copies stand on, with its lights and outline, made with the first portrait.
#[derive(Resource)]
struct PortraitStage {
    layer: RenderLayers,
    key: Entity,
    fill: Entity,
    back: Entity,
    outline: Handle<OutlineMaterial>,
    next_slot: u32,
}

/// Each `PortraitMaterial` made for a copy, by the material it replaced. Ids, not handles, so one
/// is freed once no copy uses it.
#[derive(Resource, Default)]
struct PortraitMaterials(HashMap<UntypedAssetId, AssetId<PortraitMaterial>>);

/// Whether no pipeline was waiting to compile as the render world began its frame: a camera's draws
/// are skipped while one compiles, so a portrait drawn then would come out blank (D134).
#[derive(Resource, Default)]
struct PortraitPipelinesReady(bool);

/// Which of the `Shared` portraits drew last.
#[derive(Resource, Default)]
struct SharedTurn(usize);

/// A portrait's copy and camera, on the [`ActorPortrait`]'s entity.
#[derive(Component, Debug)]
struct PortraitParts {
    copy: Entity,
    camera: Entity,
    origin: Vec3,
    /// Frames since the copy's idle clip started.
    posed: u32,
    /// The copy's head bone, once framed.
    head: Option<Vec3>,
    /// Frames the camera has drawn.
    drawn: u32,
}

/// The root of a portrait's copy of an actor.
#[derive(Component, Debug)]
pub struct PortraitCopy;

pub(crate) struct PortraitPlugin;

impl Plugin for PortraitPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PortraitStyle>()
            .init_resource::<PortraitStyle>()
            .init_resource::<PortraitMaterials>()
            .init_resource::<PortraitPipelinesReady>()
            .init_resource::<SharedTurn>()
            .add_systems(
                Update,
                (
                    shade_portrait_copies.after(MaterialExtrasSystems),
                    (
                        start_portraits,
                        frame_portraits,
                        draw_portraits,
                        apply_portrait_style,
                    )
                        .chain(),
                ),
            )
            .add_observer(end_portrait);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, report_pipelines_ready);
        }
    }
}

fn report_pipelines_ready(mut main_world: ResMut<MainWorld>, pipelines: Res<PipelineCache>) {
    if let Some(mut ready) = main_world.get_resource_mut::<PortraitPipelinesReady>() {
        ready.0 = pipelines.waiting_pipelines().count() == 0;
    }
}

/// Spawns a copy and a camera for each new portrait, once its actor's aspects are applied.
fn start_portraits(
    mut commands: Commands,
    portraits: Query<(Entity, &ActorPortrait), Without<PortraitParts>>,
    actors: Query<(
        &Skin,
        Option<&Armature>,
        Option<&ClipNames>,
        Option<&ActorScale>,
        Option<&Colors>,
        Option<&Features>,
    )>,
    stage: Option<ResMut<PortraitStage>>,
    style: Res<PortraitStyle>,
    mut layers: ResMut<ReservedLayers>,
    mut images: ResMut<Assets<Image>>,
    mut outlines: ResMut<Assets<OutlineMaterial>>,
) {
    if portraits.is_empty() {
        return;
    }
    let Some(mut stage) = stage else {
        let stage = spawn_stage(&mut commands, &mut layers, &mut outlines, &style);
        commands.insert_resource(stage);
        return;
    };
    for (entity, portrait) in &portraits {
        let Ok((skin, armature, clip_names, scale, colors, features)) = actors.get(portrait.actor)
        else {
            continue;
        };
        let origin = Vec3::X * stage.next_slot as f32 * SLOT_SPACING;
        stage.next_slot += 1;
        let mut copy = commands.spawn((
            Name::new("PortraitCopy"),
            PortraitCopy,
            skin.clone(),
            Transform::from_translation(origin),
            Visibility::default(),
            Propagate(stage.layer.clone()),
            ActorRebuildModels,
        ));
        if let Some(armature) = armature {
            copy.insert(armature.clone());
        }
        if let Some(clip_names) = clip_names {
            copy.insert(clip_names.clone());
        }
        if let Some(scale) = scale {
            copy.insert(scale.clone());
        }
        if let Some(colors) = colors {
            copy.insert(colors.clone());
        }
        if let Some(features) = features {
            copy.insert(features.clone());
        }
        let copy = copy.id();
        let pixels = (style.size * style.pixels_per_point).round().as_uvec2();
        let image = images.add(Image::new_target_texture(
            pixels.x,
            pixels.y,
            TextureFormat::Bgra8UnormSrgb,
            None,
        ));
        let camera = commands
            .spawn((
                Name::new("PortraitCamera"),
                Camera3d::default(),
                Camera {
                    order: -1,
                    // Transparent, for the portrait to stand over its frame's art.
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    // Until the copy is framed.
                    is_active: false,
                    ..default()
                },
                RenderTarget::Image(image.clone().into()),
                style.projection(),
                Transform::default(),
                stage.layer.clone(),
                // As the primary camera: painted textures as they are (D30).
                Tonemapping::Linear,
                if style.msaa { Msaa::Sample4 } else { Msaa::Off },
                style.ambient_light(),
                style.grading(),
            ))
            .id();
        let parts = PortraitParts {
            copy,
            camera,
            origin,
            posed: 0,
            head: None,
            drawn: 0,
        };
        // A portrait taken away this frame, before these commands apply, takes its copy and
        // camera with it, as `end_portrait` does for one that started.
        commands.queue(move |world: &mut World| {
            if let Ok(mut portrait) = world.get_entity_mut(entity) {
                portrait.insert((parts, PortraitImage(image)));
            } else {
                world.despawn(copy);
                world.despawn(camera);
            }
        });
    }
}

/// The portraits' layer, its three lights (no shadows: a pass a camera, and Mucha's figures cast
/// almost none) and its outline.
fn spawn_stage(
    commands: &mut Commands,
    layers: &mut ReservedLayers,
    outlines: &mut Assets<OutlineMaterial>,
    style: &PortraitStyle,
) -> PortraitStage {
    let layer = RenderLayers::layer(layers.next_unused());
    let mut light = |name: &'static str, light: &PortraitLight| {
        commands
            .spawn((
                Name::new(name),
                DirectionalLight {
                    color: light.color,
                    illuminance: light.illuminance,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::default().looking_to(light.direction, Vec3::Y),
                layer.clone(),
            ))
            .id()
    };
    PortraitStage {
        key: light("PortraitKeyLight", &style.key),
        fill: light("PortraitFillLight", &style.fill),
        back: light("PortraitBackLight", &style.back),
        outline: outlines.add(style.outline_material()),
        layer,
        next_slot: 0,
    }
}

/// Frames each copy once its idle clip has posed it and its features have bound: the camera looks
/// at the head bone, and starts drawing.
fn frame_portraits(
    mut portraits: Query<(&ActorPortrait, &mut PortraitParts)>,
    armatures: Query<&ActorArmature, With<ActorClips>>,
    children: Query<&Children>,
    names: Query<&Name>,
    transforms: Query<&GlobalTransform>,
    mut cameras: Query<(&mut Camera, &mut Transform)>,
    style: Res<PortraitStyle>,
) {
    for (portrait, mut parts) in &mut portraits {
        if parts.head.is_some() {
            continue;
        }
        let posed = children
            .iter_descendants(parts.copy)
            .any(|entity| armatures.contains(entity));
        if !posed {
            continue;
        }
        parts.posed += 1;
        if parts.posed < FRAMING_DELAY {
            continue;
        }
        let head = children
            .iter_descendants(parts.copy)
            .find(|entity| names.get(*entity).is_ok_and(|name| name.as_str() == "head"))
            .and_then(|entity| transforms.get(entity).ok())
            .map_or(Vec3::Y * DEFAULT_HEAD_HEIGHT, |head| {
                head.translation() - parts.origin
            });
        parts.head = Some(head);
        if let Ok((mut camera, mut transform)) = cameras.get_mut(parts.camera) {
            *transform = style.camera_transform(parts.origin, head, portrait.side);
            camera.is_active = true;
        }
    }
}

/// Counts each framed portrait's drawn frames; finishes a `Once` portrait after a frame, not its
/// first, that began with no pipeline compiling; and lets one `Shared` portrait draw a frame.
fn draw_portraits(
    mut commands: Commands,
    mut portraits: Query<(Entity, &ActorPortrait, &mut PortraitParts)>,
    mut cameras: Query<&mut Camera>,
    ready: Res<PortraitPipelinesReady>,
    mut turn: ResMut<SharedTurn>,
) {
    let mut shared = Vec::new();
    for (entity, portrait, mut parts) in &mut portraits {
        if parts.head.is_none() {
            continue;
        }
        let Ok(mut camera) = cameras.get_mut(parts.camera) else {
            continue;
        };
        if camera.is_active {
            parts.drawn += 1;
        }
        match portrait.updates {
            PortraitUpdates::Once => {
                // `end_portrait` despawns the copy and camera; the image stays.
                if parts.drawn >= 2 && ready.0 {
                    commands.entity(entity).remove::<ActorPortrait>();
                }
            }
            PortraitUpdates::EveryFrame => {}
            PortraitUpdates::Shared => {
                // Every one draws until the pipelines are ready, so none starts blank.
                if parts.drawn >= 2 && ready.0 {
                    camera.is_active = false;
                    shared.push(parts.camera);
                }
            }
        }
    }
    if !shared.is_empty() {
        shared.sort();
        turn.0 = (turn.0 + 1) % shared.len();
        if let Ok(mut camera) = cameras.get_mut(shared[turn.0]) {
            camera.is_active = true;
        }
    }
}

/// A portrait taken away, or finished, despawns its copy and camera, if they are still there.
fn end_portrait(
    remove: On<Remove<ActorPortrait>>,
    portraits: Query<&PortraitParts>,
    mut commands: Commands,
) {
    if let Ok(parts) = portraits.get(remove.entity) {
        commands.entity(parts.copy).try_despawn();
        commands.entity(parts.camera).try_despawn();
        commands.entity(remove.entity).try_remove::<PortraitParts>();
    }
}

/// Replaces the materials of each copy's meshes as they spawn: a `PortraitMaterial` from the base
/// of each standard, hair or metal material, and the portraits' outline for the outline. Unlit
/// materials stay as they are.
fn shade_portrait_copies(
    mut commands: Commands,
    copies: Query<Entity, With<PortraitCopy>>,
    children: Query<&Children>,
    standard: Query<&MeshMaterial3d<StandardMaterial>>,
    hair: Query<&MeshMaterial3d<HairMaterial>>,
    metal: Query<&MeshMaterial3d<MetalMaterial>>,
    outlines: Query<&MeshMaterial3d<OutlineMaterial>>,
    stage: Option<Res<PortraitStage>>,
    style: Res<PortraitStyle>,
    standard_materials: Res<Assets<StandardMaterial>>,
    hair_materials: Res<Assets<HairMaterial>>,
    metal_materials: Res<Assets<MetalMaterial>>,
    mut portrait_materials: ResMut<Assets<PortraitMaterial>>,
    mut cache: ResMut<PortraitMaterials>,
) {
    let Some(stage) = stage else {
        return;
    };
    let mut portrait = |source: UntypedAssetId, base: Option<&StandardMaterial>| {
        if let Some(handle) = cache
            .0
            .get(&source)
            .and_then(|id| portrait_materials.get_strong_handle(*id))
        {
            return Some(handle);
        }
        let base = base.filter(|base| !base.unlit)?.clone();
        let handle = portrait_materials.add(PortraitMaterial {
            base,
            extension: style.extension(),
        });
        cache.0.insert(source, handle.id());
        Some(handle)
    };
    for copy in &copies {
        for entity in children.iter_descendants(copy) {
            if let Ok(material) = standard.get(entity) {
                let base = standard_materials.get(material.id());
                if let Some(handle) = portrait(material.id().untyped(), base) {
                    commands
                        .entity(entity)
                        .remove::<MeshMaterial3d<StandardMaterial>>()
                        .insert(MeshMaterial3d(handle));
                }
            } else if let Ok(material) = hair.get(entity) {
                let base = hair_materials.get(material.id()).map(|hair| &hair.base);
                if let Some(handle) = portrait(material.id().untyped(), base) {
                    commands
                        .entity(entity)
                        .remove::<MeshMaterial3d<HairMaterial>>()
                        .insert(MeshMaterial3d(handle));
                }
            } else if let Ok(material) = metal.get(entity) {
                let base = metal_materials.get(material.id()).map(|metal| &metal.base);
                if let Some(handle) = portrait(material.id().untyped(), base) {
                    commands
                        .entity(entity)
                        .remove::<MeshMaterial3d<MetalMaterial>>()
                        .insert(MeshMaterial3d(handle));
                }
            } else if outlines
                .get(entity)
                .is_ok_and(|outline| outline.0 != stage.outline)
            {
                commands
                    .entity(entity)
                    .insert(MeshMaterial3d(stage.outline.clone()));
            }
        }
    }
}

/// Applies a changed [`PortraitStyle`] to the portraits' lights, cameras, outline and materials.
fn apply_portrait_style(
    style: Res<PortraitStyle>,
    stage: Option<Res<PortraitStage>>,
    portraits: Query<(&ActorPortrait, &PortraitParts)>,
    mut lights: Query<(&mut DirectionalLight, &mut Transform), Without<Camera>>,
    mut cameras: Query<
        (
            &mut Transform,
            &mut Projection,
            &mut AmbientLight,
            &mut ColorGrading,
        ),
        With<Camera>,
    >,
    mut outlines: ResMut<Assets<OutlineMaterial>>,
    mut materials: ResMut<Assets<PortraitMaterial>>,
) {
    let Some(stage) = stage else {
        return;
    };
    if !style.is_changed() {
        return;
    }
    for (entity, light) in [
        (stage.key, &style.key),
        (stage.fill, &style.fill),
        (stage.back, &style.back),
    ] {
        if let Ok((mut directional, mut transform)) = lights.get_mut(entity) {
            directional.color = light.color;
            directional.illuminance = light.illuminance;
            *transform = Transform::default().looking_to(light.direction, Vec3::Y);
        }
    }
    for (portrait, parts) in &portraits {
        let Ok((mut transform, mut projection, mut ambient, mut grading)) =
            cameras.get_mut(parts.camera)
        else {
            continue;
        };
        if let Some(head) = parts.head {
            *transform = style.camera_transform(parts.origin, head, portrait.side);
        }
        *projection = style.projection();
        *ambient = style.ambient_light();
        *grading = style.grading();
    }
    if let Some(mut outline) = outlines.get_mut(&stage.outline) {
        *outline = style.outline_material();
    }
    let extension = style.extension();
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut material) = materials.get_mut(id) {
            material.extension = extension.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_looks_at_the_head_from_the_front() {
        let style = PortraitStyle {
            turn: 0.0,
            aim: Vec3::ZERO,
            ..default()
        };
        let origin = Vec3::new(40.0, 0.0, 0.0);
        let head = Vec3::new(0.0, 1.6, 0.0);
        let camera = style.camera_transform(origin, head, PortraitSide::Left);
        assert!(
            camera.translation.z > 2.0,
            "in front of the actor, which faces +z"
        );
        let ray = Ray3d::new(camera.translation, camera.forward());
        let distance = ray
            .intersect_plane(origin + head, InfinitePlane3d::new(Vec3::Z))
            .unwrap();
        assert!(ray.get_point(distance).distance(origin + head) < 1e-4);
    }

    #[test]
    fn each_side_turns_toward_the_middle() {
        let style = PortraitStyle::default();
        // The way the actor faces, +z, as the camera sees it: right of the screen on the left.
        let facing = |camera: Transform| Vec3::Z.dot(*camera.right());
        let left = style.camera_transform(Vec3::ZERO, Vec3::Y, PortraitSide::Left);
        let right = style.camera_transform(Vec3::ZERO, Vec3::Y, PortraitSide::Right);
        assert!(facing(left) > 0.0 && facing(right) < 0.0);
        assert!((left.translation.x + right.translation.x).abs() < 1e-4);
    }
}
