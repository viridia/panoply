//! The container screen: what a chest, sarcophagus or other container holds, listed on its frame
//! by name, for the player to take from. `show_contents(container,
//! style)`, an effect's host command, opens it, as `Container`'s Open does.
//!
//! Choosing a row, by a click or by Enter, moves its entry whole into the player's inventory,
//! playing its sound. The screen closes once the container is empty, or gone.

use bevy::{
    input_focus::{tab_navigation::TabIndex, FocusCause, InputFocus},
    picking::events::{PointerEnter, PointerLeave},
    prelude::*,
    scene::{bsn, bsn_list, on, EntityWorldMutSceneExt, Scene, SceneList},
    text::FontSourceTemplate,
    ui::auto_directional_navigation::AutoDirectionalNavigation,
    ui_widgets::{Activate, Button, RequestClose},
};
use panoply_core::{GameScreen, GAME_UI_FONT};
use panoply_exemplar::Exemplar;
use panoply_game_ui::{
    CloseDialogExt, ContainerDialogStyle, ContainerList, ContainerLook, DialogStart, ScreenDialog,
};
use panoply_items::move_entry;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};
use panoply_scenery::scenery_element::SceneryElement;

use crate::{
    entry_rows::{count_text, entry_rows, item_icon, RowData},
    PlayerActor,
};

/// Marks the container screen's root, with the container it shows and its frame.
#[derive(Component, Clone, Copy, Reflect)]
#[reflect(Component)]
pub struct ContainerScreen {
    pub container: Entity,
    pub look: ContainerLook,
}

impl Default for ContainerScreen {
    fn default() -> Self {
        Self {
            container: Entity::PLACEHOLDER,
            look: ContainerLook::default(),
        }
    }
}

/// Marks a row by its index in [`ContainerRows`].
#[derive(Component, Default, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct ContainerRow(pub usize);

/// The rows the screen shows, as last listed.
#[derive(Resource, Default)]
struct ContainerRows(Vec<RowData>);

/// The row pointed at, if any.
#[derive(Resource, Default)]
struct HoveredContainerRow(Option<usize>);

/// The row to give focus to once the list, rebuilt, has spawned it.
#[derive(Resource, Default)]
struct FocusContainerRow(Option<usize>);

const TEXT_SIZE: f32 = 14.;
/// "Empty.", dimmer than a row would be, on either frame's panel.
const EMPTY_COLOR: Color = Color::srgba(1., 1., 1., 0.6);
/// Behind the row pointed at or in focus: faery's.
const ROW_HIGHLIGHT: Color = Color::srgba(0., 0., 0., 0.13);
const ICON_BOX: f32 = 32.;
const ICON_HEIGHT: f32 = 26.;

pub(crate) struct ContainerScreenPlugin;

impl Plugin for ContainerScreenPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ContainerScreen>()
            .register_type::<ContainerRow>()
            .init_resource::<ContainerRows>()
            .init_resource::<HoveredContainerRow>()
            .init_resource::<FocusContainerRow>()
            .add_systems(Update, close_when_gone)
            .add_systems(
                PostUpdate,
                (
                    focus_row.run_if(|row: Res<FocusContainerRow>| row.0.is_some()),
                    highlight_rows.run_if(highlight_changed),
                )
                    .chain(),
            );
    }
}

/// Adds `show_contents(container, style)` to the host, for effects to call.
pub(crate) fn add_show_contents(host: &mut HostState) {
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    host.add_command(
        "show_contents",
        show_contents,
        vec![
            param("container", ExprType::Entity),
            param("style", ExprType::String),
        ],
    );
}

/// `show_contents(container, style)`, an effect's host command.
fn show_contents(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let container: Entity = ctx.arg()?;
    let style: &str = ctx.arg()?;
    let look = ContainerLook::named(style).unwrap_or_else(|| {
        error!("show_contents: no container style {style:?}; showing a chest's");
        ContainerLook::Chest
    });
    ctx.queue(OpenContainerScreen { container, look })
}

/// Opens the container screen on what `container` holds, on `look`'s frame.
#[derive(Debug, Clone, Copy)]
pub struct OpenContainerScreen {
    pub container: Entity,
    pub look: ContainerLook,
}

impl Command for OpenContainerScreen {
    type Out = ();

    fn apply(self, world: &mut World) {
        let rows = entry_rows(world, self.container);
        let name = world
            .get::<SceneryElement>(self.container)
            .and_then(|element| {
                Exemplar::display_name_of(world.resource::<Assets<Exemplar>>(), &element.exemplar)
            })
            .unwrap_or_default();
        let list: Box<dyn SceneList> = Box::new(row_list(&rows, self.look, true));
        let (look, container) = (self.look, self.container);
        world.insert_resource(ContainerRows(rows));
        world.insert_resource(HoveredContainerRow(None));
        world.commands().spawn_scene(bsn! {
            @ContainerDialogStyle { @look: look, @name: name, @contents: {list} }
            #ContainerScreen
            ContainerScreen { container: container, look: look }
            ScreenDialog({GameScreen::Container})
            on(close_requested)
        });
    }
}

/// The rows, by name. `start`, as the screen opens, puts focus on the first row; rebuilt, focus
/// goes where the take left it (`FocusContainerRow`).
fn row_list(rows: &[RowData], look: ContainerLook, start: bool) -> Vec<Box<dyn SceneList>> {
    let color = look.text_color();
    if rows.is_empty() {
        return vec![Box::new(bsn_list! {
            Text({String::from("Empty.")})
            // Focus starts here, having nowhere else, so Escape reaches the dialog.
            DialogStart
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(EMPTY_COLOR)
        })];
    }
    rows.iter()
        .enumerate()
        .map(|(index, row)| -> Box<dyn SceneList> {
            if start && index == 0 {
                Box::new(bsn_list! { @container_row(index, row, color) DialogStart })
            } else {
                Box::new(bsn_list! { @container_row(index, row, color) })
            }
        })
        .collect()
}

/// An entry's row: its icon, name and count. Choosing it takes the entry.
fn container_row(index: usize, row: &RowData, color: Color) -> impl Scene {
    let icon = item_icon(&row.icon, ICON_BOX, ICON_HEIGHT);
    let name = row.name.clone();
    let count = count_text(row.count);
    bsn! {
        Node {
            align_items: AlignItems::Center,
            column_gap: px(8),
            padding: UiRect::axes(px(4), px(1)),
        }
        Name({row.name.clone()})
        ContainerRow(index)
        Button
        TabIndex(0)
        AutoDirectionalNavigation
        BackgroundColor(Color::NONE)
        on(take_row)
        on(row_entered)
        on(row_left)
        Children [
            {icon}
            --
            Text(name)
            Node { flex_grow: 1. }
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(color)
            --
            Text(count)
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(color)
        ]
    }
}

/// Takes the chosen row's entry into the player's inventory, then lists what is left, or closes
/// the screen once nothing is.
fn take_row(activate: On<Activate>, rows: Query<&ContainerRow>, mut commands: Commands) {
    let Ok(&ContainerRow(index)) = rows.get(activate.event_target()) else {
        return;
    };
    commands.queue(move |world: &mut World| take(world, index));
}

fn take(world: &mut World, index: usize) {
    let Some((screen, ContainerScreen { container, look })) = world
        .query::<(Entity, &ContainerScreen)>()
        .iter(world)
        .next()
        .map(|(screen, shown)| (screen, *shown))
    else {
        return;
    };
    let Some(player) = world
        .query_filtered::<Entity, With<PlayerActor>>()
        .iter(world)
        .next()
    else {
        return;
    };
    let Some((entry, sound)) = world
        .resource::<ContainerRows>()
        .0
        .get(index)
        .map(|row| (row.entry, row.sound.clone()))
    else {
        return;
    };
    if let Err(err) = move_entry(world, entry, player) {
        error!("Cannot take {entry} from {container}: {err}");
        return;
    }
    if !sound.is_empty() {
        let source = world.resource::<AssetServer>().load(sound);
        world.spawn((AudioPlayer::new(source), PlaybackSettings::DESPAWN));
    }
    let rows = entry_rows(world, container);
    if rows.is_empty() {
        world.commands().entity(screen).close_dialog();
        world.insert_resource(ContainerRows(rows));
        return;
    }
    let Some(list) = world
        .query_filtered::<Entity, With<ContainerList>>()
        .iter(world)
        .next()
    else {
        return;
    };
    let scenes = row_list(&rows, look, false);
    world.insert_resource(FocusContainerRow(Some(index.min(rows.len() - 1))));
    world.insert_resource(ContainerRows(rows));
    world.insert_resource(HoveredContainerRow(None));
    let mut list = world.entity_mut(list);
    list.despawn_children();
    list.queue_spawn_related_scenes::<Children>(scenes);
}

/// Gives focus to the row a take left it on, once the rebuilt list has spawned it.
fn focus_row(
    mut wanted: ResMut<FocusContainerRow>,
    rows: Query<(Entity, &ContainerRow)>,
    mut focus: ResMut<InputFocus>,
) {
    let Some(index) = wanted.0 else {
        return;
    };
    if let Some((row, _)) = rows.iter().find(|(_, row)| row.0 == index) {
        focus.set(row, FocusCause::Navigated);
        wanted.0 = None;
    }
}

fn row_entered(
    enter: On<PointerEnter>,
    rows: Query<&ContainerRow>,
    mut hovered: ResMut<HoveredContainerRow>,
) {
    if let Ok(&ContainerRow(row)) = rows.get(enter.event_target()) {
        hovered.0 = Some(row);
    }
}

/// Leave comes before the next row's Enter, so the highlight moves at once.
fn row_left(
    leave: On<PointerLeave>,
    rows: Query<&ContainerRow>,
    mut hovered: ResMut<HoveredContainerRow>,
) {
    if let Ok(&ContainerRow(row)) = rows.get(leave.event_target()) {
        if hovered.0 == Some(row) {
            hovered.0 = None;
        }
    }
}

/// Whether the highlight may need moving.
fn highlight_changed(
    focus: Res<InputFocus>,
    hovered: Res<HoveredContainerRow>,
    added: Query<(), Added<ContainerRow>>,
) -> bool {
    focus.is_changed() || hovered.is_changed() || !added.is_empty()
}

/// Highlights the row pointed at, else the row in focus.
fn highlight_rows(
    focus: Res<InputFocus>,
    hovered: Res<HoveredContainerRow>,
    mut rows: Query<(Entity, &ContainerRow, &mut BackgroundColor)>,
) {
    let focused = focus
        .get()
        .and_then(|focused| rows.get(focused).ok().map(|(_, row, _)| row.0));
    let lit = hovered.0.or(focused);
    for (_, row, mut background) in &mut rows {
        let color = if Some(row.0) == lit {
            ROW_HIGHLIGHT
        } else {
            Color::NONE
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

/// Closes the screen if its container despawns, as its precinct unloading would take it.
fn close_when_gone(
    screens: Query<(Entity, &ContainerScreen)>,
    containers: Query<()>,
    mut commands: Commands,
) {
    for (screen, shown) in &screens {
        if !containers.contains(shown.container) {
            commands.entity(screen).close_dialog();
        }
    }
}

/// Observes the screen's root, where its `RequestClose` arrives.
fn close_requested(close: On<RequestClose>, mut commands: Commands) {
    commands.entity(close.event_target()).close_dialog();
}
