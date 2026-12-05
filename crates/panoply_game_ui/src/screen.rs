//! A screen's dialog sets [`GameScreen`] as it spawns, and sets it back to `None` as it despawns,
//! once it has faded, unless another screen has replaced it by then.

use bevy::prelude::*;
use panoply_core::GameScreen;

/// Marks the root of the dialog that is a screen.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ScreenDialog(pub GameScreen);

pub(crate) struct ScreenPlugin;

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(open_screen).add_observer(close_screen);
    }
}

fn open_screen(
    add: On<Add<ScreenDialog>>,
    dialogs: Query<&ScreenDialog>,
    mut next: ResMut<NextState<GameScreen>>,
) {
    if let Ok(&ScreenDialog(screen)) = dialogs.get(add.entity) {
        next.set(screen);
    }
}

fn close_screen(
    remove: On<Remove<ScreenDialog>>,
    dialogs: Query<&ScreenDialog>,
    current: Option<Res<State<GameScreen>>>,
    mut next: ResMut<NextState<GameScreen>>,
) {
    let (Ok(&ScreenDialog(screen)), Some(current)) = (dialogs.get(remove.entity), current) else {
        return;
    };
    if *current.get() == screen {
        next.set(GameScreen::None);
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::{app::StatesPlugin, state::StateTransition};
    use panoply_core::GameMode;

    use super::*;

    fn screen(app: &mut App) -> GameScreen {
        app.world_mut().run_schedule(StateTransition);
        *app.world().resource::<State<GameScreen>>().get()
    }

    #[test]
    fn a_replacing_screen_outlasts_the_one_it_replaced() {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, ScreenPlugin))
            .insert_state(GameMode::Play)
            .add_sub_state::<GameScreen>();
        assert_eq!(screen(&mut app), GameScreen::None);
        let menu = app
            .world_mut()
            .spawn(ScreenDialog(GameScreen::SystemMenu))
            .id();
        assert_eq!(screen(&mut app), GameScreen::SystemMenu);
        let confirmation = app
            .world_mut()
            .spawn(ScreenDialog(GameScreen::QuitConfirmation))
            .id();
        assert_eq!(screen(&mut app), GameScreen::QuitConfirmation);
        // The menu, faded after the confirmation replaced it.
        app.world_mut().despawn(menu);
        assert_eq!(screen(&mut app), GameScreen::QuitConfirmation);
        app.world_mut().despawn(confirmation);
        assert_eq!(screen(&mut app), GameScreen::None);
    }
}
