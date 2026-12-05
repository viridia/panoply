//! Routes over the fixtures' meshes (`fixture.rs`): the lair at (0, 0) and the village at (1, 0)
//! side by side, with each search's time printed (`cargo test --test route -- --nocapture`), and
//! the goal lab at (0, 3) alone.

use std::{path::PathBuf, time::Instant};

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};
use panoply_nav::{
    clipping, find_route, NavAreaKind, NavCosts, NavEdge, NavInput, NavMesh, PrecinctMesh,
    PrecinctSide, Route, RouteActor, RouteQuery,
};
use panoply_scenery::PRECINCT_SIZE_F;

fn mesh(name: &str) -> NavMesh {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    clipping::build(&NavInput::read(&path).unwrap())
}

/// The middle of a polygon, in its precinct's coordinates.
fn middle(mesh: &NavMesh, polygon: usize) -> Vec3 {
    let vertices = &mesh.polygons[polygon].vertices;
    vertices
        .iter()
        .map(|&v| mesh.vertices[v as usize])
        .sum::<Vec3>()
        / vertices.len() as f32
}

fn timed(label: &str, route: impl FnOnce() -> Route) -> Route {
    let start = Instant::now();
    let route = route();
    println!(
        "{label}: {:.2} ms, {} waypoints, reached {}",
        start.elapsed().as_secs_f64() * 1000.,
        route.waypoints.len(),
        route.reached
    );
    route
}

#[test]
fn routes_cross_from_the_lair_into_the_village() {
    let (lair, village) = (
        mesh("playground-0-0.msgpack"),
        mesh("playground-1-0.msgpack"),
    );
    let meshes = |coords: IVec2| match (coords.x, coords.y) {
        (0, 0) => PrecinctMesh::Ready(&lair),
        (1, 0) => PrecinctMesh::Ready(&village),
        _ => PrecinctMesh::Missing,
    };

    // From a lair polygon on its seam with the village, to the village's walkable polygon
    // nearest the village's middle.
    let on_seam = lair
        .polygons
        .iter()
        .position(|p| p.edges.contains(&NavEdge::Boundary(PrecinctSide::PosX)))
        .expect("the lair has no polygon on its +x side");
    let start = middle(&lair, on_seam);
    let centre = Vec3::new(PRECINCT_SIZE_F / 2., 0., PRECINCT_SIZE_F / 2.);
    let goal = (0..village.polygons.len())
        .filter(|&p| village.polygons[p].area == NavAreaKind::Walkable)
        .map(|p| middle(&village, p))
        .min_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre)))
        .unwrap()
        + Vec3::X * PRECINCT_SIZE_F;

    let query = RouteQuery {
        start,
        goal,
        reach: 0.,
        costs: NavCosts::default(),
        agent_radius: 0.3,
        actors: Vec::new(),
    };
    let route = timed("lair to village", || {
        find_route(meshes, |_| None, &query).unwrap()
    });
    assert!(route.reached, "{route:?}");
    assert!(
        route
            .waypoints
            .windows(2)
            .any(|pair| pair[0].x < PRECINCT_SIZE_F && pair[1].x >= PRECINCT_SIZE_F),
        "the route does not cross the seam: {route:?}"
    );
    assert!(route.waypoints.last().unwrap().distance(goal) < 1e-3);

    // A goal high over the village, which no route reaches: the search runs until its box or its
    // cap is spent, the slowest case.
    let query = RouteQuery {
        goal: goal + Vec3::Y * 50.,
        ..query
    };
    let route = timed("unreachable", || {
        find_route(meshes, |_| None, &query).unwrap()
    });
    assert!(!route.reached, "{route:?}");
}

/// How near a route's segments come to `c`, seen from above.
fn clearance(route: &Route, c: Vec2) -> f32 {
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

#[test]
fn routes_past_the_lab_bystanders_keep_their_distance() {
    // The goal lab's path stage: its actor's leg east along the pen's south fence, past the three
    // bystanders there, each moved about where it stands, as the push moves them; and the player in
    // the pen. Their rings, with the full margin, are 0.9 m.
    let lab = mesh("playground-0-3.msgpack");
    let meshes = |coords: IVec2| {
        if coords == IVec2::new(0, 3) {
            PrecinctMesh::Ready(&lab)
        } else {
            PrecinctMesh::Missing
        }
    };
    let placed = [
        Vec3::new(5.28, 0., 207.51),
        Vec3::new(7.15, 0., 206.63),
        Vec3::new(8.72, 0., 205.99),
    ];
    let player = Vec3::new(8.5, 0.01, 214.);
    let steps = [-0.4, 0., 0.4];
    let moves: Vec<Vec3> = steps
        .iter()
        .flat_map(|&x| steps.iter().map(move |&z| Vec3::new(x, 0., z)))
        .collect();
    for &a in &moves {
        for &b in &moves {
            for &c in &moves {
                let bystanders = [placed[0] + a, placed[1] + b, placed[2] + c];
                let actors = bystanders
                    .iter()
                    .chain([&player])
                    .map(|&position| RouteActor {
                        position,
                        radius: 0.3,
                        immovable: false,
                    })
                    .collect();
                let query = RouteQuery {
                    start: Vec3::new(1.75, 0.01, 207.8),
                    goal: Vec3::new(11.75, 0., 207.5),
                    reach: 0.,
                    costs: NavCosts::default(),
                    agent_radius: 0.3,
                    actors,
                };
                let route = find_route(meshes, |_| None, &query).unwrap();
                assert!(route.reached, "{bystanders:?}: {route:?}");
                for p in bystanders {
                    let near = clearance(&route, p.xz());
                    assert!(
                        near > 0.87,
                        "{near} from {p}, among {bystanders:?}: {route:?}"
                    );
                }
            }
        }
    }
}
