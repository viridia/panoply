//! A first goal inspector (R55): an actor's trees as text, for the log and for test plans, which
//! read it through the BRP method `panoply.goal_trees`.

use std::fmt::Write;

use bevy::{
    prelude::*,
    remote::{error_codes, BrpError, BrpResult, RemoteMethodHandler, RemoteMethods},
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use panoply_saga::Reactions;

use crate::{
    goal::subgoals, GoalCooldown, GoalEval, GoalLane, GoalPackage, GoalPriority, GoalSource,
    GoalTimeout, GoalWeight, GoalWhen, Goals,
};

/// `actor`'s trees, a node a line, indented by depth: its goal and state, its node fields (a
/// `when` with its value, a voice tree's lane), and where its package writes it. Each root names
/// its package.
pub fn dump_trees(world: &World, actor: Entity) -> String {
    let mut out = String::new();
    for root in world
        .get::<Goals>(actor)
        .into_iter()
        .flat_map(|goals| goals.iter())
    {
        if let Some(package) = world.get::<GoalPackage>(root) {
            let _ = writeln!(out, "{}:", package.0);
        }
        dump_node(world, root, 1, &mut out);
    }
    out
}

fn dump_node(world: &World, node: Entity, depth: usize, out: &mut String) {
    let goal = world
        .get::<GoalEval>(node)
        .and_then(|eval| (eval.describe)(world, node))
        .unwrap_or_else(|| "(no goal)".to_string());
    let _ = write!(out, "{}{goal}", "  ".repeat(depth));
    if world.get::<GoalLane>(node) == Some(&GoalLane::Voice) {
        out.push_str(" lane Voice");
    }
    if let Some(priority) = world.get::<GoalPriority>(node) {
        let _ = write!(out, " priority {priority:?}");
    }
    if let Some(when) = world.get::<GoalWhen>(node) {
        let value = world
            .get_resource::<Reactions>()
            .and_then(|reactions| reactions.value(when.cell));
        let value = value.map_or("unknown".to_string(), |value| value.to_string());
        let _ = write!(out, " when {} ({value})", when.formula.source());
    }
    if let Some(weight) = world.get::<GoalWeight>(node) {
        let _ = write!(out, " weight {}", weight.0);
    }
    if let Some(timeout) = world.get::<GoalTimeout>(node) {
        let _ = write!(out, " timeout {} s", timeout.0);
    }
    if let Some(cooldown) = world.get::<GoalCooldown>(node) {
        let _ = write!(out, " cooldown {} s", cooldown.0);
    }
    if let Some(source) = world.get::<GoalSource>(node) {
        let _ = write!(out, " @ {source}");
    }
    out.push('\n');
    for child in subgoals(world, node) {
        dump_node(world, child, depth + 1, out);
    }
}

/// The method's name over BRP.
pub const METHOD: &str = "panoply.goal_trees";

/// The method's parameters: the actors whose names contain `name`, every actor without it.
#[derive(Deserialize, Default)]
struct Params {
    name: Option<String>,
}

/// Registers the method, when the game runs with BRP.
pub(crate) fn register(world: &mut World) {
    if !world.contains_resource::<RemoteMethods>() {
        return;
    }
    let method =
        RemoteMethodHandler::Instant(Box::new(IntoSystem::into_system(goal_trees))).register(world);
    world.resource_mut::<RemoteMethods>().insert(METHOD, method);
}

/// Each actor with goal trees, by its name, and the dump of its trees.
fn goal_trees(In(params): In<Option<Value>>, world: &World) -> BrpResult {
    let params: Params = match params {
        Some(params) => serde_json::from_value(params).map_err(|e| BrpError {
            code: error_codes::INVALID_PARAMS,
            message: e.to_string(),
            data: None,
        })?,
        None => Params::default(),
    };
    let mut actors = Map::new();
    if let Some(mut query) = world.try_query_filtered::<(Entity, Option<&Name>), With<Goals>>() {
        for (actor, name) in query.iter(world) {
            let name = name.map_or_else(|| actor.to_string(), |name| name.to_string());
            if params
                .name
                .as_ref()
                .is_none_or(|wanted| name.contains(wanted))
            {
                actors.insert(name, json!(dump_trees(world, actor)));
            }
        }
    }
    Ok(Value::Object(actors))
}
