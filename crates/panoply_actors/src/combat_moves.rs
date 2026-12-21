//! What an actor fights with: its moves, from its exemplar, and the one it has committed to.

use bevy::{
    annotations::{DisplayName, Step, ValueRange},
    prelude::*,
};
use panoply_exemplar::{annotations::AspectIcon, InstanceKind, NativeAspect, ReflectAspect};
use rand::{rngs::SmallRng, RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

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

/// A blow that lands once its beats are counted.
///
/// TODO(PAN111f): a reference to a skill asset, and a weight.
#[derive(Debug, Reflect, Clone, PartialEq, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatMove {
    #[reflect(@DisplayName("Name"))]
    pub name: String,
    /// How many beats are counted before it lands.
    #[reflect(@DisplayName("Beats"))]
    pub beats: u32,
    #[reflect(@Step(1.0), @DisplayName("Damage"))]
    pub damage: f32,
    /// From the actor's center to the player's body, in meters.
    #[reflect(@Step(0.1), @DisplayName("Reach"))]
    pub reach: f32,
    /// How often the actor commits to it, relative to its others; never at 0.
    #[reflect(@Step(0.5), @DisplayName("Weight"))]
    pub weight: f32,
    /// Played as it lands.
    #[reflect(@DisplayName("Clip"))]
    pub clip: String,
}

impl Default for CombatMove {
    fn default() -> Self {
        Self {
            name: String::new(),
            beats: 1,
            damage: 0.0,
            reach: 1.5,
            weight: 1.0,
            clip: String::new(),
        }
    }
}

/// The move an actor has committed to, and how many of its beats it has counted. An actor without
/// one has committed to nothing. It keeps its own copy of the move, so that editing the exemplar
/// changes the next one.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct WindUp {
    pub blow: CombatMove,
    pub count: u32,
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

/// The generator foes draw their moves from. Seeded alike, a fight given the same inputs goes the
/// same way.
#[derive(Resource, Debug)]
pub struct CombatRng(pub SmallRng);

impl CombatRng {
    pub fn seeded(seed: u64) -> Self {
        Self(SmallRng::seed_from_u64(seed))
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

/// Draws one of the moves that reach a player `gap` away, by weight; `None` if none does.
pub(crate) fn draw_move(moves: &[CombatMove], gap: f32, rng: &mut CombatRng) -> Option<CombatMove> {
    let candidates: Vec<&CombatMove> = moves
        .iter()
        .filter(|a_move| a_move.reach >= gap && a_move.weight.is_finite() && a_move.weight > 0.0)
        .collect();
    let last = *candidates.last()?;
    let total: f32 = candidates.iter().map(|a_move| a_move.weight).sum();
    let mut draw = rng.0.random_range(0.0..total);
    for a_move in candidates {
        if draw < a_move.weight {
            return Some(a_move.clone());
        }
        draw -= a_move.weight;
    }
    // Rounding can leave the draw past the last weight.
    Some(last.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_move(name: &str, reach: f32, weight: f32) -> CombatMove {
        CombatMove {
            name: name.into(),
            reach,
            weight,
            ..default()
        }
    }

    #[test]
    fn moves_are_drawn_by_weight_among_those_that_reach() {
        let moves = [
            a_move("often", 1.5, 3.0),
            a_move("seldom", 1.5, 1.0),
            a_move("never", 1.5, 0.0),
            a_move("long", 5.0, 1.0),
        ];
        let mut rng = CombatRng::seeded(7);
        let mut often = 0;
        for _ in 0..5000 {
            let drawn = draw_move(&moves, 1.0, &mut rng).unwrap();
            assert_ne!(drawn.name, "never");
            often += usize::from(drawn.name == "often");
        }
        assert!((2850..3150).contains(&often), "{often} of 5000");
        assert_eq!(draw_move(&moves, 3.0, &mut rng).unwrap().name, "long");
        assert_eq!(draw_move(&moves, 6.0, &mut rng), None);
    }

    #[test]
    fn a_seed_draws_the_same_moves() {
        let moves = [a_move("a", 1.5, 1.0), a_move("b", 1.5, 1.0)];
        let names = || {
            let mut rng = CombatRng::seeded(3);
            (0..20)
                .map(|_| draw_move(&moves, 1.0, &mut rng).unwrap().name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(), names());
    }
}
