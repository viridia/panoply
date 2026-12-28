//! What shows that a blow has landed. The rules land it on the beat, as its swing starts; all that
//! shows it waits until the swing is seen to connect.

use bevy::prelude::*;
use rand::{rngs::SmallRng, RngExt, SeedableRng};

use panoply_exemplar::{Exemplar, SoundFile};
use panoply_scenery::WorldSound;

use crate::{
    flinch::{blow_push, Flinch, FlinchStyle},
    ActorMotion, DamageCause, HealthMax, HealthState, WieldedItem, Wielding,
};

/// Triggered on an actor that has just lost health.
#[derive(EntityEvent, Debug, Clone)]
pub struct DamageTaken {
    pub entity: Entity,
    /// The health it lost, once everything had lessened the damage.
    pub health_lost: f32,
    pub cause: DamageCause,
    /// A status took some of the blow off.
    pub softened: bool,
    pub died: bool,
}

impl DamageTaken {
    /// How long until it is seen to happen, in seconds. A script's damage shows at once.
    pub fn connects_in(&self) -> f32 {
        match self.cause {
            DamageCause::Blow { swing, .. } => swing.connects.max(0.0),
            DamageCause::Script => 0.0,
        }
    }
}

/// The blows an actor has taken that are not yet seen to connect.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component, Default)]
#[require(Flinch)]
pub struct UnseenBlows(Vec<UnseenBlow>);

#[cfg(test)]
impl UnseenBlows {
    /// One blow, for tests elsewhere.
    pub(crate) fn with_blow(connects_in: f32, health_lost: f32) -> Self {
        Self(vec![UnseenBlow {
            connects_in,
            health_lost,
            push: Vec3::ZERO,
            reaction: None,
        }])
    }
}

/// A blow whose swing is still on its way.
#[derive(Reflect, Debug, Clone)]
pub struct UnseenBlow {
    /// What is left of the swing, in seconds.
    connects_in: f32,
    health_lost: f32,
    /// How it knocks the torso, from [`blow_push`]; none if it killed.
    push: Vec3,
    /// What it has the actor play. None if it killed, or if a status softened it: that status's
    /// answer is the reaction.
    reaction: Option<HitReaction>,
}

/// An actor's reaction to a blow just seen to connect: a hit clip, played once. Removed when the
/// clip ends, when anything pre-empts it, or at once if the actor is in no state to play one, and
/// then only the flinch shows the blow.
#[derive(Component, Reflect, Debug, Default, Clone, PartialEq)]
#[reflect(Component, Default)]
pub struct HitReaction {
    /// The side the blow came from, unless from ahead or behind.
    pub side: Option<BodySide>,
    /// The clip playing, by the engine's name, once it has been drawn.
    pub clip: Option<String>,
}

/// A side of an actor's own body.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodySide {
    Left,
    Right,
}

/// A blow from within this angle of dead ahead or behind, in degrees, comes from neither side.
const AHEAD_ARC: f32 = 30.0;

impl BodySide {
    /// The side of an actor facing `facing` that something `toward` it, across the ground, is on.
    fn of(toward: Vec3, facing: f32) -> Option<Self> {
        let right = Quat::from_rotation_y(facing) * Vec3::NEG_X;
        let across = toward.with_y(0.0).normalize_or_zero().dot(right);
        if across.abs() < AHEAD_ARC.to_radians().sin() {
            None
        } else if across > 0.0 {
            Some(Self::Right)
        } else {
            Some(Self::Left)
        }
    }
}

/// The hit clips, by the engine's names, each with the side it cannot react to a blow from.
const HIT_CLIPS: [(&str, Option<BodySide>); 5] = [
    ("HitChest", None),
    ("HitHead", None),
    ("HitStomach", None),
    ("HitShoulderLeft", Some(BodySide::Right)),
    ("HitShoulderRight", Some(BodySide::Left)),
];

/// The hit clip of a species with none of [`HIT_CLIPS`].
const ONLY_HIT_CLIP: &str = "TakeDamage";

/// Draws hit clips. Apart from `CombatRng`, whose draws decide how a fight goes.
pub(crate) struct HitClipRng(SmallRng);

impl Default for HitClipRng {
    fn default() -> Self {
        Self(SmallRng::seed_from_u64(0))
    }
}

/// Draws the clip for a blow from `side`, from those the species `has`: not `last`, the one it
/// played last, if there is another. `None` if it has no hit clip.
pub(crate) fn draw_hit_clip(
    has: impl Fn(&str) -> bool,
    side: Option<BodySide>,
    last: Option<&str>,
    rng: &mut HitClipRng,
) -> Option<&'static str> {
    let mut pool: Vec<&'static str> = HIT_CLIPS
        .iter()
        .filter(|(clip, not_from)| has(clip) && (side.is_none() || side != *not_from))
        .map(|(clip, _)| *clip)
        .collect();
    if pool.is_empty() {
        return has(ONLY_HIT_CLIP).then_some(ONLY_HIT_CLIP);
    }
    if pool.len() > 1 {
        pool.retain(|clip| Some(*clip) != last);
    }
    Some(pool[rng.0.random_range(0..pool.len())])
}

/// The health an actor is seen to have: what it has, and what `unseen` blows have taken from it.
pub(crate) fn shown_health(health: &HealthState, unseen: Option<&UnseenBlows>) -> f32 {
    let hidden: f32 = unseen.map_or(0.0, |unseen| {
        unseen.0.iter().map(|blow| blow.health_lost).sum()
    });
    health.current + hidden
}

/// Whether an actor is seen to be dead.
pub(crate) fn shown_dead(health: &HealthState, unseen: Option<&UnseenBlows>) -> bool {
    shown_health(health, unseen) <= 0.0
}

pub(crate) fn hold_back_blow(
    taken: On<DamageTaken>,
    mut commands: Commands,
    motions: Query<&ActorMotion>,
    healths: Query<&HealthMax>,
) {
    let DamageCause::Blow { striker, swing, .. } = taken.cause else {
        return;
    };
    let mut blow = UnseenBlow {
        connects_in: taken.connects_in(),
        health_lost: taken.health_lost,
        push: Vec3::ZERO,
        reaction: None,
    };
    if let (false, Ok([from, struck])) = (taken.died, motions.get_many([striker, taken.entity])) {
        let toward = struck.position - from.position;
        if let Ok(max) = healths.get(taken.entity) {
            let share = taken.health_lost / max.value.max(f32::EPSILON);
            blow.push = blow_push(swing.line, toward, struck.facing, share);
        }
        blow.reaction = (!taken.softened).then(|| HitReaction {
            side: BodySide::of(-toward, struck.facing),
            clip: None,
        });
    }
    // Two may land in one beat, before either command runs.
    commands
        .entity(taken.entity)
        .entry::<UnseenBlows>()
        .or_default()
        .and_modify(move |mut unseen| unseen.0.push(blow));
}

/// Sounds a blow where it lands, as it is seen to connect.
pub(crate) fn sound_blow(
    taken: On<DamageTaken>,
    mut commands: Commands,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    strikers: Query<&Wielding>,
    items: Query<&WieldedItem>,
    places: Query<&GlobalTransform>,
) {
    let DamageCause::Blow {
        striker,
        skill_sound,
        ..
    } = &taken.cause
    else {
        return;
    };
    let weapon_sound = strikers
        .get(*striker)
        .into_iter()
        .flat_map(|wielding| wielding.iter())
        .find_map(|item| items.get(item).ok()?.strike_sound(&exemplars));
    let Some(sound) = flesh_sound(taken.softened, weapon_sound, skill_sound) else {
        return;
    };
    let Ok(place) = places.get(taken.entity) else {
        return;
    };
    commands.spawn((
        Name::new("StrikeSound"),
        Transform::from_translation(place.translation()),
        WorldSound {
            source: server.load(sound.to_owned()),
            wait: taken.connects_in(),
            volume: 1.0,
            speed: 1.0,
        },
    ));
}

/// What a blow that took health sounds like: its weapon, else its skill. One softened has met a
/// guard, whose clip has the sound.
fn flesh_sound<'a>(
    softened: bool,
    weapon: Option<&'a SoundFile>,
    skill: &'a SoundFile,
) -> Option<&'a str> {
    [weapon, Some(skill)]
        .into_iter()
        .flatten()
        .map(SoundFile::path)
        .find(|path| !softened && !path.is_empty())
}

/// Shows each blow whose swing has connected.
pub(crate) fn connect_blows(
    time: Res<Time>,
    style: Res<FlinchStyle>,
    mut commands: Commands,
    mut struck: Query<(Entity, &mut UnseenBlows, &mut Flinch)>,
) {
    for (actor, mut unseen, mut flinch) in &mut struck {
        // Changed only as a blow connects, since that moves the health shown.
        let blows = &mut unseen.bypass_change_detection().0;
        let before = blows.len();
        blows.retain_mut(|blow| {
            blow.connects_in -= time.delta_secs();
            let connected = blow.connects_in <= 0.0;
            if connected {
                flinch.kick(blow.push, &style);
                if let Some(reaction) = blow.reaction.take() {
                    commands.entity(actor).insert(reaction);
                }
            }
            !connected
        });
        if blows.len() < before {
            unseen.set_changed();
        }
    }
}

pub(crate) fn forget_blows(mut commands: Commands, struck: Query<Entity, With<UnseenBlows>>) {
    for actor in &struck {
        commands
            .entity(actor)
            .remove::<(UnseenBlows, Flinch, HitReaction)>();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        combat_stance::take_combat_stance, health_meter::follow_health, ActorIdle, BlowSwing,
        CombatMode, Damage, HealthMeter, PlayerThreat,
    };

    /// A world in which `hold_back_blow` listens, and an actor with 50 health.
    fn world_with_actor() -> (World, Entity) {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<FlinchStyle>();
        world.insert_resource(CombatMode(true));
        world.add_observer(hold_back_blow);
        let actor = world
            .spawn((
                PlayerThreat,
                HealthState { current: 50.0 },
                HealthMax { value: 50.0 },
            ))
            .id();
        follow(&mut world, 0.0);
        (world, actor)
    }

    /// Lands a blow on `actor` that connects in `connects` seconds.
    fn strike(world: &mut World, actor: Entity, amount: f32, connects: f32) {
        let swing = BlowSwing {
            connects,
            ..default()
        };
        Damage {
            target: actor,
            amount,
            cause: DamageCause::Blow {
                striker: actor,
                swing,
                skill_sound: default(),
            },
        }
        .apply(world);
        world.flush();
    }

    /// Passes `seconds`, and has everything that shows health follow it.
    fn follow(world: &mut World, seconds: f32) {
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(seconds));
        world.run_system_cached(connect_blows).unwrap();
        world.run_system_cached(follow_health).unwrap();
        world.run_system_cached(take_combat_stance).unwrap();
        world.flush();
    }

    fn level(world: &World, actor: Entity) -> f32 {
        world.get::<HealthMeter>(actor).unwrap().level()
    }

    #[test]
    fn health_lost_shows_as_each_blow_connects() {
        let (mut world, actor) = world_with_actor();
        strike(&mut world, actor, 10.0, 0.2);
        strike(&mut world, actor, 15.0, 0.4);
        assert_eq!(world.get::<HealthState>(actor).unwrap().current, 25.0);
        follow(&mut world, 0.1);
        assert_eq!(level(&world, actor), 1.0);
        follow(&mut world, 0.2);
        assert_eq!(level(&world, actor), 0.8);
        follow(&mut world, 0.2);
        assert_eq!(level(&world, actor), 0.5);
    }

    #[test]
    fn one_flinches_as_a_blow_he_survives_connects() {
        for (amount, flinches) in [(10.0, true), (80.0, false)] {
            let (mut world, actor) = world_with_actor();
            let facing = ActorMotion::standing_at(Vec3::ZERO, 0.0);
            let striker = world.spawn(ActorMotion::standing_at(Vec3::Z, 0.0)).id();
            world.entity_mut(actor).insert(facing);
            let swing = BlowSwing {
                connects: 0.2,
                ..default()
            };
            Damage {
                target: actor,
                amount,
                cause: DamageCause::Blow {
                    striker,
                    swing,
                    skill_sound: default(),
                },
            }
            .apply(&mut world);
            let still = |world: &World| *world.get::<Flinch>(actor).unwrap() == Flinch::default();
            follow(&mut world, 0.1);
            assert!(still(&world));
            follow(&mut world, 0.2);
            assert_eq!(still(&world), !flinches);
        }
    }

    /// The reaction starts as the blow connects, and knows the side it came from.
    #[test]
    fn only_a_blow_neither_softened_nor_deadly_gets_a_hit_clip() {
        for (softened, died, reacts) in [
            (false, false, true),
            (true, false, false),
            (false, true, false),
        ] {
            let (mut world, actor) = world_with_actor();
            // Facing +Z, an actor's right is toward -X.
            let striker = ActorMotion::standing_at(Vec3::NEG_X, 0.0);
            let striker = world.spawn(striker).id();
            let struck = ActorMotion::standing_at(Vec3::ZERO, 0.0);
            world.entity_mut(actor).insert(struck);
            world.trigger(DamageTaken {
                entity: actor,
                health_lost: 10.0,
                cause: DamageCause::Blow {
                    striker,
                    swing: BlowSwing {
                        connects: 0.2,
                        ..default()
                    },
                    skill_sound: default(),
                },
                softened,
                died,
            });
            world.flush();
            follow(&mut world, 0.1);
            assert_eq!(world.get::<HitReaction>(actor), None);
            follow(&mut world, 0.2);
            let reaction = HitReaction {
                side: Some(BodySide::Right),
                clip: None,
            };
            let expected = reacts.then_some(&reaction);
            assert_eq!(world.get::<HitReaction>(actor), expected);
        }
    }

    #[test]
    fn a_blow_from_ahead_or_behind_is_from_neither_side() {
        let quarter = std::f32::consts::FRAC_PI_2;
        for (toward, facing, side) in [
            (Vec3::Z, 0.0, None),
            (Vec3::NEG_Z, 0.0, None),
            (Vec3::X, 0.0, Some(BodySide::Left)),
            (Vec3::NEG_X, 0.0, Some(BodySide::Right)),
            // Turned to face +X, its right is toward +Z.
            (Vec3::Z, quarter, Some(BodySide::Right)),
            (Vec3::ZERO, 0.0, None),
        ] {
            assert_eq!(BodySide::of(toward, facing), side, "{toward}, {facing}");
        }
    }

    #[test]
    fn hit_clips_never_repeat_or_come_from_the_wrong_side() {
        let mut rng = HitClipRng::default();
        for (side, wrong) in [
            (None, ""),
            (Some(BodySide::Left), "HitShoulderRight"),
            (Some(BodySide::Right), "HitShoulderLeft"),
        ] {
            let mut last = None;
            for _ in 0..100 {
                let drawn = draw_hit_clip(|_| true, side, last, &mut rng);
                assert!(drawn.is_some() && drawn != last && drawn != Some(wrong));
                assert_ne!(drawn, Some(ONLY_HIT_CLIP));
                last = drawn;
            }
        }
    }

    #[test]
    fn a_species_reacts_with_what_clips_it_has() {
        let mut rng = HitClipRng::default();
        for only in ["HitHead", ONLY_HIT_CLIP] {
            let drawn = draw_hit_clip(|clip| clip == only, None, Some(only), &mut rng);
            assert_eq!(drawn, Some(only));
        }
        assert_eq!(draw_hit_clip(|_| false, None, None, &mut rng), None);
    }

    #[test]
    fn a_scripts_damage_shows_at_once() {
        let (mut world, actor) = world_with_actor();
        Damage {
            target: actor,
            amount: 10.0,
            cause: DamageCause::Script,
        }
        .apply(&mut world);
        follow(&mut world, 0.0);
        assert_eq!(level(&world, actor), 0.8);
    }

    #[test]
    fn a_weapon_sounds_over_its_skill_and_a_softened_blow_not_at_all() {
        let [sword, fist, none] = ["sword.ogg", "fist.ogg", ""].map(SoundFile::new);
        assert_eq!(flesh_sound(false, Some(&sword), &fist), Some("sword.ogg"));
        assert_eq!(flesh_sound(false, Some(&none), &fist), Some("fist.ogg"));
        assert_eq!(flesh_sound(false, None, &fist), Some("fist.ogg"));
        assert_eq!(flesh_sound(false, None, &none), None);
        assert_eq!(flesh_sound(true, Some(&sword), &fist), None);
    }

    /// The killing blow takes only what health was left, and he stays on guard until it connects.
    #[test]
    fn one_killed_is_seen_alive_until_the_blow_connects() {
        let (mut world, actor) = world_with_actor();
        strike(&mut world, actor, 80.0, 0.4);
        let shows_dead = |world: &World| {
            let health = world.get::<HealthState>(actor).unwrap();
            assert!(health.dead());
            shown_dead(health, world.get::<UnseenBlows>(actor))
        };
        follow(&mut world, 0.3);
        assert!(!shows_dead(&world));
        assert_eq!(level(&world, actor), 1.0);
        let idle = |world: &World| world.get::<ActorIdle>(actor).copied().unwrap_or_default();
        assert_eq!(idle(&world), ActorIdle::CombatStance);
        follow(&mut world, 0.2);
        assert!(shows_dead(&world));
        assert_eq!(level(&world, actor), 0.0);
        assert_eq!(idle(&world), ActorIdle::Stand);
    }
}
