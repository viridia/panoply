//! The combat action bar ([combat.md](../../../docs/combat.md), The action bar), in the bottom
//! stack's top slot: a row of slots between two end caps, shown while the target can be fought, in
//! combat, or while the player peeks at it, but not in a conversation, which takes its place, nor
//! once the player is dead.
//! Showing, it slides
//! up from below the view, and hiding, down, its ends lagging behind its middle; a hovered slot
//! lifts, and a used one pulses. Its slots are the basic group's skills and, past a dingbat, the
//! prepared group's. A slot with no skill takes no room; given one while the bar shows, the others
//! part, and it slides in.

use std::f32::consts::{PI, TAU};

use bevy::{
    annotations::{Step, ValueRange},
    picking::{events::PointerClick, hover::Hovered, pointer::PointerButton},
    prelude::*,
};
use bevy_action_map::prelude::*;
use panoply_core::{GameMode, GameScreen, StackSlot, GAME_UI_FONT, SMALL_TEXT_FONT};
use panoply_exemplar::{interactions_of, OwnedAspects, ScriptedInteraction};
use panoply_saga::SagaHost;

use crate::{
    combat_clock::player_can_use,
    combat_rules::GROUP_SLOTS,
    player_skills::{
        aim_skill, fight_occasion, log_attack_refused, press_slot, reach_to_walk_into, skill_at,
        skill_refusal, EngagedFoe, StrikeApproach,
    },
    skill_forecast::forecast_hovered_skill,
    ActiveCombatRules, CombatClock, CombatMode, CombatSkill, Engaged, HealthState, PlayerActor,
    PlayerSkills, PlayerTarget, QueuedSkill, SkillBook, Wielding, ATTACK_INTERACTION,
};

/// How many slots the bar has room for: the basic group's and the prepared group's.
const BAR_SLOTS: usize = 2 * GROUP_SLOTS;

/// The weight of a key's name, a little over regular, to hold up at its size.
const KEY_WEIGHT: FontWeight = FontWeight(500);

/// Whether the player is peeking at the bar out of combat, to see what it holds: from
/// [`PeekActionBar`] until it is pressed again, or the target changes, or combat starts or ends.
#[derive(Resource, Reflect, Debug, Default, Clone, Copy, PartialEq)]
#[reflect(Resource)]
pub struct BarPeek(pub bool);

/// Shows the bar, or stops showing it, out of combat.
#[derive(InputAction)]
#[action(path = "combat.peek", output = bool, intent = Button)]
pub struct PeekActionBar;

/// Uses the bar's first slot.
#[derive(InputAction)]
#[action(path = "combat.slot1", output = bool, intent = Button)]
pub struct UseBarSlot1;

/// Uses the bar's second slot.
#[derive(InputAction)]
#[action(path = "combat.slot2", output = bool, intent = Button)]
pub struct UseBarSlot2;

/// Uses the bar's third slot.
#[derive(InputAction)]
#[action(path = "combat.slot3", output = bool, intent = Button)]
pub struct UseBarSlot3;

/// Uses the bar's fourth slot.
#[derive(InputAction)]
#[action(path = "combat.slot4", output = bool, intent = Button)]
pub struct UseBarSlot4;

/// Uses the bar's fifth slot.
#[derive(InputAction)]
#[action(path = "combat.slot5", output = bool, intent = Button)]
pub struct UseBarSlot5;

/// Uses the bar's sixth slot.
#[derive(InputAction)]
#[action(path = "combat.slot6", output = bool, intent = Button)]
pub struct UseBarSlot6;

/// The bar's keys, in play with no screen open.
#[derive(InputContext)]
#[context(path = "combat", tick = Render)]
pub struct CombatControl;

/// A slot's fill, slanting from its top, a little right of the middle, to its foot, a little left.
#[derive(Reflect, Debug, Clone, Copy, PartialEq)]
pub struct SlotGradient {
    pub top: Color,
    /// Halfway. Without one, `top` runs straight to `foot`.
    pub middle: Option<Color>,
    pub foot: Color,
}

/// How the bar looks and moves, tuned live in the inspector. Lengths are logical pixels.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct ActionBarStyle {
    /// A slot's side.
    #[reflect(@Step(1.0))]
    pub slot_size: f32,
    #[reflect(@Step(1.0))]
    pub slot_gap: f32,
    /// The gold rim's width.
    #[reflect(@Step(0.5))]
    pub rim: f32,
    #[reflect(@Step(0.5))]
    pub corner_radius: f32,
    /// The box an icon is fitted into, keeping its proportions.
    #[reflect(@Step(1.0))]
    pub icon_size: f32,
    #[reflect(@Step(0.5))]
    pub key_size: f32,
    /// The side of the box its key's name is in.
    #[reflect(@Step(0.5))]
    pub key_box_size: f32,
    pub key_box: Color,
    /// How far a hovered slot rises.
    #[reflect(@Step(0.5))]
    pub lift: f32,
    #[reflect(@Step(0.5))]
    pub cap_width: f32,
    /// An end cap's height, as a share of a slot's.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub cap_height: f32,
    /// The side of the dingbat between two groups, a diamond.
    #[reflect(@Step(0.5))]
    pub dingbat_size: f32,
    /// How long the slots take to part for a new one, or to close up, in seconds.
    #[reflect(@Step(0.01))]
    pub part_secs: f32,
    /// How far below its place the bar waits while hidden.
    #[reflect(@Step(5.0))]
    pub drop: f32,
    /// How long one slot takes to slide in or out, in seconds.
    #[reflect(@Step(0.01))]
    pub slide_secs: f32,
    /// How long the ends wait behind the middle, in seconds.
    #[reflect(@Step(0.01))]
    pub lag_secs: f32,
    /// How long a slot takes to rise or settle, in seconds.
    #[reflect(@Step(0.01))]
    pub hover_secs: f32,
    /// How long a used slot's pulse lasts, in seconds.
    #[reflect(@Step(0.01))]
    pub pulse_secs: f32,
    /// How much a pulse swells the slot at its height, as a share of its size.
    #[reflect(@Step(0.01))]
    pub pulse_swell: f32,
    /// The pulse's glow around the slot, at its height.
    #[reflect(@Step(1.0))]
    pub pulse_glow: f32,
    pub gold: Color,
    /// The fills, by group, of skills that strike a foe and of those that do not.
    pub basic_attack: SlotGradient,
    pub basic_defend: SlotGradient,
    pub prepared_attack: SlotGradient,
    pub prepared_defend: SlotGradient,
    /// The rim of a slot queued to follow the action under way.
    pub queued_rim: Color,
    /// The glow around it, as a share of a pulse's.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub queued_glow: f32,
    /// How much a slot darkens while an action plays out that takes no press yet.
    #[reflect(@Step(0.05), @ValueRange(0.0..=1.0))]
    pub waiting_dim: f32,
    /// A slot with no occasion: its fill, its rim, and what its icon is multiplied by.
    pub grayed: SlotGradient,
    pub grayed_rim: Color,
    pub grayed_icon: Color,
    /// What covers the beats a slot has yet to recover.
    pub sweep: Color,
    /// How long it takes to uncover a beat's wedge, in seconds.
    #[reflect(@Step(0.01))]
    pub sweep_secs: f32,
    /// The size of the digit that counts them.
    #[reflect(@Step(0.5))]
    pub digit_size: f32,
}

impl Default for ActionBarStyle {
    /// The fills are those drawn in `artwork/icons/skills.svg`, Backdrops.
    fn default() -> Self {
        let two = |top: [u8; 3], foot: [u8; 3]| SlotGradient {
            top: Color::srgb_u8(top[0], top[1], top[2]),
            middle: None,
            foot: Color::srgb_u8(foot[0], foot[1], foot[2]),
        };
        let three = |top, middle: [u8; 3], foot| SlotGradient {
            middle: Some(Color::srgb_u8(middle[0], middle[1], middle[2])),
            ..two(top, foot)
        };
        Self {
            slot_size: 60.0,
            slot_gap: 6.0,
            rim: 3.0,
            corner_radius: 10.0,
            icon_size: 44.0,
            key_size: 13.0,
            key_box_size: 15.0,
            key_box: Color::srgba_u8(0x30, 0x30, 0x30, 0x90),
            lift: 6.0,
            cap_width: 10.0,
            cap_height: 0.7,
            dingbat_size: 9.0,
            part_secs: 0.25,
            drop: 120.0,
            slide_secs: 0.35,
            lag_secs: 0.12,
            hover_secs: 0.1,
            pulse_secs: 0.35,
            pulse_swell: 0.12,
            pulse_glow: 14.0,
            gold: Color::srgb_u8(0xd8, 0xb0, 0x4c),
            basic_attack: two([0xb1, 0x78, 0x43], [0x8b, 0x4d, 0x3d]),
            basic_defend: two([0x79, 0x81, 0xc3], [0x4f, 0x68, 0x74]),
            prepared_attack: three([0xc1, 0x74, 0x05], [0xd8, 0x8d, 0x11], [0xb4, 0x09, 0x09]),
            prepared_defend: three([0x44, 0x39, 0xc3], [0x58, 0x6a, 0xad], [0x27, 0x58, 0x74]),
            queued_rim: Color::srgb_u8(0xff, 0xf6, 0xd8),
            queued_glow: 0.6,
            waiting_dim: 0.35,
            grayed: two([0x5a, 0x56, 0x52], [0x24, 0x22, 0x20]),
            grayed_rim: Color::srgb_u8(0x80, 0x74, 0x5c),
            grayed_icon: Color::srgb(0.45, 0.45, 0.45),
            sweep: Color::srgba(0.0, 0.0, 0.0, 0.7),
            sweep_secs: 0.4,
            digit_size: 30.0,
        }
    }
}

impl ActionBarStyle {
    /// The fill of the slot at `index` holding `skill`, by what the skill does as well as its group.
    fn fill_of(&self, index: usize, skill: &CombatSkill) -> SlotGradient {
        match (index < GROUP_SLOTS, skill.foe_reach().is_some()) {
            (true, true) => self.basic_attack,
            (true, false) => self.basic_defend,
            (false, true) => self.prepared_attack,
            (false, false) => self.prepared_defend,
        }
    }
}

/// Whether a slot's skill can be used now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
#[reflect(Default)]
pub enum SlotState {
    /// It can, or can be queued to follow the action under way.
    Ready,
    /// It could, but for the action under way, which takes no press yet.
    Waiting,
    /// It is the action under way.
    InUse,
    /// It was used too few beats ago.
    Recovering,
    /// It has nothing to act on, or its trigger is closed.
    #[default]
    NoOccasion,
}

impl SlotState {
    /// `recovers` if its skill will have by when the player is next free to act.
    fn of(usable: bool, recovers: bool, in_use: bool, clock: &CombatClock) -> Self {
        if in_use && clock.acting() {
            Self::InUse
        } else if !recovers {
            Self::Recovering
        } else if !usable {
            Self::NoOccasion
        } else if clock.acting() && !clock.takes_press() {
            Self::Waiting
        } else {
            Self::Ready
        }
    }
}

/// Asks for a slot's skill, from a click on it.
#[derive(Message, Clone, Copy)]
struct SlotClicked(usize);

/// The bar's root, in the stack's action bar slot.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component)]
pub struct ActionBar {
    /// Whether it is showing, or coming to.
    shown: bool,
    /// Seconds since `shown` last changed.
    held: f32,
}

/// A part of the bar that slides: a slot, a dingbat or an end cap.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component)]
struct BarPiece {
    /// Its width with all of its room.
    width: f32,
    /// It belongs on the bar now: a slot with a skill, or what goes with one.
    present: bool,
    /// How far the others have parted for it, from 0 to 1.
    room: f32,
    /// From 0, below the view, to 1, in place.
    progress: f32,
}

impl BarPiece {
    fn new(width: f32, present: bool) -> Self {
        Self {
            width,
            present,
            room: if present { 1.0 } else { 0.0 },
            progress: 0.0,
        }
    }
}

/// The mark between the basic group and the prepared, there while any slot past it is.
#[derive(Component)]
struct BarDingbat;

/// A slot: the pointer's target, which stays put while its face lifts, so that a lifted face does
/// not slide out from under the pointer.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct BarSlot {
    /// Its place on the bar, from 0.
    pub index: usize,
    pub state: SlotState,
    /// Whom its skill would strike, usable or not.
    pub strikes: Option<Entity>,
    /// He is out of its reach, so using it walks the player to him first.
    pub walks: bool,
    /// Its skill follows the action under way, or the walk to its foe.
    pub queued: bool,
    /// The beats until its skill has recovered, and all that it takes to.
    pub recovery: (u32, u32),
    /// How far it has risen, from 0 to 1.
    hover: f32,
    /// What is left of its pulse since it was last used, from 1 down to 0.
    pulse: f32,
    covered: SweepCover,
    face: Entity,
    icon: Entity,
    key: Entity,
    sweep: Entity,
    digit: Entity,
}

/// What darkens a slot until its skill has recovered.
#[derive(Component)]
struct BarSweep;

/// How much of a slot its sweep covers, from 0 to 1. It covers a slot at once, and uncovers it
/// evenly, to where the recovery puts it.
#[derive(Reflect, Debug, Default, Clone, Copy, PartialEq)]
struct SweepCover {
    shown: f32,
    toward: f32,
    /// What is left of the move, from 1 down to 0.
    left: f32,
}

impl SweepCover {
    /// Once it has moved toward `target` for `step` more of a whole move.
    fn moved(self, target: f32, step: f32) -> Self {
        if target >= self.shown {
            return Self {
                shown: target,
                toward: target,
                left: 0.0,
            };
        }
        let before = match self.toward == target {
            true => self.left,
            false => 1.0,
        };
        let left = (before - step).max(0.0);
        let shown = match left > 0.0 {
            true => target + (self.shown - target) * left / before,
            false => target,
        };
        Self {
            shown,
            toward: target,
            left,
        }
    }
}

pub(crate) struct ActionBarPlugin;

impl Plugin for ActionBarPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<BarPeek>()
            .register_type::<ActionBarStyle>()
            .register_type::<ActionBar>()
            .register_type::<BarPiece>()
            .register_type::<BarSlot>()
            .init_resource::<BarPeek>()
            .init_resource::<ActionBarStyle>()
            .init_resource::<BarKeyLabels>()
            .add_message::<SlotClicked>()
            .add_context::<CombatControl>(|context| {
                context.active_in_state(GameScreen::None);
                context.bind::<PeekActionBar>(KeyCode::KeyX).press();
                context.bind::<UseBarSlot1>(KeyCode::Digit1).press();
                context.bind::<UseBarSlot2>(KeyCode::Digit2).press();
                context.bind::<UseBarSlot3>(KeyCode::Digit3).press();
                context.bind::<UseBarSlot4>(KeyCode::Digit4).press();
                context.bind::<UseBarSlot5>(KeyCode::Digit5).press();
                context.bind::<UseBarSlot6>(KeyCode::Digit6).press();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("CombatControl"), CombatControl));
            })
            .add_systems(
                Update,
                (
                    keep_action_bar,
                    label_bar_keys.run_if(resource_changed::<PromptGeneration>),
                    peek_at_bar.run_if(in_state(GameMode::Play)),
                    use_bar_slots,
                    forecast_hovered_skill,
                    fill_bar_slots,
                    slide_action_bar,
                    draw_bar_slots,
                )
                    .chain(),
            )
            .add_systems(OnExit(GameMode::Play), stop_peeking);
    }
}

/// Starts or stops the peek on its key, and ends it when the target changes, combat starts or ends,
/// each of which decides for itself whether the bar shows, or a conversation starts, which takes
/// the bar's place.
fn peek_at_bar(
    input: ContextActions<CombatControl>,
    target: Res<PlayerTarget>,
    combat: Res<CombatMode>,
    screen: Option<Res<State<GameScreen>>>,
    mut peek: ResMut<BarPeek>,
) {
    let talking = screen.is_some_and(|screen| *screen.get() == GameScreen::Conversation);
    if target.is_changed() || combat.is_changed() || talking {
        peek.set_if_neq(BarPeek(false));
    }
    if input.fired::<PeekActionBar>() {
        peek.0 = !peek.0;
    }
}

fn stop_peeking(mut peek: ResMut<BarPeek>) {
    peek.set_if_neq(BarPeek(false));
}

/// Spawns the bar, and again whenever its style changes.
fn keep_action_bar(
    mut commands: Commands,
    style: Res<ActionBarStyle>,
    bars: Query<Entity, With<ActionBar>>,
) {
    if !bars.is_empty() && !style.is_changed() {
        return;
    }
    for bar in &bars {
        commands.entity(bar).despawn();
    }
    spawn_action_bar(&mut commands, &style);
}

fn spawn_action_bar(commands: &mut Commands, style: &ActionBarStyle) {
    let cap = || {
        (
            Name::new("BarCap"),
            BarPiece::new(style.cap_width, true),
            Node {
                width: px(style.cap_width),
                height: px(style.slot_size * style.cap_height),
                border_radius: BorderRadius::all(px(style.cap_width * 0.5)),
                ..default()
            },
            BackgroundColor(style.gold),
            UiTransform::from_translation(Val2::px(0.0, style.drop)),
            Pickable::IGNORE,
        )
    };
    let root = commands
        .spawn((
            Name::new("ActionBar"),
            ActionBar::default(),
            StackSlot::ActionBar,
            Visibility::Hidden,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(style.slot_gap),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let first_cap = commands.spawn(cap()).id();
    commands.entity(root).add_child(first_cap);
    for index in 0..BAR_SLOTS {
        if index == GROUP_SLOTS {
            let dingbat = spawn_dingbat(commands, style);
            commands.entity(root).add_child(dingbat);
        }
        let slot = spawn_slot(commands, style, index);
        commands.entity(root).add_child(slot);
    }
    let last_cap = commands.spawn(cap()).id();
    commands.entity(root).add_child(last_cap);
}

/// The dingbat: a small gold diamond, a square on its corner.
fn spawn_dingbat(commands: &mut Commands, style: &ActionBarStyle) -> Entity {
    commands
        .spawn((
            Name::new("BarDingbat"),
            BarDingbat,
            BarPiece::new(style.dingbat_size, false),
            Node {
                height: px(style.dingbat_size),
                display: Display::None,
                ..default()
            },
            BackgroundColor(style.gold),
            UiTransform {
                translation: Val2::px(0.0, style.drop),
                rotation: Rot2::degrees(45.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

/// A slot: a clear node the pointer hits, holding the face that lifts: a gold-rimmed square
/// filled with its skill's gradient, the skill's icon, and its key's name, boxed, in the top right
/// corner, clear of the tips of blades. Over the icon, what is left of its recovery: a sweep, and a
/// digit in the middle of it. It takes no room until it has a skill.
fn spawn_slot(commands: &mut Commands, style: &ActionBarStyle, index: usize) -> Entity {
    let digit = commands
        .spawn((
            Name::new("BarSlotDigit"),
            Text::default(),
            TextFont {
                font: FontSource::Family(GAME_UI_FONT.into()),
                font_size: FontSize::Px(style.digit_size),
                ..default()
            },
            TextColor(Color::WHITE),
            TextShadow {
                offset: Vec2::splat(1.0),
                color: Color::srgba(0.0, 0.0, 0.0, 0.9),
            },
            Pickable::IGNORE,
        ))
        .id();
    let sweep = commands
        .spawn((
            Name::new("BarSlotSweep"),
            BarSweep,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                border_radius: BorderRadius::all(px((style.corner_radius - style.rim).max(0.0))),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundGradient::default(),
            Pickable::IGNORE,
        ))
        .add_child(digit)
        .id();
    let icon = commands
        .spawn((
            Name::new("BarSlotIcon"),
            ImageNode::default(),
            Node {
                max_width: px(style.icon_size),
                max_height: px(style.icon_size),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let key = commands
        .spawn((
            Name::new("BarSlotKey"),
            Text::default(),
            TextFont {
                font: FontSource::Family(SMALL_TEXT_FONT.into()),
                font_size: FontSize::Px(style.key_size),
                weight: KEY_WEIGHT,
                ..default()
            },
            TextColor(Color::WHITE),
            Pickable::IGNORE,
        ))
        .id();
    let key_box = commands
        .spawn((
            Name::new("BarSlotKeyBox"),
            Node {
                position_type: PositionType::Absolute,
                right: px(1.0),
                top: px(1.0),
                // Wider for a key with a longer name.
                min_width: px(style.key_box_size),
                height: px(style.key_box_size),
                border_radius: BorderRadius::all(px(style.key_box_size * 0.2)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(style.key_box),
            Pickable::IGNORE,
        ))
        .add_child(key)
        .id();
    let face = commands
        .spawn((
            Name::new("BarSlotFace"),
            Node {
                width: percent(100),
                height: percent(100),
                border: UiRect::all(px(style.rim)),
                border_radius: BorderRadius::all(px(style.corner_radius)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BorderColor::all(style.gold),
            fill(style.grayed),
            BoxShadow::default(),
            UiTransform::default(),
            Pickable::IGNORE,
        ))
        .add_children(&[icon, sweep, key_box])
        .id();
    commands
        .spawn((
            Name::new(format!("BarSlot{}", index + 1)),
            BarSlot {
                index,
                state: SlotState::default(),
                strikes: None,
                walks: false,
                queued: false,
                recovery: (0, 0),
                hover: 0.0,
                pulse: 0.0,
                covered: SweepCover::default(),
                face,
                icon,
                key,
                sweep,
                digit,
            },
            BarPiece::new(style.slot_size, false),
            Hovered::default(),
            Node {
                height: px(style.slot_size),
                display: Display::None,
                ..default()
            },
            UiTransform::from_translation(Val2::px(0.0, style.drop)),
        ))
        .add_child(face)
        .observe(slot_clicked)
        .id()
}

/// How far the fills slant off straight down, in radians: as drawn, a third of a slot across from
/// top to foot.
const FILL_SLANT: f32 = 0.322;

/// How far along the gradient the first color ends and the last begins, in percent. The line Bevy
/// draws one along reaches past the slot's corners, where the drawing's stops at its edges.
const FILL_ENDS: [f32; 2] = [8.3, 91.7];

/// A slot's fill.
fn fill(colors: SlotGradient) -> BackgroundGradient {
    let [start, end] = FILL_ENDS;
    let mut stops = vec![ColorStop::percent(colors.top, start)];
    stops.extend(colors.middle.map(|middle| ColorStop::percent(middle, 50.0)));
    stops.push(ColorStop::percent(colors.foot, end));
    // Clockwise from straight up, so a little past straight down leans left.
    BackgroundGradient(vec![LinearGradient::new(PI + FILL_SLANT, stops).into()])
}

/// The share of a slot to cover with `left` of its `whole` beats to recover.
fn share_covered((left, whole): (u32, u32)) -> f32 {
    left as f32 / whole.max(left).max(1) as f32
}

/// What covers the `covered` share of a slot: `dark` but for a wedge uncovered, clockwise from the
/// top.
fn sweep_over(covered: f32, dark: Color) -> BackgroundGradient {
    if covered <= 0.0 {
        return BackgroundGradient::default();
    }
    let edge = TAU * (1.0 - covered);
    let clear = dark.with_alpha(0.0);
    BackgroundGradient(vec![ConicGradient::new(
        UiPosition::CENTER,
        vec![
            AngularColorStop::new(clear, 0.0),
            AngularColorStop::new(clear, edge),
            AngularColorStop::new(dark, edge),
            AngularColorStop::new(dark, TAU),
        ],
    )
    .into()])
}

fn slot_clicked(
    mut click: On<PointerClick>,
    slots: Query<&BarSlot>,
    mut clicked: MessageWriter<SlotClicked>,
) {
    click.propagate(false);
    if click.button != PointerButton::Primary {
        return;
    }
    if let Ok(slot) = slots.get(click.entity) {
        clicked.write(SlotClicked(slot.index));
    }
}

/// Marks what each slot's skill can do now, on the target if that offers its attack or else on whom
/// the skill turns to, and presses the slots asked for by their keys or by clicks.
fn use_bar_slots(
    input: ContextActions<CombatControl>,
    mut clicks: MessageReader<SlotClicked>,
    target: Res<PlayerTarget>,
    clock: Res<CombatClock>,
    skills: Res<PlayerSkills>,
    (rules, book): (Res<ActiveCombatRules>, Res<SkillBook>),
    player: Query<(Entity, Option<&Wielding>, Option<&StrikeApproach>), With<PlayerActor>>,
    engaged: Query<EngagedFoe<'static>, With<Engaged>>,
    actors: Query<&OwnedAspects>,
    slots: Query<(Entity, &BarSlot)>,
    host: Res<SagaHost>,
    // Read for the attack's `when`, so slots are written through commands.
    ecs: &World,
    mut commands: Commands,
) {
    let foe = target.0.filter(|&entity| {
        actors.get(entity).is_ok_and(|aspects| {
            interactions_of(aspects).any(|interaction| {
                interaction.name() == ATTACK_INTERACTION
                    && interaction.enabled(ecs, host.get(), entity)
            })
        })
    });
    let occasion = fight_occasion(engaged.iter(), &clock);
    for (entity, slot) in &slots {
        let found = player.single().ok().and_then(|(player, wielding, _)| {
            let (named, skill) = skill_at(&rules, &book, wielding, slot.index)?;
            Some((player, named, skill))
        });
        let strikes =
            found.and_then(|(player, _, skill)| aim_skill(ecs, player, skill, foe, &occasion));
        let (usable, walks) = found.map_or((false, false), |(player, _, skill)| {
            let refusal = skill_refusal(ecs, player, skill, strikes, &occasion);
            let walks = reach_to_walk_into(skill, refusal.as_ref()).is_some();
            (refusal.is_none() || walks, walks)
        });
        let recovers = found.is_none_or(|(_, named, _)| skills.recovers(named, &clock));
        let state = SlotState::of(usable, recovers, skills.in_use == Some(slot.index), &clock);
        let approach = player.single().ok().and_then(|(.., approach)| approach);
        let queued = [skills.queued, approach.map(|approach| approach.press)]
            .into_iter()
            .flatten()
            .any(|press| press.slot == slot.index);
        let recovery = found
            // While it is under way its own beats are counted too, and not shown.
            .map(|(_, named, skill)| (skills.cooldown(named).min(skill.cooldown), skill.cooldown))
            .filter(|(left, _)| *left > 0)
            .unwrap_or_default();
        let drawn = (
            slot.state,
            slot.strikes,
            slot.walks,
            slot.queued,
            slot.recovery,
        );
        if drawn != (state, strikes, walks, queued, recovery) {
            commands.queue(move |world: &mut World| {
                if let Some(mut slot) = world.get_mut::<BarSlot>(entity) {
                    slot.state = state;
                    slot.strikes = strikes;
                    slot.walks = walks;
                    slot.queued = queued;
                    slot.recovery = recovery;
                }
            });
        }
    }
    let keys = [
        input.fired::<UseBarSlot1>(),
        input.fired::<UseBarSlot2>(),
        input.fired::<UseBarSlot3>(),
        input.fired::<UseBarSlot4>(),
        input.fired::<UseBarSlot5>(),
        input.fired::<UseBarSlot6>(),
    ];
    let pressed = keys
        .iter()
        .enumerate()
        .filter_map(|(slot, fired)| fired.then_some(slot));
    for slot in pressed.chain(clicks.read().map(|clicked| clicked.0)) {
        commands
            .queue(move |world: &mut World| press_slot(world, QueuedSkill { slot, target: foe }));
    }
}

/// Pulses the slot at `index`, so the player sees which skill was used, however they asked for it.
pub(crate) fn pulse_slot(world: &mut World, index: usize) {
    for mut slot in world.query::<&mut BarSlot>().iter_mut(world) {
        if slot.index == index {
            slot.pulse = 1.0;
        }
    }
}

/// Performs the player's `interaction` on `entity`, asked for by E at the probe or by a click. Does
/// nothing while the player cannot use it.
pub(crate) fn perform_interaction(
    world: &mut World,
    interaction: &ScriptedInteraction,
    entity: Entity,
) {
    if !player_can_use(world, interaction.name()) {
        if interaction.name() == ATTACK_INTERACTION {
            log_attack_refused(world);
        }
        return;
    }
    let host = world.resource::<SagaHost>().clone();
    interaction.perform(world, host.get(), entity);
}

/// Whether the bar should show: in play, alive and out of a conversation, in combat, while peeked
/// at, or while the target can be fought, declaring an attack, offered or not.
///
/// TODO(PAN172): but not for a follower targeted.
fn bar_wanted(
    playing: bool,
    alive: bool,
    talking: bool,
    held: bool,
    target: &PlayerTarget,
    aspects: &Query<&OwnedAspects>,
) -> bool {
    let fightable = target
        .0
        .and_then(|entity| aspects.get(entity).ok())
        .is_some_and(|aspects| {
            interactions_of(aspects).any(|interaction| interaction.name() == ATTACK_INTERACTION)
        });
    playing && alive && !talking && (held || fightable)
}

/// Where a piece is, from 0 to 1, once it has moved for `dt` more seconds toward `shown`, starting
/// `lag` of `lag_secs` after the bar turned, `held` seconds ago.
fn advance(
    progress: f32,
    shown: bool,
    held: f32,
    lag: f32,
    dt: f32,
    style: &ActionBarStyle,
) -> f32 {
    if held < lag * style.lag_secs {
        return progress;
    }
    let step = dt / style.slide_secs.max(f32::EPSILON);
    match shown {
        true => (progress + step).min(1.0),
        false => (progress - step).max(0.0),
    }
}

/// Settles which slots belong on the bar, those with a skill, and whether the dingbat does.
fn fill_bar_slots(
    rules: Res<ActiveCombatRules>,
    book: Res<SkillBook>,
    player: Query<Option<&Wielding>, With<PlayerActor>>,
    mut slots: Query<(&BarSlot, &mut BarPiece), Without<BarDingbat>>,
    mut dingbats: Query<&mut BarPiece, With<BarDingbat>>,
) {
    let wielding = player.single().ok().flatten();
    let mut any_prepared = false;
    for (slot, mut piece) in &mut slots {
        let present = skill_at(&rules, &book, wielding, slot.index).is_some();
        any_prepared |= present && slot.index >= GROUP_SLOTS;
        if piece.present != present {
            piece.present = present;
        }
    }
    for mut piece in &mut dingbats {
        if piece.present != any_prepared {
            piece.present = any_prepared;
        }
    }
}

/// How far each of `count` pieces in a row lags behind the middle, from 0, the middle, to 1, an end.
fn lag_of(index: usize, count: usize) -> f32 {
    let middle = count.saturating_sub(1) as f32 * 0.5;
    match middle > 0.0 {
        true => (index as f32 - middle).abs() / middle,
        false => 0.0,
    }
}

impl BarPiece {
    /// Moves for `dt` more seconds. To join a bar in place, a piece first has the others part, and
    /// then slides up into the gap; to leave, it slides down, and they close up. Otherwise it slides
    /// with the bar, as [`advance`] has it. A bar with nothing `up` has nobody to part, so its
    /// pieces have their room at once.
    fn advance(
        &mut self,
        shown: bool,
        held: f32,
        lag: f32,
        up: bool,
        dt: f32,
        style: &ActionBarStyle,
    ) {
        let step = dt / style.part_secs.max(f32::EPSILON);
        if !up {
            self.room = if self.present { 1.0 } else { 0.0 };
        } else if self.present {
            self.room = (self.room + step).min(1.0);
        } else if self.progress <= 0.0 {
            self.room = (self.room - step).max(0.0);
        }
        let rises = shown && self.present;
        if !rises || self.room >= 1.0 {
            self.progress = advance(self.progress, rises, held, lag, dt, style);
        }
    }
}

/// Slides the bar's pieces toward showing or hiding, or into and out of a bar that shows, and hides
/// the bar once all are down.
fn slide_action_bar(
    time: Res<Time<Real>>,
    style: Res<ActionBarStyle>,
    mode: Option<Res<State<GameMode>>>,
    screen: Option<Res<State<GameScreen>>>,
    combat: Res<CombatMode>,
    peek: Res<BarPeek>,
    target: Res<PlayerTarget>,
    aspects: Query<&OwnedAspects>,
    players: Query<&HealthState, With<PlayerActor>>,
    mut bars: Query<(&mut ActionBar, &mut Visibility, &Children)>,
    mut pieces: Query<(&mut BarPiece, &mut UiTransform, &mut Node)>,
) {
    let playing = mode.is_some_and(|mode| *mode.get() == GameMode::Play);
    let alive = !players.single().is_ok_and(HealthState::dead);
    let talking = screen.is_some_and(|screen| *screen.get() == GameScreen::Conversation);
    let held = combat.0 || peek.0;
    let wanted = bar_wanted(playing, alive, talking, held, &target, &aspects);
    let dt = time.delta_secs();
    for (mut bar, mut visibility, children) in &mut bars {
        if bar.shown != wanted {
            bar.shown = wanted;
            bar.held = 0.0;
        } else {
            bar.held += dt;
        }
        // Those that take part in the slide, in their order: the bar's ends are its ends as it is.
        let mut row = 0;
        let mut up = false;
        for child in children {
            if let Ok((piece, ..)) = pieces.get(*child) {
                row += usize::from(piece.present);
                up |= piece.progress > 0.0;
            }
        }
        let mut place = 0;
        let mut any_up = false;
        for child in children {
            let Ok((mut piece, mut transform, mut node)) = pieces.get_mut(*child) else {
                continue;
            };
            let lag = match piece.present {
                true => lag_of(place, row),
                false => 0.0,
            };
            place += usize::from(piece.present);
            piece
                .bypass_change_detection()
                .advance(bar.shown, bar.held, lag, up, dt, &style);
            any_up |= piece.progress > 0.0;

            // Without all of its room, a piece gives back that share of the gap beside it too.
            let fitted = Node {
                width: px(piece.width * piece.room),
                margin: UiRect::right(px(-style.slot_gap * (1.0 - piece.room))),
                display: match piece.room > 0.0 {
                    true => Display::Flex,
                    false => Display::None,
                },
                ..node.clone()
            };
            node.set_if_neq(fitted);
            let eased = EaseFunction::CubicOut.sample_clamped(piece.progress);
            let offset = Val2::px(0.0, (1.0 - eased) * style.drop);
            if transform.translation != offset {
                transform.translation = offset;
            }
        }
        visibility.set_if_neq(match any_up || bar.shown {
            true => Visibility::Inherited,
            false => Visibility::Hidden,
        });
    }
}

/// A pulse's strength, rising from 0 and falling back to it as `left` runs from 1 to 0.
fn pulse_strength(left: f32) -> f32 {
    // Exactly 0 once spent, where the sine of π would leave a trace that keeps the glow drawn.
    match left > 0.0 {
        true => (std::f32::consts::PI * (1.0 - left)).sin().max(0.0),
        false => 0.0,
    }
}

/// Draws each slot: risen while hovered, swelling and glowing as it pulses, glowing with a pale rim
/// while queued, grayed or dimmed by its state, its icon the skill's, its key's name, and what is
/// left of its recovery.
fn draw_bar_slots(
    time: Res<Time<Real>>,
    style: Res<ActionBarStyle>,
    rules: Res<ActiveCombatRules>,
    book: Res<SkillBook>,
    asset_server: Res<AssetServer>,
    player: Query<Option<&Wielding>, With<PlayerActor>>,
    labels: Res<BarKeyLabels>,
    mut slots: Query<(&mut BarSlot, &Hovered)>,
    mut faces: Query<
        (
            &mut UiTransform,
            &mut BackgroundGradient,
            &mut BorderColor,
            &mut BoxShadow,
        ),
        Without<BarSweep>,
    >,
    mut sweeps: Query<&mut BackgroundGradient, With<BarSweep>>,
    mut icons: Query<&mut ImageNode>,
    mut texts: Query<&mut Text>,
) {
    let step = time.delta_secs() / style.hover_secs.max(f32::EPSILON);
    let pulse_step = time.delta_secs() / style.pulse_secs.max(f32::EPSILON);
    let sweep_step = time.delta_secs() / style.sweep_secs.max(f32::EPSILON);
    let wielding = player.single().ok().flatten();
    for (mut slot, hovered) in &mut slots {
        let hover = match hovered.get() {
            true => (slot.hover + step).min(1.0),
            false => (slot.hover - step).max(0.0),
        };
        if slot.hover != hover {
            slot.hover = hover;
        }
        let pulse = (slot.pulse - pulse_step).max(0.0);
        if slot.pulse != pulse {
            slot.pulse = pulse;
        }
        let covered = slot.covered.moved(share_covered(slot.recovery), sweep_step);
        if slot.covered != covered {
            slot.covered = covered;
        }
        let strength = pulse_strength(pulse);
        let glowing = match slot.queued {
            true => strength.max(style.queued_glow),
            false => strength,
        };
        let dim = |color: Color| match slot.state {
            SlotState::Waiting => color.mix(&Color::BLACK, style.waiting_dim),
            _ => color,
        };
        let grayed = slot.state == SlotState::NoOccasion;
        let skill = skill_at(&rules, &book, wielding, slot.index).map(|(_, skill)| skill);
        if let Ok((mut transform, mut gradient, mut rim, mut glow)) = faces.get_mut(slot.face) {
            let rise = Val2::px(
                0.0,
                -EaseFunction::CubicOut.sample_clamped(hover) * style.lift,
            );
            let scale = Vec2::splat(1.0 + strength * style.pulse_swell);
            if transform.translation != rise || transform.scale != scale {
                transform.translation = rise;
                transform.scale = scale;
            }
            let drawn_glow = match glowing > 0.0 {
                true => BoxShadow::new(
                    style.gold.with_alpha(glowing),
                    px(0),
                    px(0),
                    px(0),
                    // Bevy takes the blur's standard deviation, which is half of a CSS blur's.
                    px(style.pulse_glow * 0.5),
                ),
                false => BoxShadow::default(),
            };
            if *glow != drawn_glow {
                *glow = drawn_glow;
            }
            let (colors, rim_color) = match skill {
                Some(skill) if !grayed => (style.fill_of(slot.index, skill), style.gold),
                _ => (style.grayed, style.grayed_rim),
            };
            let drawn = fill(SlotGradient {
                top: dim(colors.top),
                middle: colors.middle.map(dim),
                foot: dim(colors.foot),
            });
            if *gradient != drawn {
                *gradient = drawn;
            }
            let drawn_rim = BorderColor::all(match slot.queued {
                true => style.queued_rim,
                false => dim(rim_color),
            });
            if *rim != drawn_rim {
                *rim = drawn_rim;
            }
        }
        if let Ok(mut icon) = icons.get_mut(slot.icon) {
            if let Some(skill) = skill {
                let path = skill.icon.path();
                if icon
                    .image
                    .path()
                    .is_none_or(|shown| shown.path() != std::path::Path::new(path))
                {
                    icon.image = asset_server.load(path.to_owned());
                }
            }
            let tint = match grayed {
                true => style.grayed_icon,
                false => dim(Color::WHITE),
            };
            if icon.color != tint {
                icon.color = tint;
            }
        }
        if let Ok(mut key) = texts.get_mut(slot.key) {
            let label = &labels.0[slot.index];
            if key.0 != *label {
                key.0.clone_from(label);
            }
        }
        if let Ok(mut sweep) = sweeps.get_mut(slot.sweep) {
            sweep.set_if_neq(sweep_over(covered.shown, style.sweep));
        }
        if let Ok(mut digit) = texts.get_mut(slot.digit) {
            let label = match slot.recovery.0 {
                0 => String::new(),
                left => left.to_string(),
            };
            if digit.0 != label {
                digit.0 = label;
            }
        }
    }
}

/// The names of the keys bound to the bar's slots, empty for one unbound.
#[derive(Resource, Default)]
struct BarKeyLabels([String; BAR_SLOTS]);

/// Looks up the names of the keys bound to the slots. Run when a binding changes.
fn label_bar_keys(world: &mut World) {
    let labels = [
        UseBarSlot1::id(),
        UseBarSlot2::id(),
        UseBarSlot3::id(),
        UseBarSlot4::id(),
        UseBarSlot5::id(),
        UseBarSlot6::id(),
    ]
    .map(|slot| {
        BindingTable::new(world)
            .prompts(ContextId::of::<CombatControl>(), slot, PromptScope::ANY)
            .first()
            .map(|prompt| prompt.origin.fallback_label().into_owned())
            .unwrap_or_default()
    });
    world.resource_mut::<BarKeyLabels>().0 = labels;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_wait_behind_the_middle() {
        let style = ActionBarStyle::default();
        let dt = style.lag_secs * 0.5;
        // Half the ends' lag after the bar turned to show: the middle has moved, the ends not.
        assert!(advance(0.0, true, dt, 0.0, dt, &style) > 0.0);
        assert_eq!(advance(0.0, true, dt, 1.0, dt, &style), 0.0);
        // Hiding, the same: the middle goes first.
        assert!(advance(1.0, false, dt, 0.0, dt, &style) < 1.0);
        assert_eq!(advance(1.0, false, dt, 1.0, dt, &style), 1.0);
    }

    /// Joining a bar that shows, a piece rises only once the others have parted, and leaving, they
    /// close up only once it is down. On a hidden bar it has its room at once.
    #[test]
    fn a_piece_joins_once_the_others_have_parted() {
        let style = ActionBarStyle::default();
        let long = style.slide_secs + style.part_secs;
        let dt = style.part_secs * 0.5;
        let move_on = |piece: &mut BarPiece, up| {
            piece.advance(true, long, 0.0, up, dt, &style);
            (piece.room, piece.progress > 0.0)
        };
        let mut piece = BarPiece::new(60.0, false);
        assert_eq!(move_on(&mut piece, true), (0.0, false));
        piece.present = true;
        assert_eq!(move_on(&mut piece, true), (0.5, false));
        assert_eq!(move_on(&mut piece, true), (1.0, true));
        piece.progress = 1.0;
        piece.present = false;
        assert_eq!(move_on(&mut piece, true), (1.0, true));
        piece.progress = 0.0;
        assert_eq!(move_on(&mut piece, true), (0.5, false));

        let mut hidden = BarPiece::new(60.0, false);
        hidden.present = true;
        assert_eq!(move_on(&mut hidden, false), (1.0, true));
    }

    #[test]
    fn a_fill_goes_by_what_the_skill_does_and_its_group() {
        let style = ActionBarStyle::default();
        let book = SkillBook::shipped();
        let fill_of = |index, label| {
            let skill = book.skill(&crate::combat_skill::skill_ref(label)).unwrap();
            style.fill_of(index, skill)
        };
        assert_eq!(fill_of(0, "Cut"), style.basic_attack);
        assert_eq!(fill_of(2, "Dodge"), style.basic_defend);
        assert_eq!(fill_of(3, "Riposte"), style.prepared_attack);
        assert_eq!(fill_of(4, "Dodge"), style.prepared_defend);
    }

    #[test]
    fn a_pulse_rises_and_falls_to_nothing() {
        assert_eq!(pulse_strength(1.0), 0.0);
        assert!((pulse_strength(0.5) - 1.0).abs() < 1e-6);
        assert_eq!(pulse_strength(0.0), 0.0);
    }

    #[test]
    fn a_sweep_covers_at_once_and_uncovers_evenly() {
        let near = |cover: SweepCover, share: f32| (cover.shown - share).abs() < 1e-6;
        let full = SweepCover::default().moved(share_covered((4, 4)), 0.0);
        assert_eq!(full.shown, 1.0);
        let target = share_covered((3, 4));
        let half = full.moved(target, 0.5);
        assert!(near(half, 0.875));
        assert!(near(half.moved(target, 0.25), 0.8125));
        assert_eq!(half.moved(target, 0.6).shown, target);
        // A beat passed before it arrives sends it on from where it is.
        assert!(near(half.moved(share_covered((2, 4)), 0.5), 0.6875));
        assert_eq!(full.moved(share_covered((0, 0)), 1.0).shown, 0.0);
    }

    #[test]
    fn a_piece_stops_in_place_and_below() {
        let style = ActionBarStyle::default();
        let long = style.slide_secs * 2.0;
        assert_eq!(advance(0.9, true, long, 0.0, long, &style), 1.0);
        assert_eq!(advance(0.1, false, long, 0.0, long, &style), 0.0);
    }
}
