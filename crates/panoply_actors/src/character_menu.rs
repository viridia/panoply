//! The character menu: the player's modal, a screen of its own, with a tab per mode. In play a
//! mode's key opens it on that mode; while it is open the key shows that mode, or closes the menu if
//! it already shows, as Escape does from any.
//!
//! [`CharacterMenuMode`] is the one record of what shows. The keys and the tabs change it, and the
//! tabs and panels follow it (`show_mode`). Every mode's panel is built as the menu opens, and
//! hidden while another shows, so it keeps its scroll position. Focus starts on the shown tab, which
//! every mode has, and goes down from it into the panel.
//!
//! Items is the inventory: what the player holds, under a heading per category in the categories'
//! order, then by name. A row is an entry: its icon, its name, its count when more than one, and a
//! button for each interaction its item offers now, performed on the entry, as Read on a carried
//! note. What the item says of itself shows under the list while its row is pointed at or has focus.
//!
//! Quests is `quests_tab`. The other modes are placeholders.
//!
//! A wireframe, plain panels and borders, until the layout settles and the art comes.

use bevy::{
    input_focus::{
        tab_navigation::TabIndex, FocusCause, InputFocus, InputFocusVisible, IsFocused,
        IsFocusedHelper,
    },
    picking::events::{PointerEnter, PointerLeave},
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    text::FontSourceTemplate,
    ui::auto_directional_navigation::AutoDirectionalNavigation,
    ui_widgets::{
        Activate, RequestClose, ScrollArea, SelectedTab, Tab, TabList, TextInput, ValueChange,
    },
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, GameScreen, GAME_UI_FONT};
use panoply_game_ui::{
    CloseDialogExt, DialogButton, DialogStart, DialogTransition, PanelDialogStyle, ScreenDialog,
    PANEL_EDGE,
};
use panoply_saga::SagaHost;

use crate::{
    entry_rows::{count_text, entry_rows, item_icon, RowData},
    quests_tab::{quests_panel, QuestLog},
    PlayerActor,
};

/// Shows the character menu's Items, or closes it from there.
#[derive(InputAction)]
#[action(path = "character_menu.items", output = bool, intent = Button)]
pub struct ToggleItems;

/// Shows the character menu's Skills, or closes it from there.
#[derive(InputAction)]
#[action(path = "character_menu.skills", output = bool, intent = Button)]
pub struct ToggleSkills;

/// Shows the character menu's Party, or closes it from there.
#[derive(InputAction)]
#[action(path = "character_menu.party", output = bool, intent = Button)]
pub struct ToggleParty;

/// Shows the character menu's Quests, or closes it from there.
#[derive(InputAction)]
#[action(path = "character_menu.quests", output = bool, intent = Button)]
pub struct ToggleQuests;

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
    Items,
    Skills,
    Party,
    Quests,
}

impl CharacterMenuMode {
    /// Every mode, in its tabs' order.
    const ALL: [Self; 4] = [Self::Items, Self::Skills, Self::Party, Self::Quests];

    fn caption(self) -> &'static str {
        match self {
            Self::Items => "Items",
            Self::Skills => "Skills",
            Self::Party => "Party",
            Self::Quests => "Quests",
        }
    }

    /// The editor's icons, standing in until the tabs have their own.
    fn icon(self) -> &'static str {
        match self {
            Self::Items => "editor/icons/lucide/backpack.png",
            Self::Skills => "editor/icons/lucide/swords.png",
            Self::Party => "editor/icons/lucide/scan-face.png",
            Self::Quests => "editor/icons/lucide/book-open.png",
        }
    }

    fn action(self) -> ActionId {
        match self {
            Self::Items => ToggleItems::id(),
            Self::Skills => ToggleSkills::id(),
            Self::Party => ToggleParty::id(),
            Self::Quests => ToggleQuests::id(),
        }
    }
}

/// Marks the tab of a mode.
#[derive(Component, Default, Clone, Copy)]
struct MenuTab(CharacterMenuMode);

/// Marks the panel of a mode.
#[derive(Component, Default, Clone, Copy)]
struct MenuPanel(CharacterMenuMode);

/// What a mode's key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MenuKeyEffect {
    Open,
    Show,
    Close,
}

/// Marks the character menu's root.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct CharacterMenu;

/// The inventory's rows, as the menu opened.
#[derive(Resource, Default)]
struct InventoryRows(Vec<RowData>);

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

const TEXT_SIZE: f32 = 14.;
const HEADING_SIZE: f32 = 15.;
const TAB_TEXT_SIZE: f32 = 24.;
const TAB_ICON_SIZE: f32 = 24.;
pub(crate) const TEXT_COLOR: Color = Color::WHITE;
pub(crate) const DIM_COLOR: Color = Color::srgb(0.7, 0.75, 0.7);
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
            context.bind::<ToggleItems>(KeyCode::KeyI).consume();
            context.bind::<ToggleSkills>(KeyCode::KeyK).consume();
            context.bind::<ToggleParty>(KeyCode::KeyP).consume();
            context.bind::<ToggleQuests>(KeyCode::KeyL).consume();
        })
        .init_resource::<CharacterMenuMode>()
        .init_resource::<InventoryRows>()
        .init_resource::<HoveredRow>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Name::new("CharacterMenuControl"), CharacterMenuControl));
        })
        .add_systems(
            Update,
            (
                toggle_menu.run_if(in_state(GameMode::Play)),
                show_mode.run_if(shown_mode_changed),
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            (show_row_focus, show_tab_focus).run_if(focus_look_changed),
        );
    }
}

/// Whether the mode has changed, or a menu has been built and shows none yet.
fn shown_mode_changed(mode: Res<CharacterMenuMode>, added: Query<(), Added<MenuTab>>) -> bool {
    mode.is_changed() || !added.is_empty()
}

/// Whether the outlines of the rows and tabs, or the description, may need redrawing.
fn focus_look_changed(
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

/// What `pressed`'s key does while `screen` is open, the menu's mode being `shown`.
fn menu_key_effect(
    screen: GameScreen,
    shown: CharacterMenuMode,
    pressed: CharacterMenuMode,
) -> Option<MenuKeyEffect> {
    match screen {
        GameScreen::None => Some(MenuKeyEffect::Open),
        GameScreen::CharacterMenu if shown == pressed => Some(MenuKeyEffect::Close),
        GameScreen::CharacterMenu => Some(MenuKeyEffect::Show),
        _ => None,
    }
}

fn toggle_menu(
    input: ContextActions<CharacterMenuControl>,
    screen: Res<State<GameScreen>>,
    mut mode: ResMut<CharacterMenuMode>,
    menus: Query<(Entity, &DialogTransition), With<CharacterMenu>>,
    tabs: Query<(Entity, &MenuTab)>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let pressed = [
        (input.fired::<ToggleItems>(), CharacterMenuMode::Items),
        (input.fired::<ToggleSkills>(), CharacterMenuMode::Skills),
        (input.fired::<ToggleParty>(), CharacterMenuMode::Party),
        (input.fired::<ToggleQuests>(), CharacterMenuMode::Quests),
    ]
    .into_iter()
    .find_map(|(fired, mode)| fired.then_some(mode));
    let Some(pressed) = pressed else {
        return;
    };
    // The menu is still the screen while it fades out, but takes no more keys.
    if menus.iter().any(|(_, transition)| transition.is_closing()) {
        return;
    }
    match menu_key_effect(*screen.get(), *mode, pressed) {
        Some(MenuKeyEffect::Open) => commands.queue(OpenCharacterMenu(pressed)),
        Some(MenuKeyEffect::Show) => {
            *mode = pressed;
            // What had focus may be in the panel about to hide.
            if let Some((tab, _)) = tabs.iter().find(|(_, tab)| tab.0 == pressed) {
                focus.set(tab, FocusCause::Navigated);
            }
        }
        Some(MenuKeyEffect::Close) => {
            for (menu, _) in &menus {
                commands.entity(menu).close_dialog();
            }
        }
        None => {}
    }
}

/// Selects the mode's tab, and shows its panel in place of the others.
fn show_mode(
    mode: Res<CharacterMenuMode>,
    mut tabs: Query<(Entity, &MenuTab, &ChildOf, &mut BorderColor)>,
    mut strips: Query<&mut SelectedTab>,
    children: Query<&Children>,
    mut texts: Query<&mut TextColor>,
    mut icons: Query<&mut ImageNode>,
    mut panels: Query<(&MenuPanel, &mut Node, &mut Visibility)>,
) {
    for (tab, &MenuTab(tab_mode), parent, mut border) in &mut tabs {
        let shown = tab_mode == *mode;
        let (edge, color) = if shown {
            (PANEL_EDGE, TEXT_COLOR)
        } else {
            (Color::NONE, DIM_COLOR)
        };
        if shown {
            if let Ok(mut selected) = strips.get_mut(parent.parent()) {
                selected.set_if_neq(SelectedTab(Some(tab)));
            }
        }
        border.set_if_neq(BorderColor::all(edge));
        for part in children.iter_descendants(tab) {
            if let Ok(mut text) = texts.get_mut(part) {
                text.set_if_neq(TextColor(color));
            }
            if let Ok(mut icon) = icons.get_mut(part) {
                icon.color = color;
            }
        }
    }
    for (&MenuPanel(panel_mode), mut node, mut visibility) in &mut panels {
        // Out of layout, so the shown panel has the room, and hidden, so no widget in it can take
        // focus.
        let (display, shown) = if panel_mode == *mode {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        node.display = display;
        visibility.set_if_neq(shown);
    }
}

/// Observes the strip: a tab clicked, or chosen with Enter or Space.
fn tab_selected(
    change: On<ValueChange<Option<Entity>>>,
    tabs: Query<&MenuTab>,
    mut mode: ResMut<CharacterMenuMode>,
) {
    if let Some(&MenuTab(chosen)) = change.value.and_then(|tab| tabs.get(tab).ok()) {
        mode.set_if_neq(chosen);
    }
}

/// Observes a tab: the gamepad's south button, which a [`TabList`] does not read.
fn tab_activated(
    activate: On<Activate>,
    tabs: Query<&MenuTab>,
    mut mode: ResMut<CharacterMenuMode>,
) {
    if let Ok(&MenuTab(chosen)) = tabs.get(activate.event_target()) {
        mode.set_if_neq(chosen);
    }
}

/// Outlines the tab focus is visible on.
fn show_tab_focus(helper: IsFocusedHelper, mut tabs: Query<(Entity, &mut Outline), With<MenuTab>>) {
    for (tab, mut outline) in &mut tabs {
        let color = if helper.is_focus_visible(tab) {
            TEXT_COLOR
        } else {
            Color::NONE
        };
        if outline.color != color {
            outline.color = color;
        }
    }
}

/// Opens the character menu on `0`.
struct OpenCharacterMenu(CharacterMenuMode);

impl Command for OpenCharacterMenu {
    type Out = ();

    fn apply(self, world: &mut World) {
        let rows = inventory_rows(world);
        let quests = QuestLog::read(world);
        let keys = CharacterMenuMode::ALL.map(|mode| mode_key(world, mode));
        let scene = character_menu(self.0, keys, &rows, &quests);
        world.insert_resource(self.0);
        world.insert_resource(quests);
        world.insert_resource(InventoryRows(rows));
        world.insert_resource(HoveredRow(None));
        world.commands().spawn_scene(scene);
    }
}

/// The name of the key bound to `mode`, empty if none is.
fn mode_key(world: &World, mode: CharacterMenuMode) -> String {
    BindingTable::new(world)
        .prompts(
            ContextId::of::<CharacterMenuControl>(),
            mode.action(),
            PromptScope::ANY,
        )
        .first()
        .map(|prompt| prompt.origin.fallback_label().into_owned())
        .unwrap_or_default()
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
    let mut rows = entry_rows(world, player);
    // Stable, so each category's rows stay in order of name.
    rows.sort_by(|a, b| a.category.cmp(&b.category));
    rows
}

/// `keys` are the names of the modes' keys, in the tabs' order.
fn character_menu(
    mode: CharacterMenuMode,
    keys: [String; 4],
    rows: &[RowData],
    quests: &QuestLog,
) -> impl Scene {
    let contents: Box<dyn SceneList> = Box::new(menu_contents(mode, keys, rows, quests));
    bsn! {
        @PanelDialogStyle { @contents: {contents} }
        #CharacterMenu
        CharacterMenu
        ScreenDialog({GameScreen::CharacterMenu})
        on(close_requested)
    }
}

/// The tabs, focus starting on `mode`'s, and every mode's panel under them.
fn menu_contents(
    mode: CharacterMenuMode,
    keys: [String; 4],
    rows: &[RowData],
    quests: &QuestLog,
) -> impl SceneList {
    let tabs: Vec<Box<dyn SceneList>> = CharacterMenuMode::ALL
        .into_iter()
        .zip(keys)
        .map(|(tab, key)| -> Box<dyn SceneList> {
            if tab == mode {
                Box::new(bsn_list! { @menu_tab(tab, key) DialogStart })
            } else {
                Box::new(bsn_list! { @menu_tab(tab, key) })
            }
        })
        .collect();
    let panels: Vec<_> = CharacterMenuMode::ALL
        .into_iter()
        .map(|panel| {
            let contents: Box<dyn SceneList> = match panel {
                CharacterMenuMode::Items => Box::new(items_panel(rows)),
                CharacterMenuMode::Skills => Box::new(placeholder("Skills are not built yet.")),
                CharacterMenuMode::Party => Box::new(placeholder("The party is not built yet.")),
                CharacterMenuMode::Quests => quests_panel(quests),
            };
            menu_panel(panel, contents)
        })
        .collect();
    bsn_list! {
        Node {
            justify_content: JustifyContent::Center,
            column_gap: px(24),
            border: UiRect::bottom(px(1)),
        }
        BorderColor::all(PANEL_EDGE)
        TabList
        on(tab_selected)
        Children [ {tabs} ]
        --
        {panels}
    }
}

/// A mode's tab: its icon, its name and its key. `show_mode` colors it.
fn menu_tab(mode: CharacterMenuMode, key: String) -> impl Scene {
    let icon = mode.icon();
    let hint: Vec<_> = (!key.is_empty())
        .then(|| key_hint(key))
        .into_iter()
        .collect();
    bsn! {
        Node {
            align_items: AlignItems::Center,
            column_gap: px(8),
            padding: UiRect::axes(px(10), px(4)),
            border: UiRect::bottom(px(3)),
        }
        Name({format!("{}Tab", mode.caption())})
        MenuTab(mode)
        Tab
        AutoDirectionalNavigation
        BorderColor::all(Color::NONE)
        // Inside the tab, clear of the line under the strip.
        Outline { width: px(1), offset: px(-2), color: Color::NONE }
        on(tab_activated)
        Children [
            Node { width: px(TAB_ICON_SIZE), height: px(TAB_ICON_SIZE) }
            ImageNode { image: icon }
            --
            Text({mode.caption().to_owned()})
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TAB_TEXT_SIZE),
            }
            TextColor(DIM_COLOR)
            --
            {hint}
        ]
    }
}

/// A key's name in a box.
fn key_hint(key: String) -> impl Scene {
    bsn! {
        Node {
            padding: UiRect::axes(px(5), px(1)),
            border: UiRect::all(px(1)),
        }
        BorderColor::all(DIM_COLOR)
        Children [
            Text(key)
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor(DIM_COLOR)
        ]
    }
}

/// A mode's panel, filling the menu under the tabs; hidden until `show_mode` shows it.
fn menu_panel(mode: CharacterMenuMode, contents: Box<dyn SceneList>) -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            min_height: px(0),
            row_gap: px(8),
        }
        Name({format!("{}Panel", mode.caption())})
        MenuPanel(mode)
        Visibility::Hidden
        Children [ {contents} ]
    }
}

pub(crate) fn placeholder(text: &str) -> impl SceneList {
    let text = text.to_owned();
    bsn_list! {
        Text(text)
        TextFont {
            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
            font_size: FontSize::Px(TEXT_SIZE),
        }
        TextColor(DIM_COLOR)
    }
}

/// The inventory, and the description under it.
fn items_panel(rows: &[RowData]) -> impl SceneList {
    let list = inventory_list(rows);
    bsn_list! {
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

/// A heading per category, then its rows.
fn inventory_list(rows: &[RowData]) -> Vec<Box<dyn SceneList>> {
    if rows.is_empty() {
        return vec![Box::new(placeholder("Carrying nothing."))];
    }
    let mut list: Vec<Box<dyn SceneList>> = Vec::new();
    let mut heading: Option<&(i32, String)> = None;
    for (index, row) in rows.iter().enumerate() {
        if heading != Some(&row.category) {
            heading = Some(&row.category);
            list.push(Box::new(category_heading(row.category.1.clone())));
        }
        list.push(Box::new(bsn_list! { @inventory_row(index, row) }));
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
    let icon = item_icon(&row.icon, ICON_BOX, ICON_HEIGHT);
    let name = row.name.clone();
    let count = count_text(row.count);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_modes_key_opens_the_menu_shows_its_mode_and_closes_from_there() {
        use CharacterMenuMode::{Items, Skills};
        let menu = GameScreen::CharacterMenu;
        assert_eq!(
            menu_key_effect(GameScreen::None, Items, Skills),
            Some(MenuKeyEffect::Open)
        );
        // On the mode it last showed too.
        assert_eq!(
            menu_key_effect(GameScreen::None, Items, Items),
            Some(MenuKeyEffect::Open)
        );
        assert_eq!(
            menu_key_effect(menu, Items, Skills),
            Some(MenuKeyEffect::Show)
        );
        assert_eq!(
            menu_key_effect(menu, Skills, Skills),
            Some(MenuKeyEffect::Close)
        );
        assert_eq!(menu_key_effect(GameScreen::Reader, Items, Skills), None);
    }
}
