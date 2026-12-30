use crate::{
    cleanup_parcel_physics,
    far_parcels::{create_far_material, insert_far_meshes, place_far_parcels, FarParcels},
    flora::{gen_flora, insert_flora, spawn_flora_model_instances},
    gen_ground_meshes,
    ground_material::{GroundMaterial, GroundMaterialCache},
    insert_ground_meshes, spawn_parcels,
    terrain_map::{add_terrain_map, sync_realm_bounds, TerrainMapAsset, TerrainMapLoader},
    water_material::{create_water_material, sync_water_surface, WaterMaterialResource},
    water_mesh::{gen_water_meshes, insert_water_meshes},
    BiomesAsset, BiomesHandle, BiomesLoader, ParcelCache, TerrainContoursHandle,
    TerrainContoursTableAsset, TerrainContoursTableLoader, WaterMaterial,
};
use bevy::{asset::embedded_asset, prelude::*};
use panoply_core::EvictionSystems;

pub struct PanoplyTerrainPlugin;

impl Plugin for PanoplyTerrainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/ground.wesl");
        embedded_asset!(app, "shaders/water.wesl");

        app.init_resource::<ParcelCache>()
            .init_resource::<FarParcels>()
            .register_asset_loader(TerrainContoursTableLoader)
            .register_asset_loader(TerrainMapLoader)
            .register_asset_loader(BiomesLoader)
            .init_asset::<TerrainContoursTableAsset>()
            .init_asset::<TerrainMapAsset>()
            .init_asset::<BiomesAsset>()
            .init_resource::<BiomesHandle>()
            .init_resource::<TerrainContoursHandle>()
            .init_resource::<GroundMaterialCache>()
            .init_resource::<WaterMaterialResource>()
            .init_resource::<crate::HemisphereLight>()
            .init_resource::<crate::WaterSurface>()
            .add_plugins((
                MaterialPlugin::<GroundMaterial>::default(),
                MaterialPlugin::<WaterMaterial>::default(),
            ))
            .add_observer(add_terrain_map)
            .add_systems(
                Startup,
                (
                    create_water_material,
                    create_far_material,
                    cleanup_parcel_physics,
                ),
            )
            .add_systems(
                PostUpdate,
                (crate::hemisphere::sync_hemisphere_light, sync_water_surface),
            )
            .add_systems(
                Update,
                (
                    sync_realm_bounds.before(spawn_parcels),
                    spawn_parcels.in_set(EvictionSystems),
                    gen_ground_meshes.after(spawn_parcels),
                    gen_water_meshes.after(spawn_parcels),
                    gen_flora.after(spawn_parcels),
                    (insert_ground_meshes, insert_water_meshes, insert_flora)
                        .before(EvictionSystems),
                    spawn_flora_model_instances,
                    place_far_parcels.after(spawn_parcels),
                    insert_far_meshes,
                ),
            );
    }
}
