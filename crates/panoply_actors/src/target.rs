//! The player's target ([portraits.md](../../../docs/portraits.md), Targeting): one actor, set by a
//! click on it, by Tab, or by a conversation with it, and cleared when it dies or despawns, leaves the
//! player's realm or [`TARGET_RANGE`], when play ends, or by Escape. When one dies in a fight, the
//! nearest engaged foe is the next. A target that can be attacked is marked by a pulsing ring on the
//! ground, as faery's `TargetingCircle`.

use bevy::{
    annotations::{Step, Unit, ValueRange},
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    picking::{events::PointerClick, pointer::PointerButton},
    prelude::*,
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, GameScreen, Realm};
use panoply_exemplar::{first_enabled, interactions_of, OwnedAspects};
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, SagaHost, VMError};

use crate::{
    action_bar::perform_interaction,
    actor_physics::capsule,
    heading_toward,
    hit_reaction::shown_dead,
    interaction_approach::{self, approach_to_interact},
    Actor, ActorScale, CollisionSize, Engaged, HealthState, PlayerActor, TurnTo, UnseenBlows,
};

/// How far from the player a target stays targeted, in meters, as faery's.
pub const TARGET_RANGE: f32 = 12.0;

/// The interaction of an actor that can be attacked (`combatant.saga`'s), which stands for one
/// that is not friendly until combat gives actors sides.
pub const ATTACK_INTERACTION: &str = "attack";

/// The interaction that targets an actor (`combatant.saga`'s). It takes no time, so the player may
/// target while an action of theirs plays out.
pub(crate) const TARGET_INTERACTION: &str = "target";

/// The player's target, if any.
#[derive(Resource, Reflect, Debug, Default, Clone, PartialEq)]
#[reflect(Resource)]
pub struct PlayerTarget(pub Option<Entity>);

/// How targeting feels. A resource so that it can be tuned in the inspector.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource, Default)]
pub struct TargetStyle {
    /// How long a target that dies stays the target, from when the blow is seen to connect and its
    /// fall begins.
    #[reflect(@Step(0.05), @Unit("s"), @ValueRange(0.0..=3.0))]
    pub linger: f32,
}

impl Default for TargetStyle {
    fn default() -> Self {
        Self { linger: 0.75 }
    }
}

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

/// Targets the next combatant clockwise around the player.
#[derive(InputAction)]
#[action(path = "target.next", output = bool, intent = Button)]
pub struct TargetNext;

/// Targets the next combatant counterclockwise.
#[derive(InputAction)]
#[action(path = "target.previous", output = bool, intent = Button)]
pub struct TargetPrevious;

/// The keys that choose a target, in play with no screen open. They consume Tab, which would
/// otherwise move focus into the editor's panel.
#[derive(InputContext)]
#[context(path = "target.choice", tick = Render)]
pub struct TargetChoice;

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
            .register_type::<TargetStyle>()
            .init_resource::<TargetStyle>()
            .add_context::<TargetControl>(|context| {
                context.active_if(targeting);
                context.bind::<ClearTarget>(KeyCode::Escape).consume();
            })
            .add_context::<TargetChoice>(|context| {
                context.active_in_state(GameScreen::None);
                context.bind::<TargetNext>(KeyCode::Tab).press().consume();
                context
                    .bind::<TargetPrevious>(KeyCode::Tab)
                    .with(ModifierKey::Shift)
                    .press()
                    .consume();
            })
            .add_systems(Startup, (spawn_target_control, spawn_target_rings))
            .add_systems(
                Update,
                (
                    choose_target.run_if(in_state(GameScreen::None)),
                    release_target,
                    keep_target,
                    sound_target_change,
                    show_target_ring,
                )
                    .chain(),
            )
            .add_systems(OnExit(GameMode::Play), forget_target)
            .add_observer(target_clicked);
    }
}

/// Adds `target(actor)`, which makes the actor the player's target, and `targeted(actor)`, whether
/// it is, to the host: interactions decide what targets, as an attack's first use does.
pub(crate) fn add_target_commands(host: &mut HostState) {
    let actor = || {
        vec![HostParam {
            name: "actor".into(),
            ty: ExprType::Entity,
        }]
    };
    host.add_command("target", target_command, actor());
    host.add_function("targeted", targeted, actor(), ExprType::Boolean);
}

/// `target(actor)`, an effect's host command.
fn target_command(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let actor: Entity = ctx.arg()?;
    ctx.queue(move |world: &mut World| {
        world
            .resource_mut::<PlayerTarget>()
            .set_if_neq(PlayerTarget(Some(actor)));
    })
}

/// `targeted(actor)`, a host function.
fn targeted(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let actor: Entity = ctx.arg()?;
    let targeted = ctx
        .resource::<PlayerTarget>()
        .is_some_and(|target| target.0 == Some(actor));
    ctx.ret(targeted)
}

/// In play, with a target.
fn targeting(mode: Option<Res<State<GameMode>>>, target: Res<PlayerTarget>) -> bool {
    mode.is_some_and(|mode| *mode.get() == GameMode::Play) && target.0.is_some()
}

fn spawn_target_control(mut commands: Commands) {
    commands.spawn((Name::new("TargetControl"), TargetControl));
    commands.spawn((Name::new("TargetChoice"), TargetChoice));
}

/// Whether an actor can be fought: it declares an [`ATTACK_INTERACTION`], offered or not.
pub(crate) fn is_combatant(aspects: &OwnedAspects) -> bool {
    interactions_of(aspects).any(|interaction| interaction.name() == ATTACK_INTERACTION)
}

/// The next of `around`, each at an offset from the player, clockwise from `current` as seen from
/// above, or counterclockwise. Those in one direction go by their distance. With no current target,
/// or one that is not `around`, the nearest.
fn next_around(
    mut around: Vec<(Entity, Vec2)>,
    current: Option<Entity>,
    clockwise: bool,
) -> Option<Entity> {
    let from = current.and_then(|current| {
        // From above, with z down the page as x goes right, a growing angle turns clockwise.
        around.sort_by(|(a, a_at), (b, b_at)| {
            (a_at.to_angle().total_cmp(&b_at.to_angle()))
                .then(a_at.length().total_cmp(&b_at.length()))
                .then(a.cmp(b))
        });
        around.iter().position(|(entity, _)| *entity == current)
    });
    let Some(from) = from else {
        return around
            .iter()
            .min_by(|(_, a), (_, b)| a.length().total_cmp(&b.length()))
            .map(|(entity, _)| *entity);
    };
    let step = if clockwise { 1 } else { around.len() - 1 };
    Some(around[(from + step) % around.len()].0)
}

/// Targets the next living combatant near the player on Tab, and the one before on Shift-Tab.
fn choose_target(
    input: ContextActions<TargetChoice>,
    mut target: ResMut<PlayerTarget>,
    actors: Query<
        (
            Entity,
            &Actor,
            &GlobalTransform,
            &OwnedAspects,
            Option<&HealthState>,
        ),
        Without<PlayerActor>,
    >,
    player: Query<(&Actor, &GlobalTransform, Option<&HealthState>), With<PlayerActor>>,
) {
    let clockwise = input.fired::<TargetNext>();
    if !clockwise && !input.fired::<TargetPrevious>() {
        return;
    }
    let Ok((player, player_at, health)) = player.single() else {
        return;
    };
    if health.is_some_and(HealthState::dead) {
        return;
    }
    let player_at = player_at.translation();
    let around = actors
        .iter()
        .filter(|(_, actor, at, aspects, health)| {
            let dead = health.is_some_and(HealthState::dead);
            keeps(actor.realm, at.translation(), dead, player.realm, player_at)
                && is_combatant(aspects)
        })
        .map(|(entity, _, at, ..)| (entity, (at.translation() - player_at).xz()))
        .collect();
    if let Some(next) = next_around(around, target.0, clockwise) {
        target.set_if_neq(PlayerTarget(Some(next)));
    }
}

/// A click on an actor in play performs the first interaction it offers within reach of the
/// player's body, as E does at the probe, so that its interactions decide whether the click targets
/// it, harms it or talks to it. Out of reach, it attacks the actor if it is the target already, or
/// performs what else it offers, either walking the player to it first; failing those, it targets
/// the actor. The player's own actor is never reported by the pick, so it is never clicked.
fn target_clicked(
    mut click: On<PointerClick>,
    mode: Res<State<GameMode>>,
    actors: Query<(), (With<Actor>, Without<PlayerActor>)>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary
        || *mode.get() != GameMode::Play
        || !actors.contains(click.entity)
    {
        return;
    }
    click.propagate(false);
    let actor = click.entity;
    commands.queue(move |world: &mut World| click_actor(world, actor));
}

fn click_actor(world: &mut World, actor: Entity) {
    let host = world.resource::<SagaHost>().clone();
    let mut players = world.query_filtered::<(Entity, &GlobalTransform), With<PlayerActor>>();
    let player = players
        .single(world)
        .ok()
        .map(|(p, at)| (p, at.translation()));
    let offered = player.and_then(|(player, from)| {
        let entity = world.get_entity(actor).ok()?;
        let to = entity.get::<GlobalTransform>()?.translation();
        let radius = capsule(entity.get::<CollisionSize>(), entity.get::<ActorScale>()).radius;
        let gap = from.xz().distance(to.xz()) - radius;
        let aspects = entity.get::<OwnedAspects>()?;
        // An attack is offered only on the target.
        let interaction = first_enabled(aspects, gap, world, host.get(), actor).or_else(|| {
            interactions_of(aspects).find(|interaction| {
                interaction.name() == ATTACK_INTERACTION
                    && interaction.enabled(world, host.get(), actor)
            })
        })?;
        Some((player, interaction, heading_toward(from, to)))
    });
    let Some((player, interaction, heading)) = offered else {
        // Targeting needs no walk; what else he offers, as Talk, does.
        let beyond = interaction_approach::offered(world, actor)
            .filter(|interaction| interaction.name() != TARGET_INTERACTION);
        if let Some(interaction) = beyond {
            approach_to_interact(world, actor, interaction);
            return;
        }
        world
            .resource_mut::<PlayerTarget>()
            .set_if_neq(PlayerTarget(Some(actor)));
        return;
    };
    world.entity_mut(player).insert(TurnTo {
        heading,
        brisk: true,
    });
    perform_interaction(world, &interaction, actor);
}

/// Whether a target at `at`, in `realm`, alive or not, stays targeted by a player at `player_at`
/// in `player_realm`.
fn keeps(realm: Entity, at: Vec3, dead: bool, player_realm: Entity, player_at: Vec3) -> bool {
    !dead && realm == player_realm && at.distance(player_at) <= TARGET_RANGE
}

/// Clears the target on Escape.
fn release_target(input: ContextActions<TargetControl>, mut target: ResMut<PlayerTarget>) {
    if input.fired::<ClearTarget>() {
        target.set_if_neq(PlayerTarget(None));
    }
}

/// Clears the target once it no longer [`keeps`]; if it died, the nearest foe still engaged takes
/// its place, [`linger`](TargetStyle::linger) after it is seen to begin its fall. Until then an
/// attack on it is refused, not turned on the next foe: a new target may call for other tactics.
fn keep_target(
    time: Res<Time>,
    style: Res<TargetStyle>,
    mut dying_for: Local<f32>,
    mut target: ResMut<PlayerTarget>,
    actors: Query<(
        &Actor,
        &GlobalTransform,
        Option<&HealthState>,
        Option<&UnseenBlows>,
    )>,
    engaged: Query<(Entity, &Actor, &GlobalTransform, Option<&HealthState>), With<Engaged>>,
    player: Query<(&Actor, &GlobalTransform, Option<&HealthState>), With<PlayerActor>>,
) {
    let Some(entity) = target.0 else {
        *dying_for = 0.0;
        return;
    };
    let found = actors.get(entity).ok();
    let dying = found.is_some_and(|(_, _, health, unseen)| {
        health.is_some_and(|health| shown_dead(health, unseen))
    });
    *dying_for = if dying {
        *dying_for + time.delta_secs()
    } else {
        0.0
    };
    let fallen = dying && *dying_for >= style.linger;
    let Ok((player, player_at, player_health)) = player.single() else {
        if found.is_none() || fallen {
            target.0 = None;
        }
        return;
    };
    let player_at = player_at.translation();
    let stays = |actor: &Actor, at: &GlobalTransform, dead: bool| {
        keeps(actor.realm, at.translation(), dead, player.realm, player_at)
    };
    if found.is_some_and(|(actor, at, ..)| stays(actor, at, fallen)) {
        return;
    }
    target.0 = if fallen && !player_health.is_some_and(HealthState::dead) {
        let around = engaged
            .iter()
            .filter(|(_, actor, at, health)| {
                stays(actor, at, health.is_some_and(HealthState::dead))
            })
            .map(|(foe, _, at, _)| (foe, (at.translation() - player_at).xz()))
            .collect();
        next_around(around, None, true)
    } else {
        None
    };
}

fn forget_target(mut target: ResMut<PlayerTarget>) {
    target.set_if_neq(PlayerTarget(None));
}

const TARGET_SOUND: &str = "sfx/deselect.ogg";

/// Plays a sound whenever the target becomes another actor or none, in play.
fn sound_target_change(
    target: Res<PlayerTarget>,
    mode: Option<Res<State<GameMode>>>,
    mut last: Local<Option<Entity>>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    if *last == target.0 {
        return;
    }
    *last = target.0;
    if mode.is_some_and(|mode| *mode.get() == GameMode::Play) {
        commands.spawn((
            Name::new("TargetSound"),
            AudioPlayer::new(server.load(TARGET_SOUND)),
            PlaybackSettings::DESPAWN,
        ));
    }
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
        .filter(|(_, _, aspects)| is_combatant(aspects))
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

    /// A player at the origin, with a target 2 m away, and foes at the given distances, engaged or
    /// not, in one realm.
    fn fight(foes: &[(f32, bool)]) -> (World, Entity, Vec<Entity>) {
        let mut world = World::new();
        let realm = world.spawn_empty().id();
        let mut spawn = |x: f32| {
            let actor = Actor {
                exemplar: Handle::default(),
                realm,
            };
            let at = GlobalTransform::from_xyz(x, 0.0, 0.0);
            world.spawn((actor, at, HealthState { current: 9.0 })).id()
        };
        let player = spawn(0.0);
        let target = spawn(2.0);
        let others: Vec<Entity> = foes.iter().map(|(x, _)| spawn(*x)).collect();
        world.entity_mut(player).insert(PlayerActor);
        world.entity_mut(target).insert(Engaged);
        for (foe, (_, engaged)) in others.iter().zip(foes) {
            if *engaged {
                world.entity_mut(*foe).insert(Engaged);
            }
        }
        world.insert_resource(PlayerTarget(Some(target)));
        world.insert_resource(TargetStyle { linger: 0.0 });
        world.init_resource::<Time>();
        (world, target, others)
    }

    fn kill(world: &mut World, actor: Entity) {
        world.get_mut::<HealthState>(actor).unwrap().current = 0.0;
    }

    fn target_kept(world: &mut World) -> Option<Entity> {
        world.run_system_cached(keep_target).unwrap();
        world.resource::<PlayerTarget>().0
    }

    #[test]
    fn the_nearest_engaged_foe_follows_a_dead_target() {
        // The nearest of all only waits.
        let (mut world, target, foes) = fight(&[(5.0, true), (3.0, true), (1.0, false)]);
        assert_eq!(target_kept(&mut world), Some(target));
        kill(&mut world, target);
        assert_eq!(target_kept(&mut world), Some(foes[1]));
        // Two felled at once: the dead one is passed over, though he still holds his place.
        kill(&mut world, foes[1]);
        assert_eq!(target_kept(&mut world), Some(foes[0]));
        kill(&mut world, foes[0]);
        assert_eq!(target_kept(&mut world), None);
    }

    #[test]
    fn a_dead_target_lingers_from_when_its_fall_is_seen() {
        let (mut world, target, foes) = fight(&[(3.0, true)]);
        world.insert_resource(TargetStyle { linger: 0.75 });
        let frame = std::time::Duration::from_millis(500);
        world.resource_mut::<Time>().advance_by(frame);
        kill(&mut world, target);
        world
            .entity_mut(target)
            .insert(UnseenBlows::with_blow(0.3, 9.0));
        // However long the swing takes, none of it counts.
        for _ in 0..3 {
            assert_eq!(target_kept(&mut world), Some(target));
        }
        world.entity_mut(target).insert(UnseenBlows::default());
        assert_eq!(target_kept(&mut world), Some(target));
        assert_eq!(target_kept(&mut world), Some(foes[0]));
    }

    #[test]
    fn no_foe_follows_a_target_lost_otherwise() {
        let far = GlobalTransform::from_xyz(TARGET_RANGE + 1.0, 0.0, 0.0);
        let (mut world, target, _) = fight(&[(3.0, true)]);
        world.entity_mut(target).insert(far);
        assert_eq!(target_kept(&mut world), None);

        let (mut world, target, _) = fight(&[(3.0, true)]);
        world.despawn(target);
        assert_eq!(target_kept(&mut world), None);
    }

    /// Facing -z, away from a camera to the south, +x is to the right.
    #[test]
    fn tab_goes_clockwise_round_the_player() {
        let [ahead, right, right_far, behind, left] =
            [1, 2, 3, 4, 5].map(|index| Entity::from_raw_u32(index).unwrap());
        let around = vec![
            (behind, Vec2::new(0.0, 2.0)),
            (right_far, Vec2::new(6.0, 0.0)),
            (left, Vec2::new(-4.0, 0.0)),
            (ahead, Vec2::new(0.0, -3.0)),
            (right, Vec2::new(3.0, 0.0)),
        ];
        let order = [ahead, right, right_far, behind, left];
        for (index, &from) in order.iter().enumerate() {
            let next = order[(index + 1) % order.len()];
            assert_eq!(next_around(around.clone(), Some(from), true), Some(next));
            assert_eq!(next_around(around.clone(), Some(next), false), Some(from));
        }
        // From nobody, the nearest.
        assert_eq!(next_around(around, None, true), Some(behind));
        // The only one stays the target.
        let alone = vec![(left, Vec2::X)];
        assert_eq!(next_around(alone, Some(left), false), Some(left));
        assert_eq!(next_around(Vec::new(), Some(left), true), None);
    }
}
