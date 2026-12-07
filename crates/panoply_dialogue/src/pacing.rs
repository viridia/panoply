//! A reply's lines spoken one at a time ([dialogue.md](../../../docs/dialogue.md), Advancing): each
//! stays for its reading time, scaled by the reading speed setting, unless Space or a click on the
//! card (the screen's) skips it.

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};
use bevy_action_map::prelude::*;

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

/// Skips the line spoken, if another follows it.
#[derive(InputAction)]
#[action(path = "dialogue.skip_line", output = bool, intent = Button)]
pub struct SkipLine;

/// The conversation's keys, active while a line has another after it. Above the modal dialog's
/// claim on every key (`WidgetKeysClaim`, priority 1000), which would otherwise take Space.
#[derive(InputContext)]
#[context(path = "dialogue", tick = Render, priority = 1010)]
pub struct DialogueControl;

/// The time left on the line spoken, in seconds. A skip runs it out.
#[derive(Resource, Default)]
pub(crate) struct ReadingClock(pub(crate) f32);

pub(crate) struct PacingPlugin;

impl Plugin for PacingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DialogueSettings>()
            .init_resource::<ReadingClock>()
            .add_context::<DialogueControl>(|context| {
                context.active_if(line_follows);
                context.bind::<SkipLine>(KeyCode::Space).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("DialogueControl"), DialogueControl));
            })
            .add_systems(Update, pace_lines);
    }
}

/// Whether the line spoken has another after it.
fn line_follows(open: Option<Res<OpenConversation>>) -> bool {
    open.is_some_and(|open| !open.at_last_line())
}

/// Starts each line's clock as it is spoken, and goes on to the next line when it runs out or the
/// player skips.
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
    if open.at_last_line() {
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
}
