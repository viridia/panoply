mod fonts;
mod game_mode;
mod hex_color;
pub mod layers;
pub mod metrics;
pub mod nav_point;
mod quit;
pub mod random;
pub mod rapier_math;
pub mod realm;
pub mod realm_physics;
mod reset;
pub mod sunlight;
pub mod transition;
pub mod viewpoint;
pub mod viewport;
mod world_anchor;

use bevy::{
    app::{
        App, FixedUpdate, HierarchyPropagatePlugin, Plugin, PostUpdate, PropagateSet, Startup,
        Update,
    },
    asset::AssetApp,
    camera::visibility::{RenderLayers, VisibilitySystems},
    prelude::{AppExtStates, Component, IntoScheduleConfigs, TransformSystems},
};
use fonts::GameFonts;
pub use fonts::{BOOK_HEADING_FONT, CARVED_FONT, GAME_UI_FONT, HANDWRITING_FONT, SMALL_TEXT_FONT};
pub use game_mode::{no_screen, screen_open, GameMode, GameScreen, ScreenExempt};
pub use hex_color::HexColor;
pub use layers::{ReservedLayers, PORTAL_APERTURE_LAYER};
use nav_point::NavPointsLoader;
pub use nav_point::{NavPoint, NavPointsAsset, NavPointsHandleResource};
pub use quit::{QuitGate, QuitRequest};
pub use rapier_math::{ToBevy, ToRapier};
pub use realm::Realm;
use realm::{load_realms, RealmData, RealmsHandleResource, RealmsLoader};
use realm_physics::{cap_catch_up, realm_physics_system};
pub use realm_physics::{OwnedColliders, RealmPhysics};
pub use reset::ResetWorld;
pub use sunlight::Sunlight;
use viewpoint::{fit_shadow_cascades, goto_location, viewpoint_transitions};
pub use viewpoint::{
    GotoLocation, PortalViewRegion, PortalViewRegions, Viewpoint, PORTAL_VIEW_HALF_SIZE,
    SIMULATION_HALF_SIZE,
};
pub use viewport::{
    GameViewNode, ScreenPrompt, StackSlot, ViewOverlay, ViewportInset, PROMPT_HEIGHT, SLOT_GAP,
};
pub use world_anchor::{AnchoredNodes, WorldAnchor, WorldAnchorSystems};

/// Marker which identifies the primary camera.
#[derive(Component)]
pub struct PrimaryCamera;

/// Marker which identifies the HUD camera.
#[derive(Component)]
pub struct HudCamera;

pub struct PanoplyCorePlugin;

impl Plugin for PanoplyCorePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(world_anchor::WorldAnchorPlugin)
            .init_state::<GameMode>()
            // So plans can read and set the mode.
            .register_type_mutable_state::<GameMode>()
            .add_sub_state::<GameScreen>()
            .register_type_state::<GameScreen>()
            // So plans can trigger it.
            .register_type::<ResetWorld>()
            .register_type::<HexColor>()
            .register_type::<Option<HexColor>>()
            .register_asset_loader(RealmsLoader)
            .init_asset::<RealmData>()
            .init_resource::<RealmsHandleResource>()
            .register_asset_loader(NavPointsLoader)
            .init_asset::<NavPointsAsset>()
            .init_resource::<NavPointsHandleResource>()
            .init_resource::<GameFonts>()
            .init_resource::<Sunlight>()
            .init_resource::<ViewportInset>()
            .init_resource::<PortalViewRegions>()
            .init_resource::<QuitGate>()
            .add_message::<QuitRequest>()
            .add_message::<GotoLocation>()
            .add_systems(Update, (load_realms, viewpoint_transitions, goto_location))
            .add_systems(
                PostUpdate,
                (
                    // Before propagation, so the camera is drawn, and what is anchored to the view
                    // placed, where it is this frame rather than the last.
                    (
                        viewpoint::follow_active_entity,
                        viewpoint::update_camera_pos,
                    )
                        .chain()
                        .before(TransformSystems::Propagate),
                    fit_shadow_cascades,
                    sunlight::sync_sunlight,
                ),
            )
            .add_systems(Startup, cap_catch_up)
            .add_systems(FixedUpdate, realm_physics_system)
            // A scene instance (flora, scenery, model) carries `Propagate<RenderLayers>` with its
            // realm's layer, which reaches every descendant, including ones spawned later, such
            // as outline children. Before visibility, so a new scene never draws on layer 0.
            .add_plugins(HierarchyPropagatePlugin::<RenderLayers>::new(PostUpdate))
            .configure_sets(
                PostUpdate,
                PropagateSet::<RenderLayers>::default().before(VisibilitySystems::CheckVisibility),
            );
    }
}
