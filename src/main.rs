#![allow(dead_code)]
use bevy::{
    camera::visibility::RenderLayers, dev_tools::render_debug::RenderDebugOverlayPlugin,
    input_focus::InputDispatchPlugin, prelude::*, settings::SettingsPlugin, window::ExitCondition,
};
use panoply_core::{HudCamera, PanoplyCorePlugin, PrimaryCamera, Realm, ReservedLayers, Viewpoint};
use panoply_exemplar::ExemplarPlugin;
use std::f32::consts::PI;
use window_settings::WindowSettingsPlugin;

// REFERENCE(PAN95b): uncompiled, deleted as the rewrites replace it.
// #[cfg(feature = "editor")]
// mod editor;

mod diagnostics;
mod input;
mod remote_driver;
mod view;
mod widget_keys;
mod window_settings;

use crate::{
    diagnostics::ScreenDiagsPlugin, input::InputPlugin, remote_driver::RemoteDriverPlugin,
    widget_keys::WidgetKeysPlugin,
};
use panoply_actors::ActorsPlugin;
use panoply_dialogue::PanoplyDialoguePlugin;
use panoply_game_ui::GameUiPlugin;
use panoply_goals::PanoplyGoalsPlugin;
use panoply_items::ItemsPlugin;
use panoply_nav::PanoplyNavPlugin;
use panoply_particles::PanoplyParticlesPlugin;
use panoply_portals::PanoplyPortalsPlugin;
use panoply_render::PanoplyRenderPlugin;
use panoply_scenery::PanoplySceneryPlugin;
use panoply_terrain::PanoplyTerrainPlugin;

// REFERENCE(PAN95b)
// #[derive(Resource)]
// struct EditorImages {
//     world: Handle<Image>,
//     terrain: Handle<Image>,
//     building: Handle<Image>,
//     quest: Handle<Image>,
//     play: Handle<Image>,
// }

fn main() {
    let mut app = App::new();
    let mut default_plugins = DefaultPlugins
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "Untitled Bevy Game".into(),
                ..default()
            }),
            // Intercept exit so that settings can be saved.
            exit_condition: ExitCondition::DontExit,
            // The close button asks first, while there is unsaved work (`QuitGate`).
            close_when_requested: false,
            ..default()
        })
        .set(AssetPlugin::default())
        // Widgets get their keys from the mapper (`widget_keys`).
        .disable::<InputDispatchPlugin>()
        // Never shown (its keys are off), it inserts into every camera the frame it first
        // sees it, and panics when the camera was despawned that frame, as a portrait's can be.
        .disable::<RenderDebugOverlayPlugin>();
    // The render world on the main thread, after the main world, rather than on a thread of its
    // own a frame behind, for comparing the two: `PANOPLY_NO_PIPELINING=1`.
    if std::env::var_os("PANOPLY_NO_PIPELINING").is_some() {
        default_plugins = default_plugins
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    app.add_plugins((
        default_plugins,
        // Plans run with `BEVY_SETTINGS_DIR` set to a directory of their own, so a plan run never
        // changes the developer's saved window position or zoom.
        SettingsPlugin::new("org.viridia.panoply"),
        // Must come after SettingsPlugin.
        WindowSettingsPlugin,
        // Adds FrameTimeDiagnosticsPlugin, so must come before RemoteDriverPlugin.
        ScreenDiagsPlugin,
        RemoteDriverPlugin,
        InputPlugin,
        WidgetKeysPlugin,
    ))
    // .insert_resource(RaycastBackendSettings {
    //     require_markers: true,
    //     ..default()
    // })
    // .insert_resource(settings)
    .insert_resource(Viewpoint {
        position: Vec3::new(0., 0., 0.),
        azimuth: 0.,
        camera_distance: CAMERA_DISTANCE,
        elevation: PI * 0.25,
        ..default()
    })
    .init_resource::<ReservedLayers>()
    .add_systems(Startup, setup)
    .add_systems(Update, nav_to_center)
    .add_systems(PostUpdate, view::viewport::update_camera_viewport)
    .add_plugins((
        ExemplarPlugin,
        PanoplyCorePlugin,
        PanoplyRenderPlugin,
        PanoplyTerrainPlugin,
        PanoplySceneryPlugin,
        ItemsPlugin,
        ActorsPlugin,
        PanoplyGoalsPlugin,
        PanoplyDialoguePlugin,
        PanoplyNavPlugin,
        PanoplyPortalsPlugin,
        PanoplyParticlesPlugin,
        GameUiPlugin,
    ));

    // The game's modal, a fork of Bevy's (D155), traps keys as Bevy's does.
    app.register_required_components::<panoply_game_ui::ModalDialog, widget_keys::ModalDialogFocus>(
    );

    #[cfg(feature = "editor")]
    app.add_plugins(panoply_editor::EditorPlugins);

    app.run();

    println!("Exited!")
}

/// Distance from the camera to the view center. Fixed in the game; the editor can zoom.
const CAMERA_DISTANCE: f32 = 11.;

fn setup(mut commands: Commands) {
    // commands.insert_resource(AmbientLight {
    //     brightness: 1000.,
    //     color: Srgba {
    //         red: 0.2,
    //         green: 0.5,
    //         blue: 1.,
    //         alpha: 1.,
    //     }
    //     .into(),
    // });

    // TODO: Move to 'view' module
    // Ui Camera
    commands.spawn((
        Name::new("HudCamera"),
        Camera2d,
        Camera {
            // HUD goes on top of 3D
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        HudCamera,
        // Matches `PrimaryCamera`: cameras with different MSAA do not share a main texture, and
        // the HUD draws over the 3D view's.
        Msaa::Off,
    ));

    // Primary Camera
    commands.spawn((
        Name::new("PrimaryCamera"),
        Camera3d::default(),
        Transform::from_xyz(100.0, 100., 150.0).looking_at(Vec3::ZERO, Vec3::Y),
        Camera {
            // Renders the 3d view first,
            order: 0,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        // No camera-wide EnvironmentMapLight: image-based lighting costs about 4 ms a frame
        // whatever the cubemap size. Ambient light comes from `HemisphereLight`; shiny objects
        // reflect a matcap (`MetalMaterial`).
        RenderLayers::none(),
        PrimaryCamera,
        SpatialListener::default(),
        // Textures are painted to be seen as they are, as in the three.js version (which had no
        // tone mapping). Bevy's default, TonyMcMapface, desaturates the palette. Lighting is kept
        // low enough (`Sunlight`, `HemisphereLight`) that little clips. Linear rather than None,
        // which is the same mapping but turns off deband dithering.
        bevy::render::view::Tonemapping::Linear,
        // Sharper shadow edges than the default Gaussian filter, and cheaper (about 0.5 ms).
        bevy::light::ShadowFilteringMethod::Hardware2x2,
        // SSAO requires MSAA off, so SMAA does the antialiasing.
        Msaa::Off,
        bevy::anti_alias::smaa::Smaa::default(),
        // Low costs about a third of the default High (`docs/perf.csv`), with no visible noise.
        bevy::pbr::ScreenSpaceAmbientOcclusion {
            quality_level: bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Low,
            ..default()
        },
    ));
}

fn nav_to_center(mut viewpoint: ResMut<Viewpoint>, realms: Query<(Entity, &Realm), Added<Realm>>) {
    // A realm added later, or the editor's saved view, keeps the view where it is.
    if viewpoint.realm.is_some() {
        return;
    }
    // let rname = "overland";
    let rname = "playground";
    if let Some(realm) = realms.iter().find(|r| r.1.name == rname) {
        println!("Navigating to [{}]", realm.1.name);
        viewpoint.realm = Some(realm.0);
    }
}
