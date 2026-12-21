//! The combat clock ([combat.md](../../../docs/combat.md), Tempo): whole beats, which pass only as
//! the player walks or an action of theirs plays out, and what each foe does as one passes. It
//! draws nothing and needs no assets, so a fight can run headless.

use bevy::prelude::*;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    actor_physics::capsule,
    combat_moves::draw_move,
    heading_toward,
    target::{ATTACK_INTERACTION, TARGET_INTERACTION},
    ActiveCombatRules, Actor, ActorIntent, ActorMotion, ActorScale, CollisionSize, CombatMode,
    CombatMoves, CombatRng, Damage, Engaged, HealthState, LandedBlow, PlayClip, PlayerActor,
    PlayerTarget, PlayerThreat, RouteTo, TravelTo, Wielding, WindUp,
};

/// How far short of its length a beat counts as passed, in seconds: many ticks summed come out a
/// little short of the length they add up to.
const BEAT_TOLERANCE: f32 = 1e-3;

/// Combat's one clock. Its time runs while the player walks or an action plays out, and each beat's
/// length of it is a beat.
#[derive(Resource, Reflect, Debug, Default, Clone, Copy, PartialEq)]
#[reflect(Resource)]
pub struct CombatClock {
    /// Beats since combat began.
    pub beat: u32,
    /// Time run since the last beat, in seconds: what is left over from one walk counts toward the
    /// next.
    elapsed: f32,
    /// What is left of the player's action, in seconds.
    action_left: f32,
    /// Its time ran in the last tick.
    running: bool,
}

impl CombatClock {
    /// An action of the player's is playing out, during which they can neither walk nor act.
    pub fn acting(&self) -> bool {
        self.action_left > 0.0
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// Begins an action that takes `price` beats, at least one, so that no turn is free. The beats
    /// pass as it plays out.
    pub fn spend(&mut self, price: u32, beat_secs: f32) {
        self.action_left = price.max(1) as f32 * beat_secs;
    }

    /// Runs for a tick of `dt` seconds, if the player is `walking` or acting, and returns how many
    /// beats passed.
    fn run(&mut self, dt: f32, walking: bool, beat_secs: f32) -> u32 {
        let acting = self.acting();
        self.running = acting || walking;
        if acting {
            // An action runs for its own length, not to the end of the tick it ends in, so that it
            // costs whole beats.
            let step = dt.min(self.action_left);
            self.action_left -= step;
            self.elapsed += step;
            if self.action_left < BEAT_TOLERANCE {
                self.action_left = 0.0;
            }
        } else if walking {
            self.elapsed += dt;
        }
        let mut beats = 0;
        while beat_secs > 0.0 && self.elapsed >= beat_secs - BEAT_TOLERANCE {
            self.elapsed = (self.elapsed - beat_secs).max(0.0);
            beats += 1;
        }
        beats
    }
}

/// Runs the clock in combat, and has each beat that passes played. The action that starts or ends
/// combat plays out too. Out of combat, or with the player dead, the clock stands at nothing, and no
/// foe is committed to a move.
pub(crate) fn run_combat_clock(
    time: Res<Time>,
    rules: Res<ActiveCombatRules>,
    combat: Res<CombatMode>,
    mut clock: ResMut<CombatClock>,
    player: Query<(&ActorIntent, Option<&HealthState>), With<PlayerActor>>,
    committed: Query<Entity, With<WindUp>>,
    mut commands: Commands,
) {
    let Ok((intent, health)) = player.single() else {
        return;
    };
    let dead = health.is_some_and(HealthState::dead);
    if dead || !(combat.0 || clock.acting()) {
        clock.set_if_neq(CombatClock::default());
        for foe in &committed {
            commands.entity(foe).remove::<WindUp>();
        }
        return;
    }
    let mut next = *clock;
    let beats = next.run(time.delta_secs(), intent.speed != 0.0, rules.beat_secs);
    clock.set_if_neq(next);
    for _ in 0..beats {
        commands.queue(pass_beat);
    }
}

/// Passes one beat: each living foe with threat toward the player and a place in their circle
/// counts it toward the move it has committed to, striking if that fills the count, or else commits
/// to one that reaches. In order of their entities, so that a seed gives the same fight.
pub fn pass_beat(world: &mut World) {
    world.resource_mut::<CombatClock>().beat += 1;
    let mut players = world.query_filtered::<(Entity, &Actor), With<PlayerActor>>();
    let Ok((player, realm)) = players
        .single(world)
        .map(|(player, actor)| (player, actor.realm))
    else {
        return;
    };
    let mut foes: Vec<Entity> = world
        .query_filtered::<(Entity, &Actor, Option<&HealthState>), (With<PlayerThreat>, With<CombatMoves>, With<Engaged>)>()
        .iter(world)
        .filter(|(_, actor, health)| {
            actor.realm == realm && !health.is_some_and(HealthState::dead)
        })
        .map(|(foe, ..)| foe)
        .collect();
    foes.sort();
    for foe in foes {
        if is_dead(world, player) {
            return;
        }
        if let Some(gap) = gap_between(world, foe, player) {
            take_beat(world, foe, player, gap);
        }
    }
}

/// What the beats allow actors to do, over what their own body actions asked of them this tick, which
/// carry on once they may: foes in combat move only while the clock runs; one swinging stands his
/// ground, turning to face the player, though one counting toward a blow follows them; and the
/// player does not walk while an action of theirs plays out, or the walking would be free.
pub(crate) fn hold_to_beats(
    clock: Res<CombatClock>,
    combat: Res<CombatMode>,
    mut player: Query<(&ActorMotion, &mut ActorIntent), With<PlayerActor>>,
    mut foes: Query<
        (
            &ActorMotion,
            &mut ActorIntent,
            Has<PlayClip>,
            Option<&HealthState>,
        ),
        (With<PlayerThreat>, With<CombatMoves>, Without<PlayerActor>),
    >,
) {
    let Ok((player, mut intent)) = player.single_mut() else {
        return;
    };
    if clock.acting() {
        intent.speed = 0.0;
    }
    for (motion, mut intent, swinging, health) in &mut foes {
        // Out of combat, a foe with threat pursues freely, until combat starts again.
        if !combat.0 || health.is_some_and(HealthState::dead) {
            continue;
        }
        if !clock.running() {
            *intent = ActorIntent {
                heading: motion.facing,
                speed: 0.0,
            };
        } else if swinging {
            *intent = ActorIntent {
                heading: heading_toward(motion.position, player.position),
                speed: 0.0,
            };
        }
    }
}

/// Adds `strike(target)`, the player's attack, to the host, for effects to call.
pub(crate) fn add_strike_command(host: &mut HostState) {
    host.add_command(
        "strike",
        |ctx: &mut InvocationContext| -> Result<(), VMError> {
            let target: Entity = ctx.arg()?;
            ctx.queue(move |world: &mut World| strike(world, target))
        },
        vec![HostParam {
            name: "target".into(),
            ty: ExprType::Entity,
        }],
    );
}

/// The player strikes `target`, if they can act: the blow lands at once, and its beats pass as it
/// plays out.
fn strike(world: &mut World, target: Entity) {
    if !player_can_use(world, ATTACK_INTERACTION) {
        return;
    }
    let rules = world.resource::<ActiveCombatRules>().0.clone();
    Damage {
        target,
        amount: rules.strike.damage,
    }
    .apply(world);
    if let Ok(mut target) = world.get_entity_mut(target) {
        target.insert(PlayerThreat);
    }
    world
        .resource_mut::<CombatClock>()
        .spend(rules.strike.price, rules.beat_secs);
    let mut players = world.query_filtered::<(Entity, Option<&Wielding>), With<PlayerActor>>();
    if let Ok((player, wielding)) = players.single(world) {
        let armed = wielding.is_some_and(|items| !items.is_empty());
        let clip = if armed {
            rules.strike.armed_clip
        } else {
            rules.strike.unarmed_clip
        };
        world
            .entity_mut(player)
            .remove::<(RouteTo, TravelTo)>()
            .insert(PlayClip { clip, hold: None });
    }
}

/// Whether the player may use the interaction `name` now: alive, and with no action playing out,
/// unless it takes no time.
pub(crate) fn player_can_use(world: &mut World, name: &str) -> bool {
    let acting = world.resource::<CombatClock>().acting();
    let mut players = world.query_filtered::<&HealthState, With<PlayerActor>>();
    (!acting || name == TARGET_INTERACTION) && !players.single(world).is_ok_and(HealthState::dead)
}

fn is_dead(world: &World, actor: Entity) -> bool {
    world
        .get::<HealthState>(actor)
        .is_some_and(HealthState::dead)
}

/// How far `foe` must reach to strike `player`: from its center to their body, across the ground.
fn gap_between(world: &World, foe: Entity, player: Entity) -> Option<f32> {
    let from = world.get::<ActorMotion>(foe)?.position;
    let to = world.get::<ActorMotion>(player)?.position;
    let body = capsule(
        world.get::<CollisionSize>(player),
        world.get::<ActorScale>(player),
    );
    Some(from.xz().distance(to.xz()) - body.radius)
}

/// What `foe` does with a beat, `gap` from the player. A blow whose count is full waits, ready,
/// until the player is in its reach on a beat, so that walking away only puts it off.
fn take_beat(world: &mut World, foe: Entity, player: Entity, gap: f32) {
    if let Some(mut wind_up) = world.get_mut::<WindUp>(foe) {
        wind_up.count = (wind_up.count + 1).min(wind_up.blow.beats);
        if wind_up.count < wind_up.blow.beats || wind_up.blow.reach < gap {
            return;
        }
        let blow = wind_up.blow.clone();
        let at = world.resource::<Time>().elapsed_secs();
        world.entity_mut(foe).remove::<WindUp>().insert((
            PlayClip {
                clip: blow.clip,
                hold: None,
            },
            LandedBlow {
                beats: blow.beats,
                at,
            },
        ));
        Damage {
            target: player,
            amount: blow.damage,
        }
        .apply(world);
        let mut target = world.resource_mut::<PlayerTarget>();
        if target.0.is_none() {
            target.0 = Some(foe);
        }
    }
    let drawn = world.resource_scope(|world, mut rng: Mut<CombatRng>| {
        draw_move(&world.get::<CombatMoves>(foe)?.moves, gap, &mut rng)
    });
    if let Some(blow) = drawn {
        world.entity_mut(foe).insert(WindUp { blow, count: 0 });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::CombatMove;

    const TICK: f32 = 1.0 / 64.0;

    /// A fight with no assets or rendering: a player with 50 health, and foes with one move each.
    struct Fight {
        world: World,
        realm: Entity,
        player: Entity,
    }

    impl Fight {
        fn new() -> Self {
            let mut world = World::new();
            world.init_resource::<CombatClock>();
            world.init_resource::<ActiveCombatRules>();
            world.init_resource::<PlayerTarget>();
            world.insert_resource(CombatMode(true));
            world.insert_resource(CombatRng::seeded(1));
            let mut time = Time::<()>::default();
            time.advance_by(Duration::from_secs_f32(TICK));
            world.insert_resource(time);
            let realm = world.spawn_empty().id();
            let player = spawn_actor(&mut world, realm, Vec3::ZERO);
            world.entity_mut(player).insert((
                PlayerActor,
                ActorIntent::default(),
                HealthState { current: 50.0 },
            ));
            Self {
                world,
                realm,
                player,
            }
        }

        fn foe(&mut self, at: Vec3, beats: u32, damage: f32) -> Entity {
            let foe = spawn_actor(&mut self.world, self.realm, at);
            let moves = vec![CombatMove {
                beats,
                damage,
                ..default()
            }];
            self.world.entity_mut(foe).insert((
                PlayerThreat,
                Engaged,
                CombatMoves { moves, ..default() },
                HealthState { current: 50.0 },
            ));
            foe
        }

        fn tick(&mut self) {
            self.world.run_system_cached(run_combat_clock).unwrap();
        }

        fn run(&mut self, secs: f32) {
            for _ in 0..(secs / TICK).round() as u32 {
                self.tick();
            }
        }

        fn walk(&mut self, secs: f32) {
            self.intend(3.0);
            self.run(secs);
            self.intend(0.0);
        }

        fn intend(&mut self, speed: f32) {
            let mut intent = self.world.get_mut::<ActorIntent>(self.player).unwrap();
            intent.speed = speed;
        }

        fn act(&mut self, price: u32) {
            let beat_secs = self.beat_secs();
            self.world
                .resource_mut::<CombatClock>()
                .spend(price, beat_secs);
            while self.clock().acting() {
                self.tick();
            }
        }

        fn beat_secs(&self) -> f32 {
            self.world.resource::<ActiveCombatRules>().beat_secs
        }

        fn clock(&self) -> CombatClock {
            *self.world.resource::<CombatClock>()
        }

        fn health(&self) -> f32 {
            self.world.get::<HealthState>(self.player).unwrap().current
        }

        fn count(&self, foe: Entity) -> Option<u32> {
            self.world.get::<WindUp>(foe).map(|wind_up| wind_up.count)
        }
    }

    fn spawn_actor(world: &mut World, realm: Entity, at: Vec3) -> Entity {
        world
            .spawn((
                Actor {
                    exemplar: Handle::default(),
                    realm,
                },
                ActorMotion::standing_at(at, 0.0),
            ))
            .id()
    }

    const NEAR: Vec3 = Vec3::new(1.2, 0.0, 0.0);

    #[test]
    fn no_beat_passes_while_the_player_stands() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 1, 9.0);
        fight.run(10.0);
        assert_eq!((fight.clock().beat, fight.health()), (0, 50.0));
        assert_eq!(fight.count(foe), None);
        assert!(!fight.clock().running());
    }

    /// Whatever part of a beat has been walked already, and at any beat length, which no whole
    /// number of ticks need make up.
    #[test]
    fn an_action_costs_its_price_exactly() {
        for beat_secs in [0.3, 0.45, 0.6, 0.77, 1.0] {
            for walked in [0.0, 0.1, 0.29] {
                let mut fight = Fight::new();
                fight
                    .world
                    .insert_resource(ActiveCombatRules(crate::CombatRules {
                        beat_secs,
                        ..default()
                    }));
                fight.walk(walked);
                let carried = fight.clock().elapsed;
                for beat in 1..=20 {
                    fight.act(1);
                    assert_eq!(fight.clock().beat, beat, "{beat_secs} s, {walked} s walked");
                }
                fight.act(3);
                assert_eq!(fight.clock().beat, 23);
                let elapsed = fight.clock().elapsed;
                assert!(
                    (elapsed - carried).abs() < 0.01,
                    "{carried} became {elapsed}"
                );
            }
        }
    }

    #[test]
    fn short_walks_add_up() {
        let mut fight = Fight::new();
        let step = fight.beat_secs() * 0.4;
        fight.walk(step);
        fight.walk(step);
        assert_eq!(fight.clock().beat, 0);
        fight.walk(step);
        assert_eq!(fight.clock().beat, 1);
    }

    #[test]
    fn a_move_lands_on_the_beat_that_fills_its_count() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 3, 9.0);
        let mut seen = Vec::new();
        for _ in 0..5 {
            fight.act(1);
            seen.push((fight.count(foe), fight.health()));
        }
        // Commits on the first beat, then counts three; the third lands it, and he commits again.
        assert_eq!(
            seen,
            [
                (Some(0), 50.0),
                (Some(1), 50.0),
                (Some(2), 50.0),
                (Some(0), 41.0),
                (Some(1), 41.0),
            ]
        );
        assert_eq!(fight.world.resource::<PlayerTarget>().0, Some(foe));
    }

    #[test]
    fn a_full_count_waits_for_the_player_to_come_in_reach() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 2, 9.0);
        fight.act(1);
        fight.act(1);
        assert_eq!(fight.count(foe), Some(1));
        let put = |fight: &mut Fight, x| {
            let mut motion = fight.world.get_mut::<ActorMotion>(fight.player).unwrap();
            motion.position.x = x;
        };
        put(&mut fight, -3.0);
        for _ in 0..3 {
            fight.act(1);
            assert_eq!((fight.count(foe), fight.health()), (Some(2), 50.0));
        }
        assert!(fight.world.get::<PlayClip>(foe).is_none(), "swung at air");
        put(&mut fight, 0.0);
        fight.act(1);
        assert_eq!((fight.count(foe), fight.health()), (Some(0), 41.0));
        assert!(fight.world.get::<PlayClip>(foe).is_some());
    }

    #[test]
    fn a_blow_leaves_the_players_own_target_alone() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 1, 9.0);
        let other = fight.foe(-NEAR * 4.0, 1, 9.0);
        fight.world.resource_mut::<PlayerTarget>().0 = Some(other);
        fight.act(1);
        fight.act(1);
        assert_eq!(fight.health(), 41.0);
        assert_eq!(fight.world.resource::<PlayerTarget>().0, Some(other));
    }

    #[test]
    fn a_fight_lost_stops_the_clock() {
        let mut fight = Fight::new();
        let foes = [fight.foe(NEAR, 1, 60.0), fight.foe(-NEAR, 1, 60.0)];
        fight.act(1);
        fight.act(1);
        assert_eq!(fight.health(), 0.0);
        fight.walk(5.0);
        assert_eq!(fight.clock(), CombatClock::default());
        assert_eq!(foes.map(|foe| fight.count(foe)), [None, None]);
    }

    /// The dead, those with no threat and those in another realm take no beats.
    #[test]
    fn only_foes_in_the_fight_take_beats() {
        let mut fight = Fight::new();
        let dead = fight.foe(NEAR, 1, 9.0);
        fight.world.get_mut::<HealthState>(dead).unwrap().current = 0.0;
        let calm = fight.foe(NEAR, 1, 9.0);
        fight.world.entity_mut(calm).remove::<PlayerThreat>();
        let elsewhere = fight.foe(NEAR, 1, 9.0);
        fight.world.get_mut::<Actor>(elsewhere).unwrap().realm = Entity::PLACEHOLDER;
        fight.act(3);
        assert_eq!(fight.health(), 50.0);
    }

    #[test]
    fn a_foe_waiting_for_a_place_counts_nothing() {
        let mut fight = Fight::new();
        let waiting = fight.foe(NEAR, 1, 9.0);
        fight.world.entity_mut(waiting).remove::<Engaged>();
        fight.act(3);
        assert_eq!((fight.count(waiting), fight.health()), (None, 50.0));
    }
}
