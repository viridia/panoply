//! Starting a fight over, won or lost, for trying one again and again. A development aid: nothing in
//! the game does it.

use bevy::prelude::*;

use crate::{
    actor_aspect::WieldedItems, precinct_actors::put_back_actor, trial::clear_trial, Actor,
    ActorIntent, ActorMotion, CircleStand, CombatClock, CombatMode, CombatMoves, Engaged, Flinch,
    HealthMax, HealthState, HitReaction, LeftOpen, PlacedAs, PlayClip, PlayerActor, PlayerSkills,
    PlayerTarget, PlayerThreat, RouteTo, Statuses, TravelTo, TurnTo, UnseenBlows, WindUp,
};

/// How far outside every foe's aggro radius the player is put, in m.
const CLEAR_MARGIN: f32 = 0.5;

/// How far the player steps back at a time to get clear, in m, and how many times at most.
const CLEAR_STEP: f32 = 0.25;
const CLEAR_STEPS: usize = 100;

/// How far above where combat began the player is put when it is not clear, in m, since the ground
/// may rise on the way. They fall the rest.
const CLEAR_DROP: f32 = 1.0;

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

/// The nearest place to `at`, straight back from the foes who would notice the player there, that is
/// clear of the aggro radius of every one of `foes`, each given as its place and that radius.
fn step_clear(at: Vec3, foes: &[(Vec3, f32)]) -> Vec3 {
    let notices = |from: Vec3, (place, radius): &(Vec3, f32)| {
        place.xz().distance(from.xz()) < radius + CLEAR_MARGIN
    };
    let near: Vec<Vec3> = foes
        .iter()
        .filter(|foe| notices(at, foe))
        .map(|(place, _)| *place)
        .collect();
    if near.is_empty() {
        return at;
    }
    let middle = near.iter().sum::<Vec3>() / near.len() as f32;
    let back = (at - middle).with_y(0.0).try_normalize().unwrap_or(Vec3::Z);
    let steps = (1..=CLEAR_STEPS)
        .find(|&steps| {
            let there = at + back * CLEAR_STEP * steps as f32;
            !foes.iter().any(|foe| notices(there, foe))
        })
        .unwrap_or(CLEAR_STEPS);
    at + back * CLEAR_STEP * steps as f32 + Vec3::Y * CLEAR_DROP
}

/// Puts each foe in the player's realm back where it was placed, and the player where they stood as
/// combat last began, but stepped back out of the foes' aggro radii, all in full health and with no
/// threat, target or beats counted. So the fight waits for the player to walk in, even if they first
/// came by a Go To that landed among the foes. A trial is cleared instead, for its host to begin
/// again.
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
            Option<&CombatMoves>,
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
        let radii: Vec<(Vec3, f32)> = foes
            .iter()
            .filter(|(_, actor, ..)| actor.realm == realm)
            .filter_map(|(_, _, placed, .., moves)| Some((placed.position(), moves?.aggro_radius)))
            .collect();
        transform.translation = step_clear(at, &radii);
        commands.entity(player).remove::<ActorMotion>();
    }
    commands
        .entity(player)
        .remove::<(
            TravelTo,
            RouteTo,
            TurnTo,
            PlayClip,
            UnseenBlows,
            Flinch,
            HitReaction,
        )>()
        .despawn_related::<Statuses>()
        .insert(ActorIntent::default());
    for (foe, actor, placed, mut transform, mut health, max, wielded, _) in &mut foes {
        if actor.realm != realm {
            continue;
        }
        health.current = max.value;
        put_back_actor(&mut commands, foe, placed, &mut transform, wielded);
        commands
            .entity(foe)
            .remove::<(
                PlayerThreat,
                WindUp,
                LeftOpen,
                PlayClip,
                TurnTo,
                Engaged,
                CircleStand,
                UnseenBlows,
                Flinch,
                HitReaction,
            )>()
            .despawn_related::<Statuses>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The playground's henchmen, with combat begun at its `playground.arena` bookmark, which is
    /// inside their radius; between the front two; and out of it.
    #[test]
    fn a_fight_starts_over_just_outside_every_foes_radius() {
        let foes = [
            [110.0, 244.0],
            [112.0, 244.0],
            [110.0, 246.0],
            [112.0, 246.0],
        ]
        .map(|[x, z]| (Vec3::new(x, 0.0, z), 4.0));
        let gap = |at: Vec3| {
            let gaps = foes.iter().map(|(place, _)| place.xz().distance(at.xz()));
            gaps.fold(f32::INFINITY, f32::min)
        };
        for [x, z] in [[111.06, 240.31], [111.0, 244.0]] {
            let put = step_clear(Vec3::new(x, 0.0, z), &foes);
            let out = 4.0 + CLEAR_MARGIN..=4.0 + CLEAR_MARGIN + CLEAR_STEP;
            assert!(out.contains(&gap(put)), "{put}, {} m off", gap(put));
        }
        let clear = Vec3::new(110.0, 0.0, 239.0);
        assert_eq!(step_clear(clear, &foes), clear);
    }
}
