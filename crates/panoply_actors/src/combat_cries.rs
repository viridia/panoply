//! The cries actors give in a fight, from the aspect [`CombatCries`]: noticing the player, waiting
//! between blows, striking, being struck and dying. A clip's sounds (`clip_sounds.rs`) go by the
//! clip's name, which species share, so they cannot tell a dog's yelp from a henchman's.

use std::collections::HashMap;

use bevy::{
    annotations::{DisplayName, Step, Unit},
    prelude::*,
};
use panoply_core::{GameMode, GameScreen, Viewpoint};
use panoply_exemplar::{annotations::AspectIcon, *};
use panoply_scenery::WorldSound;
use rand::{rngs::SmallRng, RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::{
    ActorScale, CombatMode, DamageCause, DamageTaken, HealthState, HitReaction, LandedBlow,
    PlayClip, PlayerActor, PlayerThreat,
};

/// The sounds an actor makes in a fight. Each list is drawn from at random, and one left empty is
/// silent. A larger actor's are deeper.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/volume-2.png"))]
#[serde(default)]
pub struct CombatCries {
    /// As it notices the player. Of several who notice together, the nearest cries.
    #[reflect(@DisplayName("Notice"))]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notice: Vec<CrySound>,
    /// Now and then between blows, one actor at a time.
    #[reflect(@DisplayName("Between blows"))]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<CrySound>,
    /// As it strikes.
    #[reflect(@DisplayName("Strike"))]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strike: Vec<CrySound>,
    /// As a blow that nothing softened is seen to connect.
    #[reflect(@DisplayName("Struck"))]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub struck: Vec<CrySound>,
    /// As it dies.
    #[reflect(@DisplayName("Death"))]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub death: Vec<CrySound>,
}

impl NativeAspect for CombatCries {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Actor
    }
}

impl CombatCries {
    fn of(&self, occasion: CryOccasion) -> &[CrySound] {
        match occasion {
            CryOccasion::Notice => &self.notice,
            CryOccasion::Waiting => &self.waiting,
            CryOccasion::Strike => &self.strike,
            CryOccasion::Struck => &self.struck,
            CryOccasion::Death => &self.death,
        }
    }

    fn paths(&self) -> impl Iterator<Item = &str> {
        [
            &self.notice,
            &self.waiting,
            &self.strike,
            &self.struck,
            &self.death,
        ]
        .into_iter()
        .flatten()
        .map(|cry| cry.asset.path())
        .filter(|path| !path.is_empty())
    }
}

/// One take of a cry.
#[derive(Debug, Reflect, Clone, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CrySound {
    #[reflect(@DisplayName("Audio file"))]
    pub asset: SoundFile,
    /// Linear gain at close range.
    #[reflect(@Step(0.05), @DisplayName("Volume"))]
    pub volume: f32,
}

impl Default for CrySound {
    fn default() -> Self {
        Self {
            asset: SoundFile::default(),
            volume: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CryOccasion {
    Notice,
    Waiting,
    Strike,
    Struck,
    Death,
}

/// When cries come. A resource so that it can be tuned by ear in the inspector.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource, Default)]
pub struct CryStyle {
    /// The least time between one cry of a fight and the next between blows.
    #[reflect(@Step(0.5), @Unit("s"))]
    pub soonest: f32,
    /// The most.
    #[reflect(@Step(0.5), @Unit("s"))]
    pub latest: f32,
}

impl Default for CryStyle {
    fn default() -> Self {
        Self {
            soonest: 3.0,
            latest: 6.0,
        }
    }
}

/// How far a cry's pitch may stray either way, as a part of it, so that one take sounds like more.
const PITCH_SPREAD: f32 = 0.04;

/// What draws cries. Apart from `CombatRng`, whose draws decide how a fight goes.
#[derive(Resource)]
pub(crate) struct CryDraw {
    rng: SmallRng,
    /// The file last drawn for each occasion.
    last: HashMap<CryOccasion, String>,
    /// Seconds until the next between blows.
    until_waiting: f32,
}

impl Default for CryDraw {
    fn default() -> Self {
        Self {
            rng: SmallRng::seed_from_u64(0),
            last: HashMap::new(),
            until_waiting: 0.0,
        }
    }
}

impl CryDraw {
    /// Draws one of `cries`: not the last heard on `occasion`, if there is another.
    fn draw<'a>(&mut self, occasion: CryOccasion, cries: &'a [CrySound]) -> Option<&'a CrySound> {
        let mut pool: Vec<&CrySound> = cries
            .iter()
            .filter(|cry| !cry.asset.path().is_empty())
            .collect();
        if pool.len() > 1 {
            let last = self.last.get(&occasion);
            let fresh = |cry: &&CrySound| Some(cry.asset.path()) != last.map(String::as_str);
            if pool.iter().any(fresh) {
                pool.retain(fresh);
            }
        }
        if pool.is_empty() {
            return None;
        }
        let cry = pool[self.rng.random_range(0..pool.len())];
        self.last.insert(occasion, cry.asset.path().to_owned());
        Some(cry)
    }

    /// Puts off the next cry between blows.
    fn put_off(&mut self, style: &CryStyle) {
        let latest = style.latest.max(style.soonest);
        self.until_waiting = self.rng.random_range(style.soonest..=latest);
    }

    /// The speed a cry plays at, and so its pitch, for an actor `scale` times its species' size.
    fn speed(&mut self, scale: f32) -> f32 {
        let spread = self.rng.random_range(-PITCH_SPREAD..=PITCH_SPREAD);
        (1.0 + spread) / scale.max(0.1).sqrt()
    }
}

/// A sound's actor, for [`Crier::cry`].
type CryingActor = (
    &'static CombatCries,
    &'static GlobalTransform,
    Option<&'static ActorScale>,
);

/// What it takes to have an actor cry.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Crier<'w, 's> {
    actors: Query<'w, 's, CryingActor>,
    draw: ResMut<'w, CryDraw>,
    style: Res<'w, CryStyle>,
    server: Res<'w, AssetServer>,
    commands: Commands<'w, 's>,
}

impl Crier<'_, '_> {
    /// Has `actor` cry in `wait` seconds, where it is now, and puts off the next cry between
    /// blows. An actor with no cry for `occasion` changes nothing.
    fn cry(&mut self, actor: Entity, occasion: CryOccasion, wait: f32) {
        let Ok((cries, place, scale)) = self.actors.get(actor) else {
            return;
        };
        let Some(cry) = self.draw.draw(occasion, cries.of(occasion)) else {
            return;
        };
        let speed = self.draw.speed(scale.map_or(1.0, |scale| scale.0));
        self.draw.put_off(&self.style);
        self.commands.spawn((
            Name::new("CombatCry"),
            Transform::from_translation(place.translation()),
            WorldSound {
                source: self.server.load(cry.asset.path().to_owned()),
                wait,
                volume: cry.volume,
                speed,
            },
        ));
    }
}

/// An actor's cries, held so that each is ready to play.
#[derive(Component)]
pub(crate) struct LoadedCries {
    _sources: Vec<Handle<AudioSource>>,
}

fn load_cries(
    changed: Query<(Entity, &CombatCries), Changed<CombatCries>>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    for (actor, cries) in &changed {
        commands.entity(actor).insert(LoadedCries {
            _sources: cries
                .paths()
                .map(|path| server.load(path.to_owned()))
                .collect(),
        });
    }
}

/// The nearest of those who have just noticed the player cries.
fn cry_noticing(
    noticed: Query<(Entity, &GlobalTransform, &CombatCries), Added<PlayerThreat>>,
    viewpoint: Res<Viewpoint>,
    mut crier: Crier,
) {
    let distance =
        |place: &GlobalTransform| place.translation().distance_squared(viewpoint.position);
    let nearest = noticed
        .iter()
        .filter(|(.., cries)| !cries.notice.is_empty())
        .min_by(|(_, a, _), (_, b, _)| distance(a).total_cmp(&distance(b)));
    if let Some((actor, ..)) = nearest {
        crier.cry(actor, CryOccasion::Notice, 0.0);
    }
}

/// Now and then in a fight, one of those in it who is doing nothing else cries. It keeps to the
/// game's time and not to beats, so it goes on while the player chooses what to do.
fn cry_waiting(
    time: Res<Time>,
    combat: Res<CombatMode>,
    waiting: Query<
        (Entity, &CombatCries, Option<&HealthState>),
        (
            With<PlayerThreat>,
            Without<PlayClip>,
            Without<HitReaction>,
            Without<PlayerActor>,
        ),
    >,
    mut crier: Crier,
) {
    if !combat.0 {
        return;
    }
    crier.draw.until_waiting -= time.delta_secs();
    if crier.draw.until_waiting > 0.0 {
        return;
    }
    let able: Vec<Entity> = waiting
        .iter()
        .filter(|(_, cries, health)| {
            !cries.waiting.is_empty() && !health.is_some_and(HealthState::dead)
        })
        .map(|(actor, ..)| actor)
        .collect();
    if able.is_empty() {
        return;
    }
    let chosen = able[crier.draw.rng.random_range(0..able.len())];
    crier.cry(chosen, CryOccasion::Waiting, 0.0);
}

fn cry_striking(struck: Query<Entity, Changed<LandedBlow>>, mut crier: Crier) {
    for actor in &struck {
        crier.cry(actor, CryOccasion::Strike, 0.0);
    }
}

/// One struck cries as the blow is seen to connect; one killed, by a blow or not, gives its death
/// cry.
fn cry_struck(taken: On<DamageTaken>, mut crier: Crier) {
    let occasion = if taken.died {
        CryOccasion::Death
    } else if !taken.softened && matches!(taken.cause, DamageCause::Blow { .. }) {
        CryOccasion::Struck
    } else {
        return;
    };
    crier.cry(taken.entity, occasion, taken.connects_in());
}

pub(crate) struct CombatCriesPlugin;

impl Plugin for CombatCriesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<CombatCries>()
            .register_type::<CryStyle>()
            .init_resource::<CryStyle>()
            .init_resource::<CryDraw>()
            .add_observer(cry_struck)
            .add_systems(Update, load_cries)
            .add_systems(
                Update,
                (cry_noticing, cry_striking, cry_waiting)
                    .chain()
                    .run_if(in_state(GameScreen::None)),
            )
            .add_systems(OnEnter(GameMode::Play), |mut draw: ResMut<CryDraw>| {
                *draw = CryDraw::default();
            });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::BlowSwing;

    fn takes(name: &str, count: usize) -> Vec<CrySound> {
        (0..count)
            .map(|n| CrySound {
                asset: SoundFile::new(format!("sfx/{name}{n}.ogg")),
                ..default()
            })
            .collect()
    }

    fn dog() -> CombatCries {
        CombatCries {
            notice: takes("bark", 2),
            waiting: takes("growl", 2),
            strike: takes("snarl", 3),
            struck: takes("yelp", 3),
            death: takes("die", 1),
        }
    }

    fn world() -> World {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>()
            .init_resource::<CryStyle>()
            .init_resource::<CryDraw>()
            .init_resource::<Viewpoint>()
            .insert_resource(CombatMode(true))
            .add_observer(cry_struck);
        std::mem::take(app.world_mut())
    }

    fn spawn_dog(world: &mut World, x: f32) -> Entity {
        world
            .spawn((dog(), GlobalTransform::from_xyz(x, 0.0, 0.0)))
            .id()
    }

    /// The files of the cries given since last asked, with their waits.
    fn heard(world: &mut World) -> Vec<(String, f32)> {
        world.flush();
        let sounds: Vec<(Entity, String, f32)> = world
            .query::<(Entity, &WorldSound)>()
            .iter(world)
            .map(|(entity, sound)| {
                let path = sound.source.path().unwrap().to_string();
                (entity, path, sound.wait)
            })
            .collect();
        for (entity, ..) in &sounds {
            world.despawn(*entity);
        }
        sounds
            .into_iter()
            .map(|(_, path, wait)| (path, wait))
            .collect()
    }

    #[test]
    fn no_take_is_heard_twice_running() {
        let mut draw = CryDraw::default();
        let yelps = takes("yelp", 3);
        let mut last = None;
        for _ in 0..50 {
            let cry = draw.draw(CryOccasion::Struck, &yelps).cloned();
            assert_ne!(cry, last);
            last = cry;
        }
        // One take is all there is to hear.
        let only = takes("die", 1);
        for _ in 0..2 {
            assert!(draw.draw(CryOccasion::Death, &only).is_some());
        }
        assert!(draw.draw(CryOccasion::Death, &[]).is_none());
    }

    #[test]
    fn a_larger_actor_is_deeper() {
        let mut draw = CryDraw::default();
        assert!(draw.speed(1.5) < draw.speed(1.0));
    }

    #[test]
    fn one_struck_yelps_as_the_blow_connects_and_one_killed_does_not() {
        for (softened, died, expected) in [
            (false, false, Some("yelp")),
            (true, false, None),
            (false, true, Some("die")),
        ] {
            let mut world = world();
            let dog = spawn_dog(&mut world, 0.0);
            world.trigger(DamageTaken {
                entity: dog,
                health_lost: 10.0,
                cause: DamageCause::Blow {
                    striker: dog,
                    swing: BlowSwing {
                        connects: 0.4,
                        ..default()
                    },
                    skill_sound: default(),
                },
                softened,
                died,
            });
            let heard = heard(&mut world);
            match expected {
                Some(cry) => {
                    assert_eq!(heard.len(), 1);
                    assert!(heard[0].0.contains(cry), "{heard:?}");
                    assert_eq!(heard[0].1, 0.4);
                }
                None => assert!(heard.is_empty(), "{heard:?}"),
            }
        }
    }

    #[test]
    fn of_a_pack_that_notices_together_one_barks() {
        let mut world = world();
        for x in [3.0, 1.0, 2.0] {
            let dog = spawn_dog(&mut world, x);
            world.entity_mut(dog).insert(PlayerThreat);
        }
        world.run_system_cached(cry_noticing).unwrap();
        let heard = heard(&mut world);
        assert_eq!(heard.len(), 1);
        assert!(heard[0].0.contains("bark"), "{heard:?}");
    }

    #[test]
    fn only_one_who_is_waiting_growls_and_in_its_time() {
        let mut world = world();
        let striking = spawn_dog(&mut world, 1.0);
        world
            .entity_mut(striking)
            .insert((PlayerThreat, PlayClip::default()));
        let pass = |world: &mut World, seconds: f32| {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(seconds));
            world.run_system_cached(cry_waiting).unwrap();
            heard(world)
        };
        assert!(pass(&mut world, 10.0).is_empty(), "one striking growled");
        let waiting = spawn_dog(&mut world, 2.0);
        world.entity_mut(waiting).insert(PlayerThreat);
        let first = pass(&mut world, 0.1);
        assert_eq!(first.len(), 1);
        assert!(first[0].0.contains("growl"), "{first:?}");
        let style = CryStyle::default();
        assert!(pass(&mut world, style.soonest - 0.1).is_empty(), "too soon");
        assert_eq!(pass(&mut world, style.latest).len(), 1);
        world.insert_resource(CombatMode(false));
        assert!(pass(&mut world, 10.0).is_empty(), "out of combat");
    }
}
