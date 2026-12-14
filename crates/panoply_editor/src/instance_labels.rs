//! The Show menu's Instance labels: in scenery mode, each labelled scenery instance of the
//! selected precinct shows its label above it, as faery's Show Instance IDs did
//! (`SceneryInstanceIdsOverlay.tsx`). Each label is a UI node kept over its instance by
//! `panoply_core`'s [`WorldAnchor`], behind the editor's panel.

use std::sync::Arc;

use bevy::{platform::collections::HashMap, prelude::*};
use panoply_core::WorldAnchor;
use panoply_scenery::scenery_element::SceneryElement;

use crate::{
    debug_views::DebugViews, instance_selection::ScenerySelection, mode_selector::EditorMode,
};

/// How far above an instance's origin its label's bottom sits, in meters, as in faery.
const LABEL_HEIGHT: f32 = 0.3;

const LABEL_FONT_SIZE: f32 = 13.;

/// Faery's label color.
const LABEL_COLOR: Color = Color::srgb(1.0, 0.93, 0.53);

/// Under the editor's shell, so its panel covers a label that strays under it.
const LABEL_Z: i32 = -1;

/// A label shown over a scenery instance, holding its text; named `ShownLabel:` and the text.
#[derive(Component)]
struct ShownLabel(Arc<str>);

pub(crate) struct InstanceLabelsPlugin;

impl Plugin for InstanceLabelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            show_instance_labels.run_if(in_state(EditorMode::Scenery)),
        );
    }
}

/// Keeps a label over each labelled instance of the selected precinct while the Show menu asks,
/// and despawns those of instances that left it or lost their label. A relabelled instance's
/// label is replaced. A label goes with its instance (`WorldAnchor`), and with scenery mode.
fn show_instance_labels(
    views: Res<DebugViews>,
    selection: Res<ScenerySelection>,
    precincts: Query<&Children>,
    elements: Query<&SceneryElement>,
    shown: Query<(Entity, &WorldAnchor, &ShownLabel)>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
) {
    let mut wanted: HashMap<Entity, &Arc<str>> = selection
        .precinct
        .filter(|_| views.instance_labels)
        .and_then(|precinct| precincts.get(precinct).ok())
        .into_iter()
        .flatten()
        .filter_map(|&child| {
            let label = elements.get(child).ok()?.label.as_ref()?;
            Some((child, label))
        })
        .collect();
    for (entity, anchor, ShownLabel(text)) in &shown {
        if wanted
            .get(&anchor.target)
            .is_some_and(|label| *label == text)
        {
            wanted.remove(&anchor.target);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (target, text) in wanted {
        commands.spawn((
            Name::new(format!("ShownLabel:{text}")),
            ShownLabel(text.clone()),
            WorldAnchor::over(target, LABEL_HEIGHT),
            view_label(text, LABEL_COLOR, &asset_server),
        ));
    }
}

/// A label in the view, of scenery mode: `text` in `color` on a dark tag, under the editor's panel.
pub(crate) fn view_label(text: &str, color: Color, asset_server: &AssetServer) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font: FontSource::Handle(asset_server.load("fonts/Rubik/Rubik-VariableFont_wght.ttf")),
            font_size: FontSize::Px(LABEL_FONT_SIZE),
            ..default()
        },
        TextColor(color),
        BackgroundColor(Color::BLACK.with_alpha(0.5)),
        Node {
            padding: UiRect::axes(Val::Px(4.), Val::Px(1.)),
            border_radius: BorderRadius::all(Val::Px(3.)),
            ..default()
        },
        GlobalZIndex(LABEL_Z),
        DespawnOnExit(EditorMode::Scenery),
    )
}
