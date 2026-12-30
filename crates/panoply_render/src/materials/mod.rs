use bevy::{asset::embedded_asset, prelude::*};

mod flame;
mod floor_noisy;
mod hair;
mod health_bar;
mod health_gauge;
mod metal;
mod outline;
mod portal_glow;
mod portrait;
mod portrait_mask;
mod wind_up_orbs;

pub use flame::FlameMaterial;
pub use floor_noisy::{FloorNoisyMaterial, FloorNoisyMaterialExt};
pub use hair::{HairExtension, HairMaterial};
pub use health_bar::HealthBarMaterial;
pub use health_gauge::HealthGaugeMaterial;
pub use metal::{MetalExtension, MetalMaterial};
pub use outline::OutlineMaterial;
pub use portal_glow::PortalGlowMaterial;
pub use portrait::{PortraitExtension, PortraitMaterial};
pub use portrait_mask::PortraitMaskMaterial;
pub use wind_up_orbs::{WindUpOrbsMaterial, MAX_ORBS};

#[derive(Debug, Clone, Resource, Default)]
pub struct OutlineMaterialHandle(pub Handle<OutlineMaterial>);

#[derive(Debug, Clone, Resource, Default)]
pub struct BlackMaterialHandle(pub Handle<StandardMaterial>);

#[derive(Debug, Clone, Resource, Default)]
pub struct FlameMaterialHandle(pub Handle<FlameMaterial>);

#[derive(Debug, Clone, Resource, Default)]
pub struct PortalGlowMaterialHandle(pub Handle<PortalGlowMaterial>);

/// The matcap every `MetalMaterial` reflects.
#[derive(Debug, Clone, Resource, Default)]
pub struct MetalMatcap(pub Handle<Image>);

pub struct MaterialsPlugin;

impl Plugin for MaterialsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "flame.wesl");
        embedded_asset!(app, "flame_prepass.wesl");
        embedded_asset!(app, "hair.wesl");
        embedded_asset!(app, "health_bar.wesl");
        embedded_asset!(app, "health_gauge.wesl");
        embedded_asset!(app, "metal.wesl");
        embedded_asset!(app, "outline.wesl");
        embedded_asset!(app, "portal_glow.wesl");
        embedded_asset!(app, "portrait.wesl");
        embedded_asset!(app, "portrait_mask.wesl");
        embedded_asset!(app, "wind_up_orbs.wesl");
        app.init_resource::<OutlineMaterialHandle>()
            .init_resource::<outline::OutlineRange>()
            .add_systems(Update, outline::hide_far_outlines)
            .init_resource::<BlackMaterialHandle>()
            .init_resource::<FlameMaterialHandle>()
            .init_resource::<PortalGlowMaterialHandle>()
            .init_resource::<MetalMatcap>()
            .add_plugins(MaterialPlugin::<FloorNoisyMaterial>::default())
            .add_plugins(MaterialPlugin::<OutlineMaterial>::default())
            .add_plugins(MaterialPlugin::<FlameMaterial>::default())
            .add_plugins(MaterialPlugin::<HairMaterial>::default())
            .add_plugins(MaterialPlugin::<MetalMaterial>::default())
            .add_plugins(MaterialPlugin::<PortalGlowMaterial>::default())
            .add_plugins(MaterialPlugin::<PortraitMaterial>::default())
            .add_plugins(UiMaterialPlugin::<PortraitMaskMaterial>::default())
            .add_plugins(UiMaterialPlugin::<HealthBarMaterial>::default())
            .add_plugins(UiMaterialPlugin::<HealthGaugeMaterial>::default())
            .add_plugins(UiMaterialPlugin::<WindUpOrbsMaterial>::default())
            .add_systems(
                Startup,
                (
                    create_outline_material,
                    create_black_material,
                    create_flame_material,
                    create_portal_glow_material,
                    load_metal_matcap,
                ),
            );
    }
}

fn load_metal_matcap(mut matcap: ResMut<MetalMatcap>, asset_server: Res<AssetServer>) {
    matcap.0 = asset_server.load("textures/matcap-metal.png");
}

fn create_outline_material(
    mut materials: ResMut<Assets<OutlineMaterial>>,
    mut r_outline: ResMut<OutlineMaterialHandle>,
) {
    r_outline.0 = materials.add(OutlineMaterial::default());
}

fn create_black_material(
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut r_black: ResMut<BlackMaterialHandle>,
) {
    r_black.0 = materials.add(StandardMaterial {
        base_color: Srgba::BLACK.into(),
        unlit: true,
        ..Default::default()
    });
}

pub fn create_flame_material(
    mut materials: ResMut<Assets<FlameMaterial>>,
    mut resource: ResMut<FlameMaterialHandle>,
    asset_server: Res<AssetServer>,
) {
    resource.0 = materials.add(FlameMaterial {
        noise: asset_server.load("textures/noise_1.png"),
    });
}

fn create_portal_glow_material(
    mut materials: ResMut<Assets<PortalGlowMaterial>>,
    mut resource: ResMut<PortalGlowMaterialHandle>,
) {
    resource.0 = materials.add(PortalGlowMaterial::default());
}
