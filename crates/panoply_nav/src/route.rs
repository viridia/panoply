//! Routes across the joined precinct meshes: an A* search over their polygons, one node per
//! polygon, then a funnel pass that pulls the route taut through the edges it crosses. Where the
//! goal cannot be reached, the route ends at the nearest point that can.

use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap},
};

use bevy::{
    ecs::system::SystemParam,
    math::{IVec2, Vec2, Vec3, Vec3Swizzles},
    prelude::*,
};
use panoply_core::metrics::PRECINCT_SIZE_F;
use panoply_scenery::{precinct::Precinct, Door, DoorState, LockState, SceneryMarks};
use thiserror::Error;

use crate::{
    bend::{bend_stretch, groups, lay},
    blockers::{barriers, tolls, RouteActor},
    NavAreaKind, NavEdge, NavMesh, PrecinctNavMesh, PrecinctSide,
};

/// How far the start may be from the mesh, in meters: an actor stands on it, give or take its
/// footing on a slope or a ledge.
const START_TOLERANCE: f32 = 1.;

/// How far off the mesh a goal is still taken to be on it: a ground click lands a few
/// centimetres off the mesh, or in the band along a wall the mesh leaves for the agent's radius.
const ARRIVAL_TOLERANCE: f32 = 0.5;

/// How far beyond the start and goal the search looks, on each side (faery's planner radius).
const SEARCH_MARGIN: f32 = 16.;

/// The most polygons one search expands.
const MAX_EXPANDED: usize = 4096;

/// Lengths and areas below this are none.
pub(crate) const EPSILON: f32 = 1e-4;

/// What crossing each kind of area costs per meter, [`f32::INFINITY`] where a route may not go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavCosts {
    pub walkable: f32,
    pub door: f32,
    pub path: f32,
    pub portal: f32,
    /// What opening a shut door on the way costs, once, as meters walked.
    pub shut_door: f32,
    /// What squeezing past a standing actor costs, once, as meters walked: the longest detour a
    /// route takes to keep out of its way, as manners, not strength.
    pub squeeze_past: f32,
    /// How far, in meters, a route keeps from standing actors beyond touching, where it has room
    /// to (R23).
    pub personal_space: f32,
}

impl Default for NavCosts {
    /// Footpaths at half price, as faery's routes preferred them, and a shut door a meter's walk,
    /// as faery's; portals closed (TODO(PAN16k): open to the player).
    fn default() -> Self {
        Self {
            walkable: 1.,
            door: 1.,
            path: 0.5,
            portal: f32::INFINITY,
            shut_door: 1.,
            squeeze_past: 4.,
            personal_space: 0.3,
        }
    }
}

/// What a route may do at a door, as the door is when the route is asked for: a door does not
/// change during one search.
#[derive(Debug, Clone, PartialEq)]
pub enum DoorPassage {
    /// Open: crossed as any floor.
    Open,
    /// Shut, and the route opens it, from the one of its use marks on the near side, and shuts
    /// it behind from the one on the far side. Its marks are in world coordinates.
    Openable { marks: Vec<Vec3> },
    /// Shut, and the route may not open it: locked, or not for routes to open.
    Shut,
}

/// A shut door a route opens: the waypoint it is opened from, and the one it is shut from behind,
/// if the route goes on past it and the door has a mark there.
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct RouteDoor {
    pub door: Entity,
    pub near: usize,
    pub far: Option<usize>,
}

/// What an actor does at the end of a leg of its route.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
pub struct DoorStop {
    pub door: Entity,
    /// True to open the door, false to shut it.
    pub open: bool,
}

/// A stretch of a route between door stops: its turns, then the stop at its end, if any.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteLeg {
    pub turns: Vec<Vec3>,
    pub then: Option<DoorStop>,
}

impl NavCosts {
    pub fn of(&self, area: NavAreaKind) -> f32 {
        match area {
            NavAreaKind::Walkable => self.walkable,
            NavAreaKind::Door => self.door,
            NavAreaKind::Path => self.path,
            NavAreaKind::Portal => self.portal,
        }
    }

    /// The cheapest cost of an area a route may cross, which the search's estimate is scaled by
    /// so that it never overestimates.
    fn cheapest(&self) -> f32 {
        [self.walkable, self.door, self.path, self.portal]
            .into_iter()
            .filter(|c| c.is_finite() && *c > 0.)
            .fold(f32::INFINITY, f32::min)
            .min(1.)
    }
}

/// A route asked for, in world coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteQuery {
    pub start: Vec3,
    pub goal: Vec3,
    /// How near the goal is near enough, as for a chest, opened from any side; 0 for a point on
    /// the ground.
    pub reach: f32,
    pub costs: NavCosts,
    /// The radius of the actor the route is for.
    pub agent_radius: f32,
    /// The actors standing still nearby, which a route goes around or squeezes past.
    pub actors: Vec<RouteActor>,
}

/// A route, as the points to walk through in world coordinates, the start first: where it turns,
/// and where it crosses from one polygon to the next, so that it lies on the mesh. Following it
/// needs only the points where its heading changes.
#[derive(Debug, Clone, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Route {
    pub waypoints: Vec<Vec3>,
    /// Whether the last waypoint is within reach of the goal, rather than only the nearest point
    /// a route could get to.
    pub reached: bool,
    /// The shut doors it opens, in the order it comes to them.
    pub doors: Vec<RouteDoor>,
}

impl Route {
    /// The points where the route's heading changes, seen from above, and its ends: all that
    /// following it needs.
    pub fn turns(&self) -> Vec<Vec3> {
        turns(&self.waypoints)
    }

    /// How long the route is from `start`, in meters.
    fn length(&self, start: Vec3) -> f32 {
        let mut from = start;
        let mut length = 0.;
        for &to in &self.waypoints {
            length += from.distance(to);
            from = to;
        }
        length
    }

    /// The route split at its door stops, each leg's turns ending where the actor stops, and the
    /// next starting there.
    pub fn legs(&self) -> Vec<RouteLeg> {
        let mut stops: Vec<(usize, DoorStop)> = self
            .doors
            .iter()
            .flat_map(|door| {
                let stop = |open| DoorStop {
                    door: door.door,
                    open,
                };
                std::iter::once((door.near, stop(true)))
                    .chain(door.far.map(|far| (far, stop(false))))
            })
            .collect();
        stops.sort_by_key(|(index, _)| *index);
        let mut legs = Vec::with_capacity(stops.len() + 1);
        let mut start = 0;
        for (index, stop) in stops {
            legs.push(RouteLeg {
                turns: turns(&self.waypoints[start..=index]),
                then: Some(stop),
            });
            start = index;
        }
        legs.push(RouteLeg {
            turns: turns(&self.waypoints[start.min(self.waypoints.len())..]),
            then: None,
        });
        legs
    }
}

/// The points of `points` where the heading changes, seen from above, and its ends.
pub(crate) fn turns(points: &[Vec3]) -> Vec<Vec3> {
    let mut kept: Vec<Vec3> = points.first().copied().into_iter().collect();
    for (i, &p) in points.iter().enumerate().skip(1) {
        let from = *kept.last().unwrap();
        let straight = points.get(i + 1).is_some_and(|&next| {
            let (a, b) = ((p - from).xz(), (next - p).xz());
            cross(a.normalize_or_zero(), b.normalize_or_zero()).abs() < TURN_EPSILON
                && a.dot(b) > 0.
        });
        if !straight {
            kept.push(p);
        }
    }
    kept
}

/// The sine of the smallest angle [`Route::turns`] counts as a turn.
const TURN_EPSILON: f32 = 1e-3;

/// The route an actor was given, for it to walk.
#[derive(Component, Debug, Clone, Default, PartialEq, Reflect)]
#[reflect(Component, Default)]
pub struct PlannedRoute(pub Route);

#[derive(Debug, Error, PartialEq)]
pub enum RouteError {
    /// A precinct the route may need has no mesh yet.
    #[error("precinct {0} has no navigation mesh yet")]
    NotReady(IVec2),
    #[error("the start is not on the navigation mesh")]
    StartOffMesh,
}

/// A precinct's mesh, as the search sees it.
#[derive(Debug, Clone, Copy)]
pub enum PrecinctMesh<'m> {
    /// No precinct is loaded there: nothing to walk on.
    Missing,
    /// The precinct is loaded but its mesh is not built.
    NotReady,
    Ready(&'m NavMesh),
}

/// The routes over a realm's loaded precincts.
#[derive(SystemParam)]
pub struct NavRoutes<'w, 's> {
    precincts: Query<'w, 's, (&'static Precinct, Option<&'static PrecinctNavMesh>)>,
    doors: Query<
        'w,
        's,
        (
            &'static Door,
            &'static DoorState,
            Option<&'static LockState>,
            Option<&'static SceneryMarks>,
            &'static GlobalTransform,
        ),
    >,
}

/// The name of the marks a door is opened from, one on each side.
const USE_MARKS: &str = "use";

impl NavRoutes<'_, '_> {
    pub fn route(&self, realm: Entity, query: &RouteQuery) -> Result<Route, RouteError> {
        let meshes = self.meshes(realm);
        find_route(
            |coords| mesh_at(&meshes, coords),
            |door| self.passage(door),
            query,
        )
    }

    /// The end of the shortest route from `start` that comes within `reach` of one of `points`, or
    /// `None` if no route does. It goes straight past the actors standing on the way, which are for
    /// the route that is walked to go around.
    pub fn nearest_stand(
        &self,
        realm: Entity,
        start: Vec3,
        points: &[Vec3],
        reach: f32,
        agent_radius: f32,
    ) -> Result<Option<Vec3>, RouteError> {
        let mut nearest: Option<(f32, Vec3)> = None;
        for &goal in points {
            let route = self.route(
                realm,
                &RouteQuery {
                    start,
                    goal,
                    reach,
                    costs: NavCosts::default(),
                    agent_radius,
                    actors: Vec::new(),
                },
            )?;
            if !route.reached {
                continue;
            }
            let length = route.length(start);
            if nearest.is_none_or(|(shortest, _)| length < shortest) {
                nearest = Some((length, route.waypoints.last().copied().unwrap_or(start)));
            }
        }
        Ok(nearest.map(|(_, end)| end))
    }

    /// [`ground_at`] over `realm`'s loaded precincts.
    pub fn ground_at(&self, realm: Entity, point: Vec3) -> Result<Option<Vec3>, RouteError> {
        let meshes = self.meshes(realm);
        ground_at(|coords| mesh_at(&meshes, coords), point)
    }

    /// The meshes of `realm`'s loaded precincts by their coordinates, `None` for one not built.
    fn meshes(&self, realm: Entity) -> HashMap<IVec2, Option<&NavMesh>> {
        self.precincts
            .iter()
            .filter(|(precinct, _)| precinct.realm == realm)
            .map(|(precinct, mesh)| (precinct.coords, mesh.map(|m| &m.0)))
            .collect()
    }

    /// What a route may do at `door`, `None` if it is gone.
    fn passage(&self, door: Entity) -> Option<DoorPassage> {
        let (config, state, lock, marks, transform) = self.doors.get(door).ok()?;
        Some(if state.open {
            DoorPassage::Open
        } else if !config.routes_open || lock.is_some_and(|lock| lock.locked) {
            DoorPassage::Shut
        } else {
            let marks = marks
                .and_then(|marks| marks.0.get(USE_MARKS))
                .into_iter()
                .flatten()
                .map(|&mark| transform.transform_point(mark))
                .collect();
            DoorPassage::Openable { marks }
        })
    }
}

/// The mesh at `coords` among `meshes`, as [`NavRoutes::meshes`] gives them.
fn mesh_at<'m>(meshes: &HashMap<IVec2, Option<&'m NavMesh>>, coords: IVec2) -> PrecinctMesh<'m> {
    match meshes.get(&coords) {
        None => PrecinctMesh::Missing,
        Some(None) => PrecinctMesh::NotReady,
        Some(Some(mesh)) => PrecinctMesh::Ready(mesh),
    }
}

/// The point of the mesh straight above or below `point`, on the polygon there nearest it in
/// height: `None` where no polygon is, as inside an obstacle or where no precinct is loaded. An
/// unbuilt precinct under the point is an error.
pub fn ground_at<'m>(
    meshes: impl Fn(IVec2) -> PrecinctMesh<'m>,
    point: Vec3,
) -> Result<Option<Vec3>, RouteError> {
    let coords = precinct_at(point.xz());
    let mesh = match meshes(coords) {
        PrecinctMesh::Ready(mesh) => mesh,
        PrecinctMesh::NotReady => return Err(RouteError::NotReady(coords)),
        PrecinctMesh::Missing => return Ok(None),
    };
    let p = point.xz();
    Ok((0..mesh.polygons.len() as u32)
        .map(|polygon| polygon_points(mesh, coords, polygon))
        .filter(|points| contains(points, p))
        .map(|points| Vec3::new(point.x, height_at(&points, p), point.z))
        .min_by(|a, b| (a.y - point.y).abs().total_cmp(&(b.y - point.y).abs())))
}

/// The corner of the precinct at `coords`, where its mesh's origin lies.
fn origin(coords: IVec2) -> Vec3 {
    Vec3::new(coords.x as f32, 0., coords.y as f32) * PRECINCT_SIZE_F
}

pub(crate) fn precinct_at(point: Vec2) -> IVec2 {
    (point / PRECINCT_SIZE_F).floor().as_ivec2()
}

/// Which side of the line from `o` through `a` the point `b` lies, seen from above: positive on
/// the side a polygon's inside is on, walking its edges in order.
pub(crate) fn side(o: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (u, v) = (a - o, b - o);
    u.y * v.x - u.x * v.y
}

/// A polygon's points in world coordinates.
pub(crate) fn polygon_points(mesh: &NavMesh, coords: IVec2, polygon: u32) -> Vec<Vec3> {
    let origin = origin(coords);
    mesh.polygons[polygon as usize]
        .vertices
        .iter()
        .map(|&v| mesh.vertices[v as usize] + origin)
        .collect()
}

/// The point of a convex polygon nearest `point`, judged from above, at the polygon's height
/// there.
pub(crate) fn closest_point(points: &[Vec3], point: Vec3) -> Vec3 {
    let p = point.xz();
    if contains(points, p) {
        return Vec3::new(point.x, height_at(points, p), point.z);
    }
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            let ab = b.xz() - a.xz();
            let t = ((p - a.xz()).dot(ab) / ab.length_squared().max(EPSILON)).clamp(0., 1.);
            a.lerp(b, t)
        })
        .min_by(|a, b| {
            a.xz()
                .distance_squared(p)
                .total_cmp(&b.xz().distance_squared(p))
        })
        .unwrap_or(point)
}

/// Whether a convex polygon holds `p`, seen from above, its edges included.
fn contains(points: &[Vec3], p: Vec2) -> bool {
    let n = points.len();
    (0..n).all(|i| side(points[i].xz(), points[(i + 1) % n].xz(), p) >= -EPSILON)
}

/// A convex polygon's height at `p`, inside it, from the fan of triangles about its first point.
pub(crate) fn height_at(points: &[Vec3], p: Vec2) -> f32 {
    let a = points[0];
    for pair in points[1..].windows(2) {
        let (b, c) = (pair[0], pair[1]);
        let area = side(a.xz(), b.xz(), c.xz());
        if area.abs() < EPSILON {
            continue;
        }
        let wb = side(c.xz(), a.xz(), p) / area;
        let wc = side(a.xz(), b.xz(), p) / area;
        let wa = 1. - wb - wc;
        if wa >= -EPSILON && wb >= -EPSILON && wc >= -EPSILON {
            return wa * a.y + wb * b.y + wc * c.y;
        }
    }
    points.iter().map(|v| v.y).sum::<f32>() / points.len() as f32
}

/// The neighbour across a side, and the side of it that faces back.
pub(crate) fn across(side: PrecinctSide) -> (IVec2, PrecinctSide) {
    match side {
        PrecinctSide::NegX => (IVec2::NEG_X, PrecinctSide::PosX),
        PrecinctSide::PosX => (IVec2::X, PrecinctSide::NegX),
        PrecinctSide::NegZ => (IVec2::NEG_Y, PrecinctSide::PosZ),
        PrecinctSide::PosZ => (IVec2::Y, PrecinctSide::NegZ),
    }
}

/// The coordinate that varies along a side's line.
pub(crate) fn along(side: PrecinctSide, point: Vec3) -> f32 {
    match side {
        PrecinctSide::NegX | PrecinctSide::PosX => point.z,
        PrecinctSide::NegZ | PrecinctSide::PosZ => point.x,
    }
}

/// One way out of a polygon: into `polygon` of the precinct at `coords`, through the edge from
/// `right` to `left`, named as a walker leaving sees them.
pub(crate) struct Crossing {
    pub(crate) coords: IVec2,
    pub(crate) polygon: u32,
    pub(crate) right: Vec3,
    pub(crate) left: Vec3,
}

/// The crossings from the edge `a` to `b` on a precinct's `side` into the neighbour's polygons:
/// each only over the stretch where the two sides' boundary edges overlap, since each side's
/// edges are cut short by its own obstacles.
pub(crate) fn seam_crossings(
    neighbour: &NavMesh,
    coords: IVec2,
    facing: PrecinctSide,
    a: Vec3,
    b: Vec3,
    out: &mut Vec<Crossing>,
) {
    let (sa, sb) = (along(facing, a), along(facing, b));
    let length = sb - sa;
    if length.abs() < EPSILON {
        return;
    }
    let origin = origin(coords);
    for (index, polygon) in neighbour.polygons.iter().enumerate() {
        let n = polygon.vertices.len();
        for (i, edge) in polygon.edges.iter().enumerate() {
            if *edge != NavEdge::Boundary(facing) {
                continue;
            }
            let c = neighbour.vertices[polygon.vertices[i] as usize] + origin;
            let d = neighbour.vertices[polygon.vertices[(i + 1) % n] as usize] + origin;
            let (sc, sd) = (along(facing, c), along(facing, d));
            let lo = sa.min(sb).max(sc.min(sd));
            let hi = sa.max(sb).min(sc.max(sd));
            if hi - lo < EPSILON {
                continue;
            }
            let (t0, t1) = ((lo - sa) / length, (hi - sa) / length);
            out.push(Crossing {
                coords,
                polygon: index as u32,
                right: a.lerp(b, t0.min(t1)),
                left: a.lerp(b, t0.max(t1)),
            });
        }
    }
}

/// The polygon nearest `point` within `tolerance`, as its precinct, index and the nearest point
/// on it. An unbuilt precinct under the point is an error; others in reach are passed over.
fn nearest_polygon<'m>(
    meshes: &impl Fn(IVec2) -> PrecinctMesh<'m>,
    point: Vec3,
    tolerance: f32,
) -> Result<Option<(IVec2, u32, Vec3)>, RouteError> {
    let low = precinct_at(point.xz() - tolerance);
    let high = precinct_at(point.xz() + tolerance);
    let mut best: Option<(f32, IVec2, u32, Vec3)> = None;
    for z in low.y..=high.y {
        for x in low.x..=high.x {
            let coords = IVec2::new(x, z);
            let mesh = match meshes(coords) {
                PrecinctMesh::Ready(mesh) => mesh,
                PrecinctMesh::NotReady if coords == precinct_at(point.xz()) => {
                    return Err(RouteError::NotReady(coords))
                }
                _ => continue,
            };
            for polygon in 0..mesh.polygons.len() as u32 {
                let on = closest_point(&polygon_points(mesh, coords, polygon), point);
                let distance = on.distance(point);
                if distance <= tolerance && best.is_none_or(|b| distance < b.0) {
                    best = Some((distance, coords, polygon, on));
                }
            }
        }
    }
    Ok(best.map(|(_, coords, polygon, on)| (coords, polygon, on)))
}

/// A polygon reached by the search.
struct Node {
    coords: IVec2,
    polygon: u32,
    /// Where the route enters it, on the crossing it came through ([`entry_point`]).
    entry: Vec3,
    cost: f32,
    parent: Option<usize>,
    /// The crossing it came through, right then left.
    crossing: (Vec3, Vec3),
    closed: bool,
}

/// A node waiting in the search's queue, cheapest estimate first.
struct Open {
    estimate: f32,
    cost: f32,
    node: usize,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.estimate == other.estimate
    }
}

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Open {
    /// Reversed, since the heap pops its greatest.
    fn cmp(&self, other: &Self) -> Ordering {
        other.estimate.total_cmp(&self.estimate)
    }
}

/// The route for `query` over the meshes `meshes` gives by precinct, through the doors as `doors`
/// gives what each allows, `None` for one gone, which is passed as no door. Each door is asked
/// once. A door in a mesh without entities is no door.
pub fn find_route<'m>(
    meshes: impl Fn(IVec2) -> PrecinctMesh<'m>,
    doors: impl Fn(Entity) -> Option<DoorPassage>,
    query: &RouteQuery,
) -> Result<Route, RouteError> {
    let (start_coords, start_polygon, start) =
        nearest_polygon(&meshes, query.start, START_TOLERANCE)?.ok_or(RouteError::StartOffMesh)?;
    // A goal just off the mesh is moved onto it, and must then be reached exactly; one further
    // off, only within reach.
    let goal = nearest_polygon(&meshes, query.goal, ARRIVAL_TOLERANCE)?
        .map_or(query.goal, |(_, _, on)| on);
    let near_enough = query.reach + EPSILON;
    let cheapest = query.costs.cheapest();
    let estimate = |p: Vec3| (p.distance(goal) - near_enough).max(0.) * cheapest;
    let bounds = (
        start.xz().min(goal.xz()) - SEARCH_MARGIN,
        start.xz().max(goal.xz()) + SEARCH_MARGIN,
    );
    let in_bounds = |p: Vec3| {
        let p = p.xz();
        p.cmpge(bounds.0).all() && p.cmple(bounds.1).all()
    };
    let barriers = barriers(
        &meshes,
        &query.actors,
        query.agent_radius,
        &query.costs,
        bounds,
    );
    let mesh = |coords| match meshes(coords) {
        PrecinctMesh::Ready(mesh) => mesh,
        _ => unreachable!("a node in a precinct without a mesh"),
    };
    // The door a polygon lies under, as its element.
    let door_of = |coords: IVec2, polygon: u32| {
        let mesh = mesh(coords);
        let index = mesh.polygons[polygon as usize].door?;
        mesh.doors.as_ref()?.get(index as usize).copied()
    };
    let mut passages: HashMap<Entity, Option<DoorPassage>> = HashMap::new();

    let mut nodes = vec![Node {
        coords: start_coords,
        polygon: start_polygon,
        entry: start,
        cost: 0.,
        parent: None,
        crossing: (start, start),
        closed: false,
    }];
    let mut index = HashMap::from([((start_coords, start_polygon), 0)]);
    let mut queue = BinaryHeap::from([Open {
        estimate: estimate(start),
        cost: 0.,
        node: 0,
    }]);
    // The node nearest the goal so far, and its nearest point to it.
    let mut nearest = (f32::INFINITY, 0, start);
    let mut reached = false;
    let mut not_ready = None;
    let mut expanded = 0;
    let mut crossings = Vec::new();

    while let Some(open) = queue.pop() {
        let here = open.node;
        if nodes[here].closed || open.cost > nodes[here].cost {
            continue;
        }
        nodes[here].closed = true;
        expanded += 1;
        if expanded > MAX_EXPANDED {
            break;
        }
        let (coords, polygon) = (nodes[here].coords, nodes[here].polygon);
        let here_mesh = mesh(coords);
        let points = polygon_points(here_mesh, coords, polygon);
        let end = closest_point(&points, goal);
        let distance = end.distance(goal);
        // An end behind an actor that holds its ground is not reached from this polygon.
        let held = tolls(&barriers, nodes[here].entry, end).is_infinite();
        if !held && distance < nearest.0 {
            nearest = (distance, here, end);
        }
        if !held && distance <= near_enough {
            reached = true;
            break;
        }

        let area_cost = query.costs.of(here_mesh.polygons[polygon as usize].area);
        // Where the start stands is crossed whatever it costs.
        let area_cost = if area_cost.is_finite() { area_cost } else { 1. };
        let edges = &here_mesh.polygons[polygon as usize].edges;
        let n = points.len();
        crossings.clear();
        for (i, edge) in edges.iter().enumerate() {
            let (a, b) = (points[i], points[(i + 1) % n]);
            match *edge {
                NavEdge::Wall => {}
                NavEdge::Neighbor(other) => crossings.push(Crossing {
                    coords,
                    polygon: other,
                    right: a,
                    left: b,
                }),
                NavEdge::Boundary(side) => {
                    let (offset, facing) = across(side);
                    let next = coords + offset;
                    match meshes(next) {
                        PrecinctMesh::Missing => {}
                        PrecinctMesh::NotReady => not_ready = not_ready.or(Some(next)),
                        PrecinctMesh::Ready(neighbour) => {
                            seam_crossings(neighbour, next, facing, a, b, &mut crossings)
                        }
                    }
                }
            }
        }

        let here_door = door_of(coords, polygon);
        for crossing in crossings.drain(..) {
            let area = mesh(crossing.coords).polygons[crossing.polygon as usize].area;
            if !query.costs.of(area).is_finite() {
                continue;
            }
            // Opening a shut door costs once, entering it, not from one of its leaves to the next.
            let door = door_of(crossing.coords, crossing.polygon);
            let passage =
                door.and_then(|door| passages.entry(door).or_insert_with(|| doors(door)).as_ref());
            let toll = match passage {
                Some(DoorPassage::Shut) => continue,
                Some(DoorPassage::Openable { .. }) if door != here_door => query.costs.shut_door,
                _ => 0.,
            };
            let entry = entry_point(crossing.right, crossing.left, nodes[here].entry, goal);
            if !in_bounds(entry) {
                continue;
            }
            let squeeze = tolls(&barriers, nodes[here].entry, entry);
            if squeeze.is_infinite() {
                continue;
            }
            let cost =
                nodes[here].cost + nodes[here].entry.distance(entry) * area_cost + toll + squeeze;
            let key = (crossing.coords, crossing.polygon);
            let node = Node {
                coords: crossing.coords,
                polygon: crossing.polygon,
                entry,
                cost,
                parent: Some(here),
                crossing: (crossing.right, crossing.left),
                closed: false,
            };
            let next = match index.get(&key) {
                Some(&known) if nodes[known].cost <= cost => continue,
                Some(&known) => {
                    nodes[known] = node;
                    known
                }
                None => {
                    nodes.push(node);
                    index.insert(key, nodes.len() - 1);
                    nodes.len() - 1
                }
            };
            queue.push(Open {
                estimate: cost + estimate(entry),
                cost,
                node: next,
            });
        }
    }

    if !reached {
        if let Some(coords) = not_ready {
            return Err(RouteError::NotReady(coords));
        }
    }
    let (_, last, end) = nearest;
    let mut path = Vec::new();
    let mut node = Some(last);
    while let Some(i) = node {
        path.push(i);
        node = nodes[i].parent;
    }
    path.reverse();
    // Portal `k` enters the polygon of `path[k]`, the start node's being the start itself; the
    // last is the end.
    let mut portals: Vec<_> = path.iter().map(|&i| nodes[i].crossing).collect();
    portals.push((end, end));

    // The shut doors on the way, each a run of its polygons, one per leaf. One the route starts
    // in is walked out of, not opened. Each opened door cuts the route at its marks, as points on
    // the route's polygons: `cuts` holds each cut's polygon, as an index into `path`, and point.
    let polygon_door = |k: usize| door_of(nodes[path[k]].coords, nodes[path[k]].polygon);
    let points_of = |k: usize| {
        polygon_points(
            mesh(nodes[path[k]].coords),
            nodes[path[k]].coords,
            nodes[path[k]].polygon,
        )
    };
    // How far `point` is from polygon `k`, seen from above: 0 inside it.
    let off = |k: usize, point: Vec3| {
        closest_point(&points_of(k), point)
            .xz()
            .distance(point.xz())
    };
    let start_door = polygon_door(0);
    let mut cuts = vec![(0, start)];
    // Each door, with the indices into `cuts` of its marks.
    let mut opened = Vec::new();
    let mut k = 1;
    while k < path.len() {
        let Some(door) = polygon_door(k).filter(|&door| Some(door) != start_door) else {
            k += 1;
            continue;
        };
        let mut exit = k + 1;
        while exit < path.len() && polygon_door(exit) == Some(door) {
            exit += 1;
        }
        let Some(Some(DoorPassage::Openable { marks })) = passages.get(&door) else {
            k = exit;
            continue;
        };
        let after_cut = cuts.last().map_or(0, |&(at, _)| at);
        // The mark on the near side is the one nearest the polygon before the door, found on the
        // route's polygons back to the last cut; one on none of them is moved onto that polygon.
        // A door without marks is opened from the middle of its threshold.
        let nearest = |k: usize, marks: &mut dyn Iterator<Item = Vec3>| {
            marks.min_by(|&m, &n| off(k, m).total_cmp(&off(k, n)))
        };
        let threshold = portals[k].0.lerp(portals[k].1, 0.5);
        let near = nearest(k - 1, &mut marks.iter().copied()).unwrap_or(threshold);
        let near_cut = (after_cut..k)
            .rev()
            .find(|&i| off(i, near) < ON_POLYGON)
            .map_or((k - 1, closest_point(&points_of(k - 1), near)), |i| {
                (i, near)
            });
        if near_cut.0 < after_cut {
            // Before the last door's far mark: too close behind it to stop for this one.
            k = exit;
            continue;
        }
        // The far side's, likewise, on the polygons after the door, unless the route ends in it.
        let far_cut = (exit < path.len())
            .then(|| {
                let others = &mut marks.iter().copied().filter(|&m| !same(m, near));
                nearest(exit, others)
            })
            .flatten()
            .map(|far| {
                (exit..path.len())
                    .find(|&j| off(j, far) < ON_POLYGON)
                    .map_or((exit, closest_point(&points_of(exit), far)), |j| (j, far))
            });
        cuts.push(near_cut);
        let near_index = cuts.len() - 1;
        let far_index = far_cut.map(|cut| {
            cuts.push(cut);
            cuts.len() - 1
        });
        opened.push((door, near_index, far_index));
        k = exit;
    }
    cuts.push((path.len() - 1, end));

    // Each stretch between cuts pulled taut on its own, through the portals between: so a stop is
    // walked to straight, not reached by a step aside from a line drawn past it. Then bent around
    // the actors standing by it, through no door it did not already cross, unless one standing
    // open.
    let standing = groups(
        &query.actors,
        query.agent_radius,
        query.costs.personal_space,
    );
    let open = |door: Entity| {
        let passage = passages.get(&door).cloned().unwrap_or_else(|| doors(door));
        matches!(passage, Some(DoorPassage::Open))
    };
    let mut waypoints: Vec<Vec3> = Vec::new();
    let mut cut_points = Vec::with_capacity(cuts.len());
    cut_points.push(0);
    for pair in cuts.windows(2) {
        let ((from_at, from), (to_at, to)) = (pair[0], pair[1]);
        let mut stretch = vec![(from, from)];
        stretch.extend_from_slice(&portals[from_at + 1..=to_at]);
        stretch.push((to, to));
        let crossed: Vec<Entity> = (from_at..=to_at).filter_map(polygon_door).collect();
        let enterable = |coords: IVec2, polygon: u32| {
            let area = mesh(coords).polygons[polygon as usize].area;
            query.costs.of(area).is_finite()
                && door_of(coords, polygon).is_none_or(|door| crossed.contains(&door) || open(door))
        };
        let start = (nodes[path[from_at]].coords, nodes[path[from_at]].polygon);
        let points = bend_stretch(
            route_through(&stretch),
            &standing,
            query.agent_radius,
            |turns| lay(&meshes, &enterable, start, turns),
        );
        let skip = usize::from(waypoints.last().is_some_and(|&last| same(last, points[0])));
        waypoints.extend_from_slice(&points[skip..]);
        cut_points.push(waypoints.len() - 1);
    }
    let doors = opened
        .into_iter()
        .map(|(door, near, far)| RouteDoor {
            door,
            near: cut_points[near],
            far: far.map(|far| cut_points[far]),
        })
        .collect();
    Ok(Route {
        waypoints,
        reached,
        doors,
    })
}

/// How far from a polygon, seen from above, a point is still on it, in meters.
const ON_POLYGON: f32 = 1e-3;

/// Where the search enters a polygon through the crossing from `right` to `left`: the point on it
/// that makes the walk from `from` through it to `goal` shortest, seen from above. Where the line
/// from `from` to `goal` crosses it, that crossing; otherwise the point toward the goal reflected
/// across its line, kept to the crossing. A crossing's middle would cost a long edge, as along a
/// precinct's seam, metres the route never walks. Since polygons are convex, each step it costs is
/// one a walker can take.
fn entry_point(right: Vec3, left: Vec3, from: Vec3, goal: Vec3) -> Vec3 {
    let (r, a) = (right.xz(), from.xz());
    let d = left.xz() - r;
    let length_squared = d.length_squared();
    if length_squared < EPSILON * EPSILON {
        return right;
    }
    let mut b = goal.xz();
    let (side_a, side_b) = (cross(d, a - r), cross(d, b - r));
    if side_a * side_b > 0. {
        // Both on one side: the goal's mirror image, on the other.
        b -= Vec2::new(-d.y, d.x) * (2. * side_b / length_squared);
    }
    let run = b - a;
    let denominator = cross(d, run);
    let t = if denominator.abs() < EPSILON {
        // Along the crossing's line: the point nearest `from`.
        (a - r).dot(d) / length_squared
    } else {
        cross(a - r, run) / denominator
    };
    right.lerp(left, t.clamp(0., 1.))
}

/// Whether two points are one, seen from above.
pub(crate) fn same(a: Vec3, b: Vec3) -> bool {
    a.xz().distance_squared(b.xz()) < EPSILON * EPSILON
}

/// The route through `portals`, each a crossing given right then left, the first and last the
/// start and end as crossings of no width: the funnel's corners, and between them a point where
/// each straight run crosses each crossing, at the mesh's height there. Each polygon is flat, so
/// the route lies on the mesh, up stairs as on level ground.
fn route_through(portals: &[(Vec3, Vec3)]) -> Vec<Vec3> {
    let corners = funnel(portals);
    let mut points = vec![corners[0].0];
    for pair in corners.windows(2) {
        let ((from, i), (to, j)) = (pair[0], pair[1]);
        let run = to.xz() - from.xz();
        for &(right, left) in &portals[i + 1..j] {
            let across = left.xz() - right.xz();
            let denominator = cross(across, run);
            if denominator.abs() < EPSILON {
                continue;
            }
            let s = (cross(from.xz() - right.xz(), run) / denominator).clamp(0., 1.);
            points.push(right.lerp(left, s));
        }
        points.push(to);
    }
    points.dedup_by(|a, b| same(*a, *b));
    points
}

pub(crate) fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// The shortest line through `portals`, as in [`route_through`]: its corners, each with the
/// index of the crossing it lies on. The simple stupid funnel algorithm (Mikko Mononen's),
/// judged from above.
fn funnel(portals: &[(Vec3, Vec3)]) -> Vec<(Vec3, usize)> {
    let start = portals[0].0;
    let mut corners = vec![(start, 0)];
    let (mut apex, mut right, mut left) = (start, start, start);
    let (mut right_index, mut left_index) = (0, 0);
    let mut i = 1;
    while i < portals.len() {
        let (next_right, next_left) = portals[i];
        // The right side narrows the funnel, unless it crosses the left, which is then a corner,
        // the apex the funnel starts again from.
        if side(apex.xz(), right.xz(), next_right.xz()) >= 0. {
            if same(apex, right) || side(apex.xz(), left.xz(), next_right.xz()) < 0. {
                right = next_right;
                right_index = i;
            } else {
                (apex, right) = (left, left);
                corners.push((apex, left_index));
                right_index = left_index;
                i = left_index + 1;
                continue;
            }
        }
        if side(apex.xz(), left.xz(), next_left.xz()) <= 0. {
            if same(apex, left) || side(apex.xz(), right.xz(), next_left.xz()) > 0. {
                left = next_left;
                left_index = i;
            } else {
                (apex, left) = (right, right);
                corners.push((apex, right_index));
                left_index = right_index;
                i = right_index + 1;
                continue;
            }
        }
        i += 1;
    }
    let last = portals.len() - 1;
    if !same(corners.last().unwrap().0, portals[last].0) {
        corners.push((portals[last].0, last));
    }
    corners
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NavPolygon;

    /// A mesh of unit squares at the given (x, z) cells of a precinct, each square's edges a
    /// neighbour where the next cell is in the mesh, a boundary on the precinct's sides, and
    /// otherwise a wall. `area` gives each cell's area.
    fn grid(cells: &[(u32, u32)], area: impl Fn(u32, u32) -> NavAreaKind) -> NavMesh {
        let mut vertices = Vec::new();
        let mut vertex = |x: u32, z: u32| {
            let p = Vec3::new(x as f32, 0., z as f32);
            match vertices.iter().position(|&v| v == p) {
                Some(i) => i as u32,
                None => {
                    vertices.push(p);
                    vertices.len() as u32 - 1
                }
            }
        };
        let cell_index = |x: u32, z: u32| cells.iter().position(|&c| c == (x, z));
        let size = PRECINCT_SIZE_F as u32;
        let polygons = cells
            .iter()
            .map(|&(x, z)| {
                // Counter-clockwise from above, as the generator's: +z, then +x.
                let corners = [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)];
                let vertices = corners.iter().map(|&(cx, cz)| vertex(cx, cz)).collect();
                // Each edge's cell across it, or the side it lies on.
                let across = [
                    (x.checked_sub(1).map(|x| (x, z)), x == 0, PrecinctSide::NegX),
                    (Some((x, z + 1)), z + 1 == size, PrecinctSide::PosZ),
                    (Some((x + 1, z)), x + 1 == size, PrecinctSide::PosX),
                    (z.checked_sub(1).map(|z| (x, z)), z == 0, PrecinctSide::NegZ),
                ];
                let edges = across
                    .iter()
                    .map(|&(cell, on_side, side)| {
                        if on_side {
                            NavEdge::Boundary(side)
                        } else {
                            cell.and_then(|(cx, cz)| cell_index(cx, cz))
                                .map_or(NavEdge::Wall, |i| NavEdge::Neighbor(i as u32))
                        }
                    })
                    .collect();
                let area = area(x, z);
                NavPolygon {
                    vertices,
                    edges,
                    area,
                    door: (area == NavAreaKind::Door).then_some(0),
                }
            })
            .collect();
        NavMesh {
            vertices,
            polygons,
            doors: None,
        }
    }

    fn walkable(_: u32, _: u32) -> NavAreaKind {
        NavAreaKind::Walkable
    }

    fn query(start: (f32, f32), goal: (f32, f32)) -> RouteQuery {
        RouteQuery {
            start: Vec3::new(start.0, 0., start.1),
            goal: Vec3::new(goal.0, 0., goal.1),
            reach: 0.,
            costs: NavCosts::default(),
            agent_radius: 0.3,
            actors: Vec::new(),
        }
    }

    fn one<'m>(mesh: &'m NavMesh) -> impl Fn(IVec2) -> PrecinctMesh<'m> + 'm {
        move |coords| {
            if coords == IVec2::ZERO {
                PrecinctMesh::Ready(mesh)
            } else {
                PrecinctMesh::Missing
            }
        }
    }

    fn flat(points: &[Vec3]) -> Vec<(f32, f32)> {
        points.iter().map(|p| (p.x, p.z)).collect()
    }

    /// A route's turns, seen from above.
    fn turns(route: &Route) -> Vec<(f32, f32)> {
        flat(&route.turns())
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn the_grid_is_a_good_mesh() {
        let mesh = grid(&[(0, 0), (1, 0), (1, 1), (63, 5)], walkable);
        assert_eq!(mesh.check(), Ok(()));
    }

    #[test]
    fn within_one_polygon_the_route_is_straight() {
        let mesh = grid(&[(3, 3)], walkable);
        let route = route_of(one(&mesh), &query((3.2, 3.2), (3.8, 3.7))).unwrap();
        assert!(route.reached);
        assert_eq!(flat(&route.waypoints), [(3.2, 3.2), (3.8, 3.7)]);
    }

    #[test]
    fn a_straight_corridor_needs_no_corners() {
        let cells: Vec<_> = (0..6).map(|x| (x + 2, 2)).collect();
        let mesh = grid(&cells, walkable);
        let route = route_of(one(&mesh), &query((2.5, 2.5), (7.5, 2.8))).unwrap();
        assert_eq!(turns(&route), [(2.5, 2.5), (7.5, 2.8)]);
        // A point on each of the five edges crossed.
        assert_eq!(route.waypoints.len(), 7, "{route:?}");
    }

    #[test]
    fn a_route_up_a_ramp_lies_on_it() {
        // Level from x 0 to 2, rising 2 m from x 2 to 4, level again to x 6.
        let cells: Vec<_> = (0..6).map(|x| (x + 1, 2)).collect();
        let mut mesh = grid(&cells, walkable);
        let height = |x: f32| (x - 3.).clamp(0., 2.);
        for v in &mut mesh.vertices {
            v.y = height(v.x);
        }
        let mut asked = query((1.5, 2.5), (6.5, 2.5));
        asked.start.y = height(1.5);
        asked.goal.y = height(6.5);
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        for p in &route.waypoints {
            assert!(
                (p.y - height(p.x)).abs() < 1e-3,
                "{p} off the ramp: {route:?}"
            );
        }
        assert!(route.waypoints.iter().any(|p| (p.x - 3.).abs() < 1e-3));
        assert!(route.waypoints.iter().any(|p| (p.x - 5.).abs() < 1e-3));
    }

    #[test]
    fn the_ground_is_found_on_the_polygon_nearest_in_height() {
        // A ramp's foot at x 2, and a floor at 3 m over the cell beside it.
        let mut mesh = grid(&[(2, 2), (3, 2)], walkable);
        for v in &mut mesh.vertices {
            v.y = v.x - 2.;
        }
        let mut upper = grid(&[(3, 2)], walkable);
        for v in &mut upper.vertices {
            v.y = 3.;
        }
        let offset = mesh.vertices.len() as u32;
        mesh.vertices.extend(upper.vertices);
        mesh.polygons
            .extend(upper.polygons.into_iter().map(|mut polygon| {
                polygon.vertices.iter_mut().for_each(|v| *v += offset);
                polygon
            }));
        let ground = |x: f32, y: f32| ground_at(one(&mesh), Vec3::new(x, y, 2.5));
        assert_eq!(ground(2.5, 2.), Ok(Some(Vec3::new(2.5, 0.5, 2.5))));
        assert_eq!(ground(3.5, 0.), Ok(Some(Vec3::new(3.5, 1.5, 2.5))));
        assert_eq!(ground(3.5, 2.5), Ok(Some(Vec3::new(3.5, 3., 2.5))));
        // Off the mesh, and outside the loaded precincts.
        assert_eq!(ground(5.5, 0.), Ok(None));
        assert_eq!(ground(-0.5, 0.), Ok(None));
        let unbuilt = |_| PrecinctMesh::NotReady;
        assert_eq!(
            ground_at(unbuilt, Vec3::new(2.5, 0., 2.5)),
            Err(RouteError::NotReady(IVec2::ZERO))
        );
    }

    /// An L: along x from (2, 2) to (6, 2), then up z to (6, 6). The route turns at the inside
    /// corner, (6, 3).
    fn ell() -> NavMesh {
        let mut cells: Vec<_> = (2..7).map(|x| (x, 2)).collect();
        cells.extend((3..7).map(|z| (6, z)));
        grid(&cells, walkable)
    }

    #[test]
    fn the_route_turns_at_the_inside_corner() {
        let mesh = ell();
        for (start, goal) in [((2.5, 2.5), (6.5, 6.5)), ((6.5, 6.5), (2.5, 2.5))] {
            let route = route_of(one(&mesh), &query(start, goal)).unwrap();
            let points = turns(&route);
            assert_eq!(points.len(), 3, "{points:?}");
            assert!(near(points[1], (6., 3.)), "{points:?}");
        }
    }

    #[test]
    fn a_footpath_is_preferred_over_a_shorter_walk() {
        // Two ways from (2, 2) to (2, 12): straight up column 2, about 10 m, or out along a
        // footpath in column 4 and back, about 14 m at half the cost, joined by rows 2 and 12.
        let mut cells: Vec<_> = (2..5).map(|x| (x, 2)).collect();
        cells.extend((2..5).map(|x| (x, 12)));
        cells.extend((3..12).map(|z| (2, z)));
        cells.extend((3..12).map(|z| (4, z)));
        let path = |x: u32, z: u32| {
            if x > 2 || z == 2 || z == 12 {
                NavAreaKind::Path
            } else {
                NavAreaKind::Walkable
            }
        };
        let mesh = grid(&cells, path);
        let route = route_of(one(&mesh), &query((2.5, 2.5), (2.5, 12.5))).unwrap();
        assert!(route.waypoints.iter().any(|p| p.x > 3.), "{route:?}");

        // Without the footpath, the straight way.
        let mesh = grid(&cells, walkable);
        let route = route_of(one(&mesh), &query((2.5, 2.5), (2.5, 12.5))).unwrap();
        assert!(route.waypoints.iter().all(|p| p.x < 3.), "{route:?}");
    }

    #[test]
    fn a_blocked_area_is_gone_around() {
        // A row of three with a portal in the middle, and a detour around it through row 3.
        let cells = [(2, 2), (3, 2), (4, 2), (2, 3), (3, 3), (4, 3)];
        let portal = |x: u32, z: u32| {
            if (x, z) == (3, 2) {
                NavAreaKind::Portal
            } else {
                NavAreaKind::Walkable
            }
        };
        let mesh = grid(&cells, portal);
        let route = route_of(one(&mesh), &query((2.5, 2.2), (4.5, 2.2))).unwrap();
        assert!(route.reached);
        assert!(route.waypoints.iter().any(|p| p.z >= 3.), "{route:?}");
    }

    #[test]
    fn an_unreachable_goal_ends_at_the_nearest_point() {
        let mesh = grid(&[(2, 2), (3, 2)], walkable);
        let route = route_of(one(&mesh), &query((2.5, 2.5), (6., 2.5))).unwrap();
        assert!(!route.reached);
        assert!(near(*flat(&route.waypoints).last().unwrap(), (4., 2.5)));
    }

    #[test]
    fn within_reach_is_reached() {
        let mesh = grid(&[(2, 2), (3, 2)], walkable);
        let mut asked = query((2.5, 2.5), (5., 2.5));
        asked.reach = 1.2;
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert!(near(*flat(&route.waypoints).last().unwrap(), (4., 2.5)));
    }

    #[test]
    fn a_start_off_the_mesh_fails() {
        let mesh = grid(&[(2, 2)], walkable);
        let result = route_of(one(&mesh), &query((10., 10.), (2.5, 2.5)));
        assert_eq!(result, Err(RouteError::StartOffMesh));
    }

    /// Precinct (0, 0) open along its +x side over z 2 to 5, and (1, 0) open along its -x side
    /// over z 4 to 7: they overlap over z 4 to 5.
    fn seam() -> (NavMesh, NavMesh) {
        let west: Vec<_> = (2..5).map(|z| (63, z)).collect();
        let east: Vec<_> = (4..7).map(|z| (0, z)).collect();
        (grid(&west, walkable), grid(&east, walkable))
    }

    #[test]
    fn a_seam_is_crossed_only_where_both_sides_are_open() {
        let (west, east) = seam();
        let meshes = |coords: IVec2| match (coords.x, coords.y) {
            (0, 0) => PrecinctMesh::Ready(&west),
            (1, 0) => PrecinctMesh::Ready(&east),
            _ => PrecinctMesh::Missing,
        };
        let route = route_of(meshes, &query((63.5, 2.5), (64.5, 6.5))).unwrap();
        assert!(route.reached);
        let crossing = route
            .waypoints
            .windows(2)
            .find_map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                (a.x < 64. && b.x >= 64.).then(|| a.lerp(b, (64. - a.x) / (b.x - a.x)))
            })
            .expect("the route does not cross the seam");
        assert!(
            (4. - 1e-3..=5. + 1e-3).contains(&crossing.z),
            "crosses at {crossing}, outside the overlap: {route:?}"
        );
    }

    #[test]
    fn a_neighbour_without_a_mesh_is_not_ready() {
        let (west, _) = seam();
        let meshes = |coords: IVec2| match (coords.x, coords.y) {
            (0, 0) => PrecinctMesh::Ready(&west),
            (1, 0) => PrecinctMesh::NotReady,
            _ => PrecinctMesh::Missing,
        };
        let result = route_of(meshes, &query((63.5, 2.5), (64.5, 6.5)));
        assert_eq!(result, Err(RouteError::NotReady(IVec2::new(1, 0))));
    }

    /// A mesh of the given rectangles, each `(x0, z0, x1, z1)` with the edges as `grid`'s, in
    /// order -x, +z, +x, -z.
    fn rects(rects: &[((u32, u32, u32, u32), [NavEdge; 4])]) -> NavMesh {
        let mut vertices = Vec::new();
        let mut vertex = |x: u32, z: u32| {
            let p = Vec3::new(x as f32, 0., z as f32);
            match vertices.iter().position(|&v| v == p) {
                Some(i) => i as u32,
                None => {
                    vertices.push(p);
                    vertices.len() as u32 - 1
                }
            }
        };
        let polygons = rects
            .iter()
            .map(|&((x0, z0, x1, z1), edges)| NavPolygon {
                vertices: [(x0, z0), (x0, z1), (x1, z1), (x1, z0)]
                    .iter()
                    .map(|&(x, z)| vertex(x, z))
                    .collect(),
                edges: edges.to_vec(),
                area: NavAreaKind::Walkable,
                door: None,
            })
            .collect();
        NavMesh {
            vertices,
            polygons,
            doors: None,
        }
    }

    #[test]
    fn long_edges_do_not_turn_the_route_aside() {
        use NavEdge::{Neighbor as N, Wall as W};
        // Three tall polygons side by side from x 1 to 7, z 5 to 25, their shared edges 20 m long,
        // and under them a row of three small squares, z 3 to 5. Straight along z 6 from the
        // first tall one to the third is 4 m; down through the squares and back up, about 4.8.
        let mesh = rects(&[
            ((1, 5, 3, 25), [W, W, N(1), N(3)]),
            ((3, 5, 5, 25), [N(0), W, N(2), N(4)]),
            ((5, 5, 7, 25), [N(1), W, W, N(5)]),
            ((1, 3, 3, 5), [W, N(0), N(4), W]),
            ((3, 3, 5, 5), [N(3), N(1), N(5), W]),
            ((5, 3, 7, 5), [N(4), N(2), W, W]),
        ]);
        assert_eq!(mesh.check(), Ok(()));
        let route = route_of(one(&mesh), &query((2., 6.), (6., 6.))).unwrap();
        assert!(route.reached);
        assert_eq!(turns(&route), [(2., 6.), (6., 6.)], "{route:?}");
    }

    #[test]
    fn the_funnel_keeps_a_straight_line_through_wide_portals() {
        let p = |x: f32, z: f32| Vec3::new(x, 0., z);
        let start = p(0., 0.);
        let end = p(4., 0.);
        // Crossings at x = 1, 2, 3, each from z -1 to 1. Leaving a square of `grid` through its
        // +x edge, from (x + 1, z + 1) to (x + 1, z), +z is on the walker's right.
        let portals = [
            (start, start),
            (p(1., 1.), p(1., -1.)),
            (p(2., 1.), p(2., -1.)),
            (p(3., 1.), p(3., -1.)),
            (end, end),
        ];
        let corners: Vec<_> = funnel(&portals).into_iter().map(|(p, _)| p).collect();
        assert_eq!(flat(&corners), [(0., 0.), (4., 0.)]);
        assert_eq!(route_through(&portals).len(), 5);
    }

    /// A corridor along x from cell 2 to cell 8 on row 2, its cell 5 a doorway, the door
    /// `door()` with a use mark either side of it.
    fn doorway() -> NavMesh {
        let cells: Vec<_> = (2..9).map(|x| (x, 2)).collect();
        let mut mesh = grid(&cells, |x, _| {
            if x == 5 {
                NavAreaKind::Door
            } else {
                NavAreaKind::Walkable
            }
        });
        mesh.doors = Some(vec![door()]);
        mesh
    }

    fn door() -> Entity {
        Entity::from_raw_u32(7).unwrap()
    }

    /// The door's marks, half a meter before it and after it along x.
    fn marks() -> Vec<Vec3> {
        vec![Vec3::new(6.5, 0., 2.5), Vec3::new(4.5, 0., 2.5)]
    }

    fn openable(_: Entity) -> Option<DoorPassage> {
        Some(DoorPassage::Openable { marks: marks() })
    }

    #[test]
    fn a_shut_door_is_opened_from_its_near_mark_and_shut_from_its_far() {
        let mesh = doorway();
        let route = find_route(one(&mesh), openable, &query((2.5, 2.5), (8.5, 2.5))).unwrap();
        assert!(route.reached);
        let [stop] = route.doors.as_slice() else {
            panic!("{route:?}");
        };
        assert_eq!(stop.door, door());
        let opened_at = route.waypoints[stop.near];
        let shut_at = route.waypoints[stop.far.unwrap()];
        assert!(near((opened_at.x, opened_at.z), (4.5, 2.5)), "{route:?}");
        assert!(near((shut_at.x, shut_at.z), (6.5, 2.5)), "{route:?}");
        // The legs: up to the near mark, on through the door to the far mark, then the rest.
        let legs = route.legs();
        let ends: Vec<_> = legs
            .iter()
            .map(|leg| leg.then.map(|stop| stop.open))
            .collect();
        assert_eq!(ends, [Some(true), Some(false), None]);
        assert_eq!(flat(&legs[0].turns), [(2.5, 2.5), (4.5, 2.5)]);
        assert_eq!(flat(&legs[1].turns), [(4.5, 2.5), (6.5, 2.5)]);
        assert_eq!(flat(&legs[2].turns), [(6.5, 2.5), (8.5, 2.5)]);

        // The other way, the marks change places.
        let route = find_route(one(&mesh), openable, &query((8.5, 2.5), (2.5, 2.5))).unwrap();
        let stop = &route.doors[0];
        let at = |index: usize| flat(&route.waypoints[index..=index])[0];
        assert!(near(at(stop.near), (6.5, 2.5)), "{route:?}");
        assert!(near(at(stop.far.unwrap()), (4.5, 2.5)), "{route:?}");
    }

    #[test]
    fn an_open_door_or_a_gone_one_has_no_stops() {
        let mesh = doorway();
        let open: fn(Entity) -> Option<DoorPassage> = |_| Some(DoorPassage::Open);
        let gone: fn(Entity) -> Option<DoorPassage> = |_| None;
        for doors in [open, gone] {
            let route = find_route(one(&mesh), doors, &query((2.5, 2.5), (8.5, 2.5))).unwrap();
            assert!(route.reached);
            assert!(route.doors.is_empty(), "{route:?}");
            assert_eq!(turns(&route), [(2.5, 2.5), (8.5, 2.5)]);
        }
    }

    #[test]
    fn a_shut_door_blocks_and_costs_less_than_a_long_way_round() {
        // The corridor, and a way round the door through row 4, joined by columns 2 and 8.
        let mut cells: Vec<_> = (2..9).map(|x| (x, 2)).collect();
        cells.extend((2..9).map(|x| (x, 4)));
        cells.extend([(2, 3), (8, 3)]);
        let mut mesh = grid(&cells, |x, z| {
            if (x, z) == (5, 2) {
                NavAreaKind::Door
            } else {
                NavAreaKind::Walkable
            }
        });
        mesh.doors = Some(vec![door()]);
        let asked = query((2.5, 2.5), (8.5, 2.5));
        let shut = find_route(one(&mesh), |_| Some(DoorPassage::Shut), &asked).unwrap();
        assert!(shut.reached && shut.doors.is_empty());
        assert!(shut.waypoints.iter().any(|p| p.z > 4. - 1e-3), "{shut:?}");
        // The way round is about 2.5 m longer, more than opening the door's 1, less than 10.
        let opened = find_route(one(&mesh), openable, &asked).unwrap();
        assert_eq!(opened.doors.len(), 1, "{opened:?}");
        let mut dear = asked.clone();
        dear.costs.shut_door = 10.;
        let round = find_route(one(&mesh), openable, &dear).unwrap();
        assert!(round.doors.is_empty(), "{round:?}");
    }

    #[test]
    fn a_door_approached_at_an_angle_is_walked_to_straight() {
        // A room from x 0 to 5, z 0 to 5, the door at cell (5, 2) in its east wall, and a
        // corridor beyond it to x 9. Its marks are off the threshold's middle, to one side. From
        // the room's far corner, a line pulled taut through the doorway would bend at the door
        // frame, at (5, 2), and the near mark would be a step aside from it.
        let mut cells: Vec<_> = (0..5).flat_map(|x| (0..5).map(move |z| (x, z))).collect();
        cells.extend((5..9).map(|x| (x, 2)));
        let mut mesh = grid(&cells, |x, _| {
            if x == 5 {
                NavAreaKind::Door
            } else {
                NavAreaKind::Walkable
            }
        });
        mesh.doors = Some(vec![door()]);
        let marks = |_| {
            Some(DoorPassage::Openable {
                marks: vec![Vec3::new(4.4, 0., 2.3), Vec3::new(6.6, 0., 2.3)],
            })
        };
        let route = find_route(one(&mesh), marks, &query((0.5, 0.5), (8.5, 2.5))).unwrap();
        assert!(route.reached);
        let legs = route.legs();
        assert_eq!(legs.len(), 3, "{route:?}");
        // The first leg reaches the mark without passing it: no corner at the door frame. (The
        // grid's chain of squares bends it on the way, as a real mesh's larger polygons would not.)
        let first = flat(&legs[0].turns);
        assert_eq!(*first.last().unwrap(), (4.4, 2.3), "{route:?}");
        assert!(first.iter().all(|&(x, _)| x <= 4.4), "{route:?}");
        assert_eq!(flat(&legs[1].turns), [(4.4, 2.3), (6.6, 2.3)], "{route:?}");
        assert_eq!(legs[2].turns.len(), 2, "{route:?}");
    }

    #[test]
    fn a_route_ending_in_the_doorway_opens_and_does_not_shut() {
        let mesh = doorway();
        let route = find_route(one(&mesh), openable, &query((2.5, 2.5), (5.5, 2.5))).unwrap();
        assert!(route.reached);
        assert_eq!(route.doors.len(), 1, "{route:?}");
        assert_eq!(route.doors[0].far, None);
        assert_eq!(route.legs().len(), 2);
    }

    /// Two corridors along x, rows 2 and 4 from x 2 to 8, joined at their ends by x 2 and 8.
    fn two_corridors() -> NavMesh {
        let mut cells: Vec<_> = (2..9).flat_map(|x| [(x, 2), (x, 4)]).collect();
        cells.extend([(2, 3), (8, 3)]);
        grid(&cells, walkable)
    }

    fn standing(x: f32, z: f32, immovable: bool) -> RouteActor {
        RouteActor {
            position: Vec3::new(x, 0., z),
            radius: 0.3,
            immovable,
        }
    }

    #[test]
    fn an_actor_in_a_corridor_is_gone_around_unless_the_way_round_is_too_long() {
        let mesh = two_corridors();
        let mut asked = query((3.5, 2.5), (7.5, 2.5));
        asked.actors = vec![standing(5.5, 2.5, false)];
        asked.costs.squeeze_past = 20.;
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert!(route.waypoints.iter().any(|p| p.z >= 4.), "{route:?}");

        asked.costs.squeeze_past = 0.5;
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert_eq!(turns(&route), [(3.5, 2.5), (7.5, 2.5)], "{route:?}");
    }

    #[test]
    fn an_actor_with_room_beside_it_costs_nothing() {
        // A footpath along row 2 between rows of grass: the path's edges are no walls.
        let cells: Vec<_> = (2..9).flat_map(|x| [(x, 1), (x, 2), (x, 3)]).collect();
        let sidewalk = |_: u32, z: u32| {
            if z == 2 {
                NavAreaKind::Path
            } else {
                NavAreaKind::Walkable
            }
        };
        let mesh = grid(&cells, sidewalk);
        let actors = [standing(5.5, 2.5, true)];
        let bounds = (Vec2::ZERO, Vec2::splat(16.));
        let costs = NavCosts::default();
        assert!(barriers(&one(&mesh), &actors, 0.3, &costs, bounds).is_empty());
    }

    #[test]
    fn an_immovable_actor_blocks_the_way() {
        let mesh = grid(&(2..9).map(|x| (x, 2)).collect::<Vec<_>>(), walkable);
        let mut asked = query((3.5, 2.5), (7.5, 2.5));
        asked.actors = vec![standing(5.5, 2.5, true)];
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(!route.reached, "{route:?}");
        assert!(route.waypoints.iter().all(|p| p.x < 5.5), "{route:?}");

        // Walking up to it is not passing it.
        let mut asked = query((3.5, 2.5), (5.5, 2.5));
        asked.actors = vec![standing(5.5, 2.5, true)];
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached, "{route:?}");
    }

    /// Cells from `x0` to `x1` and `z0` to `z1`, ends exclusive.
    fn field(x0: u32, x1: u32, z0: u32, z1: u32) -> Vec<(u32, u32)> {
        (x0..x1)
            .flat_map(|x| (z0..z1).map(move |z| (x, z)))
            .collect()
    }

    /// How near the route's segments come to `at`, seen from above.
    fn clearance(route: &Route, at: (f32, f32)) -> f32 {
        let c = Vec2::new(at.0, at.1);
        route
            .waypoints
            .windows(2)
            .map(|w| {
                let (s, e) = (w[0].xz(), w[1].xz());
                let d = e - s;
                let t = ((c - s).dot(d) / d.length_squared().max(1e-8)).clamp(0., 1.);
                (s + d * t).distance(c)
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// An actor's ring with the full margin: its radius, the agent's and personal space.
    const RING: f32 = 0.9;

    #[test]
    fn a_route_in_the_open_bends_away_from_an_actor_beside_it() {
        let mesh = grid(&field(1, 11, 1, 6), walkable);
        let mut asked = query((2., 3.5), (10., 3.5));
        asked.actors = vec![standing(6., 3.75, false)];
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert!(clearance(&route, (6., 3.75)) > RING - 0.03, "{route:?}");
        assert!(
            route.waypoints.iter().all(|p| p.z <= 3.5 + 1e-3),
            "{route:?}"
        );
    }

    #[test]
    fn a_route_goes_the_long_way_round_where_the_short_one_has_no_room() {
        // The wall is along z 4; the shorter way, between the actor and the wall, is too narrow.
        let mesh = grid(&field(1, 11, 1, 4), walkable);
        let mut asked = query((2., 3.7), (10., 3.7));
        asked.actors = vec![standing(6., 3.35, false)];
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert!(clearance(&route, (6., 3.35)) > RING - 0.03, "{route:?}");
        assert!(route.waypoints.iter().any(|p| p.z < 2.5), "{route:?}");
    }

    #[test]
    fn a_route_squeezing_past_is_left_straight() {
        let mesh = grid(&(2..9).map(|x| (x, 2)).collect::<Vec<_>>(), walkable);
        let mut asked = query((3.5, 2.5), (7.5, 2.5));
        asked.actors = vec![standing(5.5, 2.5, false)];
        asked.costs.squeeze_past = 0.5;
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert_eq!(turns(&route), [(3.5, 2.5), (7.5, 2.5)], "{route:?}");
    }

    #[test]
    fn a_route_walking_up_to_an_actor_is_not_bent() {
        let mesh = grid(&field(1, 11, 1, 6), walkable);
        let mut asked = query((2., 3.5), (5.5, 3.5));
        asked.actors = vec![standing(6., 3.5, false)];
        let route = route_of(one(&mesh), &asked).unwrap();
        assert_eq!(turns(&route), [(2., 3.5), (5.5, 3.5)], "{route:?}");
    }

    #[test]
    fn an_actor_at_a_corner_is_gone_round_wide() {
        // An L: along x from 1 to 7 over z 1 to 3, then up z to 7 over x 5 to 7; its inside
        // corner, (5, 3), is in the actor's ring.
        let mut cells = field(1, 7, 1, 3);
        cells.extend(field(5, 7, 3, 7));
        let mesh = grid(&cells, walkable);
        let mut asked = query((1.5, 2.5), (6., 6.5));
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(
            turns(&route).iter().any(|&p| near(p, (5., 3.))),
            "{route:?}"
        );

        asked.actors = vec![standing(5.4, 2.6, false)];
        let route = route_of(one(&mesh), &asked).unwrap();
        assert!(route.reached);
        assert!(clearance(&route, (5.4, 2.6)) > RING - 0.03, "{route:?}");
        assert!(
            !turns(&route).iter().any(|&p| near(p, (5., 3.))),
            "{route:?}"
        );
    }

    #[test]
    fn a_bend_crosses_a_seam() {
        // Open ground either side of the seam at x 64, an actor standing on it.
        let west = grid(&field(60, 64, 1, 6), walkable);
        let east = grid(&field(0, 4, 1, 6), walkable);
        let meshes = |coords: IVec2| match (coords.x, coords.y) {
            (0, 0) => PrecinctMesh::Ready(&west),
            (1, 0) => PrecinctMesh::Ready(&east),
            _ => PrecinctMesh::Missing,
        };
        let mut asked = query((61., 3.5), (67., 3.5));
        asked.actors = vec![standing(64., 3.75, false)];
        let route = route_of(meshes, &asked).unwrap();
        assert!(route.reached);
        assert!(clearance(&route, (64., 3.75)) > RING - 0.03, "{route:?}");
        assert!(
            route.waypoints.iter().any(|p| (p.x - 64.).abs() < 1e-3),
            "no point where it crosses the seam: {route:?}"
        );
    }

    fn route_of<'m>(
        meshes: impl Fn(IVec2) -> PrecinctMesh<'m>,
        query: &RouteQuery,
    ) -> Result<Route, RouteError> {
        find_route(meshes, |_| None, query)
    }
}
