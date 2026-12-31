//! The conversation's screen, taking play's bottom stack: the line spoken on a speech card, which a
//! click skips, and right of it, a moment after a reply's last line, the options
//! ([dialogue.md](../../../docs/dialogue.md), Screen): each its icon and caption, growing under the
//! pointer, dimmed once chosen, the focus ring on its icon. They fade in, and take no input until
//! they have. Escape and a click outside then choose the way out, the last option.

use bevy::{
    input_focus::{
        tab_navigation::TabIndex, FocusCause, InputFocus, InputFocusVisible, IsFocused,
        IsFocusedHelper,
    },
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    ui::{auto_directional_navigation::AutoDirectionalNavigation, InteractionDisabled},
    ui_widgets::{Activate, Button, RequestClose},
};
use panoply_actors::{Actor, WorldCursors};
use panoply_core::{GameScreen, GAME_UI_FONT};
use panoply_exemplar::{Exemplar, DEFAULT_INTERACTION_CURSOR};
use panoply_game_ui::{
    speech_card, styles::StackDialogStyle, CloseDialogExt, ScreenDialog, SpeechCard, SpokenLine,
};
use panoply_saga::SagaHost;

use crate::{
    choose, choose_exit, format::icon_path, pacing::ReadingClock, ConversationChanged,
    ConversationEnded, OpenConversation,
};

/// The dialog's root.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationDialog;

/// The column of options, emptied when the conversation changes and filled again a moment after a
/// reply's last line is shown.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationContents {
    built: bool,
    /// The seconds still to wait, once the card shows its line in full, before the options show.
    options_in: Option<f32>,
    /// The options' alpha while they fade in, from 0 to 1; none once they have, or before.
    fade: Option<f32>,
}

/// The card the speaker's lines show on, which stays while the conversation changes, so a line
/// fades out before the next fades in.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationCard;

/// An option's row, listed at `index`.
#[derive(Component, Default, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct OptionButton {
    pub index: usize,
    /// Chosen before, so shown dimmed.
    pub chosen: bool,
}

/// A part of an option's row, coloured by the fade and by whether the option was chosen.
#[derive(Component, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component)]
enum OptionPart {
    Icon,
    Caption,
}

/// An option's growth under the pointer.
#[derive(Component, Default, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
struct OptionGrowth {
    hovered: bool,
    /// From 1 to [`HOVER_SCALE`].
    scale: f32,
}

/// Between the card and the options.
const CARD_GAP: f32 = 24.;
/// How long the options wait after a reply's last line has faded in, in seconds, so the line is
/// read before the choice.
const OPTIONS_DELAY: f32 = 0.5;
/// How long the options take to fade in, in seconds, as a line does.
const FADE_SECS: f32 = 0.2;

const ICON_SIZE: f32 = 26.;
const ICON_GAP: f32 = 8.;
const CAPTION_SIZE: f32 = 20.;
/// A pale green-white, as faery's, and greyer once chosen.
const CAPTION_COLOR: Color = Color::srgb(0.93, 0.96, 0.88);
const CHOSEN_CAPTION_COLOR: Color = Color::srgb(0.62, 0.68, 0.6);
const CHOSEN_ICON_ALPHA: f32 = 0.6;
const SHADOW_COLOR: Color = Color::srgba(0., 0., 0., 0.75);
const SHADOW_OFFSET: Vec2 = Vec2::new(0., 2.);
const FOCUS_COLOR: Color = Color::WHITE;
/// An option's scale under the pointer, and how fast it grows to it, in scale per second.
const HOVER_SCALE: f32 = 1.08;
const GROWTH_RATE: f32 = 0.8;

pub(crate) struct ConversationScreenPlugin;

impl Plugin for ConversationScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(conversation_changed)
            .add_observer(conversation_ended)
            .add_systems(
                Update,
                (build_contents, show_options, fade_options, grow_options).chain(),
            )
            .add_systems(PostUpdate, show_option_focus.run_if(option_focus_changed));
    }
}

/// Opens the dialog for a conversation, or has its contents rebuilt.
fn conversation_changed(
    _changed: On<ConversationChanged>,
    dialogs: Query<(), With<ConversationDialog>>,
    mut contents: Query<&mut ConversationContents>,
    mut commands: Commands,
) {
    if dialogs.is_empty() {
        commands.spawn_scene(dialog());
    }
    for mut contents in &mut contents {
        contents.built = false;
    }
}

fn conversation_ended(
    _ended: On<ConversationEnded>,
    dialogs: Query<Entity, With<ConversationDialog>>,
    mut commands: Commands,
) {
    for dialog in &dialogs {
        commands.entity(dialog).close_dialog();
    }
}

fn dialog() -> impl Scene {
    bsn! {
        @StackDialogStyle {
            @contents: {Box::new(contents()) as Box<dyn SceneList>},
        }
        #Conversation
        ConversationDialog
        ScreenDialog({GameScreen::Conversation})
        on(close_requested)
    }
}

/// Two halves: the card, against the centre, and the options. Each takes the clicks over it, so
/// only a click beside them chooses the way out.
fn contents() -> impl SceneList {
    bsn_list! {
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            justify_content: JustifyContent::FlexEnd,
            margin: UiRect::right(px(CARD_GAP / 2.)),
        }
        Children [
            @speech_card()
            #ConversationCard
            ConversationCard
            // Unlike a remark's, it takes the pointer, for a click to skip its line.
            Pickable
            on(card_clicked)
        ]
        --
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: px(6),
            margin: UiRect::left(px(CARD_GAP / 2.)),
        }
        ConversationContents
    }
}

/// Puts the line spoken on the card and empties the column, which, with a reply's last line, waits
/// to show the options. Focus goes back to the dialog, since the option that had it, as the one
/// just clicked, goes with the old contents, and Escape reaches the dialog only from what has
/// focus inside it.
fn build_contents(
    mut contents: Query<(Entity, &mut ConversationContents)>,
    mut cards: Query<&mut SpeechCard, With<ConversationCard>>,
    dialogs: Query<Entity, With<ConversationDialog>>,
    actors: Query<&Actor>,
    exemplars: Res<Assets<Exemplar>>,
    open: Option<Res<OpenConversation>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let Some(open) = open else {
        return;
    };
    for (entity, mut built) in &mut contents {
        if built.built {
            continue;
        }
        built.built = true;
        built.options_in = (!open.goes_on()).then_some(OPTIONS_DELAY);
        built.fade = None;
        if let Ok(dialog) = dialogs.single() {
            focus.set(dialog, FocusCause::Navigated);
        }
        let speaker = actors
            .get(open.speaker)
            .ok()
            .and_then(|actor| Exemplar::display_name_of(&exemplars, &actor.exemplar))
            .unwrap_or_default();
        for mut card in &mut cards {
            card.line = open.spoken().map(|text| SpokenLine {
                speaker: speaker.clone(),
                text: text.into(),
            });
        }
        commands.entity(entity).despawn_related::<Children>();
    }
}

/// Fills the column with a row per option, once the card shows the reply's last line in full and
/// the delay after it has passed. The rows start transparent and disabled, for the fade.
fn show_options(
    mut contents: Query<(Entity, &mut ConversationContents)>,
    cards: Query<&SpeechCard, With<ConversationCard>>,
    open: Option<Res<OpenConversation>>,
    time: Res<Time<Real>>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
) {
    let Some(open) = open else {
        return;
    };
    if !cards.iter().all(SpeechCard::is_settled) {
        return;
    }
    for (entity, mut built) in &mut contents {
        let Some(wait) = built.options_in.as_mut() else {
            continue;
        };
        *wait -= time.delta_secs();
        if *wait > 0. {
            continue;
        }
        built.options_in = None;
        built.fade = Some(0.);
        for (index, shown) in open.options.iter().enumerate() {
            let caption = shown.option.caption.clone().unwrap_or_default();
            let icon = asset_server.load(icon_path(&shown.option.icon));
            commands
                .spawn((
                    // Named by place, for plans to click.
                    Name::new(format!("Option{index}")),
                    ChildOf(entity),
                    // A row takes its caption's whole length unless it is limited, so a long one
                    // would run off the screen rather than wrap. The limit leaves room to grow
                    // under the pointer.
                    Node {
                        align_items: AlignItems::FlexStart,
                        column_gap: px(ICON_GAP),
                        max_width: percent(100. / HOVER_SCALE),
                        ..default()
                    },
                    OptionButton {
                        index,
                        chosen: shown.chosen,
                    },
                    Button,
                    InteractionDisabled,
                    TabIndex(0),
                    AutoDirectionalNavigation::default(),
                    OptionGrowth {
                        hovered: false,
                        scale: 1.,
                    },
                    UiTransform::IDENTITY,
                ))
                .observe(option_chosen)
                .observe(option_over)
                .observe(option_out)
                .with_children(|row| {
                    row.spawn((
                        ImageNode::new(icon).with_color(Color::NONE),
                        Node {
                            width: px(ICON_SIZE),
                            height: px(ICON_SIZE),
                            flex_shrink: 0.,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        // Colourless until focus shows, so showing it changes a colour, not the
                        // archetype.
                        Outline {
                            width: px(2),
                            offset: px(1),
                            color: Color::NONE,
                        },
                        OptionPart::Icon,
                        Pickable::IGNORE,
                    ));
                    row.spawn((
                        Name::new("Caption"),
                        Text(caption),
                        TextFont {
                            font: FontSource::Family(GAME_UI_FONT.into()),
                            font_size: FontSize::Px(CAPTION_SIZE),
                            ..default()
                        },
                        TextColor(Color::NONE),
                        TextShadow {
                            offset: SHADOW_OFFSET,
                            color: Color::NONE,
                        },
                        OptionPart::Caption,
                        Pickable::IGNORE,
                    ));
                });
        }
    }
}

/// Fades the options in, then lets them take input, the hand over them and focus on the first.
fn fade_options(
    mut contents: Query<(&mut ConversationContents, &Children)>,
    buttons: Query<(Entity, &OptionButton, &Children)>,
    mut parts: Query<(
        &OptionPart,
        Option<&mut ImageNode>,
        Option<&mut TextColor>,
        Option<&mut TextShadow>,
    )>,
    time: Res<Time<Real>>,
    cursors: Res<WorldCursors>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    for (mut built, rows) in &mut contents {
        let Some(alpha) = built.fade.as_mut() else {
            continue;
        };
        *alpha = (*alpha + time.delta_secs() / FADE_SECS).min(1.);
        let alpha = *alpha;
        for (row, button, row_parts) in rows.iter().filter_map(|row| buttons.get(row).ok()) {
            for &part in row_parts {
                let Ok((part, image, color, shadow)) = parts.get_mut(part) else {
                    continue;
                };
                match part {
                    OptionPart::Icon => {
                        if let Some(mut image) = image {
                            let base = if button.chosen { CHOSEN_ICON_ALPHA } else { 1. };
                            image.color = Color::WHITE.with_alpha(base * alpha);
                        }
                    }
                    OptionPart::Caption => {
                        if let Some(mut color) = color {
                            let base = if button.chosen {
                                CHOSEN_CAPTION_COLOR
                            } else {
                                CAPTION_COLOR
                            };
                            color.0 = base.with_alpha(alpha);
                        }
                        // At the cube, as the card's, so it does not show through the glyphs.
                        if let Some(mut shadow) = shadow {
                            shadow.color =
                                SHADOW_COLOR.with_alpha(SHADOW_COLOR.alpha() * alpha.powi(3));
                        }
                    }
                }
            }
            if alpha == 1. {
                commands
                    .entity(row)
                    .remove::<InteractionDisabled>()
                    .insert(cursors.get(DEFAULT_INTERACTION_CURSOR).clone());
                if button.index == 0 {
                    focus.set(row, FocusCause::Navigated);
                }
            }
        }
        if alpha == 1. {
            built.fade = None;
        }
    }
}

fn option_over(mut over: On<PointerOver>, mut growths: Query<&mut OptionGrowth>) {
    if let Ok(mut growth) = growths.get_mut(over.event_target()) {
        over.propagate(false);
        growth.hovered = true;
    }
}

fn option_out(mut out: On<PointerOut>, mut growths: Query<&mut OptionGrowth>) {
    if let Ok(mut growth) = growths.get_mut(out.event_target()) {
        out.propagate(false);
        growth.hovered = false;
    }
}

/// Grows an option under the pointer and shrinks it back after, from its left edge, as a
/// `UiTransform` scales about the centre.
fn grow_options(
    mut options: Query<(&mut OptionGrowth, &mut UiTransform, &ComputedNode)>,
    time: Res<Time<Real>>,
) {
    let step = time.delta_secs() * GROWTH_RATE;
    for (mut growth, mut transform, node) in &mut options {
        let target = if growth.hovered { HOVER_SCALE } else { 1. };
        if growth.scale == target {
            continue;
        }
        growth.scale = match growth.scale < target {
            true => (growth.scale + step).min(target),
            false => (growth.scale - step).max(target),
        };
        let width = node.size.x * node.inverse_scale_factor;
        *transform = UiTransform {
            translation: Val2::px(width * (growth.scale - 1.) / 2., 0.),
            scale: Vec2::splat(growth.scale),
            ..UiTransform::IDENTITY
        };
    }
}

/// Draws the ring on the icon of the option focus is visible on, and clears the others'.
fn show_option_focus(
    helper: IsFocusedHelper,
    buttons: Query<(Entity, &Children), With<OptionButton>>,
    mut icons: Query<(&OptionPart, &mut Outline)>,
) {
    for (button, parts) in &buttons {
        let color = if helper.is_focus_visible(button) {
            FOCUS_COLOR
        } else {
            Color::NONE
        };
        for &part in parts {
            let Ok((part, mut outline)) = icons.get_mut(part) else {
                continue;
            };
            if *part == OptionPart::Icon && outline.color != color {
                outline.color = color;
            }
        }
    }
}

/// Whether the rings may need redrawing.
fn option_focus_changed(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    added: Query<(), Added<OptionButton>>,
) -> bool {
    focus.is_changed() || visible.is_changed() || !added.is_empty()
}

/// Chooses the option, unless it is still fading in: the gamepad's south button activates what has
/// focus without asking the button.
fn option_chosen(
    activate: On<Activate>,
    buttons: Query<&OptionButton, Without<InteractionDisabled>>,
    mut commands: Commands,
) {
    let Ok(&OptionButton { index, .. }) = buttons.get(activate.event_target()) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let host = world.resource::<SagaHost>().clone();
        choose(world, host.get(), index);
    });
}

/// A click on the card skips its line, if the conversation goes on from it, by running out its
/// clock.
fn card_clicked(mut click: On<PointerClick>, mut clock: ResMut<ReadingClock>) {
    click.propagate(false);
    if click.button == PointerButton::Primary {
        clock.0 = 0.;
    }
}

/// Escape or a click outside chooses the way out, the last option, which a set's option may have
/// taken; only once the options take input, as choosing one does. While the conversation goes on
/// from a line by itself, Escape never gets here: it is a guess at the skip key (`SkipGuesses`).
fn close_requested(
    _close: On<RequestClose>,
    options: Query<(), (With<OptionButton>, Without<InteractionDisabled>)>,
    mut commands: Commands,
) {
    if options.is_empty() {
        return;
    }
    commands.queue(|world: &mut World| {
        let host = world.resource::<SagaHost>().clone();
        choose_exit(world, host.get());
    });
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use panoply_saga::{SagaHostBuilder, SagaPlugin};

    use super::*;
    use crate::{
        controller::tests::{host, speaker, BASE},
        open_conversation,
    };

    /// The rows show disabled, and one still fading in is not chosen, however it is activated.
    #[test]
    fn an_option_fading_in_is_not_chosen() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), SagaPlugin))
            .init_asset::<Image>()
            .insert_resource(SagaHostBuilder(host()));
        app.finish();
        let world = app.world_mut();
        let saga = world.resource::<SagaHost>().clone();
        let guard = speaker(world, saga.get(), &[BASE]);
        assert!(open_conversation(world, saga.get(), guard));
        world.spawn(ConversationContents {
            built: true,
            options_in: Some(0.),
            fade: None,
        });
        world.run_system_once(show_options).unwrap();

        let rows: Vec<(Entity, usize, bool)> = world
            .query::<(Entity, &OptionButton, Has<InteractionDisabled>)>()
            .iter(world)
            .map(|(row, button, disabled)| (row, button.index, disabled))
            .collect();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|&(.., disabled)| disabled));
        let row = rows.iter().find(|&&(_, index, _)| index == 0).unwrap().0;
        let lines = |world: &World| world.resource::<OpenConversation>().lines.clone();

        world.trigger(Activate { entity: row });
        world.flush();
        assert_eq!(lines(world), ["Something I can do for you?"]);

        world.entity_mut(row).remove::<InteractionDisabled>();
        world.trigger(Activate { entity: row });
        world.flush();
        assert_eq!(lines(world), ["A guard."]);
    }
}
