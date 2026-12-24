//! Nameplates over actors in play ([combat.md](../../../docs/combat.md), Signals): a health bar
//! over each that is wounded and near the player, and the name of the one under the pointer. Never
//! the player's, whose portrait stands for them.

use bevy::{
    annotations::{Step, ValueRange},
    picking::hover::Hovered,
    platform::collections::HashMap,
    prelude::*,
};
use panoply_core::{GameMode, WorldAnchor, GAME_UI_FONT};
use panoply_exemplar::Exemplar;
use panoply_render::HealthBarMaterial;

use crate::{
    actor_physics::pick_capsule,
    health_meter::{follow_health, tick_health_meters},
    Actor, ActorScale, BlowMark, CollisionSize, HealthBarStyle, HealthMeter, HealthState,
    HoverForecast, LandedBlow, PlayerActor, PlayerTarget, WindUp, TARGET_RANGE,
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
    /// From the name to the bar, or to where the bar would be.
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

/// How long the pointer takes to brighten a bar, or to let it dim, in seconds.
const HOVER_EASE: f32 = 0.15;

/// How far the liquid's surface leans, as a share of its surge.
const SURGE_LEAN: f32 = 0.4;

/// The bar's contour, nearly black.
const INK: Srgba = Srgba::rgb(0.047, 0.035, 0.024);

/// What a blow turns the liquid toward, and what the loss is paled with.
const FLASH_CREAM: Srgba = Srgba::rgb(1.0, 0.941, 0.843);
const LOSS_CREAM: Srgba = Srgba::rgb(1.0, 0.925, 0.804);

/// The UI root over an actor, a [`WorldAnchor`]: a column of whichever of its parts are shown, from
/// the top.
#[derive(Component, Default)]
struct Nameplate {
    mark: Option<(Entity, BlowMark)>,
    name: Option<Entity>,
    bar: Option<Entity>,
    notches: Option<(Entity, Notches)>,
}

/// A foe's count toward its blow, as a row of notches, one a beat. They are filled one ahead of the
/// count, so that a full row is a blow the player's next beat brings, and may still answer.
///
/// TODO(PAN111d): the gems, in place of these.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Notches {
    beats: u32,
    filled: u32,
}

/// The icon a [`BlowMark`] names, loaded once it is spawned.
#[derive(Component)]
struct MarkIcon(String);

/// The disc behind a blow that would land, and its icon.
const MARK_DISC: f32 = 38.0;
const MARK_RED: Srgba = Srgba::rgb(0.72, 0.09, 0.06);
const MARK_LANDS_ICON: f32 = 28.0;
/// The icon of a skill that answers a blow, with no disc, dimmed.
const MARK_ANSWERED_ICON: f32 = 22.0;
const MARK_ANSWERED_OPACITY: f32 = 0.7;
const MARK_GAP: f32 = 4.0;

/// How long the filled row of a blow that has landed stays, in seconds.
const LANDED_ROW_SECS: f32 = 0.3;

const NOTCH_SIZE: Vec2 = Vec2::new(9.0, 6.0);
const NOTCH_GAP: f32 = 3.0;
const NOTCH_FILLED: Srgba = Srgba::rgb(1.0, 0.82, 0.3);
const NOTCH_EMPTY: Srgba = Srgba::new(0.1, 0.08, 0.06, 0.7);

impl Notches {
    /// The row to show at `now`: the blow that has just landed, filled, then the one committed to.
    fn of(wind_up: Option<&WindUp>, landed: Option<&LandedBlow>, now: f32) -> Option<Self> {
        if let Some(landed) = landed.filter(|landed| now - landed.at < LANDED_ROW_SECS) {
            return Some(Self {
                beats: landed.beats,
                filled: landed.beats,
            });
        }
        wind_up.map(|wind_up| {
            let beats = wind_up.skill.beats_to_count();
            Self {
                beats,
                filled: (wind_up.count + 1).min(beats),
            }
        })
    }
}

/// A nameplate's bar, which shows `actor`'s [`HealthMeter`].
#[derive(Component)]
struct HealthBar {
    actor: Entity,
    /// How far the pointer, or being the target, has brightened the bar, from 0 to 1.
    hover: f32,
}

pub(crate) struct NameplatePlugin;

impl Plugin for NameplatePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<HealthMeter>()
            .register_type::<HealthBarStyle>()
            .register_type::<NameplateStyle>()
            .init_resource::<HealthBarStyle>()
            .init_resource::<NameplateStyle>()
            .add_systems(
                Update,
                (
                    follow_health,
                    tick_health_meters,
                    show_nameplates,
                    load_mark_icons,
                    draw_health_bars,
                )
                    .chain(),
            );
    }
}

/// What an actor's nameplate shows.
struct Shown {
    /// What the skill hovered on the bar would make of its blow.
    mark: Option<BlowMark>,
    name: Option<String>,
    bar: bool,
    notches: Option<Notches>,
    /// The actor's, in meters.
    height: f32,
}

/// Keeps a nameplate over each actor that needs one in play, with the parts it needs. A change of
/// style makes them all again.
fn show_nameplates(
    mut commands: Commands,
    mode: Option<Res<State<GameMode>>>,
    bar_style: Res<HealthBarStyle>,
    style: Res<NameplateStyle>,
    exemplars: Res<Assets<Exemplar>>,
    mut materials: ResMut<Assets<HealthBarMaterial>>,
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
        ),
        Without<PlayerActor>,
    >,
    time: Res<Time>,
    forecast: Res<HoverForecast>,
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
        .filter_map(|(entity, actor, at, hovered, meter, size, scale, blows)| {
            let name = hovered
                .get()
                .then(|| Exemplar::display_name_of(&exemplars, &actor.exemplar))
                .flatten();
            let bar = meter.is_some_and(|meter| meter.shows(&bar_style)) && near_player(actor, at);
            let capsule = pick_capsule(size, scale);
            let height = 2.0 * (capsule.half_height() + capsule.radius);
            let (health, wind_up, landed) = blows;
            let notches = Notches::of(wind_up, landed, time.elapsed_secs())
                .filter(|_| !health.is_some_and(HealthState::dead));
            let mark = forecast
                .0
                .iter()
                .find(|(foe, _)| *foe == entity)
                .map(|(_, mark)| mark.clone());
            let any = mark.is_some() || name.is_some() || bar || notches.is_some();
            let shown = Shown {
                mark,
                name,
                bar,
                notches,
                height,
            };
            any.then_some((entity, shown))
        })
        .collect();

    let restyled = bar_style.is_changed() || style.is_changed();
    for (entity, anchor, mut plate) in &mut plates {
        if restyled || !wanted.contains_key(&anchor.target) {
            commands.entity(entity).try_despawn();
            continue;
        }
        let Some(shown) = wanted.remove(&anchor.target) else {
            continue;
        };
        if plate.mark.as_ref().map(|(_, mark)| mark) != shown.mark.as_ref() {
            if let Some((mark, _)) = plate.mark.take() {
                commands.entity(mark).try_despawn();
            }
            plate.mark = shown.mark.map(|mark| {
                let disc = spawn_mark(&mut commands, &mark);
                commands.entity(entity).insert_children(0, &[disc]);
                (disc, mark)
            });
        }
        if plate.name.is_some() != shown.name.is_some() {
            plate.name = match (plate.name, shown.name) {
                (None, Some(name)) => {
                    let name = spawn_name(&mut commands, name, &style);
                    let index = usize::from(plate.mark.is_some());
                    commands.entity(entity).insert_children(index, &[name]);
                    Some(name)
                }
                (name, _) => {
                    name.inspect(|name| commands.entity(*name).try_despawn());
                    None
                }
            };
        }
        if plate.bar.is_some() != shown.bar {
            plate.bar = match plate.bar {
                None => {
                    let bar = spawn_bar(&mut commands, &mut materials, anchor.target, &bar_style);
                    // Under the name, over the notches.
                    let index =
                        usize::from(plate.mark.is_some()) + usize::from(plate.name.is_some());
                    commands.entity(entity).insert_children(index, &[bar]);
                    Some(bar)
                }
                Some(bar) => {
                    commands.entity(bar).try_despawn();
                    None
                }
            };
        }
        if plate.notches.map(|(_, notches)| notches) != shown.notches {
            if let Some((row, _)) = plate.notches {
                commands.entity(row).try_despawn();
            }
            plate.notches = shown.notches.map(|notches| {
                let row = spawn_notches(&mut commands, notches);
                commands.entity(entity).add_child(row);
                (row, notches)
            });
        }
    }

    for (actor, shown) in wanted {
        let mark = shown
            .mark
            .map(|mark| (spawn_mark(&mut commands, &mark), mark));
        let name = shown
            .name
            .map(|name| spawn_name(&mut commands, name, &style));
        let bar = shown
            .bar
            .then(|| spawn_bar(&mut commands, &mut materials, actor, &bar_style));
        let notches = shown
            .notches
            .map(|notches| (spawn_notches(&mut commands, notches), notches));
        let row = notches.map(|(row, _)| row);
        let disc = mark.as_ref().map(|(disc, _)| *disc);
        let parts: Vec<Entity> = disc.into_iter().chain(name).chain(bar).chain(row).collect();
        commands
            .spawn((
                Name::new("Nameplate"),
                Nameplate {
                    mark,
                    name,
                    bar,
                    notches,
                },
                WorldAnchor::over(actor, shown.height),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::bottom(px(bar_style.lift)),
                    ..default()
                },
                GlobalZIndex(NAMEPLATE_Z),
            ))
            .add_children(&parts);
    }
}

/// The mark of a foe who would strike: his blow's icon on a red disc if it would land whole, or,
/// smaller and with no disc, the icon of the skill that answers it.
fn spawn_mark(commands: &mut Commands, mark: &BlowMark) -> Entity {
    let (name, disc, icon, color, opacity) = if mark.lands {
        (
            "MarkLands",
            MARK_DISC,
            MARK_LANDS_ICON,
            MARK_RED.into(),
            1.0,
        )
    } else {
        (
            "MarkAnswered",
            MARK_ANSWERED_ICON,
            MARK_ANSWERED_ICON,
            Color::NONE,
            MARK_ANSWERED_OPACITY,
        )
    };
    commands
        .spawn((
            Name::new(name),
            Node {
                width: px(disc),
                height: px(disc),
                margin: UiRect::bottom(px(MARK_GAP)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(color),
            Pickable::IGNORE,
        ))
        .with_children(|disc| {
            disc.spawn((
                MarkIcon(mark.icon.clone()),
                ImageNode {
                    color: Color::WHITE.with_alpha(opacity),
                    ..default()
                },
                Node {
                    max_width: px(icon),
                    max_height: px(icon),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        })
        .id()
}

fn load_mark_icons(
    server: Res<AssetServer>,
    mut icons: Query<(&MarkIcon, &mut ImageNode), Added<MarkIcon>>,
) {
    for (icon, mut image) in &mut icons {
        image.image = server.load(icon.0.clone());
    }
}

fn spawn_notches(commands: &mut Commands, notches: Notches) -> Entity {
    commands
        .spawn((
            Name::new("Notches"),
            Node {
                column_gap: px(NOTCH_GAP),
                margin: UiRect::top(px(NOTCH_GAP)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for beat in 0..notches.beats {
                let (name, color) = if beat < notches.filled {
                    ("NotchFilled", NOTCH_FILLED)
                } else {
                    ("NotchEmpty", NOTCH_EMPTY)
                };
                row.spawn((
                    Name::new(name),
                    Node {
                        width: px(NOTCH_SIZE.x),
                        height: px(NOTCH_SIZE.y),
                        border: UiRect::all(px(1.0)),
                        ..default()
                    },
                    BackgroundColor(color.into()),
                    BorderColor::all(INK),
                    Pickable::IGNORE,
                ));
            }
        })
        .id()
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
    actor: Entity,
    style: &HealthBarStyle,
) -> Entity {
    let bounds = BarBounds::new(style);
    let size = bounds.size(style);
    // Drawn from the meter by `draw_health_bars` in the same frame.
    let material = materials.add(bar_material(style, &HealthMeter::resting(1.0), 0.0));
    commands
        .spawn((
            Name::new("HealthBar"),
            HealthBar { actor, hover: 0.0 },
            MaterialNode(material),
            Node {
                width: px(size.x),
                height: px(size.y),
                flex_shrink: 0.0,
                margin: UiRect::all(px(-bounds.margin)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

/// The bar as `meter` has it, brightened by the pointer as far as `hover`.
fn bar_material(style: &HealthBarStyle, meter: &HealthMeter, hover: f32) -> HealthBarMaterial {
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
        opacity: meter.opacity(style, hover),
    }
}

/// Draws each bar from its actor's meter, writing its material only while something in it moves. The
/// target's is kept as bright as one under the pointer.
fn draw_health_bars(
    time: Res<Time>,
    style: Res<HealthBarStyle>,
    target: Res<PlayerTarget>,
    actors: Query<(&HealthMeter, &Hovered)>,
    mut materials: ResMut<Assets<HealthBarMaterial>>,
    mut bars: Query<(&mut HealthBar, &MaterialNode<HealthBarMaterial>)>,
) {
    let step = time.delta_secs() / HOVER_EASE;
    for (mut bar, node) in &mut bars {
        let Ok((meter, hovered)) = actors.get(bar.actor) else {
            continue;
        };
        let hover = if hovered.get() || target.0 == Some(bar.actor) {
            (bar.hover + step).min(1.0)
        } else {
            (bar.hover - step).max(0.0)
        };
        if bar.hover != hover {
            bar.hover = hover;
        }
        let drawn = bar_material(&style, meter, hover);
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
        world.init_resource::<HoverForecast>();
        world.init_resource::<Assets<Exemplar>>();
        world.init_resource::<Assets<HealthBarMaterial>>();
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
    fn a_landed_blows_row_stays_filled_a_moment() {
        let wind_up = WindUp {
            skill: crate::combat_skill::tests::blow(5, 9.0, 1.5),
            count: 1,
        };
        let landed = LandedBlow { beats: 2, at: 10.0 };
        let row = |beats, filled| Some(Notches { beats, filled });
        assert_eq!(Notches::of(Some(&wind_up), Some(&landed), 10.1), row(2, 2));
        assert_eq!(Notches::of(Some(&wind_up), Some(&landed), 11.0), row(5, 2));
        assert_eq!(Notches::of(None, Some(&landed), 11.0), None);
    }

    #[test]
    fn a_row_is_full_when_the_next_beat_strikes() {
        // The last count is that of a blow held, with the player out of reach.
        for (count, filled) in [(0, 1), (1, 2), (2, 3), (3, 3)] {
            let wind_up = WindUp {
                skill: crate::combat_skill::tests::blow(3, 9.0, 1.5),
                count,
            };
            let shown = Notches::of(Some(&wind_up), None, 0.0);
            assert_eq!(shown, Some(Notches { beats: 3, filled }));
            assert_eq!(filled == 3, wind_up.beats_left() == 1);
        }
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
