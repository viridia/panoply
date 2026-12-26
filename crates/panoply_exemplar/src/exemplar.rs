use bevy::platform::collections::HashMap;
use bevy::{asset::AssetPath, prelude::*};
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
        let mut next = Some(exemplar);
        while let Some(exemplar) = next.and_then(|handle| exemplars.get(handle)) {
            if let Some(name) = &exemplar.0.display_name {
                return Some(name.clone());
            }
            next = exemplar.0.extends.as_ref();
        }
        None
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
        let mut chain: Vec<(AssetId<Exemplar>, &ExemplarData)> = Vec::new();
        let mut next = Some(exemplar);
        while let Some(id) = next {
            if chain.iter().any(|(seen, _)| *seen == id) {
                break;
            }
            let Some(data) = exemplars.get(id) else {
                break;
            };
            chain.push((id, &data.0));
            next = data.0.extends.as_ref().map(Handle::id);
        }
        chain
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

    /// Whether `id` is `exemplar` or along its inheritance chain.
    pub fn chain_contains(
        exemplars: &Assets<Exemplar>,
        exemplar: AssetId<Exemplar>,
        id: AssetId<Exemplar>,
    ) -> bool {
        let mut next = Some(exemplar);
        // A chain longer than there are exemplars has a cycle.
        for _ in 0..=exemplars.len() {
            let Some(current) = next else {
                return false;
            };
            if current == id {
                return true;
            }
            next = exemplars
                .get(current)
                .and_then(|exemplar| exemplar.0.extends.as_ref())
                .map(Handle::id);
        }
        false
    }

    /// The aspect of type `T` that an instance of `exemplar` would get, the nearest along its
    /// inheritance chain, read without spawning an instance.
    pub fn find_aspect<T: crate::Aspect>(
        exemplars: &Assets<Exemplar>,
        exemplar: impl Into<AssetId<Exemplar>>,
    ) -> Option<&T> {
        let mut next = exemplars.get(exemplar.into());
        while let Some(exemplar) = next {
            let found = exemplar
                .0
                .aspects
                .iter()
                .find_map(|aspect| aspect.as_reflect().downcast_ref::<T>());
            if found.is_some() {
                return found;
            }
            next = exemplar
                .0
                .extends
                .as_ref()
                .and_then(|handle| exemplars.get(handle));
        }
        None
    }

    /// Whether an instance of `exemplar` would get an aspect that has state
    /// ([`Aspect::has_state`](crate::Aspect::has_state)), from it or along its chain.
    pub fn has_state(exemplars: &Assets<Exemplar>, exemplar: AssetId<Exemplar>) -> bool {
        let mut next = exemplars.get(exemplar);
        // A chain longer than there are exemplars has a cycle.
        for _ in 0..=exemplars.len() {
            let Some(exemplar) = next else {
                return false;
            };
            if exemplar.0.aspects.iter().any(|aspect| aspect.has_state()) {
                return true;
            }
            next = exemplar
                .0
                .extends
                .as_ref()
                .and_then(|handle| exemplars.get(handle));
        }
        false
    }

    /// Whether an instance of `exemplar` would get the aspect whose key is `aspect`, from it or
    /// along its inheritance chain, or as one an aspect there requires (D121). Only a direct
    /// requirement counts, not one a required aspect requires in turn.
    pub fn has_aspect(exemplars: &Assets<Exemplar>, exemplar: &ExemplarData, aspect: &str) -> bool {
        let mut next = Some(exemplar);
        while let Some(exemplar) = next {
            if exemplar.aspects.iter().any(|a| {
                a.key() == aspect || a.requires().iter().any(|required| &**required == aspect)
            }) {
                return true;
            }
            next = exemplar
                .extends
                .as_ref()
                .and_then(|handle| exemplars.get(handle))
                .map(|exemplar| &*exemplar.0);
        }
        false
    }
}

/// Reports each exemplar extending one of another kind, as a wall extending a fixture, once it and
/// its chain have loaded.
pub(crate) fn check_extended_kinds(
    mut events: MessageReader<AssetEvent<Exemplar>>,
    exemplars: Res<Assets<Exemplar>>,
    server: Res<AssetServer>,
) {
    let path = |id: AssetId<Exemplar>| {
        server
            .get_path(id)
            .map_or_else(|| id.to_string(), |path| path.to_string())
    };
    for event in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = event else {
            continue;
        };
        if let Some((base, kind)) = Exemplar::extends_other_kind(&exemplars, *id) {
            error!(
                "{}: extends {}, which is of another kind, {kind}",
                path(*id),
                path(base)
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
    use super::*;
    use crate::{aspect_mut, NativeAspect};

    #[derive(Component, Reflect, Clone, Default)]
    struct Height(f32);

    impl NativeAspect for Height {
        type Config = Self;

        fn config(&self) -> Self {
            self.clone()
        }

        fn can_attach(&self, _kind: InstanceKind) -> bool {
            true
        }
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
        let other_kind = |exemplar: &Handle<Exemplar>| {
            Exemplar::extends_other_kind(&exemplars, exemplar.id())
        };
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
