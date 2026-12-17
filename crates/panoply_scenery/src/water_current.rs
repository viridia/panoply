//! The `WaterCurrent` aspect: a marker that makes the water around it flow.

use std::sync::{Arc, LazyLock};

use bevy::{
    annotations::{DisplayName, Step, ValueRange},
    prelude::*,
};
use panoply_exemplar::{annotations::AspectIcon, *};
use panoply_terrain::{
    CurrentArea, CurrentSource, Parcel, ParcelCurrents, ParcelThumbnail, ParcelWaterChanged,
    PARCEL_SIZE_F,
};

use crate::{precinct::Precinct, MarkerArea, MarkerAreaShape};

/// Makes the water in the fixture's [`MarkerArea`] flow along the fixture's own x, where an actor's
/// facing is its z: so faery's arrows had it, by which the rivers' markers were placed.
#[derive(Component, Debug, Reflect, Clone)]
#[reflect(Aspect, Default)]
#[reflect(@AspectIcon("editor/icons/lucide/waves.png"))]
pub struct WaterCurrent {
    /// How far the ripples all go one way: at 0 the water is still, at 1 hardly any go another.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0), @DisplayName("Strength"))]
    pub strength: f32,
}

impl Default for WaterCurrent {
    fn default() -> Self {
        Self { strength: 1. }
    }
}

impl NativeAspect for WaterCurrent {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Fixture
    }

    fn requires(&self) -> &[Arc<str>] {
        static MARKER_AREA: LazyLock<[Arc<str>; 1]> =
            LazyLock::new(|| [MarkerArea::short_type_path().into()]);
        &*MARKER_AREA
    }
}

impl WaterCurrent {
    /// The current it makes over `area`, from a fixture at `transform`.
    fn source(&self, area: &MarkerArea, transform: &GlobalTransform) -> CurrentSource {
        let downstream = (transform.rotation() * Vec3::X).xz().normalize_or_zero();
        CurrentSource {
            center: transform.translation().xz(),
            flow: downstream * self.strength.clamp(0., 1.),
            area: match area.shape {
                MarkerAreaShape::Circle { radius } => CurrentArea::Circle { radius },
                MarkerAreaShape::Rect { half_x, half_z } => CurrentArea::Rect {
                    half_size: Vec2::new(half_x, half_z),
                },
            },
        }
    }
}

/// Gives each parcel with water the currents that reach it, from any precinct of its realm, and has
/// its water built again when they change: a marker loaded, edited, moved or gone. Compares them
/// all each frame, since there are few markers and parcels, rather than tracking each way a marker
/// or a parcel comes and goes.
pub(crate) fn update_parcel_currents(
    mut commands: Commands,
    markers: Query<(&WaterCurrent, &MarkerArea, &GlobalTransform, &ChildOf)>,
    precincts: Query<&Precinct>,
    mut parcels: Query<(Entity, &Parcel, &mut ParcelCurrents), Without<ParcelThumbnail>>,
) {
    let sources: Vec<(Entity, CurrentSource)> = markers
        .iter()
        .filter_map(|(current, area, transform, parent)| {
            let precinct = precincts.get(parent.parent()).ok()?;
            Some((precinct.realm, current.source(area, transform)))
        })
        .collect();
    for (entity, parcel, mut currents) in &mut parcels {
        if !parcel.has_water {
            continue;
        }
        let min = parcel.coords.as_vec2() * PARCEL_SIZE_F;
        let rect = Rect::from_corners(min, min + PARCEL_SIZE_F);
        let reaching = sources
            .iter()
            .filter(|(realm, source)| *realm == parcel.realm && source.reaches(rect))
            .map(|(_, source)| source);
        if reaching.clone().eq(&currents.0) {
            continue;
        }
        currents.0 = reaching.cloned().collect();
        commands.entity(entity).insert(ParcelWaterChanged);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn a_current_flows_along_the_fixtures_x() {
        let source = |turn: f32| {
            let transform =
                Transform::from_xyz(3., 1., 5.).with_rotation(Quat::from_rotation_y(turn));
            WaterCurrent { strength: 0.5 }.source(&MarkerArea::default(), &transform.into())
        };
        assert_eq!(source(0.).center, Vec2::new(3., 5.));
        assert_eq!(source(0.).flow, Vec2::X * 0.5);
        // A quarter turn back takes x to z, as the first of Holm's river markers flows.
        assert!(source(-FRAC_PI_2).flow.abs_diff_eq(Vec2::Y * 0.5, 1e-5));
    }
}
