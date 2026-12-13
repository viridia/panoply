//! The character menu: the player's modal, a screen of its own, with a tab per mode. In play a
//! mode's key opens it on that mode; while it is open the key closes it again, and so does Escape.
//!
//! Its one mode is the inventory: what the player holds, under a heading per category in the
//! categories' order, then by name. A row is an entry: its icon, its name, its count when more than
//! one, and a button for each interaction its item offers now, performed on the entry, as Read on a
//! carried note. What the item says of itself shows under the list while its row is pointed at or
//! has focus. The list is built as the menu opens.
//!
//! A wireframe, plain panels and borders, until the layout settles and the art comes.

use bevy::{
    input_focus::{
        tab_navigation::TabIndex, InputFocus, InputFocusVisible, IsFocused, IsFocusedHelper,
    },
    picking::events::{PointerEnter, PointerLeave},
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    text::FontSourceTemplate,
    ui::auto_directional_navigation::AutoDirectionalNavigation,
    ui_widgets::{Activate, RequestClose, ScrollArea, TextInput},
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, GameScreen, GAME_UI_FONT};
use panoply_exemplar::{interactions_of, Exemplar, OwnedAspects, ScriptedInteraction};
use panoply_game_ui::{
    CloseDialogExt, DialogButton, DialogStart, PanelDialogStyle, ScreenDialog, PANEL_EDGE,
};
use panoply_items::{Contents, Item, ItemCategory, ItemDefinition, ItemType, StackCount};
use panoply_saga::SagaHost;

use crate::PlayerActor;

/// Opens the character menu on its inventory, or closes it from there.
#[derive(InputAction)]
#[action(path = "character_menu.inventory", output = bool, intent = Button)]
pub struct ToggleInventory;

/// The keys of the character menu's modes, live while it shows, or in play while no screen is open
/// and no text input has focus (`menu_keys_live`). Above the modal's claim on every key, so that a
/// mode's key reaches the menu rather than its focused button.
#[derive(InputContext)]
#[context(path = "character_menu", tick = Render, priority = 1050)]
pub struct CharacterMenuControl;

/// What the character menu shows.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum CharacterMenuMode {
    #[default]
    Inventory,
}

impl CharacterMenuMode {
    /// Every mode, in its tabs' order.
    const ALL: [Self; 1] = [Self::Inventory];

    fn caption(self) -> &'static str {
        match self {
            Self::Inventory => "Inventory",
        }
    }
}

/// Marks the character menu's root.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct CharacterMenu;

/// The inventory's rows, as the menu opened.
#[derive(Resource, Default)]
struct InventoryRows(Vec<RowData>);

struct RowData {
    entry: Entity,
    /// The category's order and name.
    category: (i32, String),
    name: String,
    count: u32,
    icon: String,
    description: String,
    interactions: Vec<ScriptedInteraction>,
}

/// The inventory row pointed at, if any.
#[derive(Resource, Default)]
struct HoveredRow(Option<usize>);

/// Marks a row by its index in [`InventoryRows`].
#[derive(Component, Default, Clone, Copy, Reflect)]
#[reflect(Component, Default)]
pub struct InventoryRow(pub usize);

/// Marks a row's button by its row, and its interaction among the row's.
#[derive(Component, Default, Clone, Copy)]
struct RowAction {
    row: usize,
    action: usize,
}

/// Marks the text showing the description.
#[derive(Component, Default, Clone)]
struct ItemDescription;

const TEXT_SIZE: f32 = 18.;
const HEADING_SIZE: f32 = 20.;
const TEXT_COLOR: Color = Color::WHITE;
const DIM_COLOR: Color = Color::srgb(0.7, 0.75, 0.7);
/// The box an icon is fitted into, and the icon's height in it.
const ICON_BOX: f32 = 40.;
const ICON_HEIGHT: f32 = 32.;
/// Tall enough for two lines.
const DESCRIPTION_HEIGHT: f32 = 52.;

pub(crate) struct CharacterMenuPlugin;

impl Plugin for CharacterMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_context::<CharacterMenuControl>(|context| {
            context.active_if(menu_keys_live);
            context.bind::<ToggleInventory>(KeyCode::KeyI).consume();
        })
        .init_resource::<CharacterMenuMode>()
        .init_resource::<InventoryRows>()
        .init_resource::<HoveredRow>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Name::new("CharacterMenuControl"), CharacterMenuControl));
        })
        .add_systems(Update, toggle_menu.run_if(in_state(GameMode::Play)))
        .add_systems(PostUpdate, show_row_focus.run_if(row_focus_changed));
    }
}

/// Whether the rows' outlines or the description may need redrawing.
fn row_focus_changed(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    hovered: Res<HoveredRow>,
) -> bool {
    focus.is_changed() || visible.is_changed() || hovered.is_changed()
}

/// While the menu shows, or in play with no screen open and no text input in focus, where a mode's
/// key goes to the menu rather than to the widget. One context in both, so the press that opens
/// the menu is not read again as closing it.
fn menu_keys_live(
    screen: Option<Res<State<GameScreen>>>,
    focus: Res<InputFocus>,
    inputs: Query<(), With<TextInput>>,
) -> bool {
    match screen.as_deref().map(State::get) {
        Some(GameScreen::CharacterMenu) => true,
        Some(GameScreen::None) => focus.get().is_none_or(|focused| !inputs.contains(focused)),
        _ => false,
    }
}

fn toggle_menu(
    input: ContextActions<CharacterMenuControl>,
    screen: Res<State<GameScreen>>,
    mode: Res<CharacterMenuMode>,
    menus: Query<Entity, With<CharacterMenu>>,
    mut commands: Commands,
) {
    if !input.fired::<ToggleInventory>() {
        return;
    }
    match screen.get() {
        GameScreen::None => commands.queue(OpenCharacterMenu(CharacterMenuMode::Inventory)),
        // Another mode's key will show its mode, rather than close the menu.
        GameScreen::CharacterMenu if *mode == CharacterMenuMode::Inventory => {
            for menu in &menus {
                commands.entity(menu).close_dialog();
            }
        }
        _ => {}
    }
}

/// Opens the character menu on `0`.
struct OpenCharacterMenu(CharacterMenuMode);

impl Command for OpenCharacterMenu {
    type Out = ();

    fn apply(self, world: &mut World) {
        let rows = inventory_rows(world);
        let scene = character_menu(self.0, &rows);
        world.insert_resource(self.0);
        world.insert_resource(InventoryRows(rows));
        world.insert_resource(HoveredRow(None));
        world.commands().spawn_scene(scene);
    }
}

/// The player's entries, by category, then by name.
fn inventory_rows(world: &mut World) -> Vec<RowData> {
    let Some(player) = world
        .query_filtered::<Entity, With<PlayerActor>>()
        .iter(world)
        .next()
    else {
        return Vec::new();
    };
    let entries: Vec<Entity> = world
        .get::<Contents>(player)
        .map(|contents| contents.iter().collect())
        .unwrap_or_default();
    let host = world.resource::<SagaHost>().clone();
    let server = world.resource::<AssetServer>();
    let exemplars = world.resource::<Assets<Exemplar>>();
    let categories = world.resource::<Assets<ItemCategory>>();
    let mut rows: Vec<RowData> = entries
        .into_iter()
        .filter_map(|entry| {
            let &ItemType(definition) = world.get::<ItemType>(entry)?;
            let count = world.get::<StackCount>(entry).map_or(1, |count| count.0);
            let item = world.get::<Item>(definition).cloned().unwrap_or_default();
            let path = world.get::<ItemDefinition>(definition)?;
            let name = path
                .exemplar()
                .and_then(|exemplar| Exemplar::display_name_of(exemplars, exemplar))
                .unwrap_or_else(|| path.path().rsplit('#').next().unwrap_or_default().into());
            let category = ItemCategory::at(server, categories, &item.category.0)
                .map_or((i32::MAX, "Other".into()), |category| {
                    (category.order, category.name.clone())
                });
            let interactions = world
                .get::<OwnedAspects>(definition)
                .map(|aspects| {
                    interactions_of(aspects)
                        .filter(|interaction| interaction.enabled(world, host.get(), entry))
                        .collect()
                })
                .unwrap_or_default();
            Some(RowData {
                entry,
                category,
                name,
                count,
                icon: item.icon.0,
                description: item.description,
                interactions,
            })
        })
        .collect();
    rows.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
    rows
}

fn character_menu(mode: CharacterMenuMode, rows: &[RowData]) -> impl Scene {
    let contents: Box<dyn SceneList> = Box::new(menu_contents(mode, rows));
    bsn! {
        @PanelDialogStyle { @contents: {contents} }
        #CharacterMenu
        CharacterMenu
        ScreenDialog({GameScreen::CharacterMenu})
        on(close_requested)
    }
}

/// The tabs, the mode's body, and the description under it.
fn menu_contents(mode: CharacterMenuMode, rows: &[RowData]) -> impl SceneList {
    let tabs: Vec<_> = CharacterMenuMode::ALL
        .iter()
        .map(|&tab| tab_caption(tab, tab == mode))
        .collect();
    let list = inventory_list(rows);
    bsn_list! {
        Node {
            column_gap: px(16),
            border: UiRect::bottom(px(1)),
        }
        BorderColor::all(PANEL_EDGE)
        Children [ {tabs} ]
        --
        #InventoryList
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            min_height: px(0),
            row_gap: px(2),
            overflow: Overflow::scroll_y(),
        }
        ScrollArea
        Children [ {list} ]
        --
        Node {
            min_height: px(DESCRIPTION_HEIGHT),
            padding: UiRect::top(px(8)),
            border: UiRect::top(px(1)),
        }
        BorderColor::all(PANEL_EDGE)
        Children [
            #ItemDescription
            ItemDescription
            Text({String::new()})
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(DIM_COLOR)
        ]
    }
}

/// A mode's tab, underlined while it shows.
fn tab_caption(mode: CharacterMenuMode, shown: bool) -> impl Scene {
    let (edge, color) = if shown {
        (PANEL_EDGE, TEXT_COLOR)
    } else {
        (Color::NONE, DIM_COLOR)
    };
    bsn! {
        Node {
            padding: UiRect::vertical(px(4)),
            border: UiRect::bottom(px(2)),
        }
        BorderColor::all(edge)
        Children [
            Text({mode.caption().to_owned()})
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(HEADING_SIZE),
            }
            TextColor(color)
        ]
    }
}

/// A heading per category, then its rows; focus starts on the first row.
fn inventory_list(rows: &[RowData]) -> Vec<Box<dyn SceneList>> {
    if rows.is_empty() {
        return vec![Box::new(bsn_list! {
            Text({String::from("Carrying nothing.")})
            // Focus starts here, having nowhere else, so Escape reaches the dialog.
            DialogStart
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(DIM_COLOR)
        })];
    }
    let mut list: Vec<Box<dyn SceneList>> = Vec::new();
    let mut heading: Option<&(i32, String)> = None;
    for (index, row) in rows.iter().enumerate() {
        if heading != Some(&row.category) {
            heading = Some(&row.category);
            list.push(Box::new(category_heading(row.category.1.clone())));
        }
        if index == 0 {
            list.push(Box::new(
                bsn_list! { @inventory_row(index, row) DialogStart },
            ));
        } else {
            list.push(Box::new(bsn_list! { @inventory_row(index, row) }));
        }
    }
    list
}

fn category_heading(name: String) -> impl SceneList {
    bsn_list! {
        Text(name)
        Node { margin: UiRect::top(px(8)) }
        TextFont {
            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
            font_size: FontSize::Px(HEADING_SIZE),
        }
        TextColor(DIM_COLOR)
    }
}

/// An entry's row: its icon, name and count, then a button per interaction. Focusable, so a
/// player without a pointer can read its description.
fn inventory_row(index: usize, row: &RowData) -> impl Scene {
    let icon = item_icon(&row.icon);
    let name = row.name.clone();
    let count = if row.count > 1 {
        format!("\u{d7}{}", row.count)
    } else {
        String::new()
    };
    let buttons: Vec<_> = row
        .interactions
        .iter()
        .enumerate()
        .map(|(action, interaction)| {
            let caption = interaction.caption().to_owned();
            let name = interaction.name().to_owned();
            bsn! {
                @DialogButton { @caption: {caption} }
                Name(name)
                RowAction { row: index, action: action }
                on(perform_row_action)
            }
        })
        .collect();
    bsn! {
        Node {
            align_items: AlignItems::Center,
            column_gap: px(12),
            padding: UiRect::axes(px(8), px(2)),
            border: UiRect::all(px(1)),
        }
        Name({row.name.clone()})
        InventoryRow(index)
        TabIndex(0)
        AutoDirectionalNavigation
        BorderColor::all(Color::NONE)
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
            TextColor(TEXT_COLOR)
            --
            Text(count)
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(DIM_COLOR)
            --
            {buttons}
        ]
    }
}

/// The item's icon centred in its box, or the box's outline where it has none.
fn item_icon(icon: &str) -> Box<dyn SceneList> {
    if icon.is_empty() {
        return Box::new(bsn_list! {
            Node {
                width: px(ICON_BOX),
                height: px(ICON_BOX),
                border: UiRect::all(px(1)),
            }
            BorderColor::all(PANEL_EDGE)
        });
    }
    let image = icon.to_owned();
    Box::new(bsn_list! {
        Node {
            width: px(ICON_BOX),
            height: px(ICON_BOX),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            Node { height: px(ICON_HEIGHT) }
            ImageNode { image: image }
        ]
    })
}

fn row_entered(
    enter: On<PointerEnter>,
    rows: Query<&InventoryRow>,
    mut hovered: ResMut<HoveredRow>,
) {
    if let Ok(&InventoryRow(row)) = rows.get(enter.event_target()) {
        hovered.0 = Some(row);
    }
}

/// Leave comes before the next row's Enter, so the next row's description follows at once.
fn row_left(leave: On<PointerLeave>, rows: Query<&InventoryRow>, mut hovered: ResMut<HoveredRow>) {
    if let Ok(&InventoryRow(row)) = rows.get(leave.event_target()) {
        if hovered.0 == Some(row) {
            hovered.0 = None;
        }
    }
}

/// Outlines the row focus is visible on, and shows the description of the row pointed at, else of
/// the row focus is in.
fn show_row_focus(
    focus: Res<InputFocus>,
    helper: IsFocusedHelper,
    hovered: Res<HoveredRow>,
    data: Res<InventoryRows>,
    mut rows: Query<(Entity, &InventoryRow, &mut BorderColor)>,
    parents: Query<&ChildOf>,
    mut descriptions: Query<&mut Text, With<ItemDescription>>,
) {
    let focused_row = focus.get().and_then(|focused| {
        std::iter::once(focused)
            .chain(parents.iter_ancestors(focused))
            .find_map(|entity| rows.get(entity).ok().map(|(_, row, _)| row.0))
    });
    for (entity, _, mut border) in &mut rows {
        let color = if helper.is_focus_visible(entity) {
            PANEL_EDGE
        } else {
            Color::NONE
        };
        border.set_if_neq(BorderColor::all(color));
    }
    let shown = hovered
        .0
        .or(focused_row)
        .and_then(|row| data.0.get(row))
        .map_or("", |row| row.description.as_str());
    for mut text in &mut descriptions {
        if text.0 != shown {
            text.0 = shown.to_owned();
        }
    }
}

/// Performs a row's interaction on its entry.
fn perform_row_action(activate: On<Activate>, actions: Query<&RowAction>, mut commands: Commands) {
    let Ok(&RowAction { row, action }) = actions.get(activate.event_target()) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let Some((entry, interaction)) = world
            .resource::<InventoryRows>()
            .0
            .get(row)
            .and_then(|row| Some((row.entry, row.interactions.get(action)?.clone())))
        else {
            return;
        };
        let host = world.resource::<SagaHost>().clone();
        interaction.perform(world, host.get(), entry);
    });
}

/// Observes the menu's root, where its `RequestClose` arrives.
fn close_requested(close: On<RequestClose>, mut commands: Commands) {
    commands.entity(close.event_target()).close_dialog();
}
