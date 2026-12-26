//! Scenery mode's current tier, the floor level its tools work on, and where the pointer meets the
//! tier's level plane, as faery's tools picked: never the ground, so a wall drawn on an upper floor
//! lands where the pointer is over that floor. Scenery mode's keys are here too.
//!
//! A tool takes presses on that plane through picking (D94): the plane is an entity of the tool's,
//! a [`TierPlane`], which a backend reports wherever the pointer's ray meets it, and whose
//! observers note presses and releases.

use std::ops::RangeInclusive;

use bevy::{
    picking::{
        backend::{ray::RayMap, HitData, PointerHits},
        events::{PointerDragEnd, PointerPress, PointerRelease},
        pointer::{PointerButton, PointerId},
        PickingSystems,
    },
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};
use bevy_action_map::prelude::*;
use panoply_core::{PrimaryCamera, Viewpoint};
use panoply_scenery::{
    cutaways::{CutawayVolume, Cutaways},
    precinct::PrecinctKey,
    PrecinctCache, PRECINCT_SIZE_F, TIER_OFFSET,
};

use crate::{
    instance_gizmo::GIZMO_ORDER,
    mode_selector::{EditorMode, SceneryTool},
    terrain_cursor::level_point,
    wall_tool::WallTarget,
};

/// The tiers the tools can choose, which the precincts' levels lie within.
pub const TIER_RANGE: RangeInclusive<i32> = -8..=8;

/// The floor level scenery tools place on, and the tile grid shows. Not saved, as faery's was not.
#[derive(Resource, Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[reflect(Resource)]
pub struct SceneryTier(pub i32);

impl SceneryTier {
    /// The height of the tier's level plane: a scenery instance on the tier stands at it.
    pub fn height(self) -> f32 {
        self.0 as f32 + TIER_OFFSET
    }

    /// The tier `by` levels away, kept within [`TIER_RANGE`].
    fn step(self, by: i32) -> Self {
        Self((self.0 + by).clamp(*TIER_RANGE.start(), *TIER_RANGE.end()))
    }
}

/// Cut, beside the tier buttons: in scenery mode, scenery from two tiers above the current one up
/// is cut away, as faery's Cut did, so the tools reach what is under it. Saved between runs.
#[derive(Resource, SettingsGroup, Reflect, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "scenery_cut")]
pub struct SceneryCut {
    pub on: bool,
}

/// How far above the current tier [`SceneryCut`] cuts, in meters: the next tier's walls stay, as
/// they stand at 1 m, and its floor, as floors are tested just below their tier.
const CUT_ABOVE: f32 = 1.4;

/// Where the pointer meets the current tier's level plane in the view realm, and the precinct
/// there, if it is loaded.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub struct SceneryPointer {
    /// The pointer's ray from the view's camera.
    pub ray: Option<Ray3d>,
    /// In the world's coordinates.
    pub point: Option<Vec3>,
    /// The precinct's entity and coordinates.
    pub precinct: Option<(Entity, IVec2)>,
}

/// The loaded precinct of `realm` at `point`, in the world's coordinates: its entity and
/// coordinates.
pub(crate) fn precinct_at(
    cache: &PrecinctCache,
    realm: Entity,
    point: Vec3,
) -> Option<(Entity, IVec2)> {
    let coords = (point.xz() / PRECINCT_SIZE_F).floor().as_ivec2();
    let key = PrecinctKey {
        realm,
        x: coords.x,
        z: coords.y,
    };
    Some((cache.peek(&key)?, coords))
}

/// The current tier's level plane, as picking reports it to the tool that spawned it, and what it
/// has had from the primary button since the tool last took it.
#[derive(Component, Clone, Copy, Default)]
pub(crate) struct TierPlane {
    pub pressed: bool,
    pub released: bool,
}

/// Spawns the [`TierPlane`] of `tool`, which lasts until the tool is left.
pub(crate) fn spawn_tier_plane(commands: &mut Commands, tool: SceneryTool) {
    // A release over the plane, or the end of a drag that left it.
    commands
        .spawn((
            Name::new("TierPlane"),
            TierPlane::default(),
            DespawnOnExit(tool),
        ))
        .observe(
            |mut press: On<PointerPress>, mut planes: Query<&mut TierPlane>| {
                if press.button == PointerButton::Primary {
                    press.propagate(false);
                    for mut plane in &mut planes {
                        plane.pressed = true;
                    }
                }
            },
        )
        .observe(
            |mut release: On<PointerRelease>, mut planes: Query<&mut TierPlane>| {
                if release.button == PointerButton::Primary {
                    release.propagate(false);
                    for mut plane in &mut planes {
                        plane.released = true;
                    }
                }
            },
        )
        .observe(
            |mut end: On<PointerDragEnd>, mut planes: Query<&mut TierPlane>| {
                if end.button == PointerButton::Primary {
                    end.propagate(false);
                    for mut plane in &mut planes {
                        plane.released = true;
                    }
                }
            },
        );
}

/// A picking backend: reports the tier's plane wherever a pointer's ray meets it, ahead of the
/// ground and scenery, which a tool with a plane works through, and behind the view's widgets.
fn pick_tier_plane(
    rays: Res<RayMap>,
    cameras: Query<&Camera, With<PrimaryCamera>>,
    tier: Res<SceneryTier>,
    planes: Query<Entity, With<TierPlane>>,
    mut hits: MessageWriter<PointerHits>,
) {
    let Ok(plane) = planes.single() else {
        return;
    };
    for (&id, &ray) in rays.iter() {
        let Ok(camera) = cameras.get(id.camera) else {
            continue;
        };
        let Some(point) = level_point(ray, tier.height()) else {
            continue;
        };
        let hit = HitData::new(id.camera, ray.origin.distance(point), Some(point), None);
        hits.write(PointerHits::new(
            id.pointer,
            vec![(plane, hit)],
            camera.order as f32 + GIZMO_ORDER,
        ));
    }
}

/// Scenery mode's keys. A focused text field or a dialog holds the keys (`widget_keys`), so these
/// do not reach the tools from there.
#[derive(InputContext)]
#[context(path = "editor.scenery", tick = Render)]
pub struct SceneryKeys;

/// Turn what the tool places a quarter turn left.
#[derive(InputAction)]
#[action(path = "editor.scenery.rotate_left", output = bool, intent = Button)]
pub struct RotateLeft;

/// Turn what the tool places a quarter turn right.
#[derive(InputAction)]
#[action(path = "editor.scenery.rotate_right", output = bool, intent = Button)]
pub struct RotateRight;

/// Work on the tier below.
#[derive(InputAction)]
#[action(path = "editor.scenery.tier_down", output = bool, intent = Button)]
pub struct TierDown;

/// Work on the tier above.
#[derive(InputAction)]
#[action(path = "editor.scenery.tier_up", output = bool, intent = Button)]
pub struct TierUp;

/// Updates the [`SceneryPointer`], which the tools and the tile grid read.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct SceneryPointerSystems;

pub struct SceneryPointerPlugin;

impl Plugin for SceneryPointerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SceneryTier>()
            .init_resource::<SceneryPointer>()
            .register_type::<SceneryTier>()
            .register_type::<SceneryCut>()
            .add_systems(Update, editor_cutaways)
            .add_context::<SceneryKeys>(|context| {
                context.active_in_state(EditorMode::Scenery);
                // As faery's: brackets turn, and comma and period, or Shift and the brackets,
                // change the tier. Shift makes a binding more specific, so it takes over.
                context.bind::<RotateLeft>(KeyCode::BracketLeft);
                context.bind::<RotateRight>(KeyCode::BracketRight);
                context.bind::<TierDown>(KeyCode::Comma);
                context.bind::<TierUp>(KeyCode::Period);
                context
                    .bind::<TierDown>(KeyCode::BracketLeft)
                    .with(ModifierKey::Shift);
                context
                    .bind::<TierUp>(KeyCode::BracketRight)
                    .with(ModifierKey::Shift);
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("SceneryKeys"), SceneryKeys));
            })
            .add_systems(
                PreUpdate,
                pick_tier_plane
                    .in_set(PickingSystems::Backend)
                    .run_if(any_with_component::<TierPlane>),
            )
            .add_systems(
                Update,
                (tier_keys, update_scenery_pointer)
                    .chain()
                    .in_set(SceneryPointerSystems)
                    .run_if(in_state(EditorMode::Scenery)),
            );
    }
}

/// Steps the tier by `by`; for the tier buttons.
pub(crate) fn step_tier(tier: &mut ResMut<SceneryTier>, by: i32) {
    let next = tier.step(by);
    tier.set_if_neq(next);
}

fn tier_keys(input: ContextActions<SceneryKeys>, mut tier: ResMut<SceneryTier>) {
    if input.fired::<TierDown>() {
        step_tier(&mut tier, -1);
    }
    if input.fired::<TierUp>() {
        step_tier(&mut tier, 1);
    }
}

/// The editor's cutaways, while editing in scenery mode: Cut's, and the walls the wall tool would
/// replace. Editor modes exist only while editing, not in play.
fn editor_cutaways(
    editor_mode: Option<Res<State<EditorMode>>>,
    tool: Option<Res<State<SceneryTool>>>,
    cut: Res<SceneryCut>,
    tier: Res<SceneryTier>,
    wall: Res<WallTarget>,
    mut cutaways: ResMut<Cutaways>,
) {
    let mut volumes = Vec::new();
    if editor_mode.is_some_and(|mode| *mode.get() == EditorMode::Scenery) {
        if cut.on {
            volumes.push(CutawayVolume {
                min: Vec3::new(
                    f32::NEG_INFINITY,
                    tier.height() + CUT_ABOVE,
                    f32::NEG_INFINITY,
                ),
                max: Vec3::INFINITY,
                only: None,
            });
        }
        if tool.is_some_and(|tool| *tool.get() == SceneryTool::PlaceWall) {
            volumes.extend(wall.replaced());
        }
    }
    if cutaways.editor != volumes {
        cutaways.editor = volumes;
    }
}

fn update_scenery_pointer(
    tier: Res<SceneryTier>,
    viewpoint: Res<Viewpoint>,
    rays: Res<RayMap>,
    cameras: Query<(), With<PrimaryCamera>>,
    cache: Res<PrecinctCache>,
    mut pointer: ResMut<SceneryPointer>,
) {
    let ray = rays
        .iter()
        .find(|(id, _)| id.pointer == PointerId::Mouse && cameras.contains(id.camera))
        .map(|(_, &ray)| ray);
    let point = ray.and_then(|ray| level_point(ray, tier.height()));
    let precinct = point
        .zip(viewpoint.realm)
        .and_then(|(point, realm)| precinct_at(&cache, realm, point));
    pointer.set_if_neq(SceneryPointer {
        ray,
        point,
        precinct,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tier_stays_within_its_range() {
        assert_eq!(SceneryTier(0).step(1), SceneryTier(1));
        assert_eq!(SceneryTier(*TIER_RANGE.end()).step(1).0, *TIER_RANGE.end());
        assert_eq!(
            SceneryTier(*TIER_RANGE.start()).step(-1).0,
            *TIER_RANGE.start()
        );
    }
}
