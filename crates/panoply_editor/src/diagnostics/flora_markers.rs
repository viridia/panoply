//! The BRP method `panoply.flora_markers`, for `plans/ablate.py`: gives every mesh under a
//! parcel's flora, outlines included, `NoCpuCulling` or `NotShadowCaster`, and takes it back from
//! the meshes it gave it to. A plan cannot do this itself: `NoCpuCulling` is not reflected, and a
//! call per mesh would be thousands of calls. Flora spawned after the call is left as it is.

use bevy::{
    camera::visibility::NoCpuCulling,
    light::NotShadowCaster,
    prelude::*,
    remote::{error_codes, BrpError, BrpResult, RemoteMethodHandler, RemoteMethods},
};
use panoply_terrain::ParcelFlora;
use serde::Deserialize;
use serde_json::{json, Value};

/// The method's name over BRP.
pub const METHOD: &str = "panoply.flora_markers";

/// The method's parameters: which marker, and whether to give it or take it back.
#[derive(Deserialize)]
struct Params {
    marker: FloraMarker,
    on: bool,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum FloraMarker {
    NoCpuCulling,
    NotShadowCaster,
}

/// The meshes the method gave each marker to, so that taking it back leaves alone those that
/// had it already.
#[derive(Resource, Default)]
struct FloraMarked {
    no_cpu_culling: Vec<Entity>,
    not_shadow_caster: Vec<Entity>,
}

/// Registers the method, when the game runs with BRP (`src/remote_driver.rs`).
pub(super) fn register(world: &mut World) {
    if !world.contains_resource::<RemoteMethods>() {
        return;
    }
    world.init_resource::<FloraMarked>();
    let method = RemoteMethodHandler::Instant(Box::new(IntoSystem::into_system(flora_markers)))
        .register(world);
    world.resource_mut::<RemoteMethods>().insert(METHOD, method);
}

/// Returns how many meshes it changed.
fn flora_markers(
    In(params): In<Option<Value>>,
    mut commands: Commands,
    mut marked: ResMut<FloraMarked>,
    flora: Query<Entity, With<ParcelFlora>>,
    children: Query<&Children>,
    meshes: Query<(Has<NoCpuCulling>, Has<NotShadowCaster>), With<Mesh3d>>,
) -> BrpResult {
    let params: Params =
        serde_json::from_value(params.unwrap_or_default()).map_err(|e| BrpError {
            code: error_codes::INVALID_PARAMS,
            message: e.to_string(),
            data: None,
        })?;
    let list = match params.marker {
        FloraMarker::NoCpuCulling => &mut marked.no_cpu_culling,
        FloraMarker::NotShadowCaster => &mut marked.not_shadow_caster,
    };
    if !params.on {
        for &entity in list.iter() {
            if let Ok(mut entity) = commands.get_entity(entity) {
                match params.marker {
                    FloraMarker::NoCpuCulling => entity.remove::<NoCpuCulling>(),
                    FloraMarker::NotShadowCaster => entity.remove::<NotShadowCaster>(),
                };
            }
        }
        let count = list.len();
        list.clear();
        return Ok(json!(count));
    }
    for root in &flora {
        for entity in children.iter_descendants(root) {
            let Ok((no_cpu_culling, not_shadow_caster)) = meshes.get(entity) else {
                continue;
            };
            match params.marker {
                FloraMarker::NoCpuCulling if !no_cpu_culling => {
                    commands.entity(entity).insert(NoCpuCulling);
                }
                FloraMarker::NotShadowCaster if !not_shadow_caster => {
                    commands.entity(entity).insert(NotShadowCaster);
                }
                _ => continue,
            }
            list.push(entity);
        }
    }
    Ok(json!(list.len()))
}
