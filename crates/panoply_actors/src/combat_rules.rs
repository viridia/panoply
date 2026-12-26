//! Combat's numbers that belong to no one actor, a catalog entry
//! (`assets/catalog/combat.combat_rules.json`), so that they can be tuned while a fight runs.

use bevy::{
    annotations::{DisplayName, Step, ValueRange},
    prelude::*,
};
use panoply_exemplar::{CatalogEntry, EntryCatalog, EntryRef};

use crate::{combat_skill::skill_ref, CombatSkill};

const CATALOG: &str = "catalog/combat.combat_rules.json";

/// The entry the game plays by.
const ENTRY: &str = "Standard";

/// How many slots each group of the action bar has.
pub(crate) const GROUP_SLOTS: usize = 3;

#[derive(Asset, Reflect, Clone, Debug, PartialEq)]
#[reflect(Default, @DisplayName("Combat rules"))]
pub struct CombatRules {
    /// How long a beat of walking is, in seconds, and how long a beat of an action plays.
    #[reflect(@Step(0.05), @ValueRange(0.1..=2.0), @DisplayName("Beat length"))]
    pub beat_secs: f32,
    /// The hero's basic skills with a weapon in hand, in the bar's order. The first is the attack
    /// that a click on a foe makes.
    ///
    /// TODO(PAN236): the weapon's.
    #[reflect(@DisplayName("Skills, armed"))]
    pub armed_skills: Vec<EntryRef<CombatSkill>>,
    /// The same, with bare hands.
    #[reflect(@DisplayName("Skills, unarmed"))]
    pub unarmed_skills: Vec<EntryRef<CombatSkill>>,
    /// The hero's prepared skills with a weapon in hand, in the bar's order after the basic ones:
    /// three at most.
    #[reflect(@DisplayName("Prepared, armed"))]
    pub armed_prepared: Vec<EntryRef<CombatSkill>>,
    /// The same, with bare hands, whose guard is basic.
    #[reflect(@DisplayName("Prepared, unarmed"))]
    pub unarmed_prepared: Vec<EntryRef<CombatSkill>>,
    #[reflect(@DisplayName("Circle"))]
    pub circle: CircleRules,
}

/// The circle ([combat.md](../../../docs/combat.md), The circle): how many places, and where foes
/// stand.
#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(Default)]
pub struct CircleRules {
    /// Shared by the foes who strike, each taking his exemplar's share.
    #[reflect(@Step(0.5), @ValueRange(0.5..=4.0), @DisplayName("Places"))]
    pub places: f32,
    /// How many beats the place of a foe who dies stays empty before another takes it.
    #[reflect(@Step(0.5), @ValueRange(0.0..=8.0), @DisplayName("Vacant beats"))]
    pub vacant_beats: f32,
    /// How far apart foes keep along a ring, in meters of arc.
    #[reflect(@Step(0.1), @ValueRange(0.0..=4.0), @DisplayName("Gap"))]
    pub stand_gap: f32,
    /// How far beyond the longest reach the waiting stand, in meters.
    #[reflect(@Step(0.1), @ValueRange(0.0..=6.0), @DisplayName("Waiting margin"))]
    pub waiting_margin: f32,
    /// How far the waiting may be off their ring, nearer or farther, before they move, in meters
    /// in all.
    #[reflect(@Step(0.1), @ValueRange(0.0..=4.0), @DisplayName("Waiting band"))]
    pub waiting_band: f32,
    /// How long a foe's bearing takes to come most of the way round to his real direction from
    /// the hero, in seconds: its time constant.
    #[reflect(@Step(0.05), @ValueRange(0.05..=3.0), @DisplayName("Bearing lag"))]
    pub bearing_lag: f32,
}

impl Default for CircleRules {
    fn default() -> Self {
        Self {
            places: 2.0,
            vacant_beats: 1.0,
            stand_gap: 1.5,
            waiting_margin: 2.5,
            waiting_band: 1.5,
            bearing_lag: 0.5,
        }
    }
}

impl Default for CombatRules {
    fn default() -> Self {
        let basic = |skills: [&str; 3]| skills.map(skill_ref).to_vec();
        Self {
            beat_secs: 0.6,
            armed_skills: basic(["Cut", "Thrust", "Dodge"]),
            unarmed_skills: basic(["Punch", "Guard", "Dodge"]),
            armed_prepared: vec![skill_ref("Riposte"), skill_ref("GuardArmed")],
            unarmed_prepared: vec![skill_ref("Riposte")],
            circle: CircleRules::default(),
        }
    }
}

impl CombatRules {
    pub fn basic_skills(&self, armed: bool) -> &[EntryRef<CombatSkill>] {
        if armed {
            &self.armed_skills
        } else {
            &self.unarmed_skills
        }
    }

    pub fn prepared_skills(&self, armed: bool) -> &[EntryRef<CombatSkill>] {
        if armed {
            &self.armed_prepared
        } else {
            &self.unarmed_prepared
        }
    }

    /// The skill in the bar's slot `slot`, counted from 0: the basic group's, then the prepared.
    pub fn skill_in_slot(&self, armed: bool, slot: usize) -> Option<&EntryRef<CombatSkill>> {
        match slot.checked_sub(GROUP_SLOTS) {
            None => self.basic_skills(armed).get(slot),
            Some(prepared) if prepared < GROUP_SLOTS => self.prepared_skills(armed).get(prepared),
            Some(_) => None,
        }
    }
}

impl CatalogEntry for CombatRules {
    const EXTENSION: &'static str = "combat_rules.json";
}

/// The rules in force: the catalog's entry once it has loaded, followed as it changes. A resource
/// of its own, so that a fight can run with no assets.
#[derive(Resource, Deref, Clone, Debug, Default)]
pub struct ActiveCombatRules(pub CombatRules);

/// The catalog, held so that it stays loaded.
#[derive(Resource)]
pub(crate) struct CombatRulesCatalog(Handle<EntryCatalog<CombatRules>>);

pub(crate) fn load_combat_rules(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(CombatRulesCatalog(server.load(CATALOG)));
}

pub(crate) fn follow_combat_rules(
    mut events: MessageReader<AssetEvent<CombatRules>>,
    catalog: Res<CombatRulesCatalog>,
    catalogs: Res<Assets<EntryCatalog<CombatRules>>>,
    entries: Res<Assets<CombatRules>>,
    mut active: ResMut<ActiveCombatRules>,
) {
    if events.read().count() == 0 {
        return;
    }
    let entry = catalogs.get(&catalog.0).and_then(|catalog| {
        let (_, handle) = catalog.entries().find(|(label, _)| *label == ENTRY)?;
        entries.get(handle)
    });
    if let Some(entry) = entry {
        if active.0 != *entry {
            active.0 = entry.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::reflect::TypeRegistry;
    use panoply_exemplar::read_entries;
    use panoply_saga::FormulaQueue;

    use super::*;
    use crate::SkillBook;

    #[test]
    fn the_catalog_has_the_entry_the_game_plays_by() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(CATALOG);
        let mut registry = TypeRegistry::new();
        registry.register::<CombatRules>();
        let entries: Vec<(String, CombatRules)> = read_entries(
            &std::fs::read(file).unwrap(),
            &registry,
            &mut FormulaQueue::default(),
        )
        .unwrap();
        let (_, rules) = entries.iter().find(|(label, _)| label == ENTRY).unwrap();
        assert!(rules.beat_secs > 0.0);
        let book = SkillBook::shipped();
        for armed in [true, false] {
            let skills = rules.basic_skills(armed);
            for skill in skills {
                assert!(book.skill(skill).is_some(), "no skill {skill:?}");
            }
            let attack = book.skill(&skills[0]).unwrap();
            assert!(attack.foe_reach().is_some(), "{attack:?} strikes no one");
            let prepared = rules.prepared_skills(armed);
            assert!(prepared.len() <= GROUP_SLOTS);
            for skill in prepared {
                assert!(book.skill(skill).is_some(), "no skill {skill:?}");
            }
        }
    }
}
