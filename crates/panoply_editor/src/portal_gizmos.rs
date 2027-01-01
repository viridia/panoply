//! The Show menu's Portals: each portal's aperture in the viewpoint's realm, outlined, with an
//! arrow for each side it is open from, pointing the way it is looked through; and, for a portal
//! into the same realm, its far aperture. Bright while its far end is drawn (`PortalView`). A
//! placing tool's preview shows its portal, bright, whatever the menu says ([`PreviewPortal`]): a
//! cave entrance's front and back look alike, and it has no far end until after it is placed. So is
//! the ghost of a portal waiting to be connected (`portal_connect`).

use bevy::{camera::visibility::RenderLayers, color::palettes::css, prelude::*};
use panoply_core::{GameMode, Realm, Viewpoint, PORTAL_APERTURE_LAYER};
use panoply_portals::{
    aperture_transform, portal_ground, Portal, PortalSide, PortalTarget, PortalView,
};

use crate::{debug_views::DebugViews, portal_connect::PendingPortal};

/// Gizmos for portals, on the apertures' layer, which only the primary camera renders, so they
/// stay out of the portal cameras' views.
#[derive(GizmoConfigGroup, Reflect, Default)]
struct PortalGizmos;

/// On a placing tool's preview element: its portal, if it has one, is drawn while it is visible.
#[derive(Component)]
pub(crate) struct PreviewPortal;

pub struct PortalGizmosPlugin;

impl Plugin for PortalGizmosPlugin {
    fn build(&self, app: &mut App) {
        app.insert_gizmo_config(
            PortalGizmos,
            GizmoConfig {
                render_layers: RenderLayers::layer(PORTAL_APERTURE_LAYER),
                // Over everything: an aperture is usually larger than its doorway, whose frame
                // would hide the outline, and it is judged against that frame.
                depth_bias: -1.,
                ..default()
            },
        )
        .add_systems(
            Update,
            (
                draw_portals,
                draw_pending_portal.run_if(in_state(GameMode::Edit)),
            ),
        );
    }
}

/// How far the line of the pending portal's ground reaches past its opening on each side, in m.
const GROUND_LINE_MARGIN: f32 = 1.;

/// The portal waiting to be connected, as a ghost at its own coordinates while the view is in
/// another realm, to build its other end around: its opening, an arrow for each side it is open
/// from, and the line where the plane of the opening meets its ground.
fn draw_pending_portal(
    pending: Res<PendingPortal>,
    viewpoint: Res<Viewpoint>,
    q_realms: Query<&Realm>,
    mut gizmos: Gizmos<PortalGizmos>,
) {
    let (Some(end), Some(realm)) = (
        &pending.0,
        viewpoint.realm.and_then(|realm| q_realms.get(realm).ok()),
    ) else {
        return;
    };
    if end.realm == realm.name {
        return;
    }
    let (portal, aperture) = (&end.portal, &end.aperture);
    draw_aperture(
        &mut gizmos,
        portal,
        aperture,
        (css::ORCHID, css::GOLD, css::AQUAMARINE),
    );
    let ground = portal_ground(portal, aperture);
    let along = aperture.rotation * Vec3::X * (portal.size.x * 0.5 + GROUND_LINE_MARGIN);
    gizmos.line(ground - along, ground + along, css::ORCHID);
}

/// A portal's opening outlined, with an arrow for each side it is open from: the colors of the
/// outline, the front's arrow and the back's.
fn draw_aperture(
    gizmos: &mut Gizmos<PortalGizmos>,
    portal: &Portal,
    aperture: &Transform,
    (outline, front, back): (Srgba, Srgba, Srgba),
) {
    let center = aperture.translation;
    gizmos.rect(
        Isometry3d::new(center, aperture.rotation),
        portal.size,
        outline,
    );
    let normal = aperture.rotation * Vec3::Z;
    if portal.side != PortalSide::Back {
        gizmos.arrow(center, center + normal, front);
    }
    if portal.side != PortalSide::Front {
        gizmos.arrow(center, center - normal, back);
    }
}

fn draw_portals(
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    q_realms: Query<&Realm>,
    q_portals: Query<(
        &Portal,
        Option<&PortalTarget>,
        &GlobalTransform,
        &RenderLayers,
        &InheritedVisibility,
        Has<PortalView>,
        Has<PreviewPortal>,
    )>,
    mut gizmos: Gizmos<PortalGizmos>,
) {
    let Some(realm) = viewpoint.realm.and_then(|realm| q_realms.get(realm).ok()) else {
        return;
    };
    for (portal, target, element, layers, visibility, in_view, preview) in q_portals.iter() {
        let shown = if preview {
            visibility.get()
        } else {
            views.portals
        };
        if !shown || !layers.intersects(&realm.layer) {
            continue;
        }
        let aperture = aperture_transform(portal, element);
        let colors = if in_view || preview {
            (css::GOLD, css::GOLD, css::AQUAMARINE)
        } else {
            (css::GRAY, css::DIM_GRAY, css::DIM_GRAY)
        };
        draw_aperture(&mut gizmos, portal, &aperture, colors);
        if let Some(target) = target.filter(|target| target.realm == realm.name) {
            let far = target.pos + Vec3::Y * portal.size.y * 0.5;
            gizmos.rect(
                Isometry3d::new(far, aperture.rotation),
                portal.size,
                css::ORCHID,
            );
        }
    }
}
