//! Routes bent around the actors standing near them (R86): after the funnel pulls a stretch of
//! route taut, a stretch passing within an actor's ring is bent around it, on the circle's
//! tangents, keeping a margin of personal space where there is room for one.

use std::f32::consts::{PI, TAU};

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use crate::{
    agent::AGENT_HEIGHT,
    route::{across, along, height_at, polygon_points, same, seam_crossings, side, turns, EPSILON},
    NavEdge, PrecinctMesh, RouteActor,
};

/// How far into a ring a segment may graze before it is bent, in meters, so that bends around
/// neighbours do not bend each other again by millimetres.
const GRAZE: f32 = 0.02;

/// How much the margin shrinks at a time where there is no room for it, in meters.
const MARGIN_STEP: f32 = 0.1;

/// The most times a stretch is checked again after a bend.
const MAX_PASSES: usize = 16;

/// The most polygons laying one stretch on the mesh crosses before it gives up.
const MAX_STEPS: usize = 1024;

/// The widest angle of the circle one corner of a bend covers.
const ARC_STEP: f32 = PI / 4.;

/// Standing actors whose rings overlap, bent around as one circle enclosing them.
#[derive(Debug, Clone)]
pub(crate) struct Group {
    centre: Vec2,
    level: f32,
    /// How far the members' bodies reach from the centre.
    reach: f32,
    /// The margin the stretch keeps from them, shrunk where there is no room.
    margin: f32,
    /// No bend fits, or the stretch starts or ends against them: left straight.
    given_up: bool,
}

/// The actors in groups, two in one where their circles, with the full margin, overlap: at first
/// each actor's own, then each group's enclosing its members, until none overlap, since a group is
/// bent around as its enclosing circle.
pub(crate) fn groups(actors: &[RouteActor], agent_radius: f32, margin: f32) -> Vec<Group> {
    let enclosing = |members: &[&RouteActor]| {
        let count = members.len() as f32;
        let centre = members.iter().map(|a| a.position.xz()).sum::<Vec2>() / count;
        Group {
            centre,
            level: members.iter().map(|a| a.position.y).sum::<f32>() / count,
            reach: members
                .iter()
                .map(|a| a.position.xz().distance(centre) + a.radius)
                .fold(0., f32::max),
            margin,
            given_up: false,
        }
    };
    let mut sets: Vec<Vec<&RouteActor>> = actors.iter().map(|a| vec![a]).collect();
    let mut groups: Vec<Group> = sets.iter().map(|m| enclosing(m)).collect();
    let ring = |g: &Group| g.reach + agent_radius + margin;
    'merging: loop {
        for i in 0..groups.len() {
            for j in i + 1..groups.len() {
                let (a, b) = (&groups[i], &groups[j]);
                let near = a.centre.distance(b.centre) < ring(a) + ring(b);
                if near && (a.level - b.level).abs() <= AGENT_HEIGHT {
                    let merged = sets.swap_remove(j);
                    sets[i].extend(merged);
                    groups.swap_remove(j);
                    groups[i] = enclosing(&sets[i]);
                    continue 'merging;
                }
            }
        }
        break groups;
    }
}

/// How far the segment from `s` to `e` comes to `c`.
fn distance_to(s: Vec2, e: Vec2, c: Vec2) -> f32 {
    let d = e - s;
    let t = (c - s).dot(d) / d.length_squared().max(EPSILON * EPSILON);
    (s + d * t.clamp(0., 1.)).distance(c)
}

/// The corners of the bend from `s` to `e` around the circle at `c` of radius `r`, turning one
/// way round it for a `turn` of 1 and the other for -1: a polygon
/// drawn around the circle from the tangent from `s` to the tangent to `e`, so every segment
/// keeps outside it. `None` where either end is inside the circle, or the bend would go more than
/// halfway round.
fn bend_around(s: Vec2, e: Vec2, c: Vec2, r: f32, turn: f32) -> Option<Vec<Vec2>> {
    let tangents = |p: Vec2| {
        let d = p.distance(c);
        (d > r).then(|| {
            let (phi, a) = ((p - c).to_angle(), (r / d).acos());
            [phi + a, phi - a]
        })
    };
    // The way round the circle at angle `t`.
    let heading = |t: f32| Vec2::new(-t.sin(), t.cos()) * turn;
    let on = |t: f32| c + Vec2::from_angle(t) * r;
    let a1 = tangents(s)?
        .into_iter()
        .find(|&t| (on(t) - s).dot(heading(t)) > 0.)?;
    let a2 = tangents(e)?
        .into_iter()
        .find(|&t| (e - on(t)).dot(heading(t)) > 0.)?;
    let sweep = if turn > 0. {
        (a2 - a1).rem_euclid(TAU)
    } else {
        -(a1 - a2).rem_euclid(TAU)
    };
    // More than halfway round is a loop about the actor, not a way past it.
    if sweep.abs() > PI {
        return None;
    }
    let n = (sweep.abs() / ARC_STEP - 1e-4).ceil().max(1.);
    let step = sweep / n;
    let out = r / (step / 2.).cos();
    Some(
        (0..n as usize)
            .map(|k| c + Vec2::from_angle(a1 + step * (k as f32 + 0.5)) * out)
            .collect(),
    )
}

fn length(points: &[Vec3]) -> f32 {
    points
        .windows(2)
        .map(|w| w[0].xz().distance(w[1].xz()))
        .sum()
}

/// `points`, a stretch of route from one stop to the next, bent around `groups`: where a segment
/// enters a group's ring, the run from the last turn outside the ring to the first after it is
/// bent the shorter way round that `lay` puts on the mesh, the margin shrinking where neither
/// fits; turns inside the ring are dropped, the stretch's ends never. A stretch that starts or ends
/// against a group, or has no room past it even without a margin, is left straight there, for the
/// push between actors. `lay` puts a stretch's turns on the mesh, as its waypoints, or fails.
pub(crate) fn bend_stretch(
    points: Vec<Vec3>,
    groups: &[Group],
    agent_radius: f32,
    lay: impl Fn(&[Vec3]) -> Option<Vec<Vec3>>,
) -> Vec<Vec3> {
    if groups.is_empty() || points.len() < 2 {
        return points;
    }
    let mut turns = turns(&points);
    let mut groups = groups.to_vec();
    let mut laid = None;
    for _ in 0..MAX_PASSES {
        let mut changed = false;
        for group in groups.iter_mut().filter(|g| !g.given_up) {
            let (centre, level, reach) = (group.centre, group.level, group.reach);
            let ring = |margin: f32| reach + agent_radius + margin;
            let enters = |a: Vec3, b: Vec3, r: f32| {
                let level_with =
                    (a.y - level).abs() <= AGENT_HEIGHT || (b.y - level).abs() <= AGENT_HEIGHT;
                level_with && distance_to(a.xz(), b.xz(), centre) < r - GRAZE
            };
            let inside = |p: Vec3, r: f32| p.xz().distance(centre) < r;
            let Some(i) =
                (0..turns.len() - 1).find(|&k| enters(turns[k], turns[k + 1], ring(group.margin)))
            else {
                continue;
            };
            let (mut i0, mut j1) = (i, i + 1);
            while i0 > 0 && inside(turns[i0], ring(group.margin)) {
                i0 -= 1;
            }
            while j1 < turns.len() - 1 && inside(turns[j1], ring(group.margin)) {
                j1 += 1;
            }
            let (s, e) = (turns[i0], turns[j1]);
            let mut margin = group.margin;
            let mut settled = false;
            loop {
                let r = ring(margin);
                if !inside(s, r) && !inside(e, r) {
                    if (i0..j1).all(|k| !enters(turns[k], turns[k + 1], r)) {
                        settled = true;
                        break;
                    }
                    let mut best: Option<(f32, Vec<Vec3>, Vec<Vec3>)> = None;
                    for turn in [1., -1.] {
                        let Some(corners) = bend_around(s.xz(), e.xz(), centre, r, turn) else {
                            continue;
                        };
                        let parts = corners.len() as f32 + 1.;
                        let mut candidate = turns[..=i0].to_vec();
                        candidate.extend(corners.iter().enumerate().map(|(k, c)| {
                            let y = s.y + (e.y - s.y) * (k as f32 + 1.) / parts;
                            Vec3::new(c.x, y, c.y)
                        }));
                        candidate.extend_from_slice(&turns[j1..]);
                        let long = length(&candidate);
                        if best.as_ref().is_some_and(|b| b.0 <= long) {
                            continue;
                        }
                        if let Some(waypoints) = lay(&candidate) {
                            best = Some((long, candidate, waypoints));
                        }
                    }
                    if let Some((_, candidate, waypoints)) = best {
                        turns = candidate;
                        laid = Some(waypoints);
                        settled = true;
                        changed = true;
                        break;
                    }
                }
                if margin <= 0. {
                    break;
                }
                margin = (margin - MARGIN_STEP).max(0.);
            }
            group.margin = margin;
            group.given_up = !settled;
            if changed {
                break;
            }
        }
        if !changed {
            break;
        }
    }
    laid.unwrap_or(points)
}

/// `turns` laid on the mesh from the polygon `start` of the precinct it names, which the first
/// turn lies on: the turns, with a point wherever a segment crosses from one polygon to the next,
/// at the mesh's height. `None` where a segment leaves the mesh, or enters a polygon `enterable`
/// refuses.
pub(crate) fn lay<'m>(
    meshes: &impl Fn(IVec2) -> PrecinctMesh<'m>,
    enterable: &impl Fn(IVec2, u32) -> bool,
    start: (IVec2, u32),
    turns: &[Vec3],
) -> Option<Vec<Vec3>> {
    let mesh = |coords| match meshes(coords) {
        PrecinctMesh::Ready(mesh) => Some(mesh),
        _ => None,
    };
    let (mut coords, mut polygon) = start;
    let mut here = turns.first()?.xz();
    let mut out = vec![turns[0]];
    let mut steps = 0;
    let mut found = Vec::new();
    for target in &turns[1..] {
        let goal = target.xz();
        loop {
            steps += 1;
            if steps > MAX_STEPS {
                return None;
            }
            let this = mesh(coords)?;
            let points = polygon_points(this, coords, polygon);
            let n = points.len();
            let edge = |i: usize| (points[i], points[(i + 1) % n]);
            if (0..n).all(|i| side(edge(i).0.xz(), edge(i).1.xz(), goal) >= -EPSILON) {
                let point = Vec3::new(goal.x, height_at(&points, goal), goal.y);
                if !out.last().is_some_and(|&last| same(last, point)) {
                    out.push(point);
                }
                here = goal;
                break;
            }
            // The edge the segment leaves by: the first it crosses outward, where it crosses
            // within the edge, since edges in line share their line. Through a corner, an edge
            // into a polygon rather than a wall.
            let edges = &this.polygons[polygon as usize].edges;
            let leaving: Vec<(f32, usize)> = (0..n)
                .filter_map(|i| {
                    let (p, q) = edge(i);
                    let (from, to) = (side(p.xz(), q.xz(), here), side(p.xz(), q.xz(), goal));
                    if to >= -EPSILON || from <= to {
                        return None;
                    }
                    let t = from.max(0.) / (from - to);
                    let pq = q.xz() - p.xz();
                    let length = pq.length().max(EPSILON);
                    let u = (here.lerp(goal, t) - p.xz()).dot(pq) / (length * length);
                    let slack = EPSILON / length;
                    (-slack..=1. + slack).contains(&u).then_some((t, i))
                })
                .collect();
            let first = leaving.iter().map(|l| l.0).fold(f32::INFINITY, f32::min);
            let (t, i) = leaving
                .iter()
                .filter(|l| l.0 <= first + EPSILON)
                .min_by_key(|l| edges[l.1] == NavEdge::Wall)
                .copied()?;
            let (p, q) = edge(i);
            let x = here.lerp(goal, t.clamp(0., 1.));
            let pq = q.xz() - p.xz();
            let u = ((x - p.xz()).dot(pq) / pq.length_squared().max(EPSILON)).clamp(0., 1.);
            let crossing = p.lerp(q, u);
            let next = match this.polygons[polygon as usize].edges[i] {
                NavEdge::Wall => return None,
                NavEdge::Neighbor(other) => (coords, other),
                NavEdge::Boundary(side) => {
                    let (offset, facing) = across(side);
                    let beyond = coords + offset;
                    found.clear();
                    seam_crossings(mesh(beyond)?, beyond, facing, p, q, &mut found);
                    let at = along(facing, crossing);
                    let into = found.iter().find(|c| {
                        let (a, b) = (along(facing, c.right), along(facing, c.left));
                        at >= a.min(b) - EPSILON && at <= a.max(b) + EPSILON
                    })?;
                    (into.coords, into.polygon)
                }
            };
            if !enterable(next.0, next.1) {
                return None;
            }
            if !out.last().is_some_and(|&last| same(last, crossing)) {
                out.push(crossing);
            }
            here = x;
            (coords, polygon) = next;
        }
    }
    Some(out)
}
