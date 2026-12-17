//! Editing the current tier's cutaways, the rects that open a building over the player
//! (`panoply_scenery`'s `cutaways`), as the rect tool's second mode:
//!
//! - A drag on open ground draws a new one, in whole cells of the wall tool's snap.
//! - A click chooses the smallest one under the pointer. Cutaways often overlap, so clicking again
//!   goes on to the next larger one there, and around. A click on open ground chooses none.
//! - The chosen one is moved by dragging its inside, and resized by dragging an edge or a corner,
//!   onto the snap's lines.
//! - Delete removes the chosen one. Escape cancels a drag, or else chooses none.
//!
//! So a drag that begins within a cutaway not chosen draws a new one over it, which is how
//! overlapping ones are made. A cutaway is one precinct's, and stays within it.
//!
//! The tier's other cutaways are outlined too, here always and with scenery mode's other tools when
//! the Show menu asks.

use bevy::{
    app::Propagate, camera::visibility::RenderLayers, color::palettes::css,
    ecs::system::SystemParam, prelude::*,
};
use bevy_action_map::prelude::*;
use panoply_core::{PrimaryCamera, Realm, Viewpoint};
use panoply_overlays::{AddOverlay, DrawPlane, OverlayColor, OverlayShape, ShapeBuilder};
use panoply_precinct::PrecinctAsset;
use panoply_scenery::{precinct::Precinct, PRECINCT_SIZE_F};

use crate::{
    debug_views::DebugViews,
    instance_gizmo::{segment_distance, HIT_PIXELS},
    mode_selector::{EditorMode, SceneryTool},
    precinct_edit::PrecinctEdits,
    rect_tool::{
        in_world, local, rect_tool_in, RectDrag, RectEnd, RectGrip, RectOutlines, RectToolMode,
        OUTLINE_LIFT,
    },
    scenery_pointer::{SceneryPointer, SceneryPointerSystems, SceneryTier, TierPlane},
    tool_readout::{ToolPlace, ToolPoint},
    wall_tool::{WallSnap, WallToolSettings},
};

/// The shortest long side, in meters, that a drag draws a cutaway of. On the quarter meter snap, a
/// click whose pointer slips into the next cell stays a click.
const MIN_DRAWN: f32 = 1.;

/// The chosen cutaway. Cutaways have no ids, so it is known by its place in its tier's list and
/// its rect ([`followed`]).
#[derive(Clone, Copy, PartialEq, Debug)]
struct ChosenCutaway {
    precinct: Entity,
    level: i32,
    index: usize,
    /// In its precinct's coordinates.
    rect: Rect,
}

/// A drag in progress, held from the press to the release. Until it has changed something, its
/// release is a click.
#[derive(Clone, Copy, PartialEq, Debug)]
enum CutawayDrag {
    /// Drawing a new one.
    Draw(RectDrag),
    /// Moving or resizing the chosen one.
    Adjust {
        grip: RectGrip,
        /// Where the press was, in the precinct's coordinates.
        from: Vec2,
        /// Where the drag has the cutaway.
        rect: Rect,
    },
}

/// What is being edited. Empty while the rect tool is not editing cutaways.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
struct CutawayEditing {
    chosen: Option<ChosenCutaway>,
    drag: Option<CutawayDrag>,
    /// What a press would take hold of on the chosen one.
    grip: Option<RectGrip>,
}

/// Delete, while the rect tool is chosen.
#[derive(InputContext)]
#[context(path = "editor.cutaways", tick = Render)]
pub struct CutawayKeys;

/// Delete the chosen cutaway.
#[derive(InputAction)]
#[action(path = "editor.cutaways.delete", output = bool, intent = Button)]
pub struct DeleteCutaway;

/// Escape, while a cutaway is chosen or dragged. Above `AppControl`, whose Escape quits, and
/// consumed, as the wall drag's is.
#[derive(InputContext)]
#[context(path = "editor.chosen_cutaway", tick = Render, priority = 500)]
pub struct ChosenCutawayKeys;

/// Cancel the drag, or with none, choose no cutaway.
#[derive(InputAction)]
#[action(path = "editor.chosen_cutaway.clear", output = bool, intent = Button)]
pub struct ClearCutaway;

/// The outlines of the current tier's cutaways but the chosen one, in the world's x and z.
#[derive(Component, Reflect, Clone, PartialEq, Default)]
#[reflect(Component)]
pub struct CutawayOutlines {
    rects: Vec<Rect>,
    height: f32,
}

impl OverlayShape for CutawayOutlines {
    fn draw(&self, builder: &mut ShapeBuilder) {
        builder
            .with_draw_plane(DrawPlane::XZ)
            .with_offset(self.height + OUTLINE_LIFT)
            .with_stroke_width(0.07);
        for &rect in &self.rects {
            builder.stroke_rect(rect);
        }
    }
}

pub struct CutawayToolPlugin;

impl Plugin for CutawayToolPlugin {
    fn build(&self, app: &mut App) {
        let editing = rect_tool_in(RectToolMode::Cutaways);
        app.init_resource::<CutawayEditing>()
            .add_overlay::<CutawayOutlines>()
            .add_context::<CutawayKeys>(|context| {
                context.active_in_state(SceneryTool::RectSelect);
                context.bind::<DeleteCutaway>(KeyCode::Delete);
                context.bind::<DeleteCutaway>(KeyCode::Backspace);
            })
            .add_context::<ChosenCutawayKeys>(|context| {
                context.active_if(|editing: Res<CutawayEditing>| {
                    editing.chosen.is_some() || editing.drag.is_some()
                });
                context.bind::<ClearCutaway>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("CutawayKeys"), CutawayKeys));
                commands.spawn((Name::new("ChosenCutawayKeys"), ChosenCutawayKeys));
            })
            .add_systems(OnEnter(EditorMode::Scenery), spawn_outlines)
            .add_systems(
                Update,
                (
                    stop_editing.run_if(not(editing.clone())),
                    (edit_cutaways, show_chosen).chain().run_if(editing.clone()),
                    editing
                        .pipe(show_others)
                        .run_if(in_state(EditorMode::Scenery)),
                )
                    .chain()
                    .after(SceneryPointerSystems),
            );
    }
}

fn spawn_outlines(mut commands: Commands) {
    commands.spawn((
        Name::new("CutawayOutlines"),
        CutawayOutlines::default(),
        OverlayColor {
            base: css::HOT_PINK.with_alpha(0.8).into(),
            underlay: 0.5,
        },
        Propagate(RenderLayers::none()),
        Transform::default(),
        Visibility::default(),
        DespawnOnExit(EditorMode::Scenery),
    ));
}

/// Forgets the choice and the drag, once the tool or its mode is left.
fn stop_editing(mut editing: ResMut<CutawayEditing>) {
    editing.set_if_neq(CutawayEditing::default());
}

/// The cutaways of tier `level` of `asset`.
fn cutaways(asset: Option<&PrecinctAsset>, level: i32) -> &[Rect] {
    asset
        .and_then(|asset| asset.find_tier(level))
        .map_or(&[], |tier| &tier.cutaways)
}

/// Where the cutaway last seen at `index` as `rect` is among `rects`, and its rect now. An undo
/// changes the list under the choice: where a cutaway was put back or taken out, the chosen one is
/// found by its rect; where the chosen one itself was put back as it was, by its place. `None`
/// once it is gone.
fn followed(rects: &[Rect], index: usize, rect: Rect) -> Option<(usize, Rect)> {
    if rects.get(index) == Some(&rect) {
        return Some((index, rect));
    }
    let found = rects.iter().position(|&other| other == rect);
    let index = found.unwrap_or(index);
    Some((index, *rects.get(index)?))
}

/// What a click at `point` chooses among `rects`: the smallest there, or if `chosen` is there too,
/// the next larger than it, and after the largest the smallest again.
fn clicked(rects: &[Rect], point: Vec2, chosen: Option<usize>) -> Option<usize> {
    let mut under: Vec<usize> = (0..rects.len())
        .filter(|&index| rects[index].contains(point))
        .collect();
    let area = |index: usize| rects[index].size().element_product();
    under.sort_by(|&a, &b| area(a).total_cmp(&area(b)));
    let next = chosen
        .and_then(|chosen| under.iter().position(|&index| index == chosen))
        .map_or(0, |place| (place + 1) % under.len());
    under.get(next).copied()
}

/// What the pointer, at `point` on the tier and at `cursor` on the screen, would take hold of on
/// `rect`, where `project` puts points of the tier on the screen: the edges within reach, as far on
/// the screen at any zoom, and if none are, the whole rect from inside it. Inside, the edges reach
/// in no further than a quarter of the way across, so that a small rect can still be moved.
fn grip_at(
    rect: Rect,
    point: Vec2,
    cursor: Vec2,
    project: impl Fn(Vec2) -> Option<Vec2>,
) -> Option<RectGrip> {
    let Rect { min, max } = rect;
    // The corners, named by their x and z.
    let min_min = project(min)?;
    let max_min = project(Vec2::new(max.x, min.y))?;
    let min_max = project(Vec2::new(min.x, max.y))?;
    let max_max = project(max)?;
    let inside = rect.contains(point);
    let end = |to_min: f32, to_max: f32| {
        let reach = if inside {
            HIT_PIXELS.min((to_min + to_max) / 4.)
        } else {
            HIT_PIXELS
        };
        (to_min.min(to_max) <= reach).then_some(if to_min <= to_max {
            RectEnd::Min
        } else {
            RectEnd::Max
        })
    };
    let grip = RectGrip {
        x: end(
            segment_distance(cursor, min_min, min_max),
            segment_distance(cursor, max_min, max_max),
        ),
        z: end(
            segment_distance(cursor, min_min, max_min),
            segment_distance(cursor, min_max, max_max),
        ),
    };
    (inside || grip != RectGrip::default()).then_some(grip)
}

/// `rect` with what `grip` holds dragged `by` meters in x and z, onto the snap's lines and within
/// the precinct. An end that the drag has not taken half way to another line stays, though it may
/// be on no line. An end dragged past the other turns the rect over; the result is empty where the
/// two meet.
fn adjusted(rect: Rect, grip: RectGrip, by: Vec2, snap: WallSnap) -> Rect {
    let whole = grip == RectGrip::default();
    let axis = |min: f32, max: f32, by: f32, end: Option<RectEnd>| {
        let dragged = |from: f32, limit: f32| {
            if by.abs() < snap.spacing() / 2. {
                from
            } else {
                snap.line(from + by).clamp(0., limit)
            }
        };
        match end {
            Some(RectEnd::Min) => (dragged(min, PRECINCT_SIZE_F), max),
            Some(RectEnd::Max) => (min, dragged(max, PRECINCT_SIZE_F)),
            None if whole => {
                let size = max - min;
                let to = dragged(min, PRECINCT_SIZE_F - size);
                (to, to + size)
            }
            None => (min, max),
        }
    };
    let (x0, x1) = axis(rect.min.x, rect.max.x, by.x, grip.x);
    let (z0, z1) = axis(rect.min.y, rect.max.y, by.y, grip.z);
    Rect::new(x0, z0, x1, z1)
}

/// The pointer, on the tier and on the screen, and the keys.
#[derive(SystemParam)]
struct CutawayInput<'w, 's> {
    pointer: Res<'w, SceneryPointer>,
    cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<PrimaryCamera>>,
    keys: ContextActions<'w, 's, CutawayKeys>,
    chosen_keys: ContextActions<'w, 's, ChosenCutawayKeys>,
    plane: Single<'w, 's, &'static mut TierPlane>,
}

impl CutawayInput<'_, '_> {
    /// What the pointer would take hold of on `rect` of the precinct at `coords`, at `height`.
    fn grip(&self, coords: IVec2, rect: Rect, height: f32) -> Option<RectGrip> {
        let (camera, transform) = self.cameras.single().ok()?;
        let project = |point: Vec3| camera.world_to_viewport(transform, point).ok();
        // Any point along the ray is where the pointer is on the screen.
        let cursor = project(self.pointer.ray?.get_point(1.))?;
        grip_at(
            in_world(coords, rect),
            self.pointer.point?.xz(),
            cursor,
            |point| project(point.extend(height).xzy()),
        )
    }
}

/// Follows the chosen cutaway through other edits; starts, follows, cancels and ends drags, each
/// that changes something one edit; and takes the clicks and Delete.
fn edit_cutaways(
    mut input: CutawayInput,
    tier: Res<SceneryTier>,
    settings: Res<WallToolSettings>,
    viewpoint: Res<Viewpoint>,
    precincts: Query<&Precinct>,
    mut editing: ResMut<CutawayEditing>,
    mut edits: PrecinctEdits,
) {
    let TierPlane { pressed, released } = std::mem::take(&mut **input.plane);
    let mut next = *editing;

    // The chosen cutaway as its precinct has it now. Another tier or realm has others.
    next.chosen = next.chosen.and_then(|chosen| {
        let precinct = precincts.get(chosen.precinct).ok()?;
        if chosen.level != tier.0 || viewpoint.realm != Some(precinct.realm) {
            return None;
        }
        let rects = cutaways(edits.get(precinct), chosen.level);
        let (index, rect) = followed(rects, chosen.index, chosen.rect)?;
        Some(ChosenCutaway {
            index,
            rect,
            ..chosen
        })
    });
    // So a drag of one that went, or that an undo changed, ends with nothing done.
    if next.chosen != editing.chosen && matches!(next.drag, Some(CutawayDrag::Adjust { .. })) {
        next.drag = None;
    }
    if input.chosen_keys.fired::<ClearCutaway>() && next.drag.take().is_none() {
        next.chosen = None;
    }

    // The chosen cutaway's precinct, for what needs its coordinates.
    let home = next
        .chosen
        .and_then(|chosen| Some((chosen, precincts.get(chosen.precinct).ok()?)));
    let point = input.pointer.point;
    if next.drag.is_none() {
        next.grip = home
            .and_then(|(chosen, precinct)| input.grip(precinct.coords, chosen.rect, tier.height()));
    }
    if pressed {
        next.drag = match (next.grip, home, point) {
            (Some(grip), Some((chosen, precinct)), Some(point)) => Some(CutawayDrag::Adjust {
                grip,
                from: local(precinct.coords, point),
                rect: chosen.rect,
            }),
            _ => RectDrag::begin(&input.pointer, settings.snap).map(CutawayDrag::Draw),
        };
    }
    match (&mut next.drag, home, point) {
        (Some(CutawayDrag::Draw(drag)), _, Some(point)) => drag.extend(point, settings.snap),
        (Some(CutawayDrag::Adjust { grip, from, rect }), Some((chosen, precinct)), Some(point)) => {
            let by = local(precinct.coords, point) - *from;
            let to = adjusted(chosen.rect, *grip, by, settings.snap);
            if !to.is_empty() {
                *rect = to;
            }
        }
        _ => {}
    }

    // What a click chooses in the precinct `entity`.
    let choose = |edits: &PrecinctEdits, entity: Entity, chosen: Option<ChosenCutaway>| {
        let precinct = precincts.get(entity).ok()?;
        let rects = cutaways(edits.get(precinct), tier.0);
        let chosen = chosen
            .filter(|chosen| chosen.precinct == entity)
            .map(|chosen| chosen.index);
        let index = clicked(rects, local(precinct.coords, point?), chosen)?;
        Some(ChosenCutaway {
            precinct: entity,
            level: tier.0,
            index,
            rect: rects[index],
        })
    };
    match next.drag.take_if(|_| released) {
        Some(CutawayDrag::Draw(drag)) => {
            let rect = drag.rect();
            if drag.corner == drag.anchor || rect.size().max_element() < MIN_DRAWN {
                next.chosen = choose(&edits, drag.precinct, next.chosen);
            } else if let Ok(precinct) = precincts.get(drag.precinct) {
                let index = cutaways(edits.get(precinct), tier.0).len();
                edits.edit_precinct(drag.precinct, precinct, |asset| {
                    if asset.find_tier(tier.0).is_none() {
                        asset.add_tier(tier.0);
                    }
                    asset.find_tier_mut(tier.0)?.cutaways.push(rect);
                    Some("Add cutaway".into())
                });
                next.chosen = Some(ChosenCutaway {
                    precinct: drag.precinct,
                    level: tier.0,
                    index,
                    rect,
                });
            }
        }
        Some(CutawayDrag::Adjust { grip, rect, .. }) => {
            if let Some((chosen, precinct)) = home {
                if rect == chosen.rect {
                    // A press on an edge may be just outside, over nothing: the choice stays.
                    next.chosen = choose(&edits, chosen.precinct, next.chosen).or(next.chosen);
                } else {
                    edits.edit_precinct(chosen.precinct, precinct, |asset| {
                        let tier = asset.find_tier_mut(chosen.level)?;
                        *tier.cutaways.get_mut(chosen.index)? = rect;
                        let verb = if grip == RectGrip::default() {
                            "Move"
                        } else {
                            "Resize"
                        };
                        Some(format!("{verb} cutaway").into())
                    });
                    next.chosen = Some(ChosenCutaway { rect, ..chosen });
                }
            }
        }
        None => {}
    }

    if input.keys.fired::<DeleteCutaway>() && next.drag.is_none() {
        if let Some((chosen, precinct)) = home {
            edits.edit_precinct(chosen.precinct, precinct, |asset| {
                let tier = asset.find_tier_mut(chosen.level)?;
                if chosen.index >= tier.cutaways.len() {
                    return None;
                }
                tier.cutaways.remove(chosen.index);
                Some("Delete cutaway".into())
            });
            next.chosen = None;
        }
    }
    if next.chosen.is_none() {
        next.grip = None;
    }
    editing.set_if_neq(next);
}

/// Outlines the chosen cutaway with its grips, or the one being drawn, and what a press or a click
/// would act on: the cutaway a click would choose, or the cell a drag would begin at. The readout
/// has the middle and the size of a drag's rect, and otherwise the cell.
fn show_chosen(
    pointer: Res<SceneryPointer>,
    tier: Res<SceneryTier>,
    settings: Res<WallToolSettings>,
    editing: Res<CutawayEditing>,
    precincts: Query<&Precinct>,
    assets: Res<Assets<PrecinctAsset>>,
    mut place: ResMut<ToolPlace>,
    mut outlines: RectOutlines,
) {
    let height = tier.height();
    let chosen = editing.chosen.and_then(|chosen| {
        let coords = precincts.get(chosen.precinct).ok()?.coords;
        Some((chosen, coords))
    });
    let cell = RectDrag::begin(&pointer, settings.snap);
    let (mut hovered, mut dragged) = (None, None);
    match editing.drag {
        Some(CutawayDrag::Draw(drag)) => dragged = Some(in_world(drag.coords, drag.rect())),
        Some(CutawayDrag::Adjust { rect, .. }) => {
            dragged = chosen.map(|(_, coords)| in_world(coords, rect));
        }
        None => {
            // An edge under the pointer is taken before what lies beneath it.
            let on_edge = editing.grip.is_some_and(|grip| grip != RectGrip::default());
            if let Some(cell) = cell.filter(|_| !on_edge) {
                let rects = precincts.get(cell.precinct).map_or(&[][..], |precinct| {
                    cutaways(precinct.asset_in(&assets), tier.0)
                });
                let current = chosen
                    .filter(|(chosen, _)| chosen.precinct == cell.precinct)
                    .map(|(chosen, _)| chosen.index);
                let under = pointer
                    .point
                    .and_then(|point| clicked(rects, local(cell.coords, point), current));
                hovered = match under {
                    Some(index) if Some(index) == current => None,
                    Some(index) => Some(rects[index]),
                    None => Some(cell.anchor),
                }
                .map(|rect| in_world(cell.coords, rect));
            }
        }
    }

    let drawing = matches!(editing.drag, Some(CutawayDrag::Draw(_)));
    let selected = dragged.or_else(|| chosen.map(|(chosen, coords)| in_world(coords, chosen.rect)));
    outlines.show(height, hovered, selected, !drawing, editing.grip);

    let at = dragged
        .map(|rect| (rect, Some(rect.size())))
        .or_else(|| cell.map(|cell| (in_world(cell.coords, cell.anchor), None)));
    place.set_if_neq(ToolPlace(at.map(|(rect, size)| ToolPoint {
        position: rect.center().extend(height).xzy(),
        size,
    })));
}

/// Outlines the current tier's cutaways in the viewed realm's precincts, but the chosen one, while
/// they are being `edited` or the Show menu asks.
fn show_others(
    In(edited): In<bool>,
    views: Res<DebugViews>,
    tier: Res<SceneryTier>,
    editing: Res<CutawayEditing>,
    precincts: Query<(Entity, &Precinct)>,
    assets: Res<Assets<PrecinctAsset>>,
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    mut outlines: Query<(&mut CutawayOutlines, &mut Propagate<RenderLayers>)>,
) {
    let mut rects = Vec::new();
    if edited || views.cutaways {
        for (entity, precinct) in &precincts {
            if viewpoint.realm != Some(precinct.realm) {
                continue;
            }
            let chosen = editing
                .chosen
                .filter(|chosen| chosen.precinct == entity)
                .map(|chosen| chosen.index);
            let others = cutaways(precinct.asset_in(&assets), tier.0)
                .iter()
                .enumerate()
                .filter(|(index, _)| Some(*index) != chosen)
                .map(|(_, &rect)| in_world(precinct.coords, rect));
            rects.extend(others);
        }
    }
    let next = CutawayOutlines {
        rects,
        height: tier.height(),
    };
    let layer = viewpoint
        .realm
        .and_then(|e| realms.get(e).ok())
        .map_or(RenderLayers::none(), |r| r.layer.clone());
    for (mut shown, mut propagate) in &mut outlines {
        shown.set_if_neq(next.clone());
        propagate.set_if_neq(Propagate(layer.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: RectGrip = RectGrip { x: None, z: None };
    const RIGHT: RectGrip = RectGrip {
        x: Some(RectEnd::Max),
        z: None,
    };

    #[test]
    fn clicks_go_around_the_cutaways_under_the_pointer_by_size() {
        let rects = [
            Rect::new(0., 0., 10., 10.),
            Rect::new(4., 4., 6., 6.),
            Rect::new(3., 3., 8., 8.),
            Rect::new(20., 20., 21., 21.),
        ];
        let at = Vec2::splat(5.);
        assert_eq!(clicked(&rects, at, None), Some(1));
        assert_eq!(clicked(&rects, at, Some(1)), Some(2));
        assert_eq!(clicked(&rects, at, Some(2)), Some(0));
        assert_eq!(clicked(&rects, at, Some(0)), Some(1));
        // With one chosen elsewhere, the smallest again; and on open ground, none.
        assert_eq!(clicked(&rects, at, Some(3)), Some(1));
        assert_eq!(clicked(&rects, Vec2::splat(15.), Some(3)), None);
    }

    #[test]
    fn the_choice_follows_its_cutaway_through_an_undo() {
        let [a, b, moved] = [0., 10., 20.].map(|x| Rect::new(x, 0., x + 4., 4.));
        // A deleted one put back before it.
        assert_eq!(followed(&[a, b], 0, b), Some((1, b)));
        // Its own move undone.
        assert_eq!(followed(&[a, b], 1, moved), Some((1, b)));
        // Its drawing undone.
        assert_eq!(followed(&[a], 1, b), None);
    }

    #[test]
    fn a_drag_takes_the_edges_near_the_pointer() {
        // Seen from above, ten pixels to a meter.
        let rect = Rect::new(10., 10., 30., 20.);
        let at = |x: f32, z: f32| {
            let point = Vec2::new(x, z);
            grip_at(rect, point, point * 10., |point| Some(point * 10.))
        };
        assert_eq!(at(20., 15.), Some(WHOLE));
        assert_eq!(at(29.5, 15.), Some(RIGHT));
        assert_eq!(at(30.5, 15.), Some(RIGHT));
        let corner = RectGrip {
            x: Some(RectEnd::Min),
            z: Some(RectEnd::Max),
        };
        assert_eq!(at(9.5, 20.5), Some(corner));
        assert_eq!(at(33., 15.), None);
    }

    #[test]
    fn a_rect_small_on_the_screen_can_still_be_moved() {
        let rect = Rect::new(10., 10., 12., 12.);
        let point = Vec2::splat(11.);
        let grip = grip_at(rect, point, point * 10., |point| Some(point * 10.));
        assert_eq!(grip, Some(WHOLE));
    }

    #[test]
    fn a_move_keeps_the_size_and_stays_in_the_precinct() {
        let rect = Rect::new(10., 10., 14., 13.);
        let moved = |by| adjusted(rect, WHOLE, by, WallSnap::Normal);
        assert_eq!(moved(Vec2::new(2.2, -0.9)), Rect::new(12., 9., 16., 12.));
        assert_eq!(moved(Vec2::new(90., -90.)), Rect::new(60., 0., 64., 3.));
    }

    #[test]
    fn an_edge_goes_to_the_snaps_lines_once_dragged() {
        // On half meters, which the normal snap's lines are not.
        let rect = Rect::new(10.5, 10.5, 14.5, 13.5);
        let dragged = |by, snap| adjusted(rect, RIGHT, Vec2::new(by, 5.), snap);
        assert_eq!(dragged(0.4, WallSnap::Normal), rect);
        let wider = Rect {
            max: Vec2::new(16., 13.5),
            ..rect
        };
        assert_eq!(dragged(1.3, WallSnap::Normal), wider);
        let quarter = Rect {
            max: Vec2::new(14.75, 13.5),
            ..rect
        };
        assert_eq!(dragged(0.3, WallSnap::Quarter), quarter);
    }

    #[test]
    fn an_edge_dragged_past_the_other_turns_the_rect_over() {
        let rect = Rect::new(10., 10., 14., 13.);
        let dragged = |by| adjusted(rect, RIGHT, Vec2::new(by, 0.), WallSnap::Normal);
        assert!(dragged(-4.).is_empty());
        assert_eq!(dragged(-6.), Rect::new(8., 10., 10., 13.));
    }
}
