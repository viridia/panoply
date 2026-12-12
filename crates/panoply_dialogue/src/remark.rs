//! Remarks ([behavior.md](../../../docs/behavior.md), Lanes): `Speak`, the voice goal that says a
//! remark on the remark line of play's bottom stack, and the speech floor, which lets one actor
//! speak at a time.

use bevy::prelude::*;
use panoply_actors::Actor;
use panoply_exemplar::Exemplar;
use panoply_game_ui::{RemarkCard, SpeechCard, SpokenLine};
use panoply_goals::{
    Goal, GoalClock, GoalContext, GoalEval, GoalLane, GoalOutcome, GoalWake, VoiceQuiet,
};
use panoply_saga::Required;

use crate::{reading_time, DialogueSet, DialogueSettings};

/// How long an actor's voice picks no new tree after a remark, in seconds (R53's floor is 5).
pub const REMARK_COOLDOWN: f64 = 20.;
/// How long the floor stays free after a speaker gives it up, in seconds, so two lines do not run
/// together.
pub const FLOOR_PAUSE: f64 = 0.5;
/// How often a `Speak` whose remark is still loading looks again, in seconds.
const LOADING_RETRY: f64 = 0.25;

/// Who may speak: one actor at a time, a remark's speaker while it says it, or a conversation's
/// while it is open. Free again a moment after it is given up.
#[derive(Resource, Debug, Default)]
pub struct SpeechFloor {
    pub holder: Option<Entity>,
    /// The remark's line being said, which the remark line shows; none in a conversation.
    pub line: Option<String>,
    /// When the floor may next be taken, in the goals' seconds.
    pub free_at: f64,
    /// The actors whose `Speak` found the floor taken, woken as it frees, in no order.
    pub waiting: Vec<Entity>,
    /// A remark whose `Speak` was reset while it spoke, as its tree's `when` turned false: the
    /// floor says its remaining lines itself ([`finish_remarks`]), since a speaker finishes what
    /// they started.
    pub unfinished: Option<Unfinished>,
}

/// The rest of a remark the floor finishes for its speaker, the floor's holder.
#[derive(Debug, Clone, PartialEq)]
pub struct Unfinished {
    /// The lines still to say after the one shown.
    pub lines: Vec<String>,
    /// When the line shown ends, in the goals' seconds.
    pub line_end: f64,
}

impl SpeechFloor {
    /// Gives the floor up, if `speaker` holds it, and wakes the actors waiting for it once it is
    /// free.
    pub fn release(world: &mut World, speaker: Entity, now: f64) {
        let mut floor = world.get_resource_or_init::<SpeechFloor>();
        if floor.holder != Some(speaker) {
            return;
        }
        floor.holder = None;
        floor.line = None;
        floor.unfinished = None;
        floor.free_at = now + FLOOR_PAUSE;
        let free_at = floor.free_at;
        let waiting = std::mem::take(&mut floor.waiting);
        for actor in waiting {
            if let Ok(mut actor) = world.get_entity_mut(actor) {
                let wake = actor
                    .get::<GoalWake>()
                    .map_or(free_at, |wake| wake.0.min(free_at));
                actor.insert(GoalWake(wake));
            }
        }
    }

    /// Takes the floor for a conversation with `speaker`, cutting off any remark: its `Speak` finds
    /// the floor gone and ends, and one the floor was finishing is dropped.
    pub fn take_for_conversation(world: &mut World, speaker: Entity) {
        let mut floor = world.get_resource_or_init::<SpeechFloor>();
        floor.holder = Some(speaker);
        floor.line = None;
        floor.unfinished = None;
    }
}

/// Says the next line of the remark the floor is finishing once the one shown ends, and after the
/// last gives the floor up and quiets the speaker's voice, as its `Speak` would have.
pub(crate) fn finish_remarks(world: &mut World) {
    let now = world
        .get_resource::<GoalClock>()
        .map_or(0., |clock| clock.0);
    let Some(floor) = world.get_resource::<SpeechFloor>() else {
        return;
    };
    let (Some(speaker), Some(unfinished)) = (floor.holder, floor.unfinished.clone()) else {
        return;
    };
    if now < unfinished.line_end {
        return;
    }
    let mut lines = unfinished.lines;
    if lines.is_empty() {
        SpeechFloor::release(world, speaker, now);
        if let Ok(mut speaker) = world.get_entity_mut(speaker) {
            speaker.insert(VoiceQuiet(now + REMARK_COOLDOWN));
        }
        return;
    }
    let line = lines.remove(0);
    let line_end = now + line_time(world, &line);
    let mut floor = world.resource_mut::<SpeechFloor>();
    floor.line = Some(line);
    floor.unfinished = Some(Unfinished { lines, line_end });
}

/// Says the remark `line` names, `dialogue/x.dialogue.md#Entry/id`, a line at a time, each for its
/// reading time, holding the speech floor; satisfied after the last, and from then on until reset.
/// Waits while the floor is taken, woken as it frees, and while the entry loads; fails if the
/// entry has no such remark. As it ends, the actor's voice is quiet for [`REMARK_COOLDOWN`]; cut
/// off by a conversation, it ends at once.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
#[require(SpeakState, GoalEval = GoalEval::of::<Speak>())]
pub struct Speak {
    #[reflect(@Required)]
    pub line: String,
}

#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct SpeakState {
    /// The entry the remark is in, loading once evaluated.
    #[reflect(ignore)]
    pub entry: Option<Handle<DialogueSet>>,
    /// The speaker, while it holds the floor.
    pub speaker: Option<Entity>,
    /// The line being said, by index, and when it ends.
    pub line: usize,
    pub line_end: f64,
    pub done: bool,
}

/// The entry's asset path and the remark's id that `line` names.
fn split_line(line: &str) -> Option<(&str, &str)> {
    let (entry, id) = line.rsplit_once('/')?;
    entry.contains('#').then_some((entry, id))
}

/// The lines of the remark `line` names, `None` while its entry loads, or why there are none.
fn remark_lines(
    cx: &mut GoalContext,
    node: Entity,
    line: &str,
) -> Result<Option<Vec<String>>, String> {
    let Some((path, id)) = split_line(line) else {
        return Err(format!(
            "{line:?} names no remark, as `dialogue/x.dialogue.md#Entry/id`"
        ));
    };
    let entry = match cx
        .world
        .get::<SpeakState>(node)
        .and_then(|s| s.entry.clone())
    {
        Some(entry) => entry,
        None => {
            let entry: Handle<DialogueSet> =
                cx.world.resource::<AssetServer>().load(path.to_owned());
            if let Some(mut state) = cx.world.get_mut::<SpeakState>(node) {
                state.entry = Some(entry.clone());
            }
            entry
        }
    };
    if let Some(set) = cx.world.resource::<Assets<DialogueSet>>().get(&entry) {
        return match set.remark(id) {
            Some(remark) => Ok(Some(remark.lines.clone())),
            None => Err(format!("{path} has no remark {id}")),
        };
    }
    let failed = cx
        .world
        .resource::<AssetServer>()
        .load_state(&entry)
        .is_failed();
    if failed {
        Err(format!("{path} did not load"))
    } else {
        Ok(None)
    }
}

/// How long `line` stays on the remark line.
fn line_time(world: &World, line: &str) -> f64 {
    let speed = world
        .get_resource::<DialogueSettings>()
        .map_or(1., |settings| settings.reading_speed);
    f64::from(reading_time(line, speed))
}

impl Goal for Speak {
    type State = SpeakState;
    const LANE: GoalLane = GoalLane::Voice;

    fn evaluate(cx: &mut GoalContext, node: Entity) -> GoalOutcome {
        let Some(state) = cx.world.get::<SpeakState>(node).cloned() else {
            return GoalOutcome::Failed;
        };
        if state.done {
            return GoalOutcome::Satisfied;
        }
        let Some(line) = cx.world.get::<Speak>(node).map(|speak| speak.line.clone()) else {
            return GoalOutcome::Failed;
        };
        let lines = match remark_lines(cx, node, &line) {
            Ok(Some(lines)) => lines,
            Ok(None) => {
                let retry = cx.now() + LOADING_RETRY;
                cx.wake_at(retry);
                return GoalOutcome::Waiting;
            }
            Err(message) => {
                warn!("Speak {node} of actor {}: {message}", cx.actor);
                return GoalOutcome::Failed;
            }
        };
        let now = cx.now();
        let actor = cx.actor;
        let (holder, free_at) = {
            let floor = cx.world.get_resource_or_init::<SpeechFloor>();
            (floor.holder, floor.free_at)
        };
        if state.speaker.is_none() {
            if holder.is_some() || now < free_at {
                {
                    let mut floor = cx.world.resource_mut::<SpeechFloor>();
                    if !floor.waiting.contains(&actor) {
                        floor.waiting.push(actor);
                    }
                }
                if holder.is_none() {
                    cx.wake_at(free_at);
                }
                return GoalOutcome::Waiting;
            }
            let line_end = now + lines.first().map_or(0., |line| line_time(cx.world, line));
            let mut floor = cx.world.resource_mut::<SpeechFloor>();
            floor.holder = Some(actor);
            floor.line = lines.first().cloned();
            floor.waiting.retain(|&waiting| waiting != actor);
            cx.world.entity_mut(node).insert(SpeakState {
                speaker: Some(actor),
                line: 0,
                line_end,
                ..state
            });
            cx.wake_at(line_end);
            return GoalOutcome::Waiting;
        }
        if holder != Some(actor) {
            debug!("Speak {node} of actor {actor} cut off");
            return finish(cx, node, now);
        }
        if now < state.line_end {
            cx.wake_at(state.line_end);
            return GoalOutcome::Waiting;
        }
        let next = state.line + 1;
        let Some(text) = lines.get(next).cloned() else {
            SpeechFloor::release(cx.world, actor, now);
            return finish(cx, node, now);
        };
        let line_end = now + line_time(cx.world, &text);
        cx.world.resource_mut::<SpeechFloor>().line = Some(text);
        if let Some(mut state) = cx.world.get_mut::<SpeakState>(node) {
            state.line = next;
            state.line_end = line_end;
        }
        cx.wake_at(line_end);
        GoalOutcome::Waiting
    }

    /// Reset while it speaks, it leaves the rest of its remark for the floor to finish.
    fn exit(world: &mut World, node: Entity) {
        let Some(state) = world.get::<SpeakState>(node).cloned() else {
            return;
        };
        let Some(speaker) = state.speaker else {
            return;
        };
        if world
            .get_resource::<SpeechFloor>()
            .map(|floor| floor.holder)
            != Some(Some(speaker))
        {
            return;
        }
        let rest: Vec<String> = world
            .get::<Speak>(node)
            .and_then(|speak| split_line(&speak.line).map(|(_, id)| id.to_owned()))
            .zip(state.entry.as_ref())
            .and_then(|(id, entry)| {
                let set = world.resource::<Assets<DialogueSet>>().get(entry)?;
                Some(
                    set.remark(&id)?
                        .lines
                        .iter()
                        .skip(state.line + 1)
                        .cloned()
                        .collect(),
                )
            })
            .unwrap_or_default();
        // The voice is quiet from now until the cooldown after the floor's last line, since its
        // tree, reset, is no longer under way and would be drawn again.
        let ends = state.line_end + rest.iter().map(|line| line_time(world, line)).sum::<f64>();
        if let Ok(mut speaker) = world.get_entity_mut(speaker) {
            speaker.insert(VoiceQuiet(ends + REMARK_COOLDOWN));
        }
        world.resource_mut::<SpeechFloor>().unfinished = Some(Unfinished {
            lines: rest,
            line_end: state.line_end,
        });
        if let Some(mut state) = world.get_mut::<SpeakState>(node) {
            state.speaker = None;
        }
    }
}

/// Marks the remark said, and quiets the actor's voice.
fn finish(cx: &mut GoalContext, node: Entity, now: f64) -> GoalOutcome {
    if let Some(mut state) = cx.world.get_mut::<SpeakState>(node) {
        state.speaker = None;
        state.done = true;
    }
    cx.world
        .entity_mut(cx.actor)
        .insert(VoiceQuiet(now + REMARK_COOLDOWN));
    GoalOutcome::Satisfied
}

/// Shows the floor's remark on the remark line, with its speaker's name.
pub(crate) fn show_remark(
    floor: Option<Res<SpeechFloor>>,
    mut cards: Query<&mut SpeechCard, With<RemarkCard>>,
    actors: Query<&Actor>,
    exemplars: Res<Assets<Exemplar>>,
) {
    let Some(floor) = floor.filter(|floor| floor.is_changed()) else {
        return;
    };
    let line = floor
        .line
        .as_ref()
        .zip(floor.holder)
        .map(|(text, speaker)| {
            let speaker = actors
                .get(speaker)
                .ok()
                .and_then(|actor| Exemplar::display_name_of(&exemplars, &actor.exemplar))
                .unwrap_or_default();
            SpokenLine {
                speaker,
                text: text.clone(),
            }
        });
    for mut card in &mut cards {
        if card.line != line {
            card.line = line.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::{app::StatesPlugin, state::StateTransition};
    use panoply_core::{GameMode, GameScreen};
    use panoply_goals::{GoalOf, PanoplyGoalsPlugin};
    use panoply_saga::SagaPlugin;

    use super::*;
    use crate::Remark;

    /// An app in play with an actor and an entry holding one remark of two lines.
    fn app() -> (App, Entity, Handle<DialogueSet>) {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            StatesPlugin,
            SagaPlugin,
            PanoplyGoalsPlugin,
        ))
        .init_asset::<DialogueSet>()
        .init_resource::<SpeechFloor>()
        .init_resource::<Time<Virtual>>()
        .add_systems(Update, finish_remarks)
        .insert_state(GameMode::Play)
        .add_sub_state::<GameScreen>();
        app.finish();
        app.world_mut().run_schedule(StateTransition);
        let entry = app
            .world_mut()
            .resource_mut::<Assets<DialogueSet>>()
            .add(DialogueSet {
                key: "t.dialogue#R".into(),
                intros: Vec::new(),
                states: Vec::new(),
                remarks: vec![Remark {
                    key: "t.dialogue#R/hi".into(),
                    id: "hi".into(),
                    lines: vec!["Hi there.".into(), "Nice day.".into()],
                    topic: None,
                    note: None,
                }],
            });
        let actor = app.world_mut().spawn_empty().id();
        (app, actor, entry)
    }

    /// Roots a tree of one `Speak` of the remark at `actor`.
    fn speak(app: &mut App, actor: Entity, entry: &Handle<DialogueSet>) -> Entity {
        let world = app.world_mut();
        let node = world
            .spawn((
                Speak {
                    line: "dialogue/t.dialogue.md#R/hi".into(),
                },
                SpeakState {
                    entry: Some(entry.clone()),
                    ..default()
                },
            ))
            .id();
        world.entity_mut(node).insert(GoalOf(actor));
        world.flush();
        node
    }

    /// Moves the goals' clock on by `seconds`, waking the actors whose wake has come.
    fn advance(app: &mut App, seconds: f64) {
        app.world_mut().resource_mut::<GoalClock>().0 += seconds;
        app.update();
    }

    fn floor(app: &App) -> &SpeechFloor {
        app.world().resource::<SpeechFloor>()
    }

    #[test]
    fn a_remark_says_its_lines_in_turn_holding_the_floor() {
        let (mut app, actor, entry) = app();
        let node = speak(&mut app, actor, &entry);
        assert_eq!(floor(&app).holder, Some(actor));
        assert_eq!(floor(&app).line.as_deref(), Some("Hi there."));
        advance(&mut app, 2.);
        assert_eq!(floor(&app).line.as_deref(), Some("Nice day."));
        advance(&mut app, 2.);
        assert_eq!(floor(&app).holder, None);
        assert!(app.world().get::<SpeakState>(node).unwrap().done);
        let quiet = app.world().get::<VoiceQuiet>(actor).map(|quiet| quiet.0);
        assert_eq!(quiet, Some(4. + REMARK_COOLDOWN));
    }

    #[test]
    fn a_remark_reset_as_it_speaks_is_finished_by_the_floor() {
        let (mut app, actor, entry) = app();
        let node = speak(&mut app, actor, &entry);
        // Its tree reset, as when the player walks out of its `when`.
        Speak::exit(app.world_mut(), node);
        // Quiet already, so its tree, drawn again, does not wait to speak after it.
        let quiet = app.world().get::<VoiceQuiet>(actor).map(|quiet| quiet.0);
        assert_eq!(quiet, Some(4. + REMARK_COOLDOWN));
        assert_eq!(floor(&app).holder, Some(actor));
        assert_eq!(floor(&app).line.as_deref(), Some("Hi there."));
        advance(&mut app, 2.);
        assert_eq!(floor(&app).line.as_deref(), Some("Nice day."));
        advance(&mut app, 2.);
        assert_eq!(floor(&app).holder, None);
        assert_eq!(floor(&app).unfinished, None);
        let quiet = app.world().get::<VoiceQuiet>(actor).map(|quiet| quiet.0);
        assert_eq!(quiet, Some(4. + REMARK_COOLDOWN));
    }

    #[test]
    fn a_conversation_cuts_off_a_remark() {
        let (mut app, actor, entry) = app();
        let node = speak(&mut app, actor, &entry);
        let other = app.world_mut().spawn_empty().id();
        SpeechFloor::take_for_conversation(app.world_mut(), other);
        assert_eq!(floor(&app).line, None, "the remark still shows");
        advance(&mut app, 2.);
        assert!(app.world().get::<SpeakState>(node).unwrap().done);
        assert_eq!(
            floor(&app).holder,
            Some(other),
            "the remark took the floor back"
        );
    }

    #[test]
    fn a_held_floor_holds_a_remark_until_it_frees() {
        let (mut app, actor, entry) = app();
        let other = app.world_mut().spawn_empty().id();
        SpeechFloor::take_for_conversation(app.world_mut(), other);
        let node = speak(&mut app, actor, &entry);
        assert_eq!(floor(&app).holder, Some(other));
        assert_eq!(floor(&app).waiting, [actor]);
        assert_eq!(app.world().get::<SpeakState>(node).unwrap().speaker, None);
        // The conversation ends; the remark waits out the pause, then speaks.
        SpeechFloor::release(app.world_mut(), other, 0.);
        advance(&mut app, FLOOR_PAUSE / 2.);
        assert_eq!(floor(&app).holder, None);
        advance(&mut app, FLOOR_PAUSE / 2.);
        assert_eq!(floor(&app).holder, Some(actor));
        assert_eq!(floor(&app).line.as_deref(), Some("Hi there."));
    }
}
