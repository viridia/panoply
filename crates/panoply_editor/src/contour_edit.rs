//! Edits to the terrain contours, from terrain mode's tools. A contour belongs to every parcel that
//! uses it, in any realm, so an edit made through one parcel changes them all. Each edit changes
//! the contours table in memory, where the parcels rebuild from it at once, marks it unsaved for
//! the save button, and can be undone.

use std::{any::Any, borrow::Cow};

use bevy::{ecs::system::SystemParam, prelude::*};
use panoply_terrain::{TerrainContour, TerrainContoursHandle, TerrainContoursTableAsset};

use crate::{
    mode_selector::EditorMode,
    undo::{UndoAction, UndoStack},
    unsaved::UnsavedAssets,
};

/// Edits the contours table.
#[derive(SystemParam)]
pub(crate) struct ContourEdits<'w> {
    handle: Res<'w, TerrainContoursHandle>,
    tables: ResMut<'w, Assets<TerrainContoursTableAsset>>,
    unsaved: ResMut<'w, UnsavedAssets>,
    history: ResMut<'w, UndoStack>,
}

impl ContourEdits<'_> {
    /// Whether parcels of the contour `id` have ground.
    pub(crate) fn has_terrain(&self, id: u16) -> bool {
        self.tables
            .get(&self.handle.0)
            .is_some_and(|table| table.0.read().unwrap().get(id as usize).has_terrain)
    }

    /// Changes the contour `id` with `edit`, recorded in the history as `label`; the edits of one
    /// `gesture` undo together. Returns whether `edit` changed anything; if not, it is no edit.
    pub(crate) fn edit(
        &mut self,
        id: u16,
        label: &'static str,
        gesture: u32,
        edit: impl FnOnce(&mut TerrainContour),
    ) -> bool {
        let Some(table) = self.tables.get(&self.handle.0) else {
            return false;
        };
        let before = table.0.read().unwrap().get(id as usize).clone();
        let mut after = before.clone();
        edit(&mut after);
        if after == before {
            return false;
        }
        replace_contour(&mut self.tables, self.handle.0.id(), after);
        self.unsaved.mark(&self.handle.0);
        self.history.push(
            EditorMode::Terrain,
            ContourUndo {
                label,
                gesture,
                asset: self.handle.0.id(),
                contour: before,
            },
        );
        true
    }
}

/// Puts `contour` in the table in place of the one with its id, and returns that one.
fn replace_contour(
    tables: &mut Assets<TerrainContoursTableAsset>,
    asset: AssetId<TerrainContoursTableAsset>,
    contour: TerrainContour,
) -> Option<TerrainContour> {
    // `into_inner` reports the asset changed, which writing through its lock alone would not.
    let table = tables.get_mut(asset)?.into_inner();
    let mut table = table.0.write().unwrap();
    Some(std::mem::replace(table.get_mut(contour.id), contour))
}

/// Puts back a contour as it was before an edit.
struct ContourUndo {
    label: &'static str,
    gesture: u32,
    asset: AssetId<TerrainContoursTableAsset>,
    contour: TerrainContour,
}

impl UndoAction for ContourUndo {
    fn apply(self: Box<Self>, world: &mut World) -> Box<dyn UndoAction> {
        let mut tables = world.resource_mut::<Assets<TerrainContoursTableAsset>>();
        let Some(replaced) = replace_contour(&mut tables, self.asset, self.contour.clone()) else {
            warn!("{} did nothing: the contours are gone", self.label);
            return self;
        };
        world.resource_mut::<UnsavedAssets>().mark(self.asset);
        Box::new(ContourUndo {
            contour: replaced,
            ..*self
        })
    }

    fn label(&self) -> Cow<'static, str> {
        self.label.into()
    }

    fn coalesces_into(&self, earlier: &dyn UndoAction) -> bool {
        (earlier as &dyn Any)
            .downcast_ref::<ContourUndo>()
            .is_some_and(|earlier| {
                earlier.gesture == self.gesture && earlier.contour.id == self.contour.id
            })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, RwLock};

    use bevy::ecs::system::RunSystemOnce;
    use panoply_terrain::{FloraType, SquareArray, TerrainContoursTable, PARCEL_SIZE_U};

    use super::*;
    use crate::mode_selector::EditorModeSettings;

    fn world() -> World {
        let contour = TerrainContour {
            id: 0,
            height: SquareArray::new(PARCEL_SIZE_U + 1, 0),
            flora: SquareArray::new(PARCEL_SIZE_U, FloraType::None),
            has_water: false,
            has_terrain: true,
        };
        let mut tables = Assets::<TerrainContoursTableAsset>::default();
        let handle = tables.add(TerrainContoursTableAsset(Arc::new(RwLock::new(
            TerrainContoursTable::new(vec![contour]),
        ))));
        let mut world = World::new();
        world.insert_resource(tables);
        world.insert_resource(TerrainContoursHandle(handle));
        world.init_resource::<UnsavedAssets>();
        world.init_resource::<UndoStack>();
        world.init_resource::<EditorModeSettings>();
        world
    }

    /// Plants a tree in each of `cells` of contour 0, an edit each, all of one gesture; returns
    /// whether any was an edit.
    fn plant(world: &mut World, gesture: u32, cells: &'static [usize]) -> bool {
        world
            .run_system_once(move |mut edits: ContourEdits| {
                let mut changed = false;
                for &x in cells {
                    changed |= edits.edit(0, "Draw trees", gesture, |contour| {
                        contour.set_flora_at(x, 0, 0, FloraType::RandomTree);
                    });
                }
                changed
            })
            .unwrap()
    }

    /// The cells of contour 0's first row with a tree.
    fn trees(world: &World) -> Vec<usize> {
        let handle = &world.resource::<TerrainContoursHandle>().0;
        let tables = world.resource::<Assets<TerrainContoursTableAsset>>();
        let table = tables.get(handle).unwrap().0.read().unwrap();
        (0..PARCEL_SIZE_U)
            .filter(|&x| table.get(0).flora.get(x, 0) == FloraType::RandomTree)
            .collect()
    }

    fn undo(world: &mut World) {
        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
    }

    #[test]
    fn a_gesture_undoes_and_redoes_whole() {
        let mut world = world();
        plant(&mut world, 1, &[0, 1]);
        plant(&mut world, 2, &[5, 6, 7]);
        undo(&mut world);
        assert_eq!(trees(&world), [0, 1]);
        undo(&mut world);
        assert!(trees(&world).is_empty());
        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.redo(world));
        assert_eq!(trees(&world), [0, 1]);
    }

    #[test]
    fn an_edit_that_changes_nothing_is_not_recorded() {
        let mut world = world();
        assert!(plant(&mut world, 1, &[3]));
        assert!(!plant(&mut world, 2, &[3]));
        undo(&mut world);
        assert!(trees(&world).is_empty());
    }
}
