//! The player's use of their skills ([combat.md](../../../docs/combat.md), During an action): a press
//! starts a skill, or, in the last beat of the action under way, is kept to start as that one ends.

use bevy::prelude::*;
use panoply_exemplar::EntryRef;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    action_bar::pulse_slot,
    combat_clock::{apply_effects, gap_between, is_dead},
    combat_log::log_combat,
    combat_skill::draw_clip,
    heading_toward,
    threat::give_threat,
    ActiveCombatRules, ActorMotion, AppliedStatus, CombatClock, CombatEvent, CombatSkill, Engaged,
    FightOccasion, HealthState, LeftOpen, LoggedActor, Pace, PlayClip, PlayerActor, RouteTo,
    SkillBook, SkillClip, SkillPrice, SkillRefusal, SkillTarget, TravelTo, TurnTo, Wielding,
    WindUp,
};

/// The skill the player is using, and the one to follow it, by their places on the bar, and those
/// not yet recovered.
#[derive(Resource, Reflect, Debug, Default, Clone, PartialEq)]
#[reflect(Resource)]
pub struct PlayerSkills {
    /// The skill last used, which is under way while the clock is acting.
    pub in_use: Option<usize>,
    pub queued: Option<QueuedSkill>,
    pub cooldowns: Vec<SkillCooldown>,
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

/// What the player's skills may be lit by. An opening closes with the next beat, so while an action
/// with beats to run is under way, no foe is open to the one after it.
pub(crate) fn fight_occasion<'a>(
    engaged: impl Iterator<Item = (Entity, Option<&'a HealthState>, bool)>,
    clock: &CombatClock,
) -> FightOccasion {
    let mut occasion = FightOccasion::default();
    for (foe, health, open) in engaged {
        occasion.foe_engaged = true;
        if open && !clock.acting() && !health.is_some_and(HealthState::dead) {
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
/// one.
pub(crate) fn press_slot(world: &mut World, press: QueuedSkill) {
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
        use_skill(world, usable, press);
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
            use_skill(world, usable, press);
        }
        Some(_) => {}
    }
}

/// A skill the player can use.
struct UsableSkill {
    player: Entity,
    named: EntryRef<CombatSkill>,
    skill: CombatSkill,
    /// Whom it strikes, if it is one for a foe.
    foe: Option<Entity>,
}

/// The skill `press` asks for, if it can be used, now or once the player is free to act. If not,
/// why goes in the combat log.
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
    if let Some(reason) = refusal {
        log_refusal(world, player, &skill, reason);
        return None;
    }
    Some(UsableSkill {
        player,
        named,
        skill,
        foe,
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

/// The player uses a skill. What it does happens at once, and its beats pass as it plays out.
fn use_skill(world: &mut World, usable: UsableSkill, press: QueuedSkill) {
    let UsableSkill {
        player,
        named,
        skill,
        foe,
    } = usable;
    if let Some(foe) = foe {
        give_threat(world, foe);
        turn_to(world, player, foe);
    }
    let own_clip = draw_clip(world, &skill.clips);
    let swing = own_clip.as_ref().map(SkillClip::swing).unwrap_or_default();
    let status = apply_effects(world, player, &skill, foe.unwrap_or(player), swing);
    let beat_secs = world.resource::<ActiveCombatRules>().beat_secs;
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
    actor.remove::<(RouteTo, TravelTo)>();
    if let Some(clip) = clip {
        actor.insert(PlayClip {
            hold: hold.or(clip.hold),
            ..clip.play()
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
