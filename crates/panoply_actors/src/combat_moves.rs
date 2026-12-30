//! What an actor fights with: its moves, from its exemplar, and the one it has committed to.

use bevy::{
    annotations::{DisplayName, Step, ValueRange},
    prelude::*,
};
use panoply_exemplar::{
    annotations::AspectIcon, EntryRef, InstanceKind, NativeAspect, ReflectAspect,
};
use rand::{rngs::SmallRng, RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::{CombatSkill, SkillBook};

/// An actor that fights the player, by the beat ([`CombatClock`](crate::CombatClock)).
#[derive(Component, Debug, Reflect, Clone, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/swords.png"))]
#[serde(default)]
pub struct CombatMoves {
    /// How near the player comes, in meters, before the actor turns on them.
    #[reflect(@Step(0.5), @DisplayName("Aggro radius"))]
    pub aggro_radius: f32,
    /// His share of the places around the player ([`CircleRules`](crate::CircleRules)): a half for
    /// a swarming creature, two for a great one, who fights alone.
    #[reflect(@Step(0.5), @ValueRange(0.25..=4.0), @DisplayName("Places"))]
    pub places: f32,
    #[reflect(@DisplayName("Moves"))]
    pub moves: Vec<CombatMove>,
}

impl Default for CombatMoves {
    fn default() -> Self {
        Self {
            aggro_radius: 4.0,
            places: 1.0,
            moves: Vec::new(),
        }
    }
}

impl NativeAspect for CombatMoves {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        kind == InstanceKind::Actor
    }
}

/// A skill an actor uses, once its beats are counted.
#[derive(Debug, Reflect, Clone, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatMove {
    #[reflect(@DisplayName("Skill"))]
    pub skill: EntryRef<CombatSkill>,
    /// How often the actor commits to it, relative to its others; never at 0.
    #[reflect(@Step(0.5), @DisplayName("Weight"))]
    pub weight: f32,
}

impl Default for CombatMove {
    fn default() -> Self {
        Self {
            skill: EntryRef::default(),
            weight: 1.0,
        }
    }
}

impl CombatMoves {
    /// The skills it has, with the weight of each. One the book lacks is left out.
    fn skills<'a>(&'a self, book: &'a SkillBook) -> impl Iterator<Item = (&'a CombatSkill, f32)> {
        self.moves
            .iter()
            .filter_map(|a_move| Some((book.skill(&a_move.skill)?, a_move.weight)))
    }

    /// Its shortest reach and its longest, or `None` if it strikes no one.
    pub(crate) fn reaches(&self, book: &SkillBook) -> Option<(f32, f32)> {
        self.skills(book)
            .filter_map(|(skill, _)| skill.foe_reach())
            .fold(None, |reaches, reach| {
                let (shortest, longest) = reaches.unwrap_or((reach, reach));
                Some((reach.min(shortest), reach.max(longest)))
            })
    }
}

/// The skill an actor has committed to, and how many of its beats it has counted. An actor without
/// one has committed to nothing. It keeps its own copy of the skill, so that editing the catalog
/// changes the next one.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct WindUp {
    pub skill: CombatSkill,
    pub count: u32,
}

impl WindUp {
    pub fn full(&self) -> bool {
        self.count >= self.skill.beats_to_count()
    }

    /// The beats until it lands, given the player in its reach: one, once the count is full.
    pub fn beats_left(&self) -> u32 {
        self.skill
            .beats_to_count()
            .saturating_sub(self.count)
            .max(1)
    }
}

/// The blow an actor last landed, hit or miss, for what shows it.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct LandedBlow {
    /// How many beats it took.
    pub beats: u32,
    /// When it landed, in the game clock's seconds.
    pub at: f32,
}

/// The generators a fight draws from. Seeded alike, a fight given the same inputs goes the same
/// way.
#[derive(Resource, Debug)]
pub struct CombatRng {
    /// Draws foes' moves.
    rng: SmallRng,
    /// Draws the clips skills play, apart, so that giving a skill another clip changes no fight.
    clip_rng: SmallRng,
    /// The clips last drawn from among several, the latest last.
    clips_drawn: Vec<String>,
}

/// How many times in a row the same clip may be drawn. Longer streaks are fair, but look broken.
const LONGEST_STREAK: usize = 2;
const CLIPS_REMEMBERED: usize = 16;

impl CombatRng {
    pub fn seeded(seed: u64) -> Self {
        Self {
            rng: SmallRng::seed_from_u64(seed),
            // Not the same seed, or a foe's move would foretell its clip.
            clip_rng: SmallRng::seed_from_u64(!seed),
            clips_drawn: Vec::new(),
        }
    }

    /// Draws one of `clips`, by its index, each as likely but for one drawn `LONGEST_STREAK` times
    /// in a row from among them. There must be at least one.
    pub(crate) fn draw_unstreaky(&mut self, clips: &[&str]) -> usize {
        let mut recent = self
            .clips_drawn
            .iter()
            .rev()
            .filter(|drawn| clips.contains(&drawn.as_str()))
            .take(LONGEST_STREAK);
        let streak = recent.next().filter(|last| {
            let rest: Vec<_> = recent.collect();
            rest.len() == LONGEST_STREAK - 1 && rest.iter().all(|drawn| drawn == last)
        });
        let mut open: Vec<usize> = (0..clips.len())
            .filter(|&index| streak.is_none_or(|streak| streak != clips[index]))
            .collect();
        if open.is_empty() {
            open = (0..clips.len()).collect();
        }
        let drawn = open[self.clip_rng.random_range(0..open.len())];
        if self.clips_drawn.len() == CLIPS_REMEMBERED {
            self.clips_drawn.remove(0);
        }
        self.clips_drawn.push(clips[drawn].into());
        drawn
    }
}

impl Default for CombatRng {
    /// Seeded from the clock, so each run draws differently.
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos() as u64);
        Self::seeded(seed)
    }
}

/// Draws one of the skills in `moves` by weight, among those that reach a player `gap` away, or
/// among them all if none does, since the actor must then close as it counts; `None` if it has
/// none. One an actor uses on itself reaches always.
///
/// TODO(PAN171): goals choose the class of attack, and so whether to close.
pub(crate) fn draw_move(
    moves: &CombatMoves,
    book: &SkillBook,
    gap: f32,
    rng: &mut CombatRng,
) -> Option<CombatSkill> {
    let mut candidates: Vec<(&CombatSkill, f32)> = moves
        .skills(book)
        .filter(|(_, weight)| weight.is_finite() && *weight > 0.0)
        .collect();
    let reaches = |skill: &CombatSkill| skill.foe_reach().is_none_or(|reach| reach >= gap);
    if candidates.iter().any(|(skill, _)| reaches(skill)) {
        candidates.retain(|(skill, _)| reaches(skill));
    }
    let (last, _) = *candidates.last()?;
    let total: f32 = candidates.iter().map(|(_, weight)| weight).sum();
    let mut draw = rng.rng.random_range(0.0..total);
    for (skill, weight) in candidates {
        if draw < weight {
            return Some(skill.clone());
        }
        draw -= weight;
    }
    // Rounding can leave the draw past the last weight.
    Some(last.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat_skill::tests::blow;

    /// Moves of these names, reaches and weights, and the book their skills are in.
    fn moves(entries: &[(&str, f32, f32)]) -> (CombatMoves, SkillBook) {
        let mut book = SkillBook::default();
        let moves = entries
            .iter()
            .map(|&(name, reach, weight)| {
                let skill = CombatSkill {
                    name: name.into(),
                    ..blow(1, 0.0, reach)
                };
                CombatMove {
                    skill: book.add_skill(name, skill),
                    weight,
                }
            })
            .collect();
        (CombatMoves { moves, ..default() }, book)
    }

    #[test]
    fn moves_are_drawn_by_weight_among_those_that_reach_if_any_does() {
        let (moves, book) = moves(&[
            ("often", 1.5, 3.0),
            ("seldom", 1.5, 1.0),
            ("never", 1.5, 0.0),
            ("long", 5.0, 1.0),
        ]);
        let mut rng = CombatRng::seeded(7);
        let mut often = 0;
        for _ in 0..5000 {
            let drawn = draw_move(&moves, &book, 1.0, &mut rng).unwrap();
            assert_ne!(drawn.name, "never");
            often += usize::from(drawn.name == "often");
        }
        assert!((2850..3150).contains(&often), "{often} of 5000");
        let mut names = |gap| {
            let drawn = (0..100).map(|_| draw_move(&moves, &book, gap, &mut rng).unwrap().name);
            let mut names: Vec<_> = drawn.collect();
            names.sort();
            names.dedup();
            names
        };
        assert_eq!(names(3.0), ["long"]);
        assert_eq!(names(6.0), ["long", "often", "seldom"]);
        let none = CombatMoves::default();
        assert_eq!(draw_move(&none, &book, 1.0, &mut rng), None);
        assert_eq!(moves.reaches(&book), Some((1.5, 5.0)));
    }

    /// Draws from among other clips come between.
    #[test]
    fn no_clip_is_drawn_three_times_in_a_row() {
        let mut rng = CombatRng::seeded(5);
        let mut drawn = Vec::new();
        for _ in 0..200 {
            drawn.push(rng.draw_unstreaky(&["jump", "duck"]));
            rng.draw_unstreaky(&["left", "right"]);
        }
        assert!(drawn.windows(3).all(|three| three != [three[0]; 3]));
        assert!(drawn.windows(2).any(|two| two[0] == two[1]), "alternates");
        let jumps = drawn.iter().filter(|&&index| index == 0).count();
        assert!((80..=120).contains(&jumps), "{jumps} jumps of 200");
        // The same clip listed twice may always be drawn.
        for _ in 0..5 {
            rng.draw_unstreaky(&["same", "same"]);
        }
    }

    #[test]
    fn a_seed_draws_the_same_moves_whatever_clips_are_drawn() {
        let (moves, book) = moves(&[("a", 1.5, 1.0), ("b", 1.5, 1.0)]);
        let names = |clips: &[&str]| {
            let mut rng = CombatRng::seeded(3);
            (0..20)
                .map(|_| {
                    if !clips.is_empty() {
                        rng.draw_unstreaky(clips);
                    }
                    draw_move(&moves, &book, 1.0, &mut rng).unwrap().name
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), names(&[]));
        assert_eq!(names(&[]), names(&["jump", "duck"]));
    }
}
