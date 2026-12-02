//! The interaction probe: sweeps ahead of the player's actor for something it can interact with,
//! shows that interaction's caption as a prompt, and performs it on E.

use bevy::prelude::*;
use bevy_action_map::prelude::*;
use panoply_core::{
    realm_physics::{collision_groups, group_filter},
    OwnedColliders, RealmPhysics, ToRapier, ViewOverlay, GAME_UI_FONT,
};
use panoply_exemplar::{first_enabled, OwnedAspects, ScriptedInteraction};
use panoply_saga::SagaHost;
use rapier3d::{
    parry::{query::details::ShapeCastOptions, shape::Cuboid},
    prelude::Pose,
};

use crate::{
    actor_animation::GESTURE_HOLD,
    actor_control::{PlayerControl, PlayerInteract},
    actor_physics::capsule,
    heading_toward, Actor, ActorMotion, ActorScale, CollisionSize, PlayClip, PlayerActor, TurnTo,
};

/// How far the probe reaches from the actor's axis: the default interaction distance (R92).
const PROBE_REACH: f32 = 1.5;

/// Half the width and half the depth of the box the probe sweeps.
const PROBE_HALF_WIDTH: f32 = 0.1;
const PROBE_HALF_DEPTH: f32 = 0.02;

/// Distance above the bottom of the screen of the prompt, in pixels.
const PROMPT_BOTTOM: f32 = 24.;

/// The interaction the player could perform now.
#[derive(Clone, PartialEq)]
pub(crate) struct Probed {
    target: Entity,
    interaction: ScriptedInteraction,
}

/// What the probe last found.
#[derive(Resource, Default, PartialEq)]
pub(crate) struct ProbedInteraction(Option<Probed>);

/// The name of the control that performs the probed interaction, if it is bound.
#[derive(Resource, Default)]
pub(crate) struct InteractionKey(Option<String>);

/// The text showing the key that performs the probed interaction, empty when there is none. Its
/// child, [`InteractionPromptCaption`], continues the line in another font.
#[derive(Component)]
pub(crate) struct InteractionPrompt;

/// The span showing the probed interaction's caption.
#[derive(Component)]
pub(crate) struct InteractionPromptCaption;

/// Sweeps a thin box from the actor's feet to the top of its head along its facing, so that it
/// finds a chest on the ground and a sign at eye level alike, and offers the first enabled
/// interaction of what it hits first. Ground and floors would stop a box that reaches the feet, and
/// the canopy is passed through (D39). Other actors stop it, and the player's own capsule, which
/// the box starts inside, is passed through. Performing an interaction that names a gesture plays
/// it, the actor turning to face what it acts on.
pub(crate) fn probe_interaction(
    input: ContextActions<PlayerControl>,
    players: Query<
        (
            Entity,
            &Actor,
            &ActorMotion,
            Option<&CollisionSize>,
            Option<&ActorScale>,
            Option<&OwnedColliders>,
        ),
        With<PlayerActor>,
    >,
    realms: Query<&RealmPhysics>,
    aspects: Query<&OwnedAspects>,
    targets: Query<&GlobalTransform>,
    probed: Res<ProbedInteraction>,
    host: Res<SagaHost>,
    // Read for the interactions' `when`, so what is probed is written through commands.
    ecs: &World,
    mut commands: Commands,
) {
    let host = host.get();
    let player = players.single().ok();
    let found = player.and_then(|player| {
        let (_, actor, motion, size, scale, own) = player;
        let world = realms.get(actor.realm).ok()?.world();
        let shape = capsule(size, scale);
        let half_height = shape.half_height() + shape.radius;
        let rotation = Quat::from_rotation_y(motion.facing);
        let mut filter = group_filter(
            collision_groups::BLOCKING
                .union(collision_groups::ACTOR)
                .difference(collision_groups::CANOPY)
                .difference(collision_groups::TERRAIN)
                .difference(collision_groups::FLOOR),
        );
        // A filter excludes one collider, and an actor has one.
        if let Some(&handle) = own.and_then(|own| own.handles.first()) {
            filter = filter.exclude_collider(handle);
        }
        let (handle, hit) = world.cast_shape(
            &Pose::from_parts(
                (motion.position + Vec3::Y * half_height).to_rapier(),
                rotation.to_rapier(),
            ),
            (rotation * Vec3::Z).to_rapier(),
            &Cuboid::new(Vec3::new(PROBE_HALF_WIDTH, half_height, PROBE_HALF_DEPTH).to_rapier()),
            ShapeCastOptions::with_max_time_of_impact(PROBE_REACH),
            filter,
        )?;
        let target = Entity::try_from_bits(world.colliders[handle].user_data as u64)?;
        let aspects = aspects.get(target).ok()?;
        let interaction = first_enabled(aspects, hit.time_of_impact, ecs, host, target)?;
        Some(Probed {
            target,
            interaction,
        })
    });
    if input.fired::<PlayerInteract>() {
        if let Some(Probed {
            target,
            interaction,
        }) = found.clone()
        {
            if let (Some(gesture), Some((entity, _, motion, ..))) = (interaction.gesture(), player) {
                let mut actor = commands.entity(entity);
                actor.insert(PlayClip {
                    clip: gesture.to_owned(),
                    hold: Some(GESTURE_HOLD),
                });
                if let Ok(transform) = targets.get(target) {
                    actor.insert(TurnTo {
                        heading: heading_toward(motion.position, transform.translation()),
                    });
                }
            }
            commands.queue(move |world: &mut World| {
                let host = world.resource::<SagaHost>().clone();
                interaction.perform(world, host.get(), target);
            });
        }
    }
    if probed.0 != found {
        commands.queue(move |world: &mut World| {
            world.resource_mut::<ProbedInteraction>().0 = found;
        });
    }
}

/// Forgets the probed interaction on leaving play, when the probe stops.
pub(crate) fn clear_probed_interaction(mut probed: ResMut<ProbedInteraction>) {
    probed.set_if_neq(ProbedInteraction(None));
}

/// Looks up the name of the control bound to [`PlayerInteract`]. Run when a binding changes.
pub(crate) fn update_interaction_key(world: &mut World) {
    let key = BindingTable::new(world)
        .prompts(
            ContextId::of::<PlayerControl>(),
            PlayerInteract::id(),
            PromptScope::ANY,
        )
        .first()
        .map(|prompt| prompt.origin.fallback_label().into_owned());
    world.resource_mut::<InteractionKey>().0 = key;
}

pub(crate) fn spawn_interaction_prompt(mut commands: Commands) {
    let font = TextFont {
        font: FontSource::Family(GAME_UI_FONT.into()),
        font_size: FontSize::Px(20.),
        ..default()
    };
    commands.spawn((
        Name::new("InteractionPrompt"),
        InteractionPrompt,
        ViewOverlay,
        Text::new(""),
        font.clone(),
        children![(
            Name::new("InteractionPromptCaption"),
            InteractionPromptCaption,
            TextSpan::default(),
            font,
            TextColor(Color::WHITE),
        )],
        TextLayout::justify(Justify::Center),
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(PROMPT_BOTTOM),
            left: Val::Px(0.),
            right: Val::Px(0.),
            ..default()
        },
    ));
}

pub(crate) fn update_interaction_prompt(
    probed: Res<ProbedInteraction>,
    key: Res<InteractionKey>,
    mut key_text: Single<&mut Text, With<InteractionPrompt>>,
    mut caption: Single<&mut TextSpan, With<InteractionPromptCaption>>,
) {
    if !probed.is_changed() && !key.is_changed() {
        return;
    }
    key_text.0 = match (&probed.0, &key.0) {
        (Some(_), Some(key)) => format!("[{key}] "),
        _ => String::new(),
    };
    caption.0 = probed
        .0
        .as_ref()
        .map_or_else(String::new, |found| found.interaction.caption().to_owned());
}
