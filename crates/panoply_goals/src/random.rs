use bevy::prelude::*;
use rand::{rngs::SmallRng, RngExt, SeedableRng};

use crate::{
    goal::subgoals, package::node_label, Goal, GoalContext, GoalEval, GoalLane, GoalOutcome,
    SubgoalOf,
};

/// One child, picked at random by its `GoalWeight` and re-picked on restart (R51). A child that
/// fails or is skipped is put aside and another picked, in the same evaluation. Once none is left,
/// the Random is skipped if a child was, and fails if every child failed. With `no_repeat`, never
/// the child picked last, unless no other is left.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(RandomState, RandomLastPick, GoalEval = GoalEval::of::<Random>())]
pub struct Random {
    pub no_repeat: bool,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct RandomState {
    /// The child being pursued, by index.
    pub chosen: Option<usize>,
    /// The children that have failed since the Random started, by index.
    pub failed: Vec<usize>,
    /// The children that were skipped since the Random started, by index.
    pub skipped: Vec<usize>,
}

/// The child a Random picked last, by index, kept apart from its state so a restart keeps it.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct RandomLastPick(pub Option<usize>);

/// How likely its parent `Random` is to pick this child, relative to its siblings. A child without
/// one weighs 1.
#[derive(Component, Reflect, Debug, Clone, Copy)]
#[reflect(Component, Default)]
pub struct GoalWeight(pub f32);

impl Default for GoalWeight {
    /// The weight of a child without one.
    fn default() -> Self {
        Self(1.0)
    }
}

impl GoalWeight {
    fn valid(self) -> bool {
        self.0.is_finite() && self.0 > 0.0
    }
}

/// The generator goals draw from.
#[derive(Resource, Debug)]
pub struct GoalRng(pub SmallRng);

impl GoalRng {
    pub fn seeded(seed: u64) -> Self {
        Self(SmallRng::seed_from_u64(seed))
    }
}

impl Default for GoalRng {
    /// Seeded from the clock, so each run draws differently.
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos() as u64);
        Self::seeded(seed)
    }
}

/// The weight `node` is picked by; an invalid one, already reported, weighs 1.
fn weight(world: &World, node: Entity) -> f32 {
    world
        .get::<GoalWeight>(node)
        .copied()
        .filter(|weight| weight.valid())
        .map_or(1.0, |weight| weight.0)
}

/// Picks one of `candidates`, indices into `children`, by weight.
pub(crate) fn pick(world: &mut World, children: &[Entity], candidates: &[usize]) -> usize {
    let weights: Vec<f32> = candidates
        .iter()
        .map(|&index| weight(world, children[index]))
        .collect();
    let total: f32 = weights.iter().sum();
    let mut draw = world.resource_mut::<GoalRng>().0.random_range(0.0..total);
    for (&index, weight) in candidates.iter().zip(weights) {
        if draw < weight {
            return index;
        }
        draw -= weight;
    }
    // Rounding can leave the draw past the last weight.
    *candidates.last().unwrap()
}

impl Goal for Random {
    type State = RandomState;
    const LANE: GoalLane = GoalLane::Derived;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(no_repeat) = cx.world.get::<Random>(node).map(|random| random.no_repeat) else {
            return GoalOutcome::Failed;
        };
        let children = subgoals(cx.world, node);
        loop {
            let Some(state) = cx.world.get::<RandomState>(node).cloned() else {
                return GoalOutcome::Failed;
            };
            let index = match state.chosen {
                Some(index) => index,
                None => {
                    let mut candidates: Vec<usize> = (0..children.len())
                        .filter(|index| {
                            !state.failed.contains(index) && !state.skipped.contains(index)
                        })
                        .collect();
                    let last = cx.world.get::<RandomLastPick>(node).and_then(|last| last.0);
                    if let Some(last) = last.filter(|_| no_repeat && candidates.len() > 1) {
                        candidates.retain(|&index| index != last);
                    }
                    if candidates.is_empty() {
                        return if state.skipped.is_empty() {
                            GoalOutcome::Failed
                        } else {
                            GoalOutcome::Skipped
                        };
                    }
                    let index = pick(cx.world, &children, &candidates);
                    cx.world.entity_mut(node).insert((
                        RandomLastPick(Some(index)),
                        RandomState {
                            chosen: Some(index),
                            ..state
                        },
                    ));
                    index
                }
            };
            let outcome = cx.evaluate(children[index]);
            let put_aside = match outcome {
                GoalOutcome::Failed => "failed",
                GoalOutcome::Skipped => "was skipped",
                outcome => return outcome,
            };
            debug!(
                "Random {node} picks again: its goal {} {put_aside}",
                children[index]
            );
            if let Some(mut state) = cx.world.get_mut::<RandomState>(node) {
                state.chosen = None;
                match outcome {
                    GoalOutcome::Failed => state.failed.push(index),
                    _ => state.skipped.push(index),
                }
            }
        }
    }
}

/// What is wrong with the weights in the tree under `root`: one on a node whose parent is not a
/// `Random`, other than a voice tree's root, which its lane draws by; or one that is not a positive
/// number. Read once the root's lane is resolved.
pub(crate) fn weight_problems(world: &World, root: Entity) -> Vec<String> {
    let mut problems = Vec::new();
    let mut nodes = vec![root];
    while let Some(node) = nodes.pop() {
        nodes.extend(subgoals(world, node));
        let Some(&weight) = world.get::<GoalWeight>(node) else {
            continue;
        };
        if node == root {
            if world.get::<GoalLane>(root) != Some(&GoalLane::Voice) {
                problems.push(format!(
                    "Goal {} has a weight, but only a voice tree's root is drawn by one",
                    node_label(world, node)
                ));
            }
        } else if !world
            .get::<SubgoalOf>(node)
            .is_some_and(|parent| world.get::<Random>(parent.0).is_some())
        {
            problems.push(format!(
                "Goal {} has a weight, but its parent is not a Random",
                node_label(world, node)
            ));
        }
        if !weight.valid() {
            problems.push(format!(
                "Goal {} weighs {}, not a positive number; it weighs 1",
                node_label(world, node),
                weight.0
            ));
        }
    }
    problems
}
