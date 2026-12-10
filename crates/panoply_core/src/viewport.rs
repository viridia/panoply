use bevy::prelude::*;

/// Margins around the primary camera's viewport, in logical pixels, so that side panels don't
/// overwrite the 3D scene. The editor sets it from its view pane; test plans set it over BRP to
/// shrink the 3D view.
#[derive(Default, Resource, PartialEq, Reflect, Debug)]
#[reflect(Resource)]
pub struct ViewportInset {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

/// Marks a root UI node drawn over the 3D view (location text, frame time), so a layout that
/// insets the view (the editor's panel) can move it into the view's area. The pointer passes
/// through it to the world.
#[derive(Component, Default, Clone, Copy)]
#[require(Pickable = Pickable::IGNORE)]
pub struct ViewOverlay;

/// Marks a UI node, spawned as a root, that is a part of play's bottom stack: `panoply_game_ui`
/// moves it into its slot. The slots run from the top of the stack down.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Reflect)]
#[reflect(Component)]
pub enum StackSlot {
    /// The speech card a remark shows its line in.
    Remark,
    /// The interaction the player could perform.
    Prompt,
    /// The combat action bar.
    ActionBar,
}

/// The prompt slot's height, which its row keeps whether or not it shows a keycap.
pub const PROMPT_HEIGHT: f32 = 32.;

/// Between the bottom stack's slots.
pub const SLOT_GAP: f32 = 4.;

/// What the prompt slot shows while a screen is open, in place of the interaction found: a key and
/// what it does there. Absent, the slot is empty while a screen is open.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct ScreenPrompt {
    /// The name of the control, or none if it is unbound.
    pub key: Option<String>,
    pub caption: String,
}

/// Marks the UI node that stands for the 3D view in a layout around it (the editor's view pane):
/// pointer input over what it holds is meant for the game. The node itself ignores the pointer, so
/// input over it reaches the world, as does input with no such layout.
#[derive(Component, Default, Clone, Copy)]
pub struct GameViewNode;
