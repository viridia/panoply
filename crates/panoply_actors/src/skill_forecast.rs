//! What a skill would do, read from its data before it is used: which foes would strike during it,
//! and what would be left of their blows.
//!
//! TODO(PAN258): the bar asks this of Dodge, to dim it while it would gain nothing.

use crate::{AppliedStatus, CombatSkill, SkillBook, SkillPrice};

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
        .statuses_on_user()
        .filter_map(|status| book.status(status))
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
        assert_eq!(forecast("Guard", &[3, 4, 3]), [Some(0.3), None, Some(0.3)]);
        assert_eq!(forecast("Guard", &[6]), [None]);
        // A dodge is one beat, in which every blow misses.
        assert_eq!(forecast("Dodge", &[1, 2, 1]), [Some(0.0), None, Some(0.0)]);
        // A riposte strikes with the guard still up.
        assert_eq!(
            forecast("Riposte", &[1, 2, 1]),
            [Some(0.3), None, Some(0.3)]
        );
    }
}
