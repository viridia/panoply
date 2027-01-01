//! The map editor and its aids, development-only (D13, D37). The app adds [`EditorPlugins`] when
//! its `editor` feature is on. The editor sees only the engine crates: it sets their resources and
//! spawns entities of its own, and the engine does not know it exists.
//!
//! Feathers comes from Bevy's inspector overlay, which `DefaultPlugins` adds under the `inspector`
//! feature that the app's `editor` feature turns on (D166): the overlay adds `FeathersPlugins`
//! whether or not the app has, and adding them twice panics.

use bevy::{
    app::{PluginGroupBuilder, PropagateOver},
    feathers::{
        constants::{fonts, size},
        dark_theme::create_dark_theme,
        palette,
        theme::{SemanticToken, SurfaceLevel, ThemeProps, ThemeToken, ThemedText, UiTheme},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
};

pub mod actor_tool;
pub mod adornment;
pub mod aspect_chooser;
pub mod biome_list;
pub mod biome_tool;
pub mod catalog_entries;
pub mod catalogs_panel;
pub mod chooser;
pub mod contents_dialog;
pub mod contour_chooser;
pub mod contour_edit;
pub mod contour_thumbnails;
pub mod cutaway_tool;
pub mod debug_views;
pub mod diagnostics;
pub mod dialogue_sets;
pub mod exemplar_edit;
pub mod exemplar_list;
pub mod fixture_tool;
pub mod floor_stamp;
pub mod floor_tool;
pub mod flora_tool;
pub mod goto;
pub mod image_icon;
pub mod instance_gizmo;
pub mod instance_index;
pub mod instance_labels;
pub mod instance_list;
pub mod instance_marks;
pub mod instance_selection;
pub mod json;
pub mod map_size;
pub mod marker_overlays;
pub mod mode_overlays;
pub mod mode_selector;
pub mod model_picker;
pub mod nav_build;
pub mod nav_point_gizmo;
pub mod nav_point_list;
pub mod nav_point_markers;
pub mod nav_view;
pub mod new_realm;
pub mod parcel_selection;
pub mod path_edit;
pub mod placement;
pub mod planning_view;
pub mod portal_connect;
pub mod portal_gizmos;
pub mod precinct_edit;
pub mod precinct_index;
pub mod properties;
pub mod quit_dialog;
pub mod realm_panel;
pub mod rect_tool;
pub mod saved_view;
pub mod scenery_panel;
pub mod scenery_pointer;
pub mod scenery_properties;
pub mod search_filter;
pub mod shell;
pub mod terrain_cursor;
pub mod terrain_effect_tool;
pub mod terrain_map_edit;
pub mod terrain_panel;
pub mod text_commit;
pub mod text_entry;
pub mod toast;
pub mod tool_readout;
pub mod undo;
pub mod unsaved;
pub mod wall_tool;
pub mod zoom;

pub struct EditorPlugins;

impl PluginGroup for EditorPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(EditorThemePlugin)
            .add(shell::EditorShellPlugin)
            .add(debug_views::DebugViewsPlugin)
            .add(diagnostics::EditorDiagnosticsPlugin)
            .add(zoom::EditorZoomPlugin)
            .add(planning_view::PlanningViewPlugin)
            .add(goto::GotoDialogPlugin)
            .add(panoply_overlays::OverlaysPlugin)
            .add(mode_overlays::ModeOverlaysPlugin)
            .add(nav_view::NavViewPlugin)
            .add(nav_build::NavBuildPlugin)
            .add(chooser::ChooserPlugin)
            .add(model_picker::ModelPickerPlugin)
            .add(nav_point_list::NavPointListPlugin)
            .add(nav_point_markers::NavPointMarkersPlugin)
            .add(nav_point_gizmo::NavPointGizmoPlugin)
            .add(new_realm::NewRealmPlugin)
            .add(map_size::MapSizePlugin)
            .add(parcel_selection::ParcelSelectionPlugin)
            .add(mode_selector::ModeSelectorPlugin)
            .add(quit_dialog::QuitDialogPlugin)
            .add(realm_panel::RealmPanelPlugin)
            .add(terrain_panel::TerrainPanelPlugin)
            .add(contour_thumbnails::ContourThumbnailsPlugin)
            .add(contour_chooser::ContourChooserPlugin)
            .add(scenery_panel::SceneryPanelPlugin)
            .add(scenery_properties::SceneryPropertiesPlugin)
            .add(exemplar_list::ExemplarListPlugin)
            .add(catalog_entries::CatalogEntriesPlugin)
            .add(dialogue_sets::DialogueSetsPlugin)
            .add(contents_dialog::ContentsDialogPlugin)
            .add(catalogs_panel::CatalogsPanelPlugin)
            .add(scenery_pointer::SceneryPointerPlugin)
            .add(precinct_edit::PrecinctEditPlugin)
            .add(wall_tool::WallToolPlugin)
            .add(floor_tool::FloorToolPlugin)
            .add(rect_tool::RectToolPlugin)
            .add(cutaway_tool::CutawayToolPlugin)
            .add(terrain_effect_tool::TerrainEffectToolPlugin)
            .add(placement::PlacementPlugin)
            .add(tool_readout::ToolReadoutPlugin)
            .add(portal_gizmos::PortalGizmosPlugin)
            .add(portal_connect::PortalConnectPlugin)
            .add(fixture_tool::FixtureToolPlugin)
            .add(actor_tool::ActorToolPlugin)
            .add(instance_selection::InstanceSelectionPlugin)
            .add(instance_gizmo::InstanceGizmoPlugin)
            .add(marker_overlays::MarkerOverlaysPlugin)
            .add(path_edit::PathEditPlugin)
            .add(instance_index::InstanceIndexPlugin)
            .add(instance_list::InstanceListPlugin)
            .add(instance_labels::InstanceLabelsPlugin)
            .add(instance_marks::InstanceMarksPlugin)
            .add(terrain_cursor::TerrainCursorPlugin)
            .add(flora_tool::FloraToolPlugin)
            .add(biome_tool::BiomeToolPlugin)
            .add(biome_list::BiomeListPlugin)
            .add(saved_view::SavedViewPlugin)
            .add(text_commit::TextCommitPlugin)
            .add(text_entry::TextEntryPlugin)
            .add(toast::ToastPlugin)
            .add(undo::UndoPlugin)
            .add(unsaved::UnsavedAssetsPlugin)
    }
}

/// Feathers' dark theme, which its widgets read their colors from, with a fix of our own.
struct EditorThemePlugin;

impl Plugin for EditorThemePlugin {
    fn build(&self, app: &mut App) {
        let mut theme = create_dark_theme();
        raise_input_labels(&mut theme);
        theme
            .token_assignments
            .insert(TEXT_BRIGHT, tokens::semantic::TEXT_ON_ACCENT);
        app.insert_resource(UiTheme(theme));
    }
}

/// Text that shows a value (a list's rows, a picker's choice, a collapsed field's summary), on one
/// line and lighter than a button's, which acts. Its color is inherited unless a patch sets one.
pub(crate) fn value_text(text: impl Into<String>) -> impl Scene {
    bsn! {
        Text(text)
        ThemedText
        TextFont {
            font: FontSourceTemplate::Families(fonts::SANS),
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::LIGHT,
        }
        PropagateOver<TextFont>
        TextLayout { linebreak: LineBreak::NoWrap }
    }
}

/// The brightest text the theme has, white in the dark theme, for a label that must stand out
/// among `TEXT_MAIN` and `TEXT_DIM` ones. Feathers gives it only to text on accent fills.
pub(crate) const TEXT_BRIGHT: ThemeToken = ThemeToken::new_static("panoply.text.bright");

/// A number input's label (the X, Y or Z beside an axis's sigil) shares the solid fill, which a
/// subpane body (`SurfaceLevel::Higher`) leaves at the gray it raises the input itself to, so the
/// label vanished into its input. The label gets a fill of its own, a step lighter there,
/// as the theme lightens `GRAY_3` where it has no lighter gray. Buttons keep the solid fill.
// TODO(X169): drop once feathers' theme separates the two upstream.
fn raise_input_labels(theme: &mut ThemeProps) {
    const LABEL_FILL: SemanticToken = SemanticToken::new_static("panoply.fill.label");
    theme
        .token_assignments
        .insert(tokens::TEXT_INPUT_LABEL_BG, LABEL_FILL);
    theme.semantic_base.insert(LABEL_FILL, palette::GRAY_3);
    theme
        .semantic_overrides
        .entry(SurfaceLevel::Higher)
        .or_default()
        .insert(LABEL_FILL, palette::GRAY_3.lighter(0.05));
}
