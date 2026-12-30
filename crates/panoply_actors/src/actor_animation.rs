use bevy::{
    animation::{ActiveAnimation, AnimatedBy, AnimationTargetId, RepeatAnimation},
    gltf::Gltf,
    platform::collections::HashMap,
    prelude::*,
    world_serialization::WorldInstanceReady,
};
use std::time::Duration;

use super::ActorBody;
use crate::{
    actor_control::angle_between,
    flinch::FlinchBones,
    hit_reaction::{draw_hit_clip, shown_dead, HitClipRng},
    ActionFinished, ActorIntent, ActorMotion, ActorParking, HealthState, HitReaction, UnseenBlows,
};

/// Gaits by ground speed, in m/s (R18): walk up to `MAX_WALK_SPEED`, fast walk up to
/// `MAX_WALK_FAST_SPEED`, run above it. At exactly 3.5, the player's jog, a humanoid fast walks.
const MAX_WALK_SPEED: f32 = 2.0;
const MAX_WALK_FAST_SPEED: f32 = 3.5;

/// Slower than this along its facing, an actor stands.
const STAND_SPEED: f32 = 0.1;

/// Standing and turning faster than this, in radians per second, an actor plays its turn.
const TURN_SPEED: f32 = 0.25;

/// The turn rate, in radians per second, the turn clip's steps match at its own speed. A slower
/// turn plays it slower, but by the square root of the ratio, not the ratio: a leg swings near its
/// natural frequency, so a slow turn takes shorter steps more than slower ones.
const TURN_NOMINAL: f32 = 5.0;

/// The slowest the turn clip plays, so a slow turn still reads as steps, not slow motion.
const TURN_MIN_PLAY: f32 = 0.6;

/// Pushed faster than this, in m/s, an actor asked for no speed of its own stumbles (R28).
const STUMBLE_SPEED: f32 = 0.3;

/// The ground speed, in m/s, `WalkRight` steps in time with at its own speed: 0.56 m in 0.67 s.
const SIDESTEP_NOMINAL: f32 = 0.84;

/// The slowest and fastest a sidestep's clip plays. The fastest sidesteps slip a little, rather than
/// patter.
const SIDESTEP_PLAY: std::ops::RangeInclusive<f32> = 0.6..=2.0;

/// How long a landing holds its first frame, the deepest crouch, before it plays out the rise.
/// The crossfade from falling (0.1 s) blends away the start of the clip, so without a hold the
/// actor never reaches the bottom of the crouch.
const LANDING_HOLD: f32 = 0.1;

/// The rate the landing's rise plays at after the hold.
const LANDING_RISE_SPEED: f32 = 1.5;

/// What an actor's skeleton is playing (R33). A gait is a state of its own, so a plan reads which
/// one plays here.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[reflect(Component)]
pub enum ActorAnimationState {
    Stand,
    CombatStance,
    Turn,
    /// Pushed aside by another actor (R28).
    Stumble,
    /// Stepping across the way it faces, to either side.
    Sidestep,
    /// `Turn` and `Sidestep` for an actor whose idle is its combat stance, so that a species whose
    /// stance is far from its steps, as a reared snake's is, can keep it up.
    CombatTurn,
    CombatSidestep,
    /// Unable to advance (R22).
    Blocked,
    /// Playing the clip its `PlayClip` names.
    Pose,
    /// Parked in a fixture, or on its way in or out: playing the clip of its `ActorParking`'s step.
    Parked,
    /// Reacting to a blow, with the clip drawn for its `HitReaction`.
    Hit,
    Walk,
    WalkFast,
    Run,
    Falling,
    Landing,
    /// Its health reached zero: it falls, once, and holds its last frame (R35).
    Dying,
    /// Dead, once dying has played, held.
    Dead,
}

/// The state an actor plays when it has nothing else to do, chosen by its aspects (R38): combat
/// stance while in combat, for example. Without one, an actor stands.
#[derive(Component, Reflect, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
pub enum ActorIdle {
    #[default]
    Stand,
    CombatStance,
}

impl From<ActorIdle> for ActorAnimationState {
    fn from(idle: ActorIdle) -> Self {
        match idle {
            ActorIdle::Stand => Self::Stand,
            ActorIdle::CombatStance => Self::CombatStance,
        }
    }
}

/// How a state plays (R33, R34, R35): the first clip in `clips` the species has, faded in over
/// `fade`, looping or once. Fallback chains follow faery's `animation.ts`.
struct StateClips {
    clips: &'static [&'static str],
    fade: Duration,
    once: bool,
}

const fn looping(clips: &'static [&'static str], fade_ms: u64) -> StateClips {
    StateClips {
        clips,
        fade: Duration::from_millis(fade_ms),
        once: false,
    }
}

impl ActorAnimationState {
    const ALL: [Self; 15] = [
        Self::Stand,
        Self::CombatStance,
        Self::Turn,
        Self::Stumble,
        Self::Sidestep,
        Self::CombatTurn,
        Self::CombatSidestep,
        Self::Blocked,
        Self::Walk,
        Self::WalkFast,
        Self::Run,
        Self::Falling,
        Self::Landing,
        Self::Dying,
        Self::Dead,
    ];

    fn clips(self) -> StateClips {
        match self {
            Self::Stand => looping(&["Stand"], 300),
            Self::CombatStance => looping(&["CombatStance", "Stand"], 300),
            Self::Turn => looping(&["Turn", "Stand"], 100),
            Self::Stumble => looping(&["Stumble", "Turn", "Stand"], 100),
            // To the right, and played backward to the left. A stumble steps on the spot.
            Self::Sidestep => looping(&["WalkRight", "Stumble", "Turn", "Stand"], 200),
            // Optional: without its own, a species in combat turns and sidesteps as out of it.
            Self::CombatTurn => looping(&["CombatTurn", "Turn", "Stand"], 100),
            Self::CombatSidestep => looping(
                &["CombatSidestep", "WalkRight", "Stumble", "Turn", "Stand"],
                200,
            ),
            // As faery's: no clip of its own.
            Self::Blocked => looping(&["Stand"], 300),
            // Its clip and fade are its `PlayClip`'s, once or held, so it is not in `ALL`.
            Self::Pose => looping(&[], 0),
            // Its clip and fade are its step's, so it is not in `ALL` either.
            Self::Parked => looping(&[], 0),
            // Its clip is drawn, so it is not in `ALL` either. The clips are short, and a longer
            // fade would blend away the blow.
            Self::Hit => StateClips {
                clips: &[],
                fade: Duration::from_millis(60),
                once: true,
            },
            // Gaits fall back to each other, by speed, in `ActorClips::gait`.
            Self::Walk => looping(&["Walk"], 300),
            Self::WalkFast => looping(&["WalkFast"], 300),
            Self::Run => looping(&["Run"], 300),
            Self::Falling => looping(&["Fall", "Stand"], 500),
            // Optional: a species with no landing clip goes straight from falling to idle (R25).
            Self::Landing => StateClips {
                clips: &["Land"],
                fade: Duration::from_millis(100),
                once: true,
            },
            // Once, held on the last frame: a clip played once stops there.
            Self::Dying => StateClips {
                clips: &["Dying", "Dead", "Fall"],
                fade: Duration::from_millis(200),
                once: true,
            },
            Self::Dead => StateClips {
                clips: &["Dead", "Fall"],
                fade: Duration::from_millis(300),
                once: true,
            },
        }
    }

    /// The state in place of this one for an actor whose idle is its combat stance.
    fn in_combat(self) -> Self {
        match self {
            Self::Turn => Self::CombatTurn,
            Self::Sidestep => Self::CombatSidestep,
            other => other,
        }
    }

    /// The ground speed a gait's clip was animated for, so its playback rate is the actor's speed
    /// over this, and feet do not slide (R18).
    fn nominal_speed(self) -> Option<f32> {
        match self {
            Self::Walk => Some(1.5),
            Self::WalkFast => Some(3.0),
            Self::Run => Some(5.0),
            _ => None,
        }
    }
}

/// Where a body's skeleton is and where its clips come from, from the `Armature` and `ClipNames`
/// aspects.
#[derive(Debug)]
pub struct ArmatureSource {
    /// Name of the skeleton's root node in the body scene; `None` until the body's file has
    /// loaded and named it, or if it could not.
    pub node: Option<String>,
    /// The glTF holding the species' clips, often a file shared by several species.
    pub clips: Handle<Gltf>,
    /// The species' names for clips, where they differ from the engine's.
    pub clip_names: HashMap<String, String>,
}

/// The root of an actor's skeleton, which holds its `AnimationPlayer`.
#[derive(Debug, Component)]
pub struct ActorArmature {
    /// The actor whose movement the skeleton follows.
    actor: Entity,
    clips: Handle<Gltf>,
    clip_names: HashMap<String, String>,
}

impl ActorArmature {
    /// The actor whose movement the skeleton follows.
    pub(crate) fn actor(&self) -> Entity {
        self.actor
    }

    /// One of `actor`'s with no clips.
    #[cfg(test)]
    pub(crate) fn of(actor: Entity) -> Self {
        Self {
            actor,
            clips: Handle::default(),
            clip_names: HashMap::default(),
        }
    }
}

/// The nodes of a skeleton's animation graph, one per clip the actor has played or can play, by
/// the clips file's name for it, and the clip each state the species can play resolves to. Every
/// clip hangs from the graph's root, and `AnimationTransitions` crossfades by their weights.
#[derive(Debug, Component)]
pub(crate) struct ActorClips {
    states: HashMap<ActorAnimationState, StateClip>,
    clips: HashMap<String, StateClip>,
    /// The hit clip it last played, by the engine's name, so that the next is another.
    last_hit: Option<&'static str>,
}

/// How long an actor plays a gesture as it opens or shuts something, in seconds: the reach's arm
/// raised, cut short of its clip so that the idle is back before what it opened comes to rest.
pub(crate) const GESTURE_HOLD: f32 = 1.0;

/// Play the clip named `clip` (the engine's name, which `ClipNames` maps to the species'), once,
/// or looped for `hold` seconds. Removed when it ends, which triggers `ActionFinished`, or when
/// something pre-empts it, which does not (R45). A species without the clip stands instead, for
/// as long.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct PlayClip {
    pub clip: String,
    /// Of the clip's own.
    #[reflect(default = "own_speed")]
    pub speed: f32,
    /// How long it takes to fade in, in seconds.
    #[reflect(default = "usual_fade")]
    pub fade: f32,
    #[reflect(default)]
    pub hold: Option<f32>,
    /// What is left to wait before it starts, in seconds, the actor meanwhile as if without it.
    #[reflect(default)]
    pub delay: f32,
    /// How long after it starts a hit clip may end it, in seconds: a swing, once its blow has
    /// connected. A hit that comes sooner is only a flinch. Without one, a hit clip plays at any
    /// time, and this starts again after it.
    #[reflect(default)]
    pub hit_ends_after: Option<f32>,
}

fn own_speed() -> f32 {
    1.0
}

fn usual_fade() -> f32 {
    0.3
}

impl Default for PlayClip {
    fn default() -> Self {
        Self {
            clip: String::new(),
            speed: own_speed(),
            fade: usual_fade(),
            hold: None,
            delay: 0.0,
            hit_ends_after: None,
        }
    }
}

impl PlayClip {
    /// Whether a hit clip may take over from it, once it has played for `elapsed` seconds.
    fn gives_way_to_hit(&self, elapsed: f32) -> bool {
        self.hit_ends_after.is_none_or(|after| elapsed >= after)
    }
}

#[derive(Debug, Clone)]
struct StateClip {
    node: BlendNodeIndex,
    clip: Handle<AnimationClip>,
}

impl ActorClips {
    fn get(&self, state: ActorAnimationState) -> Option<&StateClip> {
        self.states.get(&state)
    }

    /// The clip the engine calls `name`, through the species' `clip_names`, added to the graph
    /// the first time it is asked for; `None` if the clips file lacks it.
    fn pose(
        &mut self,
        armature: &ActorArmature,
        name: &str,
        gltfs: &Assets<Gltf>,
        graphs: &mut Assets<BlendGraph>,
        graph: &BlendGraphHandle,
    ) -> Option<StateClip> {
        let name = armature.clip_names.get(name).map_or(name, String::as_str);
        if let Some(found) = self.clips.get(name) {
            return Some(found.clone());
        }
        let clip = gltfs
            .get(&armature.clips)?
            .named_animations
            .get(name)?
            .clone();
        let mut graph = graphs.get_mut(&graph.0)?;
        let root = graph.root;
        let added = StateClip {
            node: graph.add_clip(clip.clone(), 1.0, root),
            clip,
        };
        self.clips.insert(name.to_owned(), added.clone());
        Some(added)
    }

    /// The gait for a ground speed, falling back to whichever gait clips the species has, as
    /// faery did; `None` to stand.
    fn gait(&self, speed: f32) -> Option<ActorAnimationState> {
        use ActorAnimationState::{Run, Walk, WalkFast};
        let speed = speed.abs();
        if speed < STAND_SPEED {
            return None;
        }
        let has = |state| self.states.contains_key(&state);
        if (speed > MAX_WALK_FAST_SPEED || (!has(Walk) && !has(WalkFast))) && has(Run) {
            return Some(Run);
        }
        if (speed > MAX_WALK_SPEED || !has(Walk)) && has(WalkFast) {
            return Some(WalkFast);
        }
        [Walk, WalkFast, Run].into_iter().find(|state| has(*state))
    }
}

/// Binds a body's skeleton to an `AnimationPlayer` once its scene has spawned. A body file with
/// no clips of its own gets no animation targets from Bevy's loader, so they are added here:
/// each bone's `AnimationTargetId` is its path of names from the skeleton's root, as the loader
/// computes it for the clips' file, so clips bind to any skeleton with the same bone names (D28).
pub fn bind_actor_skeleton(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    bodies: Query<(&ActorBody, &ChildOf)>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    let Ok((body, actor)) = bodies.get(ready.entity) else {
        return;
    };
    let Some(armature) = &body.armature else {
        return;
    };
    let Some(node) = &armature.node else {
        return;
    };
    let Some(root) = children
        .iter_descendants(ready.entity)
        .find(|entity| names.get(*entity).is_ok_and(|name| name.as_str() == node))
    else {
        error!("Actor skeleton [{node}] not found in its body");
        return;
    };
    let mut path = vec![names.get(root).unwrap().clone()];
    bind_targets(&mut commands, root, root, &mut path, &children, &names);
    commands.entity(root).insert((
        AnimationPlayer::default(),
        ActorArmature {
            actor: actor.parent(),
            clips: armature.clips.clone(),
            clip_names: armature.clip_names.clone(),
        },
    ));
    let bones = children
        .iter_descendants(root)
        .filter_map(|bone| Some((bone, names.get(bone).ok()?)));
    if let Some(torso) = FlinchBones::find(bones) {
        commands.entity(root).insert(torso);
    }
}

fn bind_targets(
    commands: &mut Commands,
    player: Entity,
    entity: Entity,
    path: &mut Vec<Name>,
    children: &Query<&Children>,
    names: &Query<&Name>,
) {
    commands.entity(entity).insert((
        AnimationTargetId::from_names(path.iter()),
        AnimatedBy(player),
    ));
    for child in children.get(entity).into_iter().flatten() {
        if let Ok(name) = names.get(*child) {
            path.push(name.clone());
            bind_targets(commands, player, *child, path, children, names);
            path.pop();
        }
    }
}

/// Builds each skeleton's animation graph from the species' clips, once their file has loaded,
/// and starts it standing. States share a node where their chains reach the same clip.
pub(crate) fn build_actor_graph(
    mut commands: Commands,
    mut query: Query<(Entity, &ActorArmature, &mut AnimationPlayer), Without<ActorClips>>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<BlendGraph>>,
) {
    for (entity, armature, mut player) in query.iter_mut() {
        let Some(gltf) = gltfs.get(&armature.clips) else {
            continue;
        };
        // R41.
        let report = |missing: &str| {
            let mut clips: Vec<_> = gltf.named_animations.keys().collect();
            clips.sort();
            error!("Actor clip [{missing}] not found; clips: {clips:?}");
        };
        let mut renamed: Vec<_> = armature.clip_names.values().collect();
        renamed.sort();
        for name in renamed {
            if !gltf.named_animations.contains_key(name.as_str()) {
                report(name);
            }
        }
        let clip = |name: &str| {
            let name = armature.clip_names.get(name).map_or(name, String::as_str);
            Some((name.to_owned(), gltf.named_animations.get(name)?.clone()))
        };
        // Only the states' clips: Bevy visits every node of the graph for each bone it animates,
        // so a pose's clip joins when a `PlayClip` first names it (`ActorClips::pose`).
        let mut graph = BlendGraph::new();
        let root = graph.root;
        let mut clips = HashMap::<String, StateClip>::new();
        let mut states = HashMap::new();
        for state in ActorAnimationState::ALL {
            let Some((name, clip)) = state.clips().clips.iter().find_map(|name| clip(name)) else {
                continue;
            };
            let state_clip = clips.entry(name).or_insert_with(|| StateClip {
                node: graph.add_clip(clip.clone(), 1.0, root),
                clip,
            });
            states.insert(state, state_clip.clone());
        }
        let Some(stand) = states
            .get(&ActorAnimationState::Stand)
            .map(|stand| stand.node)
        else {
            report("Stand");
            commands.entity(entity).remove::<ActorArmature>();
            continue;
        };
        let mut transitions = AnimationTransitions::new();
        transitions
            .play(&mut player, stand, Duration::ZERO)
            .repeat();
        commands.entity(entity).insert((
            ActorClips {
                states,
                clips,
                last_hit: None,
            },
            ActorAnimationState::Stand,
            transitions,
            BlendGraphHandle(graphs.add(graph)),
        ));
    }
}

/// The way to the right of an actor facing `facing`, seen from above, as `Vec3::xz`.
fn right_of(facing: f32) -> Vec2 {
    Vec2::new(-facing.cos(), facing.sin())
}

/// Plays `node`, fading out what played before it over `fade`. Bevy weighs crossfades in
/// `PreUpdate`, so what starts in `Update` is drawn once before it is weighed: a clip fading in
/// starts at no weight, since at its own full weight the actor would snap half way to its pose for
/// a frame.
fn crossfade<'p>(
    transitions: &mut AnimationTransitions,
    player: &'p mut AnimationPlayer,
    node: BlendNodeIndex,
    fade: Duration,
) -> &'p mut ActiveAnimation {
    let fades_in = !player.is_playing_animation(node)
        && transitions
            .get_main_animation()
            .is_some_and(|main| player.is_playing_animation(main));
    let active = transitions.play(player, node, fade);
    if fades_in {
        active.set_weight(0.0);
    }
    active
}

/// Plays each actor's state: falling while it falls (R25), then landing once on touchdown when
/// the species has a landing clip, then its stumble while another actor pushes it and it is asked
/// for no speed of its own, its blocked state while it cannot advance (R22), then its sidestep or
/// gait, its reaction to a blow, its pose while it has a `PlayClip`, its turn or its idle. A reaction gives
/// way to a new `PlayClip`, and to every state before it here, which leave the flinch to show the
/// blow; it ends one that has outlasted its `hit_ends_after`. The gait follows its speed along its
/// facing over the last fixed tick, so backing up plays the clip backward; a new gait crossfades
/// in at the old one's phase of the stride (R19), and any other state starts its clip from the
/// beginning, as does a new `PlayClip`, even of the clip already playing, unless the clip loops
/// and is still fading out, when it carries on where it was. A pose ends when its
/// clip has played once, or for its `hold`; one interrupted starts again when it resumes. A living
/// actor that is parked plays its pose if it has one, or its parking step's clip, and none of the
/// rest.
pub(crate) fn animate_actor_state(
    mut commands: Commands,
    mut armatures: Query<(
        &ActorArmature,
        &mut ActorClips,
        &BlendGraphHandle,
        &mut ActorAnimationState,
        &mut AnimationPlayer,
        &mut AnimationTransitions,
    )>,
    mut actors: Query<(
        &ActorMotion,
        Option<&ActorIntent>,
        Option<&ActorIdle>,
        Option<&HealthState>,
        Option<&UnseenBlows>,
        Option<&mut PlayClip>,
        Option<&mut HitReaction>,
        Option<&ActorParking>,
    )>,
    mut hit_rng: Local<HitClipRng>,
    clip_assets: Res<Assets<AnimationClip>>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<BlendGraph>>,
    time: Res<Time<Fixed>>,
    frame_time: Res<Time>,
) {
    use ActorAnimationState::{
        Blocked, CombatSidestep, CombatTurn, Dead, Dying, Falling, Hit, Landing, Parked, Pose,
        Sidestep, Stand, Stumble, Turn,
    };
    let dt = time.timestep().as_secs_f32();
    let duration = |clip: &StateClip| {
        clip_assets
            .get(&clip.clip)
            .map(AnimationClip::duration)
            .filter(|duration| *duration > 0.0)
    };
    for (armature, mut clips, graph, mut state, mut player, mut transitions) in &mut armatures {
        let Ok((motion, intent, idle, health, unseen, mut play, mut hit, parking)) =
            actors.get_mut(armature.actor)
        else {
            continue;
        };
        if let Some(play) = play.as_mut().filter(|play| play.delay > 0.0) {
            let left = play.delay - frame_time.delta_secs();
            if left > 0.0 {
                play.bypass_change_detection().delay = left;
            } else {
                // Marked as changed, so it starts now, as a new one does.
                play.delay = 0.0;
            }
        }
        let play = play.filter(|play| play.delay <= 0.0);
        let pose = play.as_ref().map(|play| {
            clips
                .pose(armature, &play.clip, &gltfs, &mut graphs, graph)
                .or_else(|| {
                    if play.is_changed() {
                        error!("Actor clip [{}] not found; standing instead", play.clip);
                    }
                    clips.get(Stand).cloned()
                })
        });
        let forward = Vec2::new(motion.facing.sin(), motion.facing.cos());
        let velocity = (motion.position - motion.previous).xz() / dt;
        let speed = velocity.dot(forward);
        let turn = angle_between(motion.previous_facing, motion.facing) / dt;
        // Pushed with no speed of its own, an actor's drift is no stride: it stumbles once the push
        // is strong enough, and stands until then.
        let idle_pushed =
            motion.push != Vec2::ZERO && intent.is_none_or(|intent| intent.speed == 0.0);
        let sidestepping = velocity.length() >= STAND_SPEED
            && intent.is_some_and(|intent| intent.speed != 0.0 && intent.travel_heading.is_some());
        let gait = if sidestepping {
            Some(Sidestep)
        } else {
            clips.gait(speed).filter(|_| !idle_pushed)
        };
        // How long the main clip has played, and whether it has finished and its last pose has been
        // shown.
        let main = transitions
            .get_main_animation()
            .and_then(|node| player.animation(node))
            .map(|active| (active.elapsed(), active.is_finished_and_applied()));
        let touched_down = *state == Falling && clips.get(Landing).is_some();
        // Moving cuts a landing short, once it has held its crouch.
        let still_landing = *state == Landing
            && main.is_some_and(|(elapsed, finished)| {
                elapsed < LANDING_HOLD || (gait.is_none() && !finished)
            });
        // The dead fall as the blow is seen to connect, then lie where they fell: dying plays once,
        // then dead.
        let dying_done = *state == Dying && main.is_some_and(|(_, finished)| finished);
        // A swing has played only while it is the pose showing. A `PlayClip` new this frame cuts a
        // reaction short, or has its own blow still to land.
        let played = match (*state, main) {
            (Pose, Some((elapsed, _))) => elapsed,
            _ => 0.0,
        };
        let hit_may_play = play
            .as_ref()
            .is_none_or(|play| !play.is_changed() && play.gives_way_to_hit(played));
        // A reaction with no clip yet is to a blow just connected; one with a clip is playing it.
        let new_hit = hit.as_ref().is_some_and(|hit| hit.clip.is_none());
        let hit_clip = hit.as_ref().filter(|_| hit_may_play).and_then(|hit| {
            if hit.clip.is_some() {
                return clips.last_hit;
            }
            let gltf = gltfs.get(&armature.clips)?;
            let has = |clip: &str| {
                let name = armature.clip_names.get(clip).map_or(clip, String::as_str);
                gltf.named_animations.contains_key(name)
            };
            draw_hit_clip(has, hit.side, clips.last_hit, &mut hit_rng)
        });
        let next = if health.is_some_and(|health| shown_dead(health, unseen)) {
            if *state == Dead || dying_done {
                Dead
            } else {
                Dying
            }
        } else if parking.is_some() {
            if pose.is_some() {
                Pose
            } else {
                Parked
            }
        } else if motion.falling {
            Falling
        } else if touched_down || still_landing {
            Landing
        } else if idle_pushed && motion.push.length() > STUMBLE_SPEED {
            Stumble
        } else if motion.blocked() {
            Blocked
        } else if let Some(gait) = gait {
            gait
        } else if hit_clip.is_some() {
            Hit
        } else if pose.is_some() {
            Pose
        } else if turn.abs() > TURN_SPEED {
            Turn
        } else {
            idle.copied().unwrap_or_default().into()
        };
        let next = if idle == Some(&ActorIdle::CombatStance) {
            next.in_combat()
        } else {
            next
        };
        // Struck again while the only clip it has still plays, an actor lets it play on, since to
        // start it over would snap.
        let mut new_hit = new_hit && next == Hit;
        if new_hit {
            new_hit = *state != Hit || clips.last_hit != hit_clip;
            clips.last_hit = hit_clip;
            if let Some(hit) = hit.as_mut() {
                hit.clip = hit_clip.map(str::to_owned);
            }
            if play
                .as_ref()
                .is_some_and(|play| play.hit_ends_after.is_some())
            {
                commands.entity(armature.actor).remove::<PlayClip>();
            }
        } else if hit.is_some() && next != Hit {
            commands.entity(armature.actor).remove::<HitReaction>();
        }
        // Every chain but the gaits', landing's and death's ends in `Stand`, which every species
        // has.
        let step = parking.map(ActorParking::clip);
        let next_clip = match (next, hit_clip) {
            (Pose, _) => pose.flatten(),
            (Parked, _) => step.and_then(|(clip, _)| {
                clips
                    .pose(armature, clip, &gltfs, &mut graphs, graph)
                    .or_else(|| {
                        if *state != Parked {
                            error!("Actor clip [{clip}] not found; standing instead");
                        }
                        clips.get(Stand).cloned()
                    })
            }),
            (Hit, Some(clip)) => clips.pose(armature, clip, &gltfs, &mut graphs, graph),
            _ => clips.get(next).or(clips.get(Stand)).cloned(),
        };
        let Some(next_clip) = next_clip else {
            continue;
        };
        let held = play.as_ref().and_then(|play| play.hold);
        let new_pose = next == Pose && play.as_ref().is_some_and(|play| play.is_changed());
        let new_step = next == Parked && transitions.get_main_animation() != Some(next_clip.node);
        if next != *state || new_pose || new_hit || new_step {
            let old = clips
                .get(*state)
                .filter(|_| state.nominal_speed().is_some());
            *state = next;
            // The fraction of the stride the old gait had reached.
            let phase =
                old.and_then(|old| Some(player.animation(old.node)?.seek_time() / duration(old)?));
            if transitions.get_main_animation() != Some(next_clip.node) || next == Pose {
                let once = if next == Pose {
                    held.is_none()
                } else {
                    next.clips().once
                };
                // A looping clip still fading out, as when an actor turns again just after it
                // stopped, carries on where it was: `play` restarts what it plays, and a clip
                // still weighing in the pose jumping back to its start shows as a snap.
                let resume = player
                    .animation(next_clip.node)
                    .filter(|_| next != Pose && !once)
                    .map(ActiveAnimation::seek_time);
                // A new pose starts from its beginning, even of the clip already playing.
                let (fade, clip_speed) = match (&play, step) {
                    (Some(play), _) if next == Pose => {
                        (Duration::from_secs_f32(play.fade.max(0.0)), play.speed)
                    }
                    (_, Some((_, fade))) if next == Parked => (Duration::from_secs_f32(fade), 1.0),
                    _ => (next.clips().fade, 1.0),
                };
                let active = crossfade(&mut transitions, &mut player, next_clip.node, fade);
                active.set_speed(clip_speed);
                if let Some(time) = resume {
                    active.seek_to(time);
                }
                if once {
                    active.set_repeat(RepeatAnimation::Never);
                } else {
                    active.repeat();
                }
                if let Some((phase, new_duration)) = phase
                    .filter(|_| next.nominal_speed().is_some())
                    .zip(duration(&next_clip))
                {
                    active.seek_to(phase * new_duration);
                }
            }
        }
        let Some(active) = player.animation_mut(next_clip.node) else {
            continue;
        };
        if let Some(nominal) = next.nominal_speed() {
            active.set_speed(speed / nominal);
        } else if matches!(next, Sidestep | CombatSidestep) {
            let rate = velocity.length() / SIDESTEP_NOMINAL;
            let rate = rate.clamp(*SIDESTEP_PLAY.start(), *SIDESTEP_PLAY.end());
            active.set_speed(rate.copysign(velocity.dot(right_of(motion.facing))));
        } else if matches!(next, Turn | CombatTurn) {
            active.set_speed((turn.abs() / TURN_NOMINAL).sqrt().clamp(TURN_MIN_PLAY, 1.0));
        } else if next == Landing {
            // `elapsed` counts while the clip is paused.
            active.set_speed(if active.elapsed() < LANDING_HOLD {
                0.0
            } else {
                LANDING_RISE_SPEED
            });
        } else if next == Hit && active.is_finished_and_applied() {
            commands.entity(armature.actor).remove::<HitReaction>();
        } else if next == Pose && !new_pose {
            let ended = match held {
                Some(hold) => active.elapsed() >= hold,
                None => active.is_finished_and_applied(),
            };
            if ended {
                commands.entity(armature.actor).remove::<PlayClip>();
                commands.trigger(ActionFinished {
                    entity: armature.actor,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As a model that looks along its facing has it, by the cross product.
    #[test]
    fn right_is_to_the_right_of_the_facing() {
        for facing in [0.0, 1.0, 2.5, -2.0] {
            let forward = Quat::from_rotation_y(facing) * Vec3::Z;
            let right = forward.cross(Vec3::Y).xz();
            assert!(right.distance(right_of(facing)) < 1e-6, "{facing}");
        }
    }

    #[test]
    fn a_clip_fading_in_is_not_drawn_at_full_weight() {
        let mut graph = BlendGraph::new();
        let mut clip = || graph.add_clip(Handle::default(), 1.0, graph.root);
        let (stand, walk) = (clip(), clip());
        let mut transitions = AnimationTransitions::new();
        let mut player = AnimationPlayer::default();
        let fade = Duration::from_millis(300);
        // With nothing to fade from, it shows at once.
        let first = crossfade(&mut transitions, &mut player, stand, fade);
        assert_eq!(first.weight(), 1.0);
        let second = crossfade(&mut transitions, &mut player, walk, fade);
        assert_eq!(second.weight(), 0.0);
        // Back to the one still fading out, which keeps what weight it has.
        let back = crossfade(&mut transitions, &mut player, stand, fade);
        assert_eq!(back.weight(), 1.0);
    }

    #[test]
    fn a_hit_ends_a_swing_only_once_its_blow_has_connected() {
        let swing = PlayClip {
            hit_ends_after: Some(0.3),
            ..default()
        };
        assert!(!swing.gives_way_to_hit(0.2));
        assert!(swing.gives_way_to_hit(0.3));
        // One at work reacts at any time, and goes back to it.
        assert!(PlayClip::default().gives_way_to_hit(0.0));
    }
}
