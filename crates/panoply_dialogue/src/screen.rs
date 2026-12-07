//! The conversation's screen, taking play's bottom stack: the line spoken on a speech card, which a
//! click skips, and right of it, a moment after a reply's last line, the options, each a button,
//! dimmed once chosen, a bare list until PAN120e. Escape and a click outside choose the way out.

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

use crate::{
    choose, choose_exit, pacing::ReadingClock, ConversationChanged, ConversationEnded,
    OpenConversation,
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
/// How long the options wait after a reply's last line has faded in, in seconds, so the line is
/// read before the choice.
const OPTIONS_DELAY: f32 = 0.5;

pub(crate) struct ConversationScreenPlugin;

impl Plugin for ConversationScreenPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ConversationDialog>()
            .register_type::<ConversationContents>()
            .register_type::<ConversationCard>()
            .register_type::<OptionButton>()
            .add_observer(conversation_changed)
            .add_observer(conversation_ended)
            .add_systems(Update, (build_contents, show_options).chain());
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
/// to show the options. Focus goes back to the dialog, since the button that had it, as the one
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
        built.options_in = open.at_last_line().then_some(OPTIONS_DELAY);
        if let Ok(dialog) = dialogs.single() {
            focus.set(dialog, FocusCause::Navigated);
        }
        let speaker = actors
            .get(open.speaker)
            .ok()
            .and_then(|actor| display_name(&exemplars, &actor.exemplar))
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

/// Fills the column with a button per option, once the card shows the reply's last line in full
/// and the delay after it has passed.
fn show_options(
    mut contents: Query<(Entity, &mut ConversationContents)>,
    cards: Query<&SpeechCard, With<ConversationCard>>,
    open: Option<Res<OpenConversation>>,
    time: Res<Time<Real>>,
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

/// A click on the card skips its line, if another follows, by running out its clock.
fn card_clicked(mut click: On<PointerClick>, mut clock: ResMut<ReadingClock>) {
    click.propagate(false);
    if click.button == PointerButton::Primary {
        clock.0 = 0.;
    }
}

/// Escape or a click outside chooses the way out, which a set's option may have taken.
fn close_requested(_close: On<RequestClose>, mut commands: Commands) {
    commands.queue(|world: &mut World| {
        let host = world.resource::<SagaHost>().clone();
        choose_exit(world, host.get());
    });
}
