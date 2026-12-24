//! Starting a fight over, won or lost, for trying one again and again. A development aid: nothing in
//! the game does it.

use bevy::prelude::*;

use crate::{
    actor_aspect::WieldedItems, precinct_actors::put_back_actor, trial::clear_trial, Actor,
    ActorIntent, ActorMotion, CircleStand, CombatClock, CombatMode, CombatMoves, Engaged,
    HealthMax, HealthState, PlacedAs, PlayClip, PlayerActor, PlayerSkills, PlayerTarget,
    PlayerThreat, RouteTo, Statuses, TravelTo, TurnTo, WindUp,
};

/// Where the player stood as combat last began.
#[derive(Resource, Default)]
pub struct CombatBeganAt(Option<Vec3>);

pub(crate) fn note_where_combat_begins(
    combat: Res<CombatMode>,
    player: Query<&ActorMotion, With<PlayerActor>>,
    mut began: ResMut<CombatBeganAt>,
) {
    // Just put somewhere, the player has no motion yet, and began where they last did.
    if combat.is_changed() && combat.0 {
        if let Ok(motion) = player.single() {
            began.0 = Some(motion.position);
        }
    }
}

/// Puts each foe in the player's realm back where it was placed, and the player where they stood as
/// combat last began, all in full health and with no threat, target or beats counted. Where a foe
/// noticed the player, that is within his aggro radius still, so the fight is on at once, its clock
/// standing until the player moves. A trial is cleared instead, for its host to begin again.
pub fn start_fight_over(
    mut commands: Commands,
    began: Res<CombatBeganAt>,
    mut clock: ResMut<CombatClock>,
    mut skills: ResMut<PlayerSkills>,
    mut target: ResMut<PlayerTarget>,
    mut player: Query<
        (Entity, &Actor, &mut Transform, &mut HealthState, &HealthMax),
        With<PlayerActor>,
    >,
    mut foes: Query<
        (
            Entity,
            &Actor,
            &PlacedAs,
            &mut Transform,
            &mut HealthState,
            &HealthMax,
            Option<&WieldedItems>,
        ),
        (
            Or<(With<CombatMoves>, With<PlayerThreat>)>,
            Without<PlayerActor>,
        ),
    >,
) {
    let Ok((player, actor, mut transform, mut health, max)) = player.single_mut() else {
        return;
    };
    let realm = actor.realm;
    commands.queue(clear_trial);
    clock.set_if_neq(CombatClock::default());
    skills.set_if_neq(PlayerSkills::default());
    target.set_if_neq(PlayerTarget(None));
    health.current = max.value;
    // As Go To does: without its motion, the actor's physics starts again where it is put.
    if let Some(at) = began.0 {
        transform.translation = at;
        commands.entity(player).remove::<ActorMotion>();
    }
    commands
        .entity(player)
        .remove::<(TravelTo, RouteTo, TurnTo, PlayClip)>()
        .despawn_related::<Statuses>()
        .insert(ActorIntent::default());
    for (foe, actor, placed, mut transform, mut health, max, wielded) in &mut foes {
        if actor.realm != realm {
            continue;
        }
        health.current = max.value;
        put_back_actor(&mut commands, foe, placed, &mut transform, wielded);
        commands
            .entity(foe)
            .remove::<(PlayerThreat, WindUp, PlayClip, TurnTo, Engaged, CircleStand)>()
            .despawn_related::<Statuses>();
    }
}
