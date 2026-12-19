//! [`CompositeLayer`]: a UI root drawn to an offscreen image while it is active, the image drawn in
//! its place, faded and scaled as one picture. Fading each node instead looks wrong where parts
//! overlap. Bevy honours a `UiTargetCamera` only on a root, so the layer must be one (X161).
//!
//! The camera and image live as long as the component, the camera inactive while the layer is
//! not, so going offscreen never waits on a new camera's target. Bevy moves a root to its target
//! by commands in `UiSystems::Prepare`; the image shows, and the root is offset into it, only once
//! the move has happened, so a frame's lag either way neither hides the root nor shows it twice.
//!
//! The image holds premultiplied colour, which `ImageNode` multiplies by alpha again: translucent
//! colour darkens, so antialiased edges fade from black. Nothing here has a fringe that shows.

use bevy::{
    camera::{
        visibility::{RenderLayers, VisibilitySystems},
        ImageRenderTarget, RenderTarget, RenderTargetInfo,
    },
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    ui::{ComputedUiTargetCamera, UiSystems},
};

/// Draws this UI root offscreen while `active`, the image in its place with `opacity` and
/// `scale`, about its centre. At rest the root is drawn directly.
#[derive(Component, Clone, Debug)]
pub struct CompositeLayer {
    pub active: bool,
    pub opacity: f32,
    pub scale: f32,
}

impl Default for CompositeLayer {
    fn default() -> Self {
        Self {
            active: false,
            opacity: 1.,
            scale: 1.,
        }
    }
}

/// What a layer draws with.
#[derive(Component)]
struct CompositeTarget {
    camera: Entity,
    image_node: Entity,
    image: Handle<Image>,
    /// The image's size in physical pixels.
    size: UVec2,
    /// Where the layer's contents lay, in the window's logical pixels, when it went offscreen.
    origin: Vec2,
    /// Whether the root has been sent to the camera.
    routed: bool,
}

pub(crate) struct CompositePlugin;

impl Plugin for CompositePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_add)
            .add_observer(on_remove)
            .add_systems(
                PostUpdate,
                (
                    route_layers.before(UiSystems::Prepare),
                    // Before visibility propagates, or the image shows and hides a frame late.
                    gate_layers
                        .after(UiSystems::Propagate)
                        .before(UiSystems::Layout)
                        .before(VisibilitySystems::VisibilityPropagate),
                ),
            );
    }
}

fn on_add(
    add: On<Add<CompositeLayer>>,
    roots: Query<Option<&GlobalZIndex>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let root = add.event_target();
    let image = images.add(target_image(UVec2::ONE));
    let camera = commands
        .spawn((
            Name::new("CompositeCamera"),
            Camera2d,
            Camera {
                // Before the cameras that draw its image.
                order: -1,
                is_active: false,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(ImageRenderTarget {
                handle: image.clone(),
                scale_factor: 1.,
            }),
            // UI only, its colours as they are.
            RenderLayers::none(),
            Tonemapping::None,
            DebandDither::Disabled,
            Msaa::Off,
        ))
        .id();
    let z = roots.get(root).ok().flatten().copied().unwrap_or_default();
    let image_node = commands
        .spawn((
            Name::new("CompositeImage"),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            ImageNode::new(image.clone()),
            UiTransform::default(),
            z,
            Visibility::Hidden,
        ))
        .id();
    commands.entity(root).insert(CompositeTarget {
        camera,
        image_node,
        image,
        size: UVec2::ONE,
        origin: Vec2::ZERO,
        routed: false,
    });
}

/// Also on the root's despawn.
fn on_remove(
    remove: On<Remove<CompositeLayer>>,
    targets: Query<&CompositeTarget>,
    mut commands: Commands,
) {
    let root = remove.event_target();
    let Ok(target) = targets.get(root) else {
        return;
    };
    commands.entity(target.camera).try_despawn();
    commands.entity(target.image_node).try_despawn();
    commands
        .entity(root)
        .try_remove::<(CompositeTarget, UiTargetCamera)>();
}

/// Sends an activated layer's root to its camera, sizing the image to the contents; returns a
/// deactivated one to the window.
fn route_layers(
    mut layers: Query<(Entity, &CompositeLayer, &mut CompositeTarget, &ComputedNode)>,
    children: Query<&Children>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    mut cameras: Query<(&mut Camera, &mut RenderTarget)>,
    mut image_nodes: Query<&mut Node>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    for (root, layer, mut target, root_node) in &mut layers {
        if layer.active == target.routed {
            continue;
        }
        let Ok((mut camera, mut render_target)) = cameras.get_mut(target.camera) else {
            continue;
        };
        if !layer.active {
            camera.is_active = false;
            commands.entity(root).remove::<UiTargetCamera>();
            target.routed = false;
            continue;
        }
        // Measured while the root is drawn directly, so in the window's coordinates.
        let Some(bounds) = contents_bounds(root, &children, &nodes) else {
            continue;
        };
        let inverse_scale = root_node.inverse_scale_factor;
        let size = (bounds.max - bounds.min).as_uvec2();
        if size != target.size {
            if let Some(mut image) = images.get_mut(&target.image) {
                image.resize(Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                });
            }
            target.size = size;
        }
        let scale_factor = 1. / inverse_scale;
        if let RenderTarget::Image(image_target) = &mut *render_target {
            if image_target.scale_factor != scale_factor {
                image_target.scale_factor = scale_factor;
            }
        }
        // Bevy would read the image's new size a frame late, and until then cut off what lies past
        // the old one.
        camera.computed.target_info = Some(RenderTargetInfo {
            physical_size: size,
            scale_factor,
        });
        camera.is_active = true;
        target.origin = bounds.min.as_vec2() * inverse_scale;
        if let Ok(mut node) = image_nodes.get_mut(target.image_node) {
            let logical = size.as_vec2() * inverse_scale;
            node.left = px(target.origin.x);
            node.top = px(target.origin.y);
            node.width = px(logical.x);
            node.height = px(logical.y);
        }
        commands.entity(root).insert(UiTargetCamera(target.camera));
        target.routed = true;
    }
}

/// Shows the image, and offsets the root so its contents land at the image's origin, only while
/// Bevy has the root on the layer's camera.
fn gate_layers(
    mut layers: Query<(
        &CompositeLayer,
        &CompositeTarget,
        &ComputedUiTargetCamera,
        &mut UiTransform,
    )>,
    mut image_nodes: Query<
        (&mut ImageNode, &mut UiTransform, &mut Visibility),
        Without<CompositeLayer>,
    >,
) {
    for (layer, target, computed, mut transform) in &mut layers {
        let offscreen = computed.get() == Some(target.camera);
        let offset = if offscreen {
            -target.origin
        } else {
            Vec2::ZERO
        };
        let translation = Val2::px(offset.x, offset.y);
        if transform.translation != translation {
            transform.translation = translation;
        }
        let Ok((mut image, mut image_transform, mut visibility)) =
            image_nodes.get_mut(target.image_node)
        else {
            continue;
        };
        visibility.set_if_neq(if offscreen {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let color = Color::WHITE.with_alpha(layer.opacity);
        if image.color != color {
            image.color = color;
        }
        let scale = Vec2::splat(layer.scale);
        if image_transform.scale != scale {
            image_transform.scale = scale;
        }
    }
}

/// The union of every node below the root, outlines included, in physical pixels, widened by a
/// pixel and snapped outward to whole pixels, so the image at scale 1 matches the direct drawing
/// pixel for pixel. `None` before layout.
fn contents_bounds(
    root: Entity,
    children: &Query<&Children>,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> Option<IRect> {
    let mut bounds: Option<Rect> = None;
    for entity in children.iter_descendants(root) {
        let Ok((node, transform)) = nodes.get(entity) else {
            continue;
        };
        if node.size == Vec2::ZERO {
            continue;
        }
        let outline = if node.outline_width > 0. {
            node.outline_width + node.outline_offset
        } else {
            0.
        };
        let half = node.size * 0.5 + Vec2::splat(outline.max(0.));
        let rect = Rect::from_center_half_size(transform.translation, half);
        bounds = Some(bounds.map_or(rect, |b| b.union(rect)));
    }
    let bounds = bounds?.inflate(1.);
    Some(IRect::from_corners(
        bounds.min.floor().as_ivec2(),
        bounds.max.ceil().as_ivec2(),
    ))
}

fn target_image(size: UVec2) -> Image {
    Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None)
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    /// Sends the layer offscreen or back, and returns its camera's viewport size at once after.
    fn route(world: &mut World, root: Entity, active: bool) -> Option<UVec2> {
        world.get_mut::<CompositeLayer>(root).unwrap().active = active;
        world.run_system_once(route_layers).unwrap();
        let camera = world.get::<CompositeTarget>(root).unwrap().camera;
        world
            .get::<Camera>(camera)
            .unwrap()
            .physical_viewport_size()
    }

    #[test]
    fn a_layer_whose_contents_grew_is_drawn_whole_from_its_first_frame() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.add_observer(on_add);
        let root = world
            .spawn((Node::default(), CompositeLayer::default()))
            .id();
        let contents = world.spawn((Node::default(), ChildOf(root))).id();
        world.flush();
        // Each a pixel wider all round, snapped outward.
        for (size, drawn) in [((100., 40.), (102, 42)), ((100., 80.), (102, 82))] {
            world.get_mut::<ComputedNode>(contents).unwrap().size = size.into();
            assert_eq!(route(&mut world, root, true), Some(drawn.into()));
            route(&mut world, root, false);
        }
    }
}
