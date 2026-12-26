//! Physics colliders for scenery elements.
use std::f32::consts::FRAC_PI_2;

use bevy::{
    annotations::{DisplayName, Step},
    gltf::Gltf,
    math::Affine3A,
    prelude::*,
};
use panoply_core::{
    realm_physics::collision_groups, OwnedColliders, RealmPhysics, ToBevy, ToRapier,
};
use panoply_exemplar::{
    annotations::{PropertySummary, ReflectPropertySummary},
    Exemplar, InstanceKind,
};
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, Group, InteractionGroups, InteractionTestMode, Pose,
    SharedShape,
};
use serde::{Deserialize, Serialize};

use crate::{
    precinct::Precinct,
    scenery_aspect::SceneryColliders,
    scenery_element::{SceneryElement, SceneryElementMesh, SceneryElementRebuildColliders},
};

/// A collider's shape and its dimensions, which differ by shape. Every shape but the ellipsoid
/// rests on the descriptor's `offset`, the center of its base.
#[derive(Debug, Reflect, Clone, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum ColliderShape {
    Box {
        #[reflect(@Step(0.05), @DisplayName("Half extents"))]
        half_extents: Vec3,
    },
    /// A box with rounded edges, built as a plain box for now.
    Rbox {
        #[reflect(@Step(0.05), @DisplayName("Half extents"))]
        half_extents: Vec3,
    },
    Sphere {
        #[reflect(@Step(0.05), @DisplayName("Radius"))]
        radius: f32,
    },
    /// Centered on the offset, not resting on it.
    Ellipsoid {
        #[reflect(@Step(0.05), @DisplayName("Radii"))]
        radii: Vec3,
    },
    /// A wedge in a box of these half extents: the floor of the box, rising to its top at +z.
    Ramp {
        #[reflect(@Step(0.05), @DisplayName("Half extents"))]
        half_extents: Vec3,
        /// Quarter turns about y, relative to the element.
        #[serde(default)]
        #[reflect(@DisplayName("Facing"))]
        facing: f32,
    },
    /// The convex corner where two ramps meet, as at a roof's hip: a pyramid in a box of these half
    /// extents, the floor of the box rising to one point, its top corner at +x +z. A concave corner,
    /// as at a roof's valley, is two overlapping ramps.
    CornerRamp {
        #[reflect(@Step(0.05), @DisplayName("Half extents"))]
        half_extents: Vec3,
        /// Quarter turns about y, relative to the element.
        #[serde(default)]
        #[reflect(@DisplayName("Facing"))]
        facing: f32,
    },
    Cylinder {
        #[reflect(@Step(0.05), @DisplayName("Radius"))]
        radius: f32,
        #[reflect(@Step(0.05), @DisplayName("Half height"))]
        half_height: f32,
    },
}

impl Default for ColliderShape {
    fn default() -> Self {
        Self::Box {
            half_extents: Vec3::new(0.5, 1., 0.5),
        }
    }
}

#[derive(Debug, Reflect, Clone, Default, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColliderType {
    #[default]
    Solid, // Default type
    Door,   // Openable door, affects pathfinding in game
    Ladder, // Climable ladder
    Sensor, // Generates an event when actor intersects
    Hint,   // This collider is a hint to the pathfinder, but does not actually block movement.
    Portal, // Portal volume
    Marker, // Means this collider is a proxy for picking in the editor, but has no effect in game.
}

/// Describes a physics collider on a scenery element.
#[derive(Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize, PropertySummary)]
pub struct ColliderDesc {
    #[serde(flatten)]
    #[reflect(@DisplayName("Shape"))]
    pub shape: ColliderShape,

    /// Named `type` in a catalog. Not `r#type` here: a reflect path reads `#` as a field index.
    #[serde(rename = "type", default, skip_serializing_if = "is_solid")]
    #[reflect(@DisplayName("Type"))]
    pub kind: ColliderType,

    #[reflect(@Step(0.05), @DisplayName("Offset"))]
    pub offset: Option<Vec3>,

    /// The node of the model this collider follows, by name, as a door's leaf follows the node its
    /// clip turns. The clip itself is chosen in `SceneryAnimations`.
    #[reflect(@DisplayName("Follow"))]
    pub follow: Option<String>,

    /// For a collider that follows a node, where that node's pivot is at rest, relative to the
    /// element; `offset` is from it.
    #[reflect(@Step(0.05), @DisplayName("Origin"))]
    pub origin: Option<Vec3>,

    /** Means we can walk on top of this collider. Affects pathfinding and physics. */
    #[reflect(@DisplayName("Walkable"))]
    pub walkable: Option<bool>,

    /// Extra clearance kept around the collider when navigation maps are built: its footprint
    /// grows by this much beyond the agent's radius.
    #[reflect(@Step(0.05), @DisplayName("Margin"))]
    pub margin: Option<f32>,
}

impl PropertySummary for ColliderDesc {
    /// The shape and its dimensions, as "Box 0.3 × 1 × 0.2", and the type unless it is solid.
    fn property_summary(&self) -> String {
        let size = |v: Vec3| format!("{} × {} × {}", v.x, v.y, v.z);
        let shape = match self.shape {
            ColliderShape::Box { half_extents } => format!("Box {}", size(half_extents)),
            ColliderShape::Rbox { half_extents } => format!("Rbox {}", size(half_extents)),
            ColliderShape::Ramp { half_extents, .. } => format!("Ramp {}", size(half_extents)),
            ColliderShape::CornerRamp { half_extents, .. } => {
                format!("Corner ramp {}", size(half_extents))
            }
            ColliderShape::Ellipsoid { radii } => format!("Ellipsoid {}", size(radii)),
            ColliderShape::Sphere { radius } => format!("Sphere r {radius}"),
            ColliderShape::Cylinder {
                radius,
                half_height,
            } => format!("Cylinder r {radius}, h {half_height}"),
        };
        match &self.kind {
            ColliderType::Solid => shape,
            kind => format!("{shape}, {kind:?}"),
        }
    }
}

/// Whether a collider is the default type, which a catalog leaves out.
fn is_solid(kind: &ColliderType) -> bool {
    *kind == ColliderType::Solid
}

impl ColliderDesc {
    /// The shape and its pose relative to the element, placed as faery's `createCollider.ts`
    /// placed it, since the content was authored against that: `offset` is the bottom center, so
    /// shapes other than ellipsoids are raised by their half-height; the offset turns with the
    /// element. `None` for descriptors that are not static solids (animated ones are
    /// [`Self::animated_shape`]'s, markers [`Self::marker_shape`]'s; sensors, hints and the rest come
    /// with the features that use them) and for hulls that fail.
    pub fn shape(&self) -> Option<(SharedShape, Pose)> {
        (self.kind == ColliderType::Solid)
            .then(|| self.geometry())
            .flatten()
    }

    /// The shape and rest pose of a solid or door that follows a node of the model (`follow`),
    /// placed as [`Self::shape`] places a solid's: at rest, the closed leaf [`Self::volume`] gives.
    pub fn animated_shape(&self) -> Option<(SharedShape, Pose)> {
        (matches!(self.kind, ColliderType::Solid | ColliderType::Door) && self.follow.is_some())
            .then(|| self.rest_geometry())
            .flatten()
    }

    /// A marker's shape and pose, placed as [`Self::shape`] places a solid's: what the editor
    /// picks it by. `None` for every other type.
    pub fn marker_shape(&self) -> Option<(SharedShape, Pose)> {
        (self.kind == ColliderType::Marker)
            .then(|| self.geometry())
            .flatten()
    }

    /// The shape and pose of any descriptor but a marker, placed as [`Self::shape`] places a
    /// solid's: what navigation is built from. An animated descriptor's is its rest pose, so a
    /// door's is the closed leaf. `None` for markers and for hulls that fail.
    pub fn volume(&self) -> Option<(SharedShape, Pose)> {
        (self.kind != ColliderType::Marker)
            .then(|| self.rest_geometry())
            .flatten()
    }

    /// The outline of a shape seen from above, as points around it in the element's x and z,
    /// turned with its facing as the shape is: what the editor draws around a picked instance. An
    /// animated collider's is its rest pose, so a door's is the closed leaf. `None` for the
    /// colliders not picked.
    pub fn footprint(&self) -> Option<Vec<Vec2>> {
        // What `build_se_colliders` builds: `shape`, `marker_shape` and `animated_shape`.
        let picked = match self.kind {
            ColliderType::Solid => true,
            ColliderType::Marker => self.follow.is_none(),
            ColliderType::Door => self.follow.is_some(),
            _ => false,
        };
        if !picked {
            return None;
        }
        let center = (self.origin.unwrap_or_default() + self.offset.unwrap_or_default()).xz();
        let ellipse = |radii: Vec2| {
            (0..FOOTPRINT_SEGMENTS)
                .map(|i| {
                    let angle = i as f32 / FOOTPRINT_SEGMENTS as f32 * std::f32::consts::TAU;
                    center + Vec2::new(angle.cos(), angle.sin()) * radii
                })
                .collect()
        };
        let rect = |half: Vec2, turns: f32| {
            let rotation = Rot2::radians(-turns * FRAC_PI_2);
            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(x, z)| center + rotation * (Vec2::new(x, z) * half))
                .to_vec()
        };
        Some(match self.shape {
            ColliderShape::Box { half_extents } | ColliderShape::Rbox { half_extents } => {
                rect(half_extents.xz(), 0.)
            }
            ColliderShape::Ramp {
                half_extents,
                facing,
            }
            | ColliderShape::CornerRamp {
                half_extents,
                facing,
            } => rect(half_extents.xz(), facing),
            ColliderShape::Sphere { radius } => ellipse(Vec2::splat(radius)),
            ColliderShape::Cylinder { radius, .. } => ellipse(Vec2::splat(radius)),
            ColliderShape::Ellipsoid { radii } => ellipse(radii.xz()),
        })
    }

    /// The shape and pose of a static descriptor, whatever its type.
    fn geometry(&self) -> Option<(SharedShape, Pose)> {
        if self.follow.is_some() {
            return None;
        }
        self.rest_geometry()
    }

    /// The shape and pose of a descriptor, whatever its type, an animated one in its rest pose.
    /// The offset is from `origin`, the pivot an animated part turns about, as faery's
    /// `makeColliderTransform` placed it.
    fn rest_geometry(&self) -> Option<(SharedShape, Pose)> {
        let offset = self.origin.unwrap_or_default() + self.offset.unwrap_or_default();
        let mut rotation = Quat::IDENTITY;
        let (shape, lift) = match self.shape {
            ColliderShape::Box { half_extents: size }
            | ColliderShape::Rbox { half_extents: size } => {
                (SharedShape::cuboid(size.x, size.y, size.z), size.y)
            }
            ColliderShape::Cylinder {
                radius,
                half_height,
            } => (SharedShape::cylinder(half_height, radius), half_height),
            ColliderShape::Sphere { radius } => (SharedShape::ball(radius), radius),
            ColliderShape::Ellipsoid { radii } => (convex_hull(ellipsoid_points(radii))?, 0.),
            ColliderShape::Ramp {
                half_extents,
                facing,
            } => {
                rotation = Quat::from_rotation_y(facing * FRAC_PI_2);
                (convex_hull(ramp_points(half_extents))?, half_extents.y)
            }
            ColliderShape::CornerRamp {
                half_extents,
                facing,
            } => {
                rotation = Quat::from_rotation_y(facing * FRAC_PI_2);
                (
                    convex_hull(corner_ramp_points(half_extents))?,
                    half_extents.y,
                )
            }
        };
        Some((
            shape,
            Pose::from_parts((offset + Vec3::Y * lift).to_rapier(), rotation.to_rapier()),
        ))
    }
}

/// The points around a round footprint.
const FOOTPRINT_SEGMENTS: usize = 32;

fn convex_hull(points: impl IntoIterator<Item = Vec3>) -> Option<SharedShape> {
    let points: Vec<_> = points.into_iter().map(ToRapier::to_rapier).collect();
    SharedShape::convex_hull(&points)
}

/// A wedge in a box of half-extents `size`: the floor of the box, rising to its top at +z.
fn ramp_points(size: Vec3) -> [Vec3; 6] {
    let Vec3 { x, y, z } = size;
    [
        Vec3::new(-x, -y, -z),
        Vec3::new(x, -y, -z),
        Vec3::new(-x, -y, z),
        Vec3::new(x, -y, z),
        Vec3::new(-x, y, z),
        Vec3::new(x, y, z),
    ]
}

/// A pyramid in a box of half-extents `size`: the floor of the box, rising to its top corner at
/// +x +z. It is what [`ramp_points`]'s wedge and the same wedge turned to rise at +x both hold.
fn corner_ramp_points(size: Vec3) -> [Vec3; 5] {
    let Vec3 { x, y, z } = size;
    [
        Vec3::new(-x, -y, -z),
        Vec3::new(x, -y, -z),
        Vec3::new(-x, -y, z),
        Vec3::new(x, -y, z),
        Vec3::new(x, y, z),
    ]
}

/// Points on an ellipsoid of radii `size`: the poles and 7 rings of 12, as faery's
/// `makeEllipsoid` made them.
fn ellipsoid_points(size: Vec3) -> Vec<Vec3> {
    const RINGS: usize = 7;
    const SEGMENTS: usize = 12;
    let mut points = vec![Vec3::new(0., size.y, 0.), Vec3::new(0., -size.y, 0.)];
    for ring in 0..RINGS {
        let theta = (ring + 1) as f32 / (RINGS + 1) as f32 * std::f32::consts::PI;
        for segment in 0..SEGMENTS {
            let phi = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            points.push(Vec3::new(
                phi.sin() * theta.sin() * size.x,
                theta.cos() * size.y,
                phi.cos() * theta.sin() * size.z,
            ));
        }
    }
    points
}

/// An element's colliders that follow nodes of its model, as a door's leaf follows the node its
/// clip turns.
#[derive(Component)]
pub(crate) struct AnimatedColliders(Vec<AnimatedCollider>);

struct AnimatedCollider {
    /// A standalone collider, so that it can be moved (`RealmPhysics::set_collider_pose`).
    handle: ColliderHandle,
    /// The node it follows, by name.
    node: String,
    /// Its pose at rest, relative to the element.
    rest: Isometry3d,
    /// The node, once found under the element's model.
    bound: Option<BoundNode>,
}

struct BoundNode {
    entity: Entity,
    /// The node's own transform at rest, as the glTF gives it, before any clip moves it.
    rest: Transform,
}

/// Builds an element's colliders on its precinct's body, from its `SceneryColliders`, after its
/// aspects are applied or it moves. The element owns them (`OwnedColliders`), so replacing or
/// despawning it removes them. Those that follow a node of the model are standalone colliders,
/// built at rest and listed in [`AnimatedColliders`] for [`follow_animated_colliders`] to move.
pub fn build_se_colliders(
    mut commands: Commands,
    q_elements: Query<
        (Entity, &SceneryElement, &ChildOf, Option<&SceneryColliders>),
        With<SceneryElementRebuildColliders>,
    >,
    q_precincts: Query<&Precinct>,
    mut q_realms: Query<&mut RealmPhysics>,
    exemplars: Res<Assets<Exemplar>>,
) {
    for (entity, element, parent, colliders) in q_elements.iter() {
        let mut element_commands = commands.entity(entity);
        element_commands.remove::<SceneryElementRebuildColliders>();
        let Some(colliders) = colliders else {
            element_commands.remove::<(OwnedColliders, AnimatedColliders)>();
            continue;
        };
        let Ok(precinct) = q_precincts.get(parent.parent()) else {
            continue;
        };
        let Ok(mut physics) = q_realms.get_mut(precinct.realm) else {
            continue;
        };
        let group = match exemplars.get(&element.exemplar) {
            Some(exemplar) if exemplar.0.kind == Some(InstanceKind::Wall) => collision_groups::WALL,
            _ => collision_groups::FIXTURE,
        };
        let placement = Pose::from_parts(
            element.position.to_rapier(),
            Quat::from_rotation_y(element.facing).to_rapier(),
        );
        let solids = colliders
            .0
            .iter()
            .filter_map(ColliderDesc::shape)
            .map(|shape| (shape, group));
        let markers = colliders
            .0
            .iter()
            .filter_map(ColliderDesc::marker_shape)
            .map(|shape| (shape, collision_groups::MARKER));
        let build = |shape, pose, group| {
            ColliderBuilder::new(shape)
                .position(pose)
                .collision_groups(InteractionGroups::new(
                    group,
                    Group::ALL,
                    InteractionTestMode::And,
                ))
                .user_data(entity.to_bits() as u128)
                .build()
        };
        let mut handles: Vec<_> = solids
            .chain(markers)
            .map(|((shape, pose), group)| {
                physics.insert_collider(precinct.physics, build(shape, placement * pose, group))
            })
            .collect();
        // Standalone, so placed in the world: the precinct's body, then the element.
        let origin = physics
            .world()
            .bodies
            .get(precinct.physics)
            .map_or(Pose::IDENTITY, |body| *body.position());
        let mut animated = Vec::new();
        for desc in &colliders.0 {
            let (Some((shape, pose)), Some(node)) = (desc.animated_shape(), &desc.follow) else {
                continue;
            };
            let handle =
                physics.insert_standalone_collider(build(shape, origin * placement * pose, group));
            handles.push(handle);
            animated.push(AnimatedCollider {
                handle,
                node: node.clone(),
                rest: Isometry3d::new(pose.translation.to_bevy(), pose.rotation.to_bevy()),
                bound: None,
            });
        }
        element_commands.insert(OwnedColliders {
            realm: precinct.realm,
            handles,
        });
        if animated.is_empty() {
            element_commands.remove::<AnimatedColliders>();
        } else {
            element_commands.insert(AnimatedColliders(animated));
        }
    }
}

/// Moves each animated collider (`AnimatedColliders`) with the node it follows: the node's motion
/// from its rest pose, applied to the collider's rest pose, so it turns about the node's pivot and
/// at rest is the leaf navigation reads. A collider is bound to its node lazily, by name under the
/// element's models, so one rebuilt after a move binds again. Runs once transforms are propagated;
/// the next fixed step brings the broad phase up to date.
pub(crate) fn follow_animated_colliders(
    mut elements: Query<(
        Entity,
        &mut AnimatedColliders,
        &OwnedColliders,
        &GlobalTransform,
    )>,
    models: Query<&SceneryElementMesh>,
    children: Query<&Children>,
    names: Query<&Name>,
    nodes: Query<(Ref<Transform>, &ChildOf)>,
    globals: Query<&GlobalTransform>,
    gltfs: Res<Assets<Gltf>>,
    mut realms: Query<&mut RealmPhysics>,
) {
    for (element, mut animated, owned, element_global) in &mut elements {
        for collider in &mut animated.0 {
            let just_bound = collider.bound.is_none();
            if just_bound {
                collider.bound = bind_node(
                    element,
                    &collider.node,
                    (&models, &children, &names),
                    &gltfs,
                );
            }
            let Some(bound) = &collider.bound else {
                continue;
            };
            let Ok((local, parent)) = nodes.get(bound.entity) else {
                // Its model was replaced: find the node again next frame.
                collider.bound = None;
                continue;
            };
            if !(just_bound || local.is_changed()) {
                continue;
            }
            let Ok(parent) = globals.get(parent.parent()) else {
                continue;
            };
            let pose = followed_pose(
                element_global.affine(),
                parent.affine(),
                bound.rest,
                *local,
                collider.rest,
            );
            if let Ok(mut physics) = realms.get_mut(owned.realm) {
                physics.set_collider_pose(collider.handle, pose);
            }
        }
    }
}

/// The node called `name` under one of `element`'s models whose glTF has it, with its rest
/// transform from the glTF.
fn bind_node(
    element: Entity,
    name: &str,
    (models, children, names): (
        &Query<&SceneryElementMesh>,
        &Query<&Children>,
        &Query<&Name>,
    ),
    gltfs: &Assets<Gltf>,
) -> Option<BoundNode> {
    children.iter_descendants(element).find_map(|model| {
        let mesh = models.get(model).ok()?;
        let gltf = gltfs.get(&mesh.handle)?;
        let rest = gltf.nodes[*gltf.named_nodes.get(name)?].transform;
        let entity = children
            .iter_descendants(model)
            .find(|node| names.get(*node).is_ok_and(|n| n.as_str() == name))?;
        Some(BoundNode { entity, rest })
    })
}

/// The world pose of a collider whose rest pose relative to the element is `rest`, following a
/// node whose parent is at `parent` and whose own transform has gone from `node_rest` to `node`:
/// the node's motion, `parent · node · node_rest⁻¹ · parent⁻¹`, applied to the collider at rest
/// in the world, `element · rest`.
fn followed_pose(
    element: Affine3A,
    parent: Affine3A,
    node_rest: Transform,
    node: Transform,
    rest: Isometry3d,
) -> Pose {
    let motion =
        parent * node.compute_affine() * node_rest.compute_affine().inverse() * parent.inverse();
    let (_, rotation, translation) =
        (motion * element * Affine3A::from(rest)).to_scale_rotation_translation();
    Pose::from_parts(translation.to_rapier(), rotation.to_rapier())
}

#[cfg(test)]
mod tests {
    use panoply_core::ToBevy;

    use super::*;

    /// A ramp's footprint turns with its facing, as its shape does; a hint has none.
    #[test]
    fn a_footprint_turns_with_the_shape() {
        let text = r#"{"shape":"ramp","half_extents":[1,0.5,0.25],"facing":1,"offset":[2,0,0]}"#;
        let desc: ColliderDesc = serde_json::from_str(text).unwrap();
        let (_, pose) = desc.shape().unwrap();
        let corner = Vec3::new(1., 0., 0.25);
        let turned = pose.rotation.to_bevy() * corner;
        let expected = Vec2::new(2., 0.) + turned.xz();
        let footprint = desc.footprint().unwrap();
        assert!(
            footprint.iter().any(|p| p.distance(expected) < 1e-5),
            "{footprint:?} lacks {expected}"
        );

        let hint: ColliderDesc =
            serde_json::from_str(r#"{"shape":"box","type":"hint","half_extents":[1,1,1]}"#)
                .unwrap();
        assert!(hint.footprint().is_none());
    }

    /// An animated collider's footprint is around where it rests, offset from its node's pivot.
    #[test]
    fn an_animated_collider_has_a_footprint_at_rest() {
        let text = r#"{"shape":"box","half_extents":[0.5,1,0.1],"offset":[0.4,0,0],
            "origin":[-0.4,0,2],"follow":"Spears"}"#;
        let desc: ColliderDesc = serde_json::from_str(text).unwrap();
        let (_, pose) = desc.animated_shape().unwrap();
        let footprint = desc.footprint().unwrap();
        let center = footprint.iter().sum::<Vec2>() / footprint.len() as f32;
        assert!(center.distance(pose.translation.to_bevy().xz()) < 1e-5);
    }

    /// A corner ramp is the intersection of two ramps a quarter turn apart, its own facing and the
    /// next, so a roof's hip meets the straight tiles on both sides.
    #[test]
    fn a_corner_ramp_is_where_two_ramps_overlap() {
        let solid = |shape: &str, facing: u32| {
            let text = format!(
                r#"{{"shape":"{shape}","half_extents":[1.25,0.55,1.25],"facing":{facing},
                "offset":[-0.25,0.1,0.25]}}"#
            );
            let desc: ColliderDesc = serde_json::from_str(&text).unwrap();
            desc.shape().unwrap()
        };
        let holds = |(shape, pose): &(SharedShape, Pose), point: Vec3| {
            shape.contains_point(pose, point.to_rapier())
        };
        let corner = solid("corner_ramp", 3);
        let ramps = [solid("ramp", 3), solid("ramp", 0)];
        let mut inside = 0;
        // Steps that put no point on a face, where rounding would decide.
        for (x, y, z) in (0..10).flat_map(|x| {
            (0..10).flat_map(move |y| (0..10).map(move |z| (x as f32, y as f32, z as f32)))
        }) {
            let point = Vec3::new(-1.45 + x * 0.27, 0.13 + y * 0.11, -0.97 + z * 0.26);
            let expected = ramps.iter().all(|ramp| holds(ramp, point));
            assert_eq!(holds(&corner, point), expected, "{point}");
            inside += expected as u32;
        }
        assert!(inside > 0);
    }

    /// A door is animated, so physics builds no shape for it here, but navigation reads its closed
    /// leaf, offset from its hinge; a marker has no volume.
    #[test]
    fn an_animated_door_has_a_volume_and_no_shape() {
        let text = r#"{"shape":"box","type":"door","half_extents":[0.5,0.92,0.1],
            "offset":[0.4,0,0],"origin":[-0.4,0,0],"follow":"HeavyGateLeft"}"#;
        let door: ColliderDesc = serde_json::from_str(text).unwrap();
        assert!(door.shape().is_none());
        let (_, pose) = door.volume().unwrap();
        assert_eq!(pose.translation.to_bevy(), Vec3::new(0., 0.92, 0.));

        let text = r#"{"shape":"box","type":"marker","half_extents":[1,1,1]}"#;
        let marker: ColliderDesc = serde_json::from_str(text).unwrap();
        assert!(marker.volume().is_none());
    }

    /// The cottage door's leaf follows its node about the node's pivot: at rest it is where
    /// navigation reads it, and a quarter turn of the node swings it a quarter turn about the
    /// hinge, wherever the element stands and faces.
    #[test]
    fn an_animated_collider_turns_about_its_nodes_pivot() {
        let text = r#"{"shape":"box","type":"door","offset":[-0.4,0,0],
            "half_extents":[0.35,0.9,0.05],"origin":[0.4,0,0.3],"follow":"WoodenDoor"}"#;
        let door: ColliderDesc = serde_json::from_str(text).unwrap();
        let (_, pose) = door.animated_shape().unwrap();
        assert_eq!(pose, door.volume().unwrap().1);
        let rest = Isometry3d::new(pose.translation.to_bevy(), pose.rotation.to_bevy());

        let facing = Quat::from_rotation_y(FRAC_PI_2);
        let element = Affine3A::from_rotation_translation(facing, Vec3::new(10., 0., 5.));
        // The model's root sits on the element; the node, its hinge, at the descriptor's origin.
        let parent = element;
        let hinge = Transform::from_xyz(0.4, 0., 0.3);
        let at_rest = followed_pose(element, parent, hinge, hinge, rest);
        let expected = Vec3::new(10., 0., 5.) + facing * Vec3::new(0., 0.9, 0.3);
        assert!(at_rest.translation.to_bevy().distance(expected) < 1e-5);

        let turned = hinge.with_rotation(Quat::from_rotation_y(FRAC_PI_2));
        let swung = followed_pose(element, parent, hinge, turned, rest);
        // From the hinge, the leaf's center went from -x (0.4 m) to +z, in the element's frame.
        let hinge_world = Vec3::new(10., 0., 5.) + facing * Vec3::new(0.4, 0., 0.3);
        let expected = hinge_world + facing * Vec3::new(0., 0.9, 0.4);
        assert!(
            swung.translation.to_bevy().distance(expected) < 1e-5,
            "{:?} != {expected}",
            swung.translation
        );
        let turn = swung.rotation.to_bevy() * at_rest.rotation.to_bevy().inverse();
        // `angle_between` takes an `acos` near 1, good to about 3e-4.
        assert!(turn.angle_between(Quat::from_rotation_y(FRAC_PI_2)) < 1e-3);
    }

    #[test]
    fn the_shape_is_a_key_beside_its_dimensions() {
        let text = r#"{"shape":"ramp","half_extents":[1,0.5,1],"facing":2,"offset":[0,0,1]}"#;
        let desc: ColliderDesc = serde_json::from_str(text).unwrap();
        assert_eq!(
            desc.shape,
            ColliderShape::Ramp {
                half_extents: Vec3::new(1., 0.5, 1.),
                facing: 2.,
            }
        );
        let written = serde_json::to_value(&desc).unwrap();
        assert_eq!(written["shape"], "ramp");
        assert_eq!(written["facing"], 2.0);
        // A solid collider, the default, leaves its type out.
        assert!(written.get("type").is_none());
    }

    #[test]
    fn a_summary_is_the_shape_and_its_size_and_any_type_but_solid() {
        let text = r#"{"shape":"box","half_extents":[0.3,1,0.2],"offset":[-0.2,0,0]}"#;
        let desc: ColliderDesc = serde_json::from_str(text).unwrap();
        assert_eq!(desc.property_summary(), "Box 0.3 × 1 × 0.2");
        let text = r#"{"shape":"cylinder","radius":0.5,"half_height":1,"type":"door"}"#;
        let desc: ColliderDesc = serde_json::from_str(text).unwrap();
        assert_eq!(desc.property_summary(), "Cylinder r 0.5, h 1, Door");
    }

    #[test]
    fn the_type_is_read_and_written_as_type() {
        let text = r#"{"shape":"box","half_extents":[1,1,1],"type":"door"}"#;
        let desc: ColliderDesc = serde_json::from_str(text).unwrap();
        assert_eq!(desc.kind, ColliderType::Door);
        assert_eq!(serde_json::to_value(&desc).unwrap()["type"], "door");
    }
}
