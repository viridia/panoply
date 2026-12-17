//! Scenery mode's rect tool, after faery's `SelectSceneryRectTool`: a press and drag selects a rect
//! of the precinct the press was in, made of the cells of the wall tool's snap, which its panel
//! sets too. With Shift, the rect grows to take in what is dragged over. Escape during a drag leaves
//! the selection as it was.

use bevy::{app::Propagate, camera::visibility::RenderLayers, prelude::*};
use bevy_action_map::prelude::*;
use panoply_core::{Realm, Viewpoint};
use panoply_overlays::{AddOverlay, DrawPlane, OverlayColor, OverlayShape, ShapeBuilder};
use panoply_scenery::{precinct::Precinct, PRECINCT_SIZE_F};

use crate::{
    instance_selection::{OutlineOf, ScenerySelection, HOVERED_TINT, SELECTED_TINT},
    mode_selector::SceneryTool,
    scenery_pointer::{
        spawn_tier_plane, SceneryPointer, SceneryPointerSystems, SceneryTier, TierPlane,
    },
    tool_readout::{clear_tool_place, ToolPlace, ToolPoint},
    wall_tool::WallToolSettings,
};

/// A drag in progress, held from the press to the release; its rects are in its precinct's
/// coordinates.
#[derive(Clone, Copy, Debug)]
struct RectDrag {
    /// The precinct the press was in, and its coordinates.
    precinct: Entity,
    coords: IVec2,
    /// The selected rect that the drag adds to, or [`Rect::EMPTY`].
    kept: Rect,
    /// The cell where the press was, and the one where the pointer is.
    anchor: Rect,
    corner: Rect,
}

impl RectDrag {
    /// What a release would select.
    fn rect(&self) -> Rect {
        self.kept.union(self.anchor).union(self.corner)
    }
}

/// The drag in progress, if any; read by `RectDragKeys`.
#[derive(Resource, Default)]
struct RectDragState(Option<RectDrag>);

/// The rect tool's keys.
#[derive(InputContext)]
#[context(path = "editor.rect_tool", tick = Render)]
pub struct RectToolKeys;

/// Held at the press, the drag adds to the selected rect.
#[derive(InputAction)]
#[action(path = "editor.rect_tool.extend", output = bool, intent = Button)]
pub struct ExtendRect;

/// Escape cancels a drag. Above `AppControl`, whose Escape quits, and consumed, as the wall drag's
/// is.
#[derive(InputContext)]
#[context(path = "editor.rect_drag", tick = Render, priority = 500)]
pub struct RectDragKeys;

/// Cancel the drag: the selection stays as it was.
#[derive(InputAction)]
#[action(path = "editor.rect_drag.cancel", output = bool, intent = Button)]
pub struct CancelRectDrag;

/// A rect's outline, in the world's x and z, and its height. Hidden while `None`.
#[derive(Component, Reflect, Clone, PartialEq, Default)]
#[reflect(Component)]
pub struct RectOutline {
    /// The cell a press would start at, or the rect selected or being dragged.
    of: OutlineOf,
    rect: Option<(Rect, f32)>,
}

impl OverlayShape for RectOutline {
    fn draw(&self, builder: &mut ShapeBuilder) {
        let Some((rect, height)) = self.rect else {
            return;
        };
        let width = match self.of {
            OutlineOf::Hovered => 0.04,
            OutlineOf::Selected => 0.1,
        };
        builder
            .with_draw_plane(DrawPlane::XZ)
            .with_offset(height + OUTLINE_LIFT)
            .with_stroke_width(width)
            .stroke_rect(rect);
    }
}

/// How far above the tier an outline is drawn, so its depth does not tie with a floor's.
const OUTLINE_LIFT: f32 = 0.01;

pub struct RectToolPlugin;

impl Plugin for RectToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RectDragState>()
            .add_overlay::<RectOutline>()
            .add_context::<RectToolKeys>(|context| {
                context.active_in_state(SceneryTool::RectSelect);
                context.bind::<ExtendRect>(KeyCode::ShiftLeft);
                context.bind::<ExtendRect>(KeyCode::ShiftRight);
            })
            .add_context::<RectDragKeys>(|context| {
                context.active_if(|drag: Res<RectDragState>| drag.0.is_some());
                context.bind::<CancelRectDrag>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("RectToolKeys"), RectToolKeys));
                commands.spawn((Name::new("RectDragKeys"), RectDragKeys));
            })
            .add_systems(OnEnter(SceneryTool::RectSelect), spawn_rect_tool)
            .add_systems(
                OnExit(SceneryTool::RectSelect),
                (clear_drag, clear_tool_place),
            )
            .add_systems(
                Update,
                (update_rect_tool, show_rects)
                    .chain()
                    .after(SceneryPointerSystems)
                    .run_if(in_state(SceneryTool::RectSelect)),
            );
    }
}

fn spawn_rect_tool(mut commands: Commands) {
    let outlines = [
        (OutlineOf::Hovered, HOVERED_TINT.with_alpha(0.7)),
        (OutlineOf::Selected, SELECTED_TINT.with_alpha(0.9)),
    ];
    for (of, color) in outlines {
        commands.spawn((
            Name::new(format!("RectOutline:{of:?}")),
            RectOutline { of, rect: None },
            OverlayColor {
                base: color.into(),
                underlay: 0.5,
            },
            Propagate(RenderLayers::none()),
            Transform::default(),
            Visibility::default(),
            DespawnOnExit(SceneryTool::RectSelect),
        ));
    }
    spawn_tier_plane(&mut commands, SceneryTool::RectSelect);
}

fn clear_drag(mut drag: ResMut<RectDragState>) {
    drag.0 = None;
}

/// `point`, in the world's coordinates, in those of the precinct at `coords`.
fn local(coords: IVec2, point: Vec3) -> Vec2 {
    point.xz() - coords.as_vec2() * PRECINCT_SIZE_F
}

/// Starts, extends and cancels drags, selecting the rect as one ends.
fn update_rect_tool(
    pointer: Res<SceneryPointer>,
    settings: Res<WallToolSettings>,
    keys: ContextActions<RectToolKeys>,
    drag_keys: ContextActions<RectDragKeys>,
    mut plane: Single<&mut TierPlane>,
    mut drag: ResMut<RectDragState>,
    mut selection: ResMut<ScenerySelection>,
) {
    let TierPlane { pressed, released } = std::mem::take(&mut **plane);
    if drag_keys.fired::<CancelRectDrag>() {
        drag.0 = None;
    }
    if pressed {
        drag.0 = pointer
            .precinct
            .zip(pointer.point)
            .map(|((precinct, coords), point)| {
                let anchor = settings.snap.cell(local(coords, point));
                let kept = selection
                    .rect
                    .filter(|_| keys.value::<ExtendRect>() && selection.precinct == Some(precinct));
                RectDrag {
                    precinct,
                    coords,
                    kept: kept.unwrap_or(Rect::EMPTY),
                    anchor,
                    corner: anchor,
                }
            });
    } else if let (Some(drag), Some(point)) = (drag.0.as_mut(), pointer.point) {
        drag.corner = settings.snap.cell(local(drag.coords, point));
    }
    if released {
        if let Some(done) = drag.0.take() {
            selection.set_if_neq(ScenerySelection::rect(done.precinct, done.rect()));
        }
    }
}

/// Outlines the rect being dragged, or else the one selected and the cell under the pointer, and
/// says where that cell is, with the size of a drag.
fn show_rects(
    pointer: Res<SceneryPointer>,
    tier: Res<SceneryTier>,
    settings: Res<WallToolSettings>,
    drag: Res<RectDragState>,
    selection: Res<ScenerySelection>,
    precincts: Query<&Precinct>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    mut place: ResMut<ToolPlace>,
    mut outlines: Query<(&mut RectOutline, &mut Propagate<RenderLayers>)>,
) {
    let height = tier.height();
    // The world's coordinates of a rect of the precinct at `coords`.
    let placed = |coords: IVec2, rect: Rect| {
        let origin = coords.as_vec2() * PRECINCT_SIZE_F;
        Rect::from_corners(rect.min + origin, rect.max + origin)
    };
    let (hovered, selected);
    match drag.0 {
        Some(drag) => {
            hovered = None;
            selected = Some(placed(drag.coords, drag.rect()));
        }
        None => {
            hovered = pointer
                .precinct
                .zip(pointer.point)
                .map(|((_, coords), point)| {
                    placed(coords, settings.snap.cell(local(coords, point)))
                });
            selected = selection.rect.and_then(|rect| {
                let precinct = precincts.get(selection.precinct?).ok()?;
                (viewpoint.realm == Some(precinct.realm)).then(|| placed(precinct.coords, rect))
            });
        }
    }

    let cell = drag
        .0
        .map(|drag| placed(drag.coords, drag.corner))
        .or(hovered);
    place.set_if_neq(ToolPlace(cell.map(|cell| ToolPoint {
        position: cell.center().extend(height).xzy(),
        size: drag.0.map(|drag| drag.rect().size()),
    })));

    let layer = viewpoint
        .realm
        .and_then(|e| realms.get(e).ok())
        .map_or(RenderLayers::none(), |r| r.layer.clone());
    for (mut outline, mut propagate) in &mut outlines {
        let of = outline.of;
        let rect = match of {
            OutlineOf::Hovered => hovered,
            OutlineOf::Selected => selected,
        };
        outline.set_if_neq(RectOutline {
            of,
            rect: rect.map(|rect| (rect, height)),
        });
        propagate.set_if_neq(Propagate(layer.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_covers_its_cells_and_the_rect_it_adds_to() {
        // Dragged up and to the left.
        let mut drag = RectDrag {
            precinct: Entity::PLACEHOLDER,
            coords: IVec2::ZERO,
            kept: Rect::EMPTY,
            anchor: Rect::new(11., 20., 12., 21.),
            corner: Rect::new(9., 18., 10., 19.),
        };
        assert_eq!(drag.rect(), Rect::new(9., 18., 12., 21.));
        drag.kept = Rect::new(20., 20., 22., 22.);
        assert_eq!(drag.rect(), Rect::new(9., 18., 22., 22.));
    }
}
