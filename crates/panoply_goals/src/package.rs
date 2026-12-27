//! Behavior packages ([behavior.md](../../../docs/behavior.md), Format): the goal trees a
//! scripted aspect declares, spawned on the actor it attaches to and despawned as it detaches.

use std::sync::Arc;

use bevy::{prelude::*, reflect::ReflectMut};
use panoply_exemplar::{PackageAttached, PackageDetached};
use panoply_saga::{
    scripted::GoalNodeDecl, scripted::SourceLine, set_goal_formula, Formula, HostState, Reactions,
    ScriptModule,
};

use crate::{
    goal::exit_tree, Approach, BodyAction, Contingent, Equip, FaceToward, GoalCooldown, GoalLane,
    GoalOf, GoalPriority, GoalTimeout, GoalWeight, GoalWhen, Goals, LookAt, Maneuver, Park, Patrol,
    Pose, Random, Repeat, Sequence, SubgoalOf, Travel, Unequip, Wait, Wander,
};

/// Registers the goal types, which a package's trees name, and their priorities on `host`.
pub fn add_goals(host: &mut HostState) {
    host.add_goal::<Approach>("Approach");
    host.add_goal::<Contingent>("Contingent");
    host.add_goal::<Equip>("Equip");
    host.add_goal::<FaceToward>("FaceToward");
    host.add_goal::<LookAt>("LookAt");
    host.add_goal::<Maneuver>("Maneuver");
    host.add_goal::<Park>("Park");
    host.add_goal::<Patrol>("Patrol");
    host.add_goal::<Pose>("Pose");
    host.add_weighted_goal::<Random>("Random");
    host.add_goal::<Repeat>("Repeat");
    host.add_goal::<Sequence>("Sequence");
    host.add_goal::<Travel>("Travel");
    host.add_goal::<Unequip>("Unequip");
    host.add_goal::<Wait>("Wait");
    host.add_goal::<Wander>("Wander");
    host.set_goal_priority::<GoalPriority>();
    host.set_goal_lane::<GoalLane>();
}

/// The package a tree's root was spawned for, by its aspect key.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct GoalPackage(pub String);

/// Where a node of a package's tree is written, and the uses of tasks it was expanded through,
/// outermost first.
#[derive(Component, Reflect, Debug, Clone)]
#[reflect(Component)]
pub struct GoalSource {
    pub at: SourceLine,
    pub via: Vec<SourceLine>,
}

/// `behaviors/playground.saga:14:13`, then each use it was expanded through:
/// `, via 30:9, 7:13`.
impl std::fmt::Display for GoalSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.at)?;
        for (index, used) in self.via.iter().enumerate() {
            let lead = if index == 0 { ", via" } else { "," };
            if used.path == self.at.path {
                write!(f, "{lead} {}:{}", used.line, used.column)?;
            } else {
                write!(f, "{lead} {used}")?;
            }
        }
        Ok(())
    }
}

/// `node` for a message: the entity, and where its package writes it, if it has one.
pub(crate) fn node_label(world: &World, node: Entity) -> String {
    match world.get::<GoalSource>(node) {
        Some(source) => format!("{node} ({source})"),
        None => node.to_string(),
    }
}

/// Spawns a package's trees on its actor, replacing those it had.
pub(crate) fn attach_package(attached: On<PackageAttached>, mut commands: Commands) {
    let actor = attached.entity;
    let package = attached.package.clone();
    commands.queue(move |world: &mut World| {
        if world.get_entity(actor).is_err() {
            return;
        }
        despawn_package(world, actor, &package.key);
        if package.goals.is_empty() {
            return;
        }
        let Some(module) = package.module() else {
            error!(
                "Package {} has no module, so its trees do not spawn",
                package.key
            );
            return;
        };
        for root in &package.goals {
            let root = spawn_node(world, root, actor, &module);
            // Rooted last, so the tree is whole when its first evaluation comes.
            world
                .entity_mut(root)
                .insert((GoalPackage(package.key.to_string()), GoalOf(actor)));
        }
    });
}

/// Despawns a detached package's trees.
pub(crate) fn detach_package(detached: On<PackageDetached>, mut commands: Commands) {
    let actor = detached.entity;
    let key = detached.key.clone();
    commands.queue(move |world: &mut World| despawn_package(world, actor, &key));
}

/// Despawns the trees `actor` has from the package `key`, stopping the body action they may have
/// asked for and exiting their scoped goals.
fn despawn_package(world: &mut World, actor: Entity, key: &str) {
    let roots: Vec<Entity> = world
        .get::<Goals>(actor)
        .map(|goals| goals.iter().collect())
        .unwrap_or_default();
    let mut body_despawned = false;
    for root in roots {
        if world.get::<GoalPackage>(root).is_some_and(|p| p.0 == key) {
            body_despawned |= world.get::<GoalLane>(root) != Some(&GoalLane::Voice);
            exit_tree(world, root);
            world.despawn(root);
        }
    }
    if body_despawned {
        if let Ok(mut actor) = world.get_entity_mut(actor) {
            BodyAction::stop(&mut actor);
        }
    }
}

/// Spawns `node` and its descendants, a tree of `actor`'s, its goal set as its declaration has it
/// and its formulas run as functions of `module`, its package's.
pub(crate) fn spawn_node(
    world: &mut World,
    node: &GoalNodeDecl,
    actor: Entity,
    module: &Arc<ScriptModule>,
) -> Entity {
    let when = node.when.as_ref().map(|when| {
        let formula = Formula::<bool>::in_module(module.clone(), when.index, when.source.as_str());
        let cell = world
            .get_resource_or_init::<Reactions>()
            .add(actor, formula.clone());
        GoalWhen { formula, cell }
    });
    let mut entity = world.spawn(GoalSource {
        at: node.source.clone(),
        via: node.via.clone(),
    });
    match goal_value(node, module) {
        Some(value) => (node.goal.insert)(&mut entity, value.as_partial_reflect()),
        None => error!(
            "Goal {} at {} has a formula field it cannot set",
            node.goal.name, node.source
        ),
    }
    if let Some(when) = when {
        entity.insert(when);
    }
    if let Some(priority) = &node.priority {
        match GoalPriority::from_reflect(priority.as_ref()) {
            Some(priority) => {
                entity.insert(priority);
            }
            None => error!("{priority:?} at {} is no priority", node.source),
        }
    }
    if let Some(lane) = &node.lane {
        match GoalLane::from_reflect(lane.as_ref()) {
            Some(lane) => {
                entity.insert(lane);
            }
            None => error!("{lane:?} at {} is no lane", node.source),
        }
    }
    if let Some(weight) = node.weight {
        entity.insert(GoalWeight(weight));
    }
    if let Some(timeout) = node.timeout {
        entity.insert(GoalTimeout(timeout));
    }
    if let Some(cooldown) = node.cooldown {
        entity.insert(GoalCooldown(cooldown));
    }
    let parent = entity.id();
    for child in &node.children {
        let child = spawn_node(world, child, actor, module);
        world.entity_mut(child).insert(SubgoalOf(parent));
    }
    parent
}

/// `node`'s goal, its formula fields set to functions of `module`. `None` if one cannot be set.
fn goal_value(node: &GoalNodeDecl, module: &Arc<ScriptModule>) -> Option<Box<dyn Reflect>> {
    let mut value = node.value.reflect_clone().ok()?;
    for (field, formula) in &node.formulas {
        let ReflectMut::Struct(goal) = value.reflect_mut() else {
            return None;
        };
        let slot = goal.field_mut(field)?;
        if !set_goal_formula(slot, module, formula.index, &formula.source) {
            return None;
        }
    }
    Some(value)
}
