//! UI nodes kept beside a point of a world entity, as the editor's instance labels and
//! actors' nameplates are.
//!
//! A [`WorldAnchor`] is a popover (`bevy_ui_widgets`) anchored to the point where the primary
//! camera sees its entity, so its placements are a popover's: a side of the point, an alignment
//! along it, a gap, and fallbacks for the window's edges. The point is found in `PostUpdate` after
//! transforms are propagated and the camera's projection is updated, and before UI layout; the
//! popover is placed after layout, by the node's size that frame. So the node is drawn where the
//! entity is drawn in the same frame: it lags neither the camera nor the entity.

use bevy::{
    camera::CameraUpdateSystems,
    prelude::*,
    ui::UiSystems,
    ui_widgets::popover::{Popover, PopoverAlign, PopoverAnchor, PopoverPlacement, PopoverSide},
};

use crate::{PrimaryCamera, Viewpoint};

/// Keeps this UI node, spawned as a root, beside a point of `target`, as the primary camera sees
/// it: `offset` from the target's origin, in world space, so a point above the target stays above
/// it however it turns. Where the node sits around the point is its [`Popover`]'s placements,
/// centered above the point unless given. Hidden while the point is behind the camera or outside
/// its viewport, and in the planning view, which does not draw the target, unless it is
/// [`ShownWhilePlanning`]. Despawned with its target.
#[derive(Component, Clone, Debug)]
#[relationship(relationship_target = AnchoredNodes)]
#[require(Node, PopoverAnchor, Popover = WorldAnchor::above_point(), Pickable = Pickable::IGNORE)]
pub struct WorldAnchor {
    #[relationship]
    pub target: Entity,
    pub offset: Vec3,
}

impl WorldAnchor {
    /// A node anchored to a point `height` meters over `target`'s origin.
    pub fn over(target: Entity, height: f32) -> Self {
        Self {
            target,
            offset: Vec3::Y * height,
        }
    }

    /// The default placement: centered above the point, touching it.
    pub fn above_point() -> Popover {
        Self::beside_point(PopoverSide::Top, 0.)
    }

    /// A placement to the right of the point, `gap` logical pixels from it.
    pub fn right_of_point(gap: f32) -> Popover {
        Self::beside_point(PopoverSide::Right, gap)
    }

    fn beside_point(side: PopoverSide, gap: f32) -> Popover {
        Popover {
            positions: vec![PopoverPlacement {
                side,
                align: PopoverAlign::Center,
                gap,
            }],
            window_margin: 0.,
        }
    }
}

/// Keeps a [`WorldAnchor`]'s node shown in the planning view, for a target that is drawn there.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ShownWhilePlanning;

/// The UI nodes anchored to this entity.
#[derive(Component, Debug)]
#[relationship_target(relationship = WorldAnchor, linked_spawn)]
pub struct AnchoredNodes(Vec<Entity>);

/// Finds each [`WorldAnchor`]'s point.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct WorldAnchorSystems;

pub(crate) struct WorldAnchorPlugin;

impl Plugin for WorldAnchorPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            PostUpdate,
            WorldAnchorSystems
                .after(TransformSystems::Propagate)
                .after(CameraUpdateSystems)
                .before(UiSystems::Layout),
        )
        .add_systems(PostUpdate, anchor_to_world.in_set(WorldAnchorSystems));
    }
}

fn anchor_to_world(
    camera: Single<(&Camera, &GlobalTransform), With<PrimaryCamera>>,
    targets: Query<&GlobalTransform>,
    viewpoint: Res<Viewpoint>,
    ui_scale: Res<UiScale>,
    mut nodes: Query<(
        &WorldAnchor,
        Has<ShownWhilePlanning>,
        &mut PopoverAnchor,
        &mut Visibility,
    )>,
) {
    let (camera, camera_transform) = *camera;
    let viewport = camera.logical_viewport_rect();
    for (anchor, while_planning, mut popover_anchor, mut visibility) in &mut nodes {
        // In logical pixels from the window's top left; a popover's point is after `UiScale`.
        let point = targets
            .get(anchor.target)
            .ok()
            .filter(|_| while_planning || !viewpoint.is_planning())
            .and_then(|target| {
                let point = target.translation() + anchor.offset;
                camera.world_to_viewport(camera_transform, point).ok()
            })
            .filter(|point| viewport.is_some_and(|viewport| viewport.contains(*point)));
        let Some(point) = point else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        popover_anchor.set_if_neq(PopoverAnchor::Point(point / ui_scale.0));
    }
}
