//! Debug views: rapier's debug render of the viewpoint realm's colliders, drawn with gizmos.

use std::time::Duration;

use bevy::{
    camera::visibility::RenderLayers,
    platform::collections::HashSet,
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsDeferred, SettingsGroup},
};
use bevy_action_map::prelude::*;
use panoply_actors::{
    foe_arc_reach, probe_box, start_fight_over, Actor, ActorMotion, ActorScale, CollisionSize,
    PlayerActor,
};
use panoply_core::{
    realm_physics::{collision_groups, group_filter},
    GameMode, Realm, RealmPhysics, ToBevy, ToRapier, Viewpoint,
};
use panoply_goals::{dump_trees, Goals};
use panoply_terrain::Parcel;
use rapier3d::{
    pipeline::{DebugColor, DebugRenderBackend, DebugRenderMode, DebugRenderObject},
    prelude::{DebugRenderPipeline, DebugRenderStyle, Group, Ray},
};

/// Which debug views are drawn, saved between runs.
#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "debug_views")]
pub struct DebugViews {
    /// Draw physics colliders.
    pub physics: bool,
    /// Collision groups to draw (`panoply_core::realm_physics::collision_groups`) as bits.
    pub physics_groups: u32,
    /// In scenery mode, draw the tile grid over the precinct under the pointer.
    pub tile_grid: bool,
    /// In scenery mode, outline the current tier's cutaways (`cutaway_tool`).
    pub cutaways: bool,
    /// Draw each precinct's navigation mesh (`nav_view`).
    pub navigation: bool,
    /// While editing, mark and name the viewed realm's nav points (`nav_point_markers`).
    pub nav_points: bool,
    /// Draw portals' apertures (`portal_gizmos`).
    pub portals: bool,
    /// In scenery mode, show the selected actor's portrait in the top right corner.
    pub portraits: bool,
    /// In scenery mode, show each labelled scenery instance's label in the selected precinct
    /// (`instance_labels`).
    pub instance_labels: bool,
    /// In scenery mode, fill markers' areas (`marker_overlays`), which tints the ground in them;
    /// their outlines are drawn regardless.
    pub area_fills: bool,
    /// Draw what E finds from where the player stands: the interaction probe's box and, for combat,
    /// the arc a foe is chosen from.
    pub probe: bool,
}

impl Default for DebugViews {
    fn default() -> Self {
        Self {
            physics: false,
            physics_groups: Group::ALL.bits(),
            tile_grid: true,
            cutaways: false,
            navigation: false,
            nav_points: false,
            portals: false,
            portraits: false,
            instance_labels: false,
            area_fills: true,
            probe: false,
        }
    }
}

/// What a ray cast straight down at the view center hits, while physics drawing is on; `None`
/// if nothing is under it. Drawn as a marker.
#[derive(Resource, Reflect, Default, Debug)]
#[reflect(Resource)]
pub struct GroundProbe {
    pub hit: Option<Vec3>,
    /// Collision groups (`collision_groups`) the hit collider belongs to, as bits; 0 for no hit.
    pub groups: u32,
}

/// Actors' capsules, drawn where the actor is drawn: cyan, against rapier's orange.
const ACTOR_COLOR: Color = Color::srgb(0.1, 0.9, 1.0);

/// Gizmos for physics drawing, on the viewpoint realm's layer.
#[derive(GizmoConfigGroup, Reflect, Default)]
struct PhysicsGizmos;

/// Toggle physics drawing.
#[derive(InputAction)]
#[action(path = "debug_views.toggle_physics", output = bool, intent = Button)]
pub struct TogglePhysics;

/// Log the goal trees of each actor in the viewpoint's realm.
#[derive(InputAction)]
#[action(path = "debug_views.dump_goals", output = bool, intent = Button)]
pub struct DumpGoals;

/// Start the fight over, won or lost.
#[derive(InputAction)]
#[action(path = "debug_views.start_fight_over", output = bool, intent = Button)]
pub struct StartFightOver;

/// Debug view shortcuts.
#[derive(InputContext)]
#[context(path = "debug_views", tick = Render)]
pub struct DebugViewControl;

#[derive(Resource, Deref, DerefMut)]
struct PhysicsDebugRender(DebugRenderPipeline);

pub struct DebugViewsPlugin;

impl Plugin for DebugViewsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_gizmo_config(
            PhysicsGizmos,
            GizmoConfig {
                // Lines lie on the ground they outline, so pull them forward to keep them visible.
                depth_bias: -0.001,
                // Drawn nowhere until `follow_view_realm` knows the realm.
                render_layers: RenderLayers::none(),
                ..default()
            },
        )
        .init_resource::<GroundProbe>()
        .insert_resource(PhysicsDebugRender(DebugRenderPipeline::new(
            DebugRenderStyle::default(),
            DebugRenderMode::COLLIDER_SHAPES,
        )))
        .add_context::<DebugViewControl>(|context| {
            context.bind::<TogglePhysics>(KeyCode::F3);
            context.bind::<DumpGoals>(KeyCode::F4);
            context.bind::<StartFightOver>(KeyCode::F5);
        })
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Name::new("DebugViewControl"), DebugViewControl));
        })
        .add_systems(
            Update,
            (
                follow_view_realm,
                (toggle_physics, draw_physics).chain(),
                draw_probe,
                dump_goals,
                ask_fight_over.run_if(in_state(GameMode::Play)),
            ),
        );
    }
}

fn ask_fight_over(input: ContextActions<DebugViewControl>, mut commands: Commands) {
    if input.fired::<StartFightOver>() {
        commands.run_system_cached(start_fight_over);
    }
}

fn dump_goals(
    input: ContextActions<DebugViewControl>,
    viewpoint: Res<Viewpoint>,
    actors: Query<(Entity, &Actor, Option<&Name>), With<Goals>>,
    mut commands: Commands,
) {
    if !input.fired::<DumpGoals>() {
        return;
    }
    let shown: Vec<(Entity, String)> = actors
        .iter()
        .filter(|(_, actor, _)| Some(actor.realm) == viewpoint.realm)
        .map(|(entity, _, name)| (entity, name.map_or(entity.to_string(), Name::to_string)))
        .collect();
    commands.queue(move |world: &mut World| {
        if shown.is_empty() {
            info!("No actor in the viewpoint's realm has goals");
        }
        for (actor, name) in shown {
            info!("Goals of {name}:\n{}", dump_trees(world, actor));
        }
    });
}

fn toggle_physics(
    input: ContextActions<DebugViewControl>,
    mut views: ResMut<DebugViews>,
    mut commands: Commands,
) {
    if input.fired::<TogglePhysics>() {
        views.physics = !views.physics;
        commands.queue(SaveSettingsDeferred(Duration::from_secs_f32(0.5)));
    }
}

/// Puts physics drawing on the layer of the viewpoint's realm alone. The realms' coordinates
/// overlap, so on another's layer the lines would show in its views too: a portal's, or the hidden
/// realm's that contour thumbnails are drawn in. Layer 0, the HUD camera's, would draw them again
/// through its 2D projection.
fn follow_view_realm(
    viewpoint: Res<Viewpoint>,
    realms: Query<&Realm>,
    mut configs: ResMut<GizmoConfigStore>,
) {
    let layers = viewpoint
        .realm
        .and_then(|realm| realms.get(realm).ok())
        .map_or(RenderLayers::none(), |realm| realm.layer.clone());
    if configs.config::<PhysicsGizmos>().0.render_layers != layers {
        configs.config_mut::<PhysicsGizmos>().0.render_layers = layers;
    }
}

/// Draws the colliders of the viewpoint's realm: those of parcels (ground, trees, canopy) only
/// for shown parcels (D20), since all of them would be millions of lines, every scenery
/// collider, and the capsules of actors with physics.
fn draw_physics(
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    q_realms: Query<&RealmPhysics>,
    q_parcels: Query<(Entity, &Visibility), With<Parcel>>,
    q_actors: Query<
        (
            &Actor,
            &Transform,
            Option<&CollisionSize>,
            Option<&ActorScale>,
        ),
        With<ActorMotion>,
    >,
    mut pipeline: ResMut<PhysicsDebugRender>,
    mut probe: ResMut<GroundProbe>,
    mut gizmos: Gizmos<PhysicsGizmos>,
) {
    let physics = views
        .physics
        .then(|| viewpoint.realm.and_then(|realm| q_realms.get(realm).ok()))
        .flatten();
    let Some(physics) = physics else {
        *probe = GroundProbe::default();
        return;
    };

    let shown_parcels = q_parcels
        .iter()
        .filter(|(_, visibility)| **visibility != Visibility::Hidden)
        .map(|(entity, _)| entity.to_bits() as u128)
        .collect();
    let mut backend = GizmoBackend {
        gizmos: &mut gizmos,
        groups: Group::from_bits_truncate(views.physics_groups),
        shown_parcels,
    };
    physics.world().debug_render(&mut pipeline, &mut backend);

    // Actors' capsules are drawn here rather than by rapier, which would draw their colliders where
    // the last tick left them, stepping at the tick rate behind the smoothly drawn actor.
    if backend.groups.contains(collision_groups::ACTOR) {
        for (actor, transform, size, scale) in &q_actors {
            if viewpoint.realm != Some(actor.realm) {
                continue;
            }
            let size = size.cloned().unwrap_or_default().scaled_by(scale);
            let length = (size.height - 2.0 * size.radius).max(0.0);
            gizmos.primitive_3d(
                &Capsule3d::new(size.radius, length),
                Isometry3d::from_translation(transform.translation + Vec3::Y * size.height * 0.5),
                ACTOR_COLOR,
            );
        }
    }

    let origin = viewpoint.position + Vec3::Y * 1000.;
    let ray = Ray::new(origin.to_rapier(), Vec3::NEG_Y.to_rapier());
    // The view follows the player, whose capsule would otherwise be what it hits.
    let hit = physics.world().cast_ray(
        &ray,
        2000.,
        true,
        group_filter(Group::ALL.difference(collision_groups::ACTOR)),
    );
    probe.hit = hit.map(|(_, distance)| ray.point_at(distance).to_bevy());
    probe.groups = hit
        .and_then(|(handle, _)| physics.world().colliders.get(handle))
        .map_or(0, |collider| collider.collision_groups().memberships.bits());
    if let Some(hit) = probe.hit {
        gizmos.sphere(Isometry3d::from_translation(hit), 0.25, Color::WHITE);
    }
}

const PROBE_COLOR: Color = Color::srgb(0.4, 1.0, 0.4);
const FOE_ARC_COLOR: Color = Color::srgb(1.0, 0.3, 0.3);

/// How far above the player's feet the arc is drawn, clear of the ground, in meters.
const FOE_ARC_LIFT: f32 = 0.1;

/// Draws the interaction probe's box, and the arc round the player that a foe's body must be in for
/// E to find him in combat, in combat or not.
fn draw_probe(
    views: Res<DebugViews>,
    viewpoint: Res<Viewpoint>,
    players: Query<
        (
            &Actor,
            &ActorMotion,
            &Transform,
            Option<&CollisionSize>,
            Option<&ActorScale>,
        ),
        With<PlayerActor>,
    >,
    mut gizmos: Gizmos<PhysicsGizmos>,
) {
    if !views.probe {
        return;
    }
    let Ok((actor, motion, transform, size, scale)) = players.single() else {
        return;
    };
    if viewpoint.realm != Some(actor.realm) {
        return;
    }
    let size = size.cloned().unwrap_or_default().scaled_by(scale);
    let facing = Quat::from_rotation_y(motion.facing);
    let (center, extent) = probe_box(&size);
    gizmos.primitive_3d(
        &Cuboid::from_size(extent),
        Isometry3d::new(transform.translation + facing * center, facing),
        PROBE_COLOR,
    );
    // A point each degree, all the way round, from straight behind.
    let outline = (-180..=180).map(|degrees| {
        let angle = (degrees as f32).to_radians();
        let ahead = facing * Quat::from_rotation_y(angle) * Vec3::Z;
        transform.translation + ahead * foe_arc_reach(angle) + Vec3::Y * FOE_ARC_LIFT
    });
    gizmos.linestrip(outline, FOE_ARC_COLOR);
}

struct GizmoBackend<'a, 'w, 's> {
    gizmos: &'a mut Gizmos<'w, 's, PhysicsGizmos>,
    groups: Group,
    /// Entity bits of shown parcels, matched against each collider's `user_data`.
    shown_parcels: HashSet<u128>,
}

impl DebugRenderBackend for GizmoBackend<'_, '_, '_> {
    fn filter_object(&self, object: DebugRenderObject) -> bool {
        match object {
            DebugRenderObject::Collider(_, collider) => {
                let memberships = collider.collision_groups().memberships;
                // Scenery colliders are a few lines each, so all of them are drawn. Actors are
                // drawn by `draw_physics`.
                memberships.intersects(self.groups.difference(collision_groups::ACTOR))
                    && (!memberships.intersects(collision_groups::PARCEL)
                        || self.shown_parcels.contains(&collider.user_data))
            }
            _ => true,
        }
    }

    fn draw_line(
        &mut self,
        _object: DebugRenderObject,
        a: rapier3d::math::Vec3,
        b: rapier3d::math::Vec3,
        color: DebugColor,
    ) {
        self.gizmos.line(
            a.to_bevy(),
            b.to_bevy(),
            Color::hsla(color[0], color[1], color[2], color[3]),
        );
    }
}
