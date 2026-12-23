//! The player's use of their skills ([combat.md](../../../docs/combat.md), During an action): a press
//! starts a skill, or, in the last beat of the action under way, is kept to start as that one ends.

use bevy::prelude::*;
use panoply_exemplar::EntryRef;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{
    action_bar::pulse_slot,
    combat_clock::{apply_effects, gap_between, is_dead},
    combat_skill::draw_clip,
    heading_toward, ActiveCombatRules, ActorMotion, AppliedStatus, CombatClock, CombatSkill,
    Engaged, HealthState, Pace, PlayClip, PlayerActor, PlayerThreat, RouteTo, SkillBook, SkillClip,
    SkillPrice, SkillTarget, TravelTo, TurnTo, Wielding, WindUp,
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
    let named = rules.basic_skills(armed).get(slot)?;
    Some((named, book.skill(named)?))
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
    }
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
}

/// The skill `press` asks for, if it can be used, now or once the player is free to act.
fn usable_skill(world: &mut World, press: QueuedSkill) -> Option<UsableSkill> {
    let player = world
        .query_filtered::<Entity, With<PlayerActor>>()
        .single(world)
        .ok()?;
    let foe_engaged = world
        .query_filtered::<(), With<Engaged>>()
        .iter(world)
        .next()
        .is_some();
    let (named, skill) = skill_at(
        world.resource(),
        world.resource(),
        world.get(player),
        press.slot,
    )?;
    let recovers = world
        .resource::<PlayerSkills>()
        .recovers(named, world.resource());
    (recovers && can_use(world, player, skill, press.target, foe_engaged)).then(|| UsableSkill {
        player,
        named: named.clone(),
        skill: skill.clone(),
    })
}

/// Whether `player` could use `skill`, on `target` if it is one for a foe, were they free to act and
/// it recovered: alive, its triggers holding, and the foe alive and in its reach.
pub(crate) fn can_use(
    world: &World,
    player: Entity,
    skill: &CombatSkill,
    target: Option<Entity>,
    foe_engaged: bool,
) -> bool {
    let reaches = match skill.target {
        SkillTarget::User => true,
        SkillTarget::Foe { reach } => target.is_some_and(|foe| {
            world.get_entity(foe).is_ok()
                && !is_dead(world, foe)
                // One with no place yet is put somewhere by whoever asks.
                && gap_between(world, player, foe).is_none_or(|gap| gap <= reach)
        }),
    };
    reaches && skill.is_lit(foe_engaged) && !is_dead(world, player)
}

/// The player uses a skill. What it does happens at once, and its beats pass as it plays out.
fn use_skill(world: &mut World, usable: UsableSkill, press: QueuedSkill) {
    let UsableSkill {
        player,
        named,
        skill,
    } = usable;
    let foe = press
        .target
        .filter(|_| matches!(skill.target, SkillTarget::Foe { .. }));
    if let Some(foe) = foe {
        world.entity_mut(foe).insert(PlayerThreat);
        turn_to(world, player, foe);
    }
    let own_clip = draw_clip(world, &skill.clips);
    let connects = own_clip.as_ref().map_or(0.0, SkillClip::secs_to_connect);
    let status = apply_effects(world, &skill, foe.unwrap_or(player), connects);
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
        .and_then(|status| world.get::<AppliedStatus>(status)?.answer.clone());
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
