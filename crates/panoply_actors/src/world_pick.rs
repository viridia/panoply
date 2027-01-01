//! Picking in the 3D view during play: what the pointer is over, and the cursor it shows there.

use bevy::{
    picking::{
        backend::{ray::RayMap, HitData, PointerHits},
        cursor::EntityCursor,
        events::PointerClick,
        hover::{generate_hovermap, update_interactions, HoverMap, PreviousHoverMap},
        pointer::{PointerAction, PointerButton, PointerId, PointerInput},
        PickingSystems,
    },
    platform::collections::HashMap,
    prelude::*,
    window::{CursorOptions, CustomCursor, CustomCursorImage, PrimaryWindow},
};
use panoply_core::{
    no_screen,
    realm_physics::{collision_groups, owner_pickable},
    GameMode, GameScreen, PrimaryCamera, Realm, RealmPhysics, Viewpoint,
};
use panoply_exemplar::{hover_cursor, OwnedAspects, DEFAULT_INTERACTION_CURSOR};
use panoply_saga::SagaHost;
use panoply_scenery::{nearer, ModelPick};

use crate::{
    actor_control::PlayerActor, actor_physics::WALKABLE_NORMAL_Y, bone_pick::BonePick, Actor, Pace,
    RouteTo,
};

/// How far from the camera a pointer's ray can hit something, in meters.
const PICK_RANGE: f32 = 500.;

/// How near the point a ground click sends the player to is near enough, in meters (R92).
const CLICK_REACH: f32 = 0.2;

/// How far out from a clicked wall the ground under the click is looked for: past the band the
/// navigation mesh leaves along a wall for the agent's radius.
const WALL_STEP_OUT: f32 = 0.4;

/// Below every backend but the window's, which reports at negative infinity.
const BACKSTOP_ORDER: f32 = f32::MIN;

/// How long the pointer must rest before the cursor hides, in seconds.
const CURSOR_IDLE_SECONDS: f32 = 1.;

/// The cursor shown over the world when nothing there can be interacted with.
const WORLD_CURSOR: &str = "pointer";

/// Each cursor's name, its image, and the pixel of the image that points. The interaction prompt
/// shows the same image as its icon. Faery's other cursors wait in `artwork/cursors/`, each to move
/// to `assets/cursors/` with the interaction that first names it.
const CURSORS: [(&str, &str, (u16, u16)); 7] = [
    (WORLD_CURSOR, "cursors/pointer.png", (2, 2)),
    (DEFAULT_INTERACTION_CURSOR, "cursors/hand.png", (5, 2)),
    ("open-chest", "cursors/chest-open.png", (16, 12)),
    ("open-door", "cursors/door-open.png", (12, 16)),
    ("read", "cursors/read.png", (16, 15)),
    ("speak", "cursors/speak.png", (16, 12)),
    ("attack", "cursors/sword.png", (12, 16)),
];

/// The image of the cursor called `name`, or of the default interaction cursor when no cursor has
/// that name.
pub(crate) fn cursor_image(name: &str) -> &'static str {
    let image = |wanted: &str| {
        CURSORS
            .iter()
            .find(|(name, ..)| *name == wanted)
            .map(|(_, path, _)| *path)
    };
    image(name)
        .or_else(|| image(DEFAULT_INTERACTION_CURSOR))
        .unwrap_or_default()
}

/// The cursors that interactions can name, which the game's screens show too, over what a click
/// activates. Filled at startup.
#[derive(Resource, Default)]
pub struct WorldCursors(HashMap<&'static str, EntityCursor>);

impl WorldCursors {
    /// The cursor called `name`. An unknown name is an error, and shows the default.
    pub fn get(&self, name: &str) -> &EntityCursor {
        self.0.get(name).unwrap_or_else(|| {
            error_once!("Unknown interaction cursor '{name}'");
            &self.0[DEFAULT_INTERACTION_CURSOR]
        })
    }
}

/// Stands behind everything in the world during play: the pointer is over it when it is over
/// nothing else, so it carries the game's own cursor, which the editor's panels do not get. Bevy
/// reads no [`EntityCursor`] from a window, or the window could serve.
#[derive(Component)]
pub(crate) struct WorldBackstop;

pub(crate) fn spawn_world_backstop(
    server: Res<AssetServer>,
    mut cursors: ResMut<WorldCursors>,
    mut commands: Commands,
) {
    for (name, path, hotspot) in CURSORS {
        let image = CustomCursorImage {
            handle: server.load(path),
            hotspot,
            ..default()
        };
        cursors
            .0
            .insert(name, EntityCursor::Custom(CustomCursor::Image(image)));
    }
    commands
        .spawn((
            Name::new("WorldBackstop"),
            WorldBackstop,
            cursors.get(WORLD_CURSOR).clone(),
        ))
        .observe(route_to_click);
}

/// A click on the world where nothing offers an interaction sends the player there at a trot, by
/// a route (R92). A click on the sky, which hits nothing, is ignored.
fn route_to_click(
    mut click: On<PointerClick>,
    mode: Res<State<GameMode>>,
    player: Query<Entity, With<PlayerActor>>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary || *mode.get() != GameMode::Play {
        return;
    }
    click.propagate(false);
    let (Some(goal), Ok(player)) = (click.hit.position, player.single()) else {
        return;
    };
    commands
        .entity(player)
        .insert(RouteTo::new(goal, CLICK_REACH, Pace::Trot.speed()));
}

pub(crate) fn add_cursor_hiding(app: &mut App) {
    app.add_systems(
        PreUpdate,
        (
            // Before picking, so that what a movement or a click is over counts from that frame.
            hide_idle_cursor.before(PickingSystems::ProcessInput),
            keep_hidden_cursor_from_hovering
                .in_set(PickingSystems::Hover)
                .after(generate_hovermap)
                .before(update_interactions),
        ),
    );
}

/// While the cursor is hidden, nothing becomes hovered, as when the camera turns and brings an
/// actor under it. What was hovered as it hid stays so until it leaves the pointer. [`Hovered`]
/// and the pointer's events are worked out from the [`HoverMap`] after this.
///
/// [`Hovered`]: bevy::picking::hover::Hovered
fn keep_hidden_cursor_from_hovering(
    options: Single<&CursorOptions, With<PrimaryWindow>>,
    previous: Res<PreviousHoverMap>,
    mut hover: ResMut<HoverMap>,
) {
    if options.visible {
        return;
    }
    let previous = previous.get(&PointerId::Mouse);
    if let Some(hovered) = hover.get_mut(&PointerId::Mouse) {
        hovered.retain(|entity, _| previous.is_some_and(|previous| previous.contains_key(entity)));
    }
}

/// Hides the cursor while it rests over the 3D view during play, as it would otherwise sit in the
/// middle of the scene while the player walks. It stays over the UI, and while a screen is open.
fn hide_idle_cursor(
    mut pointer: MessageReader<PointerInput>,
    time: Res<Time<Real>>,
    mode: Res<State<GameMode>>,
    screen: Option<Res<State<GameScreen>>>,
    // As of the last frame.
    hover: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    mut options: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut last_active: Local<f32>,
) {
    let active = pointer.read().any(|input| {
        input.pointer_id.is_mouse()
            && matches!(
                input.action,
                PointerAction::Move { .. } | PointerAction::Press(_)
            )
    });
    if active {
        *last_active = time.elapsed_secs();
    }
    let over_world = hover
        .get(&PointerId::Mouse)
        .is_some_and(|hovered| !hovered.keys().any(|entity| ui_nodes.contains(*entity)));
    let idle = time.elapsed_secs() - *last_active >= CURSOR_IDLE_SECONDS;
    let playing = *mode.get() == GameMode::Play && no_screen(screen);
    let visible = !(playing && over_world && idle);
    if options.visible != visible {
        options.visible = visible;
    }
}

/// Where a click on the world at `hit` asks a route to: the hit itself, unless the surface there
/// is too steep to stand on, a wall; then the first surface below a point stepped out from the wall
/// toward the side it faces. So a click on a wall's outside walks to its foot, not to the floor
/// just behind it, which is nearer.
fn ground_point(
    physics: &RealmPhysics,
    hit: Vec3,
    normal: Vec3,
    shown: impl Fn(Entity) -> bool,
) -> Vec3 {
    if normal.y >= WALKABLE_NORMAL_Y {
        return hit;
    }
    let out = Vec3::new(normal.x, 0., normal.z).normalize_or_zero();
    let down = Ray3d::new(hit + out * WALL_STEP_OUT, Dir3::NEG_Y);
    let groups = collision_groups::BLOCKING.difference(collision_groups::CANOPY);
    physics
        .pick(down, PICK_RANGE, groups, shown)
        .map_or(hit, |(_, distance)| down.get_point(distance))
}

/// A picking backend. Casts each pointer's ray into the viewed realm's colliders and the meshes of
/// models picked by them ([`ModelPick`]), and reports the first thing it hits if that offers an
/// interaction or is an actor, which a click targets, so that nothing is picked through a wall. Its cursor is set here, on that entity alone, so it follows the entries
/// offered at the moment; an actor that offers none shows the default interaction cursor, so that
/// the cursor changes over everything a click does not walk to. Actors stop the ray as walls do,
/// by their capsules, and some by their bones too ([`BonePick`]). The canopy is passed through
/// (D39), and so are the editor's markers, whatever is hidden, such as cutaways (R15), and what
/// has [`Pickable::IGNORE`], as the player's actor does. Every ray also reports the backstop, with the point
/// the ray first hits, if any, which a click on the backstop routes to.
pub(crate) fn pick_world(
    rays: Res<RayMap>,
    cameras: Query<&Camera, With<PrimaryCamera>>,
    viewpoint: Res<Viewpoint>,
    realms: Query<(Entity, &RealmPhysics, &Realm)>,
    mut models: ModelPick,
    bones: BonePick,
    targets: Query<(Option<&OwnedAspects>, Option<&EntityCursor>, Has<Actor>)>,
    pickable: Query<&Pickable>,
    cursors: Res<WorldCursors>,
    backstop: Single<Entity, With<WorldBackstop>>,
    visibility: Query<&InheritedVisibility>,
    host: Res<SagaHost>,
    // Read for the interactions' `when`, so the hits are written through commands.
    ecs: &World,
    mut commands: Commands,
) {
    let host = host.get();
    let shown = owner_pickable(&visibility, &pickable);
    let viewed = viewpoint.realm.and_then(|realm| realms.get(realm).ok());
    let groups = collision_groups::BLOCKING
        .union(collision_groups::ACTOR)
        .difference(collision_groups::CANOPY);
    for (&id, &ray) in rays.iter() {
        let Ok(camera) = cameras.get(id.camera) else {
            continue;
        };
        let Some((realm_entity, physics, realm)) = viewed else {
            continue;
        };
        let picked = nearer(
            physics.pick_surface(ray, PICK_RANGE, groups, &shown),
            models.pick(ray, PICK_RANGE, &realm.layer),
        );
        let picked = nearer(picked, bones.pick(ray, PICK_RANGE, realm_entity, &shown));
        let point = picked.map(|(_, distance, normal)| {
            ground_point(physics, ray.get_point(distance), normal, &shown)
        });
        commands.write_message(PointerHits::new(
            id.pointer,
            vec![(*backstop, HitData::new(id.camera, 0., point, None))],
            BACKSTOP_ORDER,
        ));
        let Some((target, distance, _)) = picked else {
            continue;
        };
        let Ok((aspects, current, actor)) = targets.get(target) else {
            continue;
        };
        let offered = aspects.and_then(|aspects| hover_cursor(aspects, ecs, host, target));
        let name = match offered {
            Some(name) => name,
            None if actor => DEFAULT_INTERACTION_CURSOR.to_owned(),
            None => continue,
        };
        let cursor = cursors.get(&name);
        if current != Some(cursor) {
            commands.entity(target).try_insert(cursor.clone());
        }
        let hit = HitData::new(id.camera, distance, Some(ray.get_point(distance)), None);
        commands.write_message(PointerHits::new(
            id.pointer,
            vec![(target, hit)],
            camera.order as f32,
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{
        camera::RenderTarget,
        picking::{hover::Hovered, pointer::Location, InteractionPlugin, PickingPlugin},
        state::app::StatesPlugin,
    };

    use super::*;

    #[derive(Resource, Default)]
    struct Clicks(Vec<Entity>);

    struct Fixture {
        app: App,
        window: Entity,
        backstop: Entity,
        actor: Entity,
    }

    impl Fixture {
        /// The pointer has just moved, onto the backstop.
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((StatesPlugin, PickingPlugin, InteractionPlugin))
                .insert_state(GameMode::Play)
                .add_sub_state::<GameScreen>()
                .init_resource::<Time<Real>>()
                .init_resource::<Clicks>()
                .add_observer(|click: On<PointerClick>, mut clicks: ResMut<Clicks>| {
                    if click.entity == click.original_event_target() {
                        clicks.0.push(click.entity);
                    }
                });
            add_cursor_hiding(&mut app);
            let world = app.world_mut();
            world.spawn(PointerId::Mouse);
            let window = world.spawn((Window::default(), PrimaryWindow)).id();
            let backstop = world.spawn_empty().id();
            let actor = world.spawn(Hovered::default()).id();
            let mut fixture = Self {
                app,
                window,
                backstop,
                actor,
            };
            fixture.input(PointerAction::Move { delta: Vec2::ONE });
            fixture.frame(backstop);
            fixture
        }

        fn input(&mut self, action: PointerAction) {
            let target = RenderTarget::default()
                .normalize(Some(self.window))
                .unwrap();
            let location = Location {
                target,
                position: Vec2::ZERO,
            };
            self.app.world_mut().write_message(PointerInput::new(
                PointerId::Mouse,
                location,
                action,
            ));
        }

        /// Runs a frame with the pointer over `under`.
        fn frame(&mut self, under: Entity) {
            let hit = HitData::new(self.window, 0., None, None);
            self.app.world_mut().write_message(PointerHits::new(
                PointerId::Mouse,
                vec![(under, hit)],
                0.,
            ));
            self.app.update();
        }

        /// Runs a frame after the pointer has rested long enough for the cursor to hide.
        fn rest(&mut self, under: Entity) {
            self.app
                .world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_secs_f32(CURSOR_IDLE_SECONDS * 2.));
            self.frame(under);
        }

        fn visible(&self) -> bool {
            let options = self.app.world().get::<CursorOptions>(self.window);
            options.unwrap().visible
        }

        fn hovered(&self, entity: Entity) -> bool {
            self.app.world().get::<Hovered>(entity).unwrap().get()
        }
    }

    #[test]
    fn what_moves_under_a_hidden_cursor_is_hovered_once_the_pointer_moves() {
        let mut fixture = Fixture::new();
        let (backstop, actor) = (fixture.backstop, fixture.actor);
        let slot = fixture
            .app
            .world_mut()
            .spawn((Node::default(), Hovered::default()))
            .id();
        assert!(fixture.visible());
        fixture.rest(backstop);
        assert!(!fixture.visible());
        for under in [slot, actor] {
            // Twice, as what a frame drops must not count as hovered in the next.
            for _ in 0..2 {
                fixture.frame(under);
                assert!(!fixture.hovered(under));
                assert!(!fixture.visible());
            }
        }
        fixture.input(PointerAction::Move { delta: Vec2::ONE });
        fixture.frame(actor);
        assert!(fixture.visible());
        assert!(fixture.hovered(actor));
    }

    #[test]
    fn what_was_hovered_stays_so_until_it_leaves_a_hidden_cursor() {
        let mut fixture = Fixture::new();
        let (backstop, actor) = (fixture.backstop, fixture.actor);
        fixture.frame(actor);
        fixture.rest(actor);
        fixture.frame(actor);
        assert!(!fixture.visible());
        assert!(fixture.hovered(actor));
        fixture.frame(backstop);
        assert!(!fixture.hovered(actor));
        fixture.frame(actor);
        assert!(!fixture.hovered(actor));
    }

    #[test]
    fn a_click_with_the_cursor_hidden_lands() {
        let mut fixture = Fixture::new();
        let (backstop, actor) = (fixture.backstop, fixture.actor);
        fixture.rest(backstop);
        fixture.frame(actor);
        assert!(!fixture.visible());
        fixture.input(PointerAction::Press(PointerButton::Primary));
        fixture.frame(actor);
        assert!(fixture.visible());
        fixture.input(PointerAction::Release(PointerButton::Primary));
        fixture.frame(actor);
        assert_eq!(fixture.app.world().resource::<Clicks>().0, [actor]);
    }

    #[test]
    fn an_open_screen_shows_the_cursor() {
        let mut fixture = Fixture::new();
        let (backstop, actor) = (fixture.backstop, fixture.actor);
        fixture.rest(backstop);
        assert!(!fixture.visible());
        fixture
            .app
            .world_mut()
            .resource_mut::<NextState<GameScreen>>()
            .set(GameScreen::CharacterMenu);
        // The state changes after picking, so the cursor shows in the frame after.
        fixture.frame(actor);
        fixture.rest(actor);
        assert!(fixture.visible());
        assert!(fixture.hovered(actor));
    }
}
