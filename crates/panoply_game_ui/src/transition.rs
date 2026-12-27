//! A modal dialog fades and scales as it opens and closes, drawn as one picture through a
//! [`CompositeLayer`] while it animates, directly at rest.
//!
//! Opening spends a frame hidden, laying out, so the layer can measure it. A dialog asked to close
//! is closing, a state apart from exited: it keeps focus, and its barrier keeps clicks from the
//! game, until the animation ends and it despawns.
//!
//! A dialog covered by another fades out the same way but is only hidden, still laid out, so that
//! it keeps its scroll position and all else it holds for when it is uncovered.

use bevy::{
    ecs::system::EntityCommands,
    input_focus::{FocusCause, InputFocus},
    prelude::*,
};

use crate::{composite::CompositeLayer, modal::ModalBarriers};

/// How long opening takes, in seconds.
const OPEN_SECS: f32 = 0.18;
/// How long closing takes, from fully open, in seconds.
const CLOSE_SECS: f32 = 0.14;
/// A dialog's usual scale when it starts to open, and as it finishes closing.
const START_SCALE: f32 = 0.92;

/// Makes a modal dialog open and close by fading and scaling. Spawn the dialog and its barriers
/// hidden; the transition shows them.
#[derive(Component, Clone, Reflect)]
#[reflect(Component, Clone, Default)]
pub struct DialogTransition {
    /// The dialog's scale when it starts to open, and as it finishes closing; 1 only fades it.
    pub start_scale: f32,
    /// Whether opening moves focus to the dialog's [`DialogStart`], warning if it has none. Off for
    /// a dialog that keeps focus on itself, its contents coming and going, as the conversation's
    /// options do.
    pub focus_start: bool,
    phase: Phase,
    /// From 0, closed, to 1, open.
    progress: f32,
    /// Whether focus has moved inside, which waits until its contents are visible, so that no key
    /// presses a button not yet shown.
    focused: bool,
}

/// Marks the widget a dialog's focus starts on as it opens: the safe choice, such as Cancel, so
/// that a stray Enter does no harm.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Clone, Default)]
pub struct DialogStart;

impl DialogTransition {
    /// Whether the dialog has been asked to close and is fading out.
    pub fn is_closing(&self) -> bool {
        self.phase == Phase::Closing
    }

    /// A transition already closing, for tests.
    #[cfg(test)]
    pub(crate) fn closing() -> Self {
        Self {
            phase: Phase::Closing,
            ..default()
        }
    }
}

impl Default for DialogTransition {
    fn default() -> Self {
        Self {
            start_scale: START_SCALE,
            focus_start: true,
            phase: Phase::default(),
            progress: 0.,
            focused: false,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Debug, Reflect)]
enum Phase {
    /// Hidden for a frame while it lays out.
    #[default]
    Laying,
    Opening,
    Open,
    Closing,
    /// Fading out under another dialog.
    Covering,
    /// Hidden under another dialog.
    Covered,
}

pub(crate) struct TransitionPlugin;

impl Plugin for TransitionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (show_laid_out, animate).chain());
    }
}

/// Starts opening each dialog once it has been laid out.
fn show_laid_out(
    mut dialogs: Query<(
        Entity,
        &mut DialogTransition,
        &ComputedNode,
        Option<&ModalBarriers>,
    )>,
    mut barriers: Query<&mut Visibility, Without<DialogTransition>>,
    mut commands: Commands,
) {
    for (dialog, mut transition, node, dialog_barriers) in &mut dialogs {
        if transition.phase != Phase::Laying || node.size == Vec2::ZERO {
            continue;
        }
        transition.phase = Phase::Opening;
        transition.progress = 0.;
        for barrier in dialog_barriers.into_iter().flat_map(|b| b.iter()) {
            if let Ok(mut visibility) = barriers.get_mut(barrier) {
                *visibility = Visibility::Inherited;
            }
        }
        commands.entity(dialog).insert(CompositeLayer {
            active: true,
            opacity: 0.,
            scale: transition.start_scale,
        });
    }
}

/// Advances opening and closing dialogs, despawning those that have closed.
fn animate(
    time: Res<Time<Real>>,
    mut dialogs: Query<(
        Entity,
        &mut DialogTransition,
        &mut CompositeLayer,
        &mut Visibility,
    )>,
    children: Query<&Children>,
    starts: Query<&InheritedVisibility, With<DialogStart>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (dialog, mut transition, mut layer, mut visibility) in &mut dialogs {
        match transition.phase {
            Phase::Opening => {
                // Shown a frame after the layer went offscreen, so never drawn directly before.
                visibility.set_if_neq(Visibility::Inherited);
                if transition.focus_start && !transition.focused {
                    let start = children
                        .iter_descendants(dialog)
                        .find(|&entity| starts.get(entity).is_ok_and(|shown| shown.get()));
                    if let Some(start) = start {
                        focus.set(start, FocusCause::Navigated);
                        transition.focused = true;
                    }
                }
                transition.progress = (transition.progress + dt / OPEN_SECS).min(1.);
                if transition.progress == 1. {
                    transition.phase = Phase::Open;
                    layer.active = false;
                    if transition.focus_start && !transition.focused {
                        warn!("Nothing to focus in modal dialog {dialog}");
                    }
                }
            }
            Phase::Closing => {
                transition.progress = (transition.progress - dt / CLOSE_SECS).max(0.);
                if transition.progress == 0. {
                    commands.entity(dialog).despawn();
                    continue;
                }
            }
            Phase::Covering => {
                transition.progress = (transition.progress - dt / CLOSE_SECS).max(0.);
                if transition.progress == 0. {
                    transition.phase = Phase::Covered;
                    visibility.set_if_neq(Visibility::Hidden);
                    layer.active = false;
                }
            }
            Phase::Laying | Phase::Open | Phase::Covered => continue,
        }
        // One curve both ways: run backwards, it starts slowly and leaves quickly.
        let eased = EaseFunction::CubicOut.sample_clamped(transition.progress);
        layer.opacity = eased;
        layer.scale = transition.start_scale.lerp(1., eased);
    }
}

/// Closes a dialog, in place of despawning it.
pub trait CloseDialogExt {
    /// Starts the dialog's closing transition, or despawns at once a dialog with none, or one not
    /// yet shown. Closing again does nothing.
    fn close_dialog(&mut self) -> &mut Self;
}

impl CloseDialogExt for EntityCommands<'_> {
    fn close_dialog(&mut self) -> &mut Self {
        self.queue(close)
    }
}

fn close(mut entity: EntityWorldMut) {
    let Some(mut transition) = entity.get_mut::<DialogTransition>() else {
        entity.despawn();
        return;
    };
    match transition.phase {
        Phase::Laying | Phase::Covered => {
            entity.despawn();
            return;
        }
        Phase::Closing => return,
        Phase::Opening | Phase::Covering => transition.phase = Phase::Closing,
        Phase::Open => {
            transition.phase = Phase::Closing;
            if let Some(mut layer) = entity.get_mut::<CompositeLayer>() {
                layer.active = true;
            }
        }
    }
    // Focus stays in the dialog, so keys stay trapped there, but leaves its buttons, so none is
    // activated a second time while it closes.
    let dialog = entity.id();
    entity.world_scope(|world| {
        world
            .resource_mut::<InputFocus>()
            .set(dialog, FocusCause::Navigated);
    });
}

/// Fades a dialog out and hides it, as another opens over it. Does nothing to one closing, not yet
/// shown, or with no transition.
pub(crate) fn cover(mut dialog: EntityWorldMut) {
    let Some(mut transition) = dialog.get_mut::<DialogTransition>() else {
        return;
    };
    if matches!(transition.phase, Phase::Opening | Phase::Open) {
        transition.phase = Phase::Covering;
        if let Some(mut layer) = dialog.get_mut::<CompositeLayer>() {
            layer.active = true;
        }
    }
}

/// Fades a covered dialog back in, from wherever its fade had reached.
pub(crate) fn uncover(mut dialog: EntityWorldMut) {
    let Some(mut transition) = dialog.get_mut::<DialogTransition>() else {
        return;
    };
    if matches!(transition.phase, Phase::Covering | Phase::Covered) {
        transition.phase = Phase::Opening;
        if let Some(mut layer) = dialog.get_mut::<CompositeLayer>() {
            layer.active = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState,
        },
        input_focus::FocusedInput,
        ui_widgets::RequestClose,
    };

    use super::*;
    use crate::{modal::ModalPlugin, ModalBarrierOf, ModalDialog};

    /// Dialogs that received `RequestClose`.
    #[derive(Resource, Default)]
    struct Closes(Vec<Entity>);

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((ModalPlugin, TransitionPlugin))
            .init_resource::<InputFocus>()
            .init_resource::<Time<Real>>()
            .init_resource::<Closes>()
            .add_observer(|close: On<RequestClose>, mut closes: ResMut<Closes>| {
                closes.0.push(close.event_target());
            });
        app
    }

    fn dialog(app: &mut App, phase: Phase) -> Entity {
        app.world_mut()
            .spawn((
                ModalDialog,
                DialogTransition {
                    phase,
                    progress: if phase == Phase::Open { 1. } else { 0.5 },
                    focused: phase == Phase::Open,
                    ..default()
                },
                CompositeLayer::default(),
                Visibility::Inherited,
            ))
            .id()
    }

    fn close_now(app: &mut App, entity: Entity) {
        app.world_mut().commands().entity(entity).close_dialog();
        app.world_mut().flush();
    }

    fn phase(app: &App, entity: Entity) -> Phase {
        app.world().get::<DialogTransition>(entity).unwrap().phase
    }

    #[test]
    fn closing_without_a_transition_despawns_at_once() {
        let mut app = app();
        let plain = app.world_mut().spawn(ModalDialog).id();
        close_now(&mut app, plain);
        assert!(app.world().get_entity(plain).is_err());
    }

    #[test]
    fn closing_before_shown_despawns_at_once() {
        let mut app = app();
        let laying = dialog(&mut app, Phase::Laying);
        close_now(&mut app, laying);
        assert!(app.world().get_entity(laying).is_err());
    }

    #[test]
    fn closing_an_open_dialog_sends_it_offscreen_and_takes_focus_from_its_buttons() {
        let mut app = app();
        let open = dialog(&mut app, Phase::Open);
        let button = app.world_mut().spawn(ChildOf(open)).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(button, FocusCause::Navigated);
        close_now(&mut app, open);
        assert_eq!(phase(&app, open), Phase::Closing);
        assert!(app.world().get::<CompositeLayer>(open).unwrap().active);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(open));
    }

    #[test]
    fn closing_while_opening_reverses_and_closing_again_does_nothing() {
        let mut app = app();
        let opening = dialog(&mut app, Phase::Opening);
        close_now(&mut app, opening);
        assert_eq!(phase(&app, opening), Phase::Closing);
        close_now(&mut app, opening);
        assert_eq!(phase(&app, opening), Phase::Closing);
        assert_eq!(
            app.world()
                .get::<DialogTransition>(opening)
                .unwrap()
                .progress,
            0.5
        );
    }

    #[test]
    fn a_closed_dialog_despawns_with_its_barrier() {
        let mut app = app();
        let closing = dialog(&mut app, Phase::Closing);
        let barrier = app
            .world_mut()
            .spawn((ModalBarrierOf(closing), BackgroundColor(Color::BLACK)))
            .id();
        let mut time = app.world_mut().resource_mut::<Time<Real>>();
        // The first update starts the clock.
        time.update_with_duration(Duration::ZERO);
        time.update_with_duration(Duration::from_secs_f32(CLOSE_SECS));
        app.update();
        assert!(app.world().get_entity(closing).is_err());
        assert!(app.world().get_entity(barrier).is_err());
    }

    #[test]
    fn a_covered_dialog_hides_and_shows_again_when_uncovered() {
        let mut app = app();
        let menu = dialog(&mut app, Phase::Open);
        app.world_mut().commands().entity(menu).queue(cover);
        app.world_mut().flush();
        assert_eq!(phase(&app, menu), Phase::Covering);
        let mut time = app.world_mut().resource_mut::<Time<Real>>();
        time.update_with_duration(Duration::ZERO);
        time.update_with_duration(Duration::from_secs_f32(OPEN_SECS));
        app.update();
        assert_eq!(phase(&app, menu), Phase::Covered);
        assert_eq!(
            app.world().get::<Visibility>(menu),
            Some(&Visibility::Hidden)
        );
        assert!(!app.world().get::<CompositeLayer>(menu).unwrap().active);

        app.world_mut().commands().entity(menu).queue(uncover);
        app.world_mut().flush();
        app.update();
        assert_eq!(phase(&app, menu), Phase::Open);
        assert_eq!(
            app.world().get::<Visibility>(menu),
            Some(&Visibility::Inherited)
        );
    }

    #[test]
    fn escape_inside_a_dialog_asks_it_to_close() {
        let mut app = app();
        let open = dialog(&mut app, Phase::Open);
        let button = app.world_mut().spawn(ChildOf(open)).id();
        // A window, since the traversal reads `Window`, which must be registered.
        let window = app.world_mut().spawn(Window::default()).id();
        app.world_mut().trigger(FocusedInput::new(
            button,
            KeyboardInput {
                key_code: KeyCode::Escape,
                logical_key: Key::Escape,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            },
            window,
        ));
        app.update();
        assert_eq!(app.world().resource::<Closes>().0, [open]);
    }
}
