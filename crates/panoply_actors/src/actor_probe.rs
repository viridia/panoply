//! The interaction probe: sweeps ahead of the player's actor for something it can interact with,
//! shows that interaction's caption as a prompt, and performs it on E.

use bevy::prelude::*;
use bevy_action_map::prelude::*;
use panoply_core::{
    realm_physics::{collision_groups, group_filter},
    GameScreen, OwnedColliders, RealmPhysics, ScreenPrompt, StackSlot, ToBevy, ToRapier,
    GAME_UI_FONT, PROMPT_HEIGHT,
};
use panoply_exemplar::{
    first_enabled, OwnedAspects, ScriptedInteraction, DEFAULT_INTERACTION_CURSOR,
};
use panoply_saga::SagaHost;
use rapier3d::{
    parry::{query::details::ShapeCastOptions, shape::Cuboid},
    prelude::Pose,
};

use crate::{
    action_bar::perform_interaction,
    actor_animation::GESTURE_HOLD,
    actor_control::{PlayerControl, PlayerInteract},
    actor_physics::capsule,
    heading_toward,
    target::TARGET_INTERACTION,
    world_pick::cursor_image,
    Actor, ActorMotion, ActorScale, CollisionSize, CombatClock, HealthState, PlayClip, PlayerActor,
    TurnTo,
};

/// How far the probe reaches from the actor's axis: the default interaction distance (R92).
const PROBE_REACH: f32 = 1.5;

/// Half the width and half the depth of the box the probe sweeps.
const PROBE_HALF_WIDTH: f32 = 0.1;
const PROBE_HALF_DEPTH: f32 = 0.02;

/// Height of the keycap behind the key's name, and its least width, in pixels.
const KEYCAP_SIZE: f32 = 32.;

/// Inset of the keycap image's nine-slice border, in its own pixels: the rim and the corner marks.
const KEYCAP_BORDER: f32 = 28.;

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

/// The row showing the probed interaction, hidden when there is none: its icon, a keycap, when the
/// interaction's control is bound, then the caption. It sits in the bottom stack's prompt slot.
/// While a screen is open it shows the screen's [`ScreenPrompt`], with no icon, or nothing.
#[derive(Component)]
pub(crate) struct InteractionPrompt;

/// The probed interaction's icon: the image of the cursor it names, so prompt and pointer agree.
#[derive(Component)]
pub(crate) struct InteractionPromptIcon;

/// The keycap behind [`InteractionPromptKey`], not shown when the control is unbound.
#[derive(Component)]
pub(crate) struct InteractionPromptKeycap;

/// The name of the key that performs the probed interaction, empty when there is none.
#[derive(Component)]
pub(crate) struct InteractionPromptKey;

/// The probed interaction's caption, empty when there is none.
#[derive(Component)]
pub(crate) struct InteractionPromptCaption;

/// Sweeps a thin box from the actor's feet to the top of its head along its facing, so that it
/// finds a chest on the ground and a sign at eye level alike, and offers the first enabled
/// interaction of what it hits first. Ground and floors would stop a box that reaches the feet, and
/// the canopy is passed through (D39). Other actors stop it, and the player's own capsule, which
/// the box starts inside, is passed through. Performing an interaction that names a gesture plays
/// it, the actor turning to face the collider it hit.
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
            Option<&HealthState>,
        ),
        With<PlayerActor>,
    >,
    realms: Query<&RealmPhysics>,
    aspects: Query<&OwnedAspects>,
    probed: Res<ProbedInteraction>,
    clock: Res<CombatClock>,
    host: Res<SagaHost>,
    // Read for the interactions' `when`, so what is probed is written through commands.
    ecs: &World,
    mut commands: Commands,
) {
    let host = host.get();
    // The dead find nothing.
    let player = players
        .single()
        .ok()
        .filter(|(.., health)| !health.is_some_and(HealthState::dead));
    let found = player.and_then(|player| {
        let (_, actor, motion, size, scale, own, _) = player;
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
        let collider = &world.colliders[handle];
        let target = Entity::try_from_bits(collider.user_data as u64)?;
        let aspects = aspects.get(target).ok()?;
        let interaction = first_enabled(aspects, hit.time_of_impact, ecs, host, target)?;
        let probed = Probed {
            target,
            interaction,
        };
        Some((probed, collider.position().translation.to_bevy()))
    });
    let (found, hit_center) = match found {
        Some((probed, center)) => (Some(probed), Some(center)),
        None => (None, None),
    };
    if input.fired::<PlayerInteract>() {
        if let Some(Probed {
            target,
            interaction,
        }) = found
            .clone()
            .filter(|found| !clock.acting() || found.interaction.name() == TARGET_INTERACTION)
        {
            if let (Some(gesture), Some((entity, _, motion, ..))) = (interaction.gesture(), player)
            {
                let mut actor = commands.entity(entity);
                actor.insert(PlayClip {
                    clip: gesture.to_owned(),
                    hold: Some(GESTURE_HOLD),
                });
                // The collider hit, not the target's origin, which a signpost's post stands off:
                // turned to that, the probe would miss the post it just found.
                if let Some(center) = hit_center {
                    actor.insert(TurnTo {
                        heading: heading_toward(motion.position, center),
                        brisk: false,
                    });
                }
            }
            commands.queue(move |world: &mut World| {
                perform_interaction(world, &interaction, target);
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

pub(crate) fn spawn_interaction_prompt(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = TextFont {
        font: FontSource::Family(GAME_UI_FONT.into()),
        font_size: FontSize::Px(20.),
        ..default()
    };
    commands.spawn((
        Name::new("InteractionPrompt"),
        InteractionPrompt,
        StackSlot::Prompt,
        Visibility::Hidden,
        // As tall as the slot with or without the keycap, so its slot keeps its height.
        Node {
            min_height: Val::Px(PROMPT_HEIGHT),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: Val::Px(4.),
            ..default()
        },
        children![
            (
                Name::new("InteractionPromptIcon"),
                InteractionPromptIcon,
                ImageNode::default(),
                Node {
                    flex_shrink: 0.0,
                    ..default()
                },
            ),
            (
                Name::new("InteractionPromptKeycap"),
                InteractionPromptKeycap,
                // Drawn over the padding too, which sets the key's name in from the rim.
                ImageNode::new(asset_server.load("widgets/key-prompt.png"))
                    .with_mode(NodeImageMode::Sliced(TextureSlicer {
                        border: BorderRect::all(KEYCAP_BORDER),
                        ..default()
                    }))
                    .with_visual_box(VisualBox::BorderBox),
                Node {
                    min_width: Val::Px(KEYCAP_SIZE),
                    height: Val::Px(KEYCAP_SIZE),
                    padding: UiRect::horizontal(Val::Px(8.)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..default()
                },
                children![(
                    Name::new("InteractionPromptKey"),
                    InteractionPromptKey,
                    Text::default(),
                    TextColor(Color::WHITE),
                    TextFont {
                        font: FontSource::Family(GAME_UI_FONT.into()),
                        font_size: FontSize::Px(17.),
                        ..default()
                    },
                    TextShadow {
                        offset: Vec2::splat(1.),
                        color: Color::srgba(0., 0., 0., 0.5),
                    },
                )],
            ),
            (
                Name::new("InteractionPromptCaption"),
                InteractionPromptCaption,
                Text::default(),
                font,
                TextColor(Color::WHITE),
                TextShadow {
                    offset: Vec2::splat(2.),
                    color: Color::srgba(0., 0., 0., 0.9),
                },
            ),
        ],
    ));
}

/// Shows the probed interaction's prompt; while a screen is open, the screen's [`ScreenPrompt`]
/// instead, if it has one, as the probe is paused then and the screen covers what it found.
pub(crate) fn update_interaction_prompt(
    probed: Res<ProbedInteraction>,
    key: Res<InteractionKey>,
    screen_prompt: Option<Res<ScreenPrompt>>,
    screen: Option<Res<State<GameScreen>>>,
    mut prompt: Single<&mut Visibility, With<InteractionPrompt>>,
    mut icon: Single<(&mut ImageNode, &mut Node), With<InteractionPromptIcon>>,
    asset_server: Res<AssetServer>,
    mut keycap: Single<
        &mut Node,
        (
            With<InteractionPromptKeycap>,
            Without<InteractionPromptIcon>,
        ),
    >,
    mut key_text: Single<&mut Text, With<InteractionPromptKey>>,
    mut caption: Single<
        &mut Text,
        (
            With<InteractionPromptCaption>,
            Without<InteractionPromptKey>,
        ),
    >,
    mut had_screen_prompt: Local<bool>,
) {
    let screen_changed = screen.as_ref().is_some_and(|screen| screen.is_changed());
    let screen_prompt_changed = match &screen_prompt {
        Some(prompt) => prompt.is_changed(),
        None => *had_screen_prompt,
    };
    *had_screen_prompt = screen_prompt.is_some();
    if !probed.is_changed() && !key.is_changed() && !screen_changed && !screen_prompt_changed {
        return;
    }
    let screen_open = screen.is_some_and(|screen| *screen.get() != GameScreen::None);
    // The key, the caption and the icon, if any, of what the row shows.
    let shown = match (screen_open, &probed.0, &screen_prompt) {
        (false, Some(found), _) => {
            let cursor = found
                .interaction
                .cursor()
                .unwrap_or(DEFAULT_INTERACTION_CURSOR);
            Some((
                key.0.clone(),
                found.interaction.caption().to_owned(),
                Some(cursor),
            ))
        }
        (true, _, Some(screen_prompt)) => Some((
            screen_prompt.key.clone(),
            screen_prompt.caption.clone(),
            None,
        )),
        _ => None,
    };
    **prompt = match shown {
        Some(_) => Visibility::Inherited,
        None => Visibility::Hidden,
    };
    let (shown_key, shown_caption, cursor) = shown.unwrap_or_default();
    let (icon_image, icon_node) = &mut *icon;
    match cursor {
        Some(cursor) => {
            icon_image.image = asset_server.load(cursor_image(cursor));
            icon_node.display = Display::Flex;
        }
        None => icon_node.display = Display::None,
    }
    key_text.0 = shown_key.unwrap_or_default();
    keycap.display = match key_text.0.is_empty() {
        true => Display::None,
        false => Display::Flex,
    };
    caption.0 = shown_caption;
}
