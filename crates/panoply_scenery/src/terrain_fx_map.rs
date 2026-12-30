use bevy::prelude::*;
use panoply_core::Realm;
use panoply_precinct::PrecinctAsset;
use panoply_terrain::{
    Parcel, ParcelCache, ParcelFloraChanged, ParcelTerrainFx, RebuildParcelGroundMesh,
    RebuildParcelTerrainFx, TerrainFxVertexAttr, PARCEL_SIZE, PARCEL_TERRAIN_FX_AREA,
    PARCEL_TERRAIN_FX_STRIDE,
};

use super::{
    precinct::{Precinct, PrecinctKey},
    precinct_cache::PrecinctCache,
    rle::{rle_decode, rle_encode},
    terrain_effect::TerrainEffect,
    PRECINCT_SIZE,
};

/// TerrainFx maps have an extra "skirt" of 1 meter around each edge of the precinct.
pub const TERRAIN_FX_MAP_SIZE: usize = (PRECINCT_SIZE + 2) as usize;

/// TerrainFxMap is a packed array of terrain effects. Terrain effects modify the terrain
/// parcels, but are stored with the precinct. This reduces the amount of visual repetition,
/// since parcels are often repeated across the map, and allows for more efficient storage
/// and loading.
#[derive(Component)]
pub struct TerrainFxMap {
    /// The precinct's table of effects; the map's value `n` is the `n - 1`th, 0 none.
    pub(crate) effects: Vec<Handle<TerrainEffect>>,
    pub(crate) map: [u16; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE],
    pub(crate) map_vertex_attr: [TerrainFxVertexAttr; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE],
}

impl TerrainFxMap {
    pub fn new() -> Self {
        Self {
            effects: Vec::new(),
            map: [0; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE],
            map_vertex_attr: [TerrainFxVertexAttr::default();
                TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE],
        }
    }

    /// The effect on the 1 m cell whose corner is at `x`, `z` in the precinct, from -1 to
    /// [`PRECINCT_SIZE`] (the skirt included); none outside that.
    pub fn effect_at(&self, x: i32, z: i32) -> TerrainFxVertexAttr {
        let range = -1..=PRECINCT_SIZE;
        if !(range.contains(&x) && range.contains(&z)) {
            return TerrainFxVertexAttr::default();
        }
        self.map_vertex_attr[(x + 1) as usize + (z + 1) as usize * TERRAIN_FX_MAP_SIZE]
    }
}

impl Default for TerrainFxMap {
    fn default() -> Self {
        Self::new()
    }
}

/// Puts the effect at the catalog path `effect`, or none, on the 1 m cells `cells`, in the world's
/// coordinates, `max` excluded, as far as the map of `asset`, the precinct at `coords`, holds them.
/// The map's skirt repeats its neighbors' cells, so an edit is made to every precinct around it.
/// Returns whether anything changed.
pub fn fill_terrain_effect(
    asset: &mut PrecinctAsset,
    coords: IVec2,
    cells: IRect,
    effect: Option<&str>,
) -> bool {
    let mut map = [0; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE];
    if let Some(encoded) = &asset.terrain_fx {
        if let Err(err) = rle_decode(encoded, &mut map) {
            error!("Precinct {coords:?}: bad terrain effects, not edited: {err:?}");
            return false;
        }
    }
    let types = &mut asset.terrain_fx_types;
    let index = effect.map(|effect| {
        types
            .iter()
            .position(|found| found == effect)
            .unwrap_or(types.len())
    });
    let value = index.map_or(0, |index| index as u16 + 1);

    let first = coords * PRECINCT_SIZE - 1;
    let min = (cells.min - first).max(IVec2::ZERO);
    let max = (cells.max - first).min(IVec2::splat(TERRAIN_FX_MAP_SIZE as i32));
    let mut changed = false;
    for z in min.y..max.y {
        for x in min.x..max.x {
            let cell = &mut map[x as usize + z as usize * TERRAIN_FX_MAP_SIZE];
            changed |= *cell != value;
            *cell = value;
        }
    }
    if !changed {
        return false;
    }
    if map.iter().all(|&value| value == 0) {
        types.clear();
        asset.terrain_fx = None;
        return true;
    }
    if let Some(effect) = effect.filter(|_| index == Some(types.len())) {
        types.push(effect.to_string());
    }
    asset.terrain_fx = Some(rle_encode(&map));
    true
}

/// The 1 m cells of `asset` with a terrain effect, by their corners in the precinct, each with its
/// effect's index in `terrain_fx_types`. The map's skirt, its neighbors' cells, is left out. Empty
/// if the map cannot be read, which its precinct reports as it loads.
pub fn terrain_effect_cells(asset: &PrecinctAsset) -> Vec<(IVec2, usize)> {
    let mut map = [0; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE];
    let decoded = asset
        .terrain_fx
        .as_ref()
        .is_some_and(|encoded| rle_decode(encoded, &mut map).is_ok());
    if !decoded {
        return Vec::new();
    }
    (0..PRECINCT_SIZE)
        .flat_map(|z| (0..PRECINCT_SIZE).map(move |x| IVec2::new(x, z)))
        .filter_map(|cell| {
            let at = cell + 1;
            let value = map[at.x as usize + at.y as usize * TERRAIN_FX_MAP_SIZE];
            Some((cell, (value as usize).checked_sub(1)?))
        })
        .collect()
}

#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct RebuildTerrainFxVertexAttrs;

/// Marks for rebuilding each precinct whose table holds a terrain effect that changed, as an edit
/// in the property editor or a reload changes it (D92).
pub fn mark_changed_terrain_effects(
    mut events: MessageReader<AssetEvent<TerrainEffect>>,
    maps: Query<(Entity, &TerrainFxMap)>,
    mut commands: Commands,
) {
    for event in events.read() {
        let AssetEvent::Modified { id } = *event else {
            continue;
        };
        for (entity, map) in &maps {
            if map.effects.iter().any(|effect| effect.id() == id) {
                commands.entity(entity).insert(RebuildTerrainFxVertexAttrs);
            }
        }
    }
}

pub fn rebuild_terrain_fx_vertex_attrs(
    mut commands: Commands,
    mut query: Query<(Entity, &Precinct, &mut TerrainFxMap), With<RebuildTerrainFxVertexAttrs>>,
    parcel_cache: Res<ParcelCache>,
    effects: Res<Assets<TerrainEffect>>,
    server: Res<AssetServer>,
) {
    for (entity, precinct, mut terrain_fx) in query.iter_mut() {
        // Wait for the effects; one that failed to load becomes "no effect".
        let any_loading = terrain_fx.effects.iter().any(|s| {
            let state = server.load_state(s);
            !state.is_loaded() && !state.is_failed()
        });
        if any_loading {
            continue;
        }

        let fx_table: Vec<TerrainFxVertexAttr> = terrain_fx
            .effects
            .iter()
            .map(|effect| {
                effects
                    .get(effect)
                    .map(TerrainEffect::vertex_attr)
                    .unwrap_or_default()
            })
            .collect();

        let mut map_vertex_attr: [TerrainFxVertexAttr; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE] =
            [TerrainFxVertexAttr::default(); TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE];
        for (index, id) in terrain_fx.map.iter().enumerate() {
            if *id > 0 {
                map_vertex_attr[index] = fx_table[*id as usize - 1];
            }
        }
        terrain_fx.map_vertex_attr = map_vertex_attr;

        commands
            .entity(entity)
            .remove::<RebuildTerrainFxVertexAttrs>();

        let rect = IRect::new(
            precinct.coords.x * PRECINCT_SIZE / PARCEL_SIZE,
            precinct.coords.y * PRECINCT_SIZE / PARCEL_SIZE,
            (precinct.coords.x + 1) * PRECINCT_SIZE / PARCEL_SIZE,
            (precinct.coords.y + 1) * PRECINCT_SIZE / PARCEL_SIZE,
        );
        for parcel in parcel_cache.query(precinct.realm, rect) {
            commands.entity(parcel).insert(RebuildParcelTerrainFx);
        }
    }
}

/// Copies each marked parcel's terrain effects out of its precinct's map, then lets the parcel
/// build its ground and flora. A parcel waits while its precinct is still loading, so ground is
/// never built without its roads and holes (D11); it goes ahead without effects if it lies
/// outside the realm's precincts or its precinct failed to load (most have no file).
pub fn rebuild_parcel_terrain_fx(
    mut commands: Commands,
    mut q_parcels: Query<(Entity, &mut Parcel), With<RebuildParcelTerrainFx>>,
    q_precincts: Query<(
        &Precinct,
        Option<&TerrainFxMap>,
        Has<RebuildTerrainFxVertexAttrs>,
    )>,
    q_realms: Query<&Realm>,
    mut precinct_cache: ResMut<PrecinctCache>,
    server: Res<AssetServer>,
) {
    for (entity, mut parcel) in q_parcels.iter_mut() {
        let mut terrain_fx: [TerrainFxVertexAttr; PARCEL_TERRAIN_FX_AREA] =
            [TerrainFxVertexAttr::default(); PARCEL_TERRAIN_FX_AREA];
        let precinct_key = PrecinctKey {
            realm: parcel.realm,
            x: (parcel.coords.x * PARCEL_SIZE).div_euclid(PRECINCT_SIZE),
            z: (parcel.coords.y * PARCEL_SIZE).div_euclid(PRECINCT_SIZE),
        };
        let precinct = precinct_cache
            .get(&precinct_key)
            .and_then(|precinct_entity| q_precincts.get(precinct_entity).ok());
        let terrain_fx_map = match precinct {
            Some((precinct, Some(terrain_fx_map), false)) => Some((precinct, terrain_fx_map)),
            Some((precinct, ..))
                if precinct
                    .asset
                    .as_ref()
                    .is_some_and(|asset| !server.load_state(asset).is_failed()) =>
            {
                // Still loading, or its effects are being rebuilt.
                continue;
            }
            Some(_) => None,
            None => {
                // As in `spawn_precincts`, the bounds' max is exclusive.
                let in_bounds = q_realms.get(parcel.realm).is_ok_and(|realm| {
                    let bounds = realm.precinct_bounds;
                    (bounds.min.x..bounds.max.x).contains(&precinct_key.x)
                        && (bounds.min.y..bounds.max.y).contains(&precinct_key.z)
                });
                if in_bounds {
                    // `spawn_precincts` has not spawned it yet.
                    continue;
                }
                None
            }
        };
        let Some((precinct, terrain_fx_map)) = terrain_fx_map else {
            parcel.terrain_fx = ParcelTerrainFx(terrain_fx);
            commands
                .entity(entity)
                .insert((RebuildParcelGroundMesh, ParcelFloraChanged))
                .remove::<RebuildParcelTerrainFx>();
            continue;
        };
        let x_offset = parcel.coords.x * PARCEL_SIZE - precinct.coords.x * PRECINCT_SIZE;
        let z_offset = parcel.coords.y * PARCEL_SIZE - precinct.coords.y * PRECINCT_SIZE;
        assert!((0..PRECINCT_SIZE).contains(&x_offset));
        assert!((0..PRECINCT_SIZE).contains(&z_offset));
        for z in 0..PARCEL_TERRAIN_FX_STRIDE {
            for x in 0..PARCEL_TERRAIN_FX_STRIDE {
                let fx_x = x + x_offset as usize;
                let fx_z = z + z_offset as usize;
                let fx_index = fx_x + fx_z * TERRAIN_FX_MAP_SIZE;
                terrain_fx[x + z * PARCEL_TERRAIN_FX_STRIDE] =
                    terrain_fx_map.map_vertex_attr[fx_index];
            }
        }
        parcel.terrain_fx = ParcelTerrainFx(terrain_fx);
        commands
            .entity(entity)
            .insert((RebuildParcelGroundMesh, ParcelFloraChanged))
            .remove::<RebuildParcelTerrainFx>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROAD: &str = "effects#Road";
    const HOLE: &str = "effects#Hole";

    /// The effect on the cell `x`, `z` of the world in the map of `asset`, at `coords`.
    fn effect_on(asset: &PrecinctAsset, coords: IVec2, x: i32, z: i32) -> Option<&str> {
        let mut map = [0; TERRAIN_FX_MAP_SIZE * TERRAIN_FX_MAP_SIZE];
        rle_decode(asset.terrain_fx.as_ref()?, &mut map).unwrap();
        let cell = IVec2::new(x, z) - coords * PRECINCT_SIZE + 1;
        let value = map[cell.x as usize + cell.y as usize * TERRAIN_FX_MAP_SIZE];
        Some(asset.terrain_fx_types[(value as usize).checked_sub(1)?].as_str())
    }

    #[test]
    fn an_effect_fills_its_cells_and_is_erased() {
        let coords = IVec2::new(-1, 2);
        let mut asset = PrecinctAsset::default();
        let cells = IRect::new(-10, 130, -7, 132);
        assert!(fill_terrain_effect(&mut asset, coords, cells, Some(ROAD)));
        assert!(!fill_terrain_effect(&mut asset, coords, cells, Some(ROAD)));
        assert_eq!(effect_on(&asset, coords, -10, 130), Some(ROAD));
        assert_eq!(effect_on(&asset, coords, -8, 131), Some(ROAD));
        assert_eq!(effect_on(&asset, coords, -7, 131), None);
        assert_eq!(effect_on(&asset, coords, -8, 132), None);
        let filled = [(54, 2), (55, 2), (56, 2), (54, 3), (55, 3), (56, 3)];
        assert_eq!(
            terrain_effect_cells(&asset),
            filled.map(|(x, z)| (IVec2::new(x, z), 0))
        );

        let one = IRect::new(-9, 130, -8, 131);
        assert!(fill_terrain_effect(&mut asset, coords, one, Some(HOLE)));
        assert_eq!(effect_on(&asset, coords, -9, 130), Some(HOLE));
        assert_eq!(effect_on(&asset, coords, -10, 130), Some(ROAD));

        assert!(fill_terrain_effect(&mut asset, coords, cells, None));
        assert_eq!(asset.terrain_fx, None);
        assert!(asset.terrain_fx_types.is_empty());
    }

    /// A cell at a precinct's corner is in the maps of the three others that meet there.
    #[test]
    fn a_cell_at_the_edge_is_in_the_neighbors_skirts() {
        let corner = IRect::new(63, 63, 64, 64);
        for coords in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
            let mut asset = PrecinctAsset::default();
            assert!(fill_terrain_effect(&mut asset, coords, corner, Some(ROAD)));
            assert_eq!(effect_on(&asset, coords, 63, 63), Some(ROAD));
            assert_eq!(effect_on(&asset, coords, 64, 64), None);
        }
        let mut beyond = PrecinctAsset::default();
        let coords = IVec2::new(2, 0);
        assert!(!fill_terrain_effect(
            &mut beyond,
            coords,
            corner,
            Some(ROAD)
        ));
        assert!(beyond.terrain_fx_types.is_empty());
    }
}
