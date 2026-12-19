//! A reply's lines spoken one at a time ([dialogue.md](../../../docs/dialogue.md), Advancing): each
//! stays for its reading time, scaled by the reading speed setting, unless Space or a click on the
//! card (the screen's) skips it. A key the player might take for the skip key shows the skip key's
//! prompt for a while (Teaching the keys).

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};
use bevy_action_map::prelude::*;
use panoply_core::ScreenPrompt;

use crate::{next_line, OpenConversation};

/// How fast the player reads: a line's reading time is divided by it.
#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "dialogue")]
pub struct DialogueSettings {
    pub reading_speed: f32,
}

impl Default for DialogueSettings {
    fn default() -> Self {
        Self { reading_speed: 1. }
    }
}

/// The shortest a line stays, in seconds, and how many characters a second are read, as faery's.
const MIN_READING_SECS: f32 = 2.;
const CHARS_PER_SEC: f32 = 20.;
/// The slowest reading speed honoured, so a bad setting cannot hold a line for ever.
const MIN_READING_SPEED: f32 = 0.1;

/// How long `line` stays at `speed`, in seconds.
pub fn reading_time(line: &str, speed: f32) -> f32 {
    let secs = (line.chars().count() as f32 / CHARS_PER_SEC).max(MIN_READING_SECS);
    secs / speed.max(MIN_READING_SPEED)
}

/// Skips the line spoken, if another, or the conversation's end, follows it.
#[derive(InputAction)]
#[action(path = "dialogue.skip_line", output = bool, intent = Button)]
pub struct SkipLine;

/// A key the player might take for the skip key, which shows the skip key's prompt
/// ([dialogue.md](../../../docs/dialogue.md), Teaching the keys).
#[derive(InputAction)]
#[action(path = "dialogue.guess_skip", output = bool, intent = Button)]
pub struct GuessSkip;

/// The conversation's keys, active while it is open, so Space skips a line and never chooses an
/// option. Above the modal dialog's claim on every key (`WidgetKeysClaim`, priority 1000), which
/// would otherwise take Space.
#[derive(InputContext)]
#[context(path = "dialogue", tick = Render, priority = 1010)]
pub struct DialogueControl;

/// The keys a player might take for the skip key, active while a line has another, or the
/// conversation's end, after it, so that with the options shown Enter chooses one and Escape the
/// last.
#[derive(InputContext)]
#[context(path = "dialogue.guesses", tick = Render, priority = 1010)]
pub struct SkipGuesses;

/// How long the skip key's prompt stays after a guess, in seconds.
const HINT_SECS: f32 = 4.;

/// The time left on the line spoken, in seconds. A skip runs it out.
#[derive(Resource, Default)]
pub(crate) struct ReadingClock(pub(crate) f32);

/// How long the skip key's prompt still shows, in seconds; none at 0.
#[derive(Resource, Default)]
struct SkipHint(f32);

/// The name of the control bound to [`SkipLine`], if it is bound.
#[derive(Resource, Default)]
struct SkipKey(Option<String>);

pub(crate) struct PacingPlugin;

impl Plugin for PacingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DialogueSettings>()
            .init_resource::<ReadingClock>()
            .init_resource::<SkipHint>()
            .init_resource::<SkipKey>()
            .add_context::<DialogueControl>(|context| {
                context.active_if(|open: Option<Res<OpenConversation>>| open.is_some());
                context.bind::<SkipLine>(KeyCode::Space).consume();
            })
            .add_context::<SkipGuesses>(|context| {
                context.active_if(line_follows);
                // Enter, as a menu's; E, the key that opened the conversation; Escape, which
                // would otherwise reach the dialog and leave.
                context.bind::<GuessSkip>(KeyCode::Enter).consume();
                context.bind::<GuessSkip>(KeyCode::NumpadEnter).consume();
                context.bind::<GuessSkip>(KeyCode::KeyE).consume();
                context.bind::<GuessSkip>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("DialogueControl"), DialogueControl));
                commands.spawn((Name::new("SkipGuesses"), SkipGuesses));
            })
            .add_systems(
                Update,
                (
                    pace_lines,
                    update_skip_key.run_if(resource_changed::<PromptGeneration>),
                    hint_skip,
                )
                    .chain(),
            );
    }
}

/// Whether the line spoken has another, or the conversation's end, after it.
fn line_follows(open: Option<Res<OpenConversation>>) -> bool {
    open.is_some_and(|open| open.goes_on())
}

/// Looks up the name of the control bound to [`SkipLine`]. Run when a binding changes.
fn update_skip_key(world: &mut World) {
    let key = BindingTable::new(world)
        .prompts(
            ContextId::of::<DialogueControl>(),
            SkipLine::id(),
            PromptScope::ANY,
        )
        .first()
        .map(|prompt| prompt.origin.fallback_label().into_owned());
    world.resource_mut::<SkipKey>().0 = key;
}

/// How long the skip key's prompt still shows, `left` a frame of `dt` seconds ago: none at the
/// reply's last line, [`HINT_SECS`] from a guess.
fn hint_left(left: f32, line_follows: bool, guessed: bool, dt: f32) -> f32 {
    match (line_follows, guessed) {
        (false, _) => 0.,
        (true, true) => HINT_SECS,
        (true, false) => (left - dt).max(0.),
    }
}

/// Shows the skip key's prompt for a while after a guess at it, until the reply's last line.
fn hint_skip(
    open: Option<Res<OpenConversation>>,
    guesses: ContextActions<SkipGuesses>,
    key: Res<SkipKey>,
    time: Res<Time<Real>>,
    shown: Option<Res<ScreenPrompt>>,
    mut hint: ResMut<SkipHint>,
    mut commands: Commands,
) {
    let follows = line_follows(open);
    hint.0 = hint_left(
        hint.0,
        follows,
        guesses.fired::<GuessSkip>(),
        time.delta_secs(),
    );
    let wanted = (hint.0 > 0.).then(|| ScreenPrompt {
        key: key.0.clone(),
        caption: "Continue".into(),
    });
    if wanted.as_ref() == shown.as_deref() {
        return;
    }
    match wanted {
        Some(prompt) => commands.insert_resource(prompt),
        None => commands.remove_resource::<ScreenPrompt>(),
    }
}

/// Starts each line's clock as it is spoken, and goes on, to the next line or the conversation's
/// end, when it runs out or the player skips.
fn pace_lines(
    open: Option<Res<OpenConversation>>,
    settings: Res<DialogueSettings>,
    input: ContextActions<DialogueControl>,
    time: Res<Time<Real>>,
    mut clock: ResMut<ReadingClock>,
    mut commands: Commands,
) {
    let Some(open) = open else {
        return;
    };
    if open.is_changed() {
        clock.0 = reading_time(open.spoken().unwrap_or_default(), settings.reading_speed);
        return;
    }
    if !open.goes_on() {
        return;
    }
    clock.0 -= time.delta_secs();
    if clock.0 <= 0. || input.fired::<SkipLine>() {
        // Not again before the next line restarts it.
        clock.0 = f32::INFINITY;
        commands.queue(next_line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_stays_two_seconds_or_its_length() {
        assert_eq!(reading_time("Halt.", 1.), 2.);
        assert_eq!(reading_time(&"a".repeat(60), 1.), 3.);
        assert_eq!(reading_time(&"a".repeat(60), 2.), 1.5);
        assert_eq!(reading_time("Halt.", 0.), 20.);
    }

    #[test]
    fn a_guess_shows_the_skip_key_for_a_while_until_the_last_line() {
        assert_eq!(hint_left(0., true, false, 0.1), 0.);
        let left = hint_left(0., true, true, 0.1);
        assert_eq!(left, HINT_SECS);
        assert_eq!(hint_left(left, true, false, 1.), HINT_SECS - 1.);
        assert_eq!(hint_left(0.5, true, false, 1.), 0.);
        // Another guess starts it again; the last line ends it, guessed or not.
        assert_eq!(hint_left(1., true, true, 0.1), HINT_SECS);
        assert_eq!(hint_left(left, false, true, 0.1), 0.);
    }
}
