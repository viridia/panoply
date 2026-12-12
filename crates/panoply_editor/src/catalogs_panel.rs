//! Catalogs mode's panel, laid out as faery's and as scenery mode's: a grid whose left column holds
//! the kinds of catalog entry, then New… and Clone…; whose right column holds the chosen kind's
//! entries; and whose last row, across both, holds the chosen entry's properties. The kinds are
//! those added with `edit_catalog_entry` and `edit_exemplar_kind` (`catalog_entries`), in that
//! order.

use bevy::{
    ecs::system::SystemParam,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        rounded_corners::RoundedCorners,
        theme::ThemedText,
    },
    prelude::*,
    settings::SaveSettingsDeferred,
    ui::InteractionDisabled,
};
use bevy_immediate::{
    attach::{BevyImmediateAttachPlugin, ImmediateAttach},
    ui::{activated::ImmUiActivated, CapsUiFeathers},
    Imm,
};

use crate::{
    catalog_entries::{CatalogChoices, CatalogKind, CatalogKinds, EntryChooser},
    chooser::chooser,
    exemplar_list::load_catalogs,
    mode_selector::EditorMode,
    scenery_properties::SceneryProperties,
    shell::SAVE_DELAY,
};

/// The panel's root.
#[derive(Component, Default, Clone)]
pub struct CatalogsPanel;

/// The immediate-mode root of the kinds' buttons.
#[derive(Component, Default, Clone)]
struct CatalogKindList;

/// The immediate-mode root holding the chosen kind's entries.
#[derive(Component, Default, Clone)]
struct CatalogEntryList;

pub struct CatalogsPanelPlugin;

impl Plugin for CatalogsPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            BevyImmediateAttachPlugin::<CapsUiFeathers, CatalogKindList>::new(),
            BevyImmediateAttachPlugin::<CapsUiFeathers, CatalogEntryList>::new(),
        ))
        .add_systems(OnEnter(EditorMode::Catalogs), load_catalogs);
    }
}

/// The panel, which `PanelBody` shows while in catalogs mode. Grid rows: the kinds, New… and
/// Clone…, beside the entries, which reach down beside them; then the properties, in the last row,
/// which takes the rest of the panel's height.
pub(crate) fn catalogs_panel() -> impl Scene {
    bsn! {
        #CatalogsPanel
        CatalogsPanel
        Node {
            display: Display::Grid,
            grid_template_columns: {
                vec![RepeatedGridTrack::auto(1), RepeatedGridTrack::flex(1, 1.0)]
            },
            grid_template_rows: {
                vec![RepeatedGridTrack::auto(3), RepeatedGridTrack::flex(1, 1.0)]
            },
            column_gap: px(4),
            row_gap: px(4),
            flex_grow: 1.0,
            min_height: px(0),
        }
        Children [
            CatalogKindList
            #Kinds
            Node {
                grid_column: {GridPlacement::start(1)},
                grid_row: {GridPlacement::start(1)},
                flex_direction: FlexDirection::Column,
                // The 1-pixel seams of a segmented button.
                row_gap: px(1),
            }
            --
            // Down to the bottom of Clone…, kept out of the rows' sizing as the scenery panel's
            // exemplars are (`scenery_panel`).
            CatalogEntryList
            #Entries
            Node {
                grid_column: {GridPlacement::start(2)},
                grid_row: {GridPlacement::start_end(1, 4)},
                flex_direction: FlexDirection::Column,
                min_width: px(0),
                min_height: percent(100),
                height: px(0),
            }
            --
            // TODO(PAN28g): New and Clone act on the chosen entry.
            @FeathersButton { @caption: bsn! { Text("New…") ThemedText } }
            #New
            Node { grid_column: {GridPlacement::start(1)}, grid_row: {GridPlacement::start(2)} }
            InteractionDisabled
            --
            @FeathersButton { @caption: bsn! { Text("Clone…") ThemedText } }
            #Clone
            Node { grid_column: {GridPlacement::start(1)}, grid_row: {GridPlacement::start(3)} }
            InteractionDisabled
            --
            #Properties
            SceneryProperties
            Node {
                grid_column: {GridPlacement::start_end(1, -1)},
                grid_row: {GridPlacement::start(4)},
                flex_direction: FlexDirection::Column,
                min_height: px(0),
            }
        ]
    }
}

#[derive(SystemParam)]
struct CatalogKindListParams<'w, 's> {
    kinds: Res<'w, CatalogKinds>,
    choices: ResMut<'w, CatalogChoices>,
    /// The kind the buttons last showed: `is_changed` would miss the list's own changes.
    shown: Local<'s, Option<CatalogKind>>,
    commands: Commands<'w, 's>,
}

impl ImmediateAttach<CapsUiFeathers> for CatalogKindList {
    type Params = CatalogKindListParams<'static, 'static>;

    /// A button per kind, named and captioned with the kind's caption, the chosen one
    /// highlighted. The column's outer corners are rounded.
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut CatalogKindListParams) {
        // Edit a copy: writing through `ResMut` every frame would mark the choices changed every
        // frame.
        let mut choices = params.choices.clone();
        let chosen = choices.kind(&params.kinds).map(|(kind, _)| *kind);
        let changed = *params.shown != chosen;
        *params.shown = chosen;
        let last = params.kinds.0.len().saturating_sub(1);
        for (index, (kind, caption)) in params.kinds.0.iter().enumerate() {
            let selected = Some(*kind) == chosen;
            let corners = match index {
                _ if last == 0 => RoundedCorners::All,
                0 => RoundedCorners::Top,
                i if i == last => RoundedCorners::Bottom,
                _ => RoundedCorners::None,
            };
            let text = caption.clone();
            let name = caption.clone();
            let mut button = ui
                .ch_id(caption.clone())
                .on_spawn_apply_scene(move || {
                    bsn! {
                        @FeathersButton {
                            @caption: bsn! { Text({text.clone()}) ThemedText },
                            @corners: corners,
                            @variant: ButtonVariant::selected(selected),
                        }
                        Node { justify_content: JustifyContent::Start }
                    }
                })
                .on_spawn_insert(move || Name::new(name.clone()))
                .on_change_insert(changed, move || ButtonVariant::selected(selected));
            if button.activated() {
                choices.kind = Some(caption.clone());
            }
        }
        if params.choices.set_if_neq(choices) {
            params.commands.queue(SaveSettingsDeferred(SAVE_DELAY));
        }
    }
}

#[derive(SystemParam)]
struct CatalogEntryListParams<'w> {
    kinds: Res<'w, CatalogKinds>,
    choices: Res<'w, CatalogChoices>,
}

impl ImmediateAttach<CapsUiFeathers> for CatalogEntryList {
    type Params = CatalogEntryListParams<'static>;

    /// The chosen kind's chooser, keyed by the kind, so choosing another replaces it, with the
    /// kind's saved choice selected. Its filter box does not take the focus, as a scenery tool's
    /// does not (`tool_chooser`).
    fn construct(ui: &mut Imm<CapsUiFeathers>, params: &mut CatalogEntryListParams) {
        let Some((kind, caption)) = params.choices.kind(&params.kinds) else {
            return;
        };
        let (kind, selected) = (*kind, params.choices.entries.get(caption).cloned());
        ui.ch_id(caption.clone()).on_spawn_apply_scene(move || {
            bsn! {
                @chooser(false, Vec::new(), selected.clone(), bsn_list! {})
                EntryChooser { kind: {kind} }
            }
        });
    }
}
