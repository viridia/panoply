//! What a skill would do, read from its data before it is used
//! ([combat.md](../../../docs/combat.md), Signals): which foes would strike during it, and what
//! would be left of their blows. Hovering a slot of the bar asks this of its skill, for the marks
//! over the foes' heads.

use bevy::{picking::hover::Hovered, prelude::*};

use crate::{
    player_skills::skill_at, ActiveCombatRules, AppliedStatus, BarSlot, CombatClock, CombatSkill,
    Engaged, FightOrder, HealthState, PlayerActor, PlayerTarget, SkillBook, SkillEffect,
    SkillPrice, SkillTarget, SlotState, Wielding, WindUp,
};

/// For each foe, given in how many beats his blow lands, the share of it that would, or `None` if it
/// would not come while the player uses `skill`. A foe is asked about one blow, since the next is
/// not drawn yet.
pub fn forecast_blows(
    skill: &CombatSkill,
    book: &SkillBook,
    beats_to_blows: &[u32],
) -> Vec<Option<f32>> {
    // Each is taken away as it ends; the first is the one a skill may hold on.
    let mut statuses: Vec<Option<AppliedStatus>> = skill
        .effects
        .iter()
        .filter(|_| skill.target == SkillTarget::User)
        .filter_map(|effect| match effect {
            SkillEffect::ApplyStatus { status } => book.status(status),
            SkillEffect::Damage { .. } => None,
        })
        .map(|status| Some(AppliedStatus::new(status.clone())))
        .collect();
    let holds = skill.price == SkillPrice::WhileStatusLasts;
    let beats = match statuses.first() {
        Some(Some(first)) if holds => first.beats_left,
        _ => skill.beats_to_count(),
    };
    let mut shares = vec![None; beats_to_blows.len()];
    for beat in 1..=beats {
        for (share, lands) in shares.iter_mut().zip(beats_to_blows) {
            if *lands == beat {
                let left = statuses
                    .iter_mut()
                    .flatten()
                    .fold(1.0, |left, status| status.meet_blow(left));
                *share = Some(left);
            }
        }
        for status in &mut statuses {
            if status.as_mut().is_some_and(AppliedStatus::end_beat) {
                *status = None;
            }
        }
        if holds && matches!(statuses.first(), Some(None)) {
            break;
        }
    }
    shares
}

/// What to mark over the foes who would strike during the skill whose slot is hovered; empty while
/// none is.
#[derive(Resource, Reflect, Debug, Default, Clone, PartialEq)]
#[reflect(Resource)]
pub struct HoverForecast(pub Vec<(Entity, BlowMark)>);

/// How a coming blow would fare.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub struct BlowMark {
    /// It would land whole.
    pub lands: bool,
    /// The blow's own if it lands, the answering skill's if not.
    pub icon: String,
}

/// Forecasts the skill hovered, if it can be used now or next. A foe it would fell strikes no more.
pub(crate) fn forecast_hovered_skill(
    slots: Query<(&BarSlot, &Hovered)>,
    rules: Res<ActiveCombatRules>,
    book: Res<SkillBook>,
    clock: Res<CombatClock>,
    target: Res<PlayerTarget>,
    player: Query<Option<&Wielding>, With<PlayerActor>>,
    foes: Query<(Entity, &WindUp, Option<&HealthState>, Option<&FightOrder>), With<Engaged>>,
    mut forecast: ResMut<HoverForecast>,
) {
    let hovered = slots
        .iter()
        .find(|(slot, hovered)| {
            hovered.get() && !matches!(slot.state, SlotState::NoOccasion | SlotState::Recovering)
        })
        .and_then(|(slot, _)| skill_at(&rules, &book, player.single().ok()?, slot.index))
        .map(|(_, skill)| skill);
    // While an action holds, nobody knows on which beat the next would begin.
    let marks = match (hovered, clock.beats_until_free()) {
        (Some(skill), Some(wait)) => {
            let struck = target
                .0
                .filter(|_| matches!(skill.target, SkillTarget::Foe { .. }));
            let mut coming: Vec<(Entity, &CombatSkill, u32)> = foes
                .iter()
                .filter(|(foe, _, health, _)| {
                    let left = health.map_or(f32::INFINITY, |health| health.current);
                    let dealt = if struck == Some(*foe) {
                        skill.damage()
                    } else {
                        0.0
                    };
                    left > dealt
                })
                .filter_map(|(foe, wind_up, ..)| {
                    let beats = wind_up.beats_left().checked_sub(wait)?;
                    (beats > 0 && wind_up.skill.foe_reach().is_some()).then_some((
                        foe,
                        &wind_up.skill,
                        beats,
                    ))
                })
                .collect();
            // As the fight takes them.
            coming.sort_by_key(|&(foe, ..)| {
                let order = foes.get(foe).ok().and_then(|(.., order)| order.copied());
                (order, foe)
            });
            let beats: Vec<u32> = coming.iter().map(|(.., beats)| *beats).collect();
            let shares = forecast_blows(skill, &book, &beats);
            coming
                .iter()
                .zip(shares)
                .filter_map(|((foe, blow, _), share)| {
                    let lands = share? >= 1.0;
                    let icon = if lands { &blow.icon } else { &skill.icon };
                    let icon = icon.path().to_owned();
                    Some((*foe, BlowMark { lands, icon }))
                })
                .collect()
        }
        _ => Vec::new(),
    };
    forecast.set_if_neq(HoverForecast(marks));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat_skill::skill_ref;

    fn forecast(label: &str, beats: &[u32]) -> Vec<Option<f32>> {
        let book = SkillBook::shipped();
        let skill = book.skill(&skill_ref(label)).unwrap();
        forecast_blows(skill, &book, beats)
            .into_iter()
            // To a hundredth, past the rounding of a share.
            .map(|share| share.map(|share| (share * 100.0).round() / 100.0))
            .collect()
    }

    #[test]
    fn a_skills_blows_are_told_from_its_data() {
        // A cut is one beat, undefended.
        assert_eq!(forecast("Cut", &[1, 2]), [Some(1.0), None]);
        // A guard lasts to the first blow, and meets all of that beat.
        assert_eq!(forecast("Guard", &[3, 4, 3]), [Some(0.4), None, Some(0.4)]);
        assert_eq!(forecast("Guard", &[6]), [None]);
        // A dodge is one beat, in which every blow misses.
        assert_eq!(forecast("Dodge", &[1, 2, 1]), [Some(0.0), None, Some(0.0)]);
    }
}
