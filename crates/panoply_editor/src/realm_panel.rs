//! Realm mode's panel: stats about the map; below them, the map size control over Create Realm and
//! Change Realm, beside the nav points with Go, Rename, + and −. Go, a double-click or Enter travels
//! to the selected point; Rename asks for its new name; + names the current view as a new point,
//! through the text-entry dialog; − removes the selected point. Rename, + and − change the nav
//! points in memory, where the list shows them at once, mark them unsaved for the save button, and
//! can be undone.

use std::borrow::Cow;

use bevy::{
    ecs::system::SystemParam,
    feathers::{
        containers::{group, group_body},
        controls::FeathersButton,
        display::label_dim,
        theme::ThemedText,
    },
    platform::collections::HashSet,
    prelude::*,
    ui::InteractionDisabled,
    ui_widgets::Activate,
};
use bevy_immediate::{
    attach::{BevyImmediateAttachPlugin, ImmediateAttach},
    ui::{text::ImmUiText, CapsUiFeathers},
    Imm,
};
use panoply_core::{
    realm::HiddenRealm, GotoLocation, NavPoint, NavPointsAsset, NavPointsHandleResource, Realm,
    Viewpoint,
};
use panoply_saga::ScriptModuleAsset;
use panoply_terrain::PARCEL_SIZE;

use crate::{
    chooser::{chooser_dialog, ActivateChooserItem, Chooser, ItemChosen},
    map_size::map_size_control,
    mode_selector::EditorMode,
    nav_point_list::{nav_point_chooser, Travel},
    new_realm::{realm_name_rule, CreateRealm},
    text_entry::{
        text_entry_dialog, text_entry_dialog_with_list, text_entry_dialog_with_rule, TextEntered,
    },
    undo::{UndoAction, UndoStack},
    unsaved::UnsavedAssets,
};

/// The panel's root.
#[derive(Component, Default, Clone)]
pub struct RealmPanel;

/// The root of the immediate-mode stats.
#[derive(Component, Default, Clone)]
struct RealmStats;

/// A button disabled while no nav point is selected: Go, Rename and −.
#[derive(Component, Default, Clone)]
struct NeedsSelection;

pub struct RealmPanelPlugin;

impl Plugin for RealmPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BevyImmediateAttachPlugin::<CapsUiFeathers, RealmStats>::new())
            .add_systems(Update, enable_buttons.run_if(in_state(EditorMode::Realm)));
    }
}

/// The panel, which `PanelBody` shows while in realm mode.
pub(crate) fn realm_panel() -> impl Scene {
    bsn! {
        #RealmPanel
        RealmPanel
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            flex_grow: 1.0,
            min_height: px(0),
        }
        on(travel_to_activated)
        Children [
            @group() Children [
                @group_body()
                // Feathers pads a group's body by 6; the editor spaces by 4.
                Node { padding: px(4) }
                Children [
                    RealmStats
                    Node { flex_direction: FlexDirection::Column, row_gap: px(4) }
                ]
            ]
            --
            Node { column_gap: px(4), flex_grow: 1.0, min_height: px(0) }
            Children [
                Node { flex_direction: FlexDirection::Column, row_gap: px(4), flex_shrink: 0.0 }
                Children [
                    @map_size_control()
                    --
                    @FeathersButton { @caption: bsn! { Text("Create Realm…") ThemedText } }
                    #CreateRealm
                    on(open_create_realm)
                    --
                    @FeathersButton { @caption: bsn! { Text("Change Realm…") ThemedText } }
                    #ChangeRealm
                    on(open_change_realm)
                ]
                --
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    flex_grow: 1.0,
                    min_width: px(0),
                }
                Children [
                    @nav_point_chooser()
                    --
                    Node { justify_content: JustifyContent::FlexEnd, column_gap: px(4) }
                    Children [
                        @FeathersButton { @caption: bsn! { Text("Go") ThemedText } }
                        #Go
                        NeedsSelection
                        InteractionDisabled
                        on(go)
                        --
                        @FeathersButton { @caption: bsn! { Text("Rename…") ThemedText } }
                        #RenameNavPoint
                        NeedsSelection
                        InteractionDisabled
                        on(open_rename_dialog)
                        --
                        @FeathersButton { @caption: bsn! { Text("+") ThemedText } }
                        #AddNavPoint
                        on(open_add_dialog)
                        --
                        @FeathersButton { @caption: bsn! { Text("−") ThemedText } }
                        #RemoveNavPoint
                        NeedsSelection
                        InteractionDisabled
                        on(remove_selected)
                    ]
                ]
            ]
        ]
    }
}

#[derive(SystemParam)]
struct RealmStatsParams<'w, 's> {
    viewpoint: Res<'w, Viewpoint>,
    realms: Query<'w, 's, &'static Realm>,
}

impl ImmediateAttach<CapsUiFeathers> for RealmStats {
    type Params = RealmStatsParams<'static, 'static>;

    /// A row per stat: the viewpoint's realm, its size in parcels, and the view position.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut RealmStatsParams) {
        let realm = params
            .viewpoint
            .realm
            .and_then(|e| params.realms.get(e).ok());
        let position = params.viewpoint.position;
        let rows = [
            ("Realm", realm.map_or("--".into(), |r| r.name.clone())),
            (
                "Size",
                realm.map_or("--".into(), |r| {
                    let size = r.parcel_bounds.size();
                    format!("{} × {} parcels", size.x, size.y)
                }),
            ),
            (
                "View",
                format!("{:.1}, {:.1}, {:.1}", position.x, position.y, position.z),
            ),
        ];
        for (label, value) in rows {
            ui.ch_id(label)
                .on_spawn_insert(|| Node {
                    column_gap: px(4),
                    ..default()
                })
                .add(|ui| {
                    // Feathers' labels style themselves: font and color propagate only through
                    // entities with `ThemedText`, and these rows have none.
                    ui.ch()
                        .on_spawn_apply_scene(move || label_dim(label))
                        .on_spawn_insert(|| Node {
                            width: px(48),
                            flex_shrink: 0.0,
                            ..default()
                        });
                    ui.ch()
                        .on_spawn_apply_scene(|| bevy::feathers::display::label(""))
                        .on_spawn_insert(move || Name::new(label))
                        .text(value);
                });
        }
    }
}

/// The panel's nav point list.
#[derive(SystemParam)]
pub(crate) struct PanelList<'w, 's> {
    panels: Query<'w, 's, Entity, With<RealmPanel>>,
    children: Query<'w, 's, &'static Children>,
    lists: Query<'w, 's, &'static mut Chooser>,
}

impl PanelList<'_, '_> {
    fn entity(&self) -> Option<Entity> {
        let panel = self.panels.iter().next()?;
        self.children
            .iter_descendants(panel)
            .find(|&e| self.lists.contains(e))
    }

    /// The selected point's name; `None` outside realm mode too, where there is no panel.
    pub(crate) fn selected(&self) -> Option<String> {
        self.lists.get(self.entity()?).ok()?.selected.clone()
    }

    pub(crate) fn select(&mut self, name: Option<String>) {
        if let Some(list) = self.entity() {
            self.lists.get_mut(list).unwrap().selected = name;
        }
    }
}

/// Enables Go, Rename and − while a point is selected.
fn enable_buttons(
    list: PanelList,
    panels: Query<Entity, With<RealmPanel>>,
    children: Query<&Children>,
    buttons: Query<Has<InteractionDisabled>, With<NeedsSelection>>,
    mut commands: Commands,
) {
    let Some(panel) = panels.iter().next() else {
        return;
    };
    let selected = list.selected().is_some();
    for button in children.iter_descendants(panel) {
        match (selected, buttons.get(button)) {
            (true, Ok(true)) => {
                commands.entity(button).remove::<InteractionDisabled>();
            }
            (false, Ok(false)) => {
                commands.entity(button).insert(InteractionDisabled);
            }
            _ => {}
        }
    }
}

/// Observer on Go.
fn go(_activate: On<Activate>, list: PanelList, mut travel: Travel) {
    if let Some(name) = list.selected() {
        travel.to(&name);
    }
}

/// Observer on the panel: a double-click or Enter in its list.
fn travel_to_activated(activate: On<ActivateChooserItem>, mut travel: Travel) {
    travel.to(&activate.name);
}

/// Observer on Create Realm: asks for a name that is not taken and can name its files.
fn open_create_realm(_activate: On<Activate>, realms: Query<&Realm>, mut commands: Commands) {
    let taken: HashSet<String> = realms.iter().map(|r| r.name.clone()).collect();
    let dialog = text_entry_dialog_with_rule("Create Realm", "Name", taken, Some(realm_name_rule));
    commands.spawn_scene(dialog).observe(
        |entered: On<TextEntered>, mut creates: MessageWriter<CreateRealm>| {
            creates.write(CreateRealm(entered.text.clone()));
        },
    );
}

/// Observer on Change Realm: asks which realm to go to, of the world's.
fn open_change_realm(
    _activate: On<Activate>,
    realms: Query<&Realm, Without<HiddenRealm>>,
    mut commands: Commands,
) {
    let names = realms.iter().map(|r| r.name.clone()).collect();
    commands
        .spawn_scene(chooser_dialog("Change Realm", "Go", names))
        .insert(Name::new("ChangeRealmDialog"))
        .observe(change_realm);
}

/// Observer on the dialog: moves the view to the chosen realm at the same coordinates, since an
/// underground realm is laid out to match its overland counterpart. A position off that realm's map
/// goes to the middle of the map instead; a realm with no parcels has no map to be off.
fn change_realm(
    chosen: On<ItemChosen>,
    realms: Query<&Realm>,
    viewpoint: Res<Viewpoint>,
    mut gotos: MessageWriter<GotoLocation>,
) {
    let Some(realm) = realms.iter().find(|r| r.name == chosen.name) else {
        return;
    };
    let map = realm.parcel_bounds.as_rect();
    let parcel_size = PARCEL_SIZE as f32;
    let here = viewpoint.position;
    let position = if map.is_empty() || map.contains(here.xz() / parcel_size) {
        here
    } else {
        let center = map.center() * parcel_size;
        Vec3::new(center.x, 0., center.y)
    };
    gotos.write(GotoLocation {
        realm: realm.name.clone(),
        position,
        ..default()
    });
}

/// Observer on +: asks for the new point's name, which must not be taken.
fn open_add_dialog(
    _activate: On<Activate>,
    handle: Res<NavPointsHandleResource>,
    assets: Res<Assets<NavPointsAsset>>,
    mut commands: Commands,
) {
    let taken: HashSet<String> = assets
        .get(&handle.0)
        .map(|points| points.0.iter().map(|p| p.name.clone()).collect())
        .unwrap_or_default();
    commands
        .spawn_scene(text_entry_dialog("New Nav Point", "Name", taken))
        .observe(add_point);
}

/// Observer on the dialog: adds a point named as entered, at the current view, and selects it.
fn add_point(
    entered: On<TextEntered>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    mut edits: NavPointEdits,
    mut list: PanelList,
) {
    let Some(realm) = viewpoint.realm.and_then(|e| realms.get(e).ok()) else {
        warn!("No nav point added: the view is in no realm");
        return;
    };
    edits.make(NavPointChange::Insert {
        index: usize::MAX,
        point: NavPoint {
            name: entered.text.clone(),
            realm: realm.name.clone(),
            pos: viewpoint.position,
            caption: None,
            icon: None,
        },
    });
    list.select(Some(entered.text.clone()));
}

/// Observer on Rename: asks for the selected point's new name, which must not be another's, and
/// says which quests name the point, since their scripts do not follow.
fn open_rename_dialog(
    _activate: On<Activate>,
    list: PanelList,
    handle: Res<NavPointsHandleResource>,
    assets: Res<Assets<NavPointsAsset>>,
    modules: Res<Assets<ScriptModuleAsset>>,
    mut commands: Commands,
) {
    let (Some(name), Some(points)) = (list.selected(), assets.get(&handle.0)) else {
        return;
    };
    let taken = points
        .0
        .iter()
        .map(|point| point.name.clone())
        .filter(|taken| *taken != name)
        .collect();
    let quests = modules
        .iter()
        .flat_map(|(_, asset)| asset.module.quests())
        .filter(|quest| quest.settings.iter().any(|place| place.location == name))
        .map(|quest| quest.title.as_str())
        .collect();
    let label = rename_label(quests);
    commands
        .spawn_scene(text_entry_dialog_with_list(
            "Rename Nav Point",
            &label,
            taken,
            None,
            name.clone(),
            None,
        ))
        .observe(
            move |entered: On<TextEntered>, mut edits: NavPointEdits, mut list: PanelList| {
                if entered.text == name {
                    return;
                }
                edits.make(NavPointChange::Rename {
                    name: name.clone(),
                    to: entered.text.clone(),
                });
                list.select(Some(entered.text.clone()));
            },
        );
}

/// The rename box's label, warning of the quests, by title, that name the point.
fn rename_label(mut quests: Vec<&str>) -> String {
    quests.sort_unstable();
    quests.dedup();
    if quests.is_empty() {
        "Name".into()
    } else {
        format!(
            "Name (also change it in the script of: {})",
            quests.join(", ")
        )
    }
}

/// Observer on −: removes the selected point.
fn remove_selected(_activate: On<Activate>, mut edits: NavPointEdits, mut list: PanelList) {
    let Some(name) = list.selected() else {
        return;
    };
    edits.make(NavPointChange::Remove { name });
    list.select(None);
}

/// What Rename, +, − and the gizmo need to change the nav points.
#[derive(SystemParam)]
pub(crate) struct NavPointEdits<'w> {
    handle: Res<'w, NavPointsHandleResource>,
    assets: ResMut<'w, Assets<NavPointsAsset>>,
    unsaved: ResMut<'w, UnsavedAssets>,
    history: ResMut<'w, UndoStack>,
    mode: Res<'w, State<EditorMode>>,
}

impl NavPointEdits<'_> {
    pub(crate) fn point(&self, name: &str) -> Option<&NavPoint> {
        let points = self.assets.get(&self.handle.0)?;
        points.0.iter().find(|point| point.name == name)
    }

    /// Makes `change`, marks the points unsaved, and records how to reverse it.
    pub(crate) fn make(&mut self, change: NavPointChange) {
        let Some(mut points) = self.assets.get_mut(&self.handle.0) else {
            return;
        };
        let Some(inverse) = change.make(&mut points.0) else {
            return;
        };
        self.unsaved.mark(&self.handle.0);
        self.history.push(
            *self.mode.get(),
            NavPointUndo {
                asset: self.handle.0.id(),
                change: inverse,
            },
        );
    }
}

/// One edit to the list of nav points.
pub(crate) enum NavPointChange {
    /// Adds a point at `index`, or last if the list is shorter.
    Insert { index: usize, point: NavPoint },
    /// Removes the point called `name`.
    Remove { name: String },
    /// Puts the point called `name` at `pos`.
    Move { name: String, pos: Vec3 },
    /// Gives the point called `name` the name `to`.
    Rename { name: String, to: String },
}

impl NavPointChange {
    /// Makes the change and returns its inverse, or `None` if the point it names is not there.
    /// Reinserting at the index removed from keeps the file's order.
    fn make(&self, points: &mut Vec<NavPoint>) -> Option<NavPointChange> {
        match self {
            NavPointChange::Insert { index, point } => {
                points.insert((*index).min(points.len()), point.clone());
                Some(NavPointChange::Remove {
                    name: point.name.clone(),
                })
            }
            NavPointChange::Remove { name } => {
                let index = points.iter().position(|p| &p.name == name)?;
                Some(NavPointChange::Insert {
                    index,
                    point: points.remove(index),
                })
            }
            NavPointChange::Move { name, pos } => {
                let point = points.iter_mut().find(|p| &p.name == name)?;
                Some(NavPointChange::Move {
                    name: name.clone(),
                    pos: std::mem::replace(&mut point.pos, *pos),
                })
            }
            NavPointChange::Rename { name, to } => {
                let point = points.iter_mut().find(|p| &p.name == name)?;
                point.name = to.clone();
                Some(NavPointChange::Rename {
                    name: to.clone(),
                    to: name.clone(),
                })
            }
        }
    }
}

/// Makes a [`NavPointChange`] from the history.
struct NavPointUndo {
    asset: AssetId<NavPointsAsset>,
    change: NavPointChange,
}

impl UndoAction for NavPointUndo {
    fn apply(self: Box<Self>, world: &mut World) -> Box<dyn UndoAction> {
        let inverse = world
            .resource_mut::<Assets<NavPointsAsset>>()
            .get_mut(self.asset)
            .and_then(|mut points| self.change.make(&mut points.0));
        let Some(change) = inverse else {
            warn!("{} did nothing: the nav point is gone", self.label());
            return self;
        };
        world.resource_mut::<UnsavedAssets>().mark(self.asset);
        Box::new(NavPointUndo {
            asset: self.asset,
            change,
        })
    }

    fn label(&self) -> Cow<'static, str> {
        match &self.change {
            NavPointChange::Insert { point, .. } => format!("Add nav point {}", point.name),
            NavPointChange::Remove { name } => format!("Remove nav point {name}"),
            NavPointChange::Move { name, .. } => format!("Move nav point {name}"),
            NavPointChange::Rename { name, to } => format!("Rename nav point {name} to {to}"),
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(name: &str) -> NavPoint {
        NavPoint {
            name: name.into(),
            realm: "playground".into(),
            pos: Vec3::ZERO,
            caption: None,
            icon: None,
        }
    }

    fn names(points: &[NavPoint]) -> Vec<&str> {
        points.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn undoing_a_removal_restores_the_order() {
        let mut points = vec![point("a"), point("b"), point("c")];
        let remove = NavPointChange::Remove { name: "b".into() };
        let insert = remove.make(&mut points).unwrap();
        assert_eq!(names(&points), ["a", "c"]);
        insert.make(&mut points).unwrap();
        assert_eq!(names(&points), ["a", "b", "c"]);
    }

    #[test]
    fn an_index_past_the_end_appends() {
        let mut points = vec![point("a")];
        let insert = NavPointChange::Insert {
            index: usize::MAX,
            point: point("b"),
        };
        insert.make(&mut points).unwrap();
        assert_eq!(names(&points), ["a", "b"]);
    }

    #[test]
    fn undoing_a_move_puts_the_point_back() {
        let mut points = vec![point("a"), point("b")];
        let to = Vec3::new(3., 0., 4.);
        let there = NavPointChange::Move {
            name: "b".into(),
            pos: to,
        };
        let back = there.make(&mut points).unwrap();
        assert_eq!((points[0].pos, points[1].pos), (Vec3::ZERO, to));
        back.make(&mut points).unwrap();
        assert_eq!(points[1].pos, Vec3::ZERO);
    }

    #[test]
    fn undoing_a_rename_gives_the_old_name_back() {
        let mut points = vec![point("a"), point("b")];
        let rename = NavPointChange::Rename {
            name: "a".into(),
            to: "c".into(),
        };
        let back = rename.make(&mut points).unwrap();
        assert_eq!(names(&points), ["c", "b"]);
        back.make(&mut points).unwrap();
        assert_eq!(names(&points), ["a", "b"]);
    }

    #[test]
    fn renaming_names_the_quests_to_change() {
        assert_eq!(rename_label(vec![]), "Name");
        assert_eq!(
            rename_label(vec!["Up in Arms", "Bread", "Bread"]),
            "Name (also change it in the script of: Bread, Up in Arms)"
        );
    }

    #[test]
    fn changing_a_missing_point_has_no_inverse() {
        let mut points = vec![point("a")];
        let name = || "z".to_string();
        let remove = NavPointChange::Remove { name: name() };
        assert!(remove.make(&mut points).is_none());
        let pos = Vec3::ONE;
        let to = NavPointChange::Move { name: name(), pos };
        assert!(to.make(&mut points).is_none());
    }
}
