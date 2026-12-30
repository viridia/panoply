use std::collections::BTreeMap;

use bevy::{
    annotations::{DisplayName, Precision, Step},
    prelude::*,
};
use panoply_core::{HexColor, ToBevy};
use panoply_exemplar::{
    annotations::{AspectIcon, PropertySummary, ReflectPropertySummary},
    *,
};
use serde::{Deserialize, Serialize};

use super::scenery_colliders::{ColliderDesc, ColliderType};

/// A scenery model: a `file#Scene` path to a named scene of a glTF file in `scenery/models` or
/// `terrain/models`.
#[derive(Debug, Reflect, Clone, Default, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
pub struct SceneryModel(pub String);

/** Used in archetypes to define the set of models displayed by that entity. */
#[derive(Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize, PropertySummary)]
pub struct ModelComponent {
    /// The model to display.
    #[reflect(@DisplayName("Model"))]
    pub asset: SceneryModel,

    /// Model rotation in x-axis.
    #[reflect(@Precision(1), @DisplayName("X rotation"))]
    pub x_rotation: Option<f32>,

    /// Model rotation in y-axis.
    #[reflect(@Precision(1), @DisplayName("Y rotation"))]
    pub y_rotation: Option<f32>,

    /// Model rotation in z-axis.
    #[reflect(@Precision(1), @DisplayName("Z rotation"))]
    pub z_rotation: Option<f32>,

    /// Random variance of models rotation in x-axis.
    #[reflect(@Precision(1), @DisplayName("X rotation variance"))]
    pub x_rotation_variance: Option<f32>,

    /// Random variance of models rotation in y-axis.
    #[reflect(@Precision(1), @DisplayName("Y rotation variance"))]
    pub y_rotation_variance: Option<f32>,

    /// Random variance of models rotation in z-axis.
    #[reflect(@Precision(1), @DisplayName("Z rotation variance"))]
    pub z_rotation_variance: Option<f32>,

    /// Model translation from tile center.
    #[reflect(@Step(0.05), @DisplayName("Offset"))]
    pub offset: Option<Vec3>,

    /// Model scale.
    #[reflect(@Step(0.05), @DisplayName("Scale"))]
    pub scale: Option<f32>,

    /// Random variance of model scale.
    #[reflect(@Step(0.05), @DisplayName("Scale variance"))]
    pub scale_variance: Option<f32>,

    /// Whether a pointer over the model's own triangles picks the element, as well as over its
    /// colliders: for a part too thin for a collider, or an element with none. Off for a part
    /// that sweeps over the ground, as a door's leaf or a windmill's sails, which would take a
    /// click meant for the ground.
    #[reflect(@DisplayName("Pick by mesh"))]
    pub pick_by_mesh: Option<bool>,
}

impl PropertySummary for ModelComponent {
    /// The model's scene, as "MossyBrickWallHalf", without its file.
    fn property_summary(&self) -> String {
        let path = &self.asset.0;
        path.rsplit_once('#')
            .map_or(path.as_str(), |(_, scene)| scene)
            .to_string()
    }
}

/// 3D models for a given scenery element.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/box.png"))]
pub struct SceneryModels(pub Vec<ModelComponent>);

impl NativeAspect for SceneryModels {
    type Config = Self;
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Wall, InstanceKind::Fixture];
}

/// Physics colliders for a given scenery element.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/square-dashed.png"))]
pub struct SceneryColliders(pub Vec<ColliderDesc>);

impl SceneryColliders {
    /// The box around all that stands in the way, doors closed, in the element's coordinates: its
    /// least and greatest corners. `None` if nothing does.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.0
            .iter()
            .filter(|collider| matches!(collider.kind, ColliderType::Solid | ColliderType::Door))
            .filter_map(ColliderDesc::volume)
            .map(|(shape, pose)| {
                let bounds = shape.compute_aabb(&pose);
                (bounds.mins.to_bevy(), bounds.maxs.to_bevy())
            })
            .reduce(|(min, max), (low, high)| (min.min(low), max.max(high)))
    }
}

impl NativeAspect for SceneryColliders {
    type Config = Self;
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Wall, InstanceKind::Fixture];
}

/// Location markers for a given scenery element, used to drive NPC behavior
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/map-pin.png"))]
pub struct SceneryMarks(#[reflect(@Step(0.05))] pub BTreeMap<String, Vec<Vec3>>);

/// How far apart in height two points may be and count as on one floor, in m.
pub const SAME_FLOOR: f32 = 1.0;

impl SceneryMarks {
    /// Where an actor stands for each of the marks called `name`, in the world, of an element at
    /// `position` turned by `rotation`.
    pub fn stands(&self, name: &str, position: Vec3, rotation: Quat) -> Vec<Vec3> {
        self.0
            .get(name)
            .into_iter()
            .flatten()
            .map(|&mark| mark_floor(position + rotation * mark, position.y))
            .collect()
    }
}

/// Where a mark at `mark` of an element whose base is at height `base` is stood at: on the
/// element's floor if it is within a floor's height of it, as the marks of a table's top are,
/// and at its own height if higher, as the mark at the top of a stair is.
pub fn mark_floor(mark: Vec3, base: f32) -> Vec3 {
    if (mark.y - base).abs() < SAME_FLOOR {
        Vec3::new(mark.x, base, mark.z)
    } else {
        mark
    }
}

impl NativeAspect for SceneryMarks {
    type Config = Self;
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Wall, InstanceKind::Fixture];
}

/// Location markers for a given scenery element, used to drive NPC behavior
#[derive(Component, Debug, Reflect, Clone, Default)]
#[reflect(Aspect, Default)]
#[reflect(@AspectIcon("editor/icons/lucide/lightbulb.png"))]
pub struct LightSource {
    /// Position of the effect relative to the fixture or wall.
    #[reflect(@Step(0.05), @DisplayName("Offset"))]
    offset: Option<Vec3>,

    /// Radius of point light (max distance).
    #[reflect(@Step(0.05), @DisplayName("Radius"))]
    radius: Option<f32>,

    /// Color of the light.
    #[reflect(@DisplayName("Color"))]
    color: Option<HexColor>,

    /// Intensity of the light.
    #[reflect(@DisplayName("Intensity"))]
    intensity: Option<f32>,

    /// If present, effect is only enabled when this instance property is true.
    #[reflect(@DisplayName("Enabled"))]
    enabled: Option<bool>,
}

impl NativeAspect for LightSource {
    type Config = Self;
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Wall, InstanceKind::Fixture];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_top_mark_is_on_the_floor_and_a_stair_top_above_it() {
        assert_eq!(
            mark_floor(Vec3::new(1.0, 2.85, 0.0), 2.0),
            Vec3::new(1.0, 2.0, 0.0)
        );
        let top = Vec3::new(1.8, 2.0, 0.0);
        assert_eq!(mark_floor(top, 0.0), top);
    }
}
