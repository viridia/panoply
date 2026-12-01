//! TODO(PAN134d): trees are declared in SAGA. Until then, the trees of a few labelled instances
//! are written here, each spawned when its actor spawns.

use bevy::{ecs::system::EntityCommands, prelude::*};
use panoply_actors::{HomePrecinct, PlacedAs};
use panoply_precinct::PrecinctAsset;
use panoply_scenery::precinct::Precinct;

use crate::{
    Contingent, GoalOf, GoalTarget, LookAt, Pose, Random, Sequence, Subgoals, Travel, Wait,
};

/// A point to travel to.
fn point(x: f32, y: f32, z: f32) -> GoalTarget {
    GoalTarget::Point(Vec3::new(x, y, z))
}

/// Spawns the tree of the instance labelled `label`, if it has one.
fn spawn_tree<'a>(commands: &'a mut Commands, label: &str) -> Option<EntityCommands<'a>> {
    match label {
        // Round the corners of `playground.path.test`, posing at two, the second a pose at random.
        "playground.guard.test" => Some(commands.spawn_scene(bsn! {
            Sequence { looping: true }
            Subgoals [
                Travel { to: {point(5.5, 0.02, 6.5)} }
                --
                Travel { to: {point(10.5, 0.1, 6.5)} }
                --
                Pose { clip: "Dance1", hold: {Some(4.0)} }
                --
                Travel { to: {point(10.5, 0.1, 2.5)} }
                --
                Travel { to: {point(5.5, 0.1, 2.5)} }
                --
                Random { no_repeat: true }
                Subgoals [
                    Pose { clip: "Wave" }
                    --
                    Pose { clip: "Labor" }
                    --
                    Pose { clip: "StandPoint" }
                    --
                    Pose { clip: "StandGesture" }
                ]
            ]
        })),
        // Round the corners of `lab.path.square`, and at the one by `lab.path.signpost`, look at
        // the sign for a while.
        "lab.path.actor" => Some(commands.spawn_scene(bsn! {
            Sequence { looping: true }
            Subgoals [
                Travel { to: {point(1.75, 0.0, 217.75)} }
                --
                Travel { to: {point(1.75, 0.0, 207.75)} }
                --
                Travel { to: {point(11.75, 0.0, 207.5)} }
                --
                Contingent
                Subgoals [
                    Travel { to: {point(11.75, 0.0, 217.75)} }
                    --
                    LookAt { target: {point(13.66, 1.0, 216.05)} }
                    --
                    Wait { delay: 3.0 }
                ]
            ]
        })),
        _ => None,
    }
}

/// Gives a precinct's actor its tree, by its label in its precinct's asset.
pub(crate) fn spawn_instance_tree(
    add: On<Add<PlacedAs>>,
    mut commands: Commands,
    actors: Query<(&PlacedAs, &HomePrecinct)>,
    precincts: Query<&Precinct>,
    assets: Res<Assets<PrecinctAsset>>,
) {
    let Ok((placed, home)) = actors.get(add.entity) else {
        return;
    };
    let Some(label) = precincts
        .get(home.0)
        .ok()
        .and_then(|precinct| precinct.asset_in(&assets))
        .and_then(|asset| asset.label(placed.iid()))
    else {
        return;
    };
    if let Some(mut tree) = spawn_tree(&mut commands, label) {
        tree.insert(GoalOf(add.entity));
    }
}
