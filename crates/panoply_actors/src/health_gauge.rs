//! The health gauge set into a portrait's halo ([portraits.md](../../../docs/portraits.md), Health
//! gauge): a glass vessel whose liquid's level is the actor's health, in three layers of waves. The
//! front layer is the health, and drops at once on a blow; the two behind it are the loss, which
//! holds and drains, so a blow opens a bright band between them. It reads the actor's
//! [`HealthMeter`], so it moves in time with the bar over the actor.

use std::f32::consts::{PI, TAU};

use bevy::{
    annotations::{Precision, Step, ValueRange},
    prelude::*,
};
use panoply_render::HealthGaugeMaterial;

use crate::{health_meter::tick_health_meters, portrait::PortraitSide, HealthMeter};

/// How a portrait's health gauge looks and moves, tuned live in the inspector. Lengths are logical
/// pixels, times are seconds; heights are shares of the glass's radius, from its middle.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct HealthGaugeStyle {
    /// The border image's width.
    #[reflect(@Step(1.0))]
    pub size: f32,
    /// Up from level with the halo's center, toward the back of the head.
    #[reflect(@Precision(1))]
    pub angle: f32,
    /// From the halo's center to the gauge's.
    #[reflect(@Step(1.0))]
    pub distance: f32,
    /// The glass's radius, as a share of the border image's width.
    #[reflect(@Step(0.002))]
    pub glass_radius: f32,
    /// The height of the liquid at full health, short of the top, so that its waves still show.
    #[reflect(@Step(0.02))]
    pub full: f32,
    /// How full the glass looks with the last of the health left, as a share of full, so that one
    /// nearly dead does not look it. The dead's is empty.
    #[reflect(@Step(0.01), @ValueRange(0.0..=0.5))]
    pub least: f32,
    /// The glass behind the liquid.
    pub empty: Color,
    /// How much darker the glass is toward its edge.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub shading: f32,
    /// The border's metal.
    pub metal: Color,
    pub far: GaugeWave,
    pub middle: GaugeWave,
    pub front: GaugeWave,
    /// How much taller a blow makes the waves, as a share of their height, dying away as the
    /// rocking does.
    #[reflect(@Step(0.1))]
    pub roughening: f32,
    /// How far a blow tilts the surfaces, about the glass's middle, as a slope.
    #[reflect(@Step(0.02))]
    pub lean: f32,
    /// How far a blow sends the front's surface down and back.
    #[reflect(@Step(0.01))]
    pub surge: f32,
    /// In swings a second.
    #[reflect(@Step(0.1))]
    pub rock_rate: f32,
    /// How fast the rocking dies away.
    #[reflect(@Step(0.1))]
    pub rock_damping: f32,
}

/// One layer of the liquid's waves.
#[derive(Reflect, Debug, Clone)]
pub struct GaugeWave {
    pub color: Color,
    /// How far the layer darkens with depth.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub gradient: f32,
    /// How far the layer stands above the level it shows.
    #[reflect(@Step(0.01))]
    pub rise: f32,
    /// The waves' height.
    #[reflect(@Step(0.005))]
    pub height: f32,
    /// How many waves fit across the glass.
    #[reflect(@Step(0.05))]
    pub across: f32,
    /// In waves a second; below zero they slide the other way. Whole multiples of 0.05 keep the
    /// waves seamless when the shader's time wraps.
    #[reflect(@Step(0.05))]
    pub speed: f32,
}

impl Default for HealthGaugeStyle {
    fn default() -> Self {
        let wave = |color, gradient, rise, height, across, speed| GaugeWave {
            color,
            gradient,
            rise,
            height,
            across,
            speed,
        };
        Self {
            size: 40.0,
            angle: 38.0,
            distance: 60.0,
            // The glass's 35.4 in the border's 106.
            glass_radius: 0.334,
            full: 0.72,
            least: 0.07,
            empty: Color::srgb_u8(0x1c, 0x0a, 0x0b),
            shading: 0.25,
            metal: Color::srgb_u8(0xbb, 0xb5, 0xa6),
            far: wave(Color::srgb_u8(0x7b, 0x1e, 0x23), 0.3, 0.3, 0.09, 0.75, 0.15),
            middle: wave(Color::srgb_u8(0xee, 0x61, 0x4f), 0.4, 0.13, 0.1, 0.9, -0.55),
            front: wave(Color::srgb_u8(0xb2, 0x3a, 0x3c), 0.5, 0.0, 0.09, 1.1, 0.6),
            roughening: 0.3,
            lean: 0.2,
            surge: 0.08,
            rock_rate: 1.8,
            rock_damping: 1.9,
        }
    }
}

/// Where an empty glass's surface is: below the bottom, so that no wave laps over it.
const EMPTY_HEIGHT: f32 = -1.08;

/// A portrait's gauge, showing `actor`'s [`HealthMeter`] on the halo's `side`. Hidden while the
/// actor has none.
#[derive(Component, Debug, Clone)]
#[require(Node, Visibility)]
pub(crate) struct HealthGauge {
    pub actor: Entity,
    pub side: PortraitSide,
}

/// The gauge's border.
#[derive(Resource)]
struct GaugeArt {
    border: Handle<Image>,
}

impl FromWorld for GaugeArt {
    fn from_world(world: &mut World) -> Self {
        Self {
            border: world
                .resource::<AssetServer>()
                .load("widgets/healthgauge-border.png"),
        }
    }
}

pub(crate) struct HealthGaugePlugin;

impl Plugin for HealthGaugePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<HealthGaugeStyle>()
            .init_resource::<HealthGaugeStyle>()
            .init_resource::<GaugeArt>()
            .add_observer(give_gauge_material)
            .add_systems(Update, draw_health_gauges.after(tick_health_meters));
    }
}

fn give_gauge_material(
    add: On<Add<HealthGauge>>,
    style: Res<HealthGaugeStyle>,
    art: Res<GaugeArt>,
    mut materials: ResMut<Assets<HealthGaugeMaterial>>,
    mut commands: Commands,
) {
    let material = gauge_material(&style, &art, &HealthMeter::resting(1.0));
    commands
        .entity(add.entity)
        .insert(MaterialNode(materials.add(material)));
}

/// Places each gauge on its halo, shows it while its actor has a meter, and draws the meter,
/// writing the material only when a blow has changed what it shows: the shader moves the waves.
fn draw_health_gauges(
    style: Res<HealthGaugeStyle>,
    art: Res<GaugeArt>,
    meters: Query<&HealthMeter>,
    mut materials: ResMut<Assets<HealthGaugeMaterial>>,
    mut gauges: Query<(
        &HealthGauge,
        &mut Node,
        &mut Visibility,
        &MaterialNode<HealthGaugeMaterial>,
    )>,
) {
    for (gauge, mut node, mut visibility, material) in &mut gauges {
        node.set_if_neq(gauge_node(&style, gauge.side));
        let Ok(meter) = meters.get(gauge.actor) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let drawn = gauge_material(&style, &art, meter);
        if materials.get(&material.0) != Some(&drawn) {
            if let Some(mut material) = materials.get_mut(&material.0) {
                *material = drawn;
            }
        }
    }
}

/// The gauge's node, centered on its place on the halo, as a child of the frame.
fn gauge_node(style: &HealthGaugeStyle, side: PortraitSide) -> Node {
    let toward = match side {
        PortraitSide::Left => -1.0,
        PortraitSide::Right => 1.0,
    };
    let angle = style.angle.to_radians();
    let center = Vec2::new(toward * angle.cos(), -angle.sin()) * style.distance;
    Node {
        position_type: PositionType::Absolute,
        left: percent(50.0),
        top: percent(50.0),
        margin: UiRect {
            left: px(center.x - style.size / 2.0),
            top: px(center.y - style.size / 2.0),
            ..default()
        },
        width: px(style.size),
        height: px(style.size),
        ..default()
    }
}

/// The gauge as `meter` has it: the front at its level, the layers behind at its loss, and the
/// motion of the last blow.
fn gauge_material(
    style: &HealthGaugeStyle,
    art: &GaugeArt,
    meter: &HealthMeter,
) -> HealthGaugeMaterial {
    let since = meter.since_blow();
    // Nothing moves once the meter has settled, so the material stays as it is.
    let fade = if meter.settled() {
        0.0
    } else {
        (-style.rock_damping * since).exp()
    };
    let swing = (TAU * style.rock_rate * since).sin();
    let roughening = 1.0 + style.roughening * fade;
    let (level, loss) = (meter.level(), meter.loss_level());
    let lean = if loss > 0.0 {
        style.lean * fade * swing * (loss * 5.0).min(1.0)
    } else {
        0.0
    };
    let alive = level > 0.0;
    let wave = |wave: &GaugeWave, level: f32, surge: f32| {
        // The last of a dead actor's loss drains all the way out.
        let least = style.least * if alive { 1.0 } else { (level * 10.0).min(1.0) };
        let level = least + (1.0 - least) * level;
        // Near empty the waves flatten, so that none laps over the bottom of a dry glass.
        let calm = (level * 6.0).min(1.0);
        Vec4::new(
            EMPTY_HEIGHT + (style.full - EMPTY_HEIGHT) * level + wave.rise * calm + surge,
            wave.height * roughening * calm,
            PI * wave.across,
            wave.speed,
        )
    };
    let surge = if level > 0.0 && level < 1.0 {
        -style.surge * fade * swing
    } else {
        0.0
    };
    let srgb = |color: Color| Vec4::from_array(color.to_srgba().to_f32_array());
    HealthGaugeMaterial {
        empty: srgb(style.empty),
        far_color: srgb(style.far.color),
        middle_color: srgb(style.middle.color),
        front_color: srgb(style.front.color),
        far_wave: wave(&style.far, loss, 0.0),
        middle_wave: wave(&style.middle, loss, 0.0),
        front_wave: wave(&style.front, level, surge),
        gradients: Vec3::new(
            style.far.gradient,
            style.middle.gradient,
            style.front.gradient,
        ),
        metal: srgb(style.metal),
        lean,
        shading: style.shading,
        glass_radius: style.glass_radius,
        border: art.border.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art() -> GaugeArt {
        GaugeArt {
            border: Handle::default(),
        }
    }

    #[test]
    fn a_blow_drops_the_front_at_once_and_the_layers_behind_hold() {
        let style = HealthGaugeStyle::default();
        let mut meter = HealthMeter::resting(1.0);
        let rested = gauge_material(&style, &art(), &meter);
        meter.set(0.5);
        let struck = gauge_material(&style, &art(), &meter);
        assert!(struck.front_wave.x < rested.front_wave.x);
        assert_eq!(struck.middle_wave.x, rested.middle_wave.x);
        assert_eq!(struck.far_wave.x, rested.far_wave.x);
    }

    #[test]
    fn a_gauge_at_rest_is_the_same_from_frame_to_frame() {
        let style = HealthGaugeStyle::default();
        let mut meter = HealthMeter::resting(1.0);
        meter.set(0.5);
        let bar = crate::HealthBarStyle::default();
        for _ in 0..1000 {
            meter.tick(1.0 / 60.0, &bar);
        }
        let once = gauge_material(&style, &art(), &meter);
        meter.tick(1.0 / 60.0, &bar);
        assert_eq!(gauge_material(&style, &art(), &meter), once);
        assert_eq!(once.lean, 0.0);
    }

    #[test]
    fn the_last_of_the_health_still_shows() {
        let style = HealthGaugeStyle::default();
        let front = |level| gauge_material(&style, &art(), &HealthMeter::resting(level)).front_wave;
        // Its surface is above the glass's bottom, at -1.
        let last = front(0.002);
        assert!(last.x > -0.98, "{last}");
        assert!(front(0.1).x > last.x);
        assert!((front(1.0).x - style.full).abs() < 1e-5);
    }

    #[test]
    fn an_empty_glass_has_no_waves() {
        let material = gauge_material(
            &HealthGaugeStyle::default(),
            &art(),
            &HealthMeter::resting(0.0),
        );
        for wave in [material.far_wave, material.middle_wave, material.front_wave] {
            assert_eq!((wave.x, wave.y), (EMPTY_HEIGHT, 0.0));
        }
    }
}
