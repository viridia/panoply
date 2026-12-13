//! The `ParticleEmitters` aspect, and the emitters it starts: entities that spawn an effect's
//! particles where their source is, simulate them on the CPU, and hand them to the renderer.

use bevy::{
    annotations::{DisplayName, Step},
    camera::{
        primitives::Aabb,
        visibility::{self, RenderLayers, VisibilityClass},
    },
    math::Affine3A,
    prelude::*,
    render::{render_resource::ShaderType, sync_world::SyncToRenderWorld},
};
use panoply_core::PrimaryCamera;
use panoply_exemplar::{annotations::AspectIcon, *};
use rand::{rngs::SmallRng, RngExt, SeedableRng};

use crate::effect::{ParticleBlend, ParticleEffect};

/// Particle effects on a fixture or wall, each spawning at an offset from it.
#[derive(Component, Debug, Reflect, Clone, Default)]
#[reflect(Aspect, Default)]
#[reflect(@AspectIcon("editor/icons/lucide/asterism.png"))]
pub struct ParticleEmitters(pub Vec<ParticleEmitterDesc>);

impl NativeAspect for ParticleEmitters {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Wall || kind == InstanceKind::Fixture
    }
}

/// One effect of a `ParticleEmitters` aspect.
#[derive(Debug, Reflect, Clone, Default)]
#[reflect(Default)]
pub struct ParticleEmitterDesc {
    /// The effect, as `file#Label`, such as `catalog/particles.particles.json#WhiteSmoke`.
    #[reflect(@DisplayName("Effect"))]
    pub effect: EntryRef<ParticleEffect>,
    /// Where the particles spawn, relative to the entity.
    #[reflect(@Step(0.05), @DisplayName("Offset"))]
    pub offset: Option<Vec3>,
}

/// An emitter of one effect's particles, started by a `ParticleEmitters` aspect on its source.
/// It is the source's sibling, not its child, so that rebuilding the source's models leaves it,
/// and it lives in its parent's realm. Its particles are in world space: an emitter moving with
/// its source leaves those already spawned behind, as smoke does.
///
/// Stopped, when its source loses the aspect, changes it or is despawned, it spawns no more and
/// despawns once its particles have lived out their age.
#[derive(Component)]
#[require(Transform, Visibility, VisibilityClass, Aabb, SyncToRenderWorld)]
#[component(on_add = visibility::add_visibility_class::<ParticleEmitter>)]
pub struct ParticleEmitter {
    source: Entity,
    /// The effect's `file#Label`, until its catalog has loaded and `effect` is set.
    effect_path: String,
    effect: Option<Handle<ParticleEffect>>,
    pub(crate) texture: Handle<Image>,
    offset: Vec3,
    stopped: bool,
    /// Whether the effect's preroll has been simulated, which waits for the effect to load.
    prerolled: bool,
    /// Particles owed by the rate, spawned once there is more than half of one.
    owed: f32,
    particles: Vec<Particle>,
    rng: SmallRng,
}

struct Particle {
    position: Vec3,
    velocity: Vec3,
    rotation: f32,
    spin: f32,
    age: f32,
}

/// An emitter's particles as the renderer draws them, back to front.
#[derive(Component, Default)]
pub(crate) struct ParticleInstances {
    pub(crate) instances: Vec<ParticleInstance>,
    /// Where the transparent pass sorts the emitter among other transparent things.
    pub(crate) center: Vec3,
    pub(crate) blend: ParticleBlend,
}

/// A particle as the shader reads it.
#[derive(ShaderType, Clone, Copy, Debug)]
pub(crate) struct ParticleInstance {
    pub(crate) position: Vec3,
    /// Half-width, in meters.
    pub(crate) size: f32,
    pub(crate) color: Vec4,
    /// Radians, in the view's plane.
    pub(crate) rotation: f32,
}

/// Starts an emitter for each effect of a `ParticleEmitters` aspect that was inserted or changed,
/// and stops those the aspect had before.
pub(crate) fn start_emitters(
    mut commands: Commands,
    sources: Query<
        (
            Entity,
            &ParticleEmitters,
            Option<&ChildOf>,
            Option<&RenderLayers>,
        ),
        Changed<ParticleEmitters>,
    >,
    mut emitters: Query<&mut ParticleEmitter>,
) {
    for (source, aspect, parent, layers) in &sources {
        for mut emitter in &mut emitters {
            if emitter.source == source {
                emitter.stopped = true;
            }
        }
        for desc in &aspect.0 {
            let mut spawned = commands.spawn((
                Name::new("ParticleEmitter"),
                ParticleEmitter {
                    source,
                    effect_path: desc.effect.0.clone(),
                    effect: None,
                    texture: Handle::default(),
                    offset: desc.offset.unwrap_or_default(),
                    stopped: false,
                    prerolled: false,
                    owed: 0.,
                    particles: Vec::new(),
                    rng: SmallRng::seed_from_u64(source.to_bits()),
                },
                ParticleInstances::default(),
                layers.cloned().unwrap_or_default(),
            ));
            if let Some(parent) = parent {
                spawned.insert(ChildOf(parent.parent()));
            }
        }
    }
}

/// Looks up each new emitter's effect, once its catalog has loaded, and loads its texture, again
/// when the effect changes, as an edit in the editor changes it.
pub(crate) fn resolve_effects(
    mut emitters: Query<&mut ParticleEmitter>,
    mut events: MessageReader<AssetEvent<ParticleEffect>>,
    mut catalogs: CatalogServer,
    effects: Res<Assets<ParticleEffect>>,
    server: Res<AssetServer>,
) {
    let modified: Vec<AssetId<ParticleEffect>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    for mut emitter in &mut emitters {
        if emitter.effect.is_none() {
            emitter.effect = catalogs.get::<ParticleEffect>(&emitter.effect_path);
        }
        let changed = emitter
            .effect
            .as_ref()
            .is_some_and(|effect| modified.contains(&effect.id()));
        if changed || emitter.texture == Handle::default() {
            let texture = emitter
                .effect
                .as_ref()
                .and_then(|effect| effects.get(effect))
                .map(|effect| server.load(effect.texture.path().to_owned()));
            if let Some(texture) = texture {
                emitter.texture = texture;
            }
        }
    }
}

/// Shows or hides each emitter as its source is, so that a cut-away fixture's particles go with
/// it. A hidden emitter still simulates, so its effect is under way when it shows again. The two
/// share a parent, so the source's `Inherited` means the same for its emitter.
pub(crate) fn hide_with_source(
    sources: Query<&Visibility, Without<ParticleEmitter>>,
    mut emitters: Query<(&ParticleEmitter, &mut Visibility)>,
) {
    for (emitter, mut visibility) in &mut emitters {
        if let Ok(source) = sources.get(emitter.source) {
            visibility.set_if_neq(*source);
        }
    }
}

/// Spawns, ages and moves each emitter's particles, then writes what the renderer draws and the
/// bounds visibility culls by. Runs once transforms are propagated, so it spawns where the
/// source is this frame.
pub(crate) fn simulate_emitters(
    mut commands: Commands,
    time: Res<Time>,
    effects: Res<Assets<ParticleEffect>>,
    sources: Query<(&GlobalTransform, Has<ParticleEmitters>)>,
    camera: Query<&GlobalTransform, With<PrimaryCamera>>,
    mut emitters: Query<(
        Entity,
        &mut ParticleEmitter,
        &mut ParticleInstances,
        &GlobalTransform,
        &mut Aabb,
    )>,
) {
    let dt = time.delta_secs();
    let eye = camera.single().map(|camera| camera.translation()).ok();
    for (entity, mut emitter, mut drawn, transform, mut aabb) in &mut emitters {
        let emitter = &mut *emitter;
        let Some(effect) = emitter.effect.as_ref().and_then(|e| effects.get(e)) else {
            // Not loaded yet, or a path to no effect, which the catalog server has reported.
            if emitter.stopped {
                commands.entity(entity).despawn();
            }
            continue;
        };
        let origin = match sources.get(emitter.source) {
            Ok((source, true)) => {
                Some(source.affine() * Affine3A::from_translation(emitter.offset))
            }
            _ => None,
        };
        if origin.is_none() {
            emitter.stopped = true;
        }
        let origin = origin.filter(|_| !emitter.stopped);
        if !emitter.prerolled {
            emitter.prerolled = true;
            if let Some(origin) = origin {
                emitter.preroll(effect, origin);
            }
        }
        emitter.step(effect, origin, dt);
        if emitter.stopped && emitter.particles.is_empty() {
            commands.entity(entity).despawn();
            continue;
        }
        if let Some(eye) = eye {
            emitter.sort_back_to_front(eye);
        }
        drawn.blend = effect.blend;
        drawn.instances.clear();
        drawn
            .instances
            .extend(emitter.particles.iter().map(|p| ParticleInstance {
                position: p.position,
                size: effect.size_at(p.age),
                color: effect.color_at(p.age).to_vec4(),
                rotation: p.rotation,
            }));
        // Bounds in the emitter's own space, which visibility transforms by its transform.
        let world = world_bounds(&emitter.particles, effect.max_size());
        let local = transform.affine().inverse();
        let (min, max) = world.map_or((Vec3::ZERO, Vec3::ZERO), |(min, max)| {
            let (a, b) = (local.transform_point3(min), local.transform_point3(max));
            (a.min(b), a.max(b))
        });
        *aabb = Aabb::from_min_max(min, max);
        // Sorted from where it spawns, not from the middle of its particles, which shifts as they
        // come and go and so flipped its order against what it overlaps, a campfire's flame
        // blinking under the smoke. Nudged toward the camera, so it draws after its source's own
        // transparent parts and covers them. A stopped emitter keeps its last place.
        if let Some(origin) = origin {
            let at = Vec3::from(origin.translation);
            drawn.center = eye.map_or(at, |eye| {
                at + (eye - at).normalize_or_zero() * SOURCE_CLEARANCE
            });
        }
    }
}

/// How far toward the camera an emitter is sorted from its origin, in meters: past its source's
/// transparent parts, such as a campfire's flame.
const SOURCE_CLEARANCE: f32 = 0.5;

impl ParticleEmitter {
    /// Simulates the effect's preroll from `origin`, in steps of a thirtieth of a second.
    fn preroll(&mut self, effect: &ParticleEffect, origin: Affine3A) {
        const STEP: f32 = 1. / 30.;
        let steps = (effect.preroll / STEP).round() as u32;
        for _ in 0..steps {
            self.step(effect, Some(origin), STEP);
        }
    }

    /// Ages and moves the particles by `dt`, dropping those past their age, then spawns those the
    /// rate owes from `origin`, the emitter's world transform, if it is still emitting.
    fn step(&mut self, effect: &ParticleEffect, origin: Option<Affine3A>, dt: f32) {
        let max_age = effect.max_age();
        self.particles.retain_mut(|p| {
            p.age += dt;
            p.position += p.velocity * dt;
            p.rotation += p.spin * dt;
            p.age < max_age
        });
        let Some(origin) = origin else {
            return;
        };
        let max = effect.max_particles as usize;
        self.owed += effect.rate * dt;
        while self.particles.len() < max && self.owed > 0.5 {
            self.owed -= 1.;
            let particle = self.spawn(effect, origin);
            self.particles.push(particle);
        }
        // At the limit, the rate does not bank particles to burst out when room comes.
        self.owed = self.owed.min(1.);
    }

    /// A particle at a random point of the effect's disc, moving up it at its speed and out from
    /// its centre at its divergence.
    fn spawn(&mut self, effect: &ParticleEffect, origin: Affine3A) -> Particle {
        let disc = loop {
            let p = Vec2::new(
                self.rng.random_range(-1.0..=1.0),
                self.rng.random_range(-1.0..=1.0),
            );
            if p.length_squared() <= 1. {
                break p;
            }
        };
        let velocity = Vec3::new(
            disc.x * effect.divergence,
            effect.speed,
            disc.y * effect.divergence,
        );
        let position = Vec3::new(disc.x, 0., disc.y) * effect.emitter_radius;
        let variance = effect.rotation_speed_variance;
        Particle {
            position: origin.transform_point3(position),
            velocity: origin.transform_vector3(velocity),
            rotation: 0.,
            spin: effect.rotation_speed
                + if variance > 0. {
                    self.rng.random_range(-variance..=variance)
                } else {
                    0.
                },
            age: 0.,
        }
    }

    fn sort_back_to_front(&mut self, eye: Vec3) {
        self.particles.sort_by(|a, b| {
            let (da, db) = (
                a.position.distance_squared(eye),
                b.position.distance_squared(eye),
            );
            db.total_cmp(&da)
        });
    }
}

/// The particles' world bounds, grown by the largest a particle gets, or `None` if there are
/// none.
fn world_bounds(particles: &[Particle], size: f32) -> Option<(Vec3, Vec3)> {
    let mut points = particles.iter().map(|p| p.position);
    let first = points.next()?;
    let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
    Some((min - Vec3::splat(size), max + Vec3::splat(size)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emitter() -> ParticleEmitter {
        ParticleEmitter {
            source: Entity::PLACEHOLDER,
            effect_path: String::new(),
            effect: None,
            texture: Handle::default(),
            offset: Vec3::ZERO,
            stopped: false,
            prerolled: false,
            owed: 0.,
            particles: Vec::new(),
            rng: SmallRng::seed_from_u64(1),
        }
    }

    fn smoke() -> ParticleEffect {
        ParticleEffect {
            max_particles: 60,
            max_age: Some(6.),
            rate: 6.,
            speed: 1.,
            divergence: 0.2,
            ..default()
        }
    }

    /// Six a second, the first once half of one is owed.
    #[test]
    fn the_rate_spawns_particles_over_time() {
        let (mut emitter, effect) = (emitter(), smoke());
        let origin = Some(Affine3A::IDENTITY);
        emitter.step(&effect, origin, 0.05);
        assert_eq!(emitter.particles.len(), 0);
        emitter.step(&effect, origin, 0.05);
        assert_eq!(emitter.particles.len(), 1);
        for _ in 0..10 {
            emitter.step(&effect, origin, 0.1);
        }
        assert_eq!(emitter.particles.len(), 7);
    }

    /// Particles past their age go, and no more come once the emitter has no origin.
    #[test]
    fn a_stopped_emitter_drains() {
        let (mut emitter, effect) = (emitter(), smoke());
        for _ in 0..60 {
            emitter.step(&effect, Some(Affine3A::IDENTITY), 0.1);
        }
        assert_eq!(emitter.particles.len(), 36);
        emitter.step(&effect, None, 3.);
        assert!(!emitter.particles.is_empty());
        emitter.step(&effect, None, 3.);
        assert!(emitter.particles.is_empty());
    }

    /// A preroll as long as the particles' age leaves the emitter as it is after that long:
    /// about six a second of it alive, the oldest nearly six seconds up.
    #[test]
    fn a_preroll_starts_the_effect_under_way() {
        let mut effect = smoke();
        effect.preroll = 6.;
        let mut emitter = emitter();
        emitter.preroll(&effect, Affine3A::IDENTITY);
        assert_eq!(emitter.particles.len(), 36);
        let highest = emitter
            .particles
            .iter()
            .map(|p| p.position.y)
            .fold(0., f32::max);
        assert!(highest > 5.5, "{highest}");
    }

    #[test]
    fn spawning_stops_at_the_limit_without_banking() {
        let mut effect = smoke();
        effect.max_particles = 3;
        let mut emitter = emitter();
        emitter.step(&effect, Some(Affine3A::IDENTITY), 10.);
        assert_eq!(emitter.particles.len(), 3);
        assert!(emitter.owed <= 1.);
    }

    /// From a disc of radius 0, every particle starts at the origin and rises at the speed,
    /// spreading by at most the divergence; the emitter's transform carries both.
    #[test]
    fn particles_rise_from_the_origin_and_diverge() {
        let (mut emitter, effect) = (emitter(), smoke());
        let origin = Affine3A::from_translation(Vec3::new(1., 2., 3.));
        for _ in 0..20 {
            let p = emitter.spawn(&effect, origin);
            assert_eq!(p.position, Vec3::new(1., 2., 3.));
            assert_eq!(p.velocity.y, 1.);
            assert!(p.velocity.xz().length() <= 0.2 + 1e-6);
        }
    }

    /// A cut-away source hides its emitter, and shown again, shows it.
    #[test]
    fn an_emitter_is_hidden_with_its_source() {
        let mut world = World::new();
        let source = world.spawn(Visibility::Hidden).id();
        let emitter = world
            .spawn((
                ParticleEmitter {
                    source,
                    ..emitter()
                },
                Visibility::Inherited,
            ))
            .id();
        world.run_system_cached(hide_with_source).unwrap();
        assert_eq!(world.get::<Visibility>(emitter), Some(&Visibility::Hidden));
        *world.get_mut::<Visibility>(source).unwrap() = Visibility::Inherited;
        world.run_system_cached(hide_with_source).unwrap();
        assert_eq!(
            world.get::<Visibility>(emitter),
            Some(&Visibility::Inherited)
        );
    }

    #[test]
    fn particles_sort_far_to_near() {
        let mut emitter = emitter();
        for z in [1., 5., 3.] {
            emitter.particles.push(Particle {
                position: Vec3::new(0., 0., z),
                velocity: Vec3::ZERO,
                rotation: 0.,
                spin: 0.,
                age: 0.,
            });
        }
        emitter.sort_back_to_front(Vec3::ZERO);
        let order: Vec<f32> = emitter.particles.iter().map(|p| p.position.z).collect();
        assert_eq!(order, [5., 3., 1.]);
    }
}
