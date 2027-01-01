//! The property editor's rows (D83): a subpane per inspected value, headed by its aspect's icon
//! (`AspectIcon`) and caption, and in it a row per field. A row is a caption in a column of fixed
//! width, then its widget, then a column for its ×, empty if it has none, so widgets and ×s line
//! up down the panel. Booleans get a checkbox, numbers a number input (an unsigned one limited to
//! 0 through its type's largest, as feathers' input has no unsigned values), a `Vec3` three of
//! them on one line, colors a swatch that opens a picker, strings a text input committed on Enter or on
//! leaving it, a model (`Skin`, `SceneryModel`, `ClipsFile`) a button that opens a picker of models
//! of its kind, a dialogue set (`DialogueSetRef`) one that opens a picker of the sets in
//! `dialogue/`, an exemplar's `extends` a button that opens a chooser of the exemplars it may
//! extend, `StartingContents` a button listing its items that opens a dialog counting every item
//! (`contents_dialog`), an enum a select of its variants with the variant's fields below it. Nested structs and
//! list items are a heading over their own rows, set in behind a stripe; a heading, and a pane's
//! header, collapse their rows behind a chevron and then show a summary: a list's or map's length,
//! or the value's `PropertySummary`; adding a row from one expands it. A map with string keys is a row per entry, in key order: a
//! text input for its key, its value's widget beside it, and a ×; a key committed empty or
//! another entry's is put back. A map whose type gives the keys it may hold (`PropertyMapKeys`:
//! an actor's features and colors) is a row per key instead, in their order: a
//! checkbox each for a map of booleans, else the value's widget with a ×, or a "not set" button
//! while the key has no entry; then a row marked "unused", with a ×, per entry of any other key;
//! collapsed, it counts the keys set and the unused. An empty list or map says "No
//! items" or "No entries" in place of rows. Any other newtype shows its one field's row. An `Option` is its
//! value's row, with a × that removes the value, or no row while it is `None`: a struct's heading
//! has a menu of its absent fields, which adds one with its type's default. Every other field is a
//! row that shows its value without editing it. Annotations from `bevy::annotations` set a row's
//! caption, a number's range and step, and whether it can be edited, and `Precision` the places
//! a number rounds to while dragged; on an `Option`, they apply to its value. Those on a newtype's
//! inner field, if it has any, replace those of the field holding the newtype.
//!
//! A scripted aspect, which reflection sees as one opaque value, is a row per field of its
//! declaration, config and state alike, its attributes annotating them as `bevy::annotations` do a
//! native field's, and its `#[icon]` naming its pane's icon (D107).
//!
//! An aspect's pane is the root's own, inherited, or missing ([`PaneRole`]), and its header says
//! which (D128). An own aspect's ends in a ×. An inherited one's caption is dim and italic, it
//! starts collapsed, its rows are disabled, and a pencil overrides it. A missing one, required by
//! another and not resolved, is a header alone, bordered and unfilled, with a + that adds it, and
//! a warning where it cannot attach at its defaults. An instance's label is a row of its own: the
//! label, and Rename…, which opens the dialog that sets it; below it, a portal's has the button
//! that connects it to another (`portal_connect`).
//!
//! A row is named after its field, never its caption, and a list item "#1", "#2", so plans' paths
//! keep working when captions change.
//!
//! Forked from arbor_day's property editor (X48). The rows read values and never write them: a
//! widget edits a copy, and a changed copy becomes an edit (see [`edit`]).

pub mod edit;

use std::{ops::RangeInclusive, path::Path, sync::Arc};

use bevy::{
    annotations::{DisplayName, Precision, ReadOnly, Step, ValueRange},
    feathers::{
        constants::{icons, size},
        containers::{subpane, subpane_body, subpane_header},
        controls::{
            ButtonVariant, ColorInputValue, FeathersButton, FeathersCheckbox, FeathersColorInput,
            FeathersDisclosureToggle, FeathersListRow, FeathersMenu, FeathersMenuItem,
            FeathersMenuPopup, FeathersMenuToolButton, FeathersNumberInput, FeathersSelect,
            FeathersTextInput, FeathersTextInputContainer, FeathersToolButton, HardLimit,
            NumberInputPrecision, NumberInputSnapToStep, NumberInputStep, OptionIndex, SoftLimit,
        },
        display::{caption as option_caption, icon, label, label_dim},
        theme::{
            InheritableThemeTextColor, ThemeBorderColor, ThemeTextColor, ThemeToken, ThemedText,
        },
        tokens,
    },
    input_focus::InputFocus,
    platform::collections::HashSet,
    prelude::*,
    reflect::{
        attributes::CustomAttributes,
        enums::{DynamicEnum, DynamicVariant, Enum, VariantInfo, VariantType},
        list::DynamicList,
        map::{DynamicMap, Map, MapInfo},
        std_traits::ReflectDefault,
        structs::DynamicStruct,
        tuple::DynamicTuple,
        ParsedPath, ReflectFromReflect, ReflectRef, TypeInfo, TypeRegistry,
    },
    text::{EditableText, FontStyle, LineBreak, TextLayout, TextReadWriteMode},
    ui::{InteractionDisabled, Selected},
    ui_widgets::{
        popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide},
        NumericRange, SetSelected, TextInput, ValueChange,
    },
};
use bevy_immediate::{
    impl_capability_set,
    ui::{
        activated,
        activated::ImmUiActivated,
        anchored, base, button_variant,
        checked::{self, ImmUiChecked},
        clicked, color_plane, color_swatch, disabled, interaction, layout_order, look,
        number_input::{self, ImmUiNumberInput, ImmUiNumericValue},
        selected, slider_base_color, slider_value,
        text::{self, ImmUiText},
        text_input::{self, ImmUiTextInput},
        track_value_change_plugin::{NewValueChange, TrackValueChangePlugin},
        ImplCapsUiFeathers,
    },
    CapSet, Imm, ImmCapAccessRequests, ImmCapability, ImmEntity,
};
use panoply_core::HexColor;
use panoply_dialogue::DialogueSetRef;
use panoply_exemplar::{
    annotations::{intern, AspectIcon, Multiline, ReflectPropertyMapKeys, ReflectPropertySummary},
    ReflectAssetFile, ScriptedAspect,
};
use panoply_items::StartingContents;

use crate::{
    catalog_entries::{open_entry_chooser, ChosenEntry, ReflectEntryRef},
    contents_dialog::open_contents_dialog,
    dialogue_sets::{set_caption, DialogueSets},
    image_icon::image_icon,
    instance_list::open_label_dialog,
    model_picker::{
        model_field, open_dialogue_set_picker, open_file_picker, open_model_picker, ChosenModel,
        ModelKind,
    },
    portal_connect::{cancel_pending, connect_portal, PortalLink},
    scenery_properties::{open_extends_chooser, ExemplarRef, InstanceLabel},
    text_commit::TextEdited,
    unsaved::asset_file,
    value_text,
};
use edit::{EditKind, InspectedValue, PaneRole, PathSteps, PropertyEdits, PropertyRoot};

/// The panel's capabilities: `bevy_immediate`'s for feathers, and binding a color input and a
/// text input's commits.
pub struct CapsPanel;

impl_capability_set!(
    CapsPanel,
    ImplCapsPanel > ImplCapsUiFeathers,
    (
        base::CapabilityUiBase,
        layout_order::CapabilityUiLayoutOrder,
        look::CapabilityUiLook,
        disabled::CapabilityUiDisabled,
        interaction::CapabilityUiInteraction,
        text::CapabilityUiText,
        text_input::CapabilityUiTextInput,
        selected::CapabilityUiSelectable,
        checked::CapabilityUiChecked,
        clicked::CapabilityUiClicked,
        activated::CapabilityUiActivated,
        anchored::CapabilityUiAnchored,
        slider_value::CapabilityUiSliderValue,
        number_input::CapabilityUiNumberInput,
        slider_base_color::CapabilityUiSliderBaseColor,
        button_variant::CapabilityUiFeathersButtonVariant,
        color_swatch::CapabilityUiColorSwatch,
        color_plane::CapabilityUiColorPlane,
        CapabilityColorInput,
        CapabilityTextCommit,
        CapabilityEnumSelect,
        CapabilityModelPicker,
    )
);

/// Lets the panel take the model or file a picker last chose and the entry a catalog entry
/// field's chooser last chose, keep an asset file row's [`FileFound`], and read which dialogue sets
/// there are.
pub struct CapabilityModelPicker;

impl ImmCapability for CapabilityModelPicker {
    fn build<Caps: CapSet>(app: &mut App, cap_req: &mut ImmCapAccessRequests<Caps>) {
        cap_req.request_component_write::<ChosenModel>(app.world_mut());
        cap_req.request_component_write::<ChosenEntry>(app.world_mut());
        cap_req.request_component_write::<FileFound>(app.world_mut());
        cap_req.request_resource_read::<DialogueSets>(app.world_mut());
    }
}

/// Lets the panel read and clear an enum select's [`PickedVariant`].
pub struct CapabilityEnumSelect;

impl ImmCapability for CapabilityEnumSelect {
    fn build<Caps: CapSet>(app: &mut App, cap_req: &mut ImmCapAccessRequests<Caps>) {
        cap_req.request_component_write::<PickedVariant>(app.world_mut());
    }
}

/// On an enum's select: the variant the user last picked, until the panel takes it, and the
/// variant the select shows.
#[derive(Component)]
pub struct PickedVariant {
    picked: Option<usize>,
    shown: usize,
}

/// Lets the panel bind a feathers color input: read the color it shows, and take the color the
/// user last picked.
pub struct CapabilityColorInput;

impl ImmCapability for CapabilityColorInput {
    fn build<Caps: CapSet>(app: &mut App, cap_req: &mut ImmCapAccessRequests<Caps>) {
        cap_req.request_component_read::<ColorInputValue>(app.world_mut());
        cap_req.request_component_write::<NewValueChange<Color>>(app.world_mut());
        if !app.is_plugin_added::<TrackValueChangePlugin<Color>>() {
            app.add_plugins(TrackValueChangePlugin::<Color>::default());
        }
    }
}

/// Lets the panel take the text a text input last committed, and see whether it holds an edit.
pub struct CapabilityTextCommit;

impl ImmCapability for CapabilityTextCommit {
    fn build<Caps: CapSet>(app: &mut App, cap_req: &mut ImmCapAccessRequests<Caps>) {
        cap_req.request_component_write::<CommittedText>(app.world_mut());
        cap_req.request_component_read::<TextEdited>(app.world_mut());
    }
}

/// The text a text input last committed, until the panel takes it.
#[derive(Component, Default)]
pub struct CommittedText(Option<String>);

/// Observer on a text input: keeps the text it commits for the panel.
fn keep_committed_text(change: On<ValueChange<String>>, mut texts: Query<&mut CommittedText>) {
    if let Ok(mut committed) = texts.get_mut(change.source) {
        committed.0 = Some(change.value.clone());
    }
}

/// A number type the editor shows in a number input.
trait NumberField: ImmUiNumericValue + PartialReflect {
    fn range(range: &RangeInclusive<f64>) -> NumericRange;
}

impl NumberField for f32 {
    fn range(range: &RangeInclusive<f64>) -> NumericRange {
        NumericRange::F32(*range.start() as f32..=*range.end() as f32)
    }
}

impl NumberField for f64 {
    fn range(range: &RangeInclusive<f64>) -> NumericRange {
        NumericRange::F64(range.clone())
    }
}

impl NumberField for i32 {
    fn range(range: &RangeInclusive<f64>) -> NumericRange {
        NumericRange::I32(*range.start() as i32..=*range.end() as i32)
    }
}

impl NumberField for i64 {
    fn range(range: &RangeInclusive<f64>) -> NumericRange {
        NumericRange::I64(*range.start() as i64..=*range.end() as i64)
    }
}

/// The color of a pane's caption: feathers' own header text is too dim against the panel.
// TODO: a feathers token of its own for bright text.
pub const HEADER_TEXT: ThemeToken = tokens::LISTROW_TEXT;

/// The width of a row's caption column at the top level. A nested row's is narrower by its
/// indent, so widgets line up at every depth.
pub(crate) const CAPTION_WIDTH: f32 = 88.0;

/// How far each level of nesting sets its rows in: the stripe and the gap after it
/// (`indented_node`).
const INDENT: f32 = 8.0;

/// The width of the column every row ends in, holding its × or nothing.
const REMOVE_WIDTH: f32 = 16.0;

/// The pane icon of an aspect type with no `AspectIcon`.
const DEFAULT_ASPECT_ICON: &str = "editor/icons/lucide/puzzle.png";

/// The panes, headings and items shown otherwise than they start, by key: a pane by its caption,
/// so an aspect stays collapsed from exemplar to exemplar, as Blender's panels do; a heading by
/// its root's key and path. An inherited aspect's pane starts collapsed, under a key of its own;
/// everything else starts expanded.
#[derive(Resource, Default)]
pub struct CollapsedRows(HashSet<String>);

impl CollapsedRows {
    /// Expands the pane of an aspect, its own, captioned `caption`.
    pub fn expand_pane(&mut self, caption: &str) {
        self.0.remove(&format!("pane {caption}"));
    }
}

/// The icon of an inherited aspect's button that overrides it.
const OVERRIDE_ICON: &str = "editor/icons/lucide/pencil.png";

/// The icon of a missing aspect that cannot attach at its defaults.
const WARNING_ICON: &str = "editor/icons/lucide/triangle-alert.png";

/// What a click in an aspect pane's header asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneAction {
    /// Take the aspect out of the root's own: ×.
    Remove,
    /// Copy the inherited aspect into the root's own: the pencil.
    Override,
    /// Add the missing aspect at its defaults: +.
    Add,
}

/// Marks an inherited aspect's body, whose widgets [`disable_inherited_rows`] disables.
#[derive(Component, Default, Clone)]
pub struct InheritedRows;

/// Disables each widget in an inherited aspect's body, the chevrons of nested headings aside, so
/// they still open, which `Propagate` would disable too. A text input is made read-only too:
/// feathers means to on `InteractionDisabled`, but its system asks the input for
/// `InheritableThemeTextColor`, which only its container holds.
pub fn disable_inherited_rows(
    bodies: Query<Entity, With<InheritedRows>>,
    children: Query<&Children>,
    enabled: Query<
        Has<TextInput>,
        (
            Without<InteractionDisabled>,
            Without<FeathersDisclosureToggle>,
        ),
    >,
    mut commands: Commands,
) {
    for body in &bodies {
        for entity in children.iter_descendants(body) {
            match enabled.get(entity) {
                Ok(true) => {
                    commands
                        .entity(entity)
                        .insert((InteractionDisabled, TextReadWriteMode::ReadOnly));
                }
                Ok(false) => {
                    commands.entity(entity).insert(InteractionDisabled);
                }
                Err(_) => {}
            }
        }
    }
}

/// A subpane for `inspected`'s root, an aspect's pane or another root's, as `role` says it is
/// (`None` for a root that is no aspect's). One the root has, its own, is captioned with the root's
/// caption beside its type's icon, holding the rows of its value; a struct's absent fields are in a
/// menu at the caption's right, and with `removable`, a × ends the header. Its chevron collapses
/// the rows, which `collapsed` remembers; collapsed, the header shows a summary. An inherited one
/// is captioned dim and italic, starts collapsed, and shows its rows disabled, with a pencil that
/// overrides it where it may be. A missing one is a header alone ([`missing_pane`]). Returns the
/// header's button clicked. The edits its widgets ask for go to `edits`; new values are built from
/// the types in `registry`.
pub fn root_pane(
    ui: &mut Imm<CapsPanel>,
    inspected: &InspectedValue,
    registry: &TypeRegistry,
    edits: &mut PropertyEdits,
    collapsed: &mut CollapsedRows,
    role: Option<&PaneRole>,
) -> Option<PaneAction> {
    if let Some(PaneRole::Missing { blocked, .. }) = role {
        return missing_pane(ui, inspected, blocked.is_some());
    }
    let inherited = matches!(role, Some(PaneRole::Inherited));
    let (root, value) = (&inspected.root, inspected.value.as_ref());
    let caption = root.caption();
    let image = aspect_icon(value);
    let key = match inherited {
        true => format!("inherited pane {caption}"),
        false => format!("pane {caption}"),
    };
    let mut action = None;
    let mut rows = Rows {
        root,
        registry,
        edits,
        collapsed,
        keys: inspected.keys.as_deref(),
        depth: 0,
        added: false,
    };
    let name = caption.clone();
    let mut expanded = true;
    ui.ch_id(root.key())
        .on_spawn_apply_scene(subpane)
        .on_spawn_insert(move || Name::new(name.clone()))
        .add(|ui| {
            // The header's right end padded as the body is, so its × lines up with the rows'.
            let header = || {
                bsn! {
                    @subpane_header()
                    Node { padding: UiRect { left: px(4), right: px(6), top: px(0), bottom: px(0) } }
                    Name("header")
                }
            };
            ui.ch().on_spawn_apply_scene(header).add(|ui| {
                ui.ch().on_spawn_insert(heading_start).add(|ui| {
                    expanded = disclosure(ui, rows.collapsed, key.clone(), !inherited);
                    ui.ch()
                        .on_spawn_apply_scene(move || bsn! { @image_icon(image) Node { height: px(14) } });
                    ui.ch()
                        .on_spawn_apply_scene(move || header_caption(caption.clone(), inherited));
                    rows.summary(ui, value, expanded);
                });
                ui.ch().on_spawn_insert(widget_line).add(|ui| {
                    if inherited {
                        if icon_button(ui, "override", OVERRIDE_ICON, px(12), tokens::TEXT_DIM) {
                            action = Some(PaneAction::Override);
                        }
                        return;
                    }
                    rows.add_menu(ui, value, &ParsedPath::empty());
                    // A map of given keys adds an entry from its key's row instead, and starting
                    // contents from their dialog.
                    let counted = value.try_downcast_ref::<StartingContents>().is_some();
                    if !has_map_keys(registry, value) && !counted {
                        let (inner, path) = through_newtypes(value, ParsedPath::empty());
                        rows.add_button(ui, inner, &path);
                    }
                    let mut remove = false;
                    let removable = matches!(role, Some(PaneRole::Own { .. }));
                    remove_button(ui, removable.then_some(&mut remove));
                    if remove {
                        action = Some(PaneAction::Remove);
                    }
                });
            });
            rows.expand_if_added(&key);
            if !expanded {
                return;
            }
            let body = ui.ch().on_spawn_apply_scene(subpane_body);
            let body = match inherited {
                true => body.on_spawn_insert(|| InheritedRows),
                false => body,
            };
            body.add(|ui| {
                if let Some(note) = no_rows_note(value) {
                    ui.ch_id(note).on_spawn_apply_scene(move || placeholder(note));
                }
                rows.root(ui, value);
            });
        });
    action
}

/// The pane of an aspect that one of the root's aspects requires and the root's resolved aspects
/// lack: a header alone, bordered and unfilled, its icon and caption dim, then, where `blocked`,
/// a warning that it cannot attach at its defaults. A + ends it, which adds it.
fn missing_pane(
    ui: &mut Imm<CapsPanel>,
    inspected: &InspectedValue,
    blocked: bool,
) -> Option<PaneAction> {
    let root = &inspected.root;
    let caption = root.caption();
    let image = aspect_icon(inspected.value.as_ref());
    let name = caption.clone();
    let mut add = false;
    ui.ch_id(root.key())
        .on_spawn_apply_scene(subpane)
        .on_spawn_insert(move || Name::new(name.clone()))
        .add(|ui| {
            ui.ch().on_spawn_apply_scene(missing_header).add(|ui| {
                ui.ch().on_spawn_insert(heading_start).add(|ui| {
                    // In place of a chevron, so the icon lines up with the other panes'.
                    ui.ch().on_spawn_insert(|| Node {
                        width: px(12),
                        flex_shrink: 0.0,
                        ..default()
                    });
                    ui.ch().on_spawn_apply_scene(move || {
                        bsn! {
                            @image_icon(image) Node { height: px(14) } TextColor ThemeTextColor(tokens::TEXT_DIM)
                        }
                    });
                    ui.ch()
                        .on_spawn_apply_scene(move || header_caption(caption.clone(), true));
                    if blocked {
                        ui.ch_id("blocked").on_spawn_apply_scene(|| {
                            bsn! {
                                @image_icon(WARNING_ICON)
                                Node { height: px(12) }
                                TextColor
                                ThemeTextColor(tokens::TEXT_DIM)
                                Name("blocked")
                            }
                        });
                    }
                });
                ui.ch().on_spawn_insert(widget_line).add(|ui| {
                    add = icon_button(ui, "add", ADD_ICON, px(14), tokens::TEXT_DIM);
                });
            });
        });
    add.then_some(PaneAction::Add)
}

/// A missing aspect's header: a subpane header's layout, bordered all round and unfilled, as a
/// place for an aspect rather than one.
fn missing_header() -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            border: {UiRect::all(px(1))},
            padding: UiRect { left: px(4), right: px(6), top: px(0), bottom: px(0) },
            min_height: size::HEADER_HEIGHT,
            column_gap: px(4),
            border_radius: {BorderRadius::all(px(4))},
        }
        ThemeBorderColor(tokens::SUBPANE_HEADER_BORDER)
        Name("header")
    }
}

/// A pane's caption, in the header's font: the header's own font reaches only its direct
/// children, and the caption sits in a nested node beside its chevron and icon. A `dim` one, an
/// aspect the root does not have as its own, is dim and italic.
fn header_caption(caption: String, dim: bool) -> impl Scene {
    let (style, color) = match dim {
        true => (FontStyle::Italic, tokens::TEXT_DIM),
        false => (FontStyle::Normal, HEADER_TEXT),
    };
    bsn! {
        @label(caption)
        TextFont { style: style }
        TextLayout { linebreak: LineBreak::NoWrap }
        ThemeTextColor(color)
    }
}

/// The icon `value`'s type names in its `AspectIcon`, or a scripted aspect in its `#[icon]`, or
/// the default.
fn aspect_icon(value: &dyn PartialReflect) -> &'static str {
    if let Some(aspect) = value.try_downcast_ref::<ScriptedAspect>() {
        return aspect
            .decl()
            .attributes
            .get::<AspectIcon>()
            .map_or(DEFAULT_ASPECT_ICON, |icon| icon.0);
    }
    let attributes = match value.get_represented_type_info() {
        Some(TypeInfo::Struct(info)) => info.custom_attributes(),
        Some(TypeInfo::TupleStruct(info)) => info.custom_attributes(),
        Some(TypeInfo::Enum(info)) => info.custom_attributes(),
        _ => return DEFAULT_ASPECT_ICON,
    };
    attributes
        .get::<AspectIcon>()
        .map_or(DEFAULT_ASPECT_ICON, |icon| icon.0)
}

/// A chevron, named `toggle`, that collapses the rows under the header or heading it starts,
/// which show at first where `open`; `collapsed` remembers by `key` the rows toggled from that.
/// Returns whether the rows show.
fn disclosure(
    ui: &mut Imm<CapsPanel>,
    collapsed: &mut CollapsedRows,
    key: String,
    open: bool,
) -> bool {
    let shown = collapsed.0.contains(&key) != open;
    let mut expanded = shown;
    ui.ch_id("toggle")
        .on_spawn_apply_scene(|| bsn! { @FeathersDisclosureToggle #toggle })
        .checked(&mut expanded);
    if expanded != shown && !collapsed.0.remove(&key) {
        collapsed.0.insert(key);
    }
    expanded
}

/// What a pane says in place of rows when `value` has none to show: a struct with no fields, or
/// one whose fields are all absent, which is in effect at their defaults (an `Armature` whose
/// skeleton and clips are those of the actor's own file).
fn no_rows_note(value: &dyn PartialReflect) -> Option<&'static str> {
    if let Some(aspect) = value.try_downcast_ref::<ScriptedAspect>() {
        return aspect.decl().fields.is_empty().then_some("No fields");
    }
    let ReflectRef::Struct(fields) = value.reflect_ref() else {
        return None;
    };
    if fields.field_len() == 0 {
        return Some("No fields");
    }
    let absent = |field: &dyn PartialReflect| {
        is_option(field)
            && matches!(field.reflect_ref(), ReflectRef::Enum(option) if option.variant_name() == "None")
    };
    (0..fields.field_len())
        .filter_map(|index| fields.field_at(index))
        .all(absent)
        .then_some("All defaults")
}

/// `text`, dim and italic, named `placeholder`, standing in for rows.
fn placeholder(text: impl Into<String>) -> impl Scene {
    let text: String = text.into();
    bsn! {
        @label_dim(text)
        TextFont { style: FontStyle::Italic }
        Name("placeholder")
    }
}

/// The menu of `value`'s absent fields, `value` being `root`'s value; nothing while it has none.
/// The edits its items ask for go to `edits`.
pub fn root_add_menu(
    ui: &mut Imm<CapsPanel>,
    root: &Arc<dyn PropertyRoot>,
    value: &dyn PartialReflect,
    registry: &TypeRegistry,
    edits: &mut PropertyEdits,
    collapsed: &mut CollapsedRows,
) {
    Rows {
        root,
        registry,
        edits,
        collapsed,
        keys: None,
        depth: 0,
        added: false,
    }
    .add_menu(ui, value, &ParsedPath::empty());
}

/// The rows of `value`, `root`'s value, in whatever holds them: a struct's fields with no heading
/// of their own, or another value's one row. The edits its widgets ask for go to `edits`; new
/// values are built from the types in `registry`; `collapsed` holds the headings collapsed.
pub fn root_rows(
    ui: &mut Imm<CapsPanel>,
    root: &Arc<dyn PropertyRoot>,
    value: &dyn PartialReflect,
    registry: &TypeRegistry,
    edits: &mut PropertyEdits,
    collapsed: &mut CollapsedRows,
) {
    Rows {
        root,
        registry,
        edits,
        collapsed,
        keys: None,
        depth: 0,
        added: false,
    }
    .root(ui, value);
}

/// The short name of `value`'s type, as "ActorScale".
fn short_type_name(value: &dyn PartialReflect) -> &'static str {
    value
        .get_represented_type_info()
        .map_or("?", |info| info.type_path_table().short_path())
}

/// Builds the rows of one root's value, sending the edits they ask for to `edits`.
struct Rows<'a> {
    root: &'a Arc<dyn PropertyRoot>,
    registry: &'a TypeRegistry,
    edits: &'a mut PropertyEdits,
    collapsed: &'a mut CollapsedRows,
    /// The keys the root's value may hold, if its type gives them; `None` while they load.
    keys: Option<&'a [String]>,
    /// How many headings the rows being built are nested under.
    depth: usize,
    /// Whether a header's or heading's add button or menu just asked for an item, entry or field,
    /// which the header or heading then shows ([`Rows::expand_if_added`]).
    added: bool,
}

impl Rows<'_> {
    /// Expands the header or heading collapsed under `key` if its widgets just asked for
    /// something to be added, so the new row shows once the edit is made.
    fn expand_if_added(&mut self, key: &str) {
        if std::mem::take(&mut self.added) {
            self.collapsed.0.remove(key);
        }
    }

    /// The width of the caption column at the current depth.
    fn caption_width(&self) -> f32 {
        caption_width(self.depth)
    }

    /// While the rows under a header are collapsed, a dim summary of `value`, named `summary`: a
    /// list's length, or its type's `PropertySummary`. Nothing while they show, or for a value with
    /// no summary.
    fn summary(&self, ui: &mut Imm<CapsPanel>, value: &dyn PartialReflect, expanded: bool) {
        let Some(text) = (!expanded).then(|| self.summary_text(value)).flatten() else {
            return;
        };
        ui.ch_id("summary")
            .on_spawn_apply_scene(|| {
                bsn! {
                    @value_text("")
                    ThemeTextColor(tokens::TEXT_DIM)
                    Name("summary")
                    Node { min_width: px(0), overflow: Overflow::clip_x() }
                }
            })
            .on_hash_change_text_fn(&text, || text.clone());
    }

    /// The words that stand for `value` while its rows are collapsed, if any.
    fn summary_text(&self, value: &dyn PartialReflect) -> Option<String> {
        let (inner, _) = through_newtypes(value, ParsedPath::empty());
        if has_map_keys(self.registry, value) {
            let (ReflectRef::Map(map), Some(keys)) = (inner.reflect_ref(), self.keys) else {
                return None;
            };
            // A key set to `false` is as good as absent.
            let set = keys
                .iter()
                .filter_map(|key| map.get(key))
                .filter(|value| value.try_downcast_ref::<bool>() != Some(&false))
                .count();
            let total = keys.len();
            return Some(match unused_keys(map, keys).len() {
                0 => format!("{set} of {total}"),
                unused => format!("{set} of {total}, {unused} unused"),
            });
        }
        match inner.reflect_ref() {
            ReflectRef::List(list) => {
                return Some(match list.len() {
                    1 => "1 item".to_string(),
                    count => format!("{count} items"),
                })
            }
            ReflectRef::Map(map) => {
                return Some(match map.len() {
                    1 => "1 entry".to_string(),
                    count => format!("{count} entries"),
                })
            }
            _ => {}
        }
        let reflect = value.try_as_reflect()?;
        let summary = self
            .registry
            .get_type_data::<ReflectPropertySummary>(reflect.reflect_type_info().type_id())?;
        Some(summary.get(reflect)?.property_summary())
    }

    /// A heading over rows, named `name`, keyed by `path`: on a line named `heading`, a chevron that
    /// collapses them, `start` (the heading's caption, or a map entry's key), and its summary
    /// while collapsed, then `widgets` and the × column at its right; below it, while expanded,
    /// `body`'s rows, set in behind a stripe, one level deeper.
    #[expect(
        clippy::too_many_arguments,
        reason = "a heading's parts, each used once"
    )]
    fn heading(
        &mut self,
        row: ImmEntity<CapsPanel>,
        name: Name,
        value: &dyn PartialReflect,
        path: &ParsedPath,
        remove: Option<&mut bool>,
        start: impl FnOnce(&mut Self, &mut Imm<CapsPanel>),
        widgets: impl FnOnce(&mut Self, &mut Imm<CapsPanel>),
        body: impl FnOnce(&mut Self, &mut Imm<CapsPanel>),
    ) {
        let key = format!("{} {path}", self.root.key());
        row.on_spawn_insert(move || (name, heading_node()))
            .add(|ui| {
                let mut expanded = true;
                let line = || (Name::new("heading"), caption_line());
                ui.ch().on_spawn_insert(line).add(|ui| {
                    ui.ch().on_spawn_insert(heading_start).add(|ui| {
                        expanded = disclosure(ui, self.collapsed, key.clone(), true);
                        start(self, ui);
                        self.summary(ui, value, expanded);
                    });
                    ui.ch().on_spawn_insert(widget_line).add(|ui| {
                        widgets(self, ui);
                        remove_button(ui, remove);
                    });
                    self.expand_if_added(&key);
                });
                if expanded {
                    ui.ch_id("rows")
                        .on_spawn_apply_scene(indented_node)
                        .add(|ui| {
                            self.depth += 1;
                            body(self, ui);
                            self.depth -= 1;
                        });
                }
            });
    }
    /// Asks for `value` to be written at `path`.
    fn set(&mut self, path: &ParsedPath, value: impl PartialReflect) {
        self.edits.set(self.root, path.clone(), value);
    }

    /// Asks for the `Option` of type `option` at `path` to be set to `Some` holding its value
    /// type's default (`add`), or to `None`.
    fn add_or_remove(&mut self, path: &ParsedPath, option: &TypeInfo, add: bool) {
        let kind = if add { EditKind::Add } else { EditKind::Remove };
        match option_value(self.registry, option, add) {
            Some(value) => self.edits.push(self.root, path.clone(), kind, Some(value)),
            None => error!("Cannot make a {} value", option.type_path()),
        }
    }

    /// The rows of the root's value: a struct's fields, a list's items, a row per key of a map
    /// whose type gives its keys, a map's entries (through newtypes), or another value's one row.
    fn root(&mut self, ui: &mut Imm<CapsPanel>, value: &dyn PartialReflect) {
        if let Some(aspect) = value.try_downcast_ref::<ScriptedAspect>() {
            self.scripted_fields(ui, aspect);
            return;
        }
        // Counted in a dialog of every item, rather than a row per entry. Captioned apart from
        // its pane, which already names the aspect.
        if value.try_downcast_ref::<StartingContents>().is_some() {
            let head = RowHead {
                name: "StartingContents",
                caption: Some("Items"),
                width: self.caption_width(),
            };
            let attrs = &CustomAttributes::default();
            self.row_with(ui, head, attrs, value, ParsedPath::empty(), None);
            return;
        }
        let (inner, path) = through_newtypes(value, ParsedPath::empty());
        if has_map_keys(self.registry, value) {
            self.keyed(ui, inner, &path);
            return;
        }
        // A newtype's list or map is annotated on the newtype's one field.
        let unannotated = CustomAttributes::default();
        let attrs = match value.get_represented_type_info() {
            Some(TypeInfo::TupleStruct(info)) => info
                .field_at(0)
                .map_or(&unannotated, |field| field.custom_attributes()),
            _ => &unannotated,
        };
        match (value.reflect_ref(), inner.reflect_ref()) {
            (ReflectRef::Struct(_), _) => self.fields(ui, value, &ParsedPath::empty()),
            (_, ReflectRef::List(_)) => self.items(ui, inner, &path, attrs),
            _ if string_keyed(inner) => self.entries(ui, inner, &path, attrs),
            // Captioned by its type's `DisplayName`, if it has one, as an enum entry's is.
            _ => {
                let attrs = match value.get_represented_type_info() {
                    Some(TypeInfo::Enum(info)) => info.custom_attributes(),
                    Some(TypeInfo::TupleStruct(info)) => info.custom_attributes(),
                    _ => &CustomAttributes::default(),
                };
                self.row(
                    ui,
                    short_type_name(value),
                    attrs,
                    value,
                    ParsedPath::empty(),
                    None,
                );
            }
        }
    }

    /// A boxed-plus menu of the absent fields of `value`, a struct at `path`: its `Option`
    /// fields that are `None` and can be edited. Picking one adds it. Nothing if the menu would
    /// be empty.
    fn add_menu(&mut self, ui: &mut Imm<CapsPanel>, value: &dyn PartialReflect, path: &ParsedPath) {
        let (Some(TypeInfo::Struct(info)), ReflectRef::Struct(fields)) =
            (value.get_represented_type_info(), value.reflect_ref())
        else {
            return;
        };
        let absent: Vec<_> = info
            .iter()
            .enumerate()
            .filter_map(|(index, field_info)| {
                let field = fields.field_at(index)?;
                let attrs = field_info.custom_attributes();
                let ReflectRef::Enum(option) = field.reflect_ref() else {
                    return None;
                };
                if !is_option(field) || option.variant_name() != "None" {
                    return None;
                }
                if attrs.get::<ReadOnly>().is_some() {
                    return None;
                }
                let caption = attrs
                    .get::<DisplayName>()
                    .map_or(field_info.name(), |name| name.0);
                Some((
                    field_info.name(),
                    caption,
                    field.get_represented_type_info()?,
                ))
            })
            .collect();
        if absent.is_empty() {
            return;
        }
        let mut picked = None;
        ui.ch_id("add")
            .on_spawn_apply_scene(|| bsn! { @FeathersMenu #add })
            .add(|ui| {
                ui.ch().on_spawn_apply_scene(|| {
                    bsn! {
                        @FeathersMenuToolButton {
                            @caption: bsn! {
                                @image_icon(ADD_ICON) Node { height: px(18) }
                            },
                            @arrow: false,
                        }
                        // The menu tool button is always Normal, boxed; plain, as the list's
                        // boxed plus is.
                        ButtonVariant::Plain
                    }
                });
                ui.ch().on_spawn_apply_scene(right_aligned_popup).add(|ui| {
                    for &(name, caption, option) in &absent {
                        if menu_item(ui.ch_id(name), caption, format!("add_{name}")) {
                            picked = Some((name, option));
                        }
                    }
                });
            });
        if let Some((name, option)) = picked {
            self.add_or_remove(&path.with_field(name), option, true);
            self.added = true;
        }
    }

    /// The rows of `aspect`'s fields, config and state alike, in declaration order, each at the
    /// path of its name as a struct's field is. Reflection sees the aspect as one opaque value,
    /// so its declaration lists the fields, and their attributes annotate them.
    fn scripted_fields(&mut self, ui: &mut Imm<CapsPanel>, aspect: &ScriptedAspect) {
        for (field, value) in aspect.fields() {
            let name = intern(&field.name);
            let path = ParsedPath::empty().with_field(name);
            let value = value.as_partial_reflect();
            self.row(ui, name, &field.attributes, value, path, None);
        }
    }

    /// The rows of the fields of `value`, a struct at `path`.
    fn fields(&mut self, ui: &mut Imm<CapsPanel>, value: &dyn PartialReflect, path: &ParsedPath) {
        let (Some(TypeInfo::Struct(info)), ReflectRef::Struct(fields)) =
            (value.get_represented_type_info(), value.reflect_ref())
        else {
            return;
        };
        for (index, field_info) in info.iter().enumerate() {
            if let Some(field) = fields.field_at(index) {
                let name = field_info.name();
                self.row(
                    ui,
                    name,
                    field_info.custom_attributes(),
                    field,
                    path.with_field(name),
                    None,
                );
            }
        }
    }

    /// The row of `value`, at `path`, named `name`, and captioned so unless its attributes `attrs`
    /// name it. With `remove`, the row's × column holds a × that sets it.
    fn row(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        name: &'static str,
        attrs: &CustomAttributes,
        value: &dyn PartialReflect,
        path: ParsedPath,
        remove: Option<&mut bool>,
    ) {
        let head = RowHead {
            name,
            caption: Some(attrs.get::<DisplayName>().map_or(name, |name| name.0)),
            width: self.caption_width(),
        };
        self.row_with(ui, head, attrs, value, path, remove);
    }

    /// The row of `value`, at `path`, named and captioned as `head` says.
    fn row_with(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        head: RowHead,
        attrs: &CustomAttributes,
        value: &dyn PartialReflect,
        path: ParsedPath,
        remove: Option<&mut bool>,
    ) {
        // An `Option` is its value's row, ending in a × that removes the value, or no row while
        // it has none.
        if is_option(value) {
            let (ReflectRef::Enum(option), Some(info)) =
                (value.reflect_ref(), value.get_represented_type_info())
            else {
                return;
            };
            let Some(inner) = option.field_at(0) else {
                return;
            };
            let inner_path = path.with_tuple(0);
            if attrs.get::<ReadOnly>().is_some() {
                self.row_with(ui, head, attrs, inner, inner_path, remove);
                return;
            }
            let mut removed = false;
            self.row_with(ui, head, attrs, inner, inner_path, Some(&mut removed));
            if removed {
                self.add_or_remove(&path, info, false);
            }
            return;
        }
        let name = head.name;
        let caption = head.caption.unwrap_or(name);
        // A model, picked from a list of its kind rather than typed.
        if let Some((kind, model)) = model_field(value) {
            if attrs.get::<ReadOnly>().is_none() {
                let row = ui.ch_id(path.clone());
                if let Some(chosen) = model_row(row, head, kind, model, remove) {
                    self.set(&path.with_tuple(0), chosen);
                }
                return;
            }
        }
        let type_id = value.get_represented_type_info().map(TypeInfo::type_id);
        let inner = newtype_field(value).and_then(|field| field.try_downcast_ref::<String>());
        // A file under `assets/`, typed or chosen from its kind's files.
        let file_kind = type_id
            .and_then(|id| self.registry.get_type_data::<ReflectAssetFile>(id))
            .copied();
        if let (Some(kind), Some(file)) = (file_kind, inner) {
            if attrs.get::<ReadOnly>().is_none() {
                let row = ui.ch_id(path.clone());
                if let Some(chosen) = asset_file_row(row, head, kind, file, remove) {
                    self.set(&path.with_tuple(0), chosen);
                }
                return;
            }
        }
        // A dialogue set, chosen from the sets in `dialogue/`.
        if let Some(set) = value.try_downcast_ref::<DialogueSetRef>() {
            if attrs.get::<ReadOnly>().is_none() {
                let row = ui.ch_id(path.clone());
                if let Some(chosen) = dialogue_set_row(row, head, &set.0, remove) {
                    self.set(&path.with_tuple(0), chosen);
                }
                return;
            }
        }
        // A catalog entry, chosen from its kind's entries.
        let entry_kind = type_id
            .and_then(|id| self.registry.get_type_data::<ReflectEntryRef>(id))
            .cloned();
        if let (Some(kind), Some(entry)) = (entry_kind, inner) {
            if attrs.get::<ReadOnly>().is_none() {
                let row = ui.ch_id(path.clone());
                if let Some(chosen) = entry_ref_row(row, head, caption, kind, entry, remove) {
                    self.set(&path.with_tuple(0), chosen);
                }
                return;
            }
        }
        // The exemplar another extends, chosen from a list of them.
        if let Some(reference) = value.try_downcast_ref::<ExemplarRef>() {
            if attrs.get::<ReadOnly>().is_none() {
                let row = ui.ch_id(path.clone());
                let mut clear = false;
                let clearable = reference.0.is_some().then_some(&mut clear);
                exemplar_ref_row(row, head, reference, self.root, clearable);
                if clear {
                    self.set(&path, ExemplarRef(None));
                }
                return;
            }
        }
        // Starting contents, counted in a dialog of every item.
        if let Some(contents) = value.try_downcast_ref::<StartingContents>() {
            if attrs.get::<ReadOnly>().is_none() {
                let row = ui.ch_id(path.clone());
                contents_row(row, head, contents, self.root, path, remove);
                return;
            }
        }
        // An instance's label, set through Rename…'s dialog.
        if let Some(label) = value.try_downcast_ref::<InstanceLabel>() {
            instance_label_row(ui.ch_id(path.clone()), head, label);
            return;
        }
        // A portal's connection to another.
        if let Some(link) = value.try_downcast_ref::<PortalLink>() {
            portal_link_row(ui.ch_id(path.clone()), head, link);
            return;
        }
        // A newtype is its field's row, annotated as its field is, if it is.
        if let Some(inner) = newtype_field(value) {
            if value.try_downcast_ref::<HexColor>().is_none() {
                let attrs = match value.get_represented_type_info() {
                    Some(TypeInfo::TupleStruct(info)) => info
                        .field_at(0)
                        .map(|field| field.custom_attributes())
                        .filter(|own| !own.is_empty())
                        .unwrap_or(attrs),
                    _ => attrs,
                };
                self.row_with(ui, head, attrs, inner, path.with_tuple(0), remove);
                return;
            }
        }
        // Rows are keyed by path, so they keep their entities from frame to frame.
        let row = ui.ch_id(path.clone());
        if attrs.get::<ReadOnly>().is_some() {
            read_only_row(row, head, value, remove);
            return;
        }
        if let Some(&flag) = value.try_downcast_ref::<bool>() {
            let mut edited = flag;
            row.on_spawn_insert(move || head.node()).add(|ui| {
                head.caption_cell(ui);
                ui.ch()
                    .on_spawn_apply_scene(|| bsn! { @FeathersCheckbox #check })
                    .checked(&mut edited);
                ui.ch().on_spawn_insert(spacer);
                remove_button(ui, remove);
            });
            if edited != flag {
                self.set(&path, edited);
            }
        } else if let Some(&number) = value.try_downcast_ref::<f32>() {
            if let Some(edited) = self.number_row(row, head, attrs, number, remove) {
                self.set(&path, edited);
            }
        } else if let Some(&number) = value.try_downcast_ref::<f64>() {
            if let Some(edited) = self.number_row(row, head, attrs, number, remove) {
                self.set(&path, edited);
            }
        } else if let Some(&number) = value.try_downcast_ref::<i32>() {
            if let Some(edited) = self.number_row(row, head, attrs, number, remove) {
                self.set(&path, edited);
            }
        } else if let Some(&number) = value.try_downcast_ref::<i64>() {
            if let Some(edited) = self.number_row(row, head, attrs, number, remove) {
                self.set(&path, edited);
            }
        } else if let Some((number, max)) = unsigned(value) {
            if let Some(edited) = self.unsigned_row(row, head, attrs, number, max, remove) {
                self.set_unsigned(&path, value, edited);
            }
        } else if let Some(&vector) = value.try_downcast_ref::<Vec3>() {
            self.vec3_row(row, head, attrs, vector, &path, remove);
        } else if let Some(&color) = value.try_downcast_ref::<HexColor>() {
            let mut edited = Color::Srgba(color.0);
            color_row(row, head, &mut edited, remove);
            if edited != Color::Srgba(color.0) {
                self.set(&path, HexColor(edited.to_srgba()));
            }
        } else if let Some(text) = value.try_downcast_ref::<String>() {
            let multiline = attrs.get::<Multiline>().is_some();
            if let Some(edited) = text_row(row, head, text, multiline, remove) {
                self.set(&path, edited);
            }
        } else if let ReflectRef::Enum(_) = value.reflect_ref() {
            self.enum_row(row, head, value, &path, remove);
        } else if let ReflectRef::List(_) = value.reflect_ref() {
            self.heading(
                row,
                name.into(),
                value,
                &path,
                remove,
                |_, ui| heading_caption(ui, caption),
                |rows, ui| rows.add_button(ui, value, &path),
                |rows, ui| rows.items(ui, value, &path, attrs),
            );
        } else if string_keyed(value) {
            self.heading(
                row,
                name.into(),
                value,
                &path,
                remove,
                |_, ui| heading_caption(ui, caption),
                |rows, ui| rows.add_button(ui, value, &path),
                |rows, ui| rows.entries(ui, value, &path, attrs),
            );
        } else if let ReflectRef::Struct(_) = value.reflect_ref() {
            self.heading(
                row,
                name.into(),
                value,
                &path,
                remove,
                |_, ui| heading_caption(ui, caption),
                |rows, ui| {
                    rows.add_menu(ui, value, &path);
                },
                |rows, ui| rows.fields(ui, value, &path),
            );
        } else {
            read_only_row(row, head, value, remove);
        }
    }

    /// A number input, named `input` so plans can read its value, after the row's caption.
    /// Returns the number edited in it, if it changed.
    fn number_row<T: NumberField>(
        &mut self,
        row: ImmEntity<CapsPanel>,
        head: RowHead,
        attrs: &CustomAttributes,
        value: T,
        remove: Option<&mut bool>,
    ) -> Option<T> {
        let look = NumberLook::from_attributes::<T>(attrs);
        number_look_row(row, head, look, value, remove)
    }

    /// A number input for an unsigned number, `value`, of a type whose largest is `max`: an `i64`
    /// input limited to 0 through `max`, within any range the field's annotations give. Returns
    /// the number edited in it, if it changed.
    fn unsigned_row(
        &mut self,
        row: ImmEntity<CapsPanel>,
        head: RowHead,
        attrs: &CustomAttributes,
        value: u64,
        max: u64,
        remove: Option<&mut bool>,
    ) -> Option<u64> {
        let mut look = NumberLook::from_attributes::<i64>(attrs);
        let max = max.min(i64::MAX as u64) as i64;
        let (low, high) = match look.range {
            Some(NumericRange::I64(range)) => (*range.start(), *range.end()),
            _ => (0, max),
        };
        look.range = Some(NumericRange::I64(low.max(0)..=high.min(max)));
        let shown = value.min(max as u64) as i64;
        let edited = number_look_row(row, head, look, shown, remove)?;
        Some(edited.max(0) as u64)
    }

    /// Writes `number` at `path`, as the unsigned type of `value`, the value there now.
    fn set_unsigned(&mut self, path: &ParsedPath, value: &dyn PartialReflect, number: u64) {
        if value.represents::<u8>() {
            self.set(path, number as u8);
        } else if value.represents::<u16>() {
            self.set(path, number as u16);
        } else if value.represents::<u32>() {
            self.set(path, number as u32);
        } else if value.represents::<u64>() {
            self.set(path, number);
        } else if value.represents::<usize>() {
            self.set(path, number as usize);
        }
    }

    /// Three number inputs after the row's caption, labeled X, Y and Z beside their axes' colored
    /// sigils.
    fn vec3_row(
        &mut self,
        row: ImmEntity<CapsPanel>,
        head: RowHead,
        attrs: &CustomAttributes,
        value: Vec3,
        path: &ParsedPath,
        remove: Option<&mut bool>,
    ) {
        let look = NumberLook::from_attributes::<f32>(attrs);
        let shown = value.to_array();
        let mut edited = shown;
        row.on_spawn_insert(move || head.node()).add(|ui| {
            head.caption_cell(ui);
            let [x, y, z] = &mut edited;
            let axes = [
                ("x", "X", tokens::TEXT_INPUT_X_AXIS, x),
                ("y", "Y", tokens::TEXT_INPUT_Y_AXIS, y),
                ("z", "Z", tokens::TEXT_INPUT_Z_AXIS, z),
            ];
            for (name, label, sigil, component) in axes {
                number_input(ui.ch(), name, Some((label, sigil)), look.clone(), component);
            }
            remove_button(ui, remove);
        });
        for ((axis, old), new) in ["x", "y", "z"].into_iter().zip(shown).zip(edited) {
            if new != old {
                self.set(&path.with_field(axis), new);
            }
        }
    }

    /// The rows of the items of `value`, a list at `path`, captioned and named "#1" and on, each
    /// with a × that removes it. `attrs`, the list's own, annotate each item.
    fn items(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        value: &dyn PartialReflect,
        path: &ParsedPath,
        attrs: &CustomAttributes,
    ) {
        let ReflectRef::List(list) = value.reflect_ref() else {
            return;
        };
        if list.is_empty() {
            ui.ch_id("No items")
                .on_spawn_apply_scene(|| placeholder("No items"));
            return;
        }
        let mut removed = None;
        for (index, item) in list.iter().enumerate() {
            let mut remove = false;
            // Captioned here rather than by `row`, which would take the list's `DisplayName`.
            let head = RowHead {
                name: item_caption(index),
                caption: Some(item_caption(index)),
                width: self.caption_width(),
            };
            self.row_with(
                ui,
                head,
                attrs,
                item,
                path.with_item(index),
                Some(&mut remove),
            );
            if remove {
                removed = Some(index);
            }
        }
        if let Some(index) = removed {
            let kind = EditKind::RemoveItem(index);
            self.edits.push(self.root, path.clone(), kind, None);
        }
    }

    /// A boxed plus for `value`, at `path`: if it is a list, named `add_item`, adding an item at
    /// its end, a [`new_value`] of its type; if a map with string keys, named `add_entry`, adding
    /// an entry with an empty key and a new value of its value type, unless it has one with an empty key
    /// already, whose key is still to be typed. Nothing for any other value.
    fn add_button(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        value: &dyn PartialReflect,
        path: &ParsedPath,
    ) {
        let (name, value_type) = match (value.reflect_ref(), value.get_represented_type_info()) {
            (ReflectRef::List(_), Some(TypeInfo::List(info))) => ("add_item", info.item_ty()),
            (ReflectRef::Map(_), Some(TypeInfo::Map(info))) if string_keyed(value) => {
                ("add_entry", info.value_ty())
            }
            _ => return,
        };
        if !icon_button(ui, name, ADD_ICON, px(18), tokens::TEXT_MAIN) {
            return;
        }
        let Some(new) = new_value(self.registry, value_type.id()) else {
            error!("Cannot make a {}", value_type.path());
            return;
        };
        match value.reflect_ref() {
            ReflectRef::List(list) => {
                let kind = EditKind::AddItem(list.len());
                self.edits.push(self.root, path.clone(), kind, Some(new));
            }
            ReflectRef::Map(map) if map.get(&String::new()).is_none() => {
                self.edits
                    .add_entry(self.root, path.clone(), String::new(), new);
            }
            _ => {}
        }
        // Shown even while it adds nothing: the entry whose key is still empty.
        self.added = true;
    }

    /// The rows of the entries of `value`, a map with string keys at `path`, in the order of
    /// their keys, an entry whose key is still empty last, where a new one is added. Each has a ×
    /// that removes it. `attrs`, the map's own, annotate each value.
    fn entries(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        value: &dyn PartialReflect,
        path: &ParsedPath,
        attrs: &CustomAttributes,
    ) {
        let ReflectRef::Map(map) = value.reflect_ref() else {
            return;
        };
        if map.is_empty() {
            ui.ch_id("No entries")
                .on_spawn_apply_scene(|| placeholder("No entries"));
            return;
        }
        let mut entries: Vec<(&str, &dyn PartialReflect)> = map
            .iter()
            .filter_map(|(key, value)| Some((key.try_downcast_ref::<String>()?.as_str(), value)))
            .collect();
        entries.sort_by_key(|&(key, _)| (key.is_empty(), key));
        let (mut removed, mut renamed) = (None, None);
        for (key, value) in entries {
            let mut remove = false;
            if let Some(new) = self.entry(ui, key, value, path, attrs, &mut remove) {
                // A key that is empty, or another entry's, is not committed: the input shows the
                // entry's own again.
                if !new.is_empty() && map.get(&new).is_none() {
                    renamed = Some((key.to_string(), new));
                }
            }
            if remove {
                removed = Some(key.to_string());
            }
        }
        if let Some(key) = removed {
            self.edits.remove_entry(self.root, path.clone(), key);
        }
        if let Some((from, to)) = renamed {
            self.edits.rename_key(self.root, path.clone(), from, to);
        }
    }

    /// The rows of `value`, a map at `path`, one per key of [`Rows::keys`], in their order: a
    /// checkbox each for a map of `bool`s, else a row each; then a row per entry whose key is not
    /// among them.
    fn keyed(&mut self, ui: &mut Imm<CapsPanel>, value: &dyn PartialReflect, path: &ParsedPath) {
        let (ReflectRef::Map(map), Some(TypeInfo::Map(info))) =
            (value.reflect_ref(), value.get_represented_type_info())
        else {
            return;
        };
        let Some(keys) = self.keys else {
            ui.ch_id("Loading")
                .on_spawn_apply_scene(|| placeholder("Loading"));
            return;
        };
        if keys.is_empty() {
            ui.ch_id("No slots")
                .on_spawn_apply_scene(|| placeholder("No slots"));
        } else if info.value_ty().is::<bool>() {
            self.key_checkboxes(ui, map, keys, path);
        } else {
            self.key_rows(ui, map, info, keys, path);
        }
        self.unused_rows(ui, map, keys, path);
    }

    /// A row per entry of `map`, at `path`, whose key is not among `keys`, as one left from
    /// another skin: named and captioned with its key, marked "unused", with a × that removes it.
    fn unused_rows(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        map: &dyn Map,
        keys: &[String],
        path: &ParsedPath,
    ) {
        let width = self.caption_width();
        for key in unused_keys(map, keys) {
            let name = key.to_string();
            let mut remove = false;
            // Keyed apart from a slot's row, so a key that becomes a slot gets a new row.
            ui.ch_id(("unused", key.to_string()))
                .on_spawn_insert(move || (Name::new(name.clone()), widget_line()))
                .add(|ui| {
                    caption_cell(ui, key.to_string(), width);
                    ui.ch().on_spawn_apply_scene(|| placeholder("unused"));
                    ui.ch().on_spawn_insert(spacer);
                    remove_button(ui, Some(&mut remove));
                });
            if remove {
                self.edits
                    .remove_entry(self.root, path.clone(), key.to_string());
            }
        }
    }

    /// A row per key of `keys` for `map`, a map of type `info` at `path`, named and captioned with
    /// the key: its value's widget, in a row named `value`, with a × that removes the entry; or,
    /// while it has no entry, a "not set" button, named `unset`, adding one with its value type's
    /// default.
    fn key_rows(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        map: &dyn Map,
        info: &MapInfo,
        keys: &[String],
        path: &ParsedPath,
    ) {
        let width = self.caption_width();
        let (mut removed, mut added) = (None, None);
        for key in keys {
            let row = ui.ch_id(key.clone());
            let name = key.clone();
            let caption = key.clone();
            match map.get(key) {
                Some(entry) => {
                    let mut remove = false;
                    let entry_path = path.with_key(key);
                    row.on_spawn_insert(move || (Name::new(name.clone()), widget_line()))
                        .add(|ui| {
                            caption_cell(ui, caption, width);
                            let value_node = EntryLayout::Wide.value_node();
                            ui.ch()
                                .on_spawn_insert(move || value_node.clone())
                                .add(|ui| {
                                    let head = RowHead {
                                        name: "value",
                                        caption: None,
                                        width: 0.0,
                                    };
                                    let attrs = CustomAttributes::default();
                                    self.row_with(
                                        ui,
                                        head,
                                        &attrs,
                                        entry,
                                        entry_path,
                                        Some(&mut remove),
                                    );
                                });
                        });
                    if remove {
                        removed = Some(key.clone());
                    }
                }
                None => {
                    row.on_spawn_insert(move || (Name::new(name.clone()), widget_line()))
                        .add(|ui| {
                            caption_cell(ui, caption, width);
                            if ui
                                .ch_id("unset")
                                .on_spawn_apply_scene(unset_button)
                                .activated()
                            {
                                added = Some(key.clone());
                            }
                            remove_button(ui, None);
                        });
                }
            }
        }
        if let Some(key) = removed {
            self.edits.remove_entry(self.root, path.clone(), key);
        }
        if let Some(key) = added {
            let value_type = info.value_ty();
            match new_value(self.registry, value_type.id()) {
                Some(new) => self.edits.add_entry(self.root, path.clone(), key, new),
                None => error!("Cannot make a {}", value_type.path()),
            }
        }
    }

    /// A checkbox per key of `keys` for `map`, a map of `bool`s at `path`, named and captioned with
    /// the key, in two columns, in a node named `checkboxes`. Checking writes `true`, adding the
    /// entry if there is none, and unchecking removes the entry.
    fn key_checkboxes(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        map: &dyn Map,
        keys: &[String],
        path: &ParsedPath,
    ) {
        let mut toggled = None;
        ui.ch_id("checkboxes")
            .on_spawn_insert(|| {
                (
                    Name::new("checkboxes"),
                    Node {
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                        column_gap: px(8),
                        row_gap: px(4),
                        ..default()
                    },
                )
            })
            .add(|ui| {
                for key in keys {
                    let shown = map
                        .get(key)
                        .and_then(|value| value.try_downcast_ref::<bool>())
                        .copied()
                        .unwrap_or(false);
                    let mut checked = shown;
                    let name = key.clone();
                    ui.ch_id(key.clone())
                        .on_spawn_apply_scene(move || key_checkbox(name.clone()))
                        .checked(&mut checked);
                    if checked != shown {
                        toggled = Some((key, checked));
                    }
                }
            });
        let Some((key, checked)) = toggled else {
            return;
        };
        if !checked {
            self.edits
                .remove_entry(self.root, path.clone(), key.clone());
        } else if map.get(key).is_some() {
            self.set(&path.with_key(key), true);
        } else {
            self.edits
                .add_entry(self.root, path.clone(), key.clone(), Box::new(true));
        }
    }

    /// The row of the entry `key`, holding `value`, of the map at `path`, named after its key, or
    /// `new_entry` while its key is empty. A text input, named `key`, holds its key, then a row
    /// named `value` its value's widget: in a column of fixed width for a narrow widget, else
    /// sharing the width with the key. A value of several rows is a heading instead, its key in
    /// place of a caption. The entry's × sets `remove`. Returns the key the input commits.
    fn entry(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        key: &str,
        value: &dyn PartialReflect,
        path: &ParsedPath,
        attrs: &CustomAttributes,
        remove: &mut bool,
    ) -> Option<String> {
        let path = path.with_key(key);
        let name = Name::new(match key.is_empty() {
            true => "new_entry".to_string(),
            false => key.to_string(),
        });
        let row = ui.ch_id(path.clone());
        let mut committed = None;
        let layout = entry_layout(value);
        if layout == EntryLayout::Rows {
            let (inner, inner_path) = through_newtypes(value, path.clone());
            self.heading(
                row,
                name,
                value,
                &path,
                Some(remove),
                |_, ui| committed = text_field(ui, "key", key, false, false),
                |rows, ui| {
                    rows.add_menu(ui, inner, &inner_path);
                    rows.add_button(ui, inner, &inner_path);
                },
                |rows, ui| match inner.reflect_ref() {
                    ReflectRef::List(_) => rows.items(ui, inner, &inner_path, attrs),
                    ReflectRef::Struct(_) => rows.fields(ui, inner, &inner_path),
                    _ if string_keyed(inner) => rows.entries(ui, inner, &inner_path, attrs),
                    _ => {
                        let head = RowHead {
                            name: "value",
                            caption: Some("Value"),
                            width: rows.caption_width(),
                        };
                        rows.row_with(ui, head, attrs, inner, inner_path.clone(), None);
                    }
                },
            );
            return committed;
        }
        row.on_spawn_insert(move || (name, widget_line()))
            .add(|ui| {
                committed = text_field(ui, "key", key, false, false);
                ui.ch()
                    .on_spawn_insert(move || layout.value_node())
                    .add(|ui| {
                        let head = RowHead {
                            name: "value",
                            caption: None,
                            width: 0.0,
                        };
                        self.row_with(ui, head, attrs, value, path, Some(remove));
                    });
            });
        committed
    }

    /// The row's caption with a select of the variants of `value`, an enum at `path`; below it,
    /// the fields of the variant chosen, as its siblings, not set in: they are the enum's value,
    /// not a part of it. Picking another variant asks for it, carrying over the fields of the same
    /// name and type.
    fn enum_row(
        &mut self,
        row: ImmEntity<CapsPanel>,
        head: RowHead,
        value: &dyn PartialReflect,
        path: &ParsedPath,
        remove: Option<&mut bool>,
    ) {
        let (ReflectRef::Enum(current), Some(TypeInfo::Enum(info))) =
            (value.reflect_ref(), value.get_represented_type_info())
        else {
            return;
        };
        let index = current.variant_index();
        let mut picked = None;
        row.on_spawn_insert(move || (Name::new(head.name), heading_node()))
            .add(|ui| {
                ui.ch().on_spawn_insert(widget_line).add(|ui| {
                    head.caption_cell(ui);
                    picked = variant_select(ui, info.variant_names(), index);
                    remove_button(ui, remove);
                });
                if current.field_len() > 0 {
                    // Keyed by variant, so another variant's fields get rows of their own.
                    ui.ch_id(current.variant_name())
                        .on_spawn_insert(column)
                        .add(|ui| self.variant_fields(ui, current, info, path));
                }
            });
        let Some(picked) = picked.filter(|&picked| picked != index) else {
            return;
        };
        let name = info.variant_names()[picked];
        match variant_value(self.registry, current, name) {
            Some(value) => self
                .edits
                .push(self.root, path.clone(), EditKind::Set, Some(value)),
            None => error!("Cannot make a {}::{name}", info.type_path()),
        }
    }

    /// The rows of the fields of `value`'s variant, `value` an enum of type `info` at `path`.
    fn variant_fields(
        &mut self,
        ui: &mut Imm<CapsPanel>,
        value: &dyn Enum,
        info: &bevy::reflect::enums::EnumInfo,
        path: &ParsedPath,
    ) {
        let Some(variant) = info.variant(value.variant_name()) else {
            return;
        };
        for index in 0..value.field_len() {
            let Some(field) = value.field_at(index) else {
                continue;
            };
            let (name, attrs, field_path) = match variant {
                VariantInfo::Struct(variant) => {
                    let Some(field_info) = variant.field_at(index) else {
                        continue;
                    };
                    let name = field_info.name();
                    (name, field_info.custom_attributes(), path.with_field(name))
                }
                VariantInfo::Tuple(variant) => {
                    let Some(field_info) = variant.field_at(index) else {
                        continue;
                    };
                    let name = short_type_name(field);
                    (name, field_info.custom_attributes(), path.with_tuple(index))
                }
                VariantInfo::Unit(_) => return,
            };
            self.row(ui, name, attrs, field, field_path, None);
        }
    }
}

/// The boxed plus that adds a field or an item.
const ADD_ICON: &str = "editor/icons/add_box.png";

/// "#1", "#2" and on: a list item's caption and name, for its `index`. Each is made once and
/// kept, since rows take their captions for good.
fn item_caption(index: usize) -> &'static str {
    static CAPTIONS: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut captions = CAPTIONS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    while captions.len() <= index {
        let caption = format!("#{}", captions.len() + 1);
        captions.push(Box::leak(caption.into_boxed_str()));
    }
    captions[index]
}

/// `value` and its `path` within the root, or, while it is a newtype other than a color, its one
/// field and that field's path.
fn through_newtypes(
    value: &dyn PartialReflect,
    path: ParsedPath,
) -> (&dyn PartialReflect, ParsedPath) {
    match newtype_field(value) {
        Some(inner) if value.try_downcast_ref::<HexColor>().is_none() => {
            through_newtypes(inner, path.with_tuple(0))
        }
        _ => (value, path),
    }
}

/// A new value of the type `type_id`, for a list's item or a map's entry: its default, or, for a
/// list or map type with none (Bevy gives `Vec` and the maps no `ReflectDefault`), an empty one.
/// A real value of the type, built through `registry`.
fn new_value(
    registry: &TypeRegistry,
    type_id: std::any::TypeId,
) -> Option<Box<dyn PartialReflect>> {
    if let Some(default) = registry.get_type_data::<ReflectDefault>(type_id) {
        return Some(default.default().into_partial_reflect());
    }
    let info = registry.get_type_info(type_id)?;
    let empty: Box<dyn PartialReflect> = match info {
        TypeInfo::List(_) => {
            let mut list = DynamicList::default();
            list.set_represented_type(Some(info));
            Box::new(list)
        }
        TypeInfo::Map(_) => {
            let mut map = DynamicMap::default();
            map.set_represented_type(Some(info));
            Box::new(map)
        }
        _ => return None,
    };
    let value = registry
        .get_type_data::<ReflectFromReflect>(type_id)?
        .from_reflect(empty.as_ref())?;
    Some(value.into_partial_reflect())
}

/// The value of `current`'s enum type as its variant `name`: its fields carried over from
/// `current` where it has one of the same name (or, in a tuple variant, place) and type, the rest
/// their types' defaults. A real value of the type, built through `registry`.
pub(crate) fn variant_value(
    registry: &TypeRegistry,
    current: &dyn Enum,
    name: &str,
) -> Option<Box<dyn PartialReflect>> {
    let info = current.get_represented_type_info()?;
    let variant = info.as_enum().ok()?.variant(name)?;
    let field = |old: Option<&dyn PartialReflect>, type_id| -> Option<Box<dyn PartialReflect>> {
        let same_type = |old: &&dyn PartialReflect| {
            old.get_represented_type_info()
                .is_some_and(|info| info.type_id() == type_id)
        };
        match old.filter(same_type) {
            Some(old) => Some(old.reflect_clone().ok()?.into_partial_reflect()),
            None => Some(
                registry
                    .get_type_data::<ReflectDefault>(type_id)?
                    .default()
                    .into_partial_reflect(),
            ),
        }
    };
    let dynamic = match variant {
        VariantInfo::Unit(_) => DynamicVariant::Unit,
        VariantInfo::Struct(variant) => {
            let mut fields = DynamicStruct::default();
            for info in variant.iter() {
                let old = current.field(info.name());
                fields.insert_boxed(info.name(), field(old, info.type_id())?);
            }
            DynamicVariant::Struct(fields)
        }
        VariantInfo::Tuple(variant) => {
            let mut fields = DynamicTuple::default();
            for (index, info) in variant.iter().enumerate() {
                let old = (current.variant_type() == VariantType::Tuple)
                    .then(|| current.field_at(index))
                    .flatten();
                fields.insert_boxed(field(old, info.type_id())?);
            }
            DynamicVariant::Tuple(fields)
        }
    };
    let value = registry
        .get(info.type_id())?
        .data::<ReflectFromReflect>()?
        .from_reflect(&DynamicEnum::new(name, dynamic))?;
    Some(value.into_partial_reflect())
}

/// A select, named `select`, of the variants `names`, showing the one at `index`, each option
/// named after its variant so plans can pick one. Returns the index of the variant picked.
fn variant_select(
    ui: &mut Imm<CapsPanel>,
    names: &'static [&'static str],
    index: usize,
) -> Option<usize> {
    let mut select = ui
        .ch_id("select")
        .on_spawn_insert(move || PickedVariant {
            picked: None,
            shown: index,
        })
        .on_spawn_observe(pick_variant)
        .on_spawn_apply_scene(move || {
            let rows: Vec<Box<dyn SceneList>> = names
                .iter()
                .enumerate()
                .map(|(option, &name)| -> Box<dyn SceneList> {
                    if option == index {
                        bsn! { @FeathersListRow Selected OptionIndex(option) Name(name) Children [ @option_caption(name) ] }.into()
                    } else {
                        bsn! { @FeathersListRow OptionIndex(option) Name(name) Children [ @option_caption(name) ] }.into()
                    }
                })
                .collect();
            let rows: Box<dyn SceneList> = Box::new(rows);
            bsn! { @FeathersSelect { @options: {rows} } #select Node { flex_grow: 1.0, min_width: px(0) } }
        });
    let Ok(Some(mut state)) = select.cap_get_component_mut::<PickedVariant>() else {
        return None;
    };
    let picked = state.picked.take();
    if picked.is_none() && state.shown != index {
        // Changed elsewhere, by undo: select the matching option.
        state.shown = index;
        let entity = select.entity();
        select
            .commands()
            .queue(move |world: &mut World| show_variant(world, entity, index));
    }
    picked
}

/// Records the variant picked in an enum's select, for the panel to take on its next pass.
fn pick_variant(
    change: On<ValueChange<Entity>>,
    options: Query<&OptionIndex>,
    mut selects: Query<&mut PickedVariant>,
) {
    let (Ok(option), Ok(mut state)) = (
        options.get(change.value),
        selects.get_mut(change.event_target()),
    ) else {
        return;
    };
    state.picked = Some(option.0);
    state.shown = option.0;
}

/// Selects the option for variant `index` in the enum select `select`.
fn show_variant(world: &mut World, select: Entity, index: usize) {
    let mut options = world.query::<(Entity, &OptionIndex)>();
    let mut parents = world.query::<&ChildOf>();
    let row = options.iter(world).find_map(|(row, option)| {
        let mut ancestor = row;
        while let Ok(parent) = parents.get(world, ancestor) {
            ancestor = parent.parent();
            if ancestor == select {
                return (option.0 == index).then_some(row);
            }
        }
        None
    });
    if let Some(row) = row {
        world.trigger(SetSelected {
            entity: select,
            row,
        });
    }
}

/// The value of the `Option` type `option`: `Some` holding its value type's default if `some`,
/// else `None`. A real value of the type, built through `registry`, not a dynamic stand-in.
pub(crate) fn option_value(
    registry: &TypeRegistry,
    option: &TypeInfo,
    some: bool,
) -> Option<Box<dyn PartialReflect>> {
    let registration = registry.get(option.type_id())?;
    if !some {
        let none = registration.data::<ReflectDefault>()?.default();
        return Some(none.into_partial_reflect());
    }
    let VariantInfo::Tuple(variant) = option.as_enum().ok()?.variant("Some")? else {
        return None;
    };
    let inner = registry
        .get_type_data::<ReflectDefault>(variant.field_at(0)?.type_id())?
        .default();
    let mut fields = DynamicTuple::default();
    fields.insert_boxed(inner.into_partial_reflect());
    let dynamic = DynamicEnum::new("Some", DynamicVariant::Tuple(fields));
    let value = registration
        .data::<ReflectFromReflect>()?
        .from_reflect(&dynamic)?;
    Some(value.into_partial_reflect())
}

/// Whether `value` is an `Option`.
fn is_option(value: &dyn PartialReflect) -> bool {
    value
        .get_represented_type_info()
        .is_some_and(|info| info.type_path_table().module_path() == Some("core::option"))
}

/// The one field of `value`, if it is a tuple struct with one field.
fn newtype_field(value: &dyn PartialReflect) -> Option<&dyn PartialReflect> {
    match value.reflect_ref() {
        ReflectRef::TupleStruct(tuple) if tuple.field_len() == 1 => tuple.field(0),
        _ => None,
    }
}

/// A caption with a text input, named `input`, showing `value` (`text_field`). Returns the text
/// the input commits. With `remove`, a × ends the row. A `multiline` row is as tall as its box,
/// its caption and × level with the box's first line.
fn text_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    value: &str,
    multiline: bool,
    remove: Option<&mut bool>,
) -> Option<String> {
    let mut committed = None;
    let row = if multiline {
        row.on_spawn_insert(move || {
            let (name, node) = head.node();
            let node = Node {
                align_items: AlignItems::FlexStart,
                ..node
            };
            (name, node)
        })
    } else {
        row.on_spawn_insert(move || head.node())
    };
    row.add(|ui| {
        if multiline {
            // As tall as a single-line input, so the caption centres on the box's first line.
            ui.ch()
                .on_spawn_insert(|| Node {
                    height: px(TEXT_LINE_ROW),
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..default()
                })
                .add(|ui| head.caption_cell(ui));
        } else {
            head.caption_cell(ui);
        }
        committed = text_field(ui, "input", value, multiline, false);
        remove_button(ui, remove);
    });
    committed
}

/// The colour of a value in error, as a path naming no file. Feathers has no token for an error;
/// the x axis's red serves.
const ERROR_TEXT: ThemeToken = tokens::TEXT_INPUT_X_AXIS;

/// The height of a single-line text input, feathers' row height.
const TEXT_LINE_ROW: f32 = 24.0;

/// The lines a multi-line text box shows.
const TEXT_BOX_LINES: f32 = 3.0;

/// A text input named `name`, showing `value`, sharing its line's spare width with any other
/// input there. Returns the text the input commits, on Enter or on losing focus
/// (`text_commit`), if it differs from `value`. The input shows a value changed elsewhere, by
/// undo, only while it is neither focused nor holding an edit not yet committed
/// ([`TextEdited`]), and `value` again after a commit the panel did not
/// make. A `multiline` input is a box [`TEXT_BOX_LINES`] tall that wraps, Enter breaking a line,
/// so it commits only on losing focus. An `error` input's text is in [`ERROR_TEXT`].
fn text_field(
    ui: &mut Imm<CapsPanel>,
    name: &'static str,
    value: &str,
    multiline: bool,
    error: bool,
) -> Option<String> {
    let mut committed = None;
    let container = if multiline {
        // Padded above and below as the single-line input's text is centred in its row.
        ui.ch().on_spawn_apply_scene(|| {
            bsn! {
                @FeathersTextInputContainer
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    height: Val::Auto,
                    padding: {UiRect::axes(px(3), px(4))},
                }
            }
        })
    } else {
        ui.ch().on_spawn_apply_scene(|| {
            bsn! {
                @FeathersTextInputContainer
                Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0) }
            }
        })
    };
    let color = if error {
        ERROR_TEXT
    } else {
        tokens::TEXT_INPUT_TEXT
    };
    let container =
        container.on_hash_change_insert("error", &error, || InheritableThemeTextColor(color));
    container.add(|ui| {
        let input = ui.ch();
        let input = if multiline {
            input.on_spawn_apply_scene(move || {
                bsn! {
                    @FeathersTextInput Name({name})
                    EditableText {
                        allow_newlines: true,
                        visible_lines: {Some(TEXT_BOX_LINES)},
                    }
                    TextLayout { linebreak: LineBreak::WordBoundary }
                }
            })
        } else {
            input.on_spawn_apply_scene(move || bsn! { @FeathersTextInput Name({name}) })
        };
        let mut input = input.on_spawn_apply_commands(|commands| {
            commands
                .insert(CommittedText::default())
                .observe(keep_committed_text);
        });
        if let Ok(Some(mut text)) = input.cap_get_component_mut::<CommittedText>() {
            committed = text.0.take();
        }
        let focused = input
            .cap_get_resource::<InputFocus>()
            .ok()
            .and_then(|focus| focus.get())
            == Some(input.entity());
        // Focus moves a frame stage before the edit is committed (`text_commit`).
        let editing = input.cap_entity_contains::<TextEdited>();
        // A text just committed shows until the edit it asks for is made.
        if !focused && !editing && committed.is_none() {
            input.input_set(value);
        }
    });
    committed.filter(|text| text != value)
}

/// Whether `value` is a map whose keys are strings: the maps the panel edits.
fn string_keyed(value: &dyn PartialReflect) -> bool {
    matches!(value.get_represented_type_info(), Some(TypeInfo::Map(info)) if info.key_ty().is::<String>())
}

/// Whether `value`'s type gives the keys it may hold
/// ([`PropertyMapKeys`](panoply_exemplar::annotations::PropertyMapKeys)), so it is a row per key
/// rather than a row per entry.
fn has_map_keys(registry: &TypeRegistry, value: &dyn PartialReflect) -> bool {
    value.get_represented_type_info().is_some_and(|info| {
        registry
            .get_type_data::<ReflectPropertyMapKeys>(info.type_id())
            .is_some()
    })
}

/// The keys of `map`'s entries, a map with string keys, that are not among `keys`, in order.
fn unused_keys<'a>(map: &'a dyn Map, keys: &[String]) -> Vec<&'a str> {
    let mut unused: Vec<&str> = map
        .iter()
        .filter_map(|(key, _)| key.try_downcast_ref::<String>())
        .filter(|key| !keys.contains(key))
        .map(String::as_str)
        .collect();
    unused.sort_unstable();
    unused
}

/// The checkbox of a map key, captioned and named with it.
fn key_checkbox(key: String) -> impl Scene {
    bsn! {
        @FeathersCheckbox { @caption: bsn! { Text({key.clone()}) ThemedText } }
        Name({key.clone()})
    }
}

/// A button showing "not set", named `unset`, filling the line, in place of a key's value.
fn unset_button() -> impl Scene {
    bsn! {
        @FeathersButton {
            @caption: bsn! { Text("not set") ThemedText ThemeTextColor(tokens::TEXT_DIM) },
            @variant: {ButtonVariant::Plain},
        }
        Name("unset")
        Node { flex_grow: 1.0, min_width: px(0), justify_content: JustifyContent::Start }
    }
}

/// The width of a map entry's value column, for a value whose widget is narrow.
const VALUE_WIDTH: f32 = 72.0;

/// How a map entry lays out its value beside its key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryLayout {
    /// A narrow widget (a checkbox, a number, a swatch), in a column of fixed width.
    Narrow,
    /// A wide widget (a text, a vector, a select, a picker's button), sharing the line evenly
    /// with the key.
    Wide,
    /// Rows: a list, a struct, a map or an enum with fields, under a heading holding the key.
    Rows,
}

impl EntryLayout {
    /// The node holding the value's row, ending in the entry's × column.
    fn value_node(self) -> Node {
        let width = match self {
            EntryLayout::Narrow => Node {
                width: px(VALUE_WIDTH + 4.0 + REMOVE_WIDTH),
                flex_shrink: 0.0,
                ..default()
            },
            EntryLayout::Wide | EntryLayout::Rows => Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                ..default()
            },
        };
        Node {
            flex_direction: FlexDirection::Column,
            ..width
        }
    }
}

/// How a map entry lays out `value`, from its type alone, so an entry keeps its layout as its
/// value changes.
fn entry_layout(value: &dyn PartialReflect) -> EntryLayout {
    if model_field(value).is_some() || value.try_downcast_ref::<ExemplarRef>().is_some() {
        return EntryLayout::Wide;
    }
    let (value, _) = through_newtypes(value, ParsedPath::empty());
    let narrow = value.try_downcast_ref::<bool>().is_some()
        || value.try_downcast_ref::<f32>().is_some()
        || value.try_downcast_ref::<f64>().is_some()
        || value.try_downcast_ref::<i32>().is_some()
        || value.try_downcast_ref::<i64>().is_some()
        || unsigned(value).is_some()
        || value.try_downcast_ref::<HexColor>().is_some();
    if narrow {
        return EntryLayout::Narrow;
    }
    if value.try_downcast_ref::<Vec3>().is_some() {
        return EntryLayout::Wide;
    }
    match value.get_represented_type_info() {
        Some(TypeInfo::List(_) | TypeInfo::Struct(_) | TypeInfo::Map(_)) => EntryLayout::Rows,
        Some(TypeInfo::Enum(info))
            if info
                .iter()
                .any(|variant| !matches!(variant, VariantInfo::Unit(_))) =>
        {
            EntryLayout::Rows
        }
        _ => EntryLayout::Wide,
    }
}

/// A caption with a button, named `pick`, whose text, named `model`, is the model `value` names
/// without its folders. The button opens a picker of `kind`'s models (`model_picker`). Returns
/// the model chosen in it. With `remove`, a × ends the row.
fn model_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    kind: ModelKind,
    value: &str,
    remove: Option<&mut bool>,
) -> Option<String> {
    let mut chosen = None;
    let shown = value
        .rsplit_once('/')
        .map_or(value, |(_, file)| file)
        .to_string();
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        let mut button = ui.ch_id("pick").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersButton
                #pick
                ChosenModel
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    justify_content: JustifyContent::Start,
                    overflow: Overflow::clip_x(),
                }
            }
        });
        if let Ok(Some(mut model)) = button.cap_get_component_mut::<ChosenModel>() {
            chosen = model.0.take();
        }
        if button.activated() {
            let (entity, current) = (button.entity(), value.to_string());
            button
                .commands()
                .run_system_cached_with(open_model_picker, (entity, kind, current));
        }
        button.add(|ui| {
            ui.ch()
                .on_spawn_apply_scene(|| button_text("model"))
                .on_hash_change_text_fn(&shown, || shown.clone());
        });
        remove_button(ui, remove);
    });
    chosen.filter(|model| model != value)
}

/// A caption with a button, named `pick`, whose text, named `name`, is the dialogue set `value`
/// names, by its file and label, or "none", in [`ERROR_TEXT`] while it names no set. The button
/// opens a picker of the sets (`open_dialogue_set_picker`). Returns the path of the set chosen in
/// it. With `remove`, a × ends the row.
fn dialogue_set_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    value: &str,
    remove: Option<&mut bool>,
) -> Option<String> {
    let mut chosen = None;
    let shown = set_caption(value);
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        let mut button = ui.ch_id("pick").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersButton
                #pick
                ChosenModel
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    justify_content: JustifyContent::Start,
                    overflow: Overflow::clip_x(),
                }
            }
        });
        if let Ok(Some(mut set)) = button.cap_get_component_mut::<ChosenModel>() {
            chosen = set.0.take();
        }
        if button.activated() {
            let (entity, current) = (button.entity(), value.to_string());
            button
                .commands()
                .run_system_cached_with(open_dialogue_set_picker, (entity, current));
        }
        let missing = button
            .cap_get_resource::<DialogueSets>()
            .is_ok_and(|sets| sets.is_missing(value));
        button.add(|ui| {
            // Two texts, so that one not in error keeps the color it inherits from the button.
            let text = if missing {
                ui.ch_id("missing").on_spawn_apply_scene(
                    || bsn! { @button_text("name") ThemeTextColor(ERROR_TEXT) },
                )
            } else {
                ui.ch_id("found")
                    .on_spawn_apply_scene(|| button_text("name"))
            };
            text.on_hash_change_text_fn(&shown, || shown.clone());
        });
        remove_button(ui, remove);
    });
    chosen.filter(|set| set != value)
}

/// On an asset file's row: the path it last checked, and whether a file is there, so the disk is
/// read only as the path changes.
#[derive(Component, Default)]
pub(crate) struct FileFound {
    path: String,
    found: bool,
}

/// A caption, a text input, named `input`, showing the path `value`, in [`ERROR_TEXT`] while it
/// names no file, and a button, named `pick`, opening a picker of the files of `kind`
/// (`open_file_picker`), then a ×, which [`file_edit`] says what it does. Returns the path typed,
/// chosen or cleared. An empty path names no file, and is no error. With `remove`, the row sets it
/// to remove its value; without, the × shows only while there is a path to clear.
fn asset_file_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    kind: ReflectAssetFile,
    value: &str,
    remove: Option<&mut bool>,
) -> Option<String> {
    let mut chosen = None;
    let optional = remove.is_some();
    let mut crossed = false;
    let mut row = row.on_spawn_insert(move || (head.node(), FileFound::default()));
    let mut missing = false;
    if let Ok(Some(mut found)) = row.cap_get_component_mut::<FileFound>() {
        if found.path != value {
            // A labeled asset's file is the path before its `#`.
            let file = value.split_once('#').map_or(value, |(file, _)| file);
            found.found = asset_file(Path::new(file)).is_file();
            found.path = value.to_string();
        }
        missing = !value.is_empty() && !found.found;
    }
    row.add(|ui| {
        head.caption_cell(ui);
        chosen = text_field(ui, "input", value, false, missing);
        let mut button = ui.ch_id("pick").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersToolButton { @variant: {ButtonVariant::Plain} }
                #pick
                ChosenModel
            }
        });
        if let Ok(Some(mut model)) = button.cap_get_component_mut::<ChosenModel>() {
            if let Some(model) = model.0.take() {
                chosen = Some(model);
            }
        }
        if button.activated() {
            let (entity, current) = (button.entity(), value.to_string());
            button
                .commands()
                .run_system_cached_with(open_file_picker, (entity, kind, current));
        }
        button.add(|ui| {
            ui.ch_id("icon").on_spawn_apply_scene(|| {
                bsn! {
                    @image_icon(FOLDER_ICON) Node { height: px(14) }
                    TextColor ThemeTextColor(tokens::TEXT_DIM)
                }
            });
        });
        let shown = optional || !value.is_empty();
        remove_button(ui, shown.then_some(&mut crossed));
    });
    match file_edit(chosen, crossed, optional) {
        Some(FileEdit::Set(file)) => (file != value).then_some(file),
        Some(FileEdit::Remove) => {
            if let Some(remove) = remove {
                *remove = true;
            }
            None
        }
        None => None,
    }
}

/// What an asset file row does to its field.
#[derive(Debug, PartialEq)]
enum FileEdit {
    /// Sets its path.
    Set(String),
    /// Removes the row's value: an optional file's, or a list's or map's entry.
    Remove,
}

/// What an asset file row does, given the path `chosen` in its input or picker, and whether its ×
/// was `crossed`. Where the row removes (an `optional` file), the × and an emptied input remove it;
/// elsewhere the × empties the path.
fn file_edit(chosen: Option<String>, crossed: bool, optional: bool) -> Option<FileEdit> {
    match (crossed, optional) {
        (true, true) => Some(FileEdit::Remove),
        (true, false) => Some(FileEdit::Set(String::new())),
        (false, true) if chosen.as_deref() == Some("") => Some(FileEdit::Remove),
        (false, _) => chosen.map(FileEdit::Set),
    }
}

/// The icon of an asset file row's button.
const FOLDER_ICON: &str = "editor/icons/lucide/folder-open.png";

/// A caption with a button, named `pick`, whose text, named `name`, is the label of the catalog
/// entry `value` names, or "none". The button opens a chooser, titled `title`, of the entries of
/// `kind` (`open_entry_chooser`). Returns the path of the entry chosen in it. With `remove`, a ×
/// ends the row.
fn entry_ref_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    title: &str,
    kind: ReflectEntryRef,
    value: &str,
    remove: Option<&mut bool>,
) -> Option<String> {
    let mut chosen = None;
    let shown = match value.rsplit_once('#') {
        Some((_, label)) => label,
        None if value.is_empty() => "none",
        None => value,
    }
    .to_string();
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        let mut button = ui.ch_id("pick").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersButton
                #pick
                ChosenEntry
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    justify_content: JustifyContent::Start,
                    overflow: Overflow::clip_x(),
                }
            }
        });
        if let Ok(Some(mut entry)) = button.cap_get_component_mut::<ChosenEntry>() {
            chosen = entry.0.take();
        }
        if button.activated() {
            let (entity, title) = (button.entity(), title.to_string());
            button
                .commands()
                .run_system_cached_with(open_entry_chooser, (entity, title, kind));
        }
        button.add(|ui| {
            ui.ch()
                .on_spawn_apply_scene(|| button_text("name"))
                .on_hash_change_text_fn(&shown, || shown.clone());
        });
        remove_button(ui, remove);
    });
    chosen.filter(|entry| entry != value)
}

/// A caption with a button, named `pick`, whose text, named `name`, is the label of the exemplar
/// `value` names, or "none". The button opens a chooser of the exemplars `root` may extend
/// (`open_extends_chooser`), which sets the field itself. With `remove`, a × ends the row.
fn exemplar_ref_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    value: &ExemplarRef,
    root: &Arc<dyn PropertyRoot>,
    remove: Option<&mut bool>,
) {
    let shown = value
        .0
        .as_deref()
        .map_or("none", |path| {
            path.rsplit_once('#').map_or(path, |(_, label)| label)
        })
        .to_string();
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        let mut button = ui.ch_id("pick").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersButton
                #pick
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    justify_content: JustifyContent::Start,
                    overflow: Overflow::clip_x(),
                }
            }
        });
        if button.activated() {
            let root = root.clone();
            button
                .commands()
                .run_system_cached_with(open_extends_chooser, root);
        }
        button.add(|ui| {
            ui.ch()
                .on_spawn_apply_scene(|| button_text("name"))
                .on_hash_change_text_fn(&shown, || shown.clone());
        });
        remove_button(ui, remove);
    });
}

/// A caption with a button, named `pick`, whose text, named `name`, lists the items `value` holds
/// with their counts, or says "none". The button opens the dialog that counts them
/// (`open_contents_dialog`), which sets the field at `path` within `root`'s value itself. With
/// `remove`, a × ends the row.
fn contents_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    value: &StartingContents,
    root: &Arc<dyn PropertyRoot>,
    path: ParsedPath,
    remove: Option<&mut bool>,
) {
    let shown = match value.0.is_empty() {
        true => "none".to_string(),
        false => value
            .0
            .iter()
            .map(|(item, count)| {
                let label = item
                    .rsplit_once('#')
                    .map_or(item.as_str(), |(_, label)| label);
                match count {
                    1 => label.to_string(),
                    count => format!("{label} ×{count}"),
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
    };
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        let mut button = ui.ch_id("pick").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersButton
                #pick
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    justify_content: JustifyContent::Start,
                    overflow: Overflow::clip_x(),
                }
            }
        });
        if button.activated() {
            let open = (root.clone(), path, value.clone());
            button
                .commands()
                .run_system_cached_with(open_contents_dialog, open);
        }
        button.add(|ui| {
            ui.ch()
                .on_spawn_apply_scene(|| button_text("name"))
                .on_hash_change_text_fn(&shown, || shown.clone());
        });
        remove_button(ui, remove);
    });
}

/// A caption with the selected instance's label, named `InstanceLabel`, or "none", dim and
/// italic, as a value that is not there; and Rename…, named `RenameInstance`, which opens the
/// dialog that sets it (`open_label_dialog`).
fn instance_label_row(row: ImmEntity<CapsPanel>, head: RowHead, value: &InstanceLabel) {
    let (shown, key, style, color) = match &value.0 {
        Some(label) => (label.clone(), "label", FontStyle::Normal, tokens::TEXT_MAIN),
        None => (
            "none".to_string(),
            "none",
            FontStyle::Italic,
            tokens::TEXT_DIM,
        ),
    };
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        ui.ch_id(key)
            .on_spawn_apply_scene(move || {
                bsn! {
                    @value_text("")
                    TextFont { style: style }
                    ThemeTextColor(color)
                    Node { min_width: px(0), overflow: Overflow::clip_x() }
                    Name("InstanceLabel")
                }
            })
            .on_hash_change_text_fn(&shown, || shown.clone());
        ui.ch().on_spawn_insert(spacer);
        let mut rename = ui.ch_id("rename").on_spawn_apply_scene(|| {
            bsn! {
                @FeathersButton { @caption: bsn! { Text("Rename…") ThemedText } }
                Name("RenameInstance")
            }
        });
        if rename.activated() {
            rename.commands().run_system_cached(open_label_dialog);
        }
        remove_button(ui, None);
    });
}

/// A caption with the button, named `ConnectPortal`, that makes the selected portal the pending one
/// or connects it to that (`connect_portal`), its text, named `name`, saying which; or, on the
/// pending portal itself, a dim note in its place. While a portal is pending, a × lets go of it.
fn portal_link_row(row: ImmEntity<CapsPanel>, head: RowHead, value: &PortalLink) {
    let shown = match value {
        PortalLink::Start => Some("Connect…".to_string()),
        PortalLink::Pending => None,
        PortalLink::To(name) => Some(format!("Connect to {name}")),
    };
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        match &shown {
            Some(shown) => {
                let mut button = ui.ch_id("connect").on_spawn_apply_scene(|| {
                    bsn! {
                        @FeathersButton
                        Name("ConnectPortal")
                        Node {
                            flex_grow: 1.0,
                            min_width: px(0),
                            justify_content: JustifyContent::Start,
                            overflow: Overflow::clip_x(),
                        }
                    }
                });
                if button.activated() {
                    button.commands().run_system_cached(connect_portal);
                }
                button.add(|ui| {
                    ui.ch()
                        .on_spawn_apply_scene(|| button_text("name"))
                        .on_hash_change_text_fn(shown, || shown.clone());
                });
            }
            None => {
                ui.ch_id("pending").on_spawn_apply_scene(|| {
                    bsn! {
                        @value_text("waiting for its other end")
                        TextFont { style: FontStyle::Italic }
                        ThemeTextColor(tokens::TEXT_DIM)
                        Node { min_width: px(0), overflow: Overflow::clip_x() }
                        Name("PendingPortal")
                    }
                });
                ui.ch_id("spacer").on_spawn_insert(spacer);
            }
        }
        let mut cancel = false;
        let pending = *value != PortalLink::Start;
        remove_button(ui, pending.then_some(&mut cancel));
        if cancel {
            ui.commands_mut().run_system_cached(cancel_pending);
        }
    });
}

/// The text of a picker's button, named `name`: a value's, since it is a value rather than an
/// action, whose one line matters here, since a model path has hyphens to break at and a second
/// line would spill out of the button, which clips only its sides.
fn button_text(name: &'static str) -> impl Scene {
    bsn! {
        @value_text("")
        Name(name)
    }
}

/// The × column that ends a row or heading: with `remove`, a dim ×, named `remove`, which sets it
/// when clicked; without, the column empty, so the widgets before it end where every other row's
/// do.
fn remove_button(ui: &mut Imm<CapsPanel>, remove: Option<&mut bool>) {
    let Some(remove) = remove else {
        ui.ch_id("no_remove").on_spawn_insert(|| Node {
            width: px(REMOVE_WIDTH),
            flex_shrink: 0.0,
            ..default()
        });
        return;
    };
    let mut button = ui.ch_id("remove").on_spawn_apply_scene(|| {
        bsn! {
            @FeathersToolButton { @variant: {ButtonVariant::Plain} }
            Name("remove")
            Node {
                padding: UiRect::ZERO,
                min_width: px(REMOVE_WIDTH),
                width: px(REMOVE_WIDTH),
                flex_shrink: 0.0,
            }
        }
    });
    *remove |= button.activated();
    button.add(|ui| {
        ui.ch_id(icons::X).on_spawn_apply_scene(|| {
            bsn! {
                @icon(icons::X) Node { width: px(12), height: px(12) }
                TextColor ThemeTextColor(tokens::TEXT_DIM)
            }
        });
    });
}

/// A plain tool button named `name` showing the icon `image`, `height` high, tinted `color`.
/// Returns whether it was clicked.
// TODO: a dim button variant upstream, which would also brighten on hover.
pub(crate) fn icon_button(
    ui: &mut Imm<CapsPanel>,
    name: &'static str,
    image: &'static str,
    height: Val,
    color: ThemeToken,
) -> bool {
    let mut button = ui.ch_id(name).on_spawn_apply_scene(move || {
        bsn! {
            @FeathersToolButton { @variant: {ButtonVariant::Plain} }
            Name({name})
        }
    });
    let clicked = button.activated();
    button.add(|ui| {
        ui.ch_id(image).on_spawn_apply_scene(move || {
            // `ThemeTextColor` colors only a `TextColor` already there as it is inserted.
            bsn! { @image_icon(image) Node { height: {height} } TextColor ThemeTextColor({color}) }
        });
    });
    clicked
}

/// A feathers menu popup aligned to its button's right edge, for a menu button at a row's right
/// end.
pub(crate) fn right_aligned_popup() -> impl Scene {
    bsn! {
        @FeathersMenuPopup
        Popover {
            positions: vec![
                PopoverPlacement {
                    side: PopoverSide::Bottom,
                    align: PopoverAlign::End,
                    gap: 2.0,
                },
                PopoverPlacement {
                    side: PopoverSide::Top,
                    align: PopoverAlign::End,
                    gap: 2.0,
                },
            ],
            window_margin: 10.0,
        }
    }
}

/// A feathers menu item showing `caption`, named `name`. Returns whether it was picked.
fn menu_item(item: ImmEntity<CapsPanel>, caption: &'static str, name: String) -> bool {
    item.on_spawn_apply_scene(move || {
        bsn! {
            @FeathersMenuItem { @caption: bsn! { Text(caption) ThemedText } }
            Name({name.clone()})
        }
    })
    .activated()
}

/// A row giving `caption` and `value` as text, for a value the panel cannot edit.
/// With `remove`, a × ends the row.
fn read_only_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    value: &dyn PartialReflect,
    remove: Option<&mut bool>,
) {
    let text = summary(value);
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        ui.ch_id(text.clone())
            .on_spawn_apply_scene(move || bsn! { @label(text.clone()) Node { flex_grow: 1.0 } });
        remove_button(ui, remove);
    });
}

/// `value` in a few words: a variant's name, a collection's length, a string or a number as
/// itself, and otherwise its type.
fn summary(value: &dyn PartialReflect) -> String {
    if let Some(text) = value.try_downcast_ref::<String>() {
        return format!("\"{text}\"");
    }
    match value.reflect_ref() {
        ReflectRef::Enum(variant) => variant.variant_name().to_string(),
        ReflectRef::List(list) => format!("{} items", list.len()),
        ReflectRef::Array(array) => format!("{} items", array.len()),
        ReflectRef::Map(map) => format!("{} items", map.len()),
        ReflectRef::Set(set) => format!("{} items", set.len()),
        ReflectRef::Opaque(_) => {
            let text = format!("{value:?}");
            // An opaque type without `Debug` prints as its type.
            match text.starts_with("Reflect(") {
                true => short_type_name(value).to_string(),
                false => text,
            }
        }
        _ => short_type_name(value).to_string(),
    }
}

/// `value` and the largest of its type, if it is an unsigned integer, which the panel edits as an
/// `i64`: feathers' number input has no unsigned values.
fn unsigned(value: &dyn PartialReflect) -> Option<(u64, u64)> {
    if let Some(&number) = value.try_downcast_ref::<u8>() {
        Some((number.into(), u8::MAX.into()))
    } else if let Some(&number) = value.try_downcast_ref::<u16>() {
        Some((number.into(), u16::MAX.into()))
    } else if let Some(&number) = value.try_downcast_ref::<u32>() {
        Some((number.into(), u32::MAX.into()))
    } else if let Some(&number) = value.try_downcast_ref::<u64>() {
        Some((number, u64::MAX))
    } else if let Some(&number) = value.try_downcast_ref::<usize>() {
        Some((number as u64, usize::MAX as u64))
    } else {
        None
    }
}

/// A number input showing `value`, limited and stepped as `look` says, named `input` so plans can
/// read its value, after the row's caption. Returns the number edited in it, if it changed.
fn number_look_row<T: NumberField>(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    look: NumberLook,
    value: T,
    remove: Option<&mut bool>,
) -> Option<T> {
    let mut edited = value;
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        number_input(ui.ch(), "input", None, look, &mut edited);
        remove_button(ui, remove);
    });
    (edited != value).then_some(edited)
}

/// How a number input limits and steps its number, read from a field's annotations.
#[derive(Clone)]
struct NumberLook {
    range: Option<NumericRange>,
    /// The annotated range, which the input shows as a slider and a drag spans. Not a range its
    /// type alone gives, which would be too wide to drag across.
    slider: Option<NumericRange>,
    step: Option<f64>,
    precision: Option<i32>,
}

impl NumberLook {
    fn from_attributes<T: NumberField>(attrs: &CustomAttributes) -> Self {
        let range = attrs.get::<ValueRange>().map(|range| T::range(&range.0));
        Self {
            slider: range.clone(),
            range,
            step: attrs.get::<Step>().map(|step| step.0),
            precision: attrs.get::<Precision>().map(|precision| precision.0),
        }
    }
}

/// What a row is named and shows at its left: its field's name, its caption, and the width of
/// the caption column at its depth. A map entry's value has no caption: its key is beside it.
#[derive(Clone, Copy)]
struct RowHead {
    name: &'static str,
    caption: Option<&'static str>,
    width: f32,
}

impl RowHead {
    /// The row's node, named after its field, laying out caption, widget and × column in a line.
    fn node(self) -> (Name, Node) {
        (Name::new(self.name), widget_line())
    }

    /// The caption in its column, clipped rather than wrapped when it is too long; nothing for a
    /// row without one.
    fn caption_cell(self, ui: &mut Imm<CapsPanel>) {
        if let Some(caption) = self.caption {
            caption_cell(ui, caption.to_string(), self.width);
        }
    }
}

/// `caption` in a column `width` wide, clipped rather than wrapped when it is too long.
pub(crate) fn caption_cell(ui: &mut Imm<CapsPanel>, caption: String, width: f32) {
    ui.ch().on_spawn_apply_scene(move || {
        bsn! {
            Node {
                width: px(width),
                flex_shrink: 0.0,
                overflow: Overflow::clip_x(),
            }
            Children [
                @label(caption.clone())
                TextLayout { linebreak: LineBreak::NoWrap }
            ]
        }
    });
}

/// The caption column's width `depth` headings deep: narrower by each level's indent, so the
/// widgets after it line up at every depth.
fn caption_width(depth: usize) -> f32 {
    (CAPTION_WIDTH - depth as f32 * INDENT).max(INDENT)
}

/// Takes a line's spare width, so the widgets after it sit at its right end.
fn spacer() -> Node {
    Node {
        flex_grow: 1.0,
        ..default()
    }
}

/// Rows stacked, spaced as a pane's rows are.
fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        ..default()
    }
}

/// The left of a header or heading: its chevron, caption and summary, taking the spare width and
/// clipping a long summary.
fn heading_start() -> Node {
    Node {
        flex_grow: 1.0,
        min_width: px(0),
        overflow: Overflow::clip_x(),
        ..widget_line()
    }
}

/// A heading's caption, in the main text color.
fn heading_caption(ui: &mut Imm<CapsPanel>, caption: &'static str) {
    ui.ch()
        .on_spawn_apply_scene(move || heading_text(caption, tokens::TEXT_MAIN));
}

/// A heading's text, bold, in `color`.
fn heading_text(caption: &'static str, color: ThemeToken) -> impl Scene {
    bsn! {
        @label(caption)
        TextFont { font_size: size::SMALL_FONT, weight: FontWeight::BOLD }
        ThemeTextColor({color})
    }
}

/// A nested struct's heading and rows, spaced as the subpane's own rows are.
fn heading_node() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        ..default()
    }
}

/// A nested value's rows, set in a little from its heading behind a dim stripe, which shows how
/// deep they are. The step is small and the same at every depth, so nesting leaves the values
/// most of the panel's width.
fn indented_node() -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            border: UiRect::left(px(4)),
            padding: UiRect::left(px(4)),
        }
        ThemeBorderColor(tokens::SUBPANE_HEADER_BORDER)
    }
}

/// Widgets laid out left to right.
fn widget_line() -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        // As wide as the gap between rows.
        column_gap: px(4),
        ..default()
    }
}

/// A caption at the left end of a row and a widget at the right.
fn caption_line() -> Node {
    Node {
        justify_content: JustifyContent::SpaceBetween,
        ..widget_line()
    }
}

/// A number input named `name`, taking its line's spare width. With `axis`, it is labeled at its
/// left beside a sigil strip in the token's color, as X, Y and Z are.
fn number_input<T: NumberField>(
    input: ImmEntity<CapsPanel>,
    name: &'static str,
    axis: Option<(&'static str, ThemeToken)>,
    look: NumberLook,
    value: &mut T,
) {
    let (label, sigil) = match axis {
        Some((text, sigil)) => (Some(text), sigil),
        None => (None, tokens::TEXT_INPUT_LABEL_BG),
    };
    let initial = value.to_number_input_value();
    // The input writes its text from the components present when its text field spawns, so the
    // value, limits and step go in before the scene. Binding on the same frame would write the
    // text a second time while the first write is still queued, and both would show ("11" for
    // 1); so the binding starts the frame after.
    let input = input
        .on_spawn_apply_commands(move |commands| {
            commands.insert((Name::new(name), initial));
            if let Some(range) = look.range {
                commands.insert(HardLimit(range));
            }
            if let Some(range) = look.slider {
                commands.insert(SoftLimit(range));
            }
            // Snapped to the step, so values nudged by dragging line up with each other.
            if let Some(step) = look.step {
                commands.insert((NumberInputStep(step), NumberInputSnapToStep));
            }
            if let Some(precision) = look.precision {
                commands.insert(NumberInputPrecision(precision));
            }
        })
        .on_spawn_apply_scene(move || {
            bsn! {
                @FeathersNumberInput {
                    @label_text: {label},
                    @sigil_color: {sigil},
                }
                Node { flex_grow: 1.0, min_width: px(0) }
            }
        });
    if !input.will_be_spawned() {
        input.number_input(value);
    }
}

/// A caption with a feathers color input, a swatch that opens a picker, at the row's right end.
/// The input is named `input`.
fn color_row(
    row: ImmEntity<CapsPanel>,
    head: RowHead,
    color: &mut Color,
    remove: Option<&mut bool>,
) {
    row.on_spawn_insert(move || head.node()).add(|ui| {
        head.caption_cell(ui);
        color_input(ui, color);
        ui.ch().on_spawn_insert(spacer);
        remove_button(ui, remove);
    });
}

/// A feathers color input named `input`, showing `color`, and setting it to the color picked.
fn color_input(ui: &mut Imm<CapsPanel>, color: &mut Color) {
    let initial = *color;
    let mut input = ui
        .ch()
        .on_spawn_apply_scene(|| bsn! { #input @FeathersColorInput })
        .on_spawn_insert(move || (ColorInputValue(initial), NewValueChange::<Color>::default()));
    if input.will_be_spawned() {
        return;
    }
    if let Ok(Some(mut picked)) = input.cap_get_component_mut::<NewValueChange<Color>>() {
        if let Some(value) = NewValueChange::take(&mut picked) {
            *color = value;
        }
    }
    // Shows a color changed elsewhere, or just picked: the input does not update itself.
    let shown = input
        .cap_get_component::<ColorInputValue>()
        .ok()
        .flatten()
        .map(|value| value.0);
    if shown != Some(*color) {
        input.entity_commands().insert(ColorInputValue(*color));
    }
}

#[cfg(test)]
mod tests {
    use std::{any::TypeId, collections::BTreeMap};

    use bevy::{math::Vec3, reflect::TypeRegistry};

    use super::{
        caption_width, file_edit, new_value, unused_keys, FileEdit, CAPTION_WIDTH, INDENT,
    };

    #[test]
    fn entries_of_keys_that_are_no_slot_are_unused() {
        let colors: BTreeMap<String, f32> = ["Tunic", "Hair", "Boots"]
            .map(|key| (key.to_string(), 1.0))
            .into();
        let slots = ["Face", "Hair"].map(String::from);
        assert_eq!(unused_keys(&colors, &slots), ["Boots", "Tunic"]);
        // With no slots, as when the skin has none, every entry is.
        assert_eq!(unused_keys(&colors, &[]), ["Boots", "Hair", "Tunic"]);
        let all = ["Boots", "Hair", "Tunic"].map(String::from);
        assert!(unused_keys(&colors, &all).is_empty());
    }

    #[test]
    fn a_list_or_map_with_no_default_is_new_and_empty() {
        let mut registry = TypeRegistry::default();
        registry.register::<Vec<Vec3>>();
        registry.register::<BTreeMap<String, f32>>();
        let list = new_value(&registry, TypeId::of::<Vec<Vec3>>()).expect("a new list");
        assert_eq!(list.try_downcast_ref::<Vec<Vec3>>(), Some(&Vec::new()));
        let map = new_value(&registry, TypeId::of::<BTreeMap<String, f32>>()).expect("a new map");
        assert_eq!(
            map.try_downcast_ref::<BTreeMap<String, f32>>(),
            Some(&BTreeMap::new())
        );
    }

    #[test]
    fn an_asset_files_cross_clears_it_and_removes_an_optional_one() {
        let set = |path: &str| Some(FileEdit::Set(path.into()));
        let coins = || Some("icons/items/coins.png".to_string());
        // The × empties a field's path, and removes an optional field's value.
        assert_eq!(file_edit(None, true, false), set(""));
        assert_eq!(file_edit(None, true, true), Some(FileEdit::Remove));
        // An emptied input removes an optional field's value, and empties any other's path.
        assert_eq!(
            file_edit(Some(String::new()), false, true),
            Some(FileEdit::Remove)
        );
        assert_eq!(file_edit(Some(String::new()), false, false), set(""));
        // A path typed or chosen is set either way, and nothing done is nothing.
        assert_eq!(
            file_edit(coins(), false, true),
            set("icons/items/coins.png")
        );
        assert_eq!(
            file_edit(coins(), false, false),
            set("icons/items/coins.png")
        );
        assert_eq!(file_edit(None, false, true), None);
    }

    #[test]
    fn a_nested_caption_column_ends_where_the_top_level_one_does() {
        for depth in 0..4 {
            assert_eq!(caption_width(depth) + depth as f32 * INDENT, CAPTION_WIDTH);
        }
    }
}
