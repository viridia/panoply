//! Four framed portraits along the top, the player's, the target's and the actors' nearest it: for
//! measuring what portraits cost and comparing their look ([`PortraitStyle`]) across actors. It
//! saves the portraits as PNGs, for designing the frame.

use std::path::PathBuf;

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use panoply_exemplar::OwnedAspects;

use crate::{
    portrait::{ActorPortrait, PortraitImage, PortraitSide, PortraitUpdates},
    portrait_frame::{HaloScheme, PortraitFrame},
    Actor, PlayerActor, PlayerTarget, PortraitStyle, Skin,
};

/// Whether the trial shows, and how its portraits update; set over BRP, or at launch by the
/// `PORTRAITS` environment variable (`once`, `every_frame` or `shared`).
#[derive(Resource, Reflect, Debug, Default)]
#[reflect(Resource)]
pub struct PortraitTrial {
    pub updates: Option<PortraitUpdates>,
    /// Saves each portrait, unframed and with its transparency, as
    /// `target/portraits/<slot>-<exemplar>.png` under the working directory, then clears itself.
    pub save: bool,
}

/// The trial's row of portraits: how they update, the actors they show, in order, the target
/// they were started with, and the style.
#[derive(Component)]
struct PortraitTrialRoot {
    updates: PortraitUpdates,
    actors: Vec<Entity>,
    target: Option<Entity>,
    size: Vec2,
    pixels_per_point: f32,
    msaa: bool,
}

/// A portrait of the trial's, by its place in the row.
#[derive(Component)]
struct PortraitTrialSlot(usize);

const PORTRAITS: usize = 4;

const SAVE_DIR: &str = "target/portraits";

pub(crate) struct PortraitTrialPlugin;

impl Plugin for PortraitTrialPlugin {
    fn build(&self, app: &mut App) {
        let updates = match std::env::var("PORTRAITS").as_deref() {
            Ok("once") => Some(PortraitUpdates::Once),
            Ok("every_frame") => Some(PortraitUpdates::EveryFrame),
            Ok("shared") => Some(PortraitUpdates::Shared),
            Ok(other) => {
                warn!("PORTRAITS={other}: expected once, every_frame or shared");
                None
            }
            Err(_) => None,
        };
        app.register_type::<PortraitTrial>()
            .insert_resource(PortraitTrial {
                updates,
                save: false,
            })
            .add_systems(
                Update,
                (run_portrait_trial, save_trial_portraits).chain(),
            );
    }
}

/// Replaces the trial's portraits when the trial, the target or the portraits' size changes, once
/// the player is there, and while the player stands in for actors not yet loaded, when one arrives.
fn run_portrait_trial(
    mut commands: Commands,
    trial: Res<PortraitTrial>,
    style: Res<PortraitStyle>,
    target: Res<PlayerTarget>,
    roots: Query<(Entity, &PortraitTrialRoot)>,
    actors: Query<(Entity, &GlobalTransform, Has<PlayerActor>), (With<Actor>, With<Skin>)>,
    aspects: Query<&OwnedAspects>,
) {
    let mut shown = false;
    for (entity, root) in &roots {
        let changed = Some(root.updates) != trial.updates
            || root.target != target.0
            || root.size != style.size
            || root.pixels_per_point != style.pixels_per_point
            || root.msaa != style.msaa;
        let stand_in = root.actors[1..].contains(&root.actors[0]);
        if changed
            || stand_in
                && trial_actors(&actors, target.0).is_some_and(|picked| picked != root.actors)
        {
            commands.entity(entity).despawn();
        } else {
            shown = true;
        }
    }
    let Some(updates) = trial.updates.filter(|_| !shown) else {
        return;
    };
    let Some(sources) = trial_actors(&actors, target.0) else {
        return;
    };
    commands
        .spawn((
            Name::new("PortraitTrial"),
            PortraitTrialRoot {
                updates,
                actors: sources.clone(),
                target: target.0,
                size: style.size,
                pixels_per_point: style.pixels_per_point,
                msaa: style.msaa,
            },
            Node {
                position_type: PositionType::Absolute,
                // Clear of the diagnostics in the top left corner.
                left: Val::Px(320.),
                top: Val::Px(8.),
                column_gap: Val::Px(8.),
                ..default()
            },
        ))
        .with_children(|root| {
            for (index, actor) in sources.into_iter().enumerate() {
                let player = index == 0;
                root.spawn((
                    Name::new("PortraitTrialSlot"),
                    PortraitTrialSlot(index),
                    PortraitFrame {
                        actor,
                        side: if player {
                            PortraitSide::Left
                        } else {
                            PortraitSide::Right
                        },
                        updates,
                        scheme: HaloScheme::of(player, aspects.get(actor).ok()),
                    },
                ));
            }
        });
}

/// The actors the trial shows: the player, the target if there is one, then the actors nearest the
/// player, or `None` before the player is there. Too few actors about, and the player stands in for
/// the rest, so there are always four.
fn trial_actors(
    actors: &Query<(Entity, &GlobalTransform, Has<PlayerActor>), (With<Actor>, With<Skin>)>,
    target: Option<Entity>,
) -> Option<Vec<Entity>> {
    let (player, at, _) = actors.iter().find(|(_, _, player)| *player)?;
    let target = target.filter(|target| actors.contains(*target));
    let mut others: Vec<_> = actors
        .iter()
        .filter(|(entity, _, player)| !player && Some(*entity) != target)
        .map(|(entity, transform, _)| (transform.translation().distance(at.translation()), entity))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(
        std::iter::once(player)
            .chain(target)
            .chain(others.into_iter().map(|(_, entity)| entity))
            .chain(std::iter::repeat(player))
            .take(PORTRAITS)
            .collect(),
    )
}

/// Saves each of the trial's portraits as a PNG when the trial asks.
fn save_trial_portraits(
    mut commands: Commands,
    mut trial: ResMut<PortraitTrial>,
    slots: Query<(&PortraitTrialSlot, &ActorPortrait, &PortraitImage)>,
    actors: Query<&Actor>,
) {
    if !trial.save {
        return;
    }
    trial.save = false;
    if let Err(error) = std::fs::create_dir_all(SAVE_DIR) {
        error!("Cannot make {SAVE_DIR}: {error}");
        return;
    }
    for (slot, portrait, image) in &slots {
        let exemplar = actors
            .get(portrait.actor)
            .ok()
            .and_then(|actor| actor.exemplar.path())
            .and_then(|path| path.label().map(str::to_owned))
            .unwrap_or_else(|| "actor".to_owned());
        let path = PathBuf::from(SAVE_DIR).join(format!("{}-{exemplar}.png", slot.0));
        commands.spawn(Screenshot::image(image.0.clone())).observe(
            move |captured: On<ScreenshotCaptured>| {
                // Bevy's `save_to_disk` drops the alpha channel, which the drawing program needs.
                let saved = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .map_err(|error| error.to_string())
                    .and_then(|image| image.save(&path).map_err(|error| error.to_string()));
                match saved {
                    Ok(()) => info!("Saved {}", path.display()),
                    Err(error) => error!("Cannot save {}: {error}", path.display()),
                }
            },
        );
    }
}
