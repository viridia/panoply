use bevy::platform::collections::{HashMap, HashSet};
use bevy::{asset::AssetPath, ecs::system::SystemParam, prelude::*};
use panoply_saga::FormulaRef;
use std::sync::Arc;

use crate::InstanceKind;

/// Defines a prototype for instantiating a game object. A clone shares its aspects; one changed
/// through [`aspect_mut`](crate::aspect_mut) is copied first.
#[derive(TypePath, Clone)]
pub struct ExemplarData {
    /// What this exemplar's instances are, if its file says.
    pub kind: Option<InstanceKind>,

    /// Optional human-readable display name.
    pub display_name: Option<String>,

    /// List of alternate names for loading this exemplar, used when migrating a exemplar
    /// from an old name to a new one.
    pub alias: Vec<String>,

    /// List of aspects that this exemplar has.
    pub aspects: Vec<Arc<dyn crate::Aspect>>,

    /// Inherited prototype for this exemplar.
    pub extends: Option<Handle<Exemplar>>,

    /// Only extended, never placed: the editor leaves it out of the exemplars to place. Not
    /// inherited.
    pub is_abstract: bool,

    /// The formulas written in this exemplar's aspects, checked once its chain has loaded.
    pub(crate) formulas: Vec<FormulaRef>,
}

impl ExemplarData {
    /// An exemplar of `kind` with `aspects`, extending nothing, as a test builds one rather than
    /// loading a file.
    pub fn new(kind: InstanceKind, aspects: Vec<Arc<dyn crate::Aspect>>) -> Self {
        Self {
            kind: Some(kind),
            display_name: None,
            alias: Vec::new(),
            aspects,
            extends: None,
            is_abstract: false,
            formulas: Vec::new(),
        }
    }
}

/// An exemplar is like a blueprint or template for an entity.
#[derive(TypePath, Asset)]
pub struct Exemplar(pub Arc<ExemplarData>);

impl Exemplar {
    /// The nearest display name up `exemplar`'s chain, among the exemplars loaded.
    pub fn display_name_of(
        exemplars: &Assets<Exemplar>,
        exemplar: &Handle<Exemplar>,
    ) -> Option<String> {
        Self::chain(exemplars, exemplar.id())
            .into_iter()
            .find_map(|(_, data)| data.display_name.clone())
    }

    /// Changes the exemplar `id` through `change`, which gets a copy of its data, and keeps the
    /// copy only if `change` succeeds. The data is shared, with the exemplar's aliases and with
    /// instances being realized, so it is never changed in place; every exemplar that shared it
    /// gets the copy, so aliases follow.
    pub fn edit<R>(
        exemplars: &mut Assets<Exemplar>,
        id: AssetId<Exemplar>,
        change: impl FnOnce(&mut ExemplarData) -> Result<R, BevyError>,
    ) -> Result<R, BevyError> {
        let old = exemplars
            .get(id)
            .ok_or("the exemplar is not loaded")?
            .0
            .clone();
        let mut data = (*old).clone();
        let result = change(&mut data)?;
        let new = Arc::new(data);
        let sharing: Vec<AssetId<Exemplar>> = exemplars
            .iter()
            .filter(|(_, exemplar)| Arc::ptr_eq(&exemplar.0, &old))
            .map(|(id, _)| id)
            .collect();
        for id in sharing {
            if let Some(mut exemplar) = exemplars.get_mut(id) {
                exemplar.0 = new.clone();
            }
        }
        Ok(result)
    }

    /// `exemplar` and those it extends, nearest first, each with its id, as far as they are
    /// loaded. A cycle ends the chain where it would repeat.
    pub fn chain(
        exemplars: &Assets<Exemplar>,
        exemplar: AssetId<Exemplar>,
    ) -> Vec<(AssetId<Exemplar>, &ExemplarData)> {
        Self::walk(exemplars, exemplar).0
    }

    /// [`Exemplar::chain`], and why it ended.
    fn walk(
        exemplars: &Assets<Exemplar>,
        exemplar: AssetId<Exemplar>,
    ) -> (Vec<(AssetId<Exemplar>, &ExemplarData)>, ChainEnd) {
        let mut chain: Vec<(AssetId<Exemplar>, &ExemplarData)> = Vec::new();
        let mut next = Some(exemplar);
        while let Some(id) = next {
            if chain.iter().any(|(seen, _)| *seen == id) {
                return (chain, ChainEnd::Cycle(id));
            }
            let Some(data) = exemplars.get(id) else {
                return (chain, ChainEnd::Unloaded(id));
            };
            chain.push((id, &data.0));
            next = data.0.extends.as_ref().map(Handle::id);
        }
        (chain, ChainEnd::Root)
    }

    /// Whether instances of `exemplar` can be given its aspects: it has loaded, and no exemplar
    /// along its chain is still loading, whose aspects they would never get. One that failed to
    /// load is not waited for. Not `is_loaded_with_dependencies`, which never comes true for a
    /// cycle or a failed base.
    pub fn is_ready(
        exemplars: &Assets<Exemplar>,
        server: &AssetServer,
        exemplar: &Handle<Exemplar>,
    ) -> bool {
        server.load_state(exemplar).is_loaded()
            && match Self::walk(exemplars, exemplar.id()).1 {
                ChainEnd::Unloaded(id) => !server.load_state(id).is_loading(),
                ChainEnd::Root | ChainEnd::Cycle(_) => true,
            }
    }

    /// The nearest exemplar along `exemplar`'s chain that says its kind, if that is not the kind
    /// `exemplar` says it is, with that other kind. An exemplar that says none inherits it.
    fn extends_other_kind(
        exemplars: &Assets<Exemplar>,
        exemplar: AssetId<Exemplar>,
    ) -> Option<(AssetId<Exemplar>, InstanceKind)> {
        let kind = exemplars.get(exemplar)?.0.kind?;
        Self::chain(exemplars, exemplar)
            .into_iter()
            .skip(1)
            .find_map(|(id, data)| Some((id, data.kind?)))
            .filter(|(_, other)| *other != kind)
    }

    /// Whether `id` is `exemplar` or along its inheritance chain, as far as that is loaded.
    pub fn chain_contains(
        exemplars: &Assets<Exemplar>,
        exemplar: AssetId<Exemplar>,
        id: AssetId<Exemplar>,
    ) -> bool {
        Self::chain(exemplars, exemplar)
            .iter()
            .any(|(along, _)| *along == id)
    }

    /// The aspect of type `T` that an instance of `exemplar` would get, the nearest along its
    /// inheritance chain, read without spawning an instance.
    pub fn find_aspect<T: crate::Aspect>(
        exemplars: &Assets<Exemplar>,
        exemplar: impl Into<AssetId<Exemplar>>,
    ) -> Option<&T> {
        Self::chain(exemplars, exemplar.into())
            .into_iter()
            .flat_map(|(_, data)| &data.aspects)
            .find_map(|aspect| aspect.as_reflect().downcast_ref::<T>())
    }

    /// Whether an instance of `exemplar` would get an aspect that has state
    /// ([`Aspect::has_state`](crate::Aspect::has_state)), from it or along its chain.
    pub fn has_state(exemplars: &Assets<Exemplar>, exemplar: AssetId<Exemplar>) -> bool {
        Self::chain(exemplars, exemplar)
            .into_iter()
            .flat_map(|(_, data)| &data.aspects)
            .any(|aspect| aspect.has_state())
    }

    /// Whether an instance of `exemplar` would get the aspect whose key is `aspect`, from it or
    /// along its inheritance chain, or as one an aspect there requires (D121). Only a direct
    /// requirement counts, not one a required aspect requires in turn.
    pub fn has_aspect(exemplars: &Assets<Exemplar>, exemplar: &ExemplarData, aspect: &str) -> bool {
        let bases = exemplar
            .extends
            .iter()
            .flat_map(|base| Self::chain(exemplars, base.id()))
            .map(|(_, data)| data);
        std::iter::once(exemplar)
            .chain(bases)
            .flat_map(|data| &data.aspects)
            .any(|a| a.key() == aspect || a.requires().iter().any(|required| **required == *aspect))
    }
}

/// Why a walk up `extends` ended.
#[derive(Debug, PartialEq)]
enum ChainEnd {
    /// The last exemplar extends nothing.
    Root,
    /// This one is extended, but is not loaded.
    Unloaded(AssetId<Exemplar>),
    /// This one, already in the chain, is extended again.
    Cycle(AssetId<Exemplar>),
}

/// Finds the instances whose exemplar changed.
#[derive(SystemParam)]
pub struct ChangedExemplars<'w, 's> {
    events: MessageReader<'w, 's, AssetEvent<Exemplar>>,
    exemplars: Res<'w, Assets<Exemplar>>,
}

impl ChangedExemplars<'_, '_> {
    /// Those of `instances`, each with its exemplar, whose exemplar, or one it extends, changed
    /// since this system last asked: edited, or reloaded from its file.
    pub fn instances<'a>(
        &mut self,
        instances: impl IntoIterator<Item = (Entity, &'a Handle<Exemplar>)>,
    ) -> Vec<Entity> {
        let changed: HashSet<AssetId<Exemplar>> = self
            .events
            .read()
            .filter_map(|event| match event {
                AssetEvent::Modified { id } => Some(*id),
                _ => None,
            })
            .collect();
        if changed.is_empty() {
            return Vec::new();
        }
        instances
            .into_iter()
            .filter(|(_, exemplar)| {
                Exemplar::chain(&self.exemplars, exemplar.id())
                    .iter()
                    .any(|(id, _)| changed.contains(id))
            })
            .map(|(entity, _)| entity)
            .collect()
    }
}

/// Reports each cycle of exemplars extending each other, in one file or across several, as the last
/// of them loads or is changed. `LoadedWithDependencies` never comes for one.
pub(crate) fn check_extends_cycles(
    mut events: MessageReader<AssetEvent<Exemplar>>,
    exemplars: Res<Assets<Exemplar>>,
    server: Res<AssetServer>,
) {
    let touched = events.read().filter_map(|event| match event {
        AssetEvent::Added { id } | AssetEvent::Modified { id } => Some(*id),
        _ => None,
    });
    for cycle in extends_cycles(&exemplars, touched) {
        let paths: Vec<String> = cycle
            .iter()
            .chain(cycle.first())
            .map(|&id| path_or_id(&server, id))
            .collect();
        error!("Exemplars extend each other: {}", paths.join(" extends "));
    }
}

/// The cycles that `touched` are on, each once. An exemplar that only leads into a cycle is left
/// out, since whichever closed the cycle is on it.
fn extends_cycles(
    exemplars: &Assets<Exemplar>,
    touched: impl IntoIterator<Item = AssetId<Exemplar>>,
) -> Vec<Vec<AssetId<Exemplar>>> {
    let mut cycles: Vec<Vec<AssetId<Exemplar>>> = Vec::new();
    for id in touched {
        if cycles.iter().any(|cycle| cycle.contains(&id)) {
            continue;
        }
        let (chain, end) = Exemplar::walk(exemplars, id);
        if end == ChainEnd::Cycle(id) {
            cycles.push(chain.into_iter().map(|(id, _)| id).collect());
        }
    }
    cycles
}

/// An exemplar's path, for a message, or its id if it has none.
fn path_or_id(server: &AssetServer, id: AssetId<Exemplar>) -> String {
    server
        .get_path(id)
        .map_or_else(|| id.to_string(), |path| path.to_string())
}

/// Reports each exemplar extending one of another kind, as a wall extending a fixture, once it and
/// its chain have loaded.
pub(crate) fn check_extended_kinds(
    mut events: MessageReader<AssetEvent<Exemplar>>,
    exemplars: Res<Assets<Exemplar>>,
    server: Res<AssetServer>,
) {
    for event in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = event else {
            continue;
        };
        if let Some((base, kind)) = Exemplar::extends_other_kind(&exemplars, *id) {
            error!(
                "{}: extends {}, which is of another kind, {kind}",
                path_or_id(&server, *id),
                path_or_id(&server, base)
            );
        }
    }
}

/// An asset that stores multiple exemplars.
#[derive(TypePath, Asset)]
pub struct ExemplarCatalog {
    /// Every exemplar in the catalog by label, aliases included.
    pub(crate) entries: HashMap<String, Handle<Exemplar>>,

    /// Each exemplar's data as loaded, by its own name, aliases left out. An edit replaces an
    /// exemplar's data rather than changing it, so this stays as the file says; saving compares
    /// it with the exemplar's data now to find what was edited.
    pub(crate) loaded: Vec<(String, Arc<ExemplarData>)>,

    /// The exemplars put in since the file loaded ([`ExemplarCatalog::add`]), in order, which
    /// saving writes into the file whole.
    pub(crate) added: Vec<String>,
}

impl ExemplarCatalog {
    /// Every label the catalog holds, aliases included: the names a new exemplar may not take.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Puts `data` into the catalog at `path` as the exemplar `name`, under the path `path#name`,
    /// as though the file had held it all along: the label reads as loaded from the next frame, so
    /// a later request for it finds it rather than reloading the catalog. The catalog holds its
    /// handle, so it stays loaded.
    pub fn add(
        &mut self,
        server: &AssetServer,
        path: &AssetPath,
        name: &str,
        data: Arc<ExemplarData>,
    ) -> Handle<Exemplar> {
        let handle = server.add_with_path(
            path.clone_owned().with_label(name.to_owned()),
            Exemplar(data),
        );
        self.entries.insert(name.to_owned(), handle.clone());
        self.added.push(name.to_owned());
        handle
    }

    /// Takes the exemplar `name` and its aliases out of the catalog, returning its data, which
    /// [`ExemplarCatalog::add`] puts back. Its asset goes once nothing else holds its handle.
    pub fn remove(
        &mut self,
        exemplars: &Assets<Exemplar>,
        name: &str,
    ) -> Option<Arc<ExemplarData>> {
        let data = exemplars.get(self.entries.get(name)?)?.0.clone();
        self.entries.remove(name);
        self.added.retain(|added| added != name);
        for alias in &data.alias {
            self.entries.remove(alias);
        }
        Some(data)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::{aspect_mut, NativeAspect};

    #[derive(Component, Reflect, Clone, Default)]
    struct Height(f32);

    impl NativeAspect for Height {
        type Config = Self;
        const KINDS: &'static [InstanceKind] = &InstanceKind::ALL;
    }

    fn data(height: f32, extends: Option<Handle<Exemplar>>) -> ExemplarData {
        ExemplarData {
            kind: None,
            display_name: None,
            alias: Vec::new(),
            aspects: vec![Arc::new(Height(height))],
            extends,
            is_abstract: false,
            formulas: Vec::new(),
        }
    }

    fn height(exemplars: &Assets<Exemplar>, id: AssetId<Exemplar>) -> f32 {
        let aspect = exemplars.get(id).unwrap().0.aspects[0].as_reflect();
        aspect.downcast_ref::<Height>().unwrap().0
    }

    fn set_height(data: &mut ExemplarData, value: f32) {
        let aspect = aspect_mut(&mut data.aspects[0]).as_reflect_mut();
        aspect.downcast_mut::<Height>().unwrap().0 = value;
    }

    #[test]
    fn an_edit_reaches_the_exemplars_aliases() {
        let mut exemplars = Assets::<Exemplar>::default();
        let shared = Arc::new(data(1., None));
        let exemplar = exemplars.add(Exemplar(shared.clone())).id();
        let alias = exemplars.add(Exemplar(shared)).id();
        let other = exemplars.add(Exemplar(Arc::new(data(1., None)))).id();

        Exemplar::edit(&mut exemplars, exemplar, |data| {
            set_height(data, 2.);
            Ok(())
        })
        .unwrap();
        assert_eq!(height(&exemplars, exemplar), 2.);
        assert_eq!(height(&exemplars, alias), 2.);
        assert_eq!(height(&exemplars, other), 1.);
    }

    #[test]
    fn a_failed_edit_changes_nothing() {
        let mut exemplars = Assets::<Exemplar>::default();
        let exemplar = exemplars.add(Exemplar(Arc::new(data(1., None)))).id();
        let result = Exemplar::edit(&mut exemplars, exemplar, |data| {
            set_height(data, 2.);
            Err::<(), _>("refused".into())
        });
        assert!(result.is_err());
        assert_eq!(height(&exemplars, exemplar), 1.);
    }

    #[test]
    fn a_chain_contains_its_ancestors_only() {
        let mut exemplars = Assets::<Exemplar>::default();
        let base = exemplars.add(Exemplar(Arc::new(data(1., None))));
        let child = exemplars.add(Exemplar(Arc::new(data(1., Some(base.clone())))));
        let other = exemplars.add(Exemplar(Arc::new(data(1., None))));
        assert!(Exemplar::chain_contains(&exemplars, child.id(), base.id()));
        assert!(Exemplar::chain_contains(&exemplars, child.id(), child.id()));
        assert!(!Exemplar::chain_contains(&exemplars, base.id(), child.id()));
        assert!(!Exemplar::chain_contains(
            &exemplars,
            child.id(),
            other.id()
        ));
    }

    /// A kind is compared with the nearest one said along the chain, past exemplars that say none.
    #[test]
    fn an_exemplar_extends_its_own_kind_only() {
        let mut exemplars = Assets::<Exemplar>::default();
        let mut add = |kind, extends| {
            let mut data = data(1., extends);
            data.kind = kind;
            exemplars.add(Exemplar(Arc::new(data)))
        };
        let base = add(Some(InstanceKind::Fixture), None);
        let silent = add(None, Some(base.clone()));
        let chest = add(Some(InstanceKind::Fixture), Some(silent.clone()));
        let wall = add(Some(InstanceKind::Wall), Some(silent.clone()));
        let other_kind =
            |exemplar: &Handle<Exemplar>| Exemplar::extends_other_kind(&exemplars, exemplar.id());
        assert_eq!(other_kind(&base), None);
        assert_eq!(other_kind(&silent), None);
        assert_eq!(other_kind(&chest), None);
        assert_eq!(other_kind(&wall), Some((base.id(), InstanceKind::Fixture)));
    }

    /// A chain runs from the exemplar to its farthest ancestor, and stops where a cycle repeats.
    #[test]
    fn a_chain_is_nearest_first_and_ends_at_a_cycle() {
        let mut exemplars = Assets::<Exemplar>::default();
        let base = exemplars.add(Exemplar(Arc::new(data(1., None))));
        let child = exemplars.add(Exemplar(Arc::new(data(2., Some(base.clone())))));
        let heights = |exemplars: &Assets<Exemplar>, id| -> Vec<f32> {
            Exemplar::chain(exemplars, id)
                .iter()
                .map(|(id, _)| height(exemplars, *id))
                .collect()
        };
        assert_eq!(heights(&exemplars, child.id()), [2., 1.]);
        Exemplar::edit(&mut exemplars, base.id(), |data| {
            data.extends = Some(child.clone());
            Ok(())
        })
        .unwrap();
        assert_eq!(heights(&exemplars, child.id()), [2., 1.]);
    }

    /// A cycle is found from any exemplar on it, once, and not from one that leads into it.
    #[test]
    fn a_cycle_is_found_once() {
        let mut exemplars = Assets::<Exemplar>::default();
        let base = exemplars.add(Exemplar(Arc::new(data(1., None))));
        let child = exemplars.add(Exemplar(Arc::new(data(2., Some(base.clone())))));
        let outside = exemplars.add(Exemplar(Arc::new(data(3., Some(child.clone())))));
        let all = [outside.id(), child.id(), base.id()];
        assert!(extends_cycles(&exemplars, all).is_empty());
        Exemplar::edit(&mut exemplars, base.id(), |data| {
            data.extends = Some(child.clone());
            Ok(())
        })
        .unwrap();
        assert_eq!(
            extends_cycles(&exemplars, all),
            [[child.id(), base.id()].to_vec()]
        );
        assert!(extends_cycles(&exemplars, [outside.id()]).is_empty());
    }

    /// An exemplar waits for a base that is still loading, and not for one that failed.
    #[test]
    fn an_exemplar_is_ready_once_its_bases_have_loaded_or_failed() {
        for loads in [true, false] {
            let mut app = App::new();
            app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
                .init_asset::<Exemplar>();
            let server = app.world().resource::<AssetServer>().clone();
            let held = Arc::new(AtomicBool::new(true));
            let holding = held.clone();
            // Loading until `held` clears.
            let base = server.add_async(async move {
                while holding.load(Ordering::Relaxed) {
                    futures_lite::future::yield_now().await;
                }
                if loads {
                    Ok(Exemplar(Arc::new(data(1., None))))
                } else {
                    Err(std::io::Error::other("refused"))
                }
            });
            let child = server.add(Exemplar(Arc::new(data(2., Some(base.clone())))));
            let ready = |app: &App| {
                Exemplar::is_ready(app.world().resource::<Assets<Exemplar>>(), &server, &child)
            };
            for _ in 0..5 {
                app.update();
            }
            assert!(server.load_state(&child).is_loaded());
            assert!(!ready(&app));

            held.store(false, Ordering::Relaxed);
            for _ in 0..500 {
                app.update();
                if ready(&app) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert!(ready(&app));
            assert_eq!(server.load_state(&base).is_loaded(), loads);
        }
    }

    /// The instances of a changed exemplar are found, and of those that extend it.
    #[test]
    fn a_change_reaches_instances_down_the_chain() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Exemplar>();
        let mut exemplars = app.world_mut().resource_mut::<Assets<Exemplar>>();
        let base = exemplars.add(Exemplar(Arc::new(data(1., None))));
        let child = exemplars.add(Exemplar(Arc::new(data(2., Some(base.clone())))));
        let other = exemplars.add(Exemplar(Arc::new(data(3., None))));
        let [of_base, of_child, of_other] = [(); 3].map(|()| app.world_mut().spawn_empty().id());
        let instances = [
            (of_base, base.clone()),
            (of_child, child),
            (of_other, other),
        ];
        let changed = move |mut changed: ChangedExemplars| {
            changed.instances(
                instances
                    .iter()
                    .map(|(entity, exemplar)| (*entity, exemplar)),
            )
        };
        let changed = app.world_mut().register_system(changed);
        // Loading is no change.
        app.update();
        assert!(app.world_mut().run_system(changed).unwrap().is_empty());

        let mut exemplars = app.world_mut().resource_mut::<Assets<Exemplar>>();
        Exemplar::edit(&mut exemplars, base.id(), |data| {
            set_height(data, 4.);
            Ok(())
        })
        .unwrap();
        app.update();
        let found = app.world_mut().run_system(changed).unwrap();
        assert_eq!(found, [of_base, of_child]);
    }

    /// Instance aspects are the same when they hold the same definitions, or equal ones, in the
    /// same order.
    #[test]
    fn instance_aspects_compare_by_value() {
        let shared: Arc<dyn crate::Aspect> = Arc::new(Height(1.));
        let a = crate::InstanceAspects(vec![shared.clone()]);
        assert!(a.same_as(&crate::InstanceAspects(vec![shared])));
        assert!(a.same_as(&crate::InstanceAspects(vec![Arc::new(Height(1.))])));
        assert!(!a.same_as(&crate::InstanceAspects(vec![Arc::new(Height(2.))])));
        assert!(!a.same_as(&crate::InstanceAspects::default()));
    }
}
