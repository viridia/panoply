//! Scenery mode's terrain effect tool, after faery's `PlaceTerrainFxTool`: a press and drag covers a
//! rect of whole meters on the current tier's level, and the release puts the chosen effect on the
//! ground there, in place of what it had; the list's `(erase)` row takes effects off. Escape drops a
//! drag.
//!
//! The ground does not show where precincts meet, so, unlike a floor, a rect may cross from one into
//! another. Each precinct's map also repeats its neighbors' nearest cells, which the ground at its
//! edges is built from, so an edit beside an edge changes the precinct across it too.

use bevy::prelude::*;
use bevy_action_map::prelude::*;
use panoply_core::{Realm, Viewpoint};
use panoply_exemplar::EntryCatalog;
use panoply_scenery::{
    fill_terrain_effect,
    precinct::{Precinct, PrecinctKey},
    PrecinctCache, TerrainEffect, PRECINCT_SIZE,
};

use crate::{
    catalog_entries::chosen_entry,
    exemplar_list::SceneryChoices,
    mode_selector::SceneryTool,
    precinct_edit::PrecinctEdits,
    rect_tool::{spawn_rect_outlines, RectOutlines},
    scenery_pointer::{
        spawn_tier_plane, SceneryPointer, SceneryPointerSystems, SceneryTier, TierPlane,
    },
    toast::ShowToast,
    tool_readout::{clear_tool_place, ToolPlace, ToolPoint},
};

/// A drag in progress, from the cell where the press was to the one where the pointer is, each
/// named by its lowest corner in the world.
#[derive(Clone, Copy, PartialEq, Debug)]
struct EffectDrag {
    realm: Entity,
    anchor: IVec2,
    corner: IVec2,
}

impl EffectDrag {
    /// The cells covered, `max` excluded.
    fn cells(&self) -> IRect {
        IRect::from_corners(
            self.anchor.min(self.corner),
            self.anchor.max(self.corner) + 1,
        )
    }
}

/// The cell at `point`, in the world's coordinates.
fn cell_at(point: Vec3) -> IVec2 {
    point.xz().floor().as_ivec2()
}

/// The coordinates of the precincts whose maps hold any of `cells`, the cells repeated from their
/// neighbors included.
fn precincts_around(cells: IRect) -> impl Iterator<Item = IVec2> {
    let size = IVec2::splat(PRECINCT_SIZE);
    let min = (cells.min - 1).div_euclid(size);
    let max = cells.max.div_euclid(size);
    (min.y..=max.y).flat_map(move |z| (min.x..=max.x).map(move |x| IVec2::new(x, z)))
}

/// The drag in progress, if any; read by `EffectDragKeys`.
#[derive(Resource, Default)]
struct EffectDragState(Option<EffectDrag>);

/// Escape drops a drag. Above `AppControl`, whose Escape quits, and consumed, as the wall drag's
/// is.
#[derive(InputContext)]
#[context(path = "editor.terrain_effect_drag", tick = Render, priority = 500)]
pub struct EffectDragKeys;

/// Drop the drag: the ground stays as it was.
#[derive(InputAction)]
#[action(path = "editor.terrain_effect_drag.cancel", output = bool, intent = Button)]
pub struct CancelEffectDrag;

pub struct TerrainEffectToolPlugin;

impl Plugin for TerrainEffectToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EffectDragState>()
            .add_context::<EffectDragKeys>(|context| {
                context.active_if(|drag: Res<EffectDragState>| drag.0.is_some());
                context.bind::<CancelEffectDrag>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("EffectDragKeys"), EffectDragKeys));
            })
            .add_systems(
                OnEnter(SceneryTool::DrawTerrainFx),
                |mut commands: Commands| {
                    spawn_rect_outlines(&mut commands, SceneryTool::DrawTerrainFx);
                    spawn_tier_plane(&mut commands, SceneryTool::DrawTerrainFx);
                },
            )
            .add_systems(
                OnExit(SceneryTool::DrawTerrainFx),
                (
                    |mut drag: ResMut<EffectDragState>| drag.0 = None,
                    clear_tool_place,
                ),
            )
            .add_systems(
                Update,
                (update_effect_tool, show_effect_rect)
                    .chain()
                    .after(SceneryPointerSystems)
                    .run_if(in_state(SceneryTool::DrawTerrainFx)),
            );
    }
}

/// Starts, extends and drops drags, editing the precincts as one ends.
fn update_effect_tool(
    pointer: Res<SceneryPointer>,
    viewpoint: Res<Viewpoint>,
    choices: Res<SceneryChoices>,
    server: Res<AssetServer>,
    catalogs: Res<Assets<EntryCatalog<TerrainEffect>>>,
    keys: ContextActions<EffectDragKeys>,
    cache: Res<PrecinctCache>,
    precincts: Query<&Precinct>,
    realms: Query<&Realm>,
    mut plane: Single<&mut TierPlane>,
    mut state: ResMut<EffectDragState>,
    mut edits: PrecinctEdits,
    mut commands: Commands,
) {
    let TierPlane { pressed, released } = std::mem::take(&mut **plane);
    if keys.fired::<CancelEffectDrag>() {
        state.0 = None;
    }
    let chosen = || chosen_entry(SceneryTool::DrawTerrainFx, &choices, &server, &catalogs);
    if let Some(point) = pointer.point {
        let cell = cell_at(point);
        if let Some(drag) = &mut state.0 {
            drag.corner = cell;
        } else if pressed {
            if chosen().is_none() {
                commands.write_message(ShowToast("Choose a terrain effect to draw".into()));
            } else if let (Some(realm), Some(_)) = (viewpoint.realm, pointer.precinct) {
                state.0 = Some(EffectDrag {
                    realm,
                    anchor: cell,
                    corner: cell,
                });
            }
        }
    }

    let Some(done) = state.0.take_if(|_| released) else {
        return;
    };
    let (Some((name, effect)), Ok(realm)) = (chosen(), realms.get(done.realm)) else {
        return;
    };
    let cells = done.cells();
    let bounds = realm.precinct_bounds;
    let around: Option<Vec<(Entity, &Precinct)>> = precincts_around(cells)
        // The bounds' max is exclusive.
        .filter(|at| at.cmpge(bounds.min).all() && at.cmplt(bounds.max).all())
        .map(|at| {
            let entity = cache.peek(&PrecinctKey {
                realm: done.realm,
                x: at.x,
                z: at.y,
            })?;
            let precinct = precincts.get(entity).ok()?;
            // One whose file is still loading would be taken for empty. A load fails where there
            // is no file yet.
            let ready = precinct.asset.as_ref().is_none_or(|asset| {
                edits.get(precinct).is_some() || server.load_state(asset).is_failed()
            });
            ready.then_some((entity, precinct))
        })
        .collect();
    let Some(around) = around else {
        commands.write_message(ShowToast("Some of that ground is still loading".into()));
        return;
    };
    let label = match &effect {
        Some(_) => format!("Draw {name}"),
        None => "Erase terrain effects".to_string(),
    };
    edits.edit_precincts(&around, label.into(), |precinct, asset| {
        fill_terrain_effect(asset, precinct.coords, cells, effect.as_deref())
    });
}

/// Outlines the cells being dragged over, or, hovering, the one a click would cover, and says where
/// the pointer's cell is, with the size of a drag.
fn show_effect_rect(
    pointer: Res<SceneryPointer>,
    tier: Res<SceneryTier>,
    state: Res<EffectDragState>,
    mut place: ResMut<ToolPlace>,
    mut outlines: RectOutlines,
) {
    let height = tier.height();
    let dragged = state.0.map(|drag| drag.cells().as_rect());
    let hovered = pointer
        .point
        .filter(|_| state.0.is_none() && pointer.precinct.is_some())
        .map(cell_at);
    let cell = state.0.map(|drag| drag.corner).or(hovered);
    place.set_if_neq(ToolPlace(cell.map(|cell| ToolPoint {
        position: (cell.as_vec2() + 0.5).extend(height).xzy(),
        size: dragged.map(|rect| rect.size()),
    })));
    let hovered = hovered.map(|cell| IRect::from_corners(cell, cell + 1).as_rect());
    outlines.show(height, hovered, dragged, false, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_covers_both_its_ends() {
        // Dragged up and to the left, across the world's origin.
        let drag = EffectDrag {
            realm: Entity::PLACEHOLDER,
            anchor: cell_at(Vec3::new(1.5, 0., 4.2)),
            corner: cell_at(Vec3::new(-0.5, 0., 3.9)),
        };
        assert_eq!(drag.cells(), IRect::new(-1, 3, 2, 5));
    }

    #[test]
    fn an_edit_at_an_edge_reaches_the_precinct_across_it() {
        let around =
            |x: i32, z: i32| precincts_around(IRect::new(x, z, x + 1, z + 1)).collect::<Vec<_>>();
        assert_eq!(around(1, 62), [IVec2::ZERO]);
        assert_eq!(around(63, 5), [IVec2::ZERO, IVec2::X]);
        assert_eq!(around(64, 5), [IVec2::ZERO, IVec2::X]);
        assert_eq!(around(65, 5), [IVec2::X]);
        assert_eq!(
            around(0, 0),
            [IVec2::NEG_ONE, IVec2::NEG_Y, IVec2::NEG_X, IVec2::ZERO]
        );
    }
}
