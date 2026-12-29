//! A screen's dialog sets [`GameScreen`] as it spawns, and as it despawns, once it has faded, sets
//! it back to the screen it opened over, or to `None`, unless another screen has replaced it by
//! then. A screen opened over another, as the reader over the character menu, hides it, and closing
//! it shows the one below again as it was, its focus included.

use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
};
use panoply_core::{GameScreen, ResetWorld};

use crate::{
    styles::{BARRIER_Z, DIALOG_Z},
    transition::{cover, uncover},
    CloseDialogExt, DialogTransition, ModalBarriers,
};

/// Marks the root of the dialog that is a screen.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ScreenDialog(pub GameScreen);

/// The screens' dialogs, in the order they opened, the top last.
#[derive(Resource, Default)]
struct ScreenStack(Vec<OpenScreen>);

struct OpenScreen {
    dialog: Entity,
    /// What last had focus inside it, for when it is the top again.
    focus: Option<Entity>,
}

pub(crate) struct ScreenPlugin;

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ScreenStack>()
            .add_observer(open_screen)
            .add_observer(close_screen)
            .add_observer(close_all_screens)
            .add_systems(
                PostUpdate,
                remember_focus.run_if(resource_exists_and_changed::<InputFocus>),
            );
    }
}

fn open_screen(
    add: On<Add<ScreenDialog>>,
    dialogs: Query<&ScreenDialog>,
    mut stack: ResMut<ScreenStack>,
    mut next: ResMut<NextState<GameScreen>>,
    mut commands: Commands,
) {
    let Ok(&ScreenDialog(screen)) = dialogs.get(add.entity) else {
        return;
    };
    next.set(screen);
    stack.0.push(OpenScreen {
        dialog: add.entity,
        focus: None,
    });
    // Each screen below steps down, so the new one draws over it, its art and its barrier, as it
    // fades out.
    let depth = stack.0.len();
    for (index, below) in stack.0.iter().enumerate().take(depth - 1) {
        let step = 2 * (depth - 1 - index) as i32;
        commands.queue(set_depth(below.dialog, step));
        commands.entity(below.dialog).queue_silenced(cover);
    }
}

fn close_screen(
    remove: On<Remove<ScreenDialog>>,
    dialogs: Query<(&ScreenDialog, Option<&DialogTransition>)>,
    current: Option<Res<State<GameScreen>>>,
    mut stack: ResMut<ScreenStack>,
    mut next: ResMut<NextState<GameScreen>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let closed = remove.entity;
    let was_top = stack.0.last().is_some_and(|top| top.dialog == closed);
    stack.0.retain(|open| open.dialog != closed);
    let (Ok((&ScreenDialog(screen), _)), Some(current)) = (dialogs.get(closed), current) else {
        return;
    };
    if !was_top || *current.get() != screen {
        return;
    }
    // The screen below, unless it is fading out too, as the system menu the quit confirmation
    // replaced.
    let below = stack.0.last().filter(|open| {
        dialogs
            .get(open.dialog)
            .is_ok_and(|(_, transition)| !transition.is_some_and(DialogTransition::is_closing))
    });
    let Some(below) = below else {
        next.set(GameScreen::None);
        return;
    };
    let Ok((&ScreenDialog(below_screen), _)) = dialogs.get(below.dialog) else {
        return;
    };
    next.set(below_screen);
    focus.set(below.focus.unwrap_or(below.dialog), FocusCause::Navigated);
    commands.entity(below.dialog).queue_silenced(uncover);
    let depth = stack.0.len();
    for (index, open) in stack.0.iter().enumerate() {
        commands.queue(set_depth(open.dialog, 2 * (depth - 1 - index) as i32));
    }
}

/// Resetting the world closes every screen, since what they show is replaced. From the bottom, so
/// that the top one, closed last, keeps focus while it fades, and uncovers nothing once it has.
fn close_all_screens(_: On<ResetWorld>, stack: Res<ScreenStack>, mut commands: Commands) {
    for open in &stack.0 {
        commands.entity(open.dialog).close_dialog();
    }
}

/// Keeps what has focus inside the top screen, for when a screen opened over it closes.
fn remember_focus(
    focus: Res<InputFocus>,
    parents: Query<&ChildOf>,
    mut stack: ResMut<ScreenStack>,
) {
    let (Some(focused), Some(top)) = (focus.get(), stack.0.last_mut()) else {
        return;
    };
    if focused != top.dialog && parents.iter_ancestors(focused).any(|e| e == top.dialog) {
        top.focus = Some(focused);
    }
}

/// Draws `dialog` and its barriers `step` below the top screen's.
fn set_depth(dialog: Entity, step: i32) -> impl FnOnce(&mut World) {
    move |world: &mut World| {
        let Ok(mut entity) = world.get_entity_mut(dialog) else {
            return;
        };
        entity.insert(GlobalZIndex(DIALOG_Z - step));
        let barriers: Vec<Entity> = entity
            .get::<ModalBarriers>()
            .map(|barriers| barriers.iter().collect())
            .unwrap_or_default();
        for barrier in barriers {
            if let Ok(mut barrier) = world.get_entity_mut(barrier) {
                barrier.insert(GlobalZIndex(BARRIER_Z - step));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::{app::StatesPlugin, state::StateTransition};
    use panoply_core::GameMode;

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, ScreenPlugin))
            .init_resource::<InputFocus>()
            .insert_state(GameMode::Play)
            .add_sub_state::<GameScreen>();
        app
    }

    fn screen(app: &mut App) -> GameScreen {
        app.world_mut().flush();
        app.world_mut().run_schedule(StateTransition);
        *app.world().resource::<State<GameScreen>>().get()
    }

    fn z(app: &App, entity: Entity) -> i32 {
        app.world()
            .get::<GlobalZIndex>(entity)
            .map_or(DIALOG_Z, |z| z.0)
    }

    #[test]
    fn a_replacing_screen_outlasts_the_one_it_replaced() {
        let mut app = app();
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

    #[test]
    fn a_screen_over_another_returns_to_it_and_to_its_focus() {
        let mut app = app();
        let menu = app
            .world_mut()
            .spawn(ScreenDialog(GameScreen::CharacterMenu))
            .id();
        let button = app.world_mut().spawn(ChildOf(menu)).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(button, FocusCause::Navigated);
        app.world_mut().run_schedule(PostUpdate);
        let reader = app.world_mut().spawn(ScreenDialog(GameScreen::Reader)).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(reader, FocusCause::Navigated);
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(screen(&mut app), GameScreen::Reader);
        assert_eq!(z(&app, menu), DIALOG_Z - 2);

        app.world_mut().despawn(reader);
        assert_eq!(screen(&mut app), GameScreen::CharacterMenu);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
        assert_eq!(z(&app, menu), DIALOG_Z);
    }

    #[test]
    fn a_reset_closes_every_screen() {
        let mut app = app();
        for open in [GameScreen::CharacterMenu, GameScreen::Reader] {
            app.world_mut().spawn(ScreenDialog(open));
        }
        assert_eq!(screen(&mut app), GameScreen::Reader);
        app.world_mut().trigger(ResetWorld);
        assert_eq!(screen(&mut app), GameScreen::None);
        assert!(app.world().resource::<ScreenStack>().0.is_empty());
    }

    #[test]
    fn a_screen_over_one_fading_out_returns_to_none() {
        let mut app = app();
        let menu = app
            .world_mut()
            .spawn((
                ScreenDialog(GameScreen::SystemMenu),
                DialogTransition::closing(),
            ))
            .id();
        let confirmation = app
            .world_mut()
            .spawn(ScreenDialog(GameScreen::QuitConfirmation))
            .id();
        assert_eq!(screen(&mut app), GameScreen::QuitConfirmation);
        app.world_mut().despawn(confirmation);
        assert_eq!(screen(&mut app), GameScreen::None);
        app.world_mut().despawn(menu);
        assert_eq!(screen(&mut app), GameScreen::None);
    }
}
