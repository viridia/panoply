//! Bevy builds every shadow-mapped directional light's cascades for every active camera, whatever
//! their render layers, then culls every mesh on the light's layers against each camera's
//! cascades on the CPU: a pass over the world's meshes per camera and per sun. Each realm has a
//! sun on its own layer, and a portrait, portal or thumbnail camera sees one layer, so most of
//! those passes are for shadows the render world then leaves out, as it draws a light's shadows
//! only for the views that share its layers. Here a light's cascades are dropped for cameras that
//! do not share them, between building the cascades and culling against them.
//!
//! TODO(X195): remove once Bevy builds cascades only for cameras sharing the light's layers.

use bevy::{
    camera::visibility::RenderLayers,
    light::{Cascades, SimulationLightSystems},
    prelude::*,
};

pub(crate) struct CascadeLayersPlugin;

impl Plugin for CascadeLayersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            drop_unlit_cascades
                .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                .before(SimulationLightSystems::UpdateLightFrusta),
        );
    }
}

fn drop_unlit_cascades(
    cameras: Query<Option<&RenderLayers>, With<Camera>>,
    mut lights: Query<(&mut Cascades, Option<&RenderLayers>), With<DirectionalLight>>,
) {
    let default = RenderLayers::default();
    for (mut cascades, light_layers) in &mut lights {
        let light_layers = light_layers.unwrap_or(&default);
        cascades.cascades.retain(|camera, _| {
            cameras
                .get(*camera)
                .is_ok_and(|layers| layers.unwrap_or(&default).intersects(light_layers))
        });
    }
}
