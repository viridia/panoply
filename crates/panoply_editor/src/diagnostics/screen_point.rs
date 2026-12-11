//! The BRP method `panoply.screen_point`, for test plans: where a point in the world shows in the
//! window, in logical pixels, as the primary camera sees it, so that a plan points at an actor or
//! a container directly rather than scanning the view for it.

use bevy::{
    prelude::*,
    remote::{error_codes, BrpError, BrpResult, RemoteMethodHandler, RemoteMethods},
};
use panoply_core::PrimaryCamera;
use serde::Deserialize;
use serde_json::{json, Value};

/// The method's name over BRP.
pub const METHOD: &str = "panoply.screen_point";

/// The method's parameters: the point, in meters.
#[derive(Deserialize)]
struct Params {
    point: Vec3,
}

/// Registers the method, when the game runs with BRP (`src/remote_driver.rs`).
pub(super) fn register(world: &mut World) {
    if !world.contains_resource::<RemoteMethods>() {
        return;
    }
    let method = RemoteMethodHandler::Instant(Box::new(IntoSystem::into_system(screen_point)))
        .register(world);
    world.resource_mut::<RemoteMethods>().insert(METHOD, method);
}

fn screen_point(
    In(params): In<Option<Value>>,
    cameras: Query<(&Camera, &GlobalTransform), With<PrimaryCamera>>,
) -> BrpResult {
    let error = |code, message: String| BrpError {
        code,
        message,
        data: None,
    };
    let params: Params = serde_json::from_value(params.unwrap_or_default())
        .map_err(|e| error(error_codes::INVALID_PARAMS, e.to_string()))?;
    let (camera, transform) = cameras
        .single()
        .map_err(|e| error(error_codes::INTERNAL_ERROR, e.to_string()))?;
    let at = camera
        .world_to_viewport(transform, params.point)
        .map_err(|e| error(error_codes::INTERNAL_ERROR, format!("{e:?}")))?;
    Ok(json!([at.x, at.y]))
}
