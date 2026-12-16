//! Particle effects, catalog entries (`*.particles.json`, D90): how an emitter's particles are
//! spawned, move and look over their age.

use bevy::{
    annotations::{DisplayName, Step},
    prelude::*,
};
use panoply_core::HexColor;
use panoply_exemplar::{CatalogEntry, TextureFile};
use serde::{Deserialize, Serialize};

/// A particle effect: textured billboards spawned at a steady rate from a disc, rising and
/// spreading, their size, colour and alpha curves over their age, blended or added.
#[derive(Asset, Reflect, Clone, Debug)]
#[reflect(Default, @DisplayName("Particle effect"))]
pub struct ParticleEffect {
    /// The particles' texture.
    #[reflect(@DisplayName("Texture"))]
    pub texture: TextureFile,
    /// The most particles alive at once; spawning waits while there are this many.
    #[reflect(@DisplayName("Max particles"))]
    pub max_particles: u32,
    /// A particle's lifetime in seconds; without one, the time of the alpha curve's last key.
    #[reflect(@Step(0.1), @DisplayName("Max age"))]
    pub max_age: Option<f32>,
    /// Particles spawned a second.
    #[reflect(@Step(0.1), @DisplayName("Rate"))]
    pub rate: f32,
    /// Seconds simulated at once when an emitter starts, so that an effect already under way, as
    /// a campfire's smoke, is seen in full rather than starting up.
    #[reflect(@Step(0.5), @DisplayName("Preroll"))]
    pub preroll: f32,
    /// The radius of the disc particles spawn on, level in the emitter's space.
    #[reflect(@Step(0.1), @DisplayName("Emitter radius"))]
    pub emitter_radius: f32,
    /// A particle's starting speed up the emitter's y axis, in meters a second.
    #[reflect(@Step(0.1), @DisplayName("Speed"))]
    pub speed: f32,
    /// A particle's starting speed outward from the disc's centre, in meters a second at its rim,
    /// in proportion to its distance from the centre. Applies even when the radius is 0, as if
    /// the disc were a unit one, so speed and divergence together make a cone.
    #[reflect(@Step(0.01), @DisplayName("Divergence"))]
    pub divergence: f32,
    /// A particle's half-width in meters, over its age in seconds.
    #[reflect(@DisplayName("Size"))]
    pub size: Vec<CurveKey<f32>>,
    /// A particle's colour, over its age; white without keys.
    #[reflect(@DisplayName("Color"))]
    pub color: Vec<CurveKey<HexColor>>,
    /// A particle's opacity, over its age; opaque without keys.
    #[reflect(@DisplayName("Alpha"))]
    pub alpha: Vec<CurveKey<f32>>,
    /// A particle's spin in radians a second.
    #[reflect(@Step(0.1), @DisplayName("Rotation speed"))]
    pub rotation_speed: f32,
    /// How far each particle's spin varies either way from `rotation_speed`, at random.
    #[reflect(@Step(0.1), @DisplayName("Rotation speed variance"))]
    pub rotation_speed_variance: f32,
    /// How the particles combine with what is behind them.
    #[reflect(@DisplayName("Blend"))]
    pub blend: ParticleBlend,
}

/// How an effect's particles combine with what is behind them.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleBlend {
    /// Over the scene by their alpha, as smoke hides what is behind it.
    #[default]
    Alpha,
    /// Added to the scene, scaled by their alpha, as light is: sparks and glows, which brighten
    /// what is behind them and never darken it.
    Additive,
}

impl Default for ParticleEffect {
    fn default() -> Self {
        Self {
            texture: TextureFile::default(),
            max_particles: 100,
            max_age: None,
            rate: 0.,
            preroll: 0.,
            emitter_radius: 0.,
            speed: 0.,
            divergence: 0.,
            size: Vec::new(),
            color: Vec::new(),
            alpha: Vec::new(),
            rotation_speed: 0.,
            rotation_speed_variance: 0.,
            blend: ParticleBlend::Alpha,
        }
    }
}

impl CatalogEntry for ParticleEffect {
    const EXTENSION: &'static str = "particles.json";
}

/// A particle's lifetime without a `max_age` or an alpha curve.
const DEFAULT_MAX_AGE: f32 = 10.;

impl ParticleEffect {
    /// A particle's lifetime in seconds.
    pub fn max_age(&self) -> f32 {
        self.max_age
            .or_else(|| self.alpha.last().map(|key| key.time))
            .unwrap_or(DEFAULT_MAX_AGE)
    }

    /// A particle's half-width at `age`.
    pub fn size_at(&self, age: f32) -> f32 {
        sample(&self.size, age).unwrap_or(1.)
    }

    /// A particle's colour and opacity at `age`.
    pub fn color_at(&self, age: f32) -> LinearRgba {
        let color = sample(&self.color, age).map_or(Srgba::WHITE, |color| color.0);
        let alpha = sample(&self.alpha, age).unwrap_or(1.);
        LinearRgba::from(color).with_alpha(alpha)
    }

    /// The largest half-width the size curve reaches, for bounds.
    pub fn max_size(&self) -> f32 {
        if self.size.is_empty() {
            return 1.;
        }
        self.size.iter().map(|key| key.value).fold(0., f32::max)
    }
}

/// A key of a curve over a particle's age: its value at `time` seconds. A curve's keys are in
/// order of time; between two keys the value is interpolated linearly, and before the first or
/// after the last it is that key's.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(Default, where T: Default)]
pub struct CurveKey<T> {
    #[reflect(@Step(0.1), @DisplayName("Time"))]
    pub time: f32,
    #[reflect(@Step(0.01), @DisplayName("Value"))]
    pub value: T,
}

/// A value that a curve's keys can hold.
trait CurveValue: Clone {
    fn lerp(&self, other: &Self, t: f32) -> Self;
}

impl CurveValue for f32 {
    fn lerp(&self, other: &Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

/// Colours are interpolated in sRGB, as faery's shader did, between the values as written.
impl CurveValue for HexColor {
    fn lerp(&self, other: &Self, t: f32) -> Self {
        HexColor(self.0.mix(&other.0, t))
    }
}

/// The curve `keys` at `time`, or `None` if it has no keys.
fn sample<T: CurveValue>(keys: &[CurveKey<T>], time: f32) -> Option<T> {
    let first = keys.first()?;
    if time <= first.time {
        return Some(first.value.clone());
    }
    for pair in keys.windows(2) {
        let (prev, next) = (&pair[0], &pair[1]);
        if time < next.time {
            let span = next.time - prev.time;
            let t = if span > 0. {
                (time - prev.time) / span
            } else {
                1.
            };
            return Some(prev.value.lerp(&next.value, t));
        }
    }
    keys.last().map(|key| key.value.clone())
}

#[cfg(test)]
mod tests {
    use bevy::reflect::TypeRegistry;
    use panoply_exemplar::read_entries;
    use panoply_saga::FormulaQueue;

    use super::*;

    fn keys(pairs: &[(f32, f32)]) -> Vec<CurveKey<f32>> {
        pairs
            .iter()
            .map(|&(time, value)| CurveKey { time, value })
            .collect()
    }

    #[test]
    fn a_curve_interpolates_between_keys_and_holds_past_its_ends() {
        let curve = keys(&[(0., 0.01), (0.2, 0.25), (3., 0.25), (6., 0.)]);
        assert_eq!(sample(&curve, -1.), Some(0.01));
        assert!((sample(&curve, 0.1).unwrap() - 0.13).abs() < 1e-6);
        assert_eq!(sample(&curve, 1.), Some(0.25));
        assert!((sample(&curve, 4.5).unwrap() - 0.125).abs() < 1e-6);
        assert_eq!(sample(&curve, 7.), Some(0.));
        assert_eq!(sample::<f32>(&[], 1.), None);
    }

    #[test]
    fn two_keys_at_one_time_step_to_the_second() {
        let curve = keys(&[(0., 0.), (1., 0.), (1., 1.)]);
        assert_eq!(sample(&curve, 1.), Some(1.));
    }

    #[test]
    fn max_age_falls_back_to_the_alpha_curve_then_ten_seconds() {
        let mut effect = ParticleEffect {
            alpha: keys(&[(0., 1.), (4., 0.)]),
            ..default()
        };
        assert_eq!(effect.max_age(), 4.);
        effect.max_age = Some(2.);
        assert_eq!(effect.max_age(), 2.);
        assert_eq!(ParticleEffect::default().max_age(), DEFAULT_MAX_AGE);
    }

    /// The authored catalog's entry `label`, read as the loader reads it, onto the defaults.
    fn catalog_entry(label: &str) -> ParticleEffect {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/catalog/particles.particles.json");
        let mut registry = TypeRegistry::new();
        registry.register::<ParticleEffect>();
        let entries: Vec<(String, ParticleEffect)> = read_entries(
            &std::fs::read(file).unwrap(),
            &registry,
            &mut FormulaQueue::default(),
        )
        .unwrap();
        entries
            .into_iter()
            .find(|(name, _)| name == label)
            .unwrap()
            .1
    }

    #[test]
    fn white_smoke_reads_from_the_catalog() {
        let smoke = catalog_entry("WhiteSmoke");
        assert_eq!(smoke.blend, ParticleBlend::Alpha);
        assert_eq!(smoke.texture.path(), "textures/puff1.png");
        assert_eq!(smoke.max_particles, 60);
        assert_eq!(smoke.max_age(), 6.);
        assert_eq!(smoke.preroll, 6.);
        assert_eq!(smoke.emitter_radius, 0.);
        assert_eq!(smoke.size_at(3.), 0.6);
        assert_eq!(smoke.max_size(), 1.);
        let start = smoke.color_at(0.);
        assert_eq!(start.alpha, 0.01);
        assert_eq!(
            Srgba::from(start.with_alpha(1.)).to_hex(),
            "#221100",
            "{start:?}"
        );
    }

    /// A blend is written in snake case, as faery wrote it.
    #[test]
    fn sparkles_read_as_additive() {
        let sparkles = catalog_entry("Sparkles");
        assert_eq!(sparkles.blend, ParticleBlend::Additive);
        assert_eq!(sparkles.emitter_radius, 0.2);
        assert_eq!(sparkles.max_age(), 2.6);
    }
}
