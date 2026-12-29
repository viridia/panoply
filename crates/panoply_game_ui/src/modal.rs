//! Panoply's fork of `bevy_ui_widgets`' modal (D155), the prototype for the upstream changes in
//! X162: the barrier is not the dialog's ancestor but hangs off it by [`ModalBarrierOf`], and the
//! dialog handles Escape and the barrier's clicks itself, so both meet the owner's `RequestClose`
//! observer on the dialog. Bevy's `RequestClose` is reused.
//!
//! A dialog is a UI root sized to the game's view, so that it lays out the same against any target
//! and can be drawn offscreen while it animates (`transition`); it centres its frame. Its barrier
//! is a root of its own over the view, which stays in the window, unscaled, blocking clicks while
//! the frame shrinks.

use bevy::{
    input::keyboard::KeyboardInput,
    input_focus::{tab_navigation::TabGroup, AcquireFocus, FocusedInput},
    picking::events::PointerPress,
    prelude::*,
    ui::UiSystems,
    ui_widgets::RequestClose,
    window::PrimaryWindow,
};
use panoply_core::ViewportInset;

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
            .add_observer(keep_focus)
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

/// A press inside the dialog on nothing that takes focus leaves focus where it was. Reaching the
/// window, it would clear focus, and Escape would no longer reach the dialog.
fn keep_focus(mut acquire: On<AcquireFocus>, dialogs: Query<(), With<ModalDialog>>) {
    if dialogs.contains(acquire.event_target()) {
        acquire.propagate(false);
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

/// Keeps each dialog over the game's view, in pixels, so that it centres its frame there and lays
/// out the same in the window and offscreen; and each barrier over the view, so the editor's
/// panel stays undimmed and in reach.
fn size_dialogs(
    windows: Query<&Window, With<PrimaryWindow>>,
    inset: Option<Res<ViewportInset>>,
    mut dialogs: Query<&mut Node, (With<ModalDialog>, Without<ModalBarrierOf>)>,
    mut barriers: Query<&mut Node, With<ModalBarrierOf>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let none = ViewportInset::default();
    let inset = inset.as_deref().unwrap_or(&none);
    let (left, top) = (px(inset.left), px(inset.top));
    let width = px((window.width() - inset.left - inset.right).max(0.));
    let height = px((window.height() - inset.top - inset.bottom).max(0.));
    for mut node in &mut dialogs {
        if node.left != left || node.top != top || node.width != width || node.height != height {
            node.left = left;
            node.top = top;
            node.width = width;
            node.height = height;
        }
    }
    let (right, bottom) = (px(inset.right), px(inset.bottom));
    for mut node in &mut barriers {
        if node.left != left || node.top != top || node.right != right || node.bottom != bottom {
            node.left = left;
            node.top = top;
            node.right = right;
            node.bottom = bottom;
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::input_focus::{FocusCause, InputFocus, InputFocusPlugin};

    use super::*;

    #[test]
    fn a_press_on_nothing_in_a_dialog_keeps_focus() {
        let mut app = App::new();
        app.add_plugins((InputFocusPlugin, ModalPlugin));
        let window = app.world_mut().spawn(Window::default()).id();
        let dialog = app.world_mut().spawn(ModalDialog).id();
        let [button, blank] = [0, 1].map(|_| app.world_mut().spawn(ChildOf(dialog)).id());
        let outside = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(button, FocusCause::Navigated);
        for (pressed, focused) in [(blank, Some(button)), (outside, None)] {
            app.world_mut().trigger(AcquireFocus {
                focused_entity: pressed,
                window,
            });
            assert_eq!(app.world().resource::<InputFocus>().get(), focused);
        }
    }
}
