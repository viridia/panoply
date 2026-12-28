//! The combat clock ([combat.md](../../../docs/combat.md), Tempo): whole beats, which pass only as
//! the player walks or an action of theirs plays out, and what each foe does as one passes. It
//! draws nothing and needs no assets, so a fight can run headless.

use bevy::prelude::*;

use crate::{
    actor_control::angle_between,
    actor_physics::capsule,
    applied_status::{apply_status, close_openings, count_down_statuses, defends, will_answer},
    combat_log::log_combat,
    combat_moves::draw_move,
    combat_skill::draw_clip,
    heading_toward,
    player_skills::{interrupt_skill, start_queued_skill, turn_to, wind_up_skill},
    target::{ATTACK_INTERACTION, TARGET_INTERACTION},
    ActiveCombatRules, Actor, ActorIntent, ActorMotion, ActorScale, AppliedStatus, BlowSwing,
    CircleStand, CollisionSize, CombatEvent, CombatMode, CombatMoves, CombatRng, CombatSkill,
    Damage, DamageCause, Engaged, FightOrder, HealthState, HitReaction, LandedBlow, LeftOpen,
    LoggedActor, PlayClip, PlayerActor, PlayerSkills, PlayerTarget, PlayerThreat, SkillBook,
    SkillClip, SkillEffect, SkillRefusal, SkillTarget, StatusBearer, WindUp,
};

/// How far short of its length a beat counts as passed, in seconds: many ticks summed come out a
/// little short of the length they add up to.
const BEAT_TOLERANCE: f32 = 1e-3;

/// How far off facing the player a foe may begin a swing, in radians: as far as he turns, still
/// swinging, before it connects. Any less would hold blows that the player has been shown are due.
const STRIKE_ARC: f32 = 2.0 * std::f32::consts::FRAC_PI_3;

/// How far off facing the player a foe about to strike stops to turn, in radians.
const TURN_ARC: f32 = std::f32::consts::FRAC_PI_3;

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
    /// What is left of the player's action, in seconds; none of one that holds.
    action_left: f32,
    /// The status that the player's action holds on, and ends with, if it is one that holds.
    held_by: Option<Entity>,
    /// The length of a beat, as that action began.
    beat_secs: f32,
    /// Its time ran in the last tick.
    running: bool,
    /// The approach is over: walking costs beats.
    begun: bool,
    /// How much longer foes may move, in seconds.
    foe_secs: f32,
    /// Foes have been given the time of the beat under way.
    beat_lent: bool,
    /// Foes may move in this tick, the approach over.
    foes_released: bool,
}

impl CombatClock {
    /// An action of the player's is playing out, during which they can neither walk nor act.
    pub fn acting(&self) -> bool {
        self.action_left > 0.0 || self.held_by.is_some()
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// The beats run since combat began, with the part of the one under way.
    pub(crate) fn beats_run(&self, beat_secs: f32) -> f32 {
        self.beat as f32 + self.elapsed / beat_secs.max(BEAT_TOLERANCE)
    }

    /// Whether foes in combat may move: freely in the approach, and then for a whole beat as soon as
    /// any of it runs, finishing it while the player stands, so that a tap of a key does not jerk
    /// them.
    pub(crate) fn foes_move(&self) -> bool {
        self.foes_released || !self.begun
    }

    /// Settles whether foes may move in a tick of `dt` seconds, in which `beats` passed.
    fn time_foes(&mut self, dt: f32, beats: u32, beat_secs: f32) {
        if self.running && !self.beat_lent {
            self.foe_secs += beat_secs;
            self.beat_lent = true;
        }
        if beats > 0 {
            self.beat_lent = false;
        }
        self.foes_released = self.foe_secs > BEAT_TOLERANCE;
        self.foe_secs = (self.foe_secs - dt).max(0.0);
    }

    /// Begins an action that takes `price` beats, at least one, so that no turn is free. The beats
    /// pass as it plays out.
    pub fn spend(&mut self, price: u32, beat_secs: f32) {
        self.action_left = price.max(1) as f32 * beat_secs;
        self.beat_secs = beat_secs;
    }

    /// Whether a press now is kept for when the action under way ends: in its last beat, or at any
    /// time in one that holds, whose last beat nobody knows.
    pub fn takes_press(&self) -> bool {
        self.held_by.is_some()
            || (self.action_left > 0.0 && self.action_left <= self.beat_secs + BEAT_TOLERANCE)
    }

    /// Whether the interaction `name` may be used now, as far as the action under way goes.
    pub(crate) fn allows(&self, name: &str) -> bool {
        !self.acting()
            || name == TARGET_INTERACTION
            || (name == ATTACK_INTERACTION && self.takes_press())
    }

    /// How many beats pass before the player is next free to act, or `None` while an action holds.
    pub(crate) fn beats_until_free(&self) -> Option<u32> {
        if self.held_by.is_some() {
            return None;
        }
        if self.action_left <= 0.0 {
            return Some(0);
        }
        let until = self.elapsed + self.action_left + BEAT_TOLERANCE;
        Some((until / self.beat_secs) as u32)
    }

    /// Begins an action that lasts as long as `status` does. Statuses end only as beats do, so it
    /// costs whole beats too.
    pub(crate) fn hold(&mut self, status: Entity) {
        self.held_by = Some(status);
    }

    /// How long until the `beats`th beat from now passes, in seconds, the clock running. What was
    /// walked of the beat under way makes it sooner.
    pub(crate) fn secs_until_beat(&self, beats: u32, beat_secs: f32) -> f32 {
        beats as f32 * beat_secs - self.elapsed
    }

    /// Ends the player's action now, whatever was left of it.
    pub(crate) fn interrupt(&mut self) {
        self.action_left = 0.0;
        self.held_by = None;
    }

    /// Runs for a tick of `dt` seconds, if the player is `walking` or acting, and returns how many
    /// beats passed. An action ends the approach, during which walking is free.
    fn run(&mut self, dt: f32, walking: bool, beat_secs: f32) -> u32 {
        let acting = self.acting();
        self.begun |= acting;
        let walking = walking && self.begun;
        self.running = acting || walking;
        if self.held_by.is_some() {
            self.elapsed += dt;
        } else if acting {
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
        self.time_foes(dt, beats, beat_secs);
        beats
    }
}

/// Slower than this, in m/s, an actor has stopped.
const STOPPED_SPEED: f32 = 0.1;

/// Ends the approach as the first engaged foe arrives, with the player in his shortest reach and
/// before him, and stops: at his stand, or as near as whatever blocks him lets him. Ended as soon as
/// he had the player in reach, it would hold him at the very edge of it, and one a step behind him
/// just out of the player's. That is soon enough if the player is walking, or they could lead him
/// about for free.
pub(crate) fn end_approach(
    time: Res<Time>,
    combat: Res<CombatMode>,
    mut clock: ResMut<CombatClock>,
    player: Query<&ActorMotion, With<PlayerActor>>,
    engaged: Query<(&ActorMotion, &CircleStand), With<Engaged>>,
) {
    let Ok(player) = player.single() else {
        return;
    };
    let stopped = |motion: &ActorMotion| {
        let moved = motion.position.xz().distance(motion.previous.xz());
        moved <= STOPPED_SPEED * time.delta_secs()
    };
    if combat.0
        && !clock.begun
        && engaged.iter().any(|(motion, stand)| {
            !stand.must_close
                && faces_within(motion, player.position, TURN_ARC)
                && (stopped(motion) || !stopped(player))
        })
    {
        clock.begun = true;
    }
}

/// Runs the clock in combat, and has each beat that passes played. The action that starts or ends
/// combat plays out too. Out of combat, or with the player dead, the clock stands at nothing, and no
/// foe is committed to a move, nor is any status on anyone, or anyone left open, since they last by
/// the beat. A foe who takes a place commits to a move at once, the clock running or not, so that the player can plan
/// for it. A queued skill starts as the action under way ends, in the same tick, once that beat's blows have landed.
pub(crate) fn run_combat_clock(
    time: Res<Time>,
    rules: Res<ActiveCombatRules>,
    combat: Res<CombatMode>,
    mut clock: ResMut<CombatClock>,
    mut skills: ResMut<PlayerSkills>,
    player: Query<(&ActorIntent, Option<&HealthState>), With<PlayerActor>>,
    committed: Query<Entity, With<WindUp>>,
    uncommitted: Query<
        (),
        (
            With<PlayerThreat>,
            With<CombatMoves>,
            With<Engaged>,
            Without<WindUp>,
        ),
    >,
    statuses: Query<Entity, With<AppliedStatus>>,
    open: Query<Entity, With<LeftOpen>>,
    mut commands: Commands,
) {
    let Ok((intent, health)) = player.single() else {
        return;
    };
    let dead = health.is_some_and(HealthState::dead);
    if dead || !(combat.0 || clock.acting()) {
        clock.set_if_neq(CombatClock::default());
        skills.set_if_neq(PlayerSkills::default());
        for foe in &committed {
            commands.entity(foe).remove::<WindUp>();
        }
        for status in &statuses {
            commands.entity(status).despawn();
        }
        for actor in &open {
            commands.entity(actor).remove::<LeftOpen>();
        }
        return;
    }
    let mut next = *clock;
    let beats = next.run(time.delta_secs(), intent.speed != 0.0, rules.beat_secs);
    clock.set_if_neq(next);
    if !uncommitted.is_empty() {
        commands.queue(commit_foes);
    }
    for _ in 0..beats {
        commands.queue(pass_beat);
    }
    if skills.queued.is_some() {
        commands.queue(start_queued_skill);
    }
}

/// The player and their realm.
fn player_in_realm(world: &mut World) -> Option<(Entity, Entity)> {
    let mut players = world.query_filtered::<(Entity, &Actor), With<PlayerActor>>();
    let (player, actor) = players.single(world).ok()?;
    Some((player, actor.realm))
}

/// The living foes in `realm` with threat toward the player and a place in their circle, by their
/// [`FightOrder`] and then their entities, so that a seed gives the same draws.
fn foes_in_fight(world: &mut World, realm: Entity) -> Vec<Entity> {
    let mut foes: Vec<(Option<FightOrder>, Entity)> = world
        .query_filtered::<(Entity, &Actor, Option<&HealthState>, Option<&FightOrder>), (With<PlayerThreat>, With<CombatMoves>, With<Engaged>)>()
        .iter(world)
        .filter(|(_, actor, health, _)| {
            actor.realm == realm && !health.is_some_and(HealthState::dead)
        })
        .map(|(foe, .., order)| (order.copied(), foe))
        .collect();
    foes.sort();
    foes.into_iter().map(|(_, foe)| foe).collect()
}

/// Has each foe in the fight who has committed to no move commit to one.
fn commit_foes(world: &mut World) {
    let Some((player, realm)) = player_in_realm(world) else {
        return;
    };
    for foe in foes_in_fight(world, realm) {
        if world.get::<WindUp>(foe).is_none() {
            if let Some(gap) = gap_between(world, foe, player) {
                commit_to_move(world, foe, gap);
            }
        }
    }
}

/// Has `foe`, `gap` from the player, commit to one of its moves, none of its beats counted yet.
fn commit_to_move(world: &mut World, foe: Entity, gap: f32) {
    let drawn = world.resource_scope(|world, mut rng: Mut<CombatRng>| {
        let book = world.resource::<SkillBook>();
        draw_move(world.get::<CombatMoves>(foe)?, book, gap, &mut rng)
    });
    if let Some(skill) = drawn {
        log_combat(world, |world| CombatEvent::MoveDrawn {
            foe: LoggedActor::new(world, foe),
            skill: skill.name.clone(),
            beats: skill.beats_to_count(),
            gap,
        });
        world.entity_mut(foe).insert(WindUp { skill, count: 0 });
    }
}

/// Passes one beat: foes left open close, then each foe in the fight counts it toward the move it
/// has committed to, striking if that fills the count, and then commits to another. Once every blow
/// has landed, the skill the player is winding up lands if this was its last beat, the statuses
/// whose time is up end, and with them an action that held on one, and the player's skills recover
/// by a beat.
pub fn pass_beat(world: &mut World) {
    world.resource_mut::<CombatClock>().beat += 1;
    close_openings(world);
    let Some((player, realm)) = player_in_realm(world) else {
        return;
    };
    for foe in foes_in_fight(world, realm) {
        if is_dead(world, player) {
            return;
        }
        if let Some(gap) = gap_between(world, foe, player) {
            take_beat(world, foe, player, gap);
        }
    }
    if !is_dead(world, player) {
        wind_up_skill(world, player);
    }
    let held_by = world.resource::<CombatClock>().held_by;
    let answered = held_by
        .and_then(|status| world.get::<AppliedStatus>(status))
        .is_some_and(|applied| applied.blow_taken && !applied.answers.is_empty());
    count_down_statuses(world);
    if !world.resource::<PlayerSkills>().cooldowns.is_empty() {
        world.resource_mut::<PlayerSkills>().end_beat();
    }
    if held_by.is_some_and(|status| world.get_entity(status).is_err()) {
        world.resource_mut::<CombatClock>().held_by = None;
        // A clip held for as long as it might have lasted goes with it, but not its answer to a blow.
        if !answered
            && world
                .get::<PlayClip>(player)
                .is_some_and(|play| play.hold.is_some())
        {
            world.entity_mut(player).remove::<PlayClip>();
        }
    }
}

/// What the beats allow actors to do, over what their own body actions asked of them this tick, which
/// carry on once they may: foes in combat move only when the clock lets them; one swinging, or
/// reacting to a blow, stands his ground, turning to face the player, as does one who could strike on
/// the next beat but for facing away, though any other counting toward a blow follows them; and the
/// player does not walk while an action of theirs plays out, or the walking would be free.
pub(crate) fn hold_to_beats(
    clock: Res<CombatClock>,
    combat: Res<CombatMode>,
    mut player: Query<
        (
            &ActorMotion,
            &mut ActorIntent,
            Option<&CollisionSize>,
            Option<&ActorScale>,
        ),
        With<PlayerActor>,
    >,
    mut foes: Query<
        (
            &ActorMotion,
            &mut ActorIntent,
            Has<PlayClip>,
            Has<HitReaction>,
            Option<&WindUp>,
            Option<&HealthState>,
        ),
        (With<PlayerThreat>, With<CombatMoves>, Without<PlayerActor>),
    >,
) {
    let Ok((player, mut intent, size, scale)) = player.single_mut() else {
        return;
    };
    let body = capsule(size, scale).radius;
    if clock.acting() {
        intent.speed = 0.0;
    }
    for (motion, mut intent, swinging, reacting, wind_up, health) in &mut foes {
        // Out of combat, a foe with threat pursues freely, until combat starts again.
        if !combat.0 || health.is_some_and(HealthState::dead) {
            continue;
        }
        let gap = motion.position.xz().distance(player.position.xz()) - body;
        let turning_to_strike = wind_up.is_some_and(|wind_up| {
            wind_up.beats_left() <= 1 && wind_up.skill.foe_reach().is_some_and(|reach| gap <= reach)
        }) && !faces_within(motion, player.position, TURN_ARC);
        if !clock.foes_move() {
            *intent = ActorIntent {
                heading: motion.facing,
                ..default()
            };
        } else if swinging || reacting || turning_to_strike {
            *intent = ActorIntent {
                heading: heading_toward(motion.position, player.position),
                ..default()
            };
        }
    }
}

/// Does what `skill`, used by `user` on `target`, does, and returns the first status it applied. A
/// blow is seen as `swing`.
pub(crate) fn apply_effects(
    world: &mut World,
    user: Entity,
    skill: &CombatSkill,
    target: Entity,
    swing: BlowSwing,
) -> Option<Entity> {
    log_combat(world, |world| CombatEvent::SkillUsed {
        user: LoggedActor::new(world, user),
        skill: skill.name.clone(),
        target: LoggedActor::new(world, target),
    });
    let mut first = None;
    for effect in &skill.effects {
        match effect {
            SkillEffect::Damage { amount } => Damage {
                target,
                amount: *amount,
                cause: DamageCause::Blow {
                    striker: user,
                    swing,
                    skill_sound: skill.strike_sound.clone(),
                },
            }
            .apply(world),
            SkillEffect::ApplyStatus { status, on } => {
                let bearer = match on {
                    StatusBearer::Target => target,
                    StatusBearer::User => user,
                };
                match world.resource::<SkillBook>().status(status).cloned() {
                    Some(status) => {
                        let answers = skill.answer_clips.clone();
                        let applied = apply_status(world, bearer, status, answers);
                        first.get_or_insert(applied);
                    }
                    None => error!("{}: no status {status:?}", skill.name),
                }
            }
        }
    }
    first
}

/// Whether the player may use the interaction `name` now: alive, and with no action playing out,
/// unless it takes no time, or is an attack and the action takes a press.
pub(crate) fn player_can_use(world: &mut World, name: &str) -> bool {
    let free = world.resource::<CombatClock>().allows(name);
    let mut players = world.query_filtered::<&HealthState, With<PlayerActor>>();
    free && !players.single(world).is_ok_and(HealthState::dead)
}

pub(crate) fn is_dead(world: &World, actor: Entity) -> bool {
    world
        .get::<HealthState>(actor)
        .is_some_and(HealthState::dead)
}

/// How far `striker` must reach to strike `struck`: from its center to their body, across the
/// ground.
pub(crate) fn gap_between(world: &World, striker: Entity, struck: Entity) -> Option<f32> {
    let to = world.get::<ActorMotion>(struck)?.position.xz();
    let from = world.get::<ActorMotion>(striker)?.position.xz();
    let body = capsule(
        world.get::<CollisionSize>(struck),
        world.get::<ActorScale>(struck),
    );
    Some(from.distance(to) - body.radius)
}

/// Whether one moving as `motion` faces `at` to within `arc` radians.
fn faces_within(motion: &ActorMotion, at: Vec3, arc: f32) -> bool {
    angle_between(motion.facing, heading_toward(motion.position, at)).abs() <= arc
}

/// What `foe` does with a beat, `gap` from the player. A blow whose count is full waits, ready,
/// until the player is in its reach on a beat and he faces them, so that walking away only puts it
/// off.
fn take_beat(world: &mut World, foe: Entity, player: Entity, gap: f32) {
    let faces = match (
        world.get::<ActorMotion>(foe),
        world.get::<ActorMotion>(player),
    ) {
        (Some(motion), Some(player)) => faces_within(motion, player.position, STRIKE_ARC),
        _ => false,
    };
    if let Some(mut wind_up) = world.get_mut::<WindUp>(foe) {
        wind_up.count = (wind_up.count + 1).min(wind_up.skill.beats_to_count());
        if !wind_up.full() {
            return;
        }
        let skill = wind_up.skill.clone();
        let held = match skill.foe_reach() {
            Some(reach) if reach < gap => Some(SkillRefusal::OutOfReach { gap, reach }),
            Some(_) if !faces => Some(SkillRefusal::FacingAway),
            _ => None,
        };
        if let Some(reason) = held {
            log_combat(world, |world| CombatEvent::SkillRefused {
                user: LoggedActor::new(world, foe),
                skill: skill.name,
                reason,
            });
            return;
        }
        let at = world.resource::<Time>().elapsed_secs();
        let clip = draw_clip(world, &skill.clips);
        let swing = clip.as_ref().map(SkillClip::swing).unwrap_or_default();
        let mut striker = world.entity_mut(foe);
        striker.remove::<WindUp>().insert(LandedBlow {
            beats: skill.beats_to_count(),
            at,
        });
        if let Some(clip) = clip {
            striker.insert(clip.play());
        }
        match skill.target {
            SkillTarget::User => {
                apply_effects(world, foe, &skill, foe, swing);
            }
            SkillTarget::Foe { .. } => {
                if will_answer(world, player) {
                    turn_to(world, player, foe);
                }
                let interrupts = skill.heavy && !defends(world, player);
                apply_effects(world, foe, &skill, player, swing);
                if interrupts {
                    interrupt_skill(world, player, foe);
                }
                let mut target = world.resource_mut::<PlayerTarget>();
                if target.0.is_none() {
                    target.0 = Some(foe);
                }
            }
        }
    }
    commit_to_move(world, foe, gap);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        combat_skill::{skill_ref, tests::blow},
        forecast_blows,
        player_skills::{follow_foe_approached, press_slot, StrikeApproach},
        CombatLog, CombatLogEntry, CombatMove, QueuedSkill, RouteTo, Statuses, TurnTo,
    };

    const TICK: f32 = 1.0 / 64.0;

    /// The bar's slots.
    const STRIKE: usize = 0;
    const GUARD: usize = 1;
    const DODGE: usize = 2;
    const RIPOSTE: usize = 3;

    /// A fight with no assets or rendering: a player with 50 health, and foes with one move each.
    struct Fight {
        world: World,
        realm: Entity,
        player: Entity,
    }

    impl Fight {
        fn new() -> Self {
            let mut world = World::new();
            // The approach over, unless a test is of that.
            world.insert_resource(CombatClock {
                begun: true,
                ..default()
            });
            world.init_resource::<PlayerSkills>();
            world.init_resource::<ActiveCombatRules>();
            world.init_resource::<PlayerTarget>();
            world.insert_resource(SkillBook::shipped());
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

        /// A foe facing the player.
        fn foe(&mut self, at: Vec3, beats: u32, damage: f32) -> Entity {
            let foe = spawn_actor(&mut self.world, self.realm, at);
            let facing = heading_toward(at, Vec3::ZERO);
            self.world
                .entity_mut(foe)
                .insert(ActorMotion::standing_at(at, facing));
            let skill = self
                .world
                .resource_mut::<SkillBook>()
                .add_skill(&format!("{beats} for {damage}"), blow(beats, damage, 1.5));
            let moves = vec![CombatMove { skill, weight: 1.0 }];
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

        fn press(&mut self, slot: usize, target: Option<Entity>) {
            press_slot(&mut self.world, QueuedSkill { slot, target });
        }

        /// The player uses the skill in `slot`, on `target`, and it plays out.
        fn use_skill(&mut self, slot: usize, target: Option<Entity>) {
            self.press(slot, target);
            assert!(self.clock().acting(), "slot {slot} did not start");
            while self.clock().acting() {
                self.tick();
            }
        }

        fn skills(&self) -> PlayerSkills {
            self.world.resource::<PlayerSkills>().clone()
        }

        fn players_clip(&self) -> Option<String> {
            let play = self.world.get::<PlayClip>(self.player)?;
            Some(play.clip.clone())
        }

        fn has_status(&self) -> bool {
            self.world.get::<Statuses>(self.player).is_some()
        }

        /// The health lost since the player last had all of it, which they have again.
        fn health_lost(&mut self) -> f32 {
            let mut health = self.world.get_mut::<HealthState>(self.player).unwrap();
            50.0 - std::mem::replace(&mut health.current, 50.0)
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

    /// A foe commits to a move meanwhile, however far off he is, so that the player can plan for it.
    #[test]
    fn no_beat_passes_while_the_player_stands() {
        let mut fight = Fight::new();
        let foes = [fight.foe(NEAR, 1, 9.0), fight.foe(NEAR * 4.0, 1, 9.0)];
        fight.tick();
        assert_eq!(foes.map(|foe| fight.count(foe)), [Some(0), Some(0)]);
        fight.run(10.0);
        assert_eq!((fight.clock().beat, fight.health()), (0, 50.0));
        assert_eq!(foes.map(|foe| fight.count(foe)), [Some(0), Some(0)]);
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

    /// Two foes 4 m off notice the player, and one has him in reach before the other.
    #[test]
    fn an_approach_costs_no_beats_until_a_foe_arrives() {
        let mut fight = Fight::new();
        fight.world.insert_resource(CombatClock::default());
        let far = Vec3::X * 4.0;
        let foes = [fight.foe(far, 1, 9.0), fight.foe(-far, 1, 9.0)];
        // Asked to walk, each keeps his speed only while he may move.
        let moving = |fight: &mut Fight| {
            for foe in foes {
                let motion = fight.world.get::<ActorMotion>(foe).unwrap();
                let intent = ActorIntent {
                    heading: motion.facing,
                    speed: 3.0,
                    ..default()
                };
                fight.world.entity_mut(foe).insert(intent);
            }
            let world = &mut fight.world;
            world
                .run_system_cached(crate::combat_circle::order_circle)
                .unwrap();
            world.run_system_cached(end_approach).unwrap();
            world.run_system_cached(run_combat_clock).unwrap();
            world.run_system_cached(hold_to_beats).unwrap();
            foes.map(|foe| world.get::<ActorIntent>(foe).unwrap().speed > 0.0)
        };
        fight.intend(3.0);
        for _ in 0..200 {
            assert_eq!(moving(&mut fight), [true, true]);
        }
        fight.intend(0.0);
        assert_eq!((fight.clock().beat, fight.clock().elapsed), (0, 0.0));
        let put = |fight: &mut Fight, facing: f32| {
            let motion = ActorMotion::standing_at(NEAR, facing);
            fight.world.entity_mut(foes[0]).insert(motion);
        };
        // Near but turned away, he has yet to arrive.
        let toward = heading_toward(NEAR, Vec3::ZERO);
        put(&mut fight, toward + std::f32::consts::PI);
        assert!(moving(&mut fight)[1]);
        // Nor has he while still on his way to his stand, unless the player walks.
        put(&mut fight, toward);
        let step = |fight: &mut Fight, actor: Entity, back: Vec3| {
            let mut motion = fight.world.get_mut::<ActorMotion>(actor).unwrap();
            motion.previous = motion.position + back;
        };
        step(&mut fight, foes[0], Vec3::X * 0.05);
        assert_eq!(moving(&mut fight), [true, true]);
        let player = fight.player;
        step(&mut fight, player, Vec3::Z * 0.05);
        assert_eq!(moving(&mut fight), [false, false]);
        fight.world.insert_resource(CombatClock::default());
        step(&mut fight, player, Vec3::ZERO);
        put(&mut fight, toward);
        assert_eq!(moving(&mut fight), [false, false]);
        assert_eq!(fight.count(foes[0]), Some(0));
        // From here walking costs beats.
        fight.walk(fight.beat_secs() + TICK);
        assert_eq!(fight.clock().beat, 1);
    }

    #[test]
    fn an_action_ends_the_approach() {
        let mut fight = Fight::new();
        fight.world.insert_resource(CombatClock::default());
        fight.foe(Vec3::X * 4.0, 5, 9.0);
        fight.tick();
        assert!(fight.clock().foes_move());
        fight.act(1);
        fight.tick();
        assert!(!fight.clock().foes_move());
    }

    /// A tap of a key, then standing, then walking on into the next beat: how many ticks foes move
    /// in each. A beat is 38.4 ticks.
    #[test]
    fn foes_move_by_whole_beats() {
        let mut fight = Fight::new();
        let found = [(3.0, 3), (0.0, 200), (3.0, 39)].map(|(speed, ticks)| {
            fight.intend(speed);
            let moved = (0..ticks).filter(|_| {
                fight.tick();
                fight.clock().foes_move()
            });
            moved.count() as i32
        });
        let expected = [3, 36, 3];
        let near = found.iter().zip(expected).all(|(a, b)| (a - b).abs() <= 1);
        assert!(near, "{found:?}, not {expected:?}");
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
        // Committed before the first beat, he counts three; the third lands it, and he commits again.
        assert_eq!(
            seen,
            [
                (Some(1), 50.0),
                (Some(2), 50.0),
                (Some(0), 41.0),
                (Some(1), 41.0),
                (Some(2), 41.0),
            ]
        );
        assert_eq!(fight.world.resource::<PlayerTarget>().0, Some(foe));
    }

    #[test]
    fn a_full_count_waits_for_the_player_to_come_in_reach() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 2, 9.0);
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

    /// He stands and turns to them in the beat that he could strike on, not walking on.
    #[test]
    fn a_foe_facing_away_turns_before_he_strikes() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 2, 9.0);
        let toward = heading_toward(NEAR, Vec3::ZERO);
        let away = toward + std::f32::consts::PI;
        let walking = ActorIntent {
            heading: away,
            speed: 1.0,
            ..default()
        };
        fight
            .world
            .entity_mut(foe)
            .insert((ActorMotion::standing_at(NEAR, away), walking));
        let asked = |fight: &mut Fight| {
            // As the clock runs.
            fight.press(STRIKE, Some(foe));
            fight.tick();
            fight.world.run_system_cached(hold_to_beats).unwrap();
            let intent = fight.world.get::<ActorIntent>(foe).unwrap();
            let asked = (intent.heading, intent.speed);
            while fight.clock().acting() {
                fight.tick();
            }
            asked
        };
        assert_eq!(asked(&mut fight), (away, 1.0), "a beat too soon");
        assert_eq!(asked(&mut fight), (toward, 0.0));
        assert_eq!((fight.count(foe), fight.health()), (Some(2), 50.0));
        // Side on, as one walking round the circle is, he turns as he swings.
        let sideways = toward + std::f32::consts::FRAC_PI_2;
        fight.world.get_mut::<ActorMotion>(foe).unwrap().facing = sideways;
        fight.act(1);
        assert_eq!(fight.health(), 41.0);
    }

    #[test]
    fn a_blow_leaves_the_players_own_target_alone() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 1, 9.0);
        let other = fight.foe(-NEAR * 4.0, 1, 9.0);
        fight.world.resource_mut::<PlayerTarget>().0 = Some(other);
        fight.act(1);
        assert_eq!(fight.health(), 41.0);
        assert_eq!(fight.world.resource::<PlayerTarget>().0, Some(other));
    }

    #[test]
    fn a_fight_lost_stops_the_clock() {
        let mut fight = Fight::new();
        let foes = [fight.foe(NEAR, 1, 60.0), fight.foe(-NEAR, 1, 60.0)];
        fight.act(1);
        assert_eq!(fight.health(), 0.0);
        fight.walk(5.0);
        assert_eq!(fight.clock(), CombatClock::default());
        assert_eq!(foes.map(|foe| fight.count(foe)), [None, None]);
    }

    #[test]
    fn a_guard_holds_until_a_blow_and_softens_every_blow_of_its_beat() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 3, 10.0);
        fight.foe(-NEAR, 3, 20.0);
        fight.use_skill(GUARD, None);
        assert_eq!(fight.clock().beat, 3, "held three beats, to the blows");
        assert!((fight.health_lost() - 9.0).abs() < 1e-3);
        // It is over: the next blows land whole.
        assert!(!fight.has_status());
        fight.act(3);
        assert_eq!(fight.health_lost(), 30.0);
    }

    /// The first to strike of two, whoever the player faces or fights.
    #[test]
    fn a_guard_turns_to_the_foe_whose_blow_it_answers() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 20, 10.0);
        let beside = Vec3::new(0.0, 0.0, 1.2);
        fight.foe(beside, 3, 10.0);
        fight.use_skill(GUARD, None);
        let turn = fight.world.get::<TurnTo>(fight.player).unwrap();
        assert_eq!(turn.heading, heading_toward(Vec3::ZERO, beside));
        // An unguarded blow turns no one.
        fight.world.entity_mut(fight.player).remove::<TurnTo>();
        fight.act(3);
        assert!(fight.health_lost() > 10.0);
        assert!(fight.world.get::<TurnTo>(fight.player).is_none());
    }

    #[test]
    fn a_guard_no_blow_meets_ends_by_itself() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 20, 10.0);
        fight.use_skill(GUARD, None);
        assert_eq!(fight.clock().beat, 5);
        assert!(!fight.has_status());
        assert_eq!(fight.players_clip(), None, "answered no blow");
    }

    /// The answer starts with the blow, not the guard, and outlasts the guard, unless a queued skill
    /// takes its place.
    #[test]
    fn a_guard_answers_as_the_blow_lands() {
        for queued in [false, true] {
            let mut fight = Fight::new();
            let foe = fight.foe(NEAR, 3, 10.0);
            fight.press(GUARD, None);
            while fight.world.get::<PlayClip>(foe).is_none() {
                assert_eq!(fight.players_clip(), None, "before the blow");
                fight.tick();
            }
            assert_eq!(fight.players_clip().as_deref(), Some("Block"));
            assert!(!fight.has_status(), "the guard is over");
            if queued {
                fight.press(STRIKE, Some(foe));
                assert_eq!(fight.players_clip().as_deref(), Some("Punch"));
            }
        }
    }

    /// Whatever the player does next, a riposte is for that action or none, and a guard that no blow
    /// met, or a dodge, opens nobody.
    #[test]
    fn a_guarded_blow_opens_its_striker_for_one_action() {
        let ripostes = |defense: usize, between: fn(&mut Fight, Entity)| {
            let mut fight = Fight::new();
            let foe = fight.foe(NEAR, 1, 10.0);
            fight.tick();
            fight.press(RIPOSTE, Some(foe));
            assert!(!fight.clock().acting(), "nobody is open yet");
            fight.use_skill(defense, None);
            between(&mut fight, foe);
            fight.press(RIPOSTE, Some(foe));
            fight.clock().acting()
        };
        assert!(ripostes(GUARD, |_, _| ()));
        assert!(
            ripostes(GUARD, |fight, _| fight.run(10.0)),
            "no beat passed"
        );
        assert!(!ripostes(GUARD, |fight, foe| fight.use_skill(STRIKE, Some(foe))));
        assert!(!ripostes(GUARD, |fight, _| {
            fight.walk(fight.beat_secs() + TICK);
        }));
        assert!(!ripostes(DODGE, |_, _| ()));
    }

    /// It cannot be queued while the opening would have closed by the time it began.
    #[test]
    fn a_riposte_is_not_queued() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 3, 10.0);
        fight.press(GUARD, None);
        fight.press(RIPOSTE, Some(foe));
        assert_eq!(fight.skills().queued, None, "before the blow");
        while fight.clock().acting() {
            fight.tick();
        }
        fight.press(STRIKE, Some(foe));
        fight.press(RIPOSTE, Some(foe));
        assert_eq!(fight.skills().queued, None, "behind a strike");
    }

    /// The foe who was guarded against is struck, though the target is another, who stays the
    /// target; and the other's blow meets the guard, which opens nobody again.
    #[test]
    fn a_riposte_strikes_the_open_foe_with_the_guard_up() {
        let mut fight = Fight::new();
        let open = fight.foe(NEAR, 2, 10.0);
        let other = fight.foe(-NEAR, 3, 20.0);
        fight.world.resource_mut::<PlayerTarget>().0 = Some(other);
        fight.use_skill(GUARD, None);
        assert!((fight.health_lost() - 3.0).abs() < 1e-3);
        fight.use_skill(RIPOSTE, Some(other));
        let health = |foe| fight.world.get::<HealthState>(foe).unwrap().current;
        assert_eq!((health(open), health(other)), (30.0, 50.0));
        assert_eq!(fight.world.resource::<PlayerTarget>().0, Some(other));
        assert!((fight.health_lost() - 6.0).abs() < 1e-3);
        fight.press(RIPOSTE, Some(other));
        assert!(!fight.clock().acting(), "a riposte opened him");
    }

    #[test]
    fn a_dodge_avoids_every_blow_of_its_one_beat() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 1, 10.0);
        fight.foe(-NEAR, 1, 20.0);
        // Once committed, both strike on every beat.
        fight.tick();
        fight.use_skill(DODGE, None);
        assert_eq!(fight.clock().beat, 1);
        assert_eq!(fight.health_lost(), 0.0);
        let clip = fight.players_clip().expect("no answer to the blow");
        assert!(
            ["DodgeJump", "CrouchIdle"].contains(&clip.as_str()),
            "{clip}"
        );
        fight.act(1);
        assert_eq!(fight.health_lost(), 30.0);
    }

    /// It waits for a blow that is due, to play with the swing, though the foe has yet to close.
    #[test]
    fn a_dodge_shows_at_once_with_no_blow_coming() {
        for (beats, off, at_once) in [
            (3, 1.2, true),
            (1, 1.2, false),
            (1, 3.0, false),
            (1, 9.0, true),
        ] {
            let mut fight = Fight::new();
            fight.foe(Vec3::X * off, beats, 10.0);
            fight.tick();
            fight.press(DODGE, None);
            assert!(fight.clock().acting());
            assert_eq!(
                fight.players_clip().is_some(),
                at_once,
                "a blow of {beats} beats from {off} m off"
            );
        }
    }

    /// Its cooldown is counted in beats, whatever passes them, so it meets every blow that is five
    /// apart, and may be queued in the beat it recovers on.
    #[test]
    fn a_dodge_recovers_by_the_beat() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 5, 10.0);
        fight.act(4);
        fight.use_skill(DODGE, None);
        assert_eq!(fight.health_lost(), 0.0);
        fight.run(10.0);
        fight.press(DODGE, None);
        assert!(!fight.clock().acting(), "recovered while standing");
        fight.act(1);
        fight.walk(fight.beat_secs() + TICK);
        fight.act(1);
        fight.press(STRIKE, Some(foe));
        fight.press(DODGE, None);
        assert_eq!(fight.skills().queued.map(|press| press.slot), Some(DODGE));
        while fight.clock().beat < 10 {
            fight.tick();
        }
        assert_eq!(fight.health_lost(), 0.0);
        assert!(fight.world.get::<LandedBlow>(foe).is_some());
    }

    #[test]
    fn a_defense_needs_a_foe_who_may_strike() {
        let mut fight = Fight::new();
        let waiting = fight.foe(NEAR, 1, 9.0);
        fight.world.entity_mut(waiting).remove::<Engaged>();
        fight.press(GUARD, None);
        assert!(!fight.clock().acting());
        assert!(!fight.has_status());
    }

    /// Three cuts, each pressed in the last beat of the one before, cost what three pressed one
    /// after another do.
    #[test]
    fn a_queued_skill_starts_with_no_beat_lost_or_gained() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 20, 9.0);
        let beat_secs = fight.beat_secs();
        fight.press(STRIKE, Some(foe));
        let mut ticks = 0;
        for _ in 0..2 {
            fight.press(STRIKE, Some(foe));
            assert!(fight.skills().queued.is_some());
            while fight.skills().queued.is_some() {
                fight.tick();
                ticks += 1;
            }
            assert!(fight.clock().acting(), "a gap between two cuts");
        }
        while fight.clock().acting() {
            fight.tick();
            ticks += 1;
        }
        assert_eq!(fight.clock().beat, 3);
        assert!(ticks <= 3 * (beat_secs / TICK).ceil() as u32);
        assert_eq!(fight.world.get::<HealthState>(foe).unwrap().current, 20.0);
    }

    /// A dead foe's place is empty for a whole beat, however much of one was left over when he died;
    /// but with nobody left, and no action to pass the beats, the next comes at once.
    #[test]
    fn a_dead_foes_place_stays_empty_for_a_beat() {
        let mut fight = Fight::new();
        let foes = [1.0, 1.01, 1.02].map(|far| fight.foe(NEAR * far, 20, 9.0));
        fight.world.entity_mut(foes[2]).remove::<Engaged>();
        let tick = |fight: &mut Fight| {
            fight
                .world
                .run_system_cached(crate::combat_circle::order_circle)
                .unwrap();
            fight.tick();
        };
        let waits = |fight: &Fight| fight.world.get::<Engaged>(foes[2]).is_none();
        fight.walk(0.5);
        tick(&mut fight);
        fight.world.get_mut::<HealthState>(foes[0]).unwrap().current = 1.0;
        fight.press(STRIKE, Some(foes[0]));
        let mut secs = 0.0;
        while waits(&fight) {
            tick(&mut fight);
            secs += TICK;
            assert!(secs < 2.0, "never taken");
        }
        let beat_secs = fight.beat_secs();
        assert!((secs - beat_secs).abs() < 3.0 * TICK, "taken in {secs} s");

        for foe in [foes[1], foes[2]] {
            fight.world.get_mut::<HealthState>(foe).unwrap().current = 0.0;
        }
        while fight.clock().acting() {
            tick(&mut fight);
        }
        let last = fight.foe(NEAR, 20, 9.0);
        fight.world.entity_mut(last).remove::<Engaged>();
        tick(&mut fight);
        assert!(fight.world.get::<Engaged>(last).is_some());
    }

    impl Fight {
        /// Gives the player, whose hands are bare, a Thrust in place of the Guard, and has them use
        /// it on `foe`.
        fn thrust(&mut self, foe: Entity) {
            let mut rules = self.world.resource_mut::<ActiveCombatRules>();
            rules.0.unarmed_skills[THRUST] = skill_ref("Thrust");
            self.press(THRUST, Some(foe));
            assert!(self.clock().acting());
        }

        /// A foe whose one blow is heavy.
        fn heavy_foe(&mut self, at: Vec3, beats: u32) -> Entity {
            let foe = self.foe(at, beats, 10.0);
            let skill = CombatSkill {
                heavy: true,
                ..blow(beats, 10.0, 1.5)
            };
            let mut book = self.world.resource_mut::<SkillBook>();
            let skill = book.add_skill("heavy", skill);
            let mut moves = self.world.get_mut::<CombatMoves>(foe).unwrap();
            moves.moves = vec![CombatMove { skill, weight: 1.0 }];
            foe
        }

        fn health_of(&self, actor: Entity) -> f32 {
            self.world.get::<HealthState>(actor).unwrap().current
        }
    }

    const THRUST: usize = 1;

    /// Whatever part of a beat has been walked already, its clip connects on the beat it lands.
    #[test]
    fn a_thrust_lands_once_wound_up() {
        for walked in [0.0, 0.3] {
            let mut fight = Fight::new();
            let foe = fight.foe(NEAR, 20, 9.0);
            fight.walk(walked);
            fight.thrust(foe);
            let play = fight.world.get::<PlayClip>(fight.player).unwrap();
            let connects = play.hit_ends_after.unwrap();
            let mut secs = 0.0;
            while fight.health_of(foe) == 50.0 {
                assert!(fight.clock().acting(), "never landed");
                fight.tick();
                secs += TICK;
            }
            assert_eq!((fight.clock().beat, fight.health_of(foe)), (2, 25.0));
            assert!((secs - connects).abs() < 2.0 * TICK, "{secs}, {connects}");
            while fight.clock().acting() {
                fight.tick();
            }
            assert_eq!((fight.clock().beat, fight.health_of(foe)), (2, 25.0));
        }
    }

    /// On its last beat too, since foes strike first, and what was queued behind it goes.
    #[test]
    fn a_heavy_blow_interrupts_a_thrust() {
        for beats in [1, 2] {
            let mut fight = Fight::new();
            let foe = fight.heavy_foe(NEAR, beats);
            fight.tick();
            fight.thrust(foe);
            while fight.clock().acting() {
                if fight.clock().takes_press() && fight.skills().queued.is_none() {
                    fight.press(STRIKE, Some(foe));
                }
                fight.tick();
            }
            assert_eq!(fight.clock().beat, beats, "its other beats are not spent");
            assert_eq!((fight.health(), fight.health_of(foe)), (40.0, 50.0));
            let skills = fight.skills();
            assert_eq!((skills.queued, skills.winding_up), (None, None));
            assert_eq!(fight.players_clip(), None);
        }
    }

    #[test]
    fn a_light_blow_or_one_softened_interrupts_no_thrust() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 1, 10.0);
        fight.tick();
        fight.thrust(foe);
        while fight.clock().acting() {
            fight.tick();
        }
        assert_eq!((fight.health(), fight.health_of(foe)), (30.0, 25.0));

        let mut fight = Fight::new();
        let foe = fight.heavy_foe(NEAR, 2);
        fight.tick();
        let book = fight.world.resource::<SkillBook>();
        let guard = book.skill(&skill_ref("Guard")).unwrap().clone();
        let player = fight.player;
        apply_effects(&mut fight.world, player, &guard, player, default());
        fight.thrust(foe);
        while fight.clock().acting() {
            fight.tick();
        }
        assert_eq!(fight.health_of(foe), 25.0);
    }

    /// As when something else kills him first.
    #[test]
    fn a_thrust_at_a_foe_who_has_died_does_nothing() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 20, 9.0);
        fight.thrust(foe);
        fight.world.get_mut::<HealthState>(foe).unwrap().current = 0.0;
        while fight.clock().acting() {
            fight.tick();
        }
        assert_eq!((fight.clock().beat, fight.skills().winding_up), (2, None));
    }

    #[test]
    fn a_press_is_kept_only_in_an_actions_last_beat() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 20, 9.0);
        let beat_secs = fight.beat_secs();
        fight
            .world
            .resource_mut::<CombatClock>()
            .spend(2, beat_secs);
        fight.press(GUARD, None);
        assert_eq!(fight.skills().queued, None, "two beats left");
        fight.run(fight.beat_secs() + TICK);
        fight.press(GUARD, None);
        assert_eq!(fight.skills().queued.map(|press| press.slot), Some(GUARD));
        // Another takes its place, and the same again takes it back.
        fight.press(DODGE, None);
        let queued = fight.skills().queued.map(|press| press.slot);
        assert_eq!(queued, Some(DODGE));
        fight.press(DODGE, None);
        assert_eq!(fight.skills().queued, None);
        fight.run(fight.beat_secs());
        assert_eq!((fight.clock().acting(), fight.clock().beat), (false, 2));
    }

    #[test]
    fn a_guard_takes_a_press_at_any_time_to_follow_the_blow() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 3, 10.0);
        fight.press(GUARD, None);
        fight.press(STRIKE, Some(foe));
        while fight.skills().queued.is_some() {
            assert_eq!(fight.world.get::<HealthState>(foe).unwrap().current, 50.0);
            fight.tick();
        }
        assert_eq!(fight.clock().beat, 3);
        assert!((fight.health_lost() - 3.0).abs() < 1e-3);
        assert_eq!(fight.world.get::<HealthState>(foe).unwrap().current, 40.0);
    }

    #[test]
    fn a_queued_skill_is_dropped_once_it_cannot_be_used() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 20, 9.0);
        fight.press(STRIKE, Some(foe));
        fight.press(STRIKE, Some(foe));
        fight.world.get_mut::<HealthState>(foe).unwrap().current = 0.0;
        fight.tick();
        assert_eq!(fight.skills().queued, None);
        assert!(fight.clock().acting(), "the first plays out");
        // So is a defense once nobody may strike.
        fight.press(GUARD, None);
        assert!(fight.skills().queued.is_some());
        fight.world.entity_mut(foe).remove::<Engaged>();
        fight.tick();
        assert_eq!(fight.skills().queued, None);
    }

    /// Targets a foe 4.8 m off and strikes at him, which sets the player walking there.
    fn approaching() -> (Fight, Entity) {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR * 4.0, 20, 9.0);
        fight.world.resource_mut::<PlayerTarget>().0 = Some(foe);
        fight.press(STRIKE, Some(foe));
        (fight, foe)
    }

    fn follow(fight: &mut Fight) {
        follow_foe_approached(&mut fight.world);
        fight.world.flush();
    }

    fn route(fight: &Fight) -> Option<RouteTo> {
        fight.world.get::<RouteTo>(fight.player).cloned()
    }

    fn put(fight: &mut Fight, actor: Entity, at: Vec3) {
        fight.world.get_mut::<ActorMotion>(actor).unwrap().position = at;
    }

    #[test]
    fn a_strike_out_of_reach_walks_to_the_foe_and_lands_once_he_is_in_it() {
        let (mut fight, foe) = approaching();
        let health = |fight: &Fight| fight.world.get::<HealthState>(foe).unwrap().current;
        assert!(!fight.clock().acting(), "struck out of reach");
        assert_eq!(route(&fight).unwrap().goal, NEAR * 4.0);
        follow(&mut fight);
        assert_eq!(health(&fight), 50.0);
        // He goes off, and the route with him.
        put(&mut fight, foe, NEAR * 5.0);
        follow(&mut fight);
        assert_eq!(route(&fight).unwrap().goal, NEAR * 5.0);
        let player = fight.player;
        put(&mut fight, player, NEAR * 4.0);
        follow(&mut fight);
        assert!(fight.clock().acting());
        assert_eq!((health(&fight), route(&fight)), (40.0, None));
        assert!(fight.world.get::<StrikeApproach>(player).is_none());
    }

    #[test]
    fn whatever_ends_the_walk_to_a_foe_gives_up_the_strike() {
        type Ends = fn(&mut Fight, Entity);
        let ends: [(&str, Ends); 4] = [
            ("walking", |fight, _| {
                fight.world.entity_mut(fight.player).remove::<RouteTo>();
            }),
            ("another target", |fight, _| {
                fight.world.resource_mut::<PlayerTarget>().0 = None;
            }),
            ("his death", |fight, foe| {
                fight.world.get_mut::<HealthState>(foe).unwrap().current = 0.0;
            }),
            ("the same press", |fight, foe| {
                fight.press(STRIKE, Some(foe));
            }),
        ];
        for (what, end) in ends {
            let (mut fight, foe) = approaching();
            end(&mut fight, foe);
            follow(&mut fight);
            assert_eq!(route(&fight), None, "{what}");
            let player = fight.player;
            put(&mut fight, player, NEAR * 3.0);
            follow(&mut fight);
            assert!(!fight.clock().acting(), "struck after {what}");
        }
        // A click elsewhere has its own route, which goes on.
        let (mut fight, _) = approaching();
        let elsewhere = RouteTo::new(-NEAR, 0.2, 3.0);
        fight
            .world
            .entity_mut(fight.player)
            .insert(elsewhere.clone());
        follow(&mut fight);
        assert_eq!(route(&fight), Some(elsewhere));
    }

    /// Whatever the skill, and however many beats off the blow is, a fight takes what was forecast.
    #[test]
    fn a_fight_goes_as_forecast() {
        for (slot, label) in [(STRIKE, "Punch"), (GUARD, "Guard"), (DODGE, "Dodge")] {
            for beats in 1..=7 {
                let mut fight = Fight::new();
                let foe = fight.foe(NEAR, beats, 10.0);
                fight.tick();
                let wind_up = fight.world.get::<WindUp>(foe).unwrap();
                let book = fight.world.resource::<SkillBook>();
                let skill = book.skill(&skill_ref(label)).unwrap();
                let shares = forecast_blows(skill, book, &[wind_up.beats_left()]);
                let landed = |fight: &Fight| fight.world.get::<LandedBlow>(foe).is_some();
                assert!(!landed(&fight));
                fight.press(slot, Some(foe));
                while fight.clock().acting() && !landed(&fight) {
                    fight.tick();
                }
                let told = shares[0].map_or(0.0, |share| share * 10.0);
                let lost = fight.health_lost();
                assert!(
                    (lost - told).abs() < 1e-3 && landed(&fight) == shares[0].is_some(),
                    "{label}, {beats} beats off: {told} forecast, {lost} lost"
                );
            }
        }
    }

    /// Any actor can bear a status, and a script's damage goes through it.
    #[test]
    fn a_status_on_a_foe_softens_the_players_blow_but_no_script() {
        let mut fight = Fight::new();
        let foe = fight.foe(NEAR, 20, 9.0);
        let guard = fight.world.resource::<SkillBook>();
        let guard = guard.skill(&skill_ref("Guard")).unwrap().clone();
        apply_effects(&mut fight.world, foe, &guard, foe, BlowSwing::default());
        let health = |fight: &Fight| fight.world.get::<HealthState>(foe).unwrap().current;
        Damage {
            target: foe,
            amount: 10.0,
            cause: DamageCause::Script,
        }
        .apply(&mut fight.world);
        assert_eq!(health(&fight), 40.0);
        fight.use_skill(STRIKE, Some(foe));
        assert!((health(&fight) - 37.0).abs() < 1e-3);
        fight.use_skill(STRIKE, Some(foe));
        assert!((health(&fight) - 27.0).abs() < 1e-3, "the guard is over");
    }

    #[test]
    fn leaving_combat_ends_statuses_and_what_holds_on_them() {
        let mut fight = Fight::new();
        fight.foe(NEAR, 20, 9.0);
        fight.press(GUARD, None);
        assert!(fight.has_status());
        fight
            .world
            .get_mut::<HealthState>(fight.player)
            .unwrap()
            .current = 0.0;
        fight.tick();
        assert_eq!(fight.clock(), CombatClock::default());
        assert!(!fight.has_status());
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

    /// Foes spawned again, as a trial's are, draw as they did, though their entities come in another
    /// order.
    #[test]
    fn a_seed_gives_foes_the_same_draws_by_their_fight_order() {
        let mut fight = Fight::new();
        let mut draws = |reversed: bool| {
            fight.world.insert_resource(CombatRng::seeded(5));
            let mut foes = [fight.foe(NEAR, 1, 0.0), fight.foe(NEAR, 1, 0.0)];
            foes.sort();
            if reversed {
                foes.reverse();
            }
            for (order, &foe) in foes.iter().enumerate() {
                let mut book = fight.world.resource_mut::<SkillBook>();
                let moves = [2, 3, 4, 5].map(|beats| CombatMove {
                    skill: book.add_skill(&format!("{beats}"), blow(beats, 0.0, 1.5)),
                    weight: 1.0,
                });
                let mut entity = fight.world.entity_mut(foe);
                entity.insert(FightOrder(order as u32));
                entity.get_mut::<CombatMoves>().unwrap().moves = moves.to_vec();
            }
            let mut drawn = Vec::new();
            for _ in 0..30 {
                fight.act(1);
                drawn.push(foes.map(|foe| {
                    let wind_up = fight.world.get::<WindUp>(foe);
                    wind_up.map(|wind_up| (wind_up.skill.beats_to_count(), wind_up.count))
                }));
            }
            for foe in foes {
                fight.world.despawn(foe);
            }
            drawn
        };
        let first = draws(false);
        assert!(first.iter().any(|[a, b]| a != b), "they draw apart");
        assert_eq!(first, draws(true));
    }

    #[test]
    fn a_foe_waiting_for_a_place_counts_nothing() {
        let mut fight = Fight::new();
        let waiting = fight.foe(NEAR, 1, 9.0);
        fight.world.entity_mut(waiting).remove::<Engaged>();
        fight.act(3);
        assert_eq!((fight.count(waiting), fight.health()), (None, 50.0));
    }

    /// An entry of the log as a line, its actors by name and its numbers rounded.
    fn told(entry: &CombatLogEntry) -> String {
        let event = match &entry.event {
            CombatEvent::SkillUsed {
                user,
                skill,
                target,
            } => format!("{} uses {skill} on {}", user.name, target.name),
            CombatEvent::SkillRefused {
                user,
                skill,
                reason,
            } => {
                let reason = match reason {
                    SkillRefusal::OutOfReach { gap, reach } => {
                        format!("{gap:.1} m off, reaching {reach:.1}")
                    }
                    reason => format!("{reason:?}"),
                };
                format!("{} refused {skill}: {reason}", user.name)
            }
            CombatEvent::SkillInterrupted { user, skill, by } => {
                format!("{} interrupts {}'s {skill}", by.name, user.name)
            }
            CombatEvent::MoveDrawn {
                foe, skill, beats, ..
            } => format!("{} draws {skill}, {beats} beats", foe.name),
            CombatEvent::HealthLost {
                striker,
                target,
                amount,
                softened,
                health_left,
            } => {
                let striker = striker.as_ref().map_or("a script", |actor| &actor.name);
                let softened: String = softened
                    .iter()
                    .map(|by| format!(", less {:.1} {}", by.took, by.status))
                    .collect();
                let target = &target.name;
                format!("{striker} deals {target} {amount:.1}{softened}, leaving {health_left:.1}")
            }
            CombatEvent::PlaceTaken { foe } => format!("{} takes a place", foe.name),
            CombatEvent::TargetChanged { target } => {
                let target = target.as_ref().map_or("no one", |target| &target.name);
                format!("target {target}")
            }
            CombatEvent::ActorDied { actor } => format!("{} dies", actor.name),
        };
        format!("{}: {event}", entry.beat)
    }

    impl Fight {
        /// A fight that is logged, in which the player is the hero.
        fn logged() -> Self {
            let mut fight = Self::new();
            fight.world.insert_resource(CombatLog {
                recording: true,
                ..default()
            });
            fight
                .world
                .entity_mut(fight.player)
                .insert(Name::new("hero"));
            fight
        }

        /// A foe called `name`, whose one move is a `Blow`.
        fn named_foe(&mut self, name: &str, at: Vec3, beats: u32, damage: f32) -> Entity {
            let foe = self.foe(at, beats, damage);
            let mut book = self.world.resource_mut::<SkillBook>();
            let skill = CombatSkill {
                name: "Blow".into(),
                ..blow(beats, damage, 1.5)
            };
            let skill = book.add_skill(&format!("{name}'s"), skill);
            let mut entity = self.world.entity_mut(foe);
            entity.insert(Name::new(name.to_owned()));
            entity.get_mut::<CombatMoves>().unwrap().moves =
                vec![CombatMove { skill, weight: 1.0 }];
            foe
        }

        /// What has been logged since this was last asked.
        fn take_log(&mut self) -> Vec<String> {
            let mut log = self.world.resource_mut::<CombatLog>();
            let entries = std::mem::take(&mut log.entries);
            entries.iter().map(told).collect()
        }
    }

    #[test]
    fn the_log_tells_a_guarded_blow() {
        let mut fight = Fight::logged();
        let foe = fight.named_foe("foe", NEAR, 2, 10.0);
        fight.world.entity_mut(foe).remove::<Engaged>();
        fight
            .world
            .run_system_cached(crate::combat_circle::order_circle)
            .unwrap();
        fight.tick();
        fight.use_skill(GUARD, None);
        assert_eq!(
            fight.take_log(),
            [
                "0: foe takes a place",
                "0: foe draws Blow, 2 beats",
                "0: hero uses Guard on hero",
                "2: foe uses Blow on hero",
                "2: foe deals hero 10.0, less 7.0 Guarding, leaving 47.0",
                "2: foe draws Blow, 2 beats",
            ]
        );
    }

    #[test]
    fn the_log_tells_why_a_skill_was_refused() {
        let mut fight = Fight::logged();
        let foe = fight.named_foe("foe", NEAR, 20, 10.0);
        fight.named_foe("far", NEAR * 4.0, 1, 10.0);
        fight.tick();
        fight.take_log();
        fight.press(STRIKE, None);
        fight.press(DODGE, None);
        assert_eq!(
            fight.take_log(),
            [
                "0: hero refused Punch: NoTarget",
                "0: hero uses Dodge on hero",
            ]
        );
        // The far foe's count is full, and he cannot reach.
        while fight.clock().acting() {
            fight.tick();
        }
        fight.press(DODGE, None);
        let beat_secs = fight.beat_secs();
        fight
            .world
            .resource_mut::<CombatClock>()
            .spend(3, beat_secs);
        fight.press(STRIKE, Some(foe));
        assert_eq!(
            fight.take_log(),
            [
                "1: far refused Blow: 4.3 m off, reaching 1.5",
                "1: hero refused Dodge: Recovering { beats_left: 4 }",
                "1: hero refused Punch: Acting",
            ]
        );
    }

    #[test]
    fn the_log_tells_a_death_once() {
        let mut fight = Fight::logged();
        let foe = fight.named_foe("foe", NEAR, 20, 10.0);
        fight.world.get_mut::<HealthState>(foe).unwrap().current = 10.0;
        fight.tick();
        fight.take_log();
        fight.use_skill(STRIKE, Some(foe));
        let script = Damage {
            target: foe,
            amount: 5.0,
            cause: DamageCause::Script,
        };
        script.apply(&mut fight.world);
        assert_eq!(
            fight.take_log(),
            [
                "0: hero uses Punch on foe",
                "0: hero deals foe 10.0, leaving 0.0",
                "0: foe dies",
                "1: a script deals foe 5.0, leaving 0.0",
            ]
        );
    }

    #[test]
    fn a_fight_not_recorded_logs_nothing() {
        let mut fight = Fight::logged();
        fight.world.insert_resource(CombatLog::default());
        fight.named_foe("foe", NEAR, 1, 10.0);
        fight.act(2);
        assert_eq!(fight.health(), 30.0);
        assert!(fight.take_log().is_empty());
    }

    /// One of `scripted_fights.json`, which the combat prototype's tests play too, to hold its
    /// rules to these. The hero is unarmed, with 50 health.
    #[derive(serde::Deserialize)]
    struct ScriptedFight {
        name: String,
        foes: Vec<ScriptedFoe>,
        uses: Vec<ScriptedUse>,
    }

    /// The first foes to fit the circle have places.
    #[derive(serde::Deserialize)]
    struct ScriptedFoe {
        health: f32,
        /// The beats each takes and its damage, struck in this order, over and over.
        blows: Vec<(u32, f32)>,
    }

    #[derive(serde::Deserialize)]
    struct ScriptedUse {
        skill: String,
        /// Whom it is aimed at, if anyone.
        foe: Option<usize>,
        /// How things stand after each beat it takes; empty if it is refused.
        after: Vec<Standing>,
    }

    /// The hero's health, and each foe's with the beats he has counted, or `None` with no place.
    type Standing = (f32, Vec<(f32, Option<u32>)>);

    /// Plays a scripted fight, with the circle giving out places.
    struct ScriptPlayer {
        fight: Fight,
        foes: Vec<Entity>,
        /// Each foe's blows, and how many he has committed to.
        blows: Vec<(Vec<CombatMove>, usize)>,
        counts: Vec<Option<u32>>,
    }

    impl ScriptPlayer {
        fn new(script: &ScriptedFight) -> Self {
            let mut fight = Fight::new();
            let mut foes = Vec::new();
            let mut blows = Vec::new();
            for (index, foe) in script.foes.iter().enumerate() {
                // Places go to the nearest first.
                let entity = fight.foe(NEAR * (1.0 + index as f32 * 0.01), 2, 0.0);
                let mut book = fight.world.resource_mut::<SkillBook>();
                let moves: Vec<CombatMove> = foe
                    .blows
                    .iter()
                    .map(|&(beats, damage)| {
                        assert!(beats > 1, "a blow of one beat hides the next commitment");
                        let label = format!("{beats} for {damage}");
                        let skill = book.add_skill(&label, blow(beats, damage, 1.5));
                        CombatMove { skill, weight: 1.0 }
                    })
                    .collect();
                let mut entity_mut = fight.world.entity_mut(entity);
                entity_mut.remove::<Engaged>();
                entity_mut.get_mut::<HealthState>().unwrap().current = foe.health;
                entity_mut.get_mut::<CombatMoves>().unwrap().moves = vec![moves[0].clone()];
                foes.push(entity);
                blows.push((moves, 0));
            }
            let counts = vec![None; foes.len()];
            let mut player = Self {
                fight,
                foes,
                blows,
                counts,
            };
            player.tick();
            player
        }

        /// A foe draws from the one blow that is next, which changes once he has committed to it.
        fn tick(&mut self) {
            let world = &mut self.fight.world;
            world
                .run_system_cached(crate::combat_circle::order_circle)
                .unwrap();
            self.fight.tick();
            for (index, &foe) in self.foes.iter().enumerate() {
                let count = self.fight.count(foe);
                let before = std::mem::replace(&mut self.counts[index], count);
                let committed = count.is_some_and(|count| before.is_none_or(|b| count < b));
                if committed {
                    let (blows, made) = &mut self.blows[index];
                    *made += 1;
                    let next = blows[*made % blows.len()].clone();
                    let mut moves = self.fight.world.get_mut::<CombatMoves>(foe).unwrap();
                    moves.moves = vec![next];
                }
            }
        }

        fn standing(&self) -> Standing {
            let foes = self.foes.iter().map(|&foe| {
                let health = self.fight.world.get::<HealthState>(foe).unwrap();
                let count = self.fight.count(foe).filter(|_| !health.dead());
                (health.current, count)
            });
            (self.fight.health(), foes.collect())
        }

        /// How things stand after each beat that `used` takes.
        fn play(&mut self, used: &ScriptedUse) -> Vec<Standing> {
            let rules = self.fight.world.resource::<ActiveCombatRules>();
            let named = skill_ref(&used.skill);
            let slot = (0..=RIPOSTE)
                .find(|&slot| rules.skill_in_slot(false, slot) == Some(&named))
                .unwrap();
            self.fight.press(slot, used.foe.map(|foe| self.foes[foe]));
            let mut after = Vec::new();
            let mut beat = self.fight.clock().beat;
            while self.fight.clock().acting() {
                self.tick();
                if self.fight.clock().beat != beat {
                    beat = self.fight.clock().beat;
                    // A place that comes free as the beat ends is taken on the next tick.
                    self.tick();
                    after.push(self.standing());
                }
            }
            after
        }
    }

    fn same_standing(a: &Standing, b: &Standing) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        near(a.0, b.0)
            && a.1.len() == b.1.len()
            && a.1
                .iter()
                .zip(&b.1)
                .all(|(a, b)| near(a.0, b.0) && a.1 == b.1)
    }

    #[test]
    fn scripted_fights_go_as_written() {
        let scripts: Vec<ScriptedFight> =
            serde_json::from_str(include_str!("scripted_fights.json")).unwrap();
        for script in &scripts {
            let mut player = ScriptPlayer::new(script);
            for (index, used) in script.uses.iter().enumerate() {
                let after = player.play(used);
                let same = after.len() == used.after.len()
                    && after
                        .iter()
                        .zip(&used.after)
                        .all(|(a, b)| same_standing(a, b));
                assert!(
                    same,
                    "{}, use {index}, {}: went {after:?}, written {:?}",
                    script.name, used.skill, used.after
                );
            }
        }
    }
}
