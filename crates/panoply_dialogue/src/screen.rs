//! The conversation's screen, taking play's bottom stack: the speaker's last lines on a speech
//! card, and right of it the options, each a button, dimmed once chosen, a bare list until
//! PAN120e. Escape and a click outside choose the way out.

use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    ui_widgets::{Activate, RequestClose},
};
use panoply_actors::Actor;
use panoply_core::GameScreen;
use panoply_exemplar::Exemplar;
use panoply_game_ui::{
    speech_card, styles::StackDialogStyle, CloseDialogExt, DialogButton, ScreenDialog,
    SpeechCard, SpokenLine,
};
use panoply_saga::SagaHost;

use crate::{choose, choose_exit, ConversationChanged, ConversationEnded, OpenConversation};

/// The dialog's root.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationDialog;

/// The column of options, rebuilt when the conversation changes.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationContents {
    built: bool,
}

/// The card the speaker's lines show on, which stays while the conversation changes, so a line
/// fades out before the next fades in.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationCard;

/// The button of the option listed at this index.
#[derive(Component, Default, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct OptionButton(pub usize);

/// A chosen option's fill, darker than a button's.
const CHOSEN_FILL: Color = Color::srgb(0.1, 0.18, 0.15);
/// Between the card and the options.
const CARD_GAP: f32 = 24.;

pub(crate) struct ConversationScreenPlugin;

impl Plugin for ConversationScreenPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ConversationDialog>()
            .register_type::<ConversationContents>()
            .register_type::<ConversationCard>()
            .register_type::<OptionButton>()
            .add_observer(conversation_changed)
            .add_observer(conversation_ended)
            .add_systems(Update, build_contents);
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
            ConversationCard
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

/// Puts the speaker's lines on the card and fills the column with a button per option. Focus goes
/// back to the dialog, since the button that had it, as the one just clicked, goes with the old
/// contents, and Escape reaches the dialog only from what has focus inside it.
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
        if let Ok(dialog) = dialogs.single() {
            focus.set(dialog, FocusCause::Navigated);
        }
        let speaker = actors
            .get(open.speaker)
            .ok()
            .and_then(|actor| display_name(&exemplars, &actor.exemplar))
            .unwrap_or_default();
        for mut card in &mut cards {
            // One line at a time is PAN120f's.
            card.line = Some(SpokenLine {
                speaker: speaker.clone(),
                text: open.lines.join("\n"),
            });
        }
        commands.entity(entity).despawn_related::<Children>();
        for (index, shown) in open.options.iter().enumerate() {
            let caption = shown.option.caption.clone().unwrap_or_default();
            let button = commands.spawn_scene(option_button(caption, index)).id();
            // Named by place, for plans to click.
            commands
                .entity(button)
                .insert((ChildOf(entity), Name::new(format!("Option{index}"))));
            if shown.chosen {
                commands.entity(button).insert(BackgroundColor(CHOSEN_FILL));
            }
        }
    }
}

/// The nearest display name up the exemplar's chain.
fn display_name(exemplars: &Assets<Exemplar>, exemplar: &Handle<Exemplar>) -> Option<String> {
    let mut next = Some(exemplar);
    while let Some(exemplar) = next.and_then(|handle| exemplars.get(handle)) {
        if let Some(name) = &exemplar.0.display_name {
            return Some(name.clone());
        }
        next = exemplar.0.extends.as_ref();
    }
    None
}

fn option_button(caption: String, index: usize) -> impl Scene {
    bsn! {
        @DialogButton { @caption: caption }
        OptionButton(index)
        on(option_chosen)
    }
}

fn option_chosen(activate: On<Activate>, buttons: Query<&OptionButton>, mut commands: Commands) {
    let Ok(&OptionButton(index)) = buttons.get(activate.event_target()) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let host = world.resource::<SagaHost>().clone();
        choose(world, host.get(), index);
    });
}

/// Escape or a click outside chooses the way out, which a set's option may have taken.
fn close_requested(_close: On<RequestClose>, mut commands: Commands) {
    commands.queue(|world: &mut World| {
        let host = world.resource::<SagaHost>().clone();
        choose_exit(world, host.get());
    });
}
