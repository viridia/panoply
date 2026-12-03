//! Particles, as designed in `docs/particles.md`: effects as catalog entries, emitters started by
//! the `ParticleEmitters` aspect and simulated on the CPU, and the draw path that renders them.

use bevy::{
    asset::embedded_asset, camera::visibility::VisibilitySystems, prelude::*,
    transform::TransformSystems,
};
use panoply_exemplar::CatalogEntryAppExt;
use panoply_scenery::CutawaySystems;

mod effect;
mod emitter;
mod render;

pub use effect::{CurveKey, ParticleBlend, ParticleEffect};
pub use emitter::{ParticleEmitter, ParticleEmitterDesc, ParticleEmitters};

pub struct PanoplyParticlesPlugin;

impl Plugin for PanoplyParticlesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "particles.wesl");
        app.register_catalog_entry::<ParticleEffect>()
            .register_type::<ParticleEmitters>()
            .register_type::<ParticleEmitterDesc>()
            .register_type::<Vec<ParticleEmitterDesc>>()
            .add_plugins(render::ParticleRenderPlugin)
            .add_systems(
                Update,
                (emitter::start_emitters, emitter::resolve_effects).chain(),
            )
            .add_systems(
                PostUpdate,
                emitter::hide_with_source
                    .after(CutawaySystems)
                    .before(VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(
                PostUpdate,
                emitter::simulate_emitters
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::CheckVisibility),
            );
    }
}
