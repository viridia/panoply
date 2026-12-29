//! The character menu's Quests tab: the quests the player has begun, the active under one heading
//! and the finished under another, and beside them what the selected one asks now.
//!
//! The selected quest is the one whose row last had focus, so a click and an arrow both select it,
//! and it stays selected as focus moves on to a tab. Pointing at a row only highlights it.

use bevy::{
    input_focus::{
        tab_navigation::TabIndex, InputFocus, InputFocusVisible, IsFocused, IsFocusedHelper,
    },
    picking::events::{PointerEnter, PointerLeave},
    prelude::*,
    scene::{bsn, bsn_list, on, Scene, SceneList},
    text::FontSourceTemplate,
    ui::auto_directional_navigation::AutoDirectionalNavigation,
    ui_widgets::ScrollArea,
};
use panoply_core::GAME_UI_FONT;
use panoply_game_ui::PANEL_EDGE;
use panoply_quests::quest_stage;
use panoply_saga::quest::{QuestInstance, QuestOutcome, QuestStage, RunningQuests};

use crate::character_menu::{placeholder, DIM_COLOR, TEXT_COLOR};

/// The list's share of the width, in percent.
const LIST_WIDTH: f32 = 40.;
const PANE_PADDING: f32 = 16.;
const HEADING_SIZE: f32 = 14.;
const ROW_SIZE: f32 = 18.;
const TITLE_SIZE: f32 = 28.;
/// Behind the selected row, and behind the row pointed at.
const SELECTED_COLOR: Color = Color::srgba(0.55, 0.75, 0.6, 0.3);
const HOVERED_COLOR: Color = Color::srgba(0.55, 0.75, 0.6, 0.12);

/// The quests the tab lists, as the menu opened, in the order it lists them.
#[derive(Resource, Default)]
pub(crate) struct QuestLog {
    quests: Vec<LoggedQuest>,
    selected: usize,
}

struct LoggedQuest {
    title: String,
    hint: String,
    /// How it ended, or `None` while it is active.
    outcome: Option<QuestOutcome>,
}

impl LoggedQuest {
    fn status(&self) -> &'static str {
        match self.outcome {
            None => "Active",
            Some(QuestOutcome::Completed) => "Completed",
            Some(QuestOutcome::Failed) => "Failed",
        }
    }
}

/// The quest row pointed at, if any.
#[derive(Resource, Default)]
struct HoveredQuest(Option<usize>);

/// Marks a row by its quest's index in [`QuestLog`].
#[derive(Component, Default, Clone, Copy)]
struct QuestRow(usize);

/// Marks a text that shows a part of the selected quest.
#[derive(Component, Default, Clone, Copy)]
enum QuestText {
    #[default]
    Title,
    Status,
    Hint,
}

pub(crate) struct QuestsTabPlugin;

impl Plugin for QuestsTabPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<QuestLog>()
            .init_resource::<HoveredQuest>()
            .add_systems(Update, show_selected_quest.run_if(quest_look_changed));
    }
}

impl QuestLog {
    /// The quests begun, the first selected.
    pub(crate) fn read(world: &World) -> Self {
        let quests = world
            .resource::<RunningQuests>()
            .iter()
            .filter_map(|(_, entity)| {
                let stage = quest_stage(world, entity)?;
                if stage == QuestStage::UNSTARTED {
                    return None;
                }
                let quest = world.get::<QuestInstance>(entity)?.quest();
                Some(LoggedQuest {
                    title: quest.title.clone(),
                    hint: quest.hint(stage).unwrap_or_default().to_owned(),
                    outcome: quest.stage(stage)?.outcome,
                })
            })
            .collect();
        Self::sorted(quests)
    }

    /// The active first, then the finished, each by title.
    fn sorted(mut quests: Vec<LoggedQuest>) -> Self {
        quests
            .sort_by(|a, b| (a.outcome.is_some(), &a.title).cmp(&(b.outcome.is_some(), &b.title)));
        Self {
            quests,
            selected: 0,
        }
    }
}

/// The list, and the selected quest beside it.
pub(crate) fn quests_panel(log: &QuestLog) -> Box<dyn SceneList> {
    if log.quests.is_empty() {
        return Box::new(placeholder("No quests yet."));
    }
    let list = quest_list(log);
    Box::new(bsn_list! {
        Node { flex_grow: 1., min_height: px(0) }
        Children [
            #QuestList
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.,
                width: percent(LIST_WIDTH),
                padding: UiRect::right(px(PANE_PADDING)),
                row_gap: px(2),
                border: UiRect::right(px(1)),
                overflow: Overflow::scroll_y(),
            }
            BorderColor::all(PANEL_EDGE)
            ScrollArea
            Children [ {list} ]
            --
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                padding: UiRect::axes(px(PANE_PADDING * 1.5), px(PANE_PADDING)),
                row_gap: px(8),
            }
            Children [
                #QuestTitle
                @quest_text(QuestText::Title, TITLE_SIZE, TEXT_COLOR)
                --
                #QuestStatus
                @quest_text(QuestText::Status, HEADING_SIZE, DIM_COLOR)
                --
                #QuestHint
                @quest_text(QuestText::Hint, ROW_SIZE, TEXT_COLOR)
            ]
        ]
    })
}

/// A text of the detail, which `show_selected_quest` fills.
fn quest_text(part: QuestText, size: f32, color: Color) -> impl Scene {
    bsn! {
        Text({String::new()})
        QuestText::from(part)
        TextFont {
            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
            font_size: FontSize::Px(size),
        }
        TextColor(color)
    }
}

/// A heading over the active quests and one over the finished, each only if it has any.
fn quest_list(log: &QuestLog) -> Vec<Box<dyn SceneList>> {
    let mut list: Vec<Box<dyn SceneList>> = Vec::new();
    let mut finished = None;
    for (index, quest) in log.quests.iter().enumerate() {
        let ended = quest.outcome.is_some();
        if finished != Some(ended) {
            finished = Some(ended);
            let heading = if ended { "Finished" } else { "Active" };
            list.push(Box::new(quest_heading(heading)));
        }
        list.push(Box::new(bsn_list! { @quest_row(index, quest) }));
    }
    list
}

fn quest_heading(text: &str) -> impl SceneList {
    let text = text.to_owned();
    bsn_list! {
        Text(text)
        Node { margin: UiRect::top(px(8)) }
        TextFont {
            font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
            font_size: FontSize::Px(HEADING_SIZE),
        }
        TextColor(DIM_COLOR)
    }
}

/// A quest's title, and how it ended if it has.
fn quest_row(index: usize, quest: &LoggedQuest) -> impl Scene {
    let title = quest.title.clone();
    let ending = quest
        .outcome
        .map_or(String::new(), |_| quest.status().to_owned());
    bsn! {
        Node {
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            column_gap: px(12),
            padding: UiRect::axes(px(10), px(8)),
        }
        Name({quest.title.clone()})
        QuestRow(index)
        TabIndex(0)
        AutoDirectionalNavigation
        BackgroundColor(Color::NONE)
        // Inside the row, since the list clips what is outside it.
        Outline { width: px(1), offset: px(-1), color: Color::NONE }
        on(row_entered)
        on(row_left)
        Children [
            Text(title)
            Node { flex_grow: 1., flex_basis: px(0) }
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(ROW_SIZE),
            }
            TextColor(TEXT_COLOR)
            --
            Text(ending)
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(HEADING_SIZE),
            }
            TextColor(DIM_COLOR)
        ]
    }
}

fn row_entered(enter: On<PointerEnter>, rows: Query<&QuestRow>, mut hovered: ResMut<HoveredQuest>) {
    if let Ok(&QuestRow(row)) = rows.get(enter.event_target()) {
        hovered.0 = Some(row);
    }
}

/// Leave comes before the next row's Enter, so the highlight moves at once.
fn row_left(leave: On<PointerLeave>, rows: Query<&QuestRow>, mut hovered: ResMut<HoveredQuest>) {
    if let Ok(&QuestRow(row)) = rows.get(leave.event_target()) {
        if hovered.0 == Some(row) {
            hovered.0 = None;
        }
    }
}

/// Whether the tab has just been built, or the selection or a row's look may have changed.
fn quest_look_changed(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    hovered: Res<HoveredQuest>,
    added: Query<(), Added<QuestText>>,
) -> bool {
    focus.is_changed() || visible.is_changed() || hovered.is_changed() || !added.is_empty()
}

/// Selects the quest whose row has focus, if one does, marks its row, and shows it in the detail.
fn show_selected_quest(
    focus: Res<InputFocus>,
    helper: IsFocusedHelper,
    hovered: Res<HoveredQuest>,
    mut log: ResMut<QuestLog>,
    mut rows: Query<(Entity, &QuestRow, &mut BackgroundColor, &mut Outline)>,
    mut texts: Query<(&QuestText, &mut Text)>,
) {
    if let Some((_, &QuestRow(row), ..)) = focus.get().and_then(|focused| rows.get(focused).ok()) {
        log.selected = row;
    }
    for (entity, &QuestRow(row), mut background, mut outline) in &mut rows {
        let fill = if row == log.selected {
            SELECTED_COLOR
        } else if hovered.0 == Some(row) {
            HOVERED_COLOR
        } else {
            Color::NONE
        };
        background.set_if_neq(BackgroundColor(fill));
        let edge = if helper.is_focus_visible(entity) {
            TEXT_COLOR
        } else {
            Color::NONE
        };
        if outline.color != edge {
            outline.color = edge;
        }
    }
    let Some(quest) = log.quests.get(log.selected) else {
        return;
    };
    for (part, mut text) in &mut texts {
        let shown = match part {
            QuestText::Title => quest.title.as_str(),
            QuestText::Status => quest.status(),
            QuestText::Hint => quest.hint.as_str(),
        };
        if text.0 != shown {
            text.0 = shown.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::input_focus::FocusCause;

    use super::*;

    fn quest(title: &str, outcome: Option<QuestOutcome>) -> LoggedQuest {
        LoggedQuest {
            title: title.into(),
            hint: format!("{title}'s hint"),
            outcome,
        }
    }

    fn log() -> QuestLog {
        QuestLog::sorted(vec![
            quest("Apples", Some(QuestOutcome::Failed)),
            quest("Up in Arms", None),
            quest("A Free Lunch", Some(QuestOutcome::Completed)),
            quest("Plough Share", None),
        ])
    }

    #[test]
    fn active_quests_come_before_finished_ones_each_by_title() {
        let titles: Vec<String> = log().quests.into_iter().map(|quest| quest.title).collect();
        assert_eq!(
            titles,
            ["Plough Share", "Up in Arms", "A Free Lunch", "Apples"]
        );
    }

    #[test]
    fn a_quest_stays_shown_once_focus_leaves_its_row() {
        let mut app = App::new();
        app.init_resource::<InputFocus>()
            .init_resource::<InputFocusVisible>()
            .add_plugins(QuestsTabPlugin)
            .insert_resource(log());
        let world = app.world_mut();
        let rows = [0, 1].map(|row| {
            world
                .spawn((
                    QuestRow(row),
                    BackgroundColor(Color::NONE),
                    Outline::default(),
                ))
                .id()
        });
        let hint = world.spawn((QuestText::Hint, Text::default())).id();
        let tab = world.spawn_empty().id();
        let shown = |app: &App| app.world().get::<Text>(hint).unwrap().0.clone();

        app.update();
        assert_eq!(shown(&app), "Plough Share's hint");
        for focused in [rows[1], tab] {
            app.world_mut()
                .resource_mut::<InputFocus>()
                .set(focused, FocusCause::Navigated);
            app.update();
            assert_eq!(shown(&app), "Up in Arms's hint");
        }
    }
}
