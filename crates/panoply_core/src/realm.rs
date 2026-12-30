use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, LoadedFolder};
use bevy::camera::visibility::RenderLayers;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use serde::{Deserialize, Serialize};

use crate::layers::ReservedLayers;
use crate::realm_physics::RealmPhysics;
use crate::sunlight::realm_sun;

#[derive(Default, Serialize, Deserialize, TypePath, Asset)]
pub struct RealmData {
    /** Type of lighting for this realm. */
    pub lighting: RealmLighting,
}

#[derive(Default, Serialize, Deserialize, Clone, Copy)]
pub enum RealmLighting {
    /// Used for interior spaces like caves and dungeons.
    Interior,

    /// Used for overland realms.
    #[default]
    Exterior,
}

#[derive(Component, Default, Asset, TypePath)]
pub struct Realm {
    /// Realm index, also used as layer index for rendering.
    pub layer_index: usize,

    /// Realm index, also used as layer index for rendering.
    pub layer: RenderLayers,

    /// Resource name of this realm.
    pub name: String,

    /// Type of lighting for this realm.
    pub lighting: RealmLighting,

    /// Boundary of the map, in parcels, relative to the world origin - sync'd from TerrainMap.
    pub parcel_bounds: IRect,

    /// Boundary of the map, in precincts, relative to the world origin - sync'd from TerrainMap.
    pub precinct_bounds: IRect,
}

/// Marker component for realms which are used for generating thumbnails and which aren't part of
/// the world.
#[derive(Component, Default, Asset, TypePath)]
pub struct HiddenRealm;

impl Realm {
    /// A realm drawn on layer `layer_index`, its bounds empty until its terrain map loads.
    pub fn new(name: impl Into<String>, layer_index: usize) -> Self {
        Self {
            layer_index,
            layer: RenderLayers::layer(layer_index),
            name: name.into(),
            ..default()
        }
    }

    pub fn update_bounds(&mut self, parcel_bounds: IRect, precinct_bounds: IRect) {
        self.parcel_bounds = parcel_bounds;
        self.precinct_bounds = precinct_bounds;
    }
}

#[derive(Default, TypePath)]
pub struct RealmsLoader;

impl AssetLoader for RealmsLoader {
    type Asset = RealmData;
    type Error = BevyError;
    type Settings = ();

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["realm.json"]
    }
}

#[derive(Resource)]
pub struct RealmsHandleResource(pub Handle<LoadedFolder>);

impl FromWorld for RealmsHandleResource {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        RealmsHandleResource(server.load_folder("realms"))
    }
}

/// Spawns a realm and its sun as its file first loads, and updates the realm as the file reloads.
pub fn load_realms(
    mut commands: Commands,
    server: Res<AssetServer>,
    assets: Res<Assets<RealmData>>,
    mut q_realms: Query<&mut Realm>,
    mut r_layers: ResMut<ReservedLayers>,
    mut ev_asset: MessageReader<AssetEvent<RealmData>>,
) {
    for ev in ev_asset.read() {
        // Sent once by each load or reload, where `Added` or `Modified` comes as well.
        let AssetEvent::LoadedWithDependencies { id } = ev else {
            continue;
        };
        let Some(data) = assets.get(*id) else {
            continue;
        };
        let name = realm_name_from_id(&server, id);
        if let Some(mut realm) = q_realms.iter_mut().find(|realm| realm.name == name) {
            realm.lighting = data.lighting;
            continue;
        }

        let mut realm = Realm::new(name, r_layers.next_unused());
        realm.lighting = data.lighting;
        info!(
            "Realm created: [{}], layer={}.",
            realm.name, realm.layer_index
        );
        let cascades = CascadeShadowConfigBuilder {
            first_cascade_far_bound: 4.0,
            maximum_distance: 130.0,
            ..default()
        };
        commands.spawn(realm_sun(realm.layer.clone(), cascades.build()));
        commands.spawn((
            Name::new(format!("Realm:{}", realm.name)),
            realm,
            RealmPhysics::default(),
        ));
    }
}

fn realm_name_from_id(server: &Res<AssetServer>, handle: &AssetId<RealmData>) -> String {
    let asset_path = server.get_path(*handle).unwrap();
    let path = asset_path.path();
    let filename = path.file_name().expect("Asset has no file name!");
    let filename_str = filename.to_str().unwrap();
    let dot = filename_str.find('.').unwrap_or(filename_str.len());
    filename_str[0..dot].to_string()
}
