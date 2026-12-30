//! Skills and statuses as data ([combat.md](../../../docs/combat.md), How a skill is built): what an
//! action costs, whom it reaches and what it does, the same for the player and everyone else. Each
//! piece answers for itself, so code can predict what a skill would do as well as use it.

use bevy::{
    annotations::{DisplayName, Step, ValueRange},
    platform::collections::HashMap,
    prelude::*,
};
use panoply_exemplar::{CatalogEntry, EntryCatalog, EntryRef, IconFile, SoundFile};

use crate::{CombatRng, PlayClip};

const SKILL_CATALOG: &str = "catalog/skills.skill.json";
const STATUS_CATALOG: &str = "catalog/statuses.status.json";

/// An action in combat, a catalog entry.
#[derive(Asset, Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(Default, @DisplayName("Skill"))]
pub struct CombatSkill {
    #[reflect(@DisplayName("Name"))]
    pub name: String,
    #[reflect(@DisplayName("Icon"))]
    pub icon: IconFile,
    /// Its user plays one of these, drawn at random, as its effects happen.
    #[reflect(@DisplayName("Clips"))]
    pub clips: Vec<SkillClip>,
    /// Whoever bears a status it applied plays one of these as a blow first meets the status, timed
    /// by its lead, or at once if the player uses it with no blow coming, unless it holds.
    #[reflect(@DisplayName("Answer clips"))]
    pub answer_clips: Vec<SkillClip>,
    /// The sound of its blow landing on somebody, unless its user's weapon has a `StrikeSound`: for
    /// fists, claws and teeth.
    #[reflect(@DisplayName("Strike sound"))]
    pub strike_sound: SoundFile,
    #[reflect(@DisplayName("Price"))]
    pub price: SkillPrice,
    /// How many beats of its price pass before its effects happen, when the player uses it: 0 for at
    /// once. A heavy blow that lands on them undefended meanwhile interrupts it. A foe counts the
    /// whole price first, whatever this is.
    #[reflect(@DisplayName("Wind-up"))]
    pub wind_up: u32,
    /// Its blow, undefended, interrupts a skill being wound up.
    #[reflect(@DisplayName("Heavy"))]
    pub heavy: bool,
    /// How many beats must pass after it before the player can use it again. One that holds counts
    /// them from its start.
    #[reflect(@DisplayName("Cooldown"))]
    pub cooldown: u32,
    #[reflect(@DisplayName("Target"))]
    pub target: SkillTarget,
    /// What must hold for it to be used, every one of them.
    #[reflect(@DisplayName("Triggers"))]
    pub triggers: Vec<SkillTrigger>,
    /// What it does, in order.
    #[reflect(@DisplayName("Effects"))]
    pub effects: Vec<SkillEffect>,
}

/// A clip that a skill has an actor play, once or for a while.
#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(Default)]
pub struct SkillClip {
    #[reflect(@DisplayName("Clip"))]
    pub clip: String,
    /// Of the clip's own. Its sounds keep to it.
    #[reflect(@DisplayName("Speed"), @Step(0.05), @ValueRange(0.25..=4.0))]
    pub speed: f32,
    /// How long the actor takes to move into it from what it was playing, in seconds.
    #[reflect(@DisplayName("Fade"), @Step(0.02), @ValueRange(0.0..=1.0))]
    pub fade: f32,
    /// Loop it for this many seconds, the fade among them, as a pose is held. Without one, it plays
    /// once.
    #[reflect(@DisplayName("Hold"), @Step(0.05), @ValueRange(0.05..=5.0))]
    pub hold: Option<f32>,
    /// How far into it its blow connects, in seconds at its own speed.
    #[reflect(@DisplayName("Connects"), @Step(0.02), @ValueRange(0.0..=2.0))]
    pub connects: f32,
    /// For an answer, how long before the blow connects it starts, in seconds, whatever the
    /// attacker's clip, or with the swing if that is later. Without one, it starts with the swing.
    #[reflect(@DisplayName("Lead"), @Step(0.02), @ValueRange(0.0..=1.0))]
    pub lead: Option<f32>,
    /// The way its blow comes.
    #[reflect(@DisplayName("Line"))]
    pub line: BlowLine,
    /// For an answer, the lines of blow it gets out of the way of. With none, it suits any.
    #[reflect(@DisplayName("Suits"))]
    pub suits: Vec<BlowLine>,
}

/// The way a blow comes at its target. It decides only what the answer looks like: a duck under an
/// overhead blow meets the blade.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Default)]
pub enum BlowLine {
    #[default]
    Across,
    Down,
    /// Straight at the target, as a bite or a thrust, so that only stepping aside avoids it.
    Straight,
}

/// What can be seen of a blow, for an answer to be chosen and timed by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlowSwing {
    /// How long until it is seen to connect, in seconds.
    pub connects: f32,
    pub line: BlowLine,
}

impl Default for SkillClip {
    fn default() -> Self {
        let PlayClip {
            clip,
            speed,
            fade,
            hold,
            ..
        } = PlayClip::default();
        Self {
            clip,
            speed,
            fade,
            hold,
            connects: 0.0,
            lead: None,
            line: BlowLine::default(),
            suits: Vec::new(),
        }
    }
}

impl SkillClip {
    pub(crate) fn play(self) -> PlayClip {
        PlayClip {
            hit_ends_after: Some(self.swing().connects),
            clip: self.clip,
            speed: self.speed,
            fade: self.fade,
            hold: self.hold,
            delay: 0.0,
        }
    }

    /// Plays it as the answer to a blow that connects in `connects` seconds.
    pub(crate) fn answer(self, connects: f32) -> PlayClip {
        PlayClip {
            delay: self.lead.map_or(0.0, |lead| (connects - lead).max(0.0)),
            ..self.play()
        }
    }

    /// Plays it at whatever speed has its blow connect in `secs` seconds, for a skill wound up.
    pub(crate) fn play_to_connect_in(self, secs: f32) -> PlayClip {
        let speed = if self.connects > 0.0 && secs > 0.0 {
            self.connects / secs
        } else {
            self.speed
        };
        Self { speed, ..self }.play()
    }

    /// Its blow, as the clip starts.
    pub(crate) fn swing(&self) -> BlowSwing {
        BlowSwing {
            connects: self.connects / self.speed.max(0.01),
            line: self.line,
        }
    }
}

/// Draws one of `answers` that suits a blow coming along `line`, or one of them all if none does.
pub(crate) fn draw_answer(
    world: &mut World,
    answers: &[SkillClip],
    line: BlowLine,
) -> Option<SkillClip> {
    let suited: Vec<SkillClip> = answers
        .iter()
        .filter(|answer| answer.suits.is_empty() || answer.suits.contains(&line))
        .cloned()
        .collect();
    draw_clip(world, if suited.is_empty() { answers } else { &suited })
}

/// Draws one of `clips` at random, without long streaks, or `None` if there are none.
pub(crate) fn draw_clip(world: &mut World, clips: &[SkillClip]) -> Option<SkillClip> {
    match clips {
        [] => None,
        [only] => Some(only.clone()),
        several => {
            let names: Vec<&str> = several.iter().map(|clip| clip.clip.as_str()).collect();
            let drawn = world.resource_mut::<CombatRng>().draw_unstreaky(&names);
            Some(several[drawn].clone())
        }
    }
}

/// What a skill costs. The player's effects happen at once, or once wound up, and the rest of its
/// beats pass after; a foe counts them all first.
#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Default)]
pub enum SkillPrice {
    /// This many beats, at least one, so that no turn is free.
    Beats(u32),
    /// As long as the first status it applies lasts.
    WhileStatusLasts,
}

impl Default for SkillPrice {
    fn default() -> Self {
        Self::Beats(1)
    }
}

/// Whom a skill reaches.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq)]
#[reflect(Default)]
pub enum SkillTarget {
    /// Whoever uses it.
    #[default]
    User,
    Foe {
        /// From the user's center to the target's body, in meters.
        #[reflect(@Step(0.1))]
        reach: f32,
    },
}

/// A state of the fight that lights a skill.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq)]
#[reflect(Default)]
pub enum SkillTrigger {
    /// A foe holds a place in the circle, and so may strike.
    #[default]
    FoeEngaged,
    /// A foe is [`LeftOpen`](crate::LeftOpen). The skill strikes one who is, the target if it can.
    FoeOpen,
}

/// What the triggers of the player's skills read of the fight, as it will be when the player is next
/// free to act.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FightOccasion {
    pub foe_engaged: bool,
    /// The living foes left open.
    pub open_foes: Vec<Entity>,
}

/// One thing a skill does to its target.
#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(Default)]
pub enum SkillEffect {
    Damage {
        #[reflect(@Step(1.0))]
        amount: f32,
    },
    ApplyStatus {
        status: EntryRef<ActorStatus>,
        #[reflect(default)]
        on: StatusBearer,
    },
}

/// Who gets a status that a skill applies.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Default)]
pub enum StatusBearer {
    /// Whoever the skill is aimed at.
    #[default]
    Target,
    /// Whoever uses it, though it is aimed at a foe.
    User,
}

impl Default for SkillEffect {
    fn default() -> Self {
        Self::Damage { amount: 0.0 }
    }
}

/// What may come over an actor for a while ([stats.md](../../../docs/stats.md), Statuses), a catalog
/// entry.
#[derive(Asset, Reflect, Clone, Debug, PartialEq)]
#[reflect(Default, @DisplayName("Status"))]
pub struct ActorStatus {
    #[reflect(@DisplayName("Name"))]
    pub name: String,
    /// The most beats it lasts.
    #[reflect(@DisplayName("Beats"))]
    pub beats: u32,
    /// What ends it sooner.
    #[reflect(@DisplayName("Ends on"))]
    pub ends_on: StatusEnd,
    #[reflect(@DisplayName("Interceptors"))]
    pub interceptors: Vec<BlowInterceptor>,
    /// Whoever strikes its bearer is left open, for the bearer's next action only.
    #[reflect(@DisplayName("Opens striker"))]
    pub opens_striker: bool,
}

impl Default for ActorStatus {
    fn default() -> Self {
        Self {
            name: String::new(),
            beats: 1,
            ends_on: StatusEnd::default(),
            interceptors: Vec::new(),
            opens_striker: false,
        }
    }
}

/// An event that ends a status before its beats are up.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq)]
#[reflect(Default)]
pub enum StatusEnd {
    #[default]
    Nothing,
    /// A blow has landed on its bearer. It lasts out that beat, so it meets every blow of it.
    BlowTaken,
}

/// Rewrites a blow about to land on a status's bearer.
#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Default)]
pub enum BlowInterceptor {
    ReduceBlow {
        /// The share of the damage taken off: 1 avoids the blow.
        #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
        share: f32,
    },
}

impl Default for BlowInterceptor {
    fn default() -> Self {
        Self::ReduceBlow { share: 0.5 }
    }
}

/// What is left of a blow of `amount` once `interceptors` have had it. The fight and any forecast of
/// it both ask this.
pub fn intercept_blow<'a>(
    amount: f32,
    interceptors: impl IntoIterator<Item = &'a BlowInterceptor>,
) -> f32 {
    interceptors
        .into_iter()
        .fold(amount, |amount, interceptor| match interceptor {
            BlowInterceptor::ReduceBlow { share } => amount * (1.0 - share.clamp(0.0, 1.0)),
        })
}

impl CombatSkill {
    /// The beats a foe counts before it lands.
    pub fn beats_to_count(&self) -> u32 {
        match self.price {
            SkillPrice::Beats(beats) => beats.max(1),
            SkillPrice::WhileStatusLasts => 1,
        }
    }

    /// The beats that pass before it lands on a foe when the player uses it, at most its price; 0 if
    /// it lands at once.
    pub(crate) fn beats_to_wind_up(&self) -> u32 {
        match (self.price, self.target) {
            (SkillPrice::Beats(_), SkillTarget::Foe { .. }) => {
                self.wind_up.min(self.beats_to_count())
            }
            _ => 0,
        }
    }

    /// How far off a foe may be for it to strike them, or `None` if it strikes no one.
    pub fn foe_reach(&self) -> Option<f32> {
        match self.target {
            SkillTarget::User => None,
            SkillTarget::Foe { reach } => Some(reach),
        }
    }

    /// What it takes from its target, before anything on the target intercepts it.
    pub fn damage(&self) -> f32 {
        self.effects
            .iter()
            .map(|effect| match effect {
                SkillEffect::Damage { amount } => *amount,
                SkillEffect::ApplyStatus { .. } => 0.0,
            })
            .sum()
    }

    /// Whether every trigger holds.
    pub fn is_lit(&self, occasion: &FightOccasion) -> bool {
        self.triggers.iter().all(|trigger| match trigger {
            SkillTrigger::FoeEngaged => occasion.foe_engaged,
            SkillTrigger::FoeOpen => !occasion.open_foes.is_empty(),
        })
    }

    /// Whether it strikes only a foe left open.
    pub(crate) fn needs_open_foe(&self) -> bool {
        self.triggers.contains(&SkillTrigger::FoeOpen)
    }

    /// The statuses it puts on whoever uses it.
    pub(crate) fn statuses_on_user(&self) -> impl Iterator<Item = &EntryRef<ActorStatus>> {
        self.effects.iter().filter_map(|effect| match effect {
            SkillEffect::ApplyStatus { status, on } => {
                let own = self.target == SkillTarget::User || *on == StatusBearer::User;
                own.then_some(status)
            }
            SkillEffect::Damage { .. } => None,
        })
    }
}

impl CatalogEntry for CombatSkill {
    const EXTENSION: &'static str = "skill.json";
}

impl CatalogEntry for ActorStatus {
    const EXTENSION: &'static str = "status.json";
}

/// Every skill and status, by the path an [`EntryRef`] names it by, followed as the catalogs change.
/// A resource of its own, so that a fight can run with no assets.
#[derive(Resource, Clone, Debug, Default)]
pub struct SkillBook {
    skills: HashMap<String, CombatSkill>,
    statuses: HashMap<String, ActorStatus>,
}

impl SkillBook {
    pub fn skill(&self, skill: &EntryRef<CombatSkill>) -> Option<&CombatSkill> {
        self.skills.get(&skill.0)
    }

    pub fn status(&self, status: &EntryRef<ActorStatus>) -> Option<&ActorStatus> {
        self.statuses.get(&status.0)
    }
}

/// A reference to the skill `label` in the game's catalog.
pub(crate) fn skill_ref(label: &str) -> EntryRef<CombatSkill> {
    EntryRef::new(format!("{SKILL_CATALOG}#{label}"))
}

/// The catalogs, held so that they stay loaded.
#[derive(Resource)]
pub(crate) struct SkillCatalogs {
    skills: Handle<EntryCatalog<CombatSkill>>,
    statuses: Handle<EntryCatalog<ActorStatus>>,
    /// The skills' own, ready to play.
    sounds: Vec<Handle<AudioSource>>,
}

pub(crate) fn load_skills(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(SkillCatalogs {
        skills: server.load(SKILL_CATALOG),
        statuses: server.load(STATUS_CATALOG),
        sounds: Vec::new(),
    });
}

pub(crate) fn follow_skills(
    mut skill_events: MessageReader<AssetEvent<CombatSkill>>,
    mut status_events: MessageReader<AssetEvent<ActorStatus>>,
    mut catalogs: ResMut<SkillCatalogs>,
    server: Res<AssetServer>,
    skill_catalogs: Res<Assets<EntryCatalog<CombatSkill>>>,
    status_catalogs: Res<Assets<EntryCatalog<ActorStatus>>>,
    skills: Res<Assets<CombatSkill>>,
    statuses: Res<Assets<ActorStatus>>,
    mut book: ResMut<SkillBook>,
) {
    if skill_events.read().count() > 0 {
        if let Some(catalog) = skill_catalogs.get(&catalogs.skills) {
            book.skills = entries_by_path(SKILL_CATALOG, catalog, &skills);
            catalogs.sounds = book
                .skills
                .values()
                .map(|skill| skill.strike_sound.path())
                .filter(|sound| !sound.is_empty())
                .map(|sound| server.load(sound.to_owned()))
                .collect();
        }
    }
    if status_events.read().count() > 0 {
        if let Some(catalog) = status_catalogs.get(&catalogs.statuses) {
            book.statuses = entries_by_path(STATUS_CATALOG, catalog, &statuses);
        }
    }
}

fn entries_by_path<T: CatalogEntry>(
    path: &str,
    catalog: &EntryCatalog<T>,
    entries: &Assets<T>,
) -> HashMap<String, T> {
    catalog
        .entries()
        .filter_map(|(label, handle)| {
            Some((format!("{path}#{label}"), entries.get(handle)?.clone()))
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::reflect::TypeRegistry;
    use panoply_exemplar::read_entries;
    use panoply_saga::FormulaQueue;

    use super::*;

    fn read_catalog<T: CatalogEntry>(path: &str) -> HashMap<String, T> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(path);
        let mut registry = TypeRegistry::new();
        registry.register::<T>();
        read_entries::<T>(
            &std::fs::read(file).unwrap(),
            &registry,
            &mut FormulaQueue::default(),
        )
        .unwrap()
        .into_iter()
        .map(|(label, entry)| (format!("{path}#{label}"), entry))
        .collect()
    }

    impl SkillBook {
        /// The game's own skills and statuses.
        pub(crate) fn shipped() -> Self {
            Self {
                skills: read_catalog(SKILL_CATALOG),
                statuses: read_catalog(STATUS_CATALOG),
            }
        }

        /// Adds a skill for a test, and returns the reference to it.
        pub(crate) fn add_skill(
            &mut self,
            label: &str,
            skill: CombatSkill,
        ) -> EntryRef<CombatSkill> {
            self.skills.insert(label.into(), skill);
            EntryRef::new(label)
        }
    }

    /// A skill that counts `beats`, then deals `damage` to a foe within `reach`.
    pub(crate) fn blow(beats: u32, damage: f32, reach: f32) -> CombatSkill {
        CombatSkill {
            clips: vec![SkillClip {
                clip: "Punch".into(),
                ..default()
            }],
            price: SkillPrice::Beats(beats),
            target: SkillTarget::Foe { reach },
            effects: vec![SkillEffect::Damage { amount: damage }],
            ..default()
        }
    }

    #[test]
    fn the_games_skills_name_statuses_it_has() {
        let book = SkillBook::shipped();
        assert!(!book.skills.is_empty());
        for (path, skill) in &book.skills {
            assert!(!skill.effects.is_empty(), "{path} does nothing");
            let mut statuses = 0;
            for effect in &skill.effects {
                if let SkillEffect::ApplyStatus { status, .. } = effect {
                    assert!(book.status(status).is_some(), "{path} names {status:?}");
                    statuses += 1;
                }
            }
            // It would hold for a status that never comes.
            assert!(
                skill.price != SkillPrice::WhileStatusLasts || statuses > 0,
                "{path} holds, and applies no status"
            );
        }
        for (path, status) in &book.statuses {
            assert!(status.beats > 0, "{path} lasts no beats");
        }
    }

    /// However long the attacker's swing takes, or however fast it plays.
    #[test]
    fn an_answer_starts_its_lead_before_the_blow_connects() {
        let swing = |connects, speed| SkillClip {
            connects,
            speed,
            ..default()
        };
        let answer = |lead| SkillClip { lead, ..default() };
        for (swing, lead, delay) in [
            (swing(0.4, 1.0), Some(0.1), 0.3),
            (swing(0.8, 1.0), Some(0.1), 0.7),
            (swing(0.8, 2.0), Some(0.1), 0.3),
            (swing(0.1, 1.0), Some(0.3), 0.0),
            (swing(0.4, 1.0), None, 0.0),
        ] {
            let played = answer(lead).answer(swing.swing().connects);
            assert!((played.delay - delay).abs() < 1e-5, "{swing:?}, {lead:?}");
        }
    }

    #[test]
    fn a_wound_up_clip_connects_as_its_blow_lands() {
        let clip = SkillClip {
            connects: 0.8,
            ..default()
        };
        for secs in [0.7, 1.2] {
            let played = clip.clone().play_to_connect_in(secs);
            assert!((0.8 / played.speed - secs).abs() < 1e-5);
            assert!((played.hit_ends_after.unwrap() - secs).abs() < 1e-5);
        }
    }

    #[test]
    fn an_answer_suits_the_line_of_its_blow() {
        let answer = |clip: &str, suits| SkillClip {
            clip: clip.into(),
            suits,
            ..default()
        };
        let duck = answer("duck", vec![BlowLine::Across]);
        let sidestep = answer("sidestep", vec![BlowLine::Down, BlowLine::Straight]);
        let block = answer("block", vec![]);
        let mut world = World::new();
        world.insert_resource(CombatRng::seeded(1));
        for (answers, line, fitting) in [
            (vec![&duck, &sidestep], BlowLine::Down, vec!["sidestep"]),
            (vec![&duck, &sidestep], BlowLine::Across, vec!["duck"]),
            (vec![&duck, &sidestep], BlowLine::Straight, vec!["sidestep"]),
            (
                vec![&duck, &sidestep, &block],
                BlowLine::Down,
                vec!["block", "sidestep"],
            ),
            // Better the wrong answer than none.
            (vec![&duck], BlowLine::Down, vec!["duck"]),
            (vec![], BlowLine::Down, vec![]),
        ] {
            let answers: Vec<SkillClip> = answers.into_iter().cloned().collect();
            let mut drawn: Vec<String> = (0..20)
                .filter_map(|_| draw_answer(&mut world, &answers, line))
                .map(|clip| clip.clip)
                .collect();
            drawn.sort();
            drawn.dedup();
            assert_eq!(drawn, fitting, "{line:?}");
        }
    }

    #[test]
    fn interceptors_each_take_their_share_of_what_is_left() {
        let reduce = |share| BlowInterceptor::ReduceBlow { share };
        assert_eq!(intercept_blow(10.0, &[]), 10.0);
        assert_eq!(intercept_blow(10.0, &[reduce(0.5), reduce(0.5)]), 2.5);
        assert_eq!(intercept_blow(10.0, &[reduce(0.5), reduce(1.0)]), 0.0);
    }
}
