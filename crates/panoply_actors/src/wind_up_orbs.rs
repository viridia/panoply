//! The orbs over a foe's health bar, which count the beats of its wind-up
//! ([combat.md](../../../docs/combat.md), Wind-ups): one a beat, in an arc along the bar's curve.

use std::f32::consts::TAU;

use bevy::{
    annotations::{Step, ValueRange},
    prelude::*,
};
use panoply_render::{WindUpOrbsMaterial, MAX_ORBS};

use crate::{HealthBarStyle, LandedBlow, WindUp};

/// The glass of an orb: `deep` at its upper right, `pale` at its lower left.
#[derive(Reflect, Debug, Clone)]
pub struct OrbGlass {
    pub deep: Color,
    pub pale: Color,
}

/// How the orbs look and move, tuned live in the inspector. Lengths are logical pixels.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct WindUpOrbStyle {
    /// An orb's diameter, within the line around it.
    #[reflect(@Step(0.5))]
    pub size: f32,
    /// From one orb's center to the next, across the arc.
    #[reflect(@Step(0.5))]
    pub spacing: f32,
    /// From the bar's line to the orbs'.
    #[reflect(@Step(0.5))]
    pub gap: f32,
    /// The width of the line around each.
    #[reflect(@Step(0.25))]
    pub contour: f32,

    pub unlit: OrbGlass,
    pub lit: OrbGlass,
    /// The last orb's, once lit.
    pub last: OrbGlass,

    /// How far an orb turns toward white as it lights.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub flash: f32,
    /// How fast that dies away, per second.
    #[reflect(@Step(0.5))]
    pub flash_decay: f32,

    pub glow: Color,
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub glow_opacity: f32,
    /// How far the glow reaches past the last orb's line.
    #[reflect(@Step(0.5))]
    pub glow_width: f32,
    /// In breaths a second.
    #[reflect(@Step(0.1))]
    pub breath_rate: f32,
    /// How much of the glow is gone at the end of each breath.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub breath_depth: f32,
}

impl Default for WindUpOrbStyle {
    fn default() -> Self {
        let glass = |deep: [u8; 3], pale: [u8; 3]| OrbGlass {
            deep: Color::srgb_u8(deep[0], deep[1], deep[2]),
            pale: Color::srgb_u8(pale[0], pale[1], pale[2]),
        };
        Self {
            size: 7.0,
            spacing: 11.0,
            gap: 1.5,
            contour: 1.25,
            unlit: glass([0x23, 0x36, 0x42], [0x45, 0x58, 0x75]),
            lit: glass([0x02, 0x5c, 0xc6], [0x7d, 0xb0, 0xe7]),
            last: glass([0xc6, 0x60, 0x02], [0xe7, 0xc2, 0x7d]),
            flash: 0.8,
            flash_decay: 5.0,
            glow: Color::srgb_u8(0xff, 0xf4, 0x7d),
            glow_opacity: 0.75,
            glow_width: 4.0,
            breath_rate: 0.6,
            breath_depth: 0.4,
        }
    }
}

/// How long the filled arc of a blow that has landed stays, in seconds.
const LANDED_SECS: f32 = 0.3;

/// Below this a flash is over, so that orbs at rest are drawn alike from frame to frame.
const LEAST_FLASH: f32 = 0.01;

/// A foe's count toward its blow. One more orb is lit than beats are counted, so that a full arc is
/// a blow the player's next beat brings, and may still answer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct OrbCount {
    beats: u32,
    lit: u32,
    /// The blow has just landed.
    landed: bool,
}

impl OrbCount {
    /// The count to show at `now`: the blow that has just landed, full, then the one committed to.
    pub fn of(wind_up: Option<&WindUp>, landed: Option<&LandedBlow>, now: f32) -> Option<Self> {
        if let Some(landed) = landed.filter(|landed| now - landed.at < LANDED_SECS) {
            return Some(Self {
                beats: landed.beats,
                lit: landed.beats,
                landed: true,
            });
        }
        wind_up.map(|wind_up| {
            let beats = wind_up.skill.beats_to_count();
            Self {
                beats,
                lit: (wind_up.count + 1).min(beats),
                landed: false,
            }
        })
    }
}

/// The node that draws the orbs of `actor`'s wind-up.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct WindUpOrbs {
    pub actor: Entity,
    /// How many orbs there are.
    pub beats: u32,
    /// When each lit orb lit, in the game clock's seconds.
    pub lit_at: Vec<f32>,
}

impl WindUpOrbs {
    /// Lights orbs up to `count`, starting over if it is another blow's.
    fn follow(&mut self, count: OrbCount, now: f32) {
        let lit = count.lit as usize;
        if count.beats != self.beats || lit < self.lit_at.len() {
            self.lit_at.clear();
        }
        self.beats = count.beats;
        self.lit_at.resize(lit, now);
    }

    /// The light of each orb drawn: 0 dark, 1 lit, more as it flashes. Past [`MAX_ORBS`], the last
    /// ones, so that the end of the count is right.
    fn lights(&self, style: &WindUpOrbStyle, now: f32) -> Vec<f32> {
        (0..self.beats as usize)
            .skip((self.beats as usize).saturating_sub(MAX_ORBS))
            .map(|orb| {
                let Some(lit_at) = self.lit_at.get(orb) else {
                    return 0.0;
                };
                let flash = style.flash * (-style.flash_decay * (now - lit_at)).exp();
                if flash < LEAST_FLASH {
                    1.0
                } else {
                    1.0 + flash
                }
            })
            .collect()
    }
}

/// Where `count` orbs are, y down, from the point on a level with the bar's ends and midway between
/// them.
fn orb_centers(bar: &HealthBarStyle, style: &WindUpOrbStyle, count: usize) -> Vec<Vec2> {
    let half_width = bar.width * 0.5;
    (0..count)
        .map(|orb| {
            // The bar's center line, as its shader has it: y = curve x² - bow.
            let x = (orb as f32 - (count as f32 - 1.0) * 0.5) * style.spacing;
            let curve = bar.bow / (half_width * half_width);
            let on_line = Vec2::new(x, curve * x * x - bar.bow);
            let outward = Vec2::new(2.0 * curve * x, -1.0).normalize();
            let across = x / half_width;
            let tube = bar.thickness * 0.5 * (1.0 + bar.swell * across * across);
            let clear = tube + bar.contour + style.gap + style.contour + style.size * 0.5;
            on_line + outward * clear
        })
        .collect()
}

/// How high the arc stands over the level of the bar's ends, its glow aside.
pub(crate) fn arc_height(bar: &HealthBarStyle, style: &WindUpOrbStyle) -> f32 {
    let top = orb_centers(bar, style, 1)[0].y;
    style.size * 0.5 + style.contour - top
}

/// The bounds of the orbs' node about the point [`orb_centers`] measures from, with room for the
/// longest arc and for the glow.
fn node_bounds(bar: &HealthBarStyle, style: &WindUpOrbStyle) -> Rect {
    let mut bounds = Rect::from_corners(Vec2::ZERO, Vec2::ZERO);
    for count in [MAX_ORBS, 1] {
        for center in orb_centers(bar, style, count) {
            bounds = bounds.union_point(center);
        }
    }
    bounds.inflate(style.size * 0.5 + style.contour + style.glow_width.max(0.0) + 1.0)
}

/// The orbs' node, for a parent in which `origin` is the point midway between the bar's ends.
pub(crate) fn spawn_orbs(
    commands: &mut Commands,
    materials: &mut Assets<WindUpOrbsMaterial>,
    actor: Entity,
    bar: &HealthBarStyle,
    style: &WindUpOrbStyle,
    origin: Vec2,
) -> Entity {
    let bounds = node_bounds(bar, style);
    let at = origin + bounds.min;
    let orbs = WindUpOrbs {
        actor,
        beats: 0,
        lit_at: Vec::new(),
    };
    // Drawn from the count by `draw_orbs` in the same frame.
    let material = materials.add(orbs_material(bar, style, &[1.0], 0.0));
    commands
        .spawn((
            Name::new("WindUpOrbs"),
            orbs,
            MaterialNode(material),
            Node {
                position_type: PositionType::Absolute,
                left: px(at.x),
                top: px(at.y),
                width: px(bounds.width()),
                height: px(bounds.height()),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

/// Orbs with these `lights`, and the last one's glow at `glow` of its opacity.
fn orbs_material(
    bar: &HealthBarStyle,
    style: &WindUpOrbStyle,
    lights: &[f32],
    glow: f32,
) -> WindUpOrbsMaterial {
    let srgb = |color: Color| color.to_srgba().to_vec4();
    let bounds = node_bounds(bar, style);
    let mut orbs = [Vec4::ZERO; MAX_ORBS];
    let centers = orb_centers(bar, style, lights.len());
    for ((orb, center), light) in orbs.iter_mut().zip(centers).zip(lights) {
        *orb = (center - bounds.min).extend(*light).extend(0.0);
    }
    WindUpOrbsMaterial {
        orbs,
        dark_deep: srgb(style.unlit.deep),
        dark_pale: srgb(style.unlit.pale),
        lit_deep: srgb(style.lit.deep),
        lit_pale: srgb(style.lit.pale),
        last_deep: srgb(style.last.deep),
        last_pale: srgb(style.last.pale),
        glow: srgb(style.glow.with_alpha(glow)),
        ink: crate::nameplate::INK.to_vec4(),
        size: bounds.size(),
        count: lights.len() as u32,
        radius: style.size * 0.5,
        contour: style.contour,
        glow_width: style.glow_width,
    }
}

/// Draws each foe's orbs from its count, writing their material only while something in it moves.
pub(crate) fn draw_orbs(
    time: Res<Time>,
    bar: Res<HealthBarStyle>,
    style: Res<WindUpOrbStyle>,
    actors: Query<(Option<&WindUp>, Option<&LandedBlow>)>,
    mut materials: ResMut<Assets<WindUpOrbsMaterial>>,
    mut nodes: Query<(&mut WindUpOrbs, &MaterialNode<WindUpOrbsMaterial>)>,
) {
    let now = time.elapsed_secs();
    for (mut orbs, node) in &mut nodes {
        let Ok((wind_up, landed)) = actors.get(orbs.actor) else {
            continue;
        };
        let Some(count) = OrbCount::of(wind_up, landed, now).filter(|count| count.beats > 0) else {
            continue;
        };
        if count.beats != orbs.beats || count.lit as usize != orbs.lit_at.len() {
            orbs.follow(count, now);
        }
        // The last flashes again as the blow lands.
        if let Some(landed) = landed.filter(|_| count.landed) {
            if let Some(lit_at) = orbs.lit_at.last_mut() {
                *lit_at = lit_at.max(landed.at);
            }
        }
        let glow = if count.lit < count.beats {
            0.0
        } else if count.landed {
            1.0
        } else {
            let since = orbs.lit_at.last().map_or(0.0, |lit_at| now - lit_at);
            style.glow_opacity * breath(&style, since)
        };
        let drawn = orbs_material(&bar, &style, &orbs.lights(&style, now), glow);
        if materials.get(&node.0) != Some(&drawn) {
            if let Some(mut material) = materials.get_mut(&node.0) {
                *material = drawn;
            }
        }
    }
}

/// How much of the glow there is `since` seconds after it began, at its fullest first.
fn breath(style: &WindUpOrbStyle, since: f32) -> f32 {
    let out = 0.5 - 0.5 * (TAU * style.breath_rate * since).cos();
    1.0 - style.breath_depth * out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat_skill::tests::blow;

    fn orbs() -> WindUpOrbs {
        WindUpOrbs {
            actor: Entity::PLACEHOLDER,
            beats: 0,
            lit_at: Vec::new(),
        }
    }

    fn counting(beats: u32, lit: u32) -> OrbCount {
        OrbCount {
            beats,
            lit,
            landed: false,
        }
    }

    #[test]
    fn a_landed_blows_arc_stays_full_a_moment() {
        let wind_up = WindUp {
            skill: blow(5, 9.0, 1.5),
            count: 1,
        };
        let landed = LandedBlow { beats: 2, at: 10.0 };
        let full = OrbCount {
            landed: true,
            ..counting(2, 2)
        };
        let shown = |wind_up, now| OrbCount::of(wind_up, Some(&landed), now);
        assert_eq!(shown(Some(&wind_up), 10.1), Some(full));
        assert_eq!(shown(Some(&wind_up), 11.0), Some(counting(5, 2)));
        assert_eq!(shown(None, 11.0), None);
    }

    #[test]
    fn an_arc_is_full_when_the_next_beat_strikes() {
        // The last count is that of a blow held, with the player out of reach.
        for (count, lit) in [(0, 1), (1, 2), (2, 3), (3, 3)] {
            let wind_up = WindUp {
                skill: blow(3, 9.0, 1.5),
                count,
            };
            let shown = OrbCount::of(Some(&wind_up), None, 0.0);
            assert_eq!(shown, Some(counting(3, lit)));
            assert_eq!(lit == 3, wind_up.beats_left() == 1);
        }
    }

    #[test]
    fn an_orb_flashes_as_it_lights_and_another_blow_starts_over() {
        let style = WindUpOrbStyle::default();
        let mut orbs = orbs();
        orbs.follow(counting(3, 1), 0.0);
        assert_eq!(orbs.lights(&style, 0.0), [1.0 + style.flash, 0.0, 0.0]);
        orbs.follow(counting(3, 2), 5.0);
        assert_eq!(orbs.lights(&style, 5.0), [1.0, 1.0 + style.flash, 0.0]);
        orbs.follow(counting(3, 3), 6.0);
        // Another as long, whose first orb lights anew.
        orbs.follow(counting(3, 1), 9.0);
        assert_eq!(orbs.lights(&style, 9.0), [1.0 + style.flash, 0.0, 0.0]);
        // And one of another length.
        orbs.follow(counting(5, 1), 12.0);
        assert_eq!(orbs.lit_at, [12.0]);
    }

    #[test]
    fn past_the_most_drawn_the_end_of_the_count_shows() {
        let style = WindUpOrbStyle::default();
        let mut orbs = orbs();
        let beats = MAX_ORBS as u32 + 2;
        orbs.follow(counting(beats, beats - 1), 0.0);
        let lights = orbs.lights(&style, 60.0);
        assert_eq!(lights.len(), MAX_ORBS);
        assert_eq!(lights[MAX_ORBS - 2..], [1.0, 0.0]);
    }

    #[test]
    fn the_arc_is_symmetrical_and_within_its_node() {
        let (bar, style) = (HealthBarStyle::default(), WindUpOrbStyle::default());
        let bounds = node_bounds(&bar, &style);
        for count in 1..=MAX_ORBS {
            let centers = orb_centers(&bar, &style, count);
            for (left, right) in centers.iter().zip(centers.iter().rev()) {
                assert!((left.x + right.x).abs() < 1e-4 && (left.y - right.y).abs() < 1e-4);
            }
            for center in centers {
                assert!(bounds.contains(center));
                assert!(center.y - style.size * 0.5 >= -arc_height(&bar, &style));
            }
        }
    }
}
