//! Play's bottom stack: the UI below the action, each part in a slot of its own, kept whether or
//! not it is showing, so a part never moves while it is open. From the top: the combat action bar,
//! the remark's speech card, the interaction prompt. A part is spawned as a root carrying its
//! [`StackSlot`] and moved into its slot here, so the crates that own the parts need not know the
//! stack.

use bevy::{
    prelude::*,
    scene::{bsn, Scene},
};
use panoply_core::{StackSlot, ViewOverlay, SLOT_GAP};

use crate::speech::speech_card;

/// From the bottom of the game's view to the stack, and from its sides, in logical pixels.
pub(crate) const STACK_BOTTOM: f32 = 24.;
pub(crate) const STACK_SIDE: f32 = 32.;
/// A remark's card at its widest, as a share of the stack's width.
const REMARK_WIDTH: f32 = 70.;

/// The stack's root, over the game's view.
#[derive(Component)]
pub struct BottomStack;

/// The slot a part goes into.
#[derive(Component)]
struct SlotNode(StackSlot);

/// The speech card in the remark slot.
#[derive(Component, Default, Clone)]
pub struct RemarkCard;

pub(crate) struct StackPlugin;

impl Plugin for StackPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<StackSlot>()
            .add_systems(Startup, spawn_stack)
            .add_systems(PreUpdate, adopt_parts);
    }
}

fn spawn_stack(mut commands: Commands) {
    let slot = |slot: StackSlot, name: &'static str| {
        (
            Name::new(name),
            SlotNode(slot),
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        )
    };
    commands.spawn((
        Name::new("BottomStack"),
        BottomStack,
        ViewOverlay,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: px(STACK_BOTTOM),
            padding: UiRect::horizontal(px(STACK_SIDE)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(SLOT_GAP),
            ..default()
        },
        children![
            slot(StackSlot::ActionBar, "ActionBarSlot"),
            slot(StackSlot::Remark, "RemarkSlot"),
            slot(StackSlot::Prompt, "PromptSlot"),
        ],
    ));
    commands
        .spawn_scene(remark_card())
        .insert(StackSlot::Remark);
}

fn remark_card() -> impl Scene {
    bsn! {
        @speech_card()
        Node { max_width: percent(REMARK_WIDTH) }
        #RemarkCard
        RemarkCard
    }
}

/// Moves each part spawned as a root into its slot, unless it is despawned in the same frame, when
/// `add_child` would panic.
fn adopt_parts(
    parts: Query<(Entity, &StackSlot), Without<ChildOf>>,
    slots: Query<(Entity, &SlotNode)>,
    mut commands: Commands,
) {
    for (part, &wanted) in &parts {
        if let Some((slot, _)) = slots.iter().find(|(_, slot)| slot.0 == wanted) {
            commands.entity(part).try_insert(ChildOf(slot));
        }
    }
}
