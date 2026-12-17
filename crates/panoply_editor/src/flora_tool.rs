//! Terrain mode's flora tools: a press on the selected parcel, and a drag from it, draws trees,
//! shrubs or herbs into the cells the pointer passes over, or erases them. A cell holds one plant
//! or none, and the biome chooses which model stands there (`panoply_terrain`'s `flora`).
//!
//! A drag is one edit to the parcel's contour, so every parcel of that contour changes with it.
//! Escape during a drag takes it back. Where the contour has no terrain nothing grows, so there the
//! tools do nothing and show no cursor.

use bevy::{
    picking::{
        events::{PointerDragEnd, PointerMove, PointerPress, PointerRelease},
        pointer::PointerButton,
    },
    prelude::*,
};
use bevy_action_map::prelude::*;
use panoply_core::{Realm, Viewpoint};
use panoply_terrain::{FloraType, Parcel, PARCEL_SIZE, PARCEL_SIZE_F};

use crate::{
    contour_edit::ContourEdits,
    mode_selector::{EditorMode, TerrainTool},
    parcel_selection::ParcelSelection,
    undo::UndoStack,
};

/// What `tool` puts in a cell, `FloraType::None` to erase, and its edit's name; `None` if it is not
/// a flora tool.
fn flora_of(tool: TerrainTool) -> Option<(FloraType, &'static str)> {
    match tool {
        TerrainTool::DrawTrees => Some((FloraType::RandomTree, "Draw trees")),
        TerrainTool::DrawShrubs => Some((FloraType::RandomShrub, "Draw shrubs")),
        TerrainTool::DrawHerbs => Some((FloraType::RandomHerb, "Draw herbs")),
        TerrainTool::EraseFlora => Some((FloraType::None, "Erase flora")),
        _ => None,
    }
}

/// The cell holding `point`, in the world's coordinates, of the parcel at `parcel`, in the parcel's
/// coordinates; `None` if it is outside the parcel.
pub(crate) fn cell_in_parcel(parcel: IVec2, point: Vec3) -> Option<IVec2> {
    let cell = cell_of(parcel, point);
    in_parcel(cell).then_some(cell)
}

fn cell_of(parcel: IVec2, point: Vec3) -> IVec2 {
    (point.xz() - parcel.as_vec2() * PARCEL_SIZE_F)
        .floor()
        .as_ivec2()
}

fn in_parcel(cell: IVec2) -> bool {
    (0..PARCEL_SIZE).contains(&cell.x) && (0..PARCEL_SIZE).contains(&cell.y)
}

/// The cells on the line from `from` to `to`, both included, so that a quick drag, whose pointer
/// skips cells between frames, leaves no gaps.
fn cells_between(from: IVec2, to: IVec2) -> impl Iterator<Item = IVec2> {
    let steps = (to - from).abs().max_element();
    (0..=steps).map(move |i| {
        let t = i as f32 / steps.max(1) as f32;
        from.as_vec2().lerp(to.as_vec2(), t).round().as_ivec2()
    })
}

/// A drag in progress.
#[derive(Clone, Copy, PartialEq, Debug)]
struct FloraStroke {
    flora: FloraType,
    label: &'static str,
    /// The selected parcel, its contour and the contour's rotation.
    parcel: IVec2,
    contour: u16,
    rotation: u8,
    /// The cell the pointer was last over, in the parcel's coordinates; perhaps outside it.
    cell: IVec2,
    /// Whether it has changed the contour.
    changed: bool,
}

/// The flora tools' drag, while there is one.
#[derive(Resource, Default)]
pub(crate) struct FloraDrawing {
    stroke: Option<FloraStroke>,
    /// Counts the drags, so that each is one edit in the history.
    gesture: u32,
}

impl FloraDrawing {
    pub(crate) fn in_progress(&self) -> bool {
        self.stroke.is_some()
    }

    /// Draws from the cell the pointer was last over to `cell`.
    fn draw_to(&mut self, cell: IVec2, edits: &mut ContourEdits) {
        let gesture = self.gesture;
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        let from = std::mem::replace(&mut stroke.cell, cell);
        let FloraStroke {
            flora,
            label,
            contour,
            rotation,
            ..
        } = *stroke;
        stroke.changed |= edits.edit(contour, label, gesture, |contour| {
            for cell in cells_between(from, cell).filter(|&cell| in_parcel(cell)) {
                contour.set_flora_at(cell.x as usize, cell.y as usize, rotation, flora);
            }
        });
    }
}

/// Escape, during a drag. Above `AppControl`, whose Escape quits, and consumed, as the wall drag's
/// is.
#[derive(InputContext)]
#[context(path = "editor.flora_stroke", tick = Render, priority = 500)]
pub struct FloraStrokeKeys;

/// Take back the drag.
#[derive(InputAction)]
#[action(path = "editor.flora_stroke.cancel", output = bool, intent = Button)]
pub struct CancelFloraStroke;

pub struct FloraToolPlugin;

impl Plugin for FloraToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FloraDrawing>()
            .add_context::<FloraStrokeKeys>(|context| {
                context.active_if(|drawing: Res<FloraDrawing>| drawing.in_progress());
                context.bind::<CancelFloraStroke>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("FloraStrokeKeys"), FloraStrokeKeys));
            })
            .add_systems(OnEnter(EditorMode::Terrain), spawn_flora_observers)
            .add_systems(
                OnExit(EditorMode::Terrain),
                |mut drawing: ResMut<FloraDrawing>| drawing.stroke = None,
            )
            .add_systems(Update, cancel_stroke.run_if(in_state(EditorMode::Terrain)));
    }
}

fn spawn_flora_observers(mut commands: Commands) {
    let in_mode = || DespawnOnExit(EditorMode::Terrain);
    commands.spawn((
        Name::new("BeginFloraStroke"),
        Observer::new(begin_stroke),
        in_mode(),
    ));
    commands.spawn((
        Name::new("ExtendFloraStroke"),
        Observer::new(extend_stroke),
        in_mode(),
    ));
    // A press that never moved ends with a release, a drag that left the ground with its end.
    commands.spawn((
        Name::new("EndFloraStroke"),
        Observer::new(
            |release: On<PointerRelease>, mut drawing: ResMut<FloraDrawing>| {
                if release.button == PointerButton::Primary {
                    drawing.stroke = None;
                }
            },
        ),
        in_mode(),
    ));
    commands.spawn((
        Name::new("EndFloraDrag"),
        Observer::new(
            |end: On<PointerDragEnd>, mut drawing: ResMut<FloraDrawing>| {
                if end.button == PointerButton::Primary {
                    drawing.stroke = None;
                }
            },
        ),
        in_mode(),
    ));
}

/// Observer: a press on the selected parcel begins a drag, drawing in the cell there. On another
/// parcel it does nothing, and the click selects that parcel.
fn begin_stroke(
    mut press: On<PointerPress>,
    tool: Res<State<TerrainTool>>,
    selection: Res<ParcelSelection>,
    viewpoint: Res<Viewpoint>,
    parcels: Query<&Parcel>,
    realms: Query<&Realm>,
    mut drawing: ResMut<FloraDrawing>,
    mut edits: ContourEdits,
) {
    let Some((flora, label)) = flora_of(*tool.get()) else {
        return;
    };
    let (Ok(parcel), Some(point)) = (parcels.get(press.event_target()), press.hit.position) else {
        return;
    };
    let selected = viewpoint.realm == Some(parcel.realm)
        && realms
            .get(parcel.realm)
            .is_ok_and(|realm| selection.in_realm(realm) == Some(parcel.coords));
    let shape = parcel.center_shape();
    if press.button != PointerButton::Primary || !selected || !edits.has_terrain(shape.shape) {
        return;
    }
    press.propagate(false);
    let cell = cell_of(parcel.coords, point);
    drawing.gesture = drawing.gesture.wrapping_add(1);
    drawing.stroke = Some(FloraStroke {
        flora,
        label,
        parcel: parcel.coords,
        contour: shape.shape,
        rotation: shape.rotation,
        cell,
        changed: false,
    });
    drawing.draw_to(cell, &mut edits);
}

/// Observer: during a drag, draws in the cells the pointer passes over. Over other parcels it only
/// follows the pointer, so the drag comes back in where the pointer does.
fn extend_stroke(
    mut moved: On<PointerMove>,
    parcels: Query<(), With<Parcel>>,
    mut drawing: ResMut<FloraDrawing>,
    mut edits: ContourEdits,
) {
    let Some(stroke) = drawing.stroke else {
        return;
    };
    let Some(point) = moved
        .hit
        .position
        .filter(|_| parcels.contains(moved.event_target()))
    else {
        return;
    };
    moved.propagate(false);
    let cell = cell_of(stroke.parcel, point);
    if cell != stroke.cell {
        drawing.draw_to(cell, &mut edits);
    }
}

/// Escape ends the drag, and undoes what it drew.
fn cancel_stroke(
    keys: ContextActions<FloraStrokeKeys>,
    mut drawing: ResMut<FloraDrawing>,
    mut commands: Commands,
) {
    if !keys.fired::<CancelFloraStroke>() {
        return;
    }
    if drawing.stroke.take().is_some_and(|stroke| stroke.changed) {
        commands.queue(|world: &mut World| {
            world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_in_the_cell_around_it() {
        let parcel = IVec2::new(-1, 2);
        let at = |x: f32, z: f32| cell_in_parcel(parcel, Vec3::new(x, 5., z));
        assert_eq!(at(-16., 32.), Some(IVec2::ZERO));
        assert_eq!(at(-0.1, 47.9), Some(IVec2::splat(15)));
        assert_eq!(at(0.1, 40.), None);
        assert_eq!(at(-16.1, 40.), None);
    }

    #[test]
    fn a_quick_drag_leaves_no_gaps() {
        let cells: Vec<_> = cells_between(IVec2::new(2, 3), IVec2::new(8, 0)).collect();
        assert_eq!(cells.first(), Some(&IVec2::new(2, 3)));
        assert_eq!(cells.last(), Some(&IVec2::new(8, 0)));
        for pair in cells.windows(2) {
            assert_eq!((pair[1] - pair[0]).abs().max_element(), 1, "{cells:?}");
        }
        let here = IVec2::new(4, 4);
        assert_eq!(cells_between(here, here).collect::<Vec<_>>(), [here]);
    }
}
