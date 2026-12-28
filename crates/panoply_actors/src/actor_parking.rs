//! Parking (R56): an actor sitting in a chair or lying in a bed, and the steps it gets in and out
//! by (R82). Getting out takes longer than the goal that parked it lasts, so the state is the
//! actor's: it outlives the goal, and the actor's other goals wait until it is gone (R57).

use std::f32::consts::{FRAC_PI_4, TAU};

use bevy::prelude::*;
use panoply_core::{
    realm_physics::{collision_groups, group_filter},
    RealmPhysics, ToRapier, Viewpoint,
};
use panoply_nav::NavRoutes;
use rapier3d::prelude::{Capsule, Pose, Ray};

use crate::{
    actor_bump::AURA_GAP, actor_control::angle_between, actor_physics::GroundReady, capsule, faces,
    heading_toward, ActionFinished, Actor, ActorHeld, ActorIntent, ActorMotion, ActorResting,
    ActorScale, CollisionSize, HealthState, Pace,
};

/// How a fixture is parked in, by which of its marks the actor ends on.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParkingPose {
    Sit,
    Sleep,
}

/// Where an actor is on its way in or out. Getting out passes through them in reverse.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParkingStep {
    /// Beside the fixture, on the floor: turning its back to the chair, or sitting on the edge of
    /// the bed.
    Beside,
    /// Moving onto the mark it parks on, or settled there about to get out.
    Onto,
    /// Parked, until told to leave.
    Parked,
}

/// An actor parked in a fixture, or getting in or out of it, off the ground's physics (R78): only
/// `park_actors` moves it. Its place is copied from the fixture, which may go first. Triggers
/// [`ActionFinished`] once it is parked, and again once it is out and this is removed.
#[derive(Component, Reflect, Debug, Clone)]
#[reflect(Component)]
pub struct ActorParking {
    pub pose: ParkingPose,
    /// The goal that parked it.
    pub goal: Entity,
    /// Where it parks, at the height of the fixture's floor: the clips hold the height of the seat.
    pub mark: Vec3,
    /// The heading it parks at, the fixture's front.
    pub heading: f32,
    /// Where it may stand to get out, by preference the nearest.
    pub exits: Vec<Vec3>,
    pub step: ParkingStep,
    pub leaving: bool,
    /// How long the step has run, in seconds at a rate of 1 (see `rate`).
    elapsed: f32,
    /// Where the actor was as the step began.
    from: Option<Vec3>,
    /// Where it gets out to, once chosen.
    exit: Option<Vec3>,
}

/// What an actor does in one step.
struct StepMotion {
    clip: &'static str,
    /// How long the clip takes to fade in, in seconds.
    fade: f32,
    /// The least the step takes, in seconds.
    seconds: f32,
    heading: f32,
    /// Where it goes, in a straight line (R32), if it moves.
    to: Option<Vec3>,
}

/// How fast a parking actor turns, in radians per second.
const PARK_TURN_RATE: f32 = 4.0;

/// How much faster than the times and speeds given here an actor gets in and out of a chair.
const SIT_RATE: f32 = 2.0;

/// How long an actor that found nowhere to get out waits before it looks again, in seconds.
const EXIT_RETRY: f32 = 0.25;

impl ActorParking {
    pub fn new(
        pose: ParkingPose,
        goal: Entity,
        mark: Vec3,
        heading: f32,
        exits: Vec<Vec3>,
    ) -> Self {
        Self {
            pose,
            goal,
            mark,
            heading,
            exits,
            step: ParkingStep::Beside,
            leaving: false,
            elapsed: 0.0,
            from: None,
            exit: None,
        }
    }

    /// Settled in the fixture, not on the way in or out.
    pub fn settled(&self) -> bool {
        self.step == ParkingStep::Parked && !self.leaving
    }

    /// Starts getting out, from whichever step it is at.
    pub fn leave(&mut self) {
        if self.leaving {
            return;
        }
        self.leaving = true;
        if self.step == ParkingStep::Beside {
            // Still where it stood.
            self.exit = self.from;
        }
        let step = self.step.min(ParkingStep::Onto);
        self.begin(step);
    }

    fn begin(&mut self, step: ParkingStep) {
        self.step = step;
        self.elapsed = 0.0;
        self.from = None;
    }

    /// How fast its steps, turns and fades run.
    fn rate(&self) -> f32 {
        match self.pose {
            ParkingPose::Sit => SIT_RATE,
            ParkingPose::Sleep => 1.0,
        }
    }

    /// Whether it needs an exit chosen before it can go on.
    fn needs_exit(&self) -> bool {
        self.leaving && self.step == ParkingStep::Beside && self.exit.is_none()
    }

    /// The clip it plays now, and how long that takes to fade in, in seconds.
    pub(crate) fn clip(&self) -> (&'static str, f32) {
        // Until it has somewhere to get out to, it keeps the pose it had.
        let shown = if self.needs_exit() {
            ParkingStep::Onto
        } else {
            self.step
        };
        let motion = self.motion(shown, self.mark);
        (motion.clip, motion.fade / self.rate())
    }

    /// What it does in `step`, an actor who began it at `from`.
    fn motion(&self, step: ParkingStep, from: Vec3) -> StepMotion {
        use {ParkingPose::*, ParkingStep::*};
        let toward_exit = self
            .exit
            .filter(|exit| exit.xz().distance(from.xz()) > 0.01)
            .map_or(self.heading, |exit| heading_toward(from, exit));
        // Halfway round from its back to the chair, on whichever side of it the actor is.
        let side = angle_between(self.heading, heading_toward(self.mark, from)).signum();
        let half_round = self.heading + side * FRAC_PI_4;
        let (clip, fade, seconds, heading, to) = match (self.pose, self.leaving, step) {
            (Sit, false, Beside) => ("SitPrep", 0.7, 0.3, half_round, None),
            (Sit, false, Onto) => ("SitPrep", 0.4, 0.4, self.heading, Some(self.mark)),
            (Sit, false, Parked) => ("Sit", 0.3, 0.0, self.heading, Some(self.mark)),
            (Sit, true, Beside) => ("SitPrep", 0.3, 0.3, toward_exit, self.exit),
            (Sit, true, _) => ("Sit", 0.1, 0.1, self.heading, Some(self.mark)),
            // On the edge, its back to the middle of the bed.
            (Sleep, false, Beside) => ("Sit", 0.4, 0.45, heading_toward(self.mark, from), None),
            (Sleep, false, Onto) => ("SleepPrep", 0.4, 0.4, self.heading, Some(self.mark)),
            (Sleep, false, Parked) => ("SleepBed", 0.7, 0.0, self.heading, Some(self.mark)),
            (Sleep, true, Beside) => ("Sit", 0.5, 0.5, toward_exit, self.exit),
            (Sleep, true, _) => ("SleepPrep", 0.7, 0.7, self.heading, Some(self.mark)),
        };
        StepMotion {
            clip,
            fade,
            seconds,
            heading: heading.rem_euclid(TAU),
            to,
        }
    }

    /// Moves the actor one tick of `dt` on its way, and says what came of it.
    fn advance(&mut self, motion: &mut ActorMotion, dt: f32) -> ParkingProgress {
        if self.needs_exit() {
            return ParkingProgress::Under;
        }
        let dt = dt * self.rate();
        let from = *self.from.get_or_insert(motion.position);
        let doing = self.motion(self.step, from);
        self.elapsed += dt;
        let turn = angle_between(motion.facing, doing.heading);
        let most = PARK_TURN_RATE * dt;
        motion.facing = (motion.facing + turn.clamp(-most, most)).rem_euclid(TAU);
        let mut seconds = doing.seconds;
        if let Some(to) = doing.to {
            // No faster than a walk, times the rate, however far its exit is.
            seconds = seconds.max(from.distance(to) / Pace::Walk.speed());
            let part = if seconds > 0.0 {
                (self.elapsed / seconds).min(1.0)
            } else {
                1.0
            };
            motion.position = from.lerp(to, part);
        }
        if self.step == ParkingStep::Parked
            || self.elapsed < seconds
            || !faces(motion.facing, doing.heading)
        {
            return ParkingProgress::Under;
        }
        match (self.step, self.leaving) {
            (ParkingStep::Beside, false) => self.begin(ParkingStep::Onto),
            (ParkingStep::Onto, false) => {
                self.begin(ParkingStep::Parked);
                return ParkingProgress::Settled;
            }
            (ParkingStep::Beside, true) => return ParkingProgress::Out,
            (_, true) => self.begin(ParkingStep::Beside),
            (ParkingStep::Parked, false) => {}
        }
        ParkingProgress::Under
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ParkingProgress {
    Under,
    Settled,
    Out,
}

/// Another actor, as one getting out sees it.
struct Bystander {
    entity: Entity,
    realm: Entity,
    position: Vec3,
    radius: f32,
}

/// How high above the floor the line to an exit is checked for walls, in m.
pub(crate) const WALL_CHECK_HEIGHT: f32 = 1.0;

/// How much smaller than its capsule the space an actor needs to stand is, in m, so that touching
/// the floor or the fixture beside it is no collision.
pub(crate) const STAND_SLACK: f32 = 0.03;

/// Whether an actor of `shape` parked at `mark` could get out to stand at `at`: it would be inside
/// nothing solid, would not be pushed by any of `others`, and no wall is between.
fn exit_free(
    physics: &RealmPhysics,
    shape: &Capsule,
    mark: Vec3,
    at: Vec3,
    others: &[&Bystander],
) -> bool {
    let crowded = others.iter().any(|other| {
        (other.position.y - at.y).abs() < 2.0 * (shape.half_height() + shape.radius)
            && other.position.xz().distance(at.xz()) < other.radius + shape.radius + AURA_GAP
    });
    if crowded {
        return false;
    }
    let body = Capsule::new_y(shape.half_height(), shape.radius - STAND_SLACK);
    let center = at + Vec3::Y * (shape.half_height() + shape.radius);
    let queries = physics
        .world()
        .query_pipeline_with_filter(group_filter(collision_groups::BLOCKING));
    let pose = Pose::from_translation(center.to_rapier());
    if queries.intersect_shape(pose, &body).next().is_some() {
        return false;
    }
    let from = mark + Vec3::Y * WALL_CHECK_HEIGHT;
    let way = (at - mark).with_y(0.0);
    let ray = Ray::new(from.to_rapier(), way.normalize_or_zero().to_rapier());
    let walls = group_filter(collision_groups::WALL);
    physics
        .world()
        .cast_ray(&ray, way.length(), true, walls)
        .is_none()
}

/// The nearest to `from` of `points` that is `free`.
fn nearest_free(
    from: Vec3,
    points: impl IntoIterator<Item = Vec3>,
    free: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    points
        .into_iter()
        .filter(|&point| free(point))
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
}

/// How far from its mark an actor with no `enter` mark free looks for somewhere to stand, in rings
/// this far apart, in m, up to this many, each tried in this many directions.
const RING_STEP: f32 = 0.25;
const RINGS: usize = 12;
const RING_POINTS: usize = 16;

/// The points round `mark`, nearest ring first.
pub(crate) fn rings(mark: Vec3) -> impl Iterator<Item = Vec3> {
    (1..=RINGS).flat_map(move |ring| {
        (0..RING_POINTS).map(move |point| {
            let angle = TAU * point as f32 / RING_POINTS as f32;
            mark + Quat::from_rotation_y(angle) * Vec3::Z * ring as f32 * RING_STEP
        })
    })
}

/// Takes parking actors through their steps, one fixed tick at a time. Runs after `move_actors`,
/// which leaves them alone. Only the viewpoint's realm moves, as for any actor. One getting out
/// goes to its nearest `enter` mark that is free, or with none, to the nearest place on the
/// navigation mesh that is; until there is one, or while the ground there is not built, it stays.
/// One that dies is left to its physics.
pub(crate) fn park_actors(
    mut commands: Commands,
    mut parking: Query<(
        Entity,
        &Actor,
        &mut ActorParking,
        &mut ActorMotion,
        Option<&mut ActorIntent>,
        Option<&CollisionSize>,
        Option<&ActorScale>,
        Option<&HealthState>,
    )>,
    standing: Query<
        (
            Entity,
            &Actor,
            &ActorMotion,
            Option<&CollisionSize>,
            Option<&ActorScale>,
        ),
        (Without<ActorParking>, Without<ActorHeld>),
    >,
    realms: Query<&RealmPhysics>,
    routes: NavRoutes,
    ground: GroundReady,
    viewpoint: Res<Viewpoint>,
    time: Res<Time<Fixed>>,
) {
    let dt = time.timestep().as_secs_f32();
    let mut others = Vec::new();
    if parking
        .iter()
        .any(|(_, _, parking, ..)| parking.needs_exit())
    {
        let bystander = |entity, actor: &Actor, motion: &ActorMotion, size, scale| Bystander {
            entity,
            realm: actor.realm,
            position: motion.position,
            radius: capsule(size, scale).radius,
        };
        others.extend(
            standing
                .iter()
                .map(|(entity, actor, motion, size, scale)| {
                    bystander(entity, actor, motion, size, scale)
                })
                .chain(
                    parking
                        .iter()
                        .map(|(entity, actor, _, motion, _, size, scale, _)| {
                            bystander(entity, actor, motion, size, scale)
                        }),
                ),
        );
    }
    for (entity, actor, mut parked, mut motion, intent, size, scale, health) in &mut parking {
        if viewpoint.realm != Some(actor.realm) {
            continue;
        }
        if health.is_some_and(HealthState::dead) {
            commands
                .entity(entity)
                .remove::<(ActorParking, ActorResting)>();
            continue;
        }
        if parked.needs_exit() {
            parked.elapsed -= dt;
            let shape = capsule(size, scale);
            if parked.elapsed <= 0.0 && ground.under(actor.realm, motion.position, shape.radius) {
                if let Ok(physics) = realms.get(actor.realm) {
                    let nearby: Vec<&Bystander> = others
                        .iter()
                        .filter(|other| other.entity != entity && other.realm == actor.realm)
                        .collect();
                    let mark = parked.mark;
                    let free = |at| exit_free(physics, &shape, mark, at, &nearby);
                    let exit =
                        nearest_free(motion.position, parked.exits.clone(), free).or_else(|| {
                            // Rings come nearest first.
                            rings(mark)
                                .filter_map(|point| routes.ground_at(actor.realm, point).ok()?)
                                .filter(|point| (point.y - mark.y).abs() < WALL_CHECK_HEIGHT)
                                .find(|&point| free(point))
                        });
                    parked.elapsed = if exit.is_some() { 0.0 } else { EXIT_RETRY };
                    parked.exit = exit;
                }
            }
        }
        let progress = parked.advance(&mut motion, dt);
        motion.vertical_speed = 0.0;
        motion.push = Vec2::ZERO;
        // Out, it stands as it got up.
        if let Some(mut intent) = intent {
            intent.heading = motion.facing;
            intent.speed = 0.0;
        }
        match progress {
            ParkingProgress::Under => {}
            ParkingProgress::Settled => commands.trigger(ActionFinished { entity }),
            ParkingProgress::Out => {
                motion.last_stood = motion.position;
                // Its physics has the last word on where it stands, so it does not rest yet.
                commands
                    .entity(entity)
                    .remove::<(ActorParking, ActorResting)>();
                commands.trigger(ActionFinished { entity });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    const DT: f32 = 1.0 / 64.0;
    const MARK: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    const BESIDE: Vec3 = Vec3::new(0.0, 0.0, 0.6);
    const ACROSS: Vec3 = Vec3::new(0.0, 0.0, -0.6);

    fn parking(pose: ParkingPose) -> (ActorParking, ActorMotion) {
        let parking = ActorParking::new(
            pose,
            Entity::PLACEHOLDER,
            MARK,
            PI / 2.0,
            vec![BESIDE, ACROSS],
        );
        (parking, ActorMotion::standing_at(BESIDE, PI))
    }

    /// Runs until something comes of it, and gives that and the clips played on the way.
    fn run(
        parking: &mut ActorParking,
        motion: &mut ActorMotion,
    ) -> (ParkingProgress, Vec<&'static str>) {
        let mut clips = Vec::new();
        for _ in 0..640 {
            let clip = parking.clip().0;
            if clips.last() != Some(&clip) {
                clips.push(clip);
            }
            let progress = parking.advance(motion, DT);
            if progress != ParkingProgress::Under {
                return (progress, clips);
            }
        }
        panic!("still at {parking:?}");
    }

    #[test]
    fn an_actor_sits_down_and_gets_up_by_the_other_side() {
        let (mut chair, mut motion) = parking(ParkingPose::Sit);
        let (progress, clips) = run(&mut chair, &mut motion);
        assert_eq!(progress, ParkingProgress::Settled);
        assert_eq!(clips, ["SitPrep"]);
        assert_eq!(chair.clip().0, "Sit");
        assert_eq!(motion.position, MARK);
        assert!(faces(motion.facing, chair.heading), "{}", motion.facing);

        chair.leave();
        chair.exit = Some(ACROSS);
        let (progress, clips) = run(&mut chair, &mut motion);
        assert_eq!(progress, ParkingProgress::Out);
        assert_eq!(clips, ["Sit", "SitPrep"]);
        assert_eq!(motion.position, ACROSS);
        assert!(faces(motion.facing, PI), "{}", motion.facing);
    }

    /// Through the edge of the bed both ways.
    #[test]
    fn an_actor_sits_on_the_bed_before_lying_down_and_before_getting_up() {
        let (mut bed, mut motion) = parking(ParkingPose::Sleep);
        let (progress, clips) = run(&mut bed, &mut motion);
        assert_eq!(progress, ParkingProgress::Settled);
        assert_eq!(clips, ["Sit", "SleepPrep"]);
        assert_eq!(bed.clip().0, "SleepBed");
        assert_eq!(motion.position, MARK);

        bed.leave();
        bed.exit = Some(BESIDE);
        let (progress, clips) = run(&mut bed, &mut motion);
        assert_eq!(progress, ParkingProgress::Out);
        assert_eq!(clips, ["SleepPrep", "Sit"]);
        assert_eq!(motion.position, BESIDE);
    }

    #[test]
    fn on_the_edge_of_the_bed_its_back_is_to_the_middle() {
        let (mut bed, mut motion) = parking(ParkingPose::Sleep);
        while bed.step == ParkingStep::Beside {
            bed.advance(&mut motion, DT);
        }
        assert_eq!(motion.position, BESIDE, "moved before it lay down");
        assert!(faces(motion.facing, heading_toward(MARK, BESIDE)));
    }

    #[test]
    fn an_actor_turns_away_from_the_chair_on_either_side_of_it() {
        for beside in [BESIDE, ACROSS] {
            let (mut chair, _) = parking(ParkingPose::Sit);
            let mut motion = ActorMotion::standing_at(beside, 0.0);
            while chair.step == ParkingStep::Beside {
                chair.advance(&mut motion, DT);
            }
            let forward = Quat::from_rotation_y(motion.facing) * Vec3::Z;
            assert!(forward.dot(beside) > 0.0, "faces the chair from {beside}");
        }
    }

    #[test]
    fn called_away_as_it_starts_an_actor_does_not_sit_first() {
        let (mut chair, mut motion) = parking(ParkingPose::Sit);
        chair.advance(&mut motion, DT);
        chair.leave();
        chair.advance(&mut motion, DT);
        assert_eq!(chair.step, ParkingStep::Beside);
        assert_eq!(run(&mut chair, &mut motion).0, ParkingProgress::Out);
        assert_eq!(motion.position, BESIDE);
    }

    #[test]
    fn with_nowhere_to_get_out_it_stays() {
        let (mut chair, mut motion) = parking(ParkingPose::Sit);
        run(&mut chair, &mut motion);
        chair.leave();
        for _ in 0..640 {
            assert_eq!(chair.advance(&mut motion, DT), ParkingProgress::Under);
        }
        assert_eq!(motion.position, MARK);
        assert_eq!(chair.clip().0, "Sit");
    }

    #[test]
    fn an_exit_someone_stands_at_is_not_free() {
        let physics = RealmPhysics::default();
        let shape = capsule(None, None);
        let player = |position| Bystander {
            entity: Entity::PLACEHOLDER,
            realm: Entity::PLACEHOLDER,
            position,
            radius: shape.radius,
        };
        let exit = |others: &[&Bystander]| {
            nearest_free(MARK + Vec3::Z * 0.1, [BESIDE, ACROSS], |at| {
                exit_free(&physics, &shape, MARK, at, others)
            })
        };
        assert_eq!(exit(&[]), Some(BESIDE));
        assert_eq!(exit(&[&player(BESIDE + Vec3::Z * 0.3)]), Some(ACROSS));
        assert_eq!(exit(&[&player(BESIDE), &player(ACROSS)]), None);
    }
}
