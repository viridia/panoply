//! The dialog a `StartingContents` row opens: every item exemplar under a heading per category, in
//! the categories' order, each with a count, zero unless the contents hold it, and by its display
//! name, followed by its name in lists where items share a display name. So that the few
//! items held stand out, a name is dim while its count is zero, and a heading counts its items
//! held. A filter box below the list narrows it (`search_filter`), matching an item's display
//! name or its name in lists. Save writes the nonzero counts as one edit; an item the dialog did
//! not list, as one whose catalog failed to load, is kept. Cancel, Esc or a click outside closes
//! it.

use std::{collections::BTreeMap, sync::Arc};

use bevy::{
    feathers::{
        constants::icons,
        controls::{
            ButtonVariant, FeathersButton, FeathersDialog, FeathersDialogBody, FeathersDialogClose,
            FeathersDialogFooter, FeathersDialogHeader, FeathersNumberInput, FeathersScrollbar,
            FeathersTextInput, FeathersTextInputContainer, FeathersToolButton, HardLimit,
        },
        display::{icon, label},
        theme::{ThemeTextColor, ThemeToken, ThemedText},
        tokens,
    },
    input_focus::AutoFocus,
    prelude::*,
    reflect::ParsedPath,
    text::{EditableText, FontStyle, Placeholder},
    ui_widgets::{
        Activate, ControlOrientation, NumericValue, RequestClose, ScrollArea, ValueChange,
    },
};
use panoply_exemplar::{Exemplar, InstanceKind};
use panoply_items::{Item, ItemCategory, StartingContents};

use crate::{
    exemplar_list::named_exemplars,
    properties::edit::{PropertyEdits, PropertyRoot},
    search_filter::SearchFilter,
    TEXT_BRIGHT,
};

pub(crate) struct ContentsDialogPlugin;

impl Plugin for ContentsDialogPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(seed_count)
            .add_systems(Update, (filter_rows, show_counts));
    }
}

/// A dialog's root: the field it edits, and the contents as it opened.
#[derive(Component)]
struct ContentsDialog {
    root: Arc<dyn PropertyRoot>,
    path: ParsedPath,
    had: StartingContents,
}

/// An item's count input: the item's exemplar path, and the count it opened with.
#[derive(Component, Clone, Default)]
struct ItemCount {
    path: String,
    count: u32,
}

/// Marks an item's name in its row, dim while its count is zero.
#[derive(Component, Clone, Default)]
struct CountLabel;

/// An item's row: its display name and its name in lists, which the filter matches.
#[derive(Component, Clone, Default)]
struct ItemRow {
    shown: String,
    name: String,
}

/// A category's heading and its rows, hidden while the filter hides every row: the category's
/// name.
#[derive(Component, Clone, Default)]
struct CategoryGroup(String);

/// Marks a category's heading, which counts the items in it held, bold while any are.
#[derive(Component, Clone, Default)]
struct CategoryHeading;

/// The filter box.
#[derive(Component, Clone, Default)]
struct ContentsFilter;

/// The items listed under one category's heading: each one's display name, its name in lists
/// (the row's), and its path.
type CategoryItems = Vec<(String, String, String)>;

/// Opens the dialog for the `StartingContents` at `path` within `root`'s value, which holds
/// `had`.
pub(crate) fn open_contents_dialog(
    In((root, path, had)): In<(Arc<dyn PropertyRoot>, ParsedPath, StartingContents)>,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    categories: Res<Assets<ItemCategory>>,
    mut commands: Commands,
) {
    // Keyed by order, then name, so headings come in the inventory's order.
    let mut groups: BTreeMap<(i32, String), CategoryItems> = BTreeMap::new();
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    for (name, id) in named_exemplars(&server, &exemplars, Some(InstanceKind::Item)) {
        let (Some(exemplar), Some(path)) = (exemplars.get(id), server.get_path(id)) else {
            continue;
        };
        if exemplar.0.is_abstract {
            continue;
        }
        let shown = exemplar
            .0
            .display_name
            .clone()
            .unwrap_or_else(|| name.clone());
        let heading = Exemplar::find_aspect::<Item>(&exemplars, id)
            .and_then(|item| ItemCategory::at(&server, &categories, &item.category.0))
            .map_or((i32::MAX, "No category".to_string()), |category| {
                (category.order, category.name.clone())
            });
        *uses.entry(shown.clone()).or_default() += 1;
        groups
            .entry(heading)
            .or_default()
            .push((shown, name, path.to_string()));
    }
    let rows: Vec<Box<dyn SceneList>> = groups
        .into_iter()
        .map(|((_, heading), mut items)| {
            items.sort();
            group_rows(heading, &items, &uses, &had)
        })
        .collect();
    let rows: Box<dyn SceneList> = Box::new(rows);
    commands.spawn_scene(dialog(rows)).insert((
        Name::new("ContentsDialog"),
        ContentsDialog { root, path, had },
    ));
}

/// A category's heading, then a count row per item in it. An item whose display name `uses`
/// counts more than once is told apart by its name in lists, after it.
fn group_rows(
    heading: String,
    items: &CategoryItems,
    uses: &BTreeMap<String, usize>,
    had: &StartingContents,
) -> Box<dyn SceneList> {
    let rows: Vec<Box<dyn SceneList>> = items
        .iter()
        .map(|(shown, name, path)| {
            let caption = match uses.get(shown) {
                Some(&count) if count > 1 => format!("{shown} ({name})"),
                _ => shown.clone(),
            };
            let count = had.0.get(path).copied().unwrap_or(0);
            count_row(&caption, shown, name, path, count)
        })
        .collect();
    let rows: Box<dyn SceneList> = Box::new(rows);
    Box::new(bsn! {
        CategoryGroup({heading.clone()})
        Node { flex_direction: FlexDirection::Column }
        Children [
            @label(heading.clone())
            CategoryHeading
            Node { margin: UiRect::top(px(6)) }
            --
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                padding: UiRect::left(px(12)),
            }
            Children [ {rows} ]
        ]
    })
}

/// The row of the item at `path`, named `name`, with display name `shown`: `caption`, and an
/// input, named `count`, holding `count`.
fn count_row(
    caption: &str,
    shown: &str,
    name: &str,
    path: &str,
    count: u32,
) -> Box<dyn SceneList> {
    let caption = caption.to_string();
    let (shown, name, path) = (shown.to_string(), name.to_string(), path.to_string());
    Box::new(bsn! {
        Name({name.clone()})
        ItemRow { shown: {shown.clone()}, name: {name.clone()} }
        Node {
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            @label(caption.clone())
            CountLabel
            // Sized by the row, not the name, so every input starts at the same place.
            Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0) }
            --
            @FeathersNumberInput
            #count
            ItemCount { path: {path.clone()}, count: {count} }
            Node { width: px(88), flex_grow: 0.0, flex_shrink: 0.0 }
            on(keep_count)
        ]
    })
}

/// Observer giving a count input its count and limits as it spawns.
fn seed_count(add: On<Add<ItemCount>>, counts: Query<&ItemCount>, mut commands: Commands) {
    let Ok(count) = counts.get(add.entity) else {
        return;
    };
    commands.entity(add.entity).insert((
        NumericValue::I64(i64::from(count.count)),
        HardLimit::i64(0..=i64::from(u32::MAX)),
    ));
}

/// Shows what is held, so that the few items held stand out in a long list as checked boxes would:
/// each item's name dim while its count is zero and bright while it is not, and each heading the
/// number of its items held, bold while there are any. Run as counts change, and as names and
/// headings spawn, which can be after their counts: whatever came first, the last word is this.
fn show_counts(
    changed: Query<(), (With<ItemCount>, Changed<NumericValue>)>,
    spawned: Query<(), Or<(Added<CountLabel>, Added<CategoryHeading>)>>,
    groups: Query<(Entity, &CategoryGroup)>,
    rows: Query<Entity, With<ItemRow>>,
    children: Query<&Children>,
    counts: Query<&NumericValue, With<ItemCount>>,
    labels: Query<&ThemeTextColor, With<CountLabel>>,
    mut headings: Query<(&mut Text, &mut TextFont), With<CategoryHeading>>,
    mut commands: Commands,
) {
    if changed.is_empty() && spawned.is_empty() {
        return;
    }
    for (group, CategoryGroup(name)) in &groups {
        let mut held = 0;
        for row in children
            .iter_descendants(group)
            .filter(|e| rows.contains(*e))
        {
            let count = children
                .iter_descendants(row)
                .find_map(|e| counts.get(e).ok())
                .map_or(0, |value| counted(*value));
            held += usize::from(count > 0);
            let color = count_color(count);
            for label in children.iter_descendants(row) {
                if labels.get(label).is_ok_and(|current| current.0 != color) {
                    commands.entity(label).insert(ThemeTextColor(color.clone()));
                }
            }
        }
        let (text, weight) = match held {
            0 => (name.clone(), FontWeight::NORMAL),
            held => (format!("{name} ({held})"), FontWeight::BOLD),
        };
        for heading in children.iter_descendants(group) {
            if let Ok((mut shown, mut font)) = headings.get_mut(heading) {
                shown.set_if_neq(Text(text.clone()));
                if font.weight != weight {
                    font.weight = weight;
                }
            }
        }
    }
}

/// The color of an item's name with `count`: dim at zero, else the brightest text.
fn count_color(count: u32) -> ThemeToken {
    match count {
        0 => tokens::TEXT_DIM,
        _ => TEXT_BRIGHT,
    }
}

/// Shows only the rows whose names the filter box matches (`search_filter`), and only the
/// categories with a row shown.
fn filter_rows(
    filters: Query<&EditableText, (With<ContentsFilter>, Changed<EditableText>)>,
    groups: Query<Entity, With<CategoryGroup>>,
    children: Query<&Children>,
    rows: Query<&ItemRow>,
    mut nodes: Query<&mut Node>,
) {
    // One dialog at a time: it is modal.
    let Some(text) = filters.iter().next() else {
        return;
    };
    let filter = SearchFilter::new(text.value().as_ref());
    for group in &groups {
        let mut any = false;
        for row in children.iter_descendants(group) {
            let Ok(item) = rows.get(row) else {
                continue;
            };
            let shown = filter.matches(&item.shown) || filter.matches(&item.name);
            any |= shown;
            set_display(&mut nodes, row, shown);
        }
        set_display(&mut nodes, group, any);
    }
}

/// Shows or hides `entity`'s node, leaving it unchanged if it already is.
fn set_display(nodes: &mut Query<&mut Node>, entity: Entity, shown: bool) {
    let display = if shown { Display::Flex } else { Display::None };
    if let Ok(mut node) = nodes.get_mut(entity) {
        if node.display != display {
            node.display = display;
        }
    }
}

/// Observer on the filter box's ×: empties the box, showing every item again.
fn clear_filter(_: On<Activate>, mut filters: Query<&mut EditableText, With<ContentsFilter>>) {
    for mut filter in &mut filters {
        filter.clear();
    }
}

/// Observer keeping a count input's value as it is typed or dragged.
fn keep_count(change: On<ValueChange<i64>>, mut commands: Commands) {
    commands
        .entity(change.source)
        .insert(NumericValue::I64(change.value));
}

/// The dialog, holding `rows`.
fn dialog(rows: Box<dyn SceneList>) -> impl Scene {
    bsn! {
        @FeathersDialog {
            @width: px(360),
            @contents: { Box::new(dialog_contents(rows)) as Box<dyn SceneList> },
        }
        on(|close: On<RequestClose>, mut commands: Commands| {
            commands.entity(close.event_target()).despawn();
        })
    }
}

/// The contents, in a function of their own, as `aspect_chooser`'s are.
fn dialog_contents(rows: Box<dyn SceneList>) -> impl SceneList {
    bsn_list! {
        @FeathersDialogHeader Children [
            Text("Starting contents") ThemedText
            --
            @FeathersDialogClose
        ]
        --
        @FeathersDialogBody
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            height: vh(60),
            min_height: px(0),
        }
        Children [
            @scrolling(rows)
            --
            // Below the list, as the choosers' are: empty, it shows every item.
            @FeathersTextInputContainer
            Node { flex_grow: 0.0, flex_shrink: 0.0 }
            Children [
                @FeathersTextInput
                #Filter
                ContentsFilter
                Placeholder {
                    text: {"Filter…".to_string()},
                    font_style: {Some(FontStyle::Italic)},
                }
                AutoFocus
                --
                @FeathersToolButton {
                    @variant: ButtonVariant::Plain,
                    @caption: bsn! { @icon(icons::X) },
                }
                #ClearFilter
                on(clear_filter)
            ]
        ]
        --
        @FeathersDialogFooter Children [
            @FeathersButton { @caption: bsn! { Text("Cancel") ThemedText } }
            #Cancel
            on(|activate: On<Activate>, mut commands: Commands| {
                commands.trigger(RequestClose { source: activate.event_target() });
            })
            --
            @FeathersButton {
                @caption: bsn! { Text("Save") ThemedText },
                @variant: ButtonVariant::Primary,
            }
            #Save
            on(save_contents)
        ]
    }
}

/// `rows`, scrolling, with a scrollbar at their right, as `model_picker`'s tree has.
fn scrolling(rows: Box<dyn SceneList>) -> impl Scene {
    bsn! {
        Node { flex_grow: 1.0, min_height: px(0) }
        Children [
            #List
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                min_height: px(0),
                padding: UiRect::right(px(14)),
                overflow: Overflow::scroll_y(),
            }
            ScrollArea
            Children [ {rows} ]
            --
            @FeathersScrollbar {
                @target: #List,
                @orientation: {ControlOrientation::Vertical}
            }
            Node {
                position_type: PositionType::Absolute,
                right: px(4),
                top: px(0),
                bottom: px(0),
                width: px(6),
            }
        ]
    }
}

/// Observer on Save: asks for the counts the dialog holds to become the contents, unless they are
/// as they were, then closes it.
fn save_contents(
    activate: On<Activate>,
    dialogs: Query<&ContentsDialog>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    counts: Query<(&ItemCount, &NumericValue)>,
    mut edits: ResMut<PropertyEdits>,
    mut commands: Commands,
) {
    let Some((entity, dialog)) = parents
        .iter_ancestors(activate.event_target())
        .find_map(|e| dialogs.get(e).ok().map(|dialog| (e, dialog)))
    else {
        return;
    };
    let listed = children
        .iter_descendants(entity)
        .filter_map(|e| counts.get(e).ok())
        .map(|(item, value)| (item.path.clone(), counted(*value)));
    let contents = StartingContents(counted_contents(&dialog.had, listed));
    if contents != dialog.had {
        edits.set(&dialog.root, dialog.path.clone(), contents);
    }
    commands.entity(entity).despawn();
}

/// The count an input's value stands for: none below zero.
fn counted(value: NumericValue) -> u32 {
    match value {
        NumericValue::I64(count) => u32::try_from(count.max(0)).unwrap_or(u32::MAX),
        _ => 0,
    }
}

/// The contents `had` with each listed item's count in place of its own: an item counted zero is
/// left out, and one the dialog did not list keeps its count.
fn counted_contents(
    had: &StartingContents,
    listed: impl Iterator<Item = (String, u32)>,
) -> BTreeMap<String, u32> {
    let mut contents = had.0.clone();
    for (path, count) in listed {
        if count == 0 {
            contents.remove(&path);
        } else {
            contents.insert(path, count);
        }
    }
    contents
}

#[cfg(test)]
mod tests {
    use super::*;

    const COIN: &str = "exemplars/items.exem.json#Drachma";
    const SWORD: &str = "exemplars/weapons.exem.json#Sabre";
    const LOST: &str = "exemplars/lost.exem.json#Ghost";

    #[test]
    fn counts_replace_the_listed_items_and_keep_the_rest() {
        let had = StartingContents(
            [
                (COIN.to_string(), 4),
                (SWORD.to_string(), 1),
                (LOST.to_string(), 2),
            ]
            .into(),
        );
        let listed = [(COIN.to_string(), 9), (SWORD.to_string(), 0)].into_iter();
        let counted = counted_contents(&had, listed);
        assert_eq!(
            counted,
            [(COIN.to_string(), 9), (LOST.to_string(), 2)].into()
        );
    }

    #[test]
    fn a_count_below_zero_is_none() {
        assert_eq!(counted(NumericValue::I64(-3)), 0);
        assert_eq!(counted(NumericValue::I64(7)), 7);
    }
}
