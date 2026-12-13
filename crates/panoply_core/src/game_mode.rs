use bevy::prelude::*;

/// Which mode the app is in. Each mode's input is a `bevy_action_map` context active only in that
/// mode (`active_in_state`), so the movement keys drive one thing at a time.
#[derive(States, Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameMode {
    /// The movement keys drive the player's actor, and Go To moves the player.
    Play,
    /// The movement keys drive the free camera, and Go To moves the view.
    #[default]
    Edit,
}

/// Which screen is open in play: the top one, when one opens over another, as the reader over the
/// character menu. While one is, the world runs on behind it, but what would act on the player
/// unseen holds still: goals, the player's input, actors' body actions.
#[derive(SubStates, Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GameMode = GameMode::Play)]
pub enum GameScreen {
    #[default]
    None,
    SystemMenu,
    QuitConfirmation,
    /// A sign, plaque or book, open to read.
    Reader,
    /// A conversation with an actor.
    Conversation,
    /// The player's character menu, in one of its modes.
    CharacterMenu,
    /// What a chest or other container holds, open to take from.
    Container,
}

/// An actor whose goals run on behind an open screen, as the one speaking in a conversation
/// gestures while it is open.
#[derive(Component, Reflect, Debug, Clone, Copy, Default)]
#[reflect(Component, Default)]
pub struct ScreenExempt;

/// A run condition: true unless a screen is open, in editing too.
pub fn no_screen(screen: Option<Res<State<GameScreen>>>) -> bool {
    screen.is_none_or(|screen| *screen.get() == GameScreen::None)
}

/// Whether a screen is open, for code with the world in hand.
pub fn screen_open(world: &World) -> bool {
    world
        .get_resource::<State<GameScreen>>()
        .is_some_and(|screen| *screen.get() != GameScreen::None)
}
