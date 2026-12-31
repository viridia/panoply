//! An actor's health: its base max, from its exemplar, which play never changes; the effective
//! max; and the current health, which `damage` lowers. At zero the actor is dead.

use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::{
    annotations::AspectIcon, InstanceKind, NativeAspect, ReflectAspect, SoundFile,
};
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};
use serde::{Deserialize, Serialize};

use crate::{
    applied_status::meet_blow, combat_debug::debug_damage, combat_log::log_combat, BlowSwing,
    CombatEvent, DamageTaken, LoggedActor,
};

/// An actor that can be hurt, and its base max health.
#[derive(Component, Debug, Reflect, Clone, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/heart.png"))]
#[serde(default)]
pub struct Health {
    /// The max health before modifiers.
    #[reflect(@DisplayName("Max"))]
    pub max: f32,
}

impl Default for Health {
    /// Enough for a few blows: an actor given health by a requirement, at its defaults, starts
    /// alive.
    fn default() -> Self {
        Self { max: 40.0 }
    }
}

impl NativeAspect for Health {
    type Config = (Self, HealthMax);
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Actor];

    fn attach_state(&self, entity: &mut EntityWorldMut) {
        entity.insert_if_new(HealthState { current: self.max });
    }

    /// The current health.
    fn has_state(&self) -> bool {
        true
    }
}

impl From<Health> for (Health, HealthMax) {
    /// The effective max is the base until X53's modifiers make it a cell over it.
    fn from(health: Health) -> Self {
        let max = HealthMax { value: health.max };
        (health, max)
    }
}

/// An actor's effective max health, apart from [`HealthState`] so that a change to one is not a
/// change to the other.
#[derive(Component, Debug, Reflect, Clone, Default)]
#[reflect(Component, Default)]
pub struct HealthMax {
    pub value: f32,
}

/// An actor's current health, kept apart from [`Health`] so that reapplying aspects leaves it as
/// it was. Play state, which a save holds.
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Component, Default, Serialize, Deserialize)]
pub struct HealthState {
    /// Zero when dead.
    pub current: f32,
}

impl HealthState {
    pub fn dead(&self) -> bool {
        self.current <= 0.0
    }
}

/// Adds `damage(target, amount)` to the host, for effects to call.
pub(crate) fn add_damage_command(host: &mut HostState) {
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    host.add_command(
        "damage",
        damage,
        vec![
            param("target", ExprType::Entity),
            param("amount", ExprType::F32),
        ],
    );
}

/// `damage(target, amount)`, an effect's host command.
fn damage(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let target: Entity = ctx.arg()?;
    let amount: f32 = ctx.arg()?;
    ctx.queue(Damage {
        target,
        amount,
        cause: DamageCause::Script,
    })
}

/// Lowers the target's current health by `amount`, to no less than zero. A target without health
/// is logged. A blow first meets the statuses on its target, which may take some or all of it off
/// (D204). If any health is lost, [`DamageTaken`] is triggered on the target.
#[derive(Debug, Clone)]
pub struct Damage {
    pub target: Entity,
    pub amount: f32,
    pub cause: DamageCause,
}

/// Where damage comes from, which decides what can lessen it.
#[derive(Debug, Clone, PartialEq)]
pub enum DamageCause {
    /// A blow struck by an actor.
    Blow {
        striker: Entity,
        swing: BlowSwing,
        /// The skill's [`strike_sound`](crate::CombatSkill::strike_sound).
        skill_sound: SoundFile,
    },
    /// A script's effect. Nothing lessens it.
    Script,
}

impl Command for Damage {
    type Out = ();

    fn apply(self, world: &mut World) {
        let (amount, softened) = match self.cause {
            DamageCause::Blow { striker, swing, .. } => {
                meet_blow(world, striker, self.target, self.amount, swing)
            }
            DamageCause::Script => (self.amount, Vec::new()),
        };
        let amount = debug_damage(world, self.target, &self.cause, amount);
        let Some(mut health) = world
            .get_entity_mut(self.target)
            .ok()
            .and_then(|entity| entity.into_mut::<HealthState>())
        else {
            error!("damage: {} has no health", self.target);
            return;
        };
        let was_dead = health.dead();
        let before = health.current;
        health.current = (before - amount).max(0.0);
        let health_left = health.current;
        let died = health.dead() && !was_dead;
        let taken = DamageTaken {
            entity: self.target,
            health_lost: before - health_left,
            cause: self.cause.clone(),
            softened: softened.iter().any(|by| by.took > 0.0),
            died,
        };

        log_combat(world, |world| CombatEvent::HealthLost {
            striker: match self.cause {
                DamageCause::Blow { striker, .. } => Some(LoggedActor::new(world, striker)),
                DamageCause::Script => None,
            },
            target: LoggedActor::new(world, self.target),
            amount: self.amount,
            softened,
            health_left,
        });
        if died {
            log_combat(world, |world| CombatEvent::ActorDied {
                actor: LoggedActor::new(world, self.target),
            });
        }
        if taken.health_lost > 0.0 {
            world.trigger(taken);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use futures_lite::future::block_on;
    use panoply_exemplar::{add_interaction_fields, annotations::add_editor_attributes};
    use panoply_saga::{compile_module, format_error, NoImports};
    use panoply_scenery::{DoorState, LockState};

    use super::*;

    /// A host with the interaction type, the editor's attributes, and the components and
    /// commands scripts use here and in scenery.
    fn host() -> HostState {
        let mut host = HostState::new();
        add_interaction_fields(&mut host);
        add_editor_attributes(&mut host);
        host.add_component::<LockState>("lock");
        host.add_writable_component::<DoorState>("door");
        host.add_component::<HealthState>("health");
        host.add_component::<HealthMax>("health_max");
        add_damage_command(&mut host);
        crate::player_skills::add_strike_command(&mut host);
        crate::target::add_target_commands(&mut host);
        crate::threat::add_threat_commands(&mut host);
        crate::container_screen::add_show_contents(&mut host);
        crate::add_talk(&mut host);
        panoply_scenery::add_read_command(&mut host);
        host
    }

    fn scripts() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scripts")
    }

    /// Every module in `assets/scripts/` compiles.
    #[test]
    fn every_script_compiles() {
        let host = host();
        let mut failures = Vec::new();
        let mut count = 0;
        for entry in std::fs::read_dir(scripts()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "saga") {
                continue;
            }
            count += 1;
            let name = format!("scripts/{}", path.file_name().unwrap().to_string_lossy());
            let src = std::fs::read_to_string(&path).unwrap();
            if let Err(err) = block_on(compile_module(&name, &src, &host, &mut NoImports)) {
                failures.push(format_error(&name, &src, &err));
            }
        }
        assert!(count > 0, "no modules under {}", scripts().display());
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// `combatant.saga` first offers Target, which makes the actor the player's target and offers
    /// nothing more; then Attack, while it is the target and alive, each blow lowering its health,
    /// to zero and no further.
    #[test]
    fn a_combatant_is_targeted_then_attacked_until_dead() {
        let host = host();
        let src = std::fs::read_to_string(scripts().join("combatant.saga")).unwrap();
        let module = block_on(compile_module(
            "scripts/combatant.saga",
            &src,
            &host,
            &mut NoImports,
        ))
        .unwrap();
        let fields = |index: usize| {
            let interaction = &module.aspects()[0].interactions[index];
            (
                interaction.field("when").unwrap(),
                interaction.field("perform").unwrap(),
            )
        };
        let ((target_when, target), (attack_when, attack)) = (fields(0), fields(1));

        let mut world = World::new();
        world.init_resource::<crate::PlayerTarget>();
        world.init_resource::<crate::CombatClock>();
        world.init_resource::<crate::PlayerSkills>();
        world.init_resource::<crate::ActiveCombatRules>();
        world.insert_resource(crate::SkillBook::shipped());
        world.spawn(crate::PlayerActor);
        let actor = world.spawn(HealthState { current: 24.0 }).id();
        let offered = |world: &World, when| module.run_formula::<bool>(world, &host, actor, when);
        assert!(offered(&world, target_when).unwrap());
        assert!(!offered(&world, attack_when).unwrap());
        module
            .run_effect(&world, &host, actor, target)
            .unwrap()
            .apply(&mut world);
        assert_eq!(world.resource::<crate::PlayerTarget>().0, Some(actor));
        assert!(!offered(&world, target_when).unwrap());

        let mut healths = Vec::new();
        while offered(&world, attack_when).unwrap() {
            module
                .run_effect(&world, &host, actor, attack)
                .unwrap()
                .apply(&mut world);
            healths.push(world.get::<HealthState>(actor).unwrap().current);
            // The blow plays out, and one struck meanwhile does not land.
            assert!(world.resource::<crate::CombatClock>().acting());
            let effect = module.run_effect(&world, &host, actor, attack).unwrap();
            effect.apply(&mut world);
            assert_eq!(
                world.get::<HealthState>(actor).unwrap().current,
                *healths.last().unwrap()
            );
            world.insert_resource(crate::CombatClock::default());
        }
        assert_eq!(healths, [14.0, 4.0, 0.0]);
        assert!(world.get::<crate::PlayerThreat>(actor).is_some());
        assert!(world.get::<HealthState>(actor).unwrap().dead());
    }

    /// A target with no health is logged and left alone.
    #[test]
    fn damage_to_what_has_no_health_does_nothing() {
        let mut world = World::new();
        let rock = world.spawn_empty().id();
        Damage {
            target: rock,
            amount: 5.0,
            cause: DamageCause::Blow {
                striker: rock,
                swing: BlowSwing::default(),
                skill_sound: SoundFile::default(),
            },
        }
        .apply(&mut world);
        assert!(world.get::<HealthState>(rock).is_none());
    }
}
