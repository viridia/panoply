//! An actor's health as a gauge shows it: the level, the paler loss that drains after it, and the
//! motion of a blow. It follows the actor's health and knows nothing of how a gauge is drawn, so
//! that every gauge of one actor agrees.

use std::f32::consts::TAU;

use bevy::{
    annotations::{Step, ValueRange},
    prelude::*,
};

use crate::{hit_reaction::shown_health, HealthMax, HealthState, UnseenBlows};

/// The colors of a health bar's liquid along the bar.
#[derive(Reflect, Debug, Clone)]
pub struct HealthBarGradient {
    pub left: Color,
    pub middle: Color,
    pub right: Color,
}

/// How a health bar looks and moves, tuned live in the inspector. Lengths are logical pixels,
/// times are seconds.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct HealthBarStyle {
    #[reflect(@Step(1.0))]
    pub width: f32,
    /// At the middle.
    #[reflect(@Step(0.5))]
    pub thickness: f32,
    /// How far the middle stands above the ends.
    #[reflect(@Step(0.5))]
    pub bow: f32,
    /// How much thicker the ends are than the middle, as a share of `thickness`.
    #[reflect(@Step(0.05))]
    pub swell: f32,
    /// How square the ends are: round at 0.
    #[reflect(@Step(0.1), @ValueRange(0.0..=2.0))]
    pub blunt: f32,
    /// The width of the line around the bar.
    #[reflect(@Step(0.25))]
    pub contour: f32,
    /// From the actor's head to the bar.
    #[reflect(@Step(1.0))]
    pub lift: f32,

    /// Stays with the bar as the level falls, so the last of the liquid is the left end's color.
    pub liquid: HealthBarGradient,
    /// How far the loss is from the liquid's color toward cream.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub loss_paleness: f32,
    /// The empty part, whose alpha is how much it hides what is behind it.
    pub glass: Color,
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub shading: f32,
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub highlight: f32,
    /// The share of the width the highlight runs.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub highlight_length: f32,
    /// How much of each of the highlight's ends fades, as a share of the width.
    #[reflect(@Step(0.01), @ValueRange(0.0..=0.5))]
    pub highlight_fade: f32,
    /// The width of the gap in the highlight, as a share of the bar's.
    #[reflect(@Step(0.01), @ValueRange(0.0..=0.5))]
    pub highlight_gap: f32,
    /// How far right of the middle the gap is, as a share of the width.
    #[reflect(@Step(0.01), @ValueRange(-0.5..=0.5))]
    pub highlight_gap_at: f32,

    /// How far a blow turns the liquid toward cream.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub flash: f32,
    /// How long the loss stays before it drains.
    #[reflect(@Step(0.05))]
    pub loss_hold: f32,
    #[reflect(@Step(0.05))]
    pub loss_drain: f32,
    /// How far a blow sends the liquid's surface past its new level and back.
    #[reflect(@Step(0.25))]
    pub surge: f32,
    /// In swings a second.
    #[reflect(@Step(0.1))]
    pub surge_rate: f32,
    /// How fast the swings die away.
    #[reflect(@Step(0.1))]
    pub surge_damping: f32,

    /// The opacity of an engaged foe's bar, once a blow is past.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub rest_opacity: f32,
    /// The same of anyone else's: a foe waiting for a place in the circle, or a bystander.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub waiting_opacity: f32,
    /// The bar's opacity while the actor is the target, or the pointer is on it, if it would
    /// otherwise be less.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub hover_opacity: f32,
    /// How long a blow keeps the bar at full opacity.
    #[reflect(@Step(0.1))]
    pub bright_hold: f32,
    /// How long it then takes to dim to rest.
    #[reflect(@Step(0.05))]
    pub dim_time: f32,
    /// How long a dead actor's bar takes to fade, from when its loss starts to drain.
    #[reflect(@Step(0.05))]
    pub death_fade: f32,
}

impl Default for HealthBarStyle {
    fn default() -> Self {
        Self {
            width: 74.0,
            thickness: 3.5,
            bow: 13.0,
            swell: 1.2,
            blunt: 1.0,
            contour: 1.5,
            lift: 2.0,
            liquid: HealthBarGradient {
                left: Color::srgb_u8(0x88, 0x00, 0x48),
                middle: Color::srgb_u8(0x97, 0x00, 0x01),
                right: Color::srgb_u8(0xc9, 0x4e, 0x00),
            },
            loss_paleness: 0.6,
            glass: Color::srgb_u8(0x19, 0x15, 0x10).with_alpha(0.6),
            shading: 0.0,
            highlight: 0.9,
            highlight_length: 0.6,
            highlight_fade: 0.1,
            highlight_gap: 0.04,
            highlight_gap_at: 0.17,
            flash: 0.35,
            loss_hold: 0.1,
            loss_drain: 0.7,
            surge: 1.5,
            surge_rate: 2.6,
            surge_damping: 1.9,
            rest_opacity: 0.75,
            waiting_opacity: 0.4,
            hover_opacity: 1.0,
            bright_hold: 1.5,
            dim_time: 1.0,
            death_fade: 1.0,
        }
    }
}

/// Long enough after a blow that nothing it set moving still moves, in seconds.
const SETTLED: f32 = 10.0;

/// How fast a blow's flash dies away, per second.
const FLASH_DECAY: f32 = 5.0;

/// The least loss the drain's speed is taken from, so that the last of it does not creep.
const LEAST_LOSS: f32 = 0.08;

/// The health an actor's gauges show. Levels are shares of the max, from 0 to 1.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct HealthMeter {
    level: f32,
    /// The top of the loss, at `level` once it has drained.
    loss_level: f32,
    /// Seconds since the last blow, up to [`SETTLED`].
    since_blow: f32,
}

impl HealthMeter {
    /// A meter at `level`, as though no blow had brought it there.
    pub fn resting(level: f32) -> Self {
        Self {
            level,
            loss_level: level,
            since_blow: SETTLED,
        }
    }

    /// Moves to `level`: at once, a blow if it is lower, leaving the loss to drain.
    pub fn set(&mut self, level: f32) {
        if level < self.level {
            self.since_blow = 0.0;
        }
        self.level = level;
        self.loss_level = self.loss_level.max(level);
    }

    pub fn tick(&mut self, dt: f32, style: &HealthBarStyle) {
        self.since_blow = (self.since_blow + dt).min(SETTLED);
        if self.since_blow > style.loss_hold {
            let loss = (self.loss_level - self.level).max(LEAST_LOSS);
            let drained = dt * loss * 3.0 / style.loss_drain.max(0.01);
            self.loss_level = (self.loss_level - drained).max(self.level);
        }
    }

    /// Whether time changes nothing until the next blow.
    pub fn settled(&self) -> bool {
        self.since_blow >= SETTLED && self.loss_level == self.level
    }

    pub fn level(&self) -> f32 {
        self.level
    }

    pub fn loss_level(&self) -> f32 {
        self.loss_level
    }

    /// Seconds since the last blow, held at [`SETTLED`] once nothing it set moving still moves.
    pub fn since_blow(&self) -> f32 {
        self.since_blow
    }

    /// Whether a bar over the actor has anything to show: not for the unhurt unless `engaged`, nor
    /// for the dead once their bar has faded.
    pub fn shows(&self, style: &HealthBarStyle, engaged: bool) -> bool {
        (engaged || self.level < 1.0) && self.presence(style) > 0.0
    }

    /// 1 for the living, falling to 0 as a dead actor's bar fades.
    fn presence(&self, style: &HealthBarStyle) -> f32 {
        if self.level > 0.0 {
            return 1.0;
        }
        1.0 - ramp(self.since_blow, style.loss_hold, style.death_fade)
    }

    /// The bar's opacity: full after a blow, then dimming to rest. From 0 to 1, `hover` is how far
    /// the pointer, or being the target, has brightened it, and `engaged` how far from
    /// `waiting_opacity` to `rest_opacity` its rest is.
    pub fn opacity(&self, style: &HealthBarStyle, hover: f32, engaged: f32) -> f32 {
        let dimmed = ramp(self.since_blow, style.bright_hold, style.dim_time);
        let rest = style.waiting_opacity.lerp(style.rest_opacity, engaged);
        let opacity = 1.0.lerp(rest, dimmed);
        let hovered = opacity.max(style.hover_opacity);
        opacity.lerp(hovered, hover) * self.presence(style)
    }

    /// How far the liquid is turned toward cream, from 0 to 1.
    pub fn flash(&self, style: &HealthBarStyle) -> f32 {
        if self.since_blow >= SETTLED {
            return 0.0;
        }
        style.flash * (-FLASH_DECAY * self.since_blow).exp()
    }

    /// How far the liquid's surface is short of its level, in logical pixels, as it rocks after a
    /// blow.
    pub fn surge(&self, style: &HealthBarStyle) -> f32 {
        if self.since_blow >= SETTLED || self.level <= 0.0 || self.level >= 1.0 {
            return 0.0;
        }
        style.surge
            * (-style.surge_damping * self.since_blow).exp()
            * (TAU * style.surge_rate * self.since_blow).sin()
    }
}

/// How far `time` is through the `length` seconds after `start`, from 0 to 1.
fn ramp(time: f32, start: f32, length: f32) -> f32 {
    ((time - start) / length.max(0.01)).clamp(0.0, 1.0)
}

/// Gives each actor with health a meter, at rest, and moves it as the health it is seen to have, or
/// its max, changes.
pub(crate) fn follow_health(
    mut commands: Commands,
    mut actors: Query<
        (
            Entity,
            &HealthState,
            &HealthMax,
            Option<&UnseenBlows>,
            Option<&mut HealthMeter>,
        ),
        Or<(
            Changed<HealthState>,
            Changed<HealthMax>,
            Changed<UnseenBlows>,
            Without<HealthMeter>,
        )>,
    >,
) {
    for (entity, health, max, unseen, meter) in &mut actors {
        let level = if max.value > 0.0 {
            (shown_health(health, unseen) / max.value).clamp(0.0, 1.0)
        } else {
            0.0
        };
        match meter {
            Some(mut meter) => meter.set(level),
            None => {
                commands
                    .entity(entity)
                    .try_insert(HealthMeter::resting(level));
            }
        }
    }
}

pub(crate) fn tick_health_meters(
    time: Res<Time>,
    style: Res<HealthBarStyle>,
    mut meters: Query<&mut HealthMeter>,
) {
    for mut meter in &mut meters {
        if !meter.settled() {
            meter.tick(time.delta_secs(), &style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ticks `meter` for `seconds`, a frame at a time.
    fn run(meter: &mut HealthMeter, style: &HealthBarStyle, seconds: f32) {
        const FRAME: f32 = 1.0 / 60.0;
        for _ in 0..(seconds / FRAME).round() as u32 {
            meter.tick(FRAME, style);
        }
    }

    #[test]
    fn a_blow_drops_the_level_at_once_and_its_loss_holds_then_drains() {
        let style = HealthBarStyle::default();
        let mut meter = HealthMeter::resting(1.0);
        assert!(meter.settled() && !meter.shows(&style, false));
        meter.set(0.6);
        assert_eq!((meter.level(), meter.loss_level()), (0.6, 1.0));
        assert!(meter.shows(&style, false) && !meter.settled());
        assert_eq!(meter.opacity(&style, 0.0, 1.0), 1.0);
        run(&mut meter, &style, style.loss_hold - 0.05);
        assert_eq!(meter.loss_level(), 1.0);
        run(&mut meter, &style, 0.2);
        assert!(meter.loss_level() < 1.0 && meter.loss_level() > 0.6);
        run(&mut meter, &style, SETTLED);
        assert!(meter.settled());
        assert_eq!((meter.level(), meter.loss_level()), (0.6, 0.6));
        assert_eq!(meter.opacity(&style, 0.0, 1.0), style.rest_opacity);
        assert_eq!(meter.opacity(&style, 0.0, 0.0), style.waiting_opacity);
        assert_eq!((meter.flash(&style), meter.surge(&style)), (0.0, 0.0));
    }

    #[test]
    fn a_second_blow_holds_what_the_first_has_left_to_drain() {
        let style = HealthBarStyle::default();
        let mut meter = HealthMeter::resting(1.0);
        meter.set(0.7);
        run(&mut meter, &style, style.loss_hold + 0.1);
        let draining = meter.loss_level();
        assert!(draining < 1.0 && draining > 0.7);
        meter.set(0.4);
        run(&mut meter, &style, style.loss_hold - 0.05);
        assert_eq!((meter.level(), meter.loss_level()), (0.4, draining));
    }

    #[test]
    fn healing_is_no_blow() {
        let style = HealthBarStyle::default();
        let mut meter = HealthMeter::resting(0.3);
        meter.set(0.8);
        assert_eq!(meter, HealthMeter::resting(0.8));
        meter.set(1.0);
        assert!(!meter.shows(&style, false) && meter.shows(&style, true));
    }

    #[test]
    fn a_dead_actors_bar_fades_and_stays_gone() {
        let style = HealthBarStyle::default();
        let mut meter = HealthMeter::resting(0.2);
        meter.set(0.0);
        assert!(meter.shows(&style, true));
        run(&mut meter, &style, style.loss_hold + style.death_fade * 0.5);
        let opacity = meter.opacity(&style, 1.0, 1.0);
        assert!(opacity > 0.0 && opacity < 1.0, "{opacity}");
        run(&mut meter, &style, style.death_fade);
        assert!(!meter.shows(&style, true));
        // One that was dead when it came into being never had a bar.
        assert!(!HealthMeter::resting(0.0).shows(&style, true));
    }

    #[test]
    fn hovering_brightens_a_bar_at_rest_and_never_dims_one() {
        let mut style = HealthBarStyle::default();
        let meter = HealthMeter::resting(0.5);
        assert_eq!(meter.opacity(&style, 1.0, 1.0), style.hover_opacity);
        style.hover_opacity = style.waiting_opacity;
        assert_eq!(meter.opacity(&style, 1.0, 1.0), style.rest_opacity);
        let mut struck = meter;
        struck.set(0.4);
        assert_eq!(struck.opacity(&style, 1.0, 1.0), 1.0);
    }
}
