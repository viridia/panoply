//! The circle ([combat.md](../../../docs/combat.md), The circle): which foes hold a place around
//! the player, and so count beats, and where each foe with threat stands, which is staging apart
//! from the place he holds.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    actor_physics::capsule, combat_log::log_combat, heading_toward, ActiveCombatRules, Actor,
    ActorMotion, ActorScale, CircleRules, CollisionSize, CombatClock, CombatEvent, CombatMode,
    CombatMoves, FightOrder, HealthState, LoggedActor, PlayerActor, PlayerThreat, SkillBook,
};

/// How far inside his shortest reach an engaged foe stands, in m, so that the player's next small
/// step does not put him out of reach. The `Maneuver` goal stops nearer the point than this.
const REACH_SLACK: f32 = 0.25;

/// How many times the bearings on a ring are pushed apart in a tick.
const RELAXATIONS: usize = 4;

/// A foe holding a place in the player's circle: only he counts beats.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct Engaged;

/// The place of a foe who died holding one, which stays empty for
/// [`vacant_beats`](CircleRules::vacant_beats).
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct VacantPlace {
    /// When another may take it, in the beats the clock has run.
    pub free_at: f32,
}

/// How early a vacant place may be taken, in beats: the clock's time is summed from many ticks.
const VACANCY_TOLERANCE: f32 = 0.01;

/// Where a foe with threat stands: on his bearing from the player, at his reach if engaged, on the
/// outer ring if waiting. The `Maneuver` goal walks him there.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Component)]
pub struct CircleStand {
    /// From the player, in radians about the vertical, measured from +x toward +z. It lags his
    /// real direction, and is kept apart from the others' along the ring.
    pub bearing: f32,
    /// Where he aims.
    pub point: Vec3,
    /// He is engaged, and the player is beyond his shortest reach: he may not rest where he is,
    /// however near the point.
    pub must_close: bool,
    /// The player's, in m/s, over the last fixed tick, and so the stand's, but for its bearing's
    /// turning.
    pub player_velocity: Vec3,
}

impl CircleStand {
    /// The heading toward the player from the point, as `ActorMotion::facing` measures it.
    pub fn facing(&self) -> f32 {
        let (sin, cos) = self.bearing.sin_cos();
        heading_toward(Vec3::new(cos, 0.0, sin), Vec3::ZERO)
    }
}

/// A foe in the circle's reckoning.
struct Foe {
    entity: Entity,
    order: Option<FightOrder>,
    position: Vec3,
    /// His share of the places.
    share: f32,
    /// His shortest reach and his longest.
    reach: (f32, f32),
    engaged: bool,
    /// He held a place before this tick.
    was_engaged: bool,
    bearing: Option<f32>,
}

/// Takes places from foes who died, lost threat or left the realm, then gives free ones to the
/// nearest waiting foes whose share fits, a dead foe's once it has been vacant for its beats, or at
/// once if nobody is left to face the player and no action of theirs is passing the beats; and sets
/// where each foe stands. Bearings move only while the foes may: out of combat, or when the clock
/// lets them.
pub(crate) fn order_circle(
    time: Res<Time>,
    rules: Res<ActiveCombatRules>,
    book: Res<SkillBook>,
    combat: Res<CombatMode>,
    clock: Res<CombatClock>,
    player: Query<
        (
            &Actor,
            &ActorMotion,
            Option<&CollisionSize>,
            Option<&ActorScale>,
            Option<&HealthState>,
        ),
        With<PlayerActor>,
    >,
    foes: Query<
        (
            Entity,
            &Actor,
            &ActorMotion,
            &CombatMoves,
            Option<&HealthState>,
            Has<PlayerThreat>,
            Has<Engaged>,
            Option<&CircleStand>,
            Option<&FightOrder>,
            Option<&VacantPlace>,
        ),
        Without<PlayerActor>,
    >,
    mut commands: Commands,
) {
    let Ok((player, motion, size, scale, health)) = player.single() else {
        return;
    };
    let player_dead = health.is_some_and(HealthState::dead);
    let hero = motion.position;
    let player_velocity = (hero - motion.previous) / time.delta_secs().max(1e-6);
    let now = clock.beats_run(rules.beat_secs);
    let mut fight = Vec::new();
    // The places the dead still keep from others.
    let mut vacant = 0.0;
    for (entity, actor, motion, moves, health, threat, engaged, stand, order, place) in &foes {
        let dead = health.is_some_and(HealthState::dead);
        let place = match place {
            None if dead && engaged => {
                let place = VacantPlace {
                    free_at: now + rules.circle.vacant_beats,
                };
                commands.entity(entity).insert(place);
                Some(place)
            }
            place => place.copied(),
        };
        if let Some(place) = place {
            if dead && combat.0 && now < place.free_at - VACANCY_TOLERANCE {
                vacant += moves.places;
            } else {
                commands.entity(entity).remove::<VacantPlace>();
            }
        }
        let in_fight = threat && !player_dead && actor.realm == player.realm && !dead;
        if !in_fight {
            if engaged || stand.is_some() {
                commands.entity(entity).remove::<(Engaged, CircleStand)>();
            }
            continue;
        }
        fight.push(Foe {
            entity,
            order: order.copied(),
            position: motion.position,
            share: moves.places,
            reach: moves.reaches(&book).unwrap_or_default(),
            engaged,
            was_engaged: engaged,
            bearing: stand.map(|stand| stand.bearing),
        });
    }
    // So that a seed gives the same draws.
    fight.sort_by_key(|foe| (foe.order, foe.entity));

    let circle = &rules.circle;
    if !clock.acting() && !fight.iter().any(|foe| foe.engaged) {
        vacant = 0.0;
    }
    fill_places(&mut fight, hero, circle.places - vacant);

    let moving = !combat.0 || clock.foes_move();
    let body = capsule(size, scale).radius;
    let rings = Rings::new(&fight, body, circle);
    let lag = if moving {
        1.0 - (-time.delta_secs() / circle.bearing_lag.max(1e-3)).exp()
    } else {
        0.0
    };
    let bearings = place_bearings(&fight, hero, lag, &rings, circle.stand_gap);
    for (foe, bearing) in fight.iter().zip(bearings) {
        let point = stand_point(foe, hero, bearing, &rings);
        let mut entity = commands.entity(foe.entity);
        entity.insert(CircleStand {
            bearing,
            point,
            must_close: rings.must_close(foe, hero),
            player_velocity,
        });
        // Places are only ever taken here, or by the fight's end.
        if foe.engaged && !foe.was_engaged {
            entity.insert(Engaged);
            let foe = foe.entity;
            commands.queue(move |world: &mut World| {
                log_combat(world, |world| CombatEvent::PlaceTaken {
                    foe: LoggedActor::new(world, foe),
                });
            });
        }
    }
}

/// Gives free places to the nearest waiting foes whose share fits, of `places` in all.
fn fill_places(fight: &mut [Foe], hero: Vec3, places: f32) {
    let mut held: f32 = fight
        .iter()
        .filter(|foe| foe.engaged)
        .map(|foe| foe.share)
        .sum();
    let mut waiting: Vec<usize> = (0..fight.len())
        .filter(|&index| !fight[index].engaged)
        .collect();
    waiting.sort_by(|&a, &b| {
        let distance = |index: usize| fight[index].position.xz().distance(hero.xz());
        distance(a).total_cmp(&distance(b))
    });
    for index in waiting {
        if held + fight[index].share <= places + 1e-3 {
            held += fight[index].share;
            fight[index].engaged = true;
        }
    }
}

/// The two rings' radii, from the player's center.
struct Rings {
    /// Beyond the longest reach of any foe in the fight.
    waiting: f32,
    /// The player's body, for an engaged foe's reach, which is to it.
    body: f32,
    band: f32,
}

impl Rings {
    fn new(fight: &[Foe], body: f32, circle: &CircleRules) -> Self {
        let longest = fight.iter().map(|foe| foe.reach.1).fold(0.0, f32::max);
        Self {
            waiting: body + longest + circle.waiting_margin,
            body,
            band: circle.waiting_band,
        }
    }

    fn radius(&self, foe: &Foe) -> f32 {
        if foe.engaged {
            (self.body + foe.reach.0 - REACH_SLACK).max(self.body)
        } else {
            self.waiting
        }
    }

    /// Whether `foe` is engaged and cannot reach the player at `hero` with every move.
    fn must_close(&self, foe: &Foe, hero: Vec3) -> bool {
        foe.engaged && foe.position.xz().distance(hero.xz()) > self.body + foe.reach.0
    }
}

/// Each foe's bearing: his last turned `lag` of the way toward his real direction from the player,
/// or that direction for one new to the fight; then pushed apart along each ring by `gap` m of arc.
/// The engaged keep apart from each other, and the waiting from each other and from the engaged.
fn place_bearings(fight: &[Foe], hero: Vec3, lag: f32, rings: &Rings, gap: f32) -> Vec<f32> {
    let mut bearings: Vec<f32> = fight
        .iter()
        .map(|foe| {
            let offset = (foe.position - hero).xz();
            let actual = if offset.length_squared() > 1e-6 {
                offset.y.atan2(offset.x)
            } else {
                foe.bearing.unwrap_or(0.0)
            };
            match foe.bearing {
                Some(bearing) => wrap(bearing + wrap(actual - bearing) * lag),
                None => actual,
            }
        })
        .collect();
    let angle = |index: usize| gap / rings.radius(&fight[index]).max(0.1);
    let engaged: Vec<usize> = (0..fight.len()).filter(|&i| fight[i].engaged).collect();
    let waiting: Vec<usize> = (0..fight.len()).filter(|&i| !fight[i].engaged).collect();
    for _ in 0..RELAXATIONS {
        push_apart(&mut bearings, &engaged, &angle);
        push_apart(&mut bearings, &waiting, &angle);
        // The waiting give way to the engaged, who stay where they are.
        for &w in &waiting {
            for &e in &engaged {
                let apart = wrap(bearings[w] - bearings[e]);
                let need = angle(w);
                if apart.abs() < need {
                    bearings[w] = wrap(bearings[e] + need * side(apart, w > e));
                }
            }
        }
    }
    bearings
}

/// Pushes each pair of `ring`'s bearings closer than `angle` of either apart, each half the
/// shortfall.
fn push_apart(bearings: &mut [f32], ring: &[usize], angle: &impl Fn(usize) -> f32) {
    for (n, &a) in ring.iter().enumerate() {
        for &b in &ring[n + 1..] {
            let apart = wrap(bearings[b] - bearings[a]);
            let need = angle(a).max(angle(b));
            if apart.abs() < need {
                let push = (need - apart.abs()) / 2.0 * side(apart, true);
                bearings[a] = wrap(bearings[a] - push);
                bearings[b] = wrap(bearings[b] + push);
            }
        }
    }
}

/// Which way an angle `apart` pushes: its sign, or for two at the same bearing, `later`'s.
fn side(apart: f32, later: bool) -> f32 {
    if apart > 1e-4 || (apart.abs() <= 1e-4 && later) {
        1.0
    } else {
        -1.0
    }
}

/// Where `foe` aims, on `bearing` from the player at `hero`: an engaged foe at his reach; a waiting
/// one where he is, if that is within the band about the outer ring, and otherwise at its nearer
/// edge, so that he stands still while the player moves a little.
fn stand_point(foe: &Foe, hero: Vec3, bearing: f32, rings: &Rings) -> Vec3 {
    let radius = if foe.engaged {
        rings.radius(foe)
    } else {
        let distance = (foe.position - hero).xz().length();
        let half = rings.band / 2.0;
        distance.clamp(rings.waiting - half, rings.waiting + half)
    };
    let (sin, cos) = bearing.sin_cos();
    hero + Vec3::new(cos, 0.0, sin) * radius
}

/// `angle` in radians, brought into (-π, π].
fn wrap(angle: f32) -> f32 {
    let wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI {
        wrapped + TAU
    } else {
        wrapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foe(index: u32, at: Vec3, engaged: bool) -> Foe {
        Foe {
            entity: Entity::from_raw_u32(index + 1).unwrap(),
            order: None,
            position: at,
            share: 1.0,
            reach: (1.5, 1.5),
            engaged,
            was_engaged: engaged,
            bearing: None,
        }
    }

    fn rings(fight: &[Foe]) -> Rings {
        Rings::new(fight, 0.3, &CircleRules::default())
    }

    #[test]
    fn free_places_go_to_the_nearest_whose_share_fits() {
        let mut fight = vec![
            foe(0, Vec3::new(5.0, 0.0, 0.0), false),
            foe(1, Vec3::new(2.0, 0.0, 0.0), false),
            foe(2, Vec3::new(3.0, 0.0, 0.0), false),
            foe(3, Vec3::new(9.0, 0.0, 0.0), false),
        ];
        fight[1].share = 2.0;
        fill_places(&mut fight, Vec3::ZERO, 2.0);
        assert_eq!(
            fight.iter().map(|foe| foe.engaged).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        // A great one fights alone; with him gone, the two nearest ordinary foes step in.
        fight.remove(1);
        fill_places(&mut fight, Vec3::ZERO, 2.0);
        assert_eq!(
            fight.iter().map(|foe| foe.engaged).collect::<Vec<_>>(),
            [true, true, false]
        );
    }

    #[test]
    fn those_who_hold_places_keep_them() {
        let mut fight = vec![
            foe(0, Vec3::new(5.0, 0.0, 0.0), true),
            foe(1, Vec3::new(1.0, 0.0, 0.0), false),
            foe(2, Vec3::new(6.0, 0.0, 0.0), true),
        ];
        fill_places(&mut fight, Vec3::ZERO, 2.0);
        assert!(!fight[1].engaged);
    }

    #[test]
    fn two_engaged_on_one_side_are_parted() {
        let fight = vec![
            foe(0, Vec3::new(0.0, 0.0, 3.0), true),
            foe(1, Vec3::new(0.1, 0.0, 3.0), true),
        ];
        let rings = rings(&fight);
        let bearings = place_bearings(&fight, Vec3::ZERO, 1.0, &rings, 1.5);
        let points: Vec<Vec3> = fight
            .iter()
            .zip(&bearings)
            .map(|(foe, &bearing)| stand_point(foe, Vec3::ZERO, bearing, &rings))
            .collect();
        let apart = wrap(bearings[1] - bearings[0]).abs();
        assert!(
            apart >= 1.5 / rings.radius(&fight[0]) - 1e-3,
            "{apart} rad apart"
        );
        assert!(points[0].distance(points[1]) > 1.2, "{points:?}");
        // Each stays on his own side: between them, they still face the player from +z.
        assert!(points.iter().all(|point| point.z > 0.0), "{points:?}");
    }

    #[test]
    fn the_waiting_keep_off_the_engaged() {
        let fight = vec![
            foe(0, Vec3::new(1.5, 0.0, 0.0), true),
            foe(1, Vec3::new(5.0, 0.0, 0.0), false),
        ];
        let rings = rings(&fight);
        let bearings = place_bearings(&fight, Vec3::ZERO, 1.0, &rings, 1.5);
        assert!(bearings[0].abs() < 1e-4, "the engaged moved: {bearings:?}");
        assert!(
            bearings[1].abs() >= 1.5 / rings.waiting - 1e-3,
            "{bearings:?}"
        );
    }

    /// The player's moving swings a bearing, but only part of the way at once.
    #[test]
    fn bearings_follow_the_player_with_a_lag() {
        let mut fight = vec![foe(0, Vec3::new(2.0, 0.0, 0.0), true)];
        fight[0].bearing = Some(0.0);
        let rings = rings(&fight);
        let hero = Vec3::new(2.0, 0.0, -2.0);
        let lagged = place_bearings(&fight, hero, 0.25, &rings, 1.5)[0];
        let actual = PI / 2.0;
        assert!(lagged > 0.1 && lagged < actual - 0.1, "{lagged}");
        let caught_up = place_bearings(&fight, hero, 1.0, &rings, 1.5)[0];
        assert!((caught_up - actual).abs() < 1e-4, "{caught_up}");
    }

    #[test]
    fn the_waiting_stand_still_within_the_band() {
        let mut fight = vec![foe(0, Vec3::new(4.6, 0.0, 0.0), false)];
        fight[0].bearing = Some(0.0);
        let rings = rings(&fight);
        assert!((rings.waiting - 4.3).abs() < 1e-4, "{}", rings.waiting);
        let still = stand_point(&fight[0], Vec3::ZERO, 0.0, &rings);
        assert!(still.distance(fight[0].position) < 1e-4, "{still}");
        // Too near, he backs off to the band's nearer edge.
        fight[0].position.x = 1.0;
        let off = stand_point(&fight[0], Vec3::ZERO, 0.0, &rings);
        assert!(
            (off.x - (rings.waiting - rings.band / 2.0)).abs() < 1e-4,
            "{off}"
        );
        // An engaged foe stands at his reach, whatever the distance.
        fight[0].engaged = true;
        let engaged = stand_point(&fight[0], Vec3::ZERO, 0.0, &rings);
        assert!(
            (engaged.x - (0.3 + 1.5 - REACH_SLACK)).abs() < 1e-4,
            "{engaged}"
        );
    }

    #[test]
    fn only_the_engaged_must_close_and_only_from_out_of_reach() {
        let mut fight = vec![foe(0, Vec3::new(1.75, 0.0, 0.0), true)];
        let rings = rings(&fight);
        assert!(!rings.must_close(&fight[0], Vec3::ZERO));
        fight[0].position.x = 1.85;
        assert!(rings.must_close(&fight[0], Vec3::ZERO));
        fight[0].engaged = false;
        assert!(!rings.must_close(&fight[0], Vec3::ZERO));
    }

    #[test]
    fn a_stand_faces_the_player() {
        let hero = Vec3::new(3.0, 0.0, -1.0);
        for bearing in [0.0, 1.0, -2.5] {
            let (sin, cos) = f32::sin_cos(bearing);
            let point = hero + Vec3::new(cos, 0.0, sin) * 2.0;
            let stand = CircleStand {
                bearing,
                point,
                must_close: false,
                player_velocity: Vec3::ZERO,
            };
            let toward = heading_toward(point, hero);
            assert!(wrap(stand.facing() - toward).abs() < 1e-4, "{bearing}");
        }
    }

    #[test]
    fn angles_wrap_into_a_half_turn_either_way() {
        assert!((wrap(3.0 * PI / 2.0) + PI / 2.0).abs() < 1e-5);
        assert!((wrap(-3.0 * PI / 2.0) - PI / 2.0).abs() < 1e-5);
        assert!((wrap(PI) - PI).abs() < 1e-5);
    }
}
