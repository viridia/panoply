//! The player's use of their skills ([combat.md](../../../docs/combat.md), During an action): a press
//! starts a skill, or, in the last beat of the action under way, is kept to start as that one ends.

use bevy::prelude::*;
use panoply_exemplar::EntryRef;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    action_bar::pulse_slot,
    actor_physics::capsule,
    combat_clock::{apply_effects, gap_between, is_dead},
    combat_log::log_combat,
    combat_skill::draw_clip,
    heading_toward,
    threat::give_threat,
    ActiveCombatRules, ActorMotion, AppliedStatus, BlowLine, BlowSwing, CombatClock, CombatEvent,
    CombatSkill, Engaged, FightOccasion, HealthState, LeftOpen, LoggedActor, Pace, PlayClip,
    PlayerActor, PlayerTarget, RouteTo, SkillBook, SkillClip, SkillPrice, SkillRefusal,
    SkillTarget, TravelTo, TurnTo, Wielding, WindUp,
};

/// The skill the player is using, and the one to follow it, by their places on the bar, and those
/// not yet recovered.
#[derive(Resource, Reflect, Debug, Default, Clone, PartialEq)]
#[reflect(Resource)]
pub struct PlayerSkills {
    /// The skill last used, which is under way while the clock is acting.
    pub in_use: Option<usize>,
    pub queued: Option<QueuedSkill>,
    /// The skill in use, until it lands.
    pub winding_up: Option<SkillWindUp>,
    pub cooldowns: Vec<SkillCooldown>,
}

/// A skill the player has begun, whose blow is still to land.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub struct SkillWindUp {
    pub skill: CombatSkill,
    pub foe: Entity,
    pub beats_left: u32,
    /// The way its clip shows the blow coming.
    pub line: BlowLine,
}

/// A skill the player cannot use again yet, wherever on the bar it is.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub struct SkillCooldown {
    pub skill: EntryRef<CombatSkill>,
    /// What is left of its own beats too, while it is under way.
    pub beats_left: u32,
}

impl PlayerSkills {
    /// The beats until `skill` has recovered.
    pub fn cooldown(&self, skill: &EntryRef<CombatSkill>) -> u32 {
        self.cooldowns
            .iter()
            .find(|cooldown| cooldown.skill == *skill)
            .map_or(0, |cooldown| cooldown.beats_left)
    }

    /// Whether `skill` will have recovered by when the player is next free to act.
    pub(crate) fn recovers(&self, skill: &EntryRef<CombatSkill>, clock: &CombatClock) -> bool {
        // An action that holds lasts another beat at least.
        self.cooldown(skill) <= clock.beats_until_free().unwrap_or(1)
    }

    pub(crate) fn end_beat(&mut self) {
        self.cooldowns.retain_mut(|cooldown| {
            cooldown.beats_left = cooldown.beats_left.saturating_sub(1);
            cooldown.beats_left > 0
        });
    }
}

/// A press kept until the action under way ends.
#[derive(Reflect, Debug, Clone, Copy, PartialEq)]
pub struct QueuedSkill {
    pub slot: usize,
    /// The target as it was pressed.
    pub target: Option<Entity>,
}

/// The skill on the bar at `slot`, by what the player holds, and the reference to it.
pub(crate) fn skill_at<'a>(
    rules: &'a ActiveCombatRules,
    book: &'a SkillBook,
    wielding: Option<&Wielding>,
    slot: usize,
) -> Option<(&'a EntryRef<CombatSkill>, &'a CombatSkill)> {
    let armed = wielding.is_some_and(|items| !items.is_empty());
    let named = rules.skill_in_slot(armed, slot)?;
    Some((named, book.skill(named)?))
}

/// A foe with a place in the circle, as [`fight_occasion`] reads him.
pub(crate) type EngagedFoe<'a> = (Entity, Option<&'a HealthState>, Has<LeftOpen>);

/// Whether the player's next action can use a foe's opening, if he is `open`. It closes with the next
/// beat, so while an action with beats to run is under way, no foe is open to the one after it.
pub(crate) fn can_use_opening(
    open: bool,
    health: Option<&HealthState>,
    clock: &CombatClock,
) -> bool {
    open && !clock.acting() && !health.is_some_and(HealthState::dead)
}

/// What the player's skills may be lit by.
pub(crate) fn fight_occasion<'a>(
    engaged: impl Iterator<Item = (Entity, Option<&'a HealthState>, bool)>,
    clock: &CombatClock,
) -> FightOccasion {
    let mut occasion = FightOccasion::default();
    for (foe, health, open) in engaged {
        occasion.foe_engaged = true;
        if can_use_opening(open, health, clock) {
            occasion.open_foes.push(foe);
        }
    }
    occasion
}

/// Whom `skill` would strike, with `target` the player's target: that, unless the skill needs an
/// open foe and the target is not one, when it is the nearest who is. The target stays as it was.
pub(crate) fn aim_skill(
    world: &World,
    player: Entity,
    skill: &CombatSkill,
    target: Option<Entity>,
    occasion: &FightOccasion,
) -> Option<Entity> {
    skill.foe_reach()?;
    let open = &occasion.open_foes;
    if !skill.needs_open_foe() || target.is_some_and(|target| open.contains(&target)) {
        return target;
    }
    let gap = |foe: &Entity| gap_between(world, player, *foe).unwrap_or(f32::INFINITY);
    open.iter()
        .copied()
        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
        .or(target)
}

/// Adds `strike(target)`, the player's attack, to the host, for effects to call.
pub(crate) fn add_strike_command(host: &mut HostState) {
    host.add_command(
        "strike",
        |ctx: &mut InvocationContext| -> Result<(), VMError> {
            let target: Entity = ctx.arg()?;
            ctx.queue(move |world: &mut World| {
                let strike = QueuedSkill {
                    slot: 0,
                    target: Some(target),
                };
                ask_for_skill(world, strike);
            })
        },
        vec![HostParam {
            name: "target".into(),
            ty: ExprType::Entity,
        }],
    );
}

/// A press of the bar's slot: as [`ask_for_skill`], but the same press again takes back a queued
/// one, or one the player is walking to a foe with.
pub(crate) fn press_slot(world: &mut World, press: QueuedSkill) {
    let mut approaches = world.query_filtered::<(Entity, &StrikeApproach), With<PlayerActor>>();
    let walking = approaches
        .single(world)
        .is_ok_and(|(_, approach)| approach.press == press);
    if walking {
        if let Ok((player, _)) = approaches.single(world) {
            end_approach_to_foe(world, player);
        }
        return;
    }
    let mut skills = world.resource_mut::<PlayerSkills>();
    if skills
        .queued
        .is_some_and(|queued| queued.slot == press.slot)
    {
        skills.queued = None;
    } else {
        ask_for_skill(world, press);
    }
}

/// Uses a skill now, or queues it in place of any other if the action under way is in its last beat.
/// Earlier in one, or if the skill cannot be used, nothing happens.
fn ask_for_skill(world: &mut World, press: QueuedSkill) {
    let Some(usable) = usable_skill(world, press) else {
        return;
    };
    let clock = *world.resource::<CombatClock>();
    if !clock.acting() {
        start_skill(world, usable, press);
    } else if clock.takes_press() {
        world.resource_mut::<PlayerSkills>().queued = Some(press);
    } else {
        log_refusal(world, usable.player, &usable.skill, SkillRefusal::Acting);
    }
}

fn log_refusal(world: &mut World, player: Entity, skill: &CombatSkill, reason: SkillRefusal) {
    log_combat(world, |world| CombatEvent::SkillRefused {
        user: LoggedActor::new(world, player),
        skill: skill.name.clone(),
        reason,
    });
}

/// Logs that the player's attack, asked for through a foe's interaction, was turned away before it
/// got as far as [`ask_for_skill`], as it is from the dead and from one still acting.
pub(crate) fn log_attack_refused(world: &mut World) {
    let mut players = world.query_filtered::<(Entity, Option<&Wielding>), With<PlayerActor>>();
    let Ok((player, wielding)) = players.single(world) else {
        return;
    };
    let Some((_, skill)) = skill_at(world.resource(), world.resource(), wielding, 0) else {
        return;
    };
    let skill = skill.clone();
    let reason = match is_dead(world, player) {
        true => SkillRefusal::UserDead,
        false => SkillRefusal::Acting,
    };
    log_refusal(world, player, &skill, reason);
}

/// Starts the queued skill, if the action under way has ended. One that can no longer be used, its
/// target fallen or its trigger closed, is dropped, even before that.
pub(crate) fn start_queued_skill(world: &mut World) {
    let Some(press) = world.resource::<PlayerSkills>().queued else {
        return;
    };
    match usable_skill(world, press) {
        None => world.resource_mut::<PlayerSkills>().queued = None,
        Some(usable) if !world.resource::<CombatClock>().acting() => {
            start_skill(world, usable, press);
        }
        Some(_) => {}
    }
}

/// How far inside a skill's reach the player's walk to a foe leads, in meters, and how far the foe
/// goes from where it leads before it leads elsewhere. The skill is used as soon as he is in reach.
const APPROACH_SLACK: f32 = 0.25;

/// The player is walking to a foe out of their skill's reach, to use it on him once he is in it. The
/// walk is a [`RouteTo`], and whatever ends that or replaces it gives up the skill too.
#[derive(Component, Debug)]
pub(crate) struct StrikeApproach {
    pub(crate) press: QueuedSkill,
    /// Where its route goes: where the foe was.
    goal: Vec3,
}

/// Uses a skill, or, if its foe is out of reach, first walks to him.
fn start_skill(world: &mut World, usable: UsableSkill, press: QueuedSkill) {
    match (usable.foe, usable.short_of) {
        (Some(foe), Some(reach)) => {
            world.resource_mut::<PlayerSkills>().queued = None;
            walk_into_reach(world, usable.player, foe, reach, press);
        }
        _ => use_skill(world, usable, press),
    }
}

fn walk_into_reach(world: &mut World, player: Entity, foe: Entity, reach: f32, press: QueuedSkill) {
    let Some(goal) = world.get::<ActorMotion>(foe).map(|motion| motion.position) else {
        return;
    };
    let body = capsule(world.get(foe), world.get(foe)).radius;
    let stop = (reach - APPROACH_SLACK).max(reach * 0.5) + body;
    world
        .entity_mut(player)
        .remove::<(TravelTo, TurnTo, PlayClip)>()
        .insert((
            RouteTo {
                must_reach: true,
                ..RouteTo::new(goal, stop, Pace::Trot.speed())
            },
            StrikeApproach { press, goal },
        ));
}

/// Stops the player's walk to a foe, if they are on one.
fn end_approach_to_foe(world: &mut World, player: Entity) {
    let Some(approach) = world.entity_mut(player).take::<StrikeApproach>() else {
        return;
    };
    // Not a route that has replaced its own.
    if world
        .get::<RouteTo>(player)
        .is_some_and(|route| route.goal == approach.goal)
    {
        world.entity_mut(player).remove::<RouteTo>();
    }
}

/// Uses the skill the player is walking to a foe with once he is in reach, and follows him if he
/// moves. The walk is over if its route is, or if he is no longer the target.
pub(crate) fn follow_foe_approached(world: &mut World) {
    let mut approaches =
        world.query_filtered::<(Entity, &StrikeApproach, Option<&RouteTo>), With<PlayerActor>>();
    let Ok((player, approach, route)) = approaches.single(world) else {
        return;
    };
    let (press, goal) = (approach.press, approach.goal);
    let on_its_way = route.is_some_and(|route| route.goal == goal)
        && world.resource::<PlayerTarget>().0 == press.target
        && !world.resource::<CombatClock>().acting();
    let usable = on_its_way.then(|| usable_skill(world, press)).flatten();
    let Some(usable) = usable else {
        end_approach_to_foe(world, player);
        return;
    };
    let moved = press
        .target
        .and_then(|foe| world.get::<ActorMotion>(foe))
        .is_some_and(|motion| motion.position.xz().distance(goal.xz()) >= APPROACH_SLACK);
    if usable.short_of.is_none() || moved {
        start_skill(world, usable, press);
    }
}

/// A skill the player can use.
struct UsableSkill {
    player: Entity,
    named: EntryRef<CombatSkill>,
    skill: CombatSkill,
    /// Whom it strikes, if it is one for a foe.
    foe: Option<Entity>,
    /// Its reach, if the foe is beyond it, so that the player must walk to him first.
    short_of: Option<f32>,
}

/// The reach that `refusal` says the foe is beyond, if walking to him would let the player use
/// `skill`. Not one that needs an opening, which would close as a beat passed on the way.
pub(crate) fn reach_to_walk_into(
    skill: &CombatSkill,
    refusal: Option<&SkillRefusal>,
) -> Option<f32> {
    match refusal {
        Some(SkillRefusal::OutOfReach { reach, .. }) if !skill.needs_open_foe() => Some(*reach),
        _ => None,
    }
}

/// The skill `press` asks for, if it can be used, now, once the player is free to act or after
/// walking to its foe. If not, why goes in the combat log.
fn usable_skill(world: &mut World, press: QueuedSkill) -> Option<UsableSkill> {
    let player = world
        .query_filtered::<Entity, With<PlayerActor>>()
        .single(world)
        .ok()?;
    let mut engaged = world.query_filtered::<EngagedFoe, With<Engaged>>();
    let occasion = fight_occasion(engaged.iter(world), world.resource());
    let (named, skill) = skill_at(
        world.resource(),
        world.resource(),
        world.get(player),
        press.slot,
    )?;
    let (named, skill) = (named.clone(), skill.clone());
    let foe = aim_skill(world, player, &skill, press.target, &occasion);
    let skills = world.resource::<PlayerSkills>();
    let refusal = if skills.recovers(&named, world.resource()) {
        skill_refusal(world, player, &skill, foe, &occasion)
    } else {
        Some(SkillRefusal::Recovering {
            beats_left: skills.cooldown(&named),
        })
    };
    let short_of = reach_to_walk_into(&skill, refusal.as_ref());
    if let Some(reason) = refusal.filter(|_| short_of.is_none()) {
        log_refusal(world, player, &skill, reason);
        return None;
    }
    Some(UsableSkill {
        player,
        named,
        skill,
        foe,
        short_of,
    })
}

/// Why `player` could not use `skill`, on `target` if it is one for a foe, even were they free to
/// act and it recovered; or `None` if they could.
pub(crate) fn skill_refusal(
    world: &World,
    player: Entity,
    skill: &CombatSkill,
    target: Option<Entity>,
    occasion: &FightOccasion,
) -> Option<SkillRefusal> {
    if is_dead(world, player) {
        return Some(SkillRefusal::UserDead);
    }
    if !skill.is_lit(occasion) {
        return Some(SkillRefusal::TriggerClosed);
    }
    let SkillTarget::Foe { reach } = skill.target else {
        return None;
    };
    let Some(foe) = target else {
        return Some(SkillRefusal::NoTarget);
    };
    if world.get_entity(foe).is_err() || is_dead(world, foe) {
        return Some(SkillRefusal::TargetDead);
    }
    // One with no place yet is put somewhere by whoever asks.
    gap_between(world, player, foe)
        .filter(|gap| *gap > reach)
        .map(|gap| SkillRefusal::OutOfReach { gap, reach })
}

/// Counts a beat toward the skill the player is winding up, once every blow of the beat has landed,
/// and lands it if that was the last. Its clip connects on the beat, so the blow shows at once.
pub(crate) fn wind_up_skill(world: &mut World, player: Entity) {
    let mut skills = world.resource_mut::<PlayerSkills>();
    let Some(winding) = skills.winding_up.as_mut() else {
        return;
    };
    winding.beats_left = winding.beats_left.saturating_sub(1);
    if winding.beats_left > 0 {
        return;
    }
    let landed = skills.winding_up.take();
    if let Some(SkillWindUp {
        skill, foe, line, ..
    }) = landed
    {
        if world.get_entity(foe).is_ok() && !is_dead(world, foe) {
            let swing = BlowSwing {
                connects: 0.0,
                line,
            };
            apply_effects(world, player, &skill, foe, swing);
        }
    }
}

/// Ends the skill the player is winding up, if they are, as a heavy blow of `striker`'s lands. The
/// beats it has taken are lost, those left are not, and whatever was queued to follow it is dropped.
pub(crate) fn interrupt_skill(world: &mut World, player: Entity, striker: Entity) {
    let mut skills = world.resource_mut::<PlayerSkills>();
    let Some(winding) = skills.winding_up.take() else {
        return;
    };
    skills.queued = None;
    world.resource_mut::<CombatClock>().interrupt();
    world.entity_mut(player).remove::<PlayClip>();
    log_combat(world, |world| CombatEvent::SkillInterrupted {
        user: LoggedActor::new(world, player),
        skill: winding.skill.name,
        by: LoggedActor::new(world, striker),
    });
}

/// The player uses a skill. What it does happens at once, or once it is wound up, and its beats pass
/// as it plays out.
fn use_skill(world: &mut World, usable: UsableSkill, press: QueuedSkill) {
    let UsableSkill {
        player,
        named,
        skill,
        foe,
        ..
    } = usable;
    if let Some(foe) = foe {
        give_threat(world, foe);
        turn_to(world, player, foe);
    }
    let own_clip = draw_clip(world, &skill.clips);
    let swing = own_clip.as_ref().map(SkillClip::swing).unwrap_or_default();
    let beat_secs = world.resource::<ActiveCombatRules>().beat_secs;
    let wind_up = skill.beats_to_wind_up();
    let winding_up = foe.filter(|_| wind_up > 0).map(|foe| SkillWindUp {
        skill: skill.clone(),
        foe,
        beats_left: wind_up,
        line: swing.line,
    });
    let lands_in = winding_up.as_ref().map(|_| {
        let clock = world.resource::<CombatClock>();
        clock.secs_until_beat(wind_up, beat_secs)
    });
    let status = match winding_up {
        Some(_) => None,
        None => apply_effects(world, player, &skill, foe.unwrap_or(player), swing),
    };
    let holds_on = status.filter(|_| skill.price == SkillPrice::WhileStatusLasts);
    // One that holds poses for as long as it could: its end takes the clip away.
    let hold = holds_on
        .and_then(|status| world.get::<AppliedStatus>(status))
        .map(|status| status.beats_left as f32 * beat_secs);
    let mut clock = world.resource_mut::<CombatClock>();
    match holds_on {
        Some(status) => clock.hold(status),
        None => clock.spend(skill.beats_to_count(), beat_secs),
    }
    let mut skills = world.resource_mut::<PlayerSkills>();
    skills.in_use = Some(press.slot);
    skills.queued = None;
    skills.winding_up = winding_up;
    if skill.cooldown > 0 {
        let own_beats = match holds_on {
            Some(_) => 0,
            None => skill.beats_to_count(),
        };
        skills.cooldowns.push(SkillCooldown {
            skill: named,
            beats_left: skill.cooldown + own_beats,
        });
    }
    // With no blow coming for it to meet, its answer plays at once, so that using it always shows.
    let answer = status
        .filter(|_| holds_on.is_none() && skill.target == SkillTarget::User)
        .filter(|_| !blow_due(world, player, skill.beats_to_count()))
        .and_then(|_| draw_clip(world, &skill.answer_clips));
    let clip = own_clip.or(answer);
    let mut actor = world.entity_mut(player);
    actor.remove::<(RouteTo, TravelTo, StrikeApproach)>();
    if let Some(clip) = clip {
        actor.insert(PlayClip {
            hold: hold.or(clip.hold),
            ..match lands_in {
                Some(secs) => clip.play_to_connect_in(secs),
                None => clip.play(),
            }
        });
    }
    pulse_slot(world, press.slot);
}

/// Whether a blow lands on `player` within `beats`, from a foe who reaches them or can by then,
/// closing at a jog.
fn blow_due(world: &mut World, player: Entity, beats: u32) -> bool {
    let secs = beats as f32 * world.resource::<ActiveCombatRules>().beat_secs;
    let closes = Pace::Jog.speed() * secs;
    let coming: Vec<(Entity, f32)> = world
        .query_filtered::<(Entity, &WindUp, Option<&HealthState>), With<Engaged>>()
        .iter(world)
        .filter(|(_, wind_up, health)| {
            wind_up.beats_left() <= beats && !health.is_some_and(HealthState::dead)
        })
        .filter_map(|(foe, wind_up, _)| Some((foe, wind_up.skill.foe_reach()?)))
        .collect();
    coming.into_iter().any(|(foe, reach)| {
        gap_between(world, foe, player).is_some_and(|gap| gap <= reach + closes)
    })
}

/// Has the player turn briskly to face `foe`.
pub(crate) fn turn_to(world: &mut World, player: Entity, foe: Entity) {
    let at = |actor| {
        world
            .get::<ActorMotion>(actor)
            .map(|motion| motion.position)
    };
    if let (Some(from), Some(to)) = (at(player), at(foe)) {
        world.entity_mut(player).insert(TurnTo {
            heading: heading_toward(from, to),
            brisk: true,
        });
    }
}
