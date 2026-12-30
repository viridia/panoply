use bevy::{
    ecs::system::SystemParam, platform::collections::HashMap, prelude::*,
    world_serialization::WorldAssetRoot,
};

use crate::{
    far_parcels::ComputeFarMeshTask,
    flora::{ComputeFloraTask, FloraInstance},
    terrain_map::TerrainMap,
    water_mesh::ComputeWaterMeshTask,
    BiomesHandle, ComputeGroundMeshTask, Parcel, ParcelCache, ParcelFloraChanged, ParcelKey,
    ParcelThumbnail, ParcelWaterChanged, RebuildParcelGroundMesh, RebuildParcelTerrainFx,
    TerrainContoursHandle, PARCEL_SIZE_F,
};

/// Parcels whose ground, water or flora is not yet built, and flora scenes waiting for their frame
/// budget, the world's and contour thumbnails' alike.
#[derive(SystemParam)]
pub struct ParcelsPending<'w, 's> {
    fx: Query<'w, 's, Entity, (With<Parcel>, With<RebuildParcelTerrainFx>)>,
    ground: Query<
        'w,
        's,
        Entity,
        (
            With<Parcel>,
            Or<(With<RebuildParcelGroundMesh>, With<ComputeGroundMeshTask>)>,
        ),
    >,
    water: Query<
        'w,
        's,
        Entity,
        (
            With<Parcel>,
            Or<(With<ParcelWaterChanged>, With<ComputeWaterMeshTask>)>,
        ),
    >,
    flora: Query<
        'w,
        's,
        Entity,
        (
            With<Parcel>,
            Or<(With<ParcelFloraChanged>, With<ComputeFloraTask>)>,
        ),
    >,
    /// Each flora instance's parent is the parcel's flora entity, a child of the parcel.
    flora_scenes: Query<'w, 's, &'static ChildOf, (With<FloraInstance>, Without<WorldAssetRoot>)>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl ParcelsPending<'_, '_> {
    /// The parcel that owns a flora scene still to spawn.
    fn scene_parcel(&self, child_of: &ChildOf) -> Option<Entity> {
        self.parents
            .get(child_of.parent())
            .ok()
            .map(ChildOf::parent)
    }

    /// Whether a parcel's ground and water show, if only as they were before an edit.
    pub(crate) fn ground_drawn(&self, entity: Entity, parcel: &Parcel) -> bool {
        let drawn = |mesh: Option<Entity>, pending: bool| mesh.is_some() || !pending;
        drawn(parcel.ground_entity, self.ground.contains(entity))
            && drawn(parcel.water_entity, self.water.contains(entity))
    }

    /// Whether `parcel` is fully built: its ground, water and flora, and every flora scene.
    pub fn built(&self, parcel: Entity) -> bool {
        !(self.fx.contains(parcel)
            || self.ground.contains(parcel)
            || self.water.contains(parcel)
            || self.flora.contains(parcel)
            || self
                .flora_scenes
                .iter()
                .any(|child_of| self.scene_parcel(child_of) == Some(parcel)))
    }
}

/// Terrain work still to do in the world: assets loading, parcels whose ground, water or flora is
/// not yet built, flora scenes waiting for their frame budget, and far parcels. Contour thumbnails' parcels,
/// which are not part of the world, are left out. For readiness checks, such as the editor's
/// `ViewReady` and actors' footprints, and the readiness survey.
#[derive(SystemParam)]
pub struct TerrainPending<'w, 's> {
    server: Res<'w, AssetServer>,
    contours: Res<'w, TerrainContoursHandle>,
    biomes: Res<'w, BiomesHandle>,
    maps: Query<'w, 's, &'static TerrainMap>,
    parcels:
        Query<'w, 's, (Entity, &'static Parcel, &'static Visibility), Without<ParcelThumbnail>>,
    pending: ParcelsPending<'w, 's>,
    far: Query<'w, 's, (), With<ComputeFarMeshTask>>,
    cache: Res<'w, ParcelCache>,
}

/// One parcel's state, for the readiness survey.
pub struct ParcelStatus {
    pub realm: Entity,
    pub coords: IVec2,
    /// Not hidden by the show set (D20).
    pub shown: bool,
    /// What is still to do, in pipeline order: `fx`, `ground`, `water`, `flora`, and
    /// `flora-scenes:<count>`.
    pub pending: Vec<String>,
}

impl TerrainPending<'_, '_> {
    /// Names the first kind of work still pending, or `None` when there is none.
    pub fn waiting_on(&self) -> Option<&'static str> {
        let pending = &self.pending;
        let in_world = |parcel: Entity| self.parcels.contains(parcel);
        if self.assets_loading() {
            Some("terrain assets")
        } else if pending.fx.iter().any(in_world)
            || pending.ground.iter().any(in_world)
            || pending.water.iter().any(in_world)
            || pending.flora.iter().any(in_world)
        {
            Some("parcels")
        } else if pending
            .flora_scenes
            .iter()
            .any(|child_of| pending.scene_parcel(child_of).is_some_and(in_world))
        {
            Some("flora scenes")
        } else if !self.far.is_empty() {
            Some("far parcels")
        } else {
            None
        }
    }

    /// Names what keeps the colliders under `area` (world x and z, in meters) in `realm` from being
    /// built: a parcel there not loaded, since the parcel cache evicts parcels with their colliders,
    /// or one whose ground or flora, whose trunks and canopy are colliders, is still being built.
    /// `None` when they all are, for physics on that ground, such as an actor's footprint.
    pub fn area_waiting(&self, realm: Entity, area: Rect) -> Option<&'static str> {
        if self.assets_loading() {
            return Some("terrain assets");
        }
        let min = (area.min / PARCEL_SIZE_F).floor().as_ivec2();
        let max = (area.max / PARCEL_SIZE_F).floor().as_ivec2();
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                let Some(parcel) = self.cache.peek(&ParcelKey { realm, x, z }) else {
                    return Some("parcels not loaded");
                };
                if self.pending.ground.contains(parcel) || self.pending.flora.contains(parcel) {
                    return Some("parcels");
                }
            }
        }
        None
    }

    /// Whether the contours, biomes or a realm's terrain map are still loading.
    pub fn assets_loading(&self) -> bool {
        self.server.load_state(&self.contours.0).is_loading()
            || self.server.load_state(&self.biomes.0).is_loading()
            || self
                .maps
                .iter()
                .any(|map| self.server.load_state(&map.handle).is_loading())
    }

    /// Every loaded parcel and what it still waits on.
    pub fn survey(&self) -> Vec<ParcelStatus> {
        let pending = &self.pending;
        let mut scenes = HashMap::<Entity, usize>::new();
        for child_of in &pending.flora_scenes {
            if let Some(parcel) = pending.scene_parcel(child_of) {
                *scenes.entry(parcel).or_default() += 1;
            }
        }
        self.parcels
            .iter()
            .map(|(entity, parcel, visibility)| {
                let mut pending: Vec<String> = [
                    ("fx", pending.fx.contains(entity)),
                    ("ground", pending.ground.contains(entity)),
                    ("water", pending.water.contains(entity)),
                    ("flora", pending.flora.contains(entity)),
                ]
                .into_iter()
                .filter(|(_, pending)| *pending)
                .map(|(code, _)| code.to_string())
                .collect();
                if let Some(count) = scenes.get(&entity) {
                    pending.push(format!("flora-scenes:{count}"));
                }
                ParcelStatus {
                    realm: parcel.realm,
                    coords: parcel.coords,
                    shown: *visibility != Visibility::Hidden,
                    pending,
                }
            })
            .collect()
    }
}
