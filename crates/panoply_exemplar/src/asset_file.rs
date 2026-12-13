//! Fields naming a file under `assets/` (D45): an icon, a texture, a sound, a document. Each is an
//! [`AssetFile`] of a kind, which names the folders and extensions its files have, so the editor
//! offers a chooser of them and shows a path that names no file as an error.

use std::{fmt, marker::PhantomData};

use bevy::{
    prelude::*,
    reflect::{CreateTypeData, ReflectDeserialize, ReflectSerialize, TypePath},
};
use panoply_saga::{HostState, SagaHostBuilder};
use serde::de;

/// A kind of asset file: where its files are kept, and what they are.
pub trait AssetFileKind: TypePath + Send + Sync + 'static {
    /// The folders holding its files, from the assets folder; their subfolders hold them too.
    const FOLDERS: &'static [&'static str];
    /// Its files' extensions, without the dot.
    const EXTENSIONS: &'static [&'static str];
    /// Whether its files are images, which a chooser shows as thumbnails.
    const IMAGE: bool;
}

/// A field naming a file of kind `K` by its path from the assets folder, written as that bare
/// string. Empty names none.
#[derive(Reflect)]
#[reflect(Default, Serialize, Deserialize, AssetFile)]
pub struct AssetFile<K: AssetFileKind>(pub String, #[reflect(ignore)] PhantomData<fn() -> K>);

impl<K: AssetFileKind> AssetFile<K> {
    /// The file at `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into(), PhantomData)
    }

    /// Its path from the assets folder.
    pub fn path(&self) -> &str {
        &self.0
    }

    /// Whether it names no file.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<K: AssetFileKind> Default for AssetFile<K> {
    fn default() -> Self {
        Self::new(String::new())
    }
}

impl<K: AssetFileKind> Clone for AssetFile<K> {
    fn clone(&self) -> Self {
        Self::new(self.0.clone())
    }
}

impl<K: AssetFileKind> PartialEq for AssetFile<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<K: AssetFileKind> fmt::Debug for AssetFile<K> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}

impl<K: AssetFileKind> serde::Serialize for AssetFile<K> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de, K: AssetFileKind> serde::Deserialize<'de> for AssetFile<K> {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::new)
    }
}

/// What the editor needs to choose a value for an [`AssetFile`] field: its kind's folders,
/// extensions, and whether its files are images.
#[derive(Clone, Copy, Debug)]
pub struct ReflectAssetFile {
    /// [`AssetFileKind::FOLDERS`].
    pub folders: &'static [&'static str],
    /// [`AssetFileKind::EXTENSIONS`].
    pub extensions: &'static [&'static str],
    /// [`AssetFileKind::IMAGE`].
    pub image: bool,
}

impl<K: AssetFileKind> CreateTypeData<AssetFile<K>> for ReflectAssetFile {
    fn create_type_data(_: ()) -> Self {
        Self {
            folders: K::FOLDERS,
            extensions: K::EXTENSIONS,
            image: K::IMAGE,
        }
    }
}

/// An icon: an item's, or its category's.
#[derive(TypePath)]
pub struct IconKind;

impl AssetFileKind for IconKind {
    const FOLDERS: &'static [&'static str] = &["icons"];
    const EXTENSIONS: &'static [&'static str] = &["png"];
    const IMAGE: bool = true;
}

/// A texture: a floor's, or a particle effect's.
#[derive(TypePath)]
pub struct TextureKind;

impl AssetFileKind for TextureKind {
    const FOLDERS: &'static [&'static str] = &["textures"];
    const EXTENSIONS: &'static [&'static str] = &["png"];
    const IMAGE: bool = true;
}

/// A sound effect.
#[derive(TypePath)]
pub struct SoundKind;

impl AssetFileKind for SoundKind {
    const FOLDERS: &'static [&'static str] = &["sfx"];
    const EXTENSIONS: &'static [&'static str] = &["ogg"];
    const IMAGE: bool = false;
}

/// A document, `*.doc.md`, or one entry of it, as `file#Label`.
#[derive(TypePath)]
pub struct DocumentKind;

impl AssetFileKind for DocumentKind {
    const FOLDERS: &'static [&'static str] = &["documents"];
    const EXTENSIONS: &'static [&'static str] = &["md"];
    const IMAGE: bool = false;
}

/// A field naming an icon.
pub type IconFile = AssetFile<IconKind>;
/// A field naming a document or an entry of one.
pub type DocumentFile = AssetFile<DocumentKind>;
/// A field naming a texture.
pub type TextureFile = AssetFile<TextureKind>;
/// A field naming a sound effect.
pub type SoundFile = AssetFile<SoundKind>;

/// Registers each kind's [`AssetFile`], and the floor's optional texture. Each is a type SAGA
/// knows by its alias, so a scripted aspect's field is declared one as `icon: IconFile`.
pub(crate) fn register_asset_files(app: &mut App) {
    app.register_type::<IconFile>()
        .register_type::<TextureFile>()
        .register_type::<SoundFile>()
        .register_type::<DocumentFile>()
        .register_type::<Option<TextureFile>>();
    add_host_types(&mut app.world_mut().resource_mut::<SagaHostBuilder>().0);
}

/// Gives SAGA each kind's [`AssetFile`] by its alias. Such a field has no literal default: it
/// starts empty.
pub(crate) fn add_host_types(host: &mut HostState) {
    host.add_host_type::<IconFile>("IconFile");
    host.add_host_type::<TextureFile>("TextureFile");
    host.add_host_type::<SoundFile>("SoundFile");
    host.add_host_type::<DocumentFile>("DocumentFile");
}

#[cfg(test)]
mod tests {
    use super::IconFile;

    #[test]
    fn an_asset_file_is_written_as_its_bare_path() {
        let icon = IconFile::new("icons/items/coins.png");
        let json = serde_json::to_string(&icon).unwrap();
        assert_eq!(json, "\"icons/items/coins.png\"");
        assert_eq!(serde_json::from_str::<IconFile>(&json).unwrap(), icon);
    }
}
