//! The player's target ([portraits.md](../../../docs/portraits.md), Targeting): one actor, set by a
//! click on it or by a conversation with it, and cleared when it dies or despawns, leaves the
//! player's realm or [`TARGET_RANGE`], when play ends, or by Escape. A target that can be attacked
//! is marked by a pulsing ring on the ground, as faery's `TargetingCircle`.

use bevy::{
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    picking::{events::PointerClick, pointer::PointerButton},
    prelude::*,
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, Realm};
use panoply_exemplar::{interactions_of, OwnedAspects};

use crate::{Actor, HealthState, PlayerActor};

/// How far from the player a target stays targeted, in meters, as faery's.
pub const TARGET_RANGE: f32 = 12.0;

/// The interaction of an actor that can be attacked (`combatant.saga`'s), which stands for one
/// that is not friendly until combat gives actors sides.
pub const ATTACK_INTERACTION: &str = "attack";

/// The player's target, if any.
#[derive(Resource, Reflect, Debug, Default, Clone, PartialEq)]
#[reflect(Resource)]
pub struct PlayerTarget(pub Option<Entity>);

/// Lets go of the target.
#[derive(InputAction)]
#[action(path = "target.clear", output = bool, intent = Button)]
pub struct ClearTarget;

/// The target's keys, active in play while there is a target. Above the game's menus, so that
/// Escape lets go of the target before it opens the system menu; below a dialog's claim on every
/// key, so that it never takes a screen's Escape.
#[derive(InputContext)]
#[context(path = "target", tick = Render, priority = 20)]
pub struct TargetControl;

/// One of the two rings marking a target.
#[derive(Component)]
struct TargetRing {
    outer: bool,
}

const RING_COLOR: Srgba = Srgba::rgb(1.0, 1.0, 0.0);

/// Above the ground, so that the ring is not lost in it.
const RING_LIFT: f32 = 0.05;

pub(crate) struct TargetPlugin;

impl Plugin for TargetPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PlayerTarget>()
            .init_resource::<PlayerTarget>()
            .add_context::<TargetControl>(|context| {
                context.active_if(targeting);
                context.bind::<ClearTarget>(KeyCode::Escape).consume();
            })
            .add_systems(Startup, (spawn_target_control, spawn_target_rings))
            .add_systems(Update, (keep_target, show_target_ring).chain())
            .add_systems(OnExit(GameMode::Play), forget_target)
            .add_observer(target_clicked);
    }
}

/// In play, with a target.
fn targeting(mode: Option<Res<State<GameMode>>>, target: Res<PlayerTarget>) -> bool {
    mode.is_some_and(|mode| *mode.get() == GameMode::Play) && target.0.is_some()
}

fn spawn_target_control(mut commands: Commands) {
    commands.spawn((Name::new("TargetControl"), TargetControl));
}

/// A click on an actor in play targets it, whatever it offers. The player's own actor is never
/// reported by the pick, so it is never targeted.
fn target_clicked(
    mut click: On<PointerClick>,
    mode: Res<State<GameMode>>,
    actors: Query<(), (With<Actor>, Without<PlayerActor>)>,
    mut target: ResMut<PlayerTarget>,
) {
    if click.button != PointerButton::Primary
        || *mode.get() != GameMode::Play
        || !actors.contains(click.entity)
    {
        return;
    }
    click.propagate(false);
    target.set_if_neq(PlayerTarget(Some(click.entity)));
}

/// Whether a target at `at`, in `realm`, alive or not, stays targeted by a player at `player_at`
/// in `player_realm`.
fn keeps(realm: Entity, at: Vec3, dead: bool, player_realm: Entity, player_at: Vec3) -> bool {
    !dead && realm == player_realm && at.distance(player_at) <= TARGET_RANGE
}

/// Clears the target on Escape, or once it no longer [`keeps`].
fn keep_target(
    input: ContextActions<TargetControl>,
    mut target: ResMut<PlayerTarget>,
    actors: Query<(&Actor, &GlobalTransform, Option<&HealthState>)>,
    player: Query<(&Actor, &GlobalTransform), With<PlayerActor>>,
) {
    let Some(entity) = target.0 else {
        return;
    };
    let kept = !input.fired::<ClearTarget>()
        && actors.get(entity).is_ok_and(|(actor, at, health)| {
            let dead = health.is_some_and(HealthState::dead);
            player.single().map_or(!dead, |(player, player_at)| {
                keeps(
                    actor.realm,
                    at.translation(),
                    dead,
                    player.realm,
                    player_at.translation(),
                )
            })
        });
    if !kept {
        target.0 = None;
    }
}

fn forget_target(mut target: ResMut<PlayerTarget>) {
    target.set_if_neq(PlayerTarget(None));
}

/// Faery's two rings, flat on the ground, hidden until a target can be attacked: until it declares
/// an [`ATTACK_INTERACTION`], offered or not.
fn spawn_target_rings(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (outer, inner_radius, outer_radius) in [(false, 0.4, 0.5), (true, 0.56, 0.59)] {
        commands.spawn((
            Name::new(if outer {
                "TargetRingOuter"
            } else {
                "TargetRingInner"
            }),
            TargetRing { outer },
            Mesh3d(
                meshes.add(
                    Annulus::new(inner_radius, outer_radius)
                        .mesh()
                        .resolution(32),
                ),
            ),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: RING_COLOR.into(),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
            // The target's realm's, once there is one.
            RenderLayers::none(),
            NotShadowCaster,
        ));
    }
}

/// Places the rings under a target that can be attacked, on its realm's layer, pulsing in opacity
/// and size as faery's did, and hides them otherwise.
fn show_target_ring(
    time: Res<Time>,
    target: Res<PlayerTarget>,
    actors: Query<(&Actor, &GlobalTransform, &OwnedAspects)>,
    realms: Query<&Realm>,
    mut rings: Query<(
        &TargetRing,
        &mut Transform,
        &mut Visibility,
        &mut RenderLayers,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let shown = target
        .0
        .and_then(|entity| actors.get(entity).ok())
        .filter(|(_, _, aspects)| {
            interactions_of(aspects).any(|interaction| interaction.name() == ATTACK_INTERACTION)
        })
        .and_then(|(actor, at, _)| Some((at.translation(), &realms.get(actor.realm).ok()?.layer)));
    let t = time.elapsed_secs();
    for (ring, mut transform, mut visibility, mut layers, material) in &mut rings {
        let Some((at, layer)) = shown else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        if *layers != *layer {
            *layers = layer.clone();
        }
        let (alpha, scale) = if ring.outer {
            ((t * 4.0).sin() * 0.1 + 0.2, (t * 2.0).sin() * 0.04 + 1.0)
        } else {
            ((t * 3.0).sin() * 0.1 + 0.4, 1.0)
        };
        // The annulus lies in the xy plane; turned to lie flat.
        *transform = Transform::from_translation(at + Vec3::Y * RING_LIFT)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::splat(scale));
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.base_color.set_alpha(alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_kept_while_alive_near_and_in_the_realm() {
        let realm = Entity::from_raw_u32(1).unwrap();
        let other = Entity::from_raw_u32(2).unwrap();
        let near = Vec3::new(TARGET_RANGE - 0.5, 0.0, 0.0);
        let far = Vec3::new(TARGET_RANGE + 0.5, 0.0, 0.0);
        assert!(keeps(realm, near, false, realm, Vec3::ZERO));
        assert!(!keeps(realm, near, true, realm, Vec3::ZERO));
        assert!(!keeps(realm, far, false, realm, Vec3::ZERO));
        assert!(!keeps(other, near, false, realm, Vec3::ZERO));
    }
}
