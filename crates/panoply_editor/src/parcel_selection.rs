//! Terrain mode's selected parcel, which its tools edit: a click on the ground selects the parcel
//! there, if the realm's map holds it. The selection is saved, by realm name and parcel coordinates
//! rather than the parcel's entity, which the parcel cache spawns and despawns as the view moves; it
//! counts only while the view is in its realm.
//!
//! While editing, the ground is picked by its colliders, as play picks (D61), but only the ground:
//! the hit is reported on the parcel, with the point hit. The water's surface is picked too, by ray
//! math, so that a parcel with no ground, or ground far below the water, is picked where it is seen.
//! So is the selected parcel's contour, as drawn: the ground smooths it, and along the parcel's
//! edges blends it with its neighbors', which can leave the ground far from the lines a tool is
//! aimed by.

use bevy::{
    ecs::system::SystemParam,
    picking::{
        backend::{ray::RayMap, HitData, PointerHits},
        events::PointerClick,
        pointer::PointerButton,
        PickingSystems,
    },
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsDeferred, SettingsGroup},
};
use panoply_core::{
    realm_physics::collision_groups, GameMode, PrimaryCamera, Realm, RealmPhysics, Viewpoint,
};
use panoply_terrain::{
    Parcel, ParcelCache, ParcelKey, ShapeRef, TerrainMap, TerrainMapAsset, PARCEL_SIZE_F,
    WATER_HEIGHT,
};

use crate::{
    mode_overlays::SelectedContour,
    mode_selector::{EditorMode, TerrainTool},
    shell::SAVE_DELAY,
    terrain_map_edit::TerrainMapEdits,
};

/// How far from the camera a pointer's ray can hit the ground, in meters.
const PICK_RANGE: f32 = 500.;

/// The parcel selected in terrain mode, and its realm.
#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "parcel_selection")]
pub struct ParcelSelection {
    pub realm: Option<String>,
    pub parcel: Option<IVec2>,
}

impl ParcelSelection {
    /// The selected parcel, if it is in `realm`.
    pub(crate) fn in_realm(&self, realm: &Realm) -> Option<IVec2> {
        self.parcel
            .filter(|_| self.realm.as_deref() == Some(realm.name.as_str()))
    }
}

pub struct ParcelSelectionPlugin;

impl Plugin for ParcelSelectionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreUpdate,
            pick_ground
                .in_set(PickingSystems::Backend)
                .run_if(in_state(GameMode::Edit)),
        )
        .add_systems(OnEnter(EditorMode::Terrain), |mut commands: Commands| {
            commands.spawn((
                Name::new("SelectParcel"),
                Observer::new(select_parcel),
                DespawnOnExit(EditorMode::Terrain),
            ));
        });
    }
}

/// A picking backend while editing. Casts each pointer's ray at the view realm's ground, at the
/// water's surface and at the selected contour, and reports the parcel under whichever it meets
/// first, with the point.
/// Scenery does not stop the ray, so ground behind a wall can be picked.
fn pick_ground(
    rays: Res<RayMap>,
    cameras: Query<&Camera, With<PrimaryCamera>>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&RealmPhysics>,
    cache: Res<ParcelCache>,
    contours: Query<&SelectedContour>,
    mut hits: MessageWriter<PointerHits>,
) {
    let Some(realm) = viewpoint.realm else {
        return;
    };
    let Ok(physics) = realms.get(realm) else {
        return;
    };
    for (&id, ray) in rays.iter() {
        let Ok(camera) = cameras.get(id.camera) else {
            continue;
        };
        let ground = physics.pick(*ray, PICK_RANGE, collision_groups::TERRAIN, |_| true);
        let water = water_distance(ray.origin, *ray.direction)
            .filter(|&distance| distance <= PICK_RANGE)
            .and_then(|distance| {
                let point = ray.get_point(distance);
                let coords = (point.xz() / PARCEL_SIZE_F).floor().as_ivec2();
                let key = ParcelKey {
                    realm,
                    x: coords.x,
                    z: coords.y,
                };
                Some((cache.peek(&key)?, distance))
            });
        let contour = contours
            .iter()
            .find_map(|contour| contour.cast(*ray, PICK_RANGE))
            .and_then(|(coords, distance)| {
                let key = ParcelKey {
                    realm,
                    x: coords.x,
                    z: coords.y,
                };
                Some((cache.peek(&key)?, distance))
            });
        let nearest = [ground, water, contour]
            .into_iter()
            .flatten()
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((parcel, distance)) = nearest else {
            continue;
        };
        let hit = HitData::new(id.camera, distance, Some(ray.get_point(distance)), None);
        hits.write(PointerHits::new(
            id.pointer,
            vec![(parcel, hit)],
            camera.order as f32,
        ));
    }
}

/// How far along a ray from `origin` in `direction` it meets the water's surface, from above.
fn water_distance(origin: Vec3, direction: Vec3) -> Option<f32> {
    let height = origin.y - WATER_HEIGHT;
    (height > 0. && direction.y < 0.).then(|| height / -direction.y)
}

/// Observer while in terrain mode: a click on a parcel selects it, or clears the selection if the
/// parcel is off the map, where there is nothing to edit. Not with the biome brush, whose clicks
/// paint any parcel, selected or not.
fn select_parcel(
    click: On<PointerClick>,
    tool: Res<State<TerrainTool>>,
    parcels: Query<&Parcel>,
    realms: Query<(&Realm, &TerrainMap)>,
    maps: Res<Assets<TerrainMapAsset>>,
    mut selection: ResMut<ParcelSelection>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary || *tool.get() == TerrainTool::PaintBiomes {
        return;
    }
    let Ok(parcel) = parcels.get(click.event_target()) else {
        return;
    };
    let Ok((realm, terrain)) = realms.get(parcel.realm) else {
        return;
    };
    let on_map = maps
        .get(&terrain.handle)
        .is_some_and(|map| map.contains_pt(parcel.coords));
    let chosen = ParcelSelection {
        realm: Some(realm.name.clone()),
        parcel: on_map.then_some(parcel.coords),
    };
    if selection.set_if_neq(chosen) {
        commands.queue(SaveSettingsDeferred(SAVE_DELAY));
    }
}

/// The selected parcel in the view realm, and the edits made to it.
#[derive(SystemParam)]
pub(crate) struct SelectedParcelEdits<'w, 's> {
    selection: Res<'w, ParcelSelection>,
    viewpoint: Res<'w, Viewpoint>,
    realms: Query<'w, 's, &'static Realm>,
    edits: TerrainMapEdits<'w, 's>,
}

impl SelectedParcelEdits<'_, '_> {
    /// The selected parcel, if it is in the view realm and on its map.
    pub(crate) fn parcel(&self) -> Option<IVec2> {
        let realm = self.realms.get(self.viewpoint.realm?).ok()?;
        let parcel = self.selection.in_realm(realm)?;
        self.edits.map()?.contains_pt(parcel).then_some(parcel)
    }

    /// The selected parcel's contour and its rotation.
    pub(crate) fn shape(&self) -> Option<ShapeRef> {
        let parcel = self.parcel()?;
        Some(self.edits.map()?.shape_at(parcel))
    }

    /// Gives the selected parcel the contour `id`, keeping its rotation. Choosing the contour it
    /// has already is no edit.
    pub(crate) fn set_contour(&mut self, id: u16) {
        let Some(parcel) = self.parcel() else {
            return;
        };
        self.edits.edit("Set contour", |map| {
            let mut shape = map.shape_at(parcel);
            if shape.shape == id {
                return false;
            }
            shape.shape = id;
            map.set_shape_at(parcel, shape);
            true
        });
    }

    /// Turns the selected parcel's contour by `turns` quarter turns.
    pub(crate) fn rotate(&mut self, turns: u8) {
        let Some(parcel) = self.parcel() else {
            return;
        };
        self.edits.edit("Rotate contour", |map| {
            let mut shape = map.shape_at(parcel);
            shape.rotation = (shape.rotation + turns) % 4;
            map.set_shape_at(parcel, shape);
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_down_meets_the_water_below_it() {
        let origin = Vec3::new(0., 10. + WATER_HEIGHT, 0.);
        let down = Vec3::new(0.6, -0.8, 0.);
        let distance = water_distance(origin, down).unwrap();
        assert!((distance - 12.5).abs() < 1e-4, "{distance}");
    }

    #[test]
    fn a_ray_up_or_from_below_misses_the_water() {
        let above = Vec3::new(0., 5., 0.);
        let below = Vec3::new(0., WATER_HEIGHT - 1., 0.);
        assert_eq!(water_distance(above, Vec3::Y), None);
        assert_eq!(water_distance(below, Vec3::NEG_Y), None);
    }
}
