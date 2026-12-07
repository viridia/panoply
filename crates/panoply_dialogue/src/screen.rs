//! The conversation's screen, bare until PAN120d and PAN120e: the speaker's last lines, then the
//! options, each a button, dimmed once chosen. Escape and a click outside choose the way out.

use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    text::FontSourceTemplate,
    ui_widgets::{Activate, RequestClose},
};
use panoply_core::{GameScreen, GAME_UI_FONT};
use panoply_game_ui::{styles::ColumnDialogStyle, CloseDialogExt, DialogButton, ScreenDialog};
use panoply_saga::SagaHost;

use crate::{choose, choose_exit, ConversationChanged, ConversationEnded, OpenConversation};

/// The dialog's root.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationDialog;

/// What the dialog shows, rebuilt when the conversation changes.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct ConversationContents {
    built: bool,
}

/// The button of the option listed at this index.
#[derive(Component, Default, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct OptionButton(pub usize);

const LINE_SIZE: f32 = 20.;
const LINE_COLOR: Color = Color::srgb(0.95, 0.92, 0.85);
/// A chosen option's fill, darker than a button's.
const CHOSEN_FILL: Color = Color::srgb(0.1, 0.18, 0.15);

pub(crate) struct ConversationScreenPlugin;

impl Plugin for ConversationScreenPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ConversationDialog>()
            .register_type::<ConversationContents>()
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
        @ColumnDialogStyle {
            @contents: {Box::new(contents()) as Box<dyn SceneList>},
        }
        #Conversation
        ConversationDialog
        ScreenDialog({GameScreen::Conversation})
        on(close_requested)
    }
}

fn contents() -> impl SceneList {
    bsn_list! {
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(6),
        }
        ConversationContents
    }
}

/// Fills the contents with the speaker's lines and a button per option. Focus goes back to the
/// dialog, since the button that had it, as the one just clicked, goes with the old contents, and
/// Escape reaches the dialog only from what has focus inside it.
fn build_contents(
    mut contents: Query<(Entity, &mut ConversationContents)>,
    dialogs: Query<Entity, With<ConversationDialog>>,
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
        commands.entity(entity).despawn_related::<Children>();
        for line in &open.lines {
            commands
                .spawn_scene(line_text(line.clone()))
                .insert(ChildOf(entity));
        }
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

fn line_text(line: String) -> impl Scene {
    bsn! {
        Node { margin: UiRect::bottom(px(6)) }
        Text(line)
        TextFont {
            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
            font_size: FontSize::Px(LINE_SIZE),
        }
        TextColor(LINE_COLOR)
    }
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
