use bevy::{
    app::HierarchyPropagatePlugin, camera::visibility::VisibilitySystems, prelude::*,
    transform::TransformSystems,
};
use cutaways::{hide_cut_away_scenery, Cutaways};
use floor_surface::{build_floor_materials, FloorMaterials};
use panoply_exemplar::{CatalogEntryAppExt, ScriptComponentAppExt};
use panoply_precinct::{
    KeyedInstances, PrecinctAsset, PrecinctAssetLoader, PrecinctIndex, PrecinctIndexLoader,
};
use panoply_render::OutlineMaterial;
use panoply_saga::{reactive::run_reactions, ReactionPass, SagaHostBuilder};
use precinct_cache::{spawn_precincts, PrecinctIndices};

use self::{
    ambient_sound::play_ambient_sounds,
    animation_aspect::{bind_scenery_animations, drive_scenery_animations},
    floor_mesh::{
        gen_floor_meshes, insert_floor_meshes, rebuild_floor_materials, update_floor_aspects,
    },
    precinct::{mark_precinct_data, read_precinct_data, reset_scenery},
    scenery_colliders::{build_se_colliders, follow_animated_colliders},
    scenery_element::{
        rebuild_changed_se_aspects, spawn_se_model_instances, spawn_se_models, update_se_aspects,
    },
    signal_aspect::{move_signalled_doors, read_signals},
    terrain_fx_map::{
        mark_changed_terrain_effects, rebuild_parcel_terrain_fx, rebuild_terrain_fx_vertex_attrs,
    },
    water_current::update_parcel_currents,
    world_sound::{start_world_sounds, SoundFalloff},
};

mod ambient_sound;
mod animation_aspect;
pub mod cutaways;
mod door_aspect;
mod floor_mesh;
pub mod floor_region;
mod floor_surface;
mod lock_aspect;
mod marker_aspect;
mod model_pick;
mod signal_aspect;

mod writing_aspect;

pub use door_aspect::{Door, DoorState};
pub use floor_surface::{FloorMaterial, FloorSurface};
pub use lock_aspect::{Lock, LockState};
pub use marker_aspect::{MarkerArea, MarkerAreaShape, MarkerPath, MarkerPin};
pub use model_pick::{nearer, MeshPicked, ModelPick};
pub use signal_aspect::{SignalBinding, SignalInput, SignalInputState};
pub use writing_aspect::{add_read_command, ReadWriting, Writing};
mod pending;
pub mod precinct;
mod precinct_cache;
mod rle;
mod scenery_aspect;
mod scenery_colliders;
pub mod scenery_element;
mod simulation;
mod terrain_effect;
mod terrain_fx_map;

pub use terrain_effect::TerrainEffect;
pub use terrain_fx_map::{
    fill_terrain_effect, terrain_effect_cells, RebuildTerrainFxVertexAttrs, TerrainFxMap,
};
mod wall_aspect;
pub use wall_aspect::WallSize;
mod water_current;
mod world_sound;

pub use ambient_sound::AmbientSound;
pub use animation_aspect::AnimationsAtRest;
pub use panoply_core::metrics::{PRECINCT_SIZE, PRECINCT_SIZE_F};
use panoply_core::EvictionSystems;
pub use pending::{PrecinctStatus, SceneryPending};
pub use precinct_cache::PrecinctCache;
pub use scenery_aspect::{mark_floor, SceneryColliders, SceneryMarks, SceneryModel, SAME_FLOOR};
pub use scenery_colliders::{ColliderDesc, ColliderShape, ColliderType};
pub use simulation::SimulatedPrecinct;
pub use water_current::WaterCurrent;
pub use world_sound::WorldSound;

pub const FLOOR_THICKNESS: f32 = 0.2; // Thickness of floors
pub const PHYSICS_FLOOR_THICKNESS: f32 = 0.1; // Thickness of floor colliders
pub const TIER_OFFSET: f32 = 0.02; // Tiers are slightly higher than the terrain.

#[derive(Resource, Default)]
pub struct FloorOutline(pub Handle<OutlineMaterial>);

/// Hides what the [`cutaways::Cutaways`] hold, in `PostUpdate` once transforms are propagated and
/// before visibility is. What writes the cutaways from world positions runs before it.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct CutawaySystems;

pub struct PanoplySceneryPlugin;

impl Plugin for PanoplySceneryPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(PrecinctCache::new())
            .init_asset_loader::<PrecinctAssetLoader>()
            .init_asset::<PrecinctAsset>()
            .init_asset_loader::<PrecinctIndexLoader>()
            .init_asset::<PrecinctIndex>()
            .init_resource::<PrecinctIndices>()
            .init_resource::<KeyedInstances>()
            .register_catalog_entry::<FloorSurface>()
            .register_catalog_entry::<TerrainEffect>()
            .init_resource::<FloorMaterials>()
            .init_resource::<FloorOutline>()
            .register_script_component::<Lock, LockState>("lock")
            .register_writable_script_component::<Door, DoorState>("door")
            .register_script_component::<SignalInput, SignalInputState>("signal_input")
            // Before the reactions, so a door's animation follows its switch in the same frame.
            .add_systems(
                ReactionPass,
                (read_signals, move_signalled_doors)
                    .chain()
                    .before(run_reactions),
            )
            .add_observer(bind_scenery_animations)
            // Chained, so that a sound with no delay of its own starts in the frame its clips do.
            .add_systems(
                Update,
                (drive_scenery_animations, start_world_sounds).chain(),
            )
            .init_resource::<SoundFalloff>()
            // Once scenery spawned this frame has its place in the world, and not in `PostUpdate`,
            // where Bevy starts the sounds that have loaded, and panics on one despawned beside it.
            .add_systems(Last, play_ambient_sounds)
            // Once scenery spawned this frame has its place in the world.
            .add_systems(Last, update_parcel_currents)
            .init_resource::<Cutaways>()
            .add_plugins(HierarchyPropagatePlugin::<MeshPicked>::new(PostUpdate))
            .configure_sets(
                PostUpdate,
                CutawaySystems
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(PostUpdate, hide_cut_away_scenery.in_set(CutawaySystems))
            .add_systems(
                PostUpdate,
                follow_animated_colliders.after(TransformSystems::Propagate),
            )
            .add_systems(Startup, init_outline)
            .add_observer(reset_scenery)
            .add_systems(
                Update,
                (
                    spawn_precincts.in_set(EvictionSystems),
                    simulation::mark_simulated_precincts.after(spawn_precincts),
                    mark_precinct_data,
                    read_precinct_data.after(mark_precinct_data),
                    // Floor processing
                    update_floor_aspects.after(read_precinct_data),
                    gen_floor_meshes.after(update_floor_aspects),
                    // Wall and fixture processing
                    rebuild_changed_se_aspects,
                    update_se_aspects
                        .after(read_precinct_data)
                        .after(rebuild_changed_se_aspects),
                    spawn_se_models.after(update_se_aspects),
                    build_se_colliders.after(update_se_aspects),
                    // TerrainFx processing
                    mark_changed_terrain_effects,
                    rebuild_terrain_fx_vertex_attrs
                        .after(read_precinct_data)
                        .after(mark_changed_terrain_effects),
                    rebuild_parcel_terrain_fx
                        .after(rebuild_terrain_fx_vertex_attrs)
                        .after(spawn_precincts),
                    // These poll resource handles so won't run in the same frame anyway
                    insert_floor_meshes,
                    build_floor_materials,
                    rebuild_floor_materials.after(build_floor_materials),
                    spawn_se_model_instances,
                    scenery_element::vary_moved_models.after(read_precinct_data),
                ),
            );
        add_read_command(
            &mut app
                .world_mut()
                .get_resource_mut::<SagaHostBuilder>()
                .expect("PanoplySceneryPlugin builds after SagaPlugin")
                .0,
        );
    }
}

fn init_outline(
    mut materials: ResMut<Assets<OutlineMaterial>>,
    mut floor_outline: ResMut<FloorOutline>,
) {
    floor_outline.0 = materials.add(OutlineMaterial {
        width: 0.015,
        ..default()
    });
}

#[cfg(test)]
mod tests {
    use std::{any::TypeId, collections::BTreeMap};

    use panoply_core::HexColor;
    use panoply_exemplar::TextureFile;

    use super::{
        scenery_aspect::{ModelComponent, SceneryModels},
        *,
    };

    /// Bevy registers each type deriving `Reflect` in a new app, and the types of its fields, which
    /// is how the aspects and the generic types the property editor makes values of come to be
    /// registered.
    #[test]
    fn a_new_app_has_aspects_and_their_field_types() {
        let app = App::new();
        let registry = app.world().resource::<AppTypeRegistry>().read();
        for (id, name) in [
            (TypeId::of::<SceneryModels>(), "SceneryModels"),
            (TypeId::of::<Vec<ModelComponent>>(), "Vec<ModelComponent>"),
            (TypeId::of::<Vec<ColliderDesc>>(), "Vec<ColliderDesc>"),
            (TypeId::of::<Vec<Vec3>>(), "Vec<Vec3>"),
            (TypeId::of::<Vec<String>>(), "Vec<String>"),
            (TypeId::of::<Option<Vec3>>(), "Option<Vec3>"),
            (TypeId::of::<Option<HexColor>>(), "Option<HexColor>"),
            (TypeId::of::<Option<TextureFile>>(), "Option<TextureFile>"),
            (
                TypeId::of::<BTreeMap<String, Vec<Vec3>>>(),
                "BTreeMap<String, Vec<Vec3>>",
            ),
        ] {
            assert!(registry.contains(id), "{name} is not registered");
        }
    }
}
