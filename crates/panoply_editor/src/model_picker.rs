//! The dialog a model field's button opens: the models of the field's kind (an actor's body, a
//! wall's or fixture's model), a disclosure row per glTF file holding a row per named scene in it,
//! with the field's model selected and its file open; for a clips field, a row per character file
//! holding clips. An asset file field's button opens it too, listing its kind's files
//! ([`AssetFile`](panoply_exemplar::AssetFile)), a disclosure row per folder, an image's row
//! showing it; and a dialogue set field's, a row per dialogue file holding its sets
//! (`dialogue_sets`). A click on a file's or folder's row opens or closes it; Save, or a
//! double-click on a model, sets the field. Cancel, Esc or a click outside closes it.

use bevy::{
    asset::LoadedFolder,
    feathers::{
        controls::{
            ButtonVariant, FeathersButton, FeathersDialog, FeathersDialogBody, FeathersDialogClose,
            FeathersDialogFooter, FeathersDialogHeader, FeathersScrollbar, FeathersTreeItem,
        },
        display::caption,
        theme::ThemedText,
    },
    gltf::Gltf,
    picking::{events::PointerClick, pointer::PointerButton},
    prelude::*,
    ui::{Expanded, InteractionDisabled, ScrollIntoView, ScrollIntoViewContainer},
    ui_widgets::{
        tree_view_expand_self_update, tree_view_self_update, Activate, ControlOrientation,
        RequestClose, ScrollArea, SelectedTreeItem, TreeItem, TreeItemActivate,
        TreeItemExpandChange, TreeView,
    },
};

use std::path::Path;

use panoply_actors::{ClipsFile, Skin};
use panoply_exemplar::ReflectAssetFile;
use panoply_scenery::SceneryModel;

use crate::{dialogue_sets::DialogueSets, toast::ShowToast, unsaved::asset_file};

/// The scene Blender's glTF export adds to every file, holding all of its objects: not a model.
const DEFAULT_SCENE: &str = "Scene";

/// What a model field names, and so the folders its picker lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelKind {
    /// An actor's body (`Skin`).
    Character,
    /// A wall's or a fixture's model (`SceneryModel`).
    Scenery,
    /// A character file holding clips (`ClipsFile`): the file itself, not a scene in it.
    Clips,
}

impl ModelKind {
    const ALL: [ModelKind; 3] = [ModelKind::Character, ModelKind::Scenery, ModelKind::Clips];

    /// The folders holding this kind's glTF files.
    fn folders(self) -> &'static [&'static str] {
        match self {
            ModelKind::Character | ModelKind::Clips => &["characters"],
            ModelKind::Scenery => &["scenery/models", "terrain/models"],
        }
    }
}

/// The kind of model `value` names, and its path, if it is a model field.
pub(crate) fn model_field(value: &dyn PartialReflect) -> Option<(ModelKind, &str)> {
    if let Some(skin) = value.try_downcast_ref::<Skin>() {
        Some((ModelKind::Character, &skin.0))
    } else if let Some(clips) = value.try_downcast_ref::<ClipsFile>() {
        Some((ModelKind::Clips, &clips.0))
    } else {
        let model = value.try_downcast_ref::<SceneryModel>()?;
        Some((ModelKind::Scenery, &model.0))
    }
}

pub struct ModelPickerPlugin;

impl Plugin for ModelPickerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_model_folders)
            .add_systems(Update, (select_current_model, scroll_to_model, enable_save));
    }
}

/// Keeps every kind's model folders loaded, so a picker lists them all as it opens.
#[derive(Resource)]
pub(crate) struct PickerFolders(Vec<(&'static str, Handle<LoadedFolder>)>);

fn load_model_folders(mut commands: Commands, server: Res<AssetServer>) {
    let mut paths: Vec<&'static str> = ModelKind::ALL
        .iter()
        .flat_map(|kind| kind.folders())
        .copied()
        .collect();
    paths.sort();
    paths.dedup();
    let folders = paths
        .into_iter()
        .map(|path| (path, server.load_folder(path)))
        .collect();
    commands.insert_resource(PickerFolders(folders));
}

/// On a model field's button: the model last chosen for it, until the panel takes it.
#[derive(Component, Default, Clone)]
pub struct ChosenModel(pub Option<String>);

/// A picker's root: the button it sets.
#[derive(Component)]
struct ModelPicker {
    button: Entity,
}

/// On a picker until its field's model row is found and selected: that model.
#[derive(Component)]
struct SelectModel(String);

/// The tree of a picker's files and models.
#[derive(Component, Default, Clone)]
struct ModelTree;

/// A model's row, holding the field's value for it: `file#Scene`.
#[derive(Component, Default, Clone)]
struct ModelRow(String);

/// A row selected as the picker opens, to scroll into view once it has been laid out.
#[derive(Component)]
struct ScrollToModel;

/// A picker's Save button, disabled while no model is selected.
#[derive(Component, Default, Clone)]
struct SaveModel;

/// A file as a picker lists it: its name, its path, and the field's value for each thing in it to
/// choose, in order: a glTF file's named scenes, sorted, or none for a clips field, which names the
/// file; a dialogue file's sets, as the file has them.
pub(crate) struct ModelFile {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) models: Vec<String>,
}

/// The glTF file `name`, at `path`, as `kind`'s picker lists it, given its named `scenes` and
/// whether it holds animations: for clips, the file if it holds them; otherwise its scenes but
/// the default one, sorted.
fn model_file<'a>(
    kind: ModelKind,
    name: String,
    path: String,
    scenes: impl Iterator<Item = &'a str>,
    animated: bool,
) -> Option<ModelFile> {
    if kind == ModelKind::Clips {
        return animated.then_some(ModelFile {
            name,
            path,
            models: Vec::new(),
        });
    }
    let mut models: Vec<String> = scenes
        .filter(|&scene| scene != DEFAULT_SCENE)
        .map(|scene| format!("{path}#{scene}"))
        .collect();
    models.sort_by_key(|model| model.to_lowercase());
    Some(ModelFile { name, path, models })
}

/// Opens a picker of `kind`'s models for the button `button`, whose field holds `current`. If
/// the models have not all loaded yet, says so instead.
pub(crate) fn open_model_picker(
    In((button, kind, current)): In<(Entity, ModelKind, String)>,
    picker_folders: Res<PickerFolders>,
    folders: Res<Assets<LoadedFolder>>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut toasts: MessageWriter<ShowToast>,
    mut commands: Commands,
) {
    let loaded: Option<Vec<&LoadedFolder>> = picker_folders
        .0
        .iter()
        .filter(|(path, _)| kind.folders().contains(path))
        .map(|(_, handle)| {
            folders
                .get(handle)
                .filter(|_| server.is_loaded_with_dependencies(handle))
        })
        .collect();
    let Some(loaded) = loaded else {
        toasts.write(ShowToast("The models are still loading".into()));
        return;
    };
    let mut files: Vec<ModelFile> = loaded
        .iter()
        .flat_map(|folder| &folder.handles)
        .filter_map(|handle| {
            let id = handle.id().try_typed::<Gltf>().ok()?;
            let path = server.get_path(id)?;
            let name = path.path().file_stem()?.to_string_lossy().into_owned();
            let gltf = gltfs.get(id)?;
            model_file(
                kind,
                name,
                path.to_string(),
                gltf.named_scenes.keys().map(AsRef::as_ref),
                !gltf.named_animations.is_empty(),
            )
        })
        .collect();
    files.sort_by_key(|file| file.name.to_lowercase());
    let rows: Box<dyn SceneList> = if kind == ModelKind::Clips {
        Box::new(
            files
                .iter()
                .map(|file| model_row(&file.name, &file.path))
                .collect::<Vec<_>>(),
        )
    } else {
        Box::new(files.iter().map(file_row).collect::<Vec<_>>())
    };
    let title = if kind == ModelKind::Clips {
        "Choose clips"
    } else {
        "Choose model"
    };
    commands.spawn_scene(picker_dialog(title, rows)).insert((
        Name::new("ModelPicker"),
        ModelPicker { button },
        SelectModel(current),
    ));
}

/// Opens a picker of the dialogue sets for the button `button`, whose field holds `current`. If
/// they have not loaded yet, says so instead.
pub(crate) fn open_dialogue_set_picker(
    In((button, current)): In<(Entity, String)>,
    sets: Res<DialogueSets>,
    mut toasts: MessageWriter<ShowToast>,
    mut commands: Commands,
) {
    let Some(files) = &sets.files else {
        toasts.write(ShowToast("The dialogue sets are still loading".into()));
        return;
    };
    let rows: Box<dyn SceneList> = Box::new(files.iter().map(file_row).collect::<Vec<_>>());
    commands
        .spawn_scene(picker_dialog("Choose dialogue set", rows))
        .insert((
            Name::new("DialogueSetPicker"),
            ModelPicker { button },
            SelectModel(current),
        ));
}

/// Opens a picker of the files of `kind` for the button `button`, whose field holds `current`: the
/// files in the kind's folders, read from disk as it opens, so a file just added is listed.
pub(crate) fn open_file_picker(
    In((button, kind, current)): In<(Entity, ReflectAssetFile, String)>,
    mut commands: Commands,
) {
    let mut paths = Vec::new();
    for folder in kind.folders {
        walk(&asset_file(Path::new(folder)), folder, &mut paths);
    }
    let groups = file_groups(paths, kind.extensions);
    let rows: Vec<_> = groups
        .iter()
        .map(|(folder, files)| folder_row(folder, files, kind.image))
        .collect();
    let rows: Box<dyn SceneList> = Box::new(rows);
    commands
        .spawn_scene(picker_dialog("Choose file", rows))
        .insert((
            Name::new("FilePicker"),
            ModelPicker { button },
            SelectModel(current),
        ));
}

/// Adds to `paths` the asset path of each file under the folder `dir`, whose asset path is
/// `folder`.
fn walk(dir: &Path, folder: &str, paths: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{folder}/{name}");
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&entry.path(), &path, paths),
            Ok(kind) if kind.is_file() => paths.push(path),
            _ => {}
        }
    }
}

/// The paths among `paths` with one of `extensions`, grouped by folder: each folder's asset path
/// and its files' paths, both sorted.
fn file_groups(paths: Vec<String>, extensions: &[&str]) -> Vec<(String, Vec<String>)> {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for path in paths {
        let Some((folder, file)) = path.rsplit_once('/') else {
            continue;
        };
        let listed = file
            .rsplit_once('.')
            .is_some_and(|(_, extension)| extensions.contains(&extension));
        if !listed {
            continue;
        }
        let folder = folder.to_string();
        match groups.iter_mut().find(|(name, _)| *name == folder) {
            Some((_, files)) => files.push(path),
            None => groups.push((folder, vec![path])),
        }
    }
    groups.sort_by_key(|(folder, _)| folder.to_lowercase());
    for (_, files) in &mut groups {
        files.sort_by_key(|file| file.to_lowercase());
    }
    groups
}

/// A folder's row, captioned with its asset path and named by its last folder, as a plan's paths
/// split on `/`, holding a row per file in it, captioned by the file's name, showing an `image`
/// file.
fn folder_row(folder: &str, files: &[String], image: bool) -> impl Scene {
    let shown = folder.to_string();
    let name = folder
        .rsplit_once('/')
        .map_or(folder, |(_, last)| last)
        .to_string();
    let files: Vec<_> = files
        .iter()
        .map(|path| {
            let file = path
                .rsplit_once('/')
                .map_or(path.as_str(), |(_, file)| file);
            let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
            file_entry_row(stem, path, image)
        })
        .collect();
    let files: Box<dyn SceneList> = Box::new(files);
    bsn! {
        @FeathersTreeItem {
            @expandable: true,
            @label: bsn_list! { @caption(shown.clone()) },
            @children: {files},
        }
        Name({name.clone()})
    }
}

/// The height of a file's thumbnail in its row.
const THUMBNAIL: f32 = 20.0;

/// A row choosing the file at `path`, captioned and named `name`, an `image` file's row showing it
/// before its name.
fn file_entry_row(name: &str, path: &str, image: bool) -> impl Scene {
    let name = name.to_string();
    let path = path.to_string();
    let label: Box<dyn SceneList> = if image {
        let (image, name) = (path.clone(), name.clone());
        Box::new(bsn_list! {
            Node { width: px(THUMBNAIL), height: px(THUMBNAIL), flex_shrink: 0.0 }
            ImageNode { image: image }
            --
            @caption(name.clone())
        })
    } else {
        let name = name.clone();
        Box::new(bsn_list! { @caption(name.clone()) })
    };
    bsn! {
        @FeathersTreeItem { @label: {label} }
        ModelRow({path.clone()})
        Name({name.clone()})
    }
}

/// The picker, titled `title`, listing `rows`.
fn picker_dialog(title: &'static str, rows: Box<dyn SceneList>) -> impl Scene {
    bsn! {
        @FeathersDialog {
            @width: px(320),
            @contents: { Box::new(dialog_contents(title, rows)) as Box<dyn SceneList> },
        }
        on(|close: On<RequestClose>, mut commands: Commands| {
            commands.entity(close.event_target()).despawn();
        })
    }
}

/// The contents, in a function of their own, as `chooser_dialog`'s are: a `bsn_list!` written
/// inside the dialog's `bsn!` can give a child the root's entity.
fn dialog_contents(title: &'static str, rows: Box<dyn SceneList>) -> impl SceneList {
    bsn_list! {
        @FeathersDialogHeader Children [
            Text(title) ThemedText
            --
            @FeathersDialogClose
        ]
        --
        @FeathersDialogBody
        Node { height: vh(60), min_height: px(0) }
        Children [ @model_tree(rows) ]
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
            SaveModel
            InteractionDisabled
            on(save_selected)
        ]
    }
}

/// The tree, scrolling, with its scrollbar at its right. The scrolling node is the tree itself,
/// so that the rows are its children, where the tree looks for them to indent and to step through
/// with the arrow keys: feathers' tree view puts them a node further down.
fn model_tree(rows: Box<dyn SceneList>) -> impl Scene {
    bsn! {
        Node { flex_grow: 1.0, min_height: px(0) }
        Children [
            #Tree
            ModelTree
            TreeView
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                flex_grow: 1.0,
                min_height: px(0),
                padding: UiRect::right(px(14)),
                overflow: Overflow::scroll_y(),
            }
            ScrollArea
            on(tree_view_self_update)
            on(tree_view_expand_self_update)
            on(toggle_file)
            on(save_double_clicked)
            Children [ {rows} ]
            --
            @FeathersScrollbar {
                @target: #Tree,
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

/// A file's row, named after it, holding a row per model.
fn file_row(file: &ModelFile) -> impl Scene {
    let name = file.name.clone();
    let models: Vec<_> = file
        .models
        .iter()
        .map(|model| {
            let scene = model
                .rsplit_once('#')
                .map_or(model.as_str(), |(_, scene)| scene);
            model_row(scene, model)
        })
        .collect();
    let models: Box<dyn SceneList> = Box::new(models);
    bsn! {
        @FeathersTreeItem {
            @expandable: true,
            @label: bsn_list! { @caption(name.clone()) },
            @children: {models},
        }
        Name({name.clone()})
    }
}

/// A row choosing `model`, captioned and named `name`: a model's scene, under its file's row, so
/// `canine/Canine` to a plan, or a clips file's name.
fn model_row(name: &str, model: &str) -> impl Scene {
    let name = name.to_string();
    let model = model.to_string();
    bsn! {
        @FeathersTreeItem { @label: bsn_list! { @caption(name.clone()) } }
        ModelRow({model.clone()})
        Name({name.clone()})
    }
}

/// Observer on the tree: a click on a file's row opens or closes it, as its disclosure toggle
/// does.
fn toggle_file(
    activate: On<TreeItemActivate>,
    models: Query<(), With<ModelRow>>,
    open: Query<Has<Expanded>>,
    mut commands: Commands,
) {
    if models.contains(activate.item) {
        return;
    }
    let Ok(expanded) = open.get(activate.item) else {
        return;
    };
    commands.trigger(TreeItemExpandChange {
        tree: activate.tree,
        item: activate.item,
        expanded: !expanded,
    });
}

/// Observer on the tree: a double-click on a model's row chooses it.
fn save_double_clicked(
    click: On<PointerClick>,
    models: Query<&ModelRow>,
    parents: Query<&ChildOf>,
    pickers: Query<&ModelPicker>,
    mut buttons: Query<&mut ChosenModel>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary || click.count < 2 {
        return;
    }
    let target = click.original_event_target();
    let Some(model) = std::iter::once(target)
        .chain(parents.iter_ancestors(target))
        .find_map(|e| models.get(e).ok())
    else {
        return;
    };
    let tree = click.event_target();
    choose(
        tree,
        &model.0,
        &parents,
        &pickers,
        &mut buttons,
        &mut commands,
    );
}

/// Observer on Save: chooses the selected model.
fn save_selected(
    activate: On<Activate>,
    trees: Query<(&SelectedTreeItem, &ChildOf), With<ModelTree>>,
    children: Query<&Children>,
    models: Query<&ModelRow>,
    parents: Query<&ChildOf>,
    pickers: Query<&ModelPicker>,
    mut buttons: Query<&mut ChosenModel>,
    mut commands: Commands,
) {
    let Some(picker) = parents
        .iter_ancestors(activate.event_target())
        .find(|&e| pickers.contains(e))
    else {
        return;
    };
    let Some((tree, model)) = children.iter_descendants(picker).find_map(|e| {
        let (selected, _) = trees.get(e).ok()?;
        Some((e, models.get(selected.0?).ok()?))
    }) else {
        return;
    };
    choose(
        tree,
        &model.0,
        &parents,
        &pickers,
        &mut buttons,
        &mut commands,
    );
}

/// Gives `model` to the button of the picker holding `tree`, and closes the picker.
fn choose(
    tree: Entity,
    model: &str,
    parents: &Query<&ChildOf>,
    pickers: &Query<&ModelPicker>,
    buttons: &mut Query<&mut ChosenModel>,
    commands: &mut Commands,
) {
    let Some((dialog, picker)) = parents
        .iter_ancestors(tree)
        .find_map(|e| pickers.get(e).ok().map(|picker| (e, picker)))
    else {
        return;
    };
    // The button is gone if the panel moved on while the picker was open.
    if let Ok(mut chosen) = buttons.get_mut(picker.button) {
        chosen.0 = Some(model.to_string());
    }
    commands.entity(dialog).despawn();
}

/// Selects the field's model in each picker that has just opened, once its row has spawned, and
/// opens its file.
fn select_current_model(
    pickers: Query<(Entity, &SelectModel)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    trees: Query<(), With<ModelTree>>,
    models: Query<&ModelRow>,
    files: Query<(), (With<TreeItem>, Without<ModelRow>)>,
    mut commands: Commands,
) {
    for (picker, wanted) in &pickers {
        let Some(tree) = children
            .iter_descendants(picker)
            .find(|&e| trees.contains(e))
        else {
            continue;
        };
        let Some(row) = children
            .iter_descendants(tree)
            .find(|&e| models.get(e).is_ok_and(|model| model.0 == wanted.0))
        else {
            // A field naming no model there is nothing to select.
            if children.iter_descendants(tree).next().is_some() {
                commands.entity(picker).remove::<SelectModel>();
            }
            continue;
        };
        if let Some(file) = parents.iter_ancestors(row).find(|&e| files.contains(e)) {
            commands.entity(file).insert(Expanded);
        }
        commands.entity(tree).insert(SelectedTreeItem(Some(row)));
        commands.entity(row).insert(ScrollToModel);
        commands.entity(picker).remove::<SelectModel>();
    }
}

/// Scrolls each row selected as its picker opened into view, once layout has given it a size.
fn scroll_to_model(
    rows: Query<(Entity, &ComputedNode), With<ScrollToModel>>,
    mut commands: Commands,
) {
    for (row, node) in &rows {
        if node.size().y > 0.0 {
            commands.entity(row).remove::<ScrollToModel>();
            commands.trigger(ScrollIntoView {
                entity: row,
                container: ScrollIntoViewContainer::Nearest,
            });
        }
    }
}

/// Disables each picker's Save while no model is selected: a file's row may be.
fn enable_save(
    pickers: Query<Entity, With<ModelPicker>>,
    children: Query<&Children>,
    trees: Query<&SelectedTreeItem, With<ModelTree>>,
    models: Query<(), With<ModelRow>>,
    buttons: Query<Has<InteractionDisabled>, With<SaveModel>>,
    mut commands: Commands,
) {
    for picker in &pickers {
        let Some(selected) = children
            .iter_descendants(picker)
            .find_map(|e| trees.get(e).ok())
        else {
            continue;
        };
        let model = selected.0.is_some_and(|row| models.contains(row));
        for button in children.iter_descendants(picker) {
            match (model, buttons.get(button)) {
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
}

#[cfg(test)]
mod tests {
    use super::{file_groups, model_file, ModelKind};

    #[test]
    fn a_file_picker_groups_its_kinds_files_by_folder_sorted() {
        let paths = [
            "icons/items/sword.png",
            "icons/Book.png",
            "icons/items/LICENSE",
            "icons/items/coins.png",
            "icons/items/old.ogg",
        ];
        let groups = file_groups(paths.map(String::from).to_vec(), &["png"]);
        assert_eq!(
            groups,
            vec![
                ("icons".to_string(), vec!["icons/Book.png".to_string()]),
                (
                    "icons/items".to_string(),
                    vec![
                        "icons/items/coins.png".to_string(),
                        "icons/items/sword.png".to_string(),
                    ]
                ),
            ]
        );
    }

    fn listed(kind: ModelKind, scenes: &[&str], animated: bool) -> Option<Vec<String>> {
        let path = "characters/canine.glb".to_string();
        model_file(
            kind,
            "canine".into(),
            path,
            scenes.iter().copied(),
            animated,
        )
        .map(|file| file.models)
    }

    #[test]
    fn a_clips_picker_lists_only_files_holding_animations() {
        assert_eq!(listed(ModelKind::Clips, &["Dog"], true), Some(Vec::new()));
        assert_eq!(listed(ModelKind::Clips, &["Dog"], false), None);
    }

    #[test]
    fn a_models_file_lists_its_scenes_but_the_default_sorted() {
        assert_eq!(
            listed(ModelKind::Character, &["wolf", "Scene", "Dog"], false),
            Some(vec![
                "characters/canine.glb#Dog".to_string(),
                "characters/canine.glb#wolf".to_string(),
            ])
        );
    }
}
