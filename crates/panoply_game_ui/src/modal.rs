//! Panoply's fork of `bevy_ui_widgets`' modal (D155), the prototype for the upstream changes in
//! X162: the barrier is not the dialog's ancestor but hangs off it by [`ModalBarrierOf`], and the
//! dialog handles Escape and the barrier's clicks itself, so both meet the owner's `RequestClose`
//! observer on the dialog. Bevy's `RequestClose` is reused.
//!
//! A dialog is a UI root sized to the window, so that it lays out the same against any target and
//! can be drawn offscreen while it animates (`transition`); it centres its frame. Its barrier is a
//! root of its own, which stays in the window, unscaled, blocking clicks while the frame shrinks.

use bevy::{
    input::keyboard::KeyboardInput,
    input_focus::{
        tab_navigation::{NavAction, TabGroup, TabNavigation, TabNavigationError},
        FocusCause, FocusedInput, InputFocus,
    },
    picking::events::PointerPress,
    prelude::*,
    ui::UiSystems,
    ui_widgets::RequestClose,
    window::PrimaryWindow,
};

/// A modal dialog's root. Unlike Bevy's, it carries no `Dialog`, whose stack would take it for a
/// floating window and set its z.
#[derive(Component, Debug, Reflect, Clone, Default)]
#[require(TabGroup { order: 0, modal: true })]
#[reflect(Component, Clone, Default)]
pub struct ModalDialog;

/// The barrier that covers the window behind a dialog, dimming it and taking the clicks outside
/// the dialog, which close it.
#[derive(Component, Debug, Clone)]
#[relationship(relationship_target = ModalBarriers)]
pub struct ModalBarrierOf(pub Entity);

/// A dialog's barriers, which despawn with it.
#[derive(Component, Debug, Default)]
#[relationship_target(relationship = ModalBarrierOf, linked_spawn)]
pub struct ModalBarriers(Vec<Entity>);

pub(crate) struct ModalPlugin;

impl Plugin for ModalPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_press)
            .add_observer(on_escape)
            .add_systems(PostUpdate, size_dialogs.before(UiSystems::Prepare));
    }
}

/// A press on a barrier asks its dialog to close; one inside the dialog goes no further.
fn on_press(
    mut press: On<PointerPress>,
    barriers: Query<&ModalBarrierOf>,
    dialogs: Query<(), With<ModalDialog>>,
    mut commands: Commands,
) {
    let target = press.event_target();
    if let Ok(barrier) = barriers.get(target) {
        press.propagate(false);
        commands.trigger(RequestClose { source: barrier.0 });
    } else if dialogs.contains(target) {
        press.propagate(false);
    }
}

/// Escape, bubbled up from what has focus inside the dialog, asks it to close.
fn on_escape(
    mut input: On<FocusedInput<KeyboardInput>>,
    dialogs: Query<(), With<ModalDialog>>,
    mut commands: Commands,
) {
    let dialog = input.event_target();
    let key = &input.event().input;
    if dialogs.contains(dialog) && !key.repeat && key.key_code == KeyCode::Escape {
        input.propagate(false);
        commands.trigger(RequestClose { source: dialog });
    }
}

/// Keeps each dialog the window's logical size, in pixels, so that it centres its frame and lays
/// out the same in the window and offscreen.
fn size_dialogs(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut dialogs: Query<&mut Node, With<ModalDialog>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let (width, height) = (px(window.width()), px(window.height()));
    for mut node in &mut dialogs {
        if node.width != width || node.height != height {
            node.width = width;
            node.height = height;
        }
    }
}

/// Focuses the dialog's last focusable, as Bevy's modal does, without making focus visible (X57).
/// Finds nothing until the dialog's contents are visible, as tab navigation skips hidden entities.
pub(crate) fn focus_last(
    dialog: Entity,
    navigation: &TabNavigation,
    focus: &mut InputFocus,
) -> Result<(), TabNavigationError> {
    let next = navigation.initialize(dialog, NavAction::Last)?;
    focus.set(next, FocusCause::Navigated);
    Ok(())
}
