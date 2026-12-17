//! Edits to precincts, from scenery mode's placing tools. Each changes the precinct's asset in
//! memory, where the precinct's rebuild shows it at once, marks it unsaved for the save button, and
//! can be undone. A precinct with no file has no asset until its first edit, which makes one with
//! the precinct's path, and saving writes the file and lists it in the realm's precinct index.
//!
//! The editor holds every precinct it has edited: the precinct cache drops a precinct out of view,
//! and with it the last handle to its asset, which would take unsaved edits with it.

use std::borrow::Cow;

use bevy::{ecs::system::SystemParam, platform::collections::HashSet, prelude::*};
use panoply_core::Realm;
use panoply_precinct::{precinct_path, PrecinctAsset, SceneryInstanceId, TakenInstance};
use panoply_scenery::precinct::Precinct;

use crate::{
    mode_selector::EditorMode,
    undo::{UndoAction, UndoStack},
    unsaved::UnsavedAssets,
};

/// The precincts edited this session, held so they stay loaded.
#[derive(Resource, Default)]
pub(crate) struct EditedPrecincts(HashSet<Handle<PrecinctAsset>>);

impl EditedPrecincts {
    /// Keeps the precinct `handle` loaded, as one edited.
    pub(crate) fn hold(&mut self, handle: Handle<PrecinctAsset>) {
        self.0.insert(handle);
    }
}

pub struct PrecinctEditPlugin;

impl Plugin for PrecinctEditPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditedPrecincts>();
    }
}

/// Edits precinct assets.
#[derive(SystemParam)]
pub(crate) struct PrecinctEdits<'w, 's> {
    assets: ResMut<'w, Assets<PrecinctAsset>>,
    unsaved: ResMut<'w, UnsavedAssets>,
    history: ResMut<'w, UndoStack>,
    held: ResMut<'w, EditedPrecincts>,
    /// Absent during play, which makes no edits.
    mode: Option<Res<'w, State<EditorMode>>>,
    /// Absent in tests, which edit only precincts that have assets.
    server: Option<Res<'w, AssetServer>>,
    realms: Query<'w, 's, &'static Realm>,
    commands: Commands<'w, 's>,
}

impl PrecinctEdits<'_, '_> {
    /// The precinct's asset, if it has one yet.
    pub(crate) fn get(&self, precinct: &Precinct) -> Option<&PrecinctAsset> {
        precinct.asset_in(&self.assets)
    }

    /// Changes the precinct `handle` with `edit`, which returns the edit's name for the history,
    /// as "Place 6 walls", or `None` to refuse, leaving the precinct and the history as they were.
    pub(crate) fn edit(
        &mut self,
        handle: &Handle<PrecinctAsset>,
        edit: impl FnOnce(&mut PrecinctAsset) -> Option<Cow<'static, str>>,
    ) {
        self.edit_all(std::array::from_ref(handle), |assets| {
            let [asset] = assets;
            edit(asset)
        });
    }

    /// Changes the precinct `entity`, whose component is `precinct`, with `edit`, as
    /// [`edit`](Self::edit) does. A precinct with no file is given an asset, at the path of the
    /// file saving will write, if `edit` is not refused.
    pub(crate) fn edit_precinct(
        &mut self,
        entity: Entity,
        precinct: &Precinct,
        edit: impl FnOnce(&mut PrecinctAsset) -> Option<Cow<'static, str>>,
    ) {
        if let Some(handle) = &precinct.asset {
            self.edit(handle, edit);
            return;
        }
        let mut asset = PrecinctAsset::default();
        let Some(label) = edit(&mut asset) else {
            return;
        };
        let Some(handle) = self.give_asset(entity, precinct) else {
            return;
        };
        self.edit(&handle, move |new| {
            *new = asset;
            Some(label)
        });
    }

    /// The handle of the precinct `entity`'s asset, whose component is `precinct`: given one, at
    /// the path of the file saving will write, if it has no file. The asset is made by the first
    /// edit through the handle.
    pub(crate) fn asset_handle(
        &mut self,
        entity: Entity,
        precinct: &Precinct,
    ) -> Option<Handle<PrecinctAsset>> {
        match &precinct.asset {
            Some(handle) => Some(handle.clone()),
            None => self.give_asset(entity, precinct),
        }
    }

    /// Gives the precinct `entity`, which has no file, the handle of the asset its first edit
    /// makes.
    fn give_asset(&mut self, entity: Entity, precinct: &Precinct) -> Option<Handle<PrecinctAsset>> {
        let (Some(server), Ok(realm)) = (&self.server, self.realms.get(precinct.realm)) else {
            return None;
        };
        // The file is not there yet, so this load fails, and logs it, once.
        let handle: Handle<PrecinctAsset> =
            server.load(precinct_path(&realm.name, precinct.coords));
        let given = handle.clone();
        self.commands
            .entity(entity)
            .queue(move |mut entity: EntityWorldMut| {
                if let Some(mut precinct) = entity.get_mut::<Precinct>() {
                    precinct.asset = Some(given);
                }
            });
        Some(handle)
    }

    /// Changes the two precincts `a` and `b` together with `edit`, as one entry in the history,
    /// as [`edit`](Self::edit) changes one. Refused if they are the same precinct.
    pub(crate) fn edit_two(
        &mut self,
        a: &Handle<PrecinctAsset>,
        b: &Handle<PrecinctAsset>,
        edit: impl FnOnce(&mut PrecinctAsset, &mut PrecinctAsset) -> Option<Cow<'static, str>>,
    ) {
        if a == b {
            return;
        }
        self.edit_all(&[a.clone(), b.clone()], |assets| {
            let [a, b] = assets;
            edit(a, b)
        });
    }

    /// Moves the instance whose id is `iid` from the precinct `from` to `to`, keeping its key and
    /// label, to `position`, facing `facing` degrees: for scenery, relative to `to`, and for an
    /// actor, in the world. Returns its id in `to`, which numbers an instance with no key anew;
    /// `None` if the move was refused.
    pub(crate) fn move_instance(
        &mut self,
        from: &Handle<PrecinctAsset>,
        to: &Handle<PrecinctAsset>,
        iid: &SceneryInstanceId,
        position: Vec3,
        facing: f32,
    ) -> Option<SceneryInstanceId> {
        let mut moved = None;
        self.edit_two(from, to, |from, to| {
            let mut taken = from.take_instance(iid)?;
            match &mut taken {
                TakenInstance::Scenery { instance, .. } => {
                    instance.position = position;
                    instance.facing = facing;
                }
                TakenInstance::Actor(actor) => {
                    actor.position = position;
                    actor.facing = facing;
                }
            }
            moved = Some(to.insert_instance(taken));
            Some("Move instance to another precinct".into())
        });
        moved
    }

    /// Changes the precincts `handles` with `edit`, given their assets in the same order.
    fn edit_all<const N: usize>(
        &mut self,
        handles: &[Handle<PrecinctAsset>; N],
        edit: impl FnOnce(&mut [PrecinctAsset; N]) -> Option<Cow<'static, str>>,
    ) {
        let Some(mode) = self.mode.as_ref().map(|mode| *mode.get()) else {
            return;
        };
        let before = handles
            .each_ref()
            .map(|handle| self.assets.get(handle).cloned().unwrap_or_default());
        let mut after = before.clone();
        let Some(label) = edit(&mut after) else {
            return;
        };
        let changes = handles.iter().cloned().zip(before).zip(after);
        let changes = changes.map(|((handle, before), after)| (handle, before, after));
        self.commit(mode, label, changes.collect());
    }

    /// Changes each of `precincts`, an entity and its component, with `edit`, which returns whether
    /// it changed the one given: together one entry in the history, named `label`, or none if it
    /// changed none. One with no file is given an asset, as [`edit_precinct`](Self::edit_precinct)
    /// gives it, only if it was changed.
    pub(crate) fn edit_precincts(
        &mut self,
        precincts: &[(Entity, &Precinct)],
        label: Cow<'static, str>,
        mut edit: impl FnMut(&Precinct, &mut PrecinctAsset) -> bool,
    ) {
        let Some(mode) = self.mode.as_ref().map(|mode| *mode.get()) else {
            return;
        };
        let mut changes = Vec::new();
        for &(entity, precinct) in precincts {
            let before = self.get(precinct).cloned().unwrap_or_default();
            let mut after = before.clone();
            if !edit(precinct, &mut after) {
                continue;
            }
            let Some(handle) = self.asset_handle(entity, precinct) else {
                return;
            };
            changes.push((handle, before, after));
        }
        if !changes.is_empty() {
            self.commit(mode, label, changes);
        }
    }

    /// Puts in each precinct's asset as it is after an edit, given with what it was before, and
    /// records the edit.
    fn commit(
        &mut self,
        mode: EditorMode,
        label: Cow<'static, str>,
        changes: Vec<(Handle<PrecinctAsset>, PrecinctAsset, PrecinctAsset)>,
    ) {
        let mut precincts = Vec::new();
        for (handle, before, after) in changes {
            if let Err(error) = self.assets.insert(&handle, after) {
                warn!("{label} did nothing: {error}");
                return;
            }
            precincts.push((handle.id(), before));
            self.unsaved.mark(&handle);
            self.held.0.insert(handle);
        }
        info!("{label}");
        self.history.push(mode, PrecinctUndo { label, precincts });
    }
}

/// Puts back precincts as they were before an edit.
struct PrecinctUndo {
    label: Cow<'static, str>,
    precincts: Vec<(AssetId<PrecinctAsset>, PrecinctAsset)>,
}

impl UndoAction for PrecinctUndo {
    fn apply(self: Box<Self>, world: &mut World) -> Box<dyn UndoAction> {
        let PrecinctUndo { label, precincts } = *self;
        let mut assets = world.resource_mut::<Assets<PrecinctAsset>>();
        if precincts.iter().any(|(id, _)| !assets.contains(*id)) {
            warn!("{label} did nothing: the precinct is gone");
            return Box::new(PrecinctUndo { label, precincts });
        }
        let precincts: Vec<_> = precincts
            .into_iter()
            .map(|(id, precinct)| {
                let mut current = assets.get_mut(id).unwrap();
                (id, std::mem::replace(&mut *current, precinct))
            })
            .collect();
        let mut unsaved = world.resource_mut::<UnsavedAssets>();
        for (id, _) in &precincts {
            unsaved.mark(*id);
        }
        Box::new(PrecinctUndo { label, precincts })
    }

    fn label(&self) -> Cow<'static, str> {
        self.label.clone()
    }
}

#[cfg(test)]
mod tests {
    use bevy::{camera::visibility::RenderLayers, ecs::system::RunSystemOnce};
    use panoply_scenery::fill_terrain_effect;
    use rapier3d::prelude::RigidBodyHandle;

    use super::*;
    use crate::mode_selector::EditorModeSettings;

    /// An effect drawn across the edge between two precincts undoes in both at once, and a precinct
    /// it does not reach is not edited.
    #[test]
    fn an_edit_of_several_precincts_undoes_whole() {
        let mut world = World::new();
        world.init_resource::<Assets<PrecinctAsset>>();
        world.init_resource::<UnsavedAssets>();
        world.init_resource::<UndoStack>();
        world.init_resource::<EditedPrecincts>();
        world.init_resource::<EditorModeSettings>();
        world.insert_resource(State::new(EditorMode::Scenery));
        let handles = [0, 1, 2].map(|x| {
            let handle = world
                .resource_mut::<Assets<PrecinctAsset>>()
                .add(PrecinctAsset::default());
            world.spawn(Precinct {
                realm: Entity::PLACEHOLDER,
                render_layer: RenderLayers::none(),
                coords: IVec2::new(x, 0),
                visible: true,
                asset: Some(handle.clone()),
                physics: RigidBodyHandle::invalid(),
            });
            handle
        });
        let drawn = |world: &World| {
            let assets = world.resource::<Assets<PrecinctAsset>>();
            handles
                .each_ref()
                .map(|handle| assets.get(handle).unwrap().terrain_fx.is_some())
        };

        world
            .run_system_once(
                |precincts: Query<(Entity, &Precinct)>, mut edits: PrecinctEdits| {
                    let precincts: Vec<_> = precincts.iter().collect();
                    let cells = IRect::new(60, 5, 68, 7);
                    edits.edit_precincts(&precincts, "Draw Road".into(), |precinct, asset| {
                        fill_terrain_effect(asset, precinct.coords, cells, Some("effects#Road"))
                    });
                },
            )
            .unwrap();
        assert_eq!(drawn(&world), [true, true, false]);
        assert_eq!(world.resource::<EditedPrecincts>().0.len(), 2);
        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
        assert_eq!(drawn(&world), [false; 3]);
        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.redo(world));
        assert_eq!(drawn(&world), [true, true, false]);
    }
}
