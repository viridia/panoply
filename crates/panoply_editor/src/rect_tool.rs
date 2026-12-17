//! Scenery mode's rect tool, after faery's `SelectSceneryRectTool`: a press and drag selects a rect
//! of the precinct the press was in, made of the cells of the wall tool's snap, which its panel
//! sets too. With Shift, the rect grows to take in what is dragged over. Escape during a drag leaves
//! the selection as it was.
//!
//! The panel's other choice is cutaways, whose rects are drawn and changed in the same way
//! ([`cutaway_tool`](crate::cutaway_tool)). Both show their rects with the outlines here, as the
//! terrain effect tool does.

use bevy::{
    app::Propagate,
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};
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
    wall_tool::{WallSnap, WallToolSettings},
};

/// What the rect tool's drags make.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RectToolMode {
    /// The selected rect.
    #[default]
    Select,
    /// Cutaways of the current tier.
    Cutaways,
}

/// The rect tool's options, saved between runs.
#[derive(Resource, SettingsGroup, Reflect, Clone, Copy, PartialEq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "rect_tool")]
pub struct RectToolSettings {
    pub mode: RectToolMode,
}

/// A run condition: the rect tool is chosen, in `mode`.
pub(crate) fn rect_tool_in(
    mode: RectToolMode,
) -> impl Fn(Option<Res<State<SceneryTool>>>, Res<RectToolSettings>) -> bool + Clone {
    move |tool, settings| {
        settings.mode == mode && tool.is_some_and(|tool| *tool.get() == SceneryTool::RectSelect)
    }
}

/// A drag in progress, held from the press to the release; its rects are in its precinct's
/// coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct RectDrag {
    /// The precinct the press was in, and its coordinates.
    pub precinct: Entity,
    pub coords: IVec2,
    /// The selected rect that the drag adds to, or [`Rect::EMPTY`].
    pub kept: Rect,
    /// The cell where the press was, and the one where the pointer is.
    pub anchor: Rect,
    pub corner: Rect,
}

impl RectDrag {
    /// A drag from a press at the pointer, if it is over a precinct.
    pub(crate) fn begin(pointer: &SceneryPointer, snap: WallSnap) -> Option<Self> {
        let ((precinct, coords), point) = pointer.precinct.zip(pointer.point)?;
        let anchor = snap.cell(local(coords, point));
        Some(Self {
            precinct,
            coords,
            kept: Rect::EMPTY,
            anchor,
            corner: anchor,
        })
    }

    /// Extends the drag to `point`, in the world's coordinates.
    pub(crate) fn extend(&mut self, point: Vec3, snap: WallSnap) {
        self.corner = snap.cell(local(self.coords, point));
    }

    /// What a release would select.
    pub(crate) fn rect(&self) -> Rect {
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

/// One end of a rect along an axis.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RectEnd {
    Min,
    Max,
}

/// What a drag has hold of on a rect: an edge (one end), a corner (two), or with neither, the rect
/// whole.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RectGrip {
    pub x: Option<RectEnd>,
    pub z: Option<RectEnd>,
}

impl RectGrip {
    /// Where the grip is drawn on `rect`: the corner, or the middle of the edge.
    fn place(self, rect: Rect) -> Vec2 {
        let along = |end: Option<RectEnd>, min: f32, max: f32| match end {
            Some(RectEnd::Min) => min,
            Some(RectEnd::Max) => max,
            None => (min + max) / 2.,
        };
        Vec2::new(
            along(self.x, rect.min.x, rect.max.x),
            along(self.z, rect.min.y, rect.max.y),
        )
    }
}

/// A rect's outline, in the world's x and z, and its height. Hidden while `None`.
#[derive(Component, Reflect, Clone, PartialEq, Default)]
#[reflect(Component)]
pub struct RectOutline {
    /// The cell a press would start at, or a rect a click would choose; or the rect chosen or being
    /// dragged.
    of: OutlineOf,
    rect: Option<(Rect, f32)>,
    /// Whether the rect's edges and corners can be dragged, each then marked by a square.
    resizable: bool,
    /// What the pointer is over or has hold of, whose square is larger.
    grip: Option<RectGrip>,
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
        if !self.resizable {
            return;
        }
        let ends = [Some(RectEnd::Min), None, Some(RectEnd::Max)];
        for grip in ends
            .into_iter()
            .flat_map(|x| ends.map(|z| RectGrip { x, z }))
            .filter(|grip| *grip != RectGrip::default())
        {
            let half = if self.grip == Some(grip) {
                ACTIVE_GRIP_HALF
            } else {
                GRIP_HALF
            };
            builder.fill_rect(Rect::from_center_half_size(
                grip.place(rect),
                Vec2::splat(half),
            ));
        }
    }
}

/// How far above the tier an outline is drawn, so its depth does not tie with a floor's.
pub(crate) const OUTLINE_LIFT: f32 = 0.01;

/// Half the side of a grip's square, in meters, and of the one the pointer is on.
const GRIP_HALF: f32 = 0.12;
const ACTIVE_GRIP_HALF: f32 = 0.2;

pub struct RectToolPlugin;

impl Plugin for RectToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RectDragState>()
            .register_type::<RectToolSettings>()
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
                    .run_if(rect_tool_in(RectToolMode::Select)),
            );
    }
}

fn spawn_rect_tool(mut commands: Commands) {
    spawn_rect_outlines(&mut commands, SceneryTool::RectSelect);
    spawn_tier_plane(&mut commands, SceneryTool::RectSelect);
}

/// Spawns the two outlines that [`RectOutlines`] shows, which last until `tool` is left.
pub(crate) fn spawn_rect_outlines(commands: &mut Commands, tool: SceneryTool) {
    let outlines = [
        (OutlineOf::Hovered, HOVERED_TINT.with_alpha(0.7)),
        (OutlineOf::Selected, SELECTED_TINT.with_alpha(0.9)),
    ];
    for (of, color) in outlines {
        commands.spawn((
            Name::new(format!("RectOutline:{of:?}")),
            RectOutline { of, ..default() },
            OverlayColor {
                base: color.into(),
                underlay: 0.5,
            },
            Propagate(RenderLayers::none()),
            Transform::default(),
            Visibility::default(),
            DespawnOnExit(tool),
        ));
    }
}

fn clear_drag(mut drag: ResMut<RectDragState>) {
    drag.0 = None;
}

/// `point`, in the world's coordinates, in those of the precinct at `coords`.
pub(crate) fn local(coords: IVec2, point: Vec3) -> Vec2 {
    point.xz() - coords.as_vec2() * PRECINCT_SIZE_F
}

/// `rect`, in the coordinates of the precinct at `coords`, in the world's x and z.
pub(crate) fn in_world(coords: IVec2, rect: Rect) -> Rect {
    let origin = coords.as_vec2() * PRECINCT_SIZE_F;
    Rect::from_corners(rect.min + origin, rect.max + origin)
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
        drag.0 = RectDrag::begin(&pointer, settings.snap).map(|begun| {
            let kept = selection.rect.filter(|_| {
                keys.value::<ExtendRect>() && selection.precinct == Some(begun.precinct)
            });
            RectDrag {
                kept: kept.unwrap_or(Rect::EMPTY),
                ..begun
            }
        });
    } else if let (Some(drag), Some(point)) = (drag.0.as_mut(), pointer.point) {
        drag.extend(point, settings.snap);
    }
    if released {
        if let Some(done) = drag.0.take() {
            selection.set_if_neq(ScenerySelection::rect(done.precinct, done.rect()));
        }
    }
}

/// The tool's two outlines, in the viewed realm's layer.
#[derive(SystemParam)]
pub(crate) struct RectOutlines<'w, 's> {
    viewpoint: Res<'w, Viewpoint>,
    realms: Query<'w, 's, &'static Realm>,
    outlines: Query<
        'w,
        's,
        (
            &'static mut RectOutline,
            &'static mut Propagate<RenderLayers>,
        ),
    >,
}

impl RectOutlines<'_, '_> {
    /// Shows the rects `hovered` and `selected`, in the world's x and z, at `height`; the selected
    /// one with its grips if `resizable`, and `grip` larger.
    pub(crate) fn show(
        &mut self,
        height: f32,
        hovered: Option<Rect>,
        selected: Option<Rect>,
        resizable: bool,
        grip: Option<RectGrip>,
    ) {
        let layer = self
            .viewpoint
            .realm
            .and_then(|e| self.realms.get(e).ok())
            .map_or(RenderLayers::none(), |r| r.layer.clone());
        for (mut outline, mut propagate) in &mut self.outlines {
            let of = outline.of;
            let next = match of {
                OutlineOf::Hovered => RectOutline {
                    of,
                    rect: hovered.map(|rect| (rect, height)),
                    ..default()
                },
                OutlineOf::Selected => RectOutline {
                    of,
                    rect: selected.map(|rect| (rect, height)),
                    resizable,
                    grip,
                },
            };
            outline.set_if_neq(next);
            propagate.set_if_neq(Propagate(layer.clone()));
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
    mut place: ResMut<ToolPlace>,
    mut outlines: RectOutlines,
) {
    let height = tier.height();
    let (hovered, selected);
    match drag.0 {
        Some(drag) => {
            hovered = None;
            selected = Some(in_world(drag.coords, drag.rect()));
        }
        None => {
            hovered = RectDrag::begin(&pointer, settings.snap)
                .map(|cell| in_world(cell.coords, cell.anchor));
            selected = selection.rect.and_then(|rect| {
                let precinct = precincts.get(selection.precinct?).ok()?;
                (viewpoint.realm == Some(precinct.realm)).then(|| in_world(precinct.coords, rect))
            });
        }
    }

    let cell = drag
        .0
        .map(|drag| in_world(drag.coords, drag.corner))
        .or(hovered);
    place.set_if_neq(ToolPlace(cell.map(|cell| ToolPoint {
        position: cell.center().extend(height).xzy(),
        size: drag.0.map(|drag| drag.rect().size()),
    })));
    outlines.show(height, hovered, selected, false, None);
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
