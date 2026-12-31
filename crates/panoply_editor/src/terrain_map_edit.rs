//! Edits to the view realm's terrain map, from the realm panel's map size control and terrain
//! mode's contour list, rotate buttons and biome brush. Each changes the map in memory, where the
//! grid and the ground show it at once, marks it unsaved for the save button, and can be undone.

use std::{any::Any, borrow::Cow};

use bevy::{ecs::system::SystemParam, prelude::*};
use panoply_core::Viewpoint;
use panoply_terrain::{TerrainMap, TerrainMapAsset};

use crate::{
    mode_selector::EditorMode,
    undo::{UndoAction, UndoStack},
    unsaved::UnsavedAssets,
};

/// Edits the view realm's terrain map.
#[derive(SystemParam)]
pub(crate) struct TerrainMapEdits<'w, 's> {
    viewpoint: Res<'w, Viewpoint>,
    terrain_maps: Query<'w, 's, &'static TerrainMap>,
    assets: ResMut<'w, Assets<TerrainMapAsset>>,
    unsaved: ResMut<'w, UnsavedAssets>,
    history: ResMut<'w, UndoStack>,
    /// Absent during play, which makes no edits.
    mode: Option<Res<'w, State<EditorMode>>>,
}

impl TerrainMapEdits<'_, '_> {
    /// The view realm's map.
    pub(crate) fn map(&self) -> Option<&TerrainMapAsset> {
        let terrain = self
            .viewpoint
            .realm
            .and_then(|e| self.terrain_maps.get(e).ok())?;
        self.assets.get(&terrain.handle)
    }

    /// Changes the view realm's map with `edit`, recorded in the history as `label`. An edit that
    /// returns false has refused, and leaves the map and the history as they were.
    pub(crate) fn edit(
        &mut self,
        label: &'static str,
        edit: impl FnOnce(&mut TerrainMapAsset) -> bool,
    ) {
        self.record(label, None, edit);
    }

    /// As [`Self::edit`], for a step of a drag: the edits of one `gesture` undo together. Returns
    /// whether the map changed.
    pub(crate) fn edit_in_gesture(
        &mut self,
        label: &'static str,
        gesture: u32,
        edit: impl FnOnce(&mut TerrainMapAsset) -> bool,
    ) -> bool {
        self.record(label, Some(gesture), edit)
    }

    fn record(
        &mut self,
        label: &'static str,
        gesture: Option<u32>,
        edit: impl FnOnce(&mut TerrainMapAsset) -> bool,
    ) -> bool {
        let Some(mode) = self.mode.as_ref().map(|mode| *mode.get()) else {
            return false;
        };
        let Some(terrain) = self
            .viewpoint
            .realm
            .and_then(|e| self.terrain_maps.get(e).ok())
        else {
            warn!("{label} did nothing: the view realm has no terrain map");
            return false;
        };
        let handle = terrain.handle.clone();
        let Some(before) = self.assets.get(&handle).cloned() else {
            return false;
        };
        let mut after = before.clone();
        if !edit(&mut after) {
            return false;
        }
        if let Some(mut map) = self.assets.get_mut(&handle) {
            *map = after;
        }
        self.unsaved.mark(&handle);
        self.history.push(
            mode,
            TerrainMapUndo {
                label,
                gesture,
                asset: handle.id(),
                map: before,
            },
        );
        true
    }
}

/// Puts back a terrain map as it was before an edit.
struct TerrainMapUndo {
    label: &'static str,
    /// The drag it was part of, if any.
    gesture: Option<u32>,
    asset: AssetId<TerrainMapAsset>,
    map: TerrainMapAsset,
}

impl UndoAction for TerrainMapUndo {
    fn apply(self: Box<Self>, world: &mut World) -> Box<dyn UndoAction> {
        let replaced = {
            let mut assets = world.resource_mut::<Assets<TerrainMapAsset>>();
            assets
                .get_mut(self.asset)
                .map(|mut current| std::mem::replace(&mut *current, self.map.clone()))
        };
        let Some(replaced) = replaced else {
            warn!("{} did nothing: the terrain map is gone", self.label);
            return self;
        };
        world.resource_mut::<UnsavedAssets>().mark(self.asset);
        Box::new(TerrainMapUndo {
            map: replaced,
            ..*self
        })
    }

    fn label(&self) -> Cow<'static, str> {
        self.label.into()
    }

    fn coalesces_into(&self, earlier: &dyn UndoAction) -> bool {
        (earlier as &dyn Any)
            .downcast_ref::<TerrainMapUndo>()
            .is_some_and(|earlier| {
                self.gesture.is_some()
                    && earlier.gesture == self.gesture
                    && earlier.asset == self.asset
            })
    }
}

#[cfg(test)]
mod tests {
    use bevy::{ecs::system::RunSystemOnce, state::app::StatesPlugin};
    use panoply_core::GameMode;

    use super::*;
    use crate::mode_selector::EditorModeSettings;

    #[test]
    fn a_gesture_undoes_whole_and_other_edits_alone() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(GameMode::Edit)
            .add_sub_state::<EditorMode>()
            .init_resource::<Viewpoint>()
            .init_resource::<Assets<TerrainMapAsset>>()
            .init_resource::<UnsavedAssets>()
            .init_resource::<UndoStack>()
            .init_resource::<EditorModeSettings>();
        app.update();
        let world = app.world_mut();
        let mut map = TerrainMapAsset::default();
        map.resize(IRect::new(0, 0, 4, 1));
        let handle = world.resource_mut::<Assets<TerrainMapAsset>>().add(map);
        let realm = world
            .spawn(TerrainMap {
                handle: handle.clone(),
            })
            .id();
        world.resource_mut::<Viewpoint>().realm = Some(realm);

        let paint = |world: &mut World, gesture: Option<u32>, x: i32| {
            world
                .run_system_once(move |mut edits: TerrainMapEdits| {
                    edits.record("Paint", gesture, |map| {
                        map.set_biome_at(IVec2::new(x, 0), 5)
                    })
                })
                .unwrap()
        };
        let biomes = |world: &World| {
            let maps = world.resource::<Assets<TerrainMapAsset>>();
            maps.get(&handle).unwrap().biomes.clone()
        };
        let undo = |world: &mut World| {
            world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
        };
        assert!(paint(world, None, 0));
        assert!(paint(world, None, 1));
        assert!(paint(world, Some(1), 2));
        assert!(!paint(world, Some(1), 2));
        assert!(paint(world, Some(1), 3));
        assert_eq!(biomes(world), [5, 5, 5, 5]);
        undo(world);
        assert_eq!(biomes(world), [5, 5, 0, 0]);
        undo(world);
        assert_eq!(biomes(world), [5, 0, 0, 0]);
    }
}
