//! Standing actors in a route's way (R86): each is costed per query, where the search would pass
//! between it and the mesh's edge too close for the agent to get by, rather than cut out of the
//! mesh. Moving actors are left to the push between actors.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use crate::{
    agent::AGENT_HEIGHT,
    route::{across, closest_point, cross, polygon_points, precinct_at, EPSILON},
    NavCosts, NavEdge, PrecinctMesh,
};

/// An actor standing where a route may pass: its feet and its radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RouteActor {
    pub position: Vec3,
    pub radius: f32,
    /// Holding its ground, as a guard blocking a door: no route squeezes past it.
    pub immovable: bool,
}

/// A standing actor as the search sees it: where it stands, and its spokes, the points where the
/// agent's way past it is shut, each the nearest point on the mesh's edge closer to the actor than
/// their radii together. A step that crosses a spoke, from the actor to its point, squeezes past
/// the actor, and pays its toll.
pub(crate) struct Barrier {
    position: Vec3,
    spokes: Vec<Vec2>,
    toll: f32,
}

/// The barriers of the standing actors whose reach overlaps `bounds`, for an agent of
/// `agent_radius`. The mesh's edge is a wall, a seam to no precinct, or an edge into ground the
/// query may not cross. A seam to a precinct whose mesh is not built yet is taken as open.
pub(crate) fn barriers<'m>(
    meshes: &impl Fn(IVec2) -> PrecinctMesh<'m>,
    actors: &[RouteActor],
    agent_radius: f32,
    costs: &NavCosts,
    bounds: (Vec2, Vec2),
) -> Vec<Barrier> {
    let mut barriers = Vec::new();
    for &actor in actors {
        let reach = actor.radius + agent_radius;
        let p = actor.position.xz();
        if (p + reach).cmplt(bounds.0).any() || (p - reach).cmpgt(bounds.1).any() {
            continue;
        }
        let mut spokes = Vec::new();
        let (low, high) = (precinct_at(p - reach), precinct_at(p + reach));
        for z in low.y..=high.y {
            for x in low.x..=high.x {
                let coords = IVec2::new(x, z);
                let PrecinctMesh::Ready(mesh) = meshes(coords) else {
                    continue;
                };
                for (index, polygon) in mesh.polygons.iter().enumerate() {
                    let points = polygon_points(mesh, coords, index as u32);
                    let near = closest_point(&points, actor.position);
                    if near.xz().distance(p) >= reach
                        || (near.y - actor.position.y).abs() > AGENT_HEIGHT
                    {
                        continue;
                    }
                    let n = points.len();
                    for (i, edge) in polygon.edges.iter().enumerate() {
                        let edge_of_mesh = match *edge {
                            NavEdge::Wall => true,
                            NavEdge::Neighbor(other) => {
                                !costs.of(mesh.polygons[other as usize].area).is_finite()
                            }
                            NavEdge::Boundary(side) => {
                                let (offset, _) = across(side);
                                matches!(meshes(coords + offset), PrecinctMesh::Missing)
                            }
                        };
                        if !edge_of_mesh {
                            continue;
                        }
                        let (a, b) = (points[i].xz(), points[(i + 1) % n].xz());
                        let ab = b - a;
                        let t = ((p - a).dot(ab) / ab.length_squared().max(EPSILON)).clamp(0., 1.);
                        let touch = a + ab * t;
                        if touch.distance(p) < reach {
                            spokes.push(touch);
                        }
                    }
                }
            }
        }
        if !spokes.is_empty() {
            barriers.push(Barrier {
                position: actor.position,
                spokes,
                toll: if actor.immovable {
                    f32::INFINITY
                } else {
                    costs.squeeze_past
                },
            });
        }
    }
    barriers
}

/// Whether the segments `a`-`b` and `c`-`d` cross, seen from above: strictly, so that a step
/// ending on a spoke, or running along one, does not.
fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (ab, cd) = (b - a, d - c);
    let (sc, sd) = (cross(ab, c - a), cross(ab, d - a));
    let (sa, sb) = (cross(cd, a - c), cross(cd, b - c));
    sc * sd < 0. && sa * sb < 0.
}

/// Whether `p` lies on the segment `a`-`b` short of its ends, seen from above.
fn within(p: Vec2, a: Vec2, b: Vec2) -> bool {
    let ab = b - a;
    let length = ab.length();
    if length < EPSILON {
        return false;
    }
    let t = (p - a).dot(ab) / (length * length);
    let tolerance = EPSILON / length;
    t > tolerance && t < 1. - tolerance && cross(ab, p - a).abs() / length < EPSILON
}

/// What a step from `from` to `to` pays the barriers it passes, each once: through an actor's
/// spot, or across one of its spokes. A step ending at the actor, as one walking up to it to talk,
/// passes none of it.
pub(crate) fn tolls(barriers: &[Barrier], from: Vec3, to: Vec3) -> f32 {
    let (a, b) = (from.xz(), to.xz());
    barriers
        .iter()
        .filter(|barrier| {
            let level = barrier.position.y;
            (from.y - level).abs() <= AGENT_HEIGHT || (to.y - level).abs() <= AGENT_HEIGHT
        })
        .filter(|barrier| {
            let p = barrier.position.xz();
            within(p, a, b) || barrier.spokes.iter().any(|&q| crosses(a, b, p, q))
        })
        .map(|barrier| barrier.toll)
        .sum()
}
