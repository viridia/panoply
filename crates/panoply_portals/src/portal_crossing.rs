//! Crossing a portal: whether a step passes through an aperture, and where it comes out.
//!
//! A crossing moves by the vector the portal camera is moved by ([`portal_offset`]), so what the
//! aperture showed stays put on screen. The ends of a pair may be placed out of line, though, and
//! one who lands short of the far aperture is behind it: turning back they never pass through it,
//! and through a two-sided one they are sent on again. So the landing is moved past the far
//! aperture where it falls short, and by no more than that.

use bevy::{camera::visibility::RenderLayers, ecs::system::SystemParam, prelude::*};
use panoply_core::Realm;
use panoply_scenery::scenery_element::SceneryElement;

use crate::{aperture_transform, Portal, PortalSide, PortalTarget};

/// How far past the far aperture's plane a crossing lands at least, in m: beyond the rounding of
/// positions a few kilometers from the origin.
const LANDING_CLEARANCE: f32 = 0.01;

/// A correction over this, in m, is a pair placed out of line, not rounding.
const MISALIGNED: f32 = 0.02;

/// How near a portal's target the center of an aperture is, in m, to be its far end.
const FAR_END_DISTANCE: f32 = 1.0;

/// How nearly parallel two apertures are to be a pair: the cosine of the angle between them.
const FAR_END_PARALLEL: f32 = 0.9;

/// How nearly parallel two apertures are to look right as a pair, about 2.5°: stricter than
/// `FAR_END_PARALLEL`, which only finds the far end of a pair placed badly.
const PAIR_PARALLEL: f32 = 0.999;

/// Where crossing a portal leads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortalCrossing {
    pub realm: Entity,
    /// From the near aperture to the far one: how far the view moves.
    pub offset: Vec3,
    /// How much further the one crossing moves, to land past the far aperture. Zero, or all but,
    /// for a pair in line.
    pub correction: Vec3,
}

/// The vector from a portal's near aperture to its far one. The target is the ground under the far
/// aperture's center.
pub(crate) fn portal_offset(portal: &Portal, target: &PortalTarget, aperture: &Transform) -> Vec3 {
    target.pos + Vec3::Y * portal.size.y * 0.5 - aperture.translation
}

/// The ground under the center of a portal's aperture: what the portal at its other end has for a
/// target.
pub fn portal_ground(portal: &Portal, aperture: &Transform) -> Vec3 {
    aperture.translation - Vec3::Y * portal.size.y * 0.5
}

/// Whether two apertures, each a portal with where it is, can be a pair: parallel, since a crossing
/// does not turn the one who crosses, and open so that one who comes through either can go back
/// through the other.
pub fn portals_face_alike(a: (&Portal, &Transform), b: (&Portal, &Transform)) -> bool {
    // The ways each can be crossed, as `passes_through` has them.
    let ways = |(portal, aperture): (&Portal, &Transform)| {
        let normal = aperture.rotation * Vec3::Z;
        [
            (portal.side != PortalSide::Back).then_some(normal),
            (portal.side != PortalSide::Front).then_some(-normal),
        ]
    };
    let back = ways(b);
    ways(a)
        .into_iter()
        .flatten()
        .any(|way| back.iter().flatten().any(|b| way.dot(-*b) >= PAIR_PARALLEL))
}

/// The way a step from `from` to `to` passes through the aperture, as a unit vector square to it,
/// or `None` if it does not, or not from an open side. A step that ends on the plane has passed;
/// one that starts on it has not.
fn passes_through(portal: &Portal, aperture: &Transform, from: Vec3, to: Vec3) -> Option<Vec3> {
    let to_local = |point: Vec3| aperture.rotation.inverse() * (point - aperture.translation);
    let (from, to) = (to_local(from), to_local(to));
    let along_normal = if from.z < 0. && to.z >= 0. {
        true
    } else if from.z > 0. && to.z <= 0. {
        false
    } else {
        return None;
    };
    // The front is the side the normal points away from (`faces_viewer`).
    let open = match portal.side {
        PortalSide::Both => true,
        PortalSide::Front => along_normal,
        PortalSide::Back => !along_normal,
    };
    let at = from.lerp(to, from.z / (from.z - to.z)).xy().abs();
    let normal = aperture.rotation * Vec3::Z;
    (open && at.cmple(portal.size * 0.5).all()).then_some(if along_normal {
        normal
    } else {
        -normal
    })
}

/// What moves `landing` past the far aperture's plane, on its way along `direction`; zero if it is
/// past it already.
fn landing_correction(landing: Vec3, direction: Vec3, far_aperture: &Transform) -> Vec3 {
    let past = (landing - far_aperture.translation).dot(direction);
    direction * (LANDING_CLEARANCE - past).max(0.)
}

/// A portal's name in logs and plans: its element's label, or its key without one, or its entity
/// without either.
pub(crate) fn portal_name(element: Entity, scenery: Option<&SceneryElement>) -> String {
    let label = scenery.and_then(|scenery| scenery.label.as_deref());
    match (label, scenery.and_then(|scenery| scenery.iid.key())) {
        (Some(label), _) => label.to_string(),
        (None, Some(key)) => key.to_string(),
        (None, None) => element.to_string(),
    }
}

/// The loaded portals, for testing steps against.
#[derive(SystemParam)]
pub struct PortalCrossings<'w, 's> {
    portals: Query<
        'w,
        's,
        (
            Entity,
            &'static Portal,
            Option<&'static PortalTarget>,
            &'static GlobalTransform,
            &'static RenderLayers,
            Option<&'static SceneryElement>,
        ),
    >,
    realms: Query<'w, 's, (Entity, &'static Realm)>,
}

impl PortalCrossings<'_, '_> {
    /// The crossing a step in `realm` from `from` to `to` makes, if it passes through a portal
    /// with a target.
    pub fn crossing(&self, realm: Entity, from: Vec3, to: Vec3) -> Option<PortalCrossing> {
        if from == to {
            return None;
        }
        let (_, near_realm) = self.realms.get(realm).ok()?;
        for (entity, portal, target, element, layers, scenery) in &self.portals {
            let Some(target) = target.filter(|target| !target.realm.is_empty()) else {
                continue;
            };
            if !layers.intersects(&near_realm.layer) {
                continue;
            }
            let aperture = aperture_transform(portal, element);
            let Some(direction) = passes_through(portal, &aperture, from, to) else {
                continue;
            };
            let Some((far_entity, far_realm)) = self
                .realms
                .iter()
                .find(|(_, realm)| realm.name == target.realm)
            else {
                continue;
            };
            let offset = portal_offset(portal, target, &aperture);
            let far_center = aperture.translation + offset;
            let correction = self
                .far_aperture(entity, far_realm, far_center, direction)
                .map_or(Vec3::ZERO, |far| {
                    landing_correction(to + offset, direction, &far)
                });
            if correction.length() > MISALIGNED {
                warn!(
                    "Portal {}: its target is {:.2} m short of the aperture there",
                    portal_name(entity, scenery),
                    correction.length()
                );
            }
            return Some(PortalCrossing {
                realm: far_entity,
                offset,
                correction,
            });
        }
        None
    }

    /// The aperture at a portal's far end: the nearest to `center` that is square to `direction`,
    /// other than the portal's own.
    fn far_aperture(
        &self,
        near: Entity,
        realm: &Realm,
        center: Vec3,
        direction: Vec3,
    ) -> Option<Transform> {
        self.portals
            .iter()
            .filter(|(entity, _, _, _, layers, _)| {
                *entity != near && layers.intersects(&realm.layer)
            })
            .map(|(_, portal, _, element, _, _)| aperture_transform(portal, element))
            .filter(|far| {
                far.translation.distance(center) <= FAR_END_DISTANCE
                    && (far.rotation * Vec3::Z).dot(direction).abs() >= FAR_END_PARALLEL
            })
            .min_by(|a, b| {
                a.translation
                    .distance_squared(center)
                    .total_cmp(&b.translation.distance_squared(center))
            })
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    /// The height of a body's middle, at which steps are tested.
    const MIDDLE: Vec3 = Vec3::new(0., 0.9, 0.);

    fn portal(side: PortalSide) -> Portal {
        Portal {
            size: Vec2::new(1.8, 1.6),
            offset: Vec3::new(0., 0.8, 0.5),
            side,
            ..default()
        }
    }

    /// The aperture of `portal` on an element at the origin: its center at (0, 0.8, 0.5), its
    /// normal +x.
    fn aperture(portal: &Portal) -> Transform {
        aperture_transform(portal, &GlobalTransform::IDENTITY)
    }

    fn passes(side: PortalSide, from: Vec3, to: Vec3) -> Option<Vec3> {
        let portal = portal(side);
        passes_through(&portal, &aperture(&portal), from, to)
    }

    #[test]
    fn a_step_through_the_aperture_passes_from_its_open_side() {
        let west = Vec3::new(-0.1, 0.9, 0.5);
        let east = Vec3::new(0.1, 0.9, 0.5);
        let near = |way: Option<Vec3>, to: Vec3| way.is_some_and(|way| way.distance(to) < 1e-5);
        assert!(near(passes(PortalSide::Front, west, east), Vec3::X));
        assert!(near(passes(PortalSide::Back, east, west), Vec3::NEG_X));
        assert!(near(passes(PortalSide::Both, west, east), Vec3::X));
        assert!(near(passes(PortalSide::Both, east, west), Vec3::NEG_X));
        assert_eq!(passes(PortalSide::Front, east, west), None);
        assert_eq!(passes(PortalSide::Back, west, east), None);
    }

    #[test]
    fn a_step_that_misses_the_aperture_does_not_pass() {
        let step = |from: Vec3, to: Vec3| passes(PortalSide::Both, from, to);
        // Beside it, over it, short of it, and along it.
        assert_eq!(
            step(Vec3::new(-0.1, 0.9, 1.5), Vec3::new(0.1, 0.9, 1.5)),
            None
        );
        assert_eq!(
            step(Vec3::new(-0.1, 1.7, 0.5), Vec3::new(0.1, 1.7, 0.5)),
            None
        );
        assert_eq!(
            step(Vec3::new(-0.3, 0.9, 0.5), Vec3::new(-0.1, 0.9, 0.5)),
            None
        );
        assert_eq!(
            step(Vec3::new(-0.1, 0.9, 0.2), Vec3::new(-0.1, 0.9, 0.8)),
            None
        );
    }

    /// A pair is open back the way it was crossed: a one-sided portal's pair is turned half about,
    /// or open from its other side, as a cave's entrance and exit are.
    #[test]
    fn a_pair_faces_alike_if_it_can_be_crossed_back() {
        use PortalSide::{Back, Both, Front};
        let alike = |a: PortalSide, b: PortalSide, degrees: f32| {
            let turned = Transform::from_rotation(Quat::from_rotation_y(degrees.to_radians()));
            let (a, b) = (portal(a), portal(b));
            portals_face_alike((&a, &aperture(&a)), (&b, &(turned * aperture(&b))))
        };
        assert!(alike(Front, Front, 180.));
        assert!(!alike(Front, Front, 0.));
        assert!(alike(Front, Back, 0.));
        assert!(!alike(Front, Back, 180.));
        assert!(alike(Both, Both, 0.) && alike(Both, Both, 180.));
        assert!(!alike(Both, Both, 90.) && !alike(Front, Front, 170.));
    }

    /// A portal whose target is the ground under another's aperture leads to that aperture, whether
    /// or not they are the same height.
    #[test]
    fn a_target_on_the_ground_leads_to_the_far_aperture() {
        let near = portal(PortalSide::Both);
        let far = Portal {
            size: Vec2::new(1.8, 2.),
            offset: Vec3::new(0., 1., 0.5),
            ..near.clone()
        };
        let far_aperture = Transform::from_xyz(100., 3., 0.) * aperture(&far);
        let target = PortalTarget {
            realm: "far".into(),
            pos: portal_ground(&far, &far_aperture),
        };
        let landed = aperture(&near).translation + portal_offset(&near, &target, &aperture(&near));
        let lower = Vec3::Y * (far.size.y - near.size.y) * 0.5;
        assert!(landed.distance(far_aperture.translation - lower) < 1e-4);
    }

    /// Two realms and a pair of portals between them, each passed through eastward from the first
    /// realm: apertures over z = 0, at x = 0 in the first and `FAR_X` in the second. Each target
    /// is `short` of the other's aperture, on the way to it. The far one turns half about if
    /// `turned`, as a one-sided pair is, so that each opens the way back from the other.
    struct Pair {
        world: World,
        near: Entity,
        far: Entity,
    }

    const FAR_X: f32 = 1000.;

    impl Pair {
        fn new(side: PortalSide, short: f32, turned: bool) -> Self {
            let mut world = World::new();
            let near = world.spawn(Realm::new("near", 1)).id();
            let far = world.spawn(Realm::new("far", 2)).id();
            let portal = Portal {
                offset: Vec3::Y * 0.8,
                ..portal(side)
            };
            let target = |realm: &str, x: f32| PortalTarget {
                realm: realm.to_string(),
                pos: Vec3::new(x, 0., 0.),
            };
            world.spawn((
                portal.clone(),
                target("far", FAR_X - short),
                GlobalTransform::IDENTITY,
                RenderLayers::layer(1),
            ));
            let turn = if turned { std::f32::consts::PI } else { 0. };
            world.spawn((
                portal,
                target("near", short),
                GlobalTransform::from(
                    Transform::from_xyz(FAR_X, 0., 0.).with_rotation(Quat::from_rotation_y(turn)),
                ),
                RenderLayers::layer(2),
            ));
            Self { world, near, far }
        }

        /// Takes a step of `x` m from `at`, crossing if it does.
        fn step(&mut self, at: (Entity, Vec3), x: f32) -> (Entity, Vec3) {
            let (realm, from) = at;
            let to = from + Vec3::X * x;
            let crossing = self
                .world
                .run_system_once(move |portals: PortalCrossings| portals.crossing(realm, from, to))
                .unwrap();
            crossing.map_or((realm, to), |crossing| {
                (crossing.realm, to + crossing.offset + crossing.correction)
            })
        }
    }

    /// Whichever way a pair is out of line, and in line too: one who walks on after crossing stays
    /// in the far realm, and one who turns back at once returns.
    #[test]
    fn a_crossing_holds_and_can_be_undone() {
        for (side, turned) in [(PortalSide::Front, true), (PortalSide::Both, false)] {
            for short in [-0.2, 0., 0.2] {
                let mut pair = Pair::new(side, short, turned);
                let (near, far) = (pair.near, pair.far);
                let crossed = pair.step((near, MIDDLE - Vec3::X * 0.02), 0.04);
                assert_eq!(crossed.0, far, "{side:?} {short}");
                assert!(crossed.1.x > FAR_X, "{side:?} {short}: {crossed:?}");

                let mut on = crossed;
                for _ in 0..20 {
                    on = pair.step(on, 0.04);
                    assert_eq!(on.0, far, "{side:?} {short}");
                }

                let mut back = crossed;
                for _ in 0..20 {
                    back = pair.step(back, -0.04);
                }
                assert_eq!(back.0, near, "{side:?} {short}");
                assert!(back.1.x < 0., "{side:?} {short}: {back:?}");
            }
        }
    }

    /// In line, a crossing keeps the offset through the portal, all but the clearance.
    #[test]
    fn a_pair_in_line_is_not_corrected() {
        let mut pair = Pair::new(PortalSide::Both, 0., false);
        let near = pair.near;
        let from = Vec3::new(-0.02, 0.9, 0.3);
        let crossing = pair
            .world
            .run_system_once(move |portals: PortalCrossings| {
                portals.crossing(near, from, from + Vec3::X * 0.04)
            })
            .unwrap()
            .unwrap();
        assert!(crossing.offset.distance(Vec3::X * FAR_X) < 1e-3);
        assert_eq!(crossing.correction, Vec3::ZERO);
    }
}
