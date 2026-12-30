use bevy::{
    ecs::system::SystemParam, platform::collections::HashMap, prelude::*,
    world_serialization::WorldAssetRoot,
};

use panoply_core::Realm;

use crate::{
    floor_mesh::ComputeFloorMeshTask,
    floor_region::{RebuildFloorAspects, RebuildFloorMaterials, RebuildFloorMesh},
    precinct::{Precinct, PrecinctKey, ReadPrecinctData},
    precinct_cache::{PrecinctCache, PrecinctIndices},
    scenery_element::{
        SceneryElement, SceneryElementMesh, SceneryElementRebuildAspects,
        SceneryElementRebuildColliders, SceneryElementRebuildModels,
    },
    terrain_fx_map::RebuildTerrainFxVertexAttrs,
    PRECINCT_SIZE_F,
};

/// Scenery work still to do: realms' precinct indices and precinct assets loading, precincts,
/// elements and floors not yet built, and element scenes waiting for their frame budget. For
/// readiness checks, such as the editor's `ViewReady` and actors' footprints, and the readiness
/// survey. A precinct with no file has no asset, and counts as done.
#[derive(SystemParam)]
pub struct SceneryPending<'w, 's> {
    server: Res<'w, AssetServer>,
    precincts: Query<'w, 's, (Entity, &'static Precinct)>,
    read: Query<'w, 's, Entity, With<ReadPrecinctData>>,
    fx: Query<'w, 's, Entity, With<RebuildTerrainFxVertexAttrs>>,
    aspects: Query<'w, 's, (Entity, &'static SceneryElement), With<SceneryElementRebuildAspects>>,
    models: Query<
        'w,
        's,
        Entity,
        Or<(
            With<SceneryElementRebuildModels>,
            With<SceneryElementRebuildColliders>,
        )>,
    >,
    #[allow(clippy::type_complexity)]
    floors: Query<
        'w,
        's,
        Entity,
        Or<(
            With<RebuildFloorAspects>,
            With<RebuildFloorMesh>,
            With<ComputeFloorMeshTask>,
            With<RebuildFloorMaterials>,
        )>,
    >,
    scenes: Query<'w, 's, Entity, (With<SceneryElementMesh>, Without<WorldAssetRoot>)>,
    parents: Query<'w, 's, &'static ChildOf>,
    realms: Query<'w, 's, &'static Realm>,
    cache: Res<'w, PrecinctCache>,
    indices: Res<'w, PrecinctIndices>,
}

/// One precinct's state, for the readiness survey.
pub struct PrecinctStatus {
    pub realm: Entity,
    pub coords: IVec2,
    /// The asset's load state, as `Debug` prints it (`Loaded`, `Failed(..)`, ...), or `NoFile`.
    pub asset: String,
    /// What is still to do: `read` and `fx` on the precinct itself, then counts of what under it
    /// waits: `aspects:<n>` and `models:<n>` (elements' models or colliders), `floors:<n>`,
    /// `scenes:<n>`.
    pub pending: Vec<String>,
}

impl SceneryPending<'_, '_> {
    /// Names the first kind of work still pending, or `None` when there is none.
    pub fn waiting_on(&self) -> Option<&'static str> {
        if self
            .indices
            .0
            .values()
            .any(|index| self.server.load_state(index).is_loading())
        {
            Some("precinct indices")
        } else if self
            .precincts
            .iter()
            .any(|(_, precinct)| self.loading(precinct))
        {
            Some("precinct assets")
        } else if !self.read.is_empty() || !self.fx.is_empty() {
            Some("precincts")
        } else if self.awaiting_aspects().next().is_some() || !self.models.is_empty() {
            Some("scenery elements")
        } else if !self.floors.is_empty() {
            Some("floors")
        } else if !self.scenes.is_empty() {
            Some("scenery scenes")
        } else {
            None
        }
    }

    /// Names what keeps the colliders under `area` (world x and z, in meters) in `realm` from being
    /// built: a precinct there not loaded, since the precinct cache evicts precincts with their
    /// colliders, its asset still loading, or work on it or on its elements' aspects and colliders
    /// or its floors still to do. Outside the realm's precinct bounds there is no scenery to wait
    /// for. `None` when it is all built, for physics on that ground, such as an actor's footprint.
    pub fn area_waiting(&self, realm: Entity, area: Rect) -> Option<&'static str> {
        let Ok(bounds) = self.realms.get(realm).map(|realm| realm.precinct_bounds) else {
            return None;
        };
        let min = (area.min / PRECINCT_SIZE_F).floor().as_ivec2();
        let max = (area.max / PRECINCT_SIZE_F).floor().as_ivec2();
        let area = bounds.intersect(IRect::from_corners(min, max + IVec2::ONE));
        let mut precincts = Vec::new();
        for z in area.min.y..area.max.y {
            for x in area.min.x..area.max.x {
                let Some(entity) = self.cache.peek(&PrecinctKey { realm, x, z }) else {
                    return Some("precincts not loaded");
                };
                let Ok((_, precinct)) = self.precincts.get(entity) else {
                    return Some("precincts not loaded");
                };
                if self.loading(precinct) {
                    return Some("precinct assets");
                }
                if self.read.contains(entity) || self.fx.contains(entity) {
                    return Some("precincts");
                }
                precincts.push(entity);
            }
        }
        let building = self
            .awaiting_aspects()
            .chain(&self.models)
            .chain(&self.floors);
        for entity in building {
            if self
                .precinct_of(entity)
                .is_some_and(|precinct| precincts.contains(&precinct))
            {
                return Some("scenery elements");
            }
        }
        None
    }

    /// Every loaded precinct and what it, and what it owns, still waits on.
    pub fn survey(&self) -> Vec<PrecinctStatus> {
        // Elements are a precinct's children, floors its grandchildren (under a tier), and element
        // scenes children of elements.
        let mut counts = HashMap::<(Entity, &'static str), usize>::new();
        let stages: [(&'static str, Vec<Entity>); 4] = [
            ("aspects", self.awaiting_aspects().collect()),
            ("models", self.models.iter().collect()),
            ("floors", self.floors.iter().collect()),
            ("scenes", self.scenes.iter().collect()),
        ];
        for (code, entities) in &stages {
            for entity in entities {
                if let Some(precinct) = self.precinct_of(*entity) {
                    *counts.entry((precinct, code)).or_default() += 1;
                }
            }
        }
        self.precincts
            .iter()
            .map(|(entity, precinct)| {
                let mut pending: Vec<String> = [
                    ("read", self.read.contains(entity)),
                    ("fx", self.fx.contains(entity)),
                ]
                .into_iter()
                .filter(|(_, pending)| *pending)
                .map(|(code, _)| code.to_string())
                .collect();
                for (code, _) in &stages {
                    if let Some(count) = counts.get(&(entity, *code)) {
                        pending.push(format!("{code}:{count}"));
                    }
                }
                PrecinctStatus {
                    realm: precinct.realm,
                    coords: precinct.coords,
                    asset: precinct.asset.as_ref().map_or_else(
                        || "NoFile".to_string(),
                        |asset| format!("{:?}", self.server.load_state(asset)),
                    ),
                    pending,
                }
            })
            .collect()
    }

    /// Elements whose aspects are yet to be applied, but for one whose exemplar failed to load. That
    /// one stays marked, to be built once its file is corrected, and would hold its precinct till
    /// then.
    fn awaiting_aspects(&self) -> impl Iterator<Item = Entity> + '_ {
        self.aspects
            .iter()
            .filter(|(_, element)| !self.server.load_state(&element.exemplar).is_failed())
            .map(|(entity, _)| entity)
    }

    /// Whether the precinct's asset is still loading.
    fn loading(&self, precinct: &Precinct) -> bool {
        precinct
            .asset
            .as_ref()
            .is_some_and(|asset| self.server.load_state(asset).is_loading())
    }

    /// The precinct an entity belongs to, up to three levels up.
    fn precinct_of(&self, entity: Entity) -> Option<Entity> {
        let mut current = entity;
        for _ in 0..3 {
            current = self.parents.get(current).ok()?.parent();
            if self.precincts.contains(current) {
                return Some(current);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use panoply_exemplar::Exemplar;

    use super::*;

    #[test]
    fn an_element_whose_exemplar_failed_holds_nothing_and_stays_marked() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Exemplar>()
            .insert_resource(PrecinctCache::new())
            .init_resource::<PrecinctIndices>();
        let server = app.world().resource::<AssetServer>().clone();
        let exemplar: Handle<Exemplar> = server.load("no-such-file.exem.json#Missing");
        let element = SceneryElement {
            exemplar: exemplar.clone(),
            ..default()
        };
        let element = app
            .world_mut()
            .spawn((element, SceneryElementRebuildAspects))
            .id();
        let waiting_on = |app: &mut App| {
            let wait = |pending: SceneryPending| pending.waiting_on();
            app.world_mut().run_system_once(wait).unwrap()
        };
        assert_eq!(waiting_on(&mut app), Some("scenery elements"));

        for _ in 0..1000 {
            app.update();
            if server.load_state(&exemplar).is_failed() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(server.load_state(&exemplar).is_failed());
        assert_eq!(waiting_on(&mut app), None);
        assert!(app
            .world()
            .get::<SceneryElementRebuildAspects>(element)
            .is_some());
    }
}
