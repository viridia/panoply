//! Four portraits along the top, the player's and the three actors' nearest it, over a
//! plain teal: for measuring what portraits cost and tuning their look ([`PortraitStyle`])
//! until the screens that show portraits exist.
//!
//! [`PortraitStyle`]: crate::PortraitStyle

use bevy::prelude::*;

use crate::{
    portrait::{ActorPortrait, PortraitImage, PortraitSide, PortraitUpdates, PORTRAIT_SIZE},
    Actor, PlayerActor, Skin,
};

/// Whether the trial shows, and how its portraits update; set over BRP, or at launch by the
/// `PORTRAITS` environment variable (`once`, `every_frame` or `shared`).
#[derive(Resource, Reflect, Debug, Default)]
#[reflect(Resource)]
pub struct PortraitTrial {
    pub updates: Option<PortraitUpdates>,
}

#[derive(Component)]
struct PortraitTrialRoot(PortraitUpdates);

#[derive(Component)]
struct PortraitTrialSlot;

const PORTRAITS: usize = 4;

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
            .insert_resource(PortraitTrial { updates })
            .add_systems(Update, (run_portrait_trial, show_trial_portraits).chain());
    }
}

/// Replaces the trial's portraits when the trial changes, once the player is there.
fn run_portrait_trial(
    mut commands: Commands,
    trial: Res<PortraitTrial>,
    roots: Query<(Entity, &PortraitTrialRoot)>,
    actors: Query<(Entity, &GlobalTransform, Has<PlayerActor>), (With<Actor>, With<Skin>)>,
) {
    let mut shown = false;
    for (entity, root) in &roots {
        if Some(root.0) == trial.updates {
            shown = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some(updates) = trial.updates.filter(|_| !shown) else {
        return;
    };
    let Some((player, at, _)) = actors.iter().find(|(_, _, player)| *player) else {
        return;
    };
    let mut others: Vec<_> = actors
        .iter()
        .filter(|(_, _, player)| !player)
        .map(|(entity, transform, _)| (transform.translation().distance(at.translation()), entity))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Too few actors about, and the player stands in for the rest, so there are always four.
    let sources = std::iter::once(player)
        .chain(others.into_iter().map(|(_, entity)| entity))
        .chain(std::iter::repeat(player))
        .take(PORTRAITS);
    commands
        .spawn((
            Name::new("PortraitTrial"),
            PortraitTrialRoot(updates),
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
            for (index, actor) in sources.enumerate() {
                root.spawn((
                    Name::new("PortraitTrialSlot"),
                    PortraitTrialSlot,
                    ActorPortrait {
                        actor,
                        side: if index == 0 {
                            PortraitSide::Left
                        } else {
                            PortraitSide::Right
                        },
                        updates,
                    },
                    Node {
                        width: Val::Px(PORTRAIT_SIZE.x),
                        height: Val::Px(PORTRAIT_SIZE.y),
                        ..default()
                    },
                    // A medium dull teal, against which the portraits' colors can be judged.
                    BackgroundColor(Srgba::hex("4a7370").unwrap().into()),
                ));
            }
        });
}

fn show_trial_portraits(
    mut commands: Commands,
    slots: Query<(Entity, &PortraitImage), (With<PortraitTrialSlot>, Without<ImageNode>)>,
) {
    for (entity, image) in &slots {
        commands
            .entity(entity)
            .insert(ImageNode::new(image.0.clone()));
    }
}
