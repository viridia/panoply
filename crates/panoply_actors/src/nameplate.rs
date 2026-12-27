//! Nameplates over actors in play ([combat.md](../../../docs/combat.md), Signals): a health bar
//! over each near the player that is wounded or engaged with them, the orbs of its wind-up, and the
//! name of the one under the pointer. Never the player's, whose portrait stands for them.

use bevy::{
    annotations::{Step, ValueRange},
    ecs::system::SystemParam,
    picking::hover::Hovered,
    platform::collections::HashMap,
    prelude::*,
};
use panoply_core::{GameMode, WorldAnchor, GAME_UI_FONT};
use panoply_exemplar::Exemplar;
use panoply_render::{HealthBarMaterial, WindUpOrbsMaterial};

use crate::{
    actor_physics::pick_capsule,
    foe_mark::{load_mark_images, settle_marks, spawn_mark, FoeMarkImages},
    health_meter::{follow_health, tick_health_meters},
    player_skills::can_use_opening,
    wind_up_orbs::{arc_height, draw_orbs, spawn_orbs, OrbCount},
    Actor, ActorScale, CollisionSize, CombatClock, CombatMoves, Engaged, FoeMark, FoeMarkIcon,
    FoeMarkStyle, HealthBarStyle, HealthMeter, HealthState, LandedBlow, LeftOpen, PlayerActor,
    PlayerTarget, WindUp, WindUpOrbStyle, WindUpOrbs, TARGET_RANGE,
};

/// How a nameplate's name looks, tuned live in the inspector. Lengths are logical pixels.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct NameplateStyle {
    #[reflect(@Step(0.5))]
    pub name_size: f32,
    pub name_color: Color,
    /// A name wider than this wraps between its words, its lines centered.
    #[reflect(@Step(5.0))]
    pub name_width: f32,
    /// From the name to the orbs, or to where they would be over one who fights.
    #[reflect(@Step(1.0))]
    pub name_gap: f32,
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub shadow_opacity: f32,
    /// Down and to the right.
    #[reflect(@Step(0.25))]
    pub shadow_offset: f32,
    #[reflect(@Step(0.25))]
    pub outline_width: f32,
    /// Of each of the outline's copies of the name, which overlap.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub outline_opacity: f32,
    /// Of the soft dark pool behind the name.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub pool_opacity: f32,
    #[reflect(@Step(1.0))]
    pub pool_blur: f32,
}

impl Default for NameplateStyle {
    fn default() -> Self {
        Self {
            name_size: 16.0,
            name_color: Color::srgb_u8(0xf6, 0xef, 0xdc),
            name_width: 130.0,
            name_gap: 7.0,
            shadow_opacity: 0.8,
            shadow_offset: 1.0,
            outline_width: 1.0,
            outline_opacity: 0.5,
            pool_opacity: 0.35,
            pool_blur: 12.0,
        }
    }
}

/// Behind all other UI.
const NAMEPLATE_Z: i32 = -1;

/// How long a bar takes to brighten or dim, as the pointer, the target or the circle's places
/// change, in seconds.
const BAR_EASE: f32 = 0.15;

/// How far the liquid's surface leans, as a share of its surge.
const SURGE_LEAN: f32 = 0.4;

/// The line around the bar and the orbs, nearly black.
pub(crate) const INK: Srgba = Srgba::rgb(0.047, 0.035, 0.024);

/// What a blow turns the liquid toward, and what the loss is paled with.
const FLASH_CREAM: Srgba = Srgba::rgb(1.0, 0.941, 0.843);
const LOSS_CREAM: Srgba = Srgba::rgb(1.0, 0.925, 0.804);

/// The UI root over an actor, a [`WorldAnchor`]: the name over the gauges, whichever are shown.
#[derive(Component, Default)]
struct Nameplate {
    name: Option<Entity>,
    /// A box of one size, whatever is in it, so that the name over it stays where it is as the bar
    /// and the orbs come and go.
    gauges: Option<Entity>,
    /// In `gauges`, as the orbs are.
    bar: Option<Entity>,
    orbs: Option<Entity>,
    /// Past the box's right side, so that it moves nothing.
    mark: Option<(FoeMark, Entity)>,
}

/// A nameplate's bar, which shows `actor`'s [`HealthMeter`].
#[derive(Component)]
struct HealthBar {
    actor: Entity,
    /// How far the pointer, or being the target, has brightened the bar, from 0 to 1.
    hover: f32,
    /// How far it has come from the look of a waiting foe's to that of an engaged one's, from 0 to
    /// 1.
    engaged: f32,
}

pub(crate) struct NameplatePlugin;

impl Plugin for NameplatePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<HealthMeter>()
            .register_type::<HealthBarStyle>()
            .register_type::<NameplateStyle>()
            .register_type::<WindUpOrbStyle>()
            .register_type::<WindUpOrbs>()
            .register_type::<FoeMarkStyle>()
            .register_type::<FoeMarkIcon>()
            .init_resource::<HealthBarStyle>()
            .init_resource::<NameplateStyle>()
            .init_resource::<WindUpOrbStyle>()
            .init_resource::<FoeMarkStyle>()
            .init_resource::<FoeMarkImages>()
            .add_systems(Startup, load_mark_images)
            .add_systems(
                Update,
                (
                    follow_health,
                    tick_health_meters,
                    show_nameplates,
                    draw_health_bars,
                    draw_orbs,
                    settle_marks,
                )
                    .chain(),
            );
    }
}

/// What an actor's nameplate shows.
struct Shown {
    name: Option<String>,
    /// The box for the bar and the orbs: over anyone who fights, even with neither to show.
    gauges: bool,
    bar: bool,
    engaged: bool,
    orbs: bool,
    mark: Option<FoeMark>,
    /// The actor's, in meters.
    height: f32,
}

/// What nameplates are made with.
#[derive(SystemParam)]
struct PlateArt<'w> {
    style: Res<'w, NameplateStyle>,
    bar_style: Res<'w, HealthBarStyle>,
    orb_style: Res<'w, WindUpOrbStyle>,
    mark_style: Res<'w, FoeMarkStyle>,
    bars: ResMut<'w, Assets<HealthBarMaterial>>,
    orbs: ResMut<'w, Assets<WindUpOrbsMaterial>>,
    marks: Res<'w, FoeMarkImages>,
}

impl PlateArt<'_> {
    fn restyled(&self) -> bool {
        self.style.is_changed()
            || self.bar_style.is_changed()
            || self.orb_style.is_changed()
            || self.mark_style.is_changed()
    }

    /// Where in the gauges' box the point midway between the bar's ends is.
    fn gauges_origin(&self) -> Vec2 {
        let bar = BarBounds::new(&self.bar_style);
        let above = arc_height(&self.bar_style, &self.orb_style).max(bar.above);
        Vec2::new(self.bar_style.width * 0.5, above)
    }

    /// Gives `plate`, whose entity is `root`, over `actor`, the parts in `shown`, and takes away
    /// the others.
    fn fit(
        &mut self,
        commands: &mut Commands,
        (root, plate): (Entity, &mut Nameplate),
        actor: Entity,
        shown: Shown,
    ) {
        if plate.name.is_some() != shown.name.is_some() {
            if let Some(name) = plate.name.take() {
                commands.entity(name).try_despawn();
            } else if let Some(name) = shown.name {
                let name = spawn_name(commands, name, &self.style);
                commands.entity(root).insert_children(0, &[name]);
                plate.name = Some(name);
            }
        }
        if plate.gauges.is_some() != shown.gauges {
            if let Some(gauges) = plate.gauges.take() {
                commands.entity(gauges).try_despawn();
                (plate.bar, plate.orbs, plate.mark) = (None, None, None);
            } else {
                let gauges = self.spawn_gauges(commands);
                commands.entity(root).add_child(gauges);
                plate.gauges = Some(gauges);
            }
        }
        let Some(gauges) = plate.gauges else {
            return;
        };
        let origin = self.gauges_origin();
        if plate.bar.is_some() != shown.bar {
            if let Some(bar) = plate.bar.take() {
                commands.entity(bar).try_despawn();
            } else {
                let engaged = f32::from(u8::from(shown.engaged));
                let bar = HealthBar {
                    actor,
                    hover: 0.0,
                    engaged,
                };
                let bar = spawn_bar(commands, &mut self.bars, bar, &self.bar_style, origin);
                // Under the orbs' glow.
                commands.entity(gauges).insert_children(0, &[bar]);
                plate.bar = Some(bar);
            }
        }
        if plate.orbs.is_some() != shown.orbs {
            if let Some(orbs) = plate.orbs.take() {
                commands.entity(orbs).try_despawn();
            } else {
                let (bar, style) = (&self.bar_style, &self.orb_style);
                let orbs = spawn_orbs(commands, &mut self.orbs, actor, bar, style, origin);
                commands.entity(gauges).add_child(orbs);
                plate.orbs = Some(orbs);
            }
        }
        if plate.mark.map(|(mark, _)| mark) != shown.mark {
            if let Some((_, icon)) = plate.mark.take() {
                commands.entity(icon).try_despawn();
            }
            if let Some(mark) = shown.mark {
                let bar_end = Vec2::new(self.bar_style.width, origin.y);
                let style = &self.mark_style;
                let icon = spawn_mark(commands, &self.marks, actor, mark, style, bar_end);
                commands.entity(gauges).add_child(icon);
                plate.mark = Some((mark, icon));
            }
        }
    }

    fn spawn_gauges(&self, commands: &mut Commands) -> Entity {
        let below = BarBounds::new(&self.bar_style).below;
        commands
            .spawn((
                Name::new("NameplateGauges"),
                Node {
                    width: px(self.bar_style.width),
                    height: px(self.gauges_origin().y + below),
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id()
    }
}

/// Keeps a nameplate over each actor that needs one in play, with the parts it needs. A change of
/// style makes them all again.
fn show_nameplates(
    mut commands: Commands,
    mode: Option<Res<State<GameMode>>>,
    mut art: PlateArt,
    exemplars: Res<Assets<Exemplar>>,
    player: Query<(&Actor, &GlobalTransform), With<PlayerActor>>,
    actors: Query<
        (
            Entity,
            &Actor,
            &GlobalTransform,
            &Hovered,
            Option<&HealthMeter>,
            Option<&CollisionSize>,
            Option<&ActorScale>,
            (Option<&HealthState>, Option<&WindUp>, Option<&LandedBlow>),
            (Has<CombatMoves>, Has<Engaged>, Has<LeftOpen>),
        ),
        Without<PlayerActor>,
    >,
    time: Res<Time>,
    clock: Res<CombatClock>,
    mut plates: Query<(Entity, &WorldAnchor, &mut Nameplate)>,
) {
    let playing = mode.is_some_and(|mode| *mode.get() == GameMode::Play);
    let near_player = |actor: &Actor, at: &GlobalTransform| {
        player.single().is_ok_and(|(player, player_at)| {
            actor.realm == player.realm
                && at.translation().distance(player_at.translation()) <= TARGET_RANGE
        })
    };
    let mut wanted: HashMap<Entity, Shown> = actors
        .iter()
        .filter(|_| playing)
        .filter_map(
            |(entity, actor, at, hovered, meter, size, scale, blows, fight)| {
                let name = hovered
                    .get()
                    .then(|| Exemplar::display_name_of(&exemplars, &actor.exemplar))
                    .flatten();
                let (fights, engaged, open) = fight;
                let bar = meter.is_some_and(|meter| meter.shows(&art.bar_style, engaged))
                    && near_player(actor, at);
                let capsule = pick_capsule(size, scale);
                let height = 2.0 * (capsule.half_height() + capsule.radius);
                let (health, wind_up, landed) = blows;
                let orbs = OrbCount::of(wind_up, landed, time.elapsed_secs()).is_some()
                    && !health.is_some_and(HealthState::dead);
                // As the skill that needs it lights.
                let mark =
                    (engaged && can_use_opening(open, health, &clock)).then_some(FoeMark::Open);
                let any = name.is_some() || bar || orbs || mark.is_some();
                let shown = Shown {
                    name,
                    gauges: fights || bar || orbs || mark.is_some(),
                    bar,
                    engaged,
                    orbs,
                    mark,
                    height,
                };
                any.then_some((entity, shown))
            },
        )
        .collect();

    let restyled = art.restyled();
    for (entity, anchor, mut plate) in &mut plates {
        if restyled || !wanted.contains_key(&anchor.target) {
            commands.entity(entity).try_despawn();
            continue;
        }
        if let Some(shown) = wanted.remove(&anchor.target) {
            art.fit(&mut commands, (entity, &mut *plate), anchor.target, shown);
        }
    }

    for (actor, shown) in wanted {
        let root = commands
            .spawn((
                Name::new("Nameplate"),
                WorldAnchor::over(actor, shown.height),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::bottom(px(art.bar_style.lift)),
                    ..default()
                },
                GlobalZIndex(NAMEPLATE_Z),
            ))
            .id();
        let mut plate = Nameplate::default();
        art.fit(&mut commands, (root, &mut plate), actor, shown);
        commands.entity(root).insert(plate);
    }
}

/// The name, dark behind and around so that it reads over any ground: eight copies of it make the
/// outline, as Bevy's text has none of its own.
fn spawn_name(commands: &mut Commands, name: String, style: &NameplateStyle) -> Entity {
    let text = |color: Color| {
        (
            Text::new(name.clone()),
            TextFont {
                font: FontSource::Family(GAME_UI_FONT.into()),
                font_size: FontSize::Px(style.name_size),
                ..default()
            },
            TextColor(color),
            TextLayout::new(Justify::Center, LineBreak::WordBoundary),
            Pickable::IGNORE,
        )
    };
    let black = |opacity: f32| Color::BLACK.with_alpha(opacity);
    commands
        .spawn((
            Name::new("NameplateName"),
            Node {
                max_width: px(style.name_width),
                margin: UiRect::bottom(px(style.name_gap)),
                border_radius: BorderRadius::all(px(style.name_size * 0.4)),
                ..default()
            },
            BoxShadow::new(
                black(style.pool_opacity),
                px(0),
                px(0),
                px(0),
                // Bevy takes the blur's standard deviation, which is half of a CSS blur's radius.
                px(style.pool_blur * 0.5),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|parts| {
            if style.outline_width > 0.0 {
                for eighth in 0..8 {
                    let offset = Vec2::from_angle(eighth as f32 * std::f32::consts::FRAC_PI_4)
                        * style.outline_width;
                    parts.spawn((
                        text(black(style.outline_opacity)),
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(offset.x),
                            top: px(offset.y),
                            // As wide as the name itself, so that it wraps where the name does.
                            width: percent(100),
                            ..default()
                        },
                    ));
                }
            }
            parts.spawn((
                Name::new("NameplateText"),
                text(style.name_color),
                TextShadow {
                    offset: Vec2::splat(style.shadow_offset),
                    color: black(style.shadow_opacity),
                },
            ));
        })
        .id()
}

/// A bar's node: the tube's bounds, with room around them for the contour and its soft edge, which
/// the layout does not see.
struct BarBounds {
    /// From the line between the tube's ends to the tube's top and to its foot.
    above: f32,
    below: f32,
    /// The room on every side.
    margin: f32,
}

impl BarBounds {
    fn new(style: &HealthBarStyle) -> Self {
        let middle = style.thickness * 0.5;
        let ends = middle * (1.0 + style.swell);
        // How far a blunt cap's corner reaches past a round one's edge.
        let corner = ends * (2f32.powf(0.5 - 1.0 / (2.0 + style.blunt)) - 1.0);
        Self {
            above: ends.max(style.bow + middle),
            below: ends.max(middle - style.bow),
            margin: style.contour + corner + 1.0,
        }
    }

    fn size(&self, style: &HealthBarStyle) -> Vec2 {
        Vec2::new(style.width, self.above + self.below) + 2.0 * self.margin
    }

    fn origin(&self, style: &HealthBarStyle) -> Vec2 {
        Vec2::new(style.width * 0.5, self.above) + self.margin
    }
}

fn spawn_bar(
    commands: &mut Commands,
    materials: &mut Assets<HealthBarMaterial>,
    bar: HealthBar,
    style: &HealthBarStyle,
    origin: Vec2,
) -> Entity {
    let bounds = BarBounds::new(style);
    let size = bounds.size(style);
    let at = origin - bounds.origin(style);
    // Drawn from the meter by `draw_health_bars` in the same frame.
    let material = materials.add(bar_material(style, &HealthMeter::resting(1.0), &bar));
    commands
        .spawn((
            Name::new("HealthBar"),
            bar,
            MaterialNode(material),
            Node {
                position_type: PositionType::Absolute,
                left: px(at.x),
                top: px(at.y),
                width: px(size.x),
                height: px(size.y),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

/// `bar` as `meter` has it.
fn bar_material(style: &HealthBarStyle, meter: &HealthMeter, bar: &HealthBar) -> HealthBarMaterial {
    let bounds = BarBounds::new(style);
    let srgb = |color: Color| color.to_srgba().to_vec4();
    let surge = meter.surge(style);
    let level = if meter.level() <= 0.0 || meter.level() >= 1.0 {
        meter.level()
    } else {
        // Short of full, which has no surface.
        (meter.level() - surge / style.width).clamp(0.0, 0.999)
    };
    HealthBarMaterial {
        liquid_left: srgb(style.liquid.left),
        liquid_middle: srgb(style.liquid.middle),
        liquid_right: srgb(style.liquid.right),
        flash: FLASH_CREAM.with_alpha(meter.flash(style)).to_vec4(),
        loss: LOSS_CREAM.with_alpha(style.loss_paleness).to_vec4(),
        glass: style.glass.into(),
        ink: INK.into(),
        size: bounds.size(style),
        origin: bounds.origin(style),
        width: style.width,
        thickness: style.thickness,
        bow: style.bow,
        swell: style.swell,
        blunt: style.blunt,
        contour: style.contour,
        level,
        loss_level: meter.loss_level(),
        lean: surge * SURGE_LEAN,
        shading: style.shading,
        highlight: style.highlight,
        highlight_length: style.highlight_length,
        highlight_fade: style.highlight_fade,
        highlight_gap: style.highlight_gap,
        highlight_gap_at: style.highlight_gap_at,
        opacity: meter.opacity(style, bar.hover, bar.engaged),
    }
}

/// Draws each bar from its actor's meter, writing its material only while something in it moves. The
/// target's is kept as bright as one under the pointer.
fn draw_health_bars(
    time: Res<Time>,
    style: Res<HealthBarStyle>,
    target: Res<PlayerTarget>,
    actors: Query<(&HealthMeter, &Hovered, Has<Engaged>)>,
    mut materials: ResMut<Assets<HealthBarMaterial>>,
    mut bars: Query<(&mut HealthBar, &MaterialNode<HealthBarMaterial>)>,
) {
    let step = time.delta_secs() / BAR_EASE;
    let ease = |from: f32, on: bool| (from + if on { step } else { -step }).clamp(0.0, 1.0);
    for (mut bar, node) in &mut bars {
        let Ok((meter, hovered, engaged)) = actors.get(bar.actor) else {
            continue;
        };
        bar.hover = ease(bar.hover, hovered.get() || target.0 == Some(bar.actor));
        bar.engaged = ease(bar.engaged, engaged);
        let drawn = bar_material(&style, meter, &bar);
        if materials.get(&node.0) != Some(&drawn) {
            if let Some(mut material) = materials.get_mut(&node.0) {
                *material = drawn;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world in play, with a player at the origin of a realm.
    fn world() -> (World, Entity) {
        let mut world = World::new();
        world.insert_resource(State::new(GameMode::Play));
        world.init_resource::<Time>();
        world.init_resource::<HealthBarStyle>();
        world.init_resource::<NameplateStyle>();
        world.init_resource::<WindUpOrbStyle>();
        world.init_resource::<FoeMarkStyle>();
        world.init_resource::<FoeMarkImages>();
        world.init_resource::<CombatClock>();
        world.init_resource::<Assets<Exemplar>>();
        world.init_resource::<Assets<HealthBarMaterial>>();
        world.init_resource::<Assets<WindUpOrbsMaterial>>();
        let realm = world.spawn_empty().id();
        world.spawn((actor(realm), PlayerActor, GlobalTransform::IDENTITY));
        (world, realm)
    }

    fn actor(realm: Entity) -> Actor {
        Actor {
            exemplar: Handle::default(),
            realm,
        }
    }

    /// The actors with bars, after `show_nameplates` runs.
    fn barred(world: &mut World) -> Vec<Entity> {
        world.run_system_cached(show_nameplates).unwrap();
        world
            .query::<&HealthBar>()
            .iter(world)
            .map(|bar| bar.actor)
            .collect()
    }

    #[test]
    fn the_targets_bar_brightens_and_dims_again_once_it_is_not() {
        let (mut world, realm) = world();
        world.init_resource::<PlayerTarget>();
        let foe = world
            .spawn((
                actor(realm),
                GlobalTransform::IDENTITY,
                HealthMeter::resting(0.5),
            ))
            .id();
        assert_eq!(barred(&mut world), [foe]);
        let mut brightness = |target| {
            world.resource_mut::<PlayerTarget>().0 = target;
            world
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs(1));
            world.run_system_cached(draw_health_bars).unwrap();
            world.query::<&HealthBar>().single(&world).unwrap().hover
        };
        assert_eq!(brightness(None), 0.0);
        assert_eq!(brightness(Some(foe)), 1.0);
        assert_eq!(brightness(None), 0.0);
    }

    #[test]
    fn only_the_wounded_near_the_player_in_the_realm_have_bars() {
        let (mut world, realm) = world();
        let other_realm = world.spawn_empty().id();
        let near = GlobalTransform::from_xyz(TARGET_RANGE - 0.5, 0.0, 0.0);
        let far = GlobalTransform::from_xyz(TARGET_RANGE + 0.5, 0.0, 0.0);
        let mut spawn = |realm, at, level| {
            world
                .spawn((actor(realm), at, HealthMeter::resting(level)))
                .id()
        };
        let wounded = spawn(realm, near, 0.5);
        // Unhurt, dead, out of range, and in another realm.
        spawn(realm, near, 1.0);
        spawn(realm, near, 0.0);
        spawn(realm, far, 0.5);
        spawn(other_realm, near, 0.5);
        let player = world
            .query_filtered::<Entity, With<PlayerActor>>()
            .single(&world)
            .unwrap();
        world.entity_mut(player).insert(HealthMeter::resting(0.5));
        assert_eq!(barred(&mut world), [wounded]);

        // Kept as it is, then gone once healed.
        assert_eq!(barred(&mut world), [wounded]);
        world.entity_mut(wounded).insert(HealthMeter::resting(1.0));
        assert_eq!(barred(&mut world), []);
        assert_eq!(world.query::<&Nameplate>().iter(&world).count(), 0);
    }

    #[test]
    fn an_engaged_foe_has_a_bar_unhurt() {
        let (mut world, realm) = world();
        let mut spawn = || {
            let at = GlobalTransform::IDENTITY;
            world
                .spawn((actor(realm), at, HealthMeter::resting(1.0)))
                .id()
        };
        let engaged = spawn();
        spawn();
        world.entity_mut(engaged).insert(Engaged);
        assert_eq!(barred(&mut world), [engaged]);
    }

    /// The names of the parts of the one nameplate, and the heights of its gauges' boxes.
    fn parts(world: &mut World) -> (Vec<String>, Vec<Val>) {
        world.run_system_cached(show_nameplates).unwrap();
        let plate = world.query::<&Nameplate>().single(world).unwrap();
        let found = [plate.gauges, plate.bar, plate.orbs];
        let named = |part: &Entity| world.get::<Name>(*part).unwrap().to_string();
        let boxes = plate.gauges.iter();
        (
            found.iter().flatten().map(named).collect(),
            boxes
                .map(|gauges| world.get::<Node>(*gauges).unwrap().height)
                .collect(),
        )
    }

    #[test]
    fn a_fighters_gauges_take_the_same_room_whatever_shows() {
        let (mut world, realm) = world();
        let foe = world
            .spawn((
                actor(realm),
                GlobalTransform::IDENTITY,
                HealthMeter::resting(0.5),
                CombatMoves::default(),
            ))
            .id();
        let (with_bar, room) = parts(&mut world);
        assert_eq!(with_bar, ["NameplateGauges", "HealthBar"]);
        let skill = crate::combat_skill::tests::blow(3, 9.0, 1.5);
        world.entity_mut(foe).insert(WindUp { skill, count: 0 });
        let (with_both, room_for_both) = parts(&mut world);
        assert_eq!(with_both, ["NameplateGauges", "HealthBar", "WindUpOrbs"]);
        world.entity_mut(foe).insert(HealthMeter::resting(1.0));
        let (with_orbs, room_for_orbs) = parts(&mut world);
        assert_eq!(with_orbs, ["NameplateGauges", "WindUpOrbs"]);
        assert_eq!((&room, &room), (&room_for_both, &room_for_orbs));
    }

    #[test]
    fn only_an_engaged_foe_left_open_is_marked() {
        let (mut world, realm) = world();
        let mut spawn = || {
            let at = GlobalTransform::IDENTITY;
            let meter = HealthMeter::resting(0.5);
            world.spawn((actor(realm), at, meter, LeftOpen)).id()
        };
        let engaged = spawn();
        // Open, but waiting for a place.
        spawn();
        world.entity_mut(engaged).insert(Engaged);
        let marked = |world: &mut World| {
            world.run_system_cached(show_nameplates).unwrap();
            let mut icons = world.query::<&FoeMarkIcon>();
            icons.iter(world).map(|icon| icon.actor).collect::<Vec<_>>()
        };
        assert_eq!(marked(&mut world), [engaged]);
        world.entity_mut(engaged).remove::<LeftOpen>();
        assert_eq!(marked(&mut world), []);
    }

    #[test]
    fn no_bars_out_of_play() {
        let (mut world, realm) = world();
        world.spawn((
            actor(realm),
            GlobalTransform::IDENTITY,
            HealthMeter::resting(0.5),
        ));
        assert_eq!(barred(&mut world).len(), 1);
        world.insert_resource(State::new(GameMode::Edit));
        assert_eq!(barred(&mut world), []);
    }
}
