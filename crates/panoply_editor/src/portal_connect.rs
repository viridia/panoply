//! Connecting two portals, from the selected instance's pane: Connect… holds a portal as the
//! pending end, and Connect to, with another selected, sets the `PortalTarget` of both from where
//! the two stand, as one edit. The pending end outlasts the selection, a change of realm and its
//! precinct's unloading, since its asset is held here; `portal_gizmos` shows it as a ghost in every
//! other realm. Moving a connected portal leaves its partner's target as it was; connecting the two
//! again sets it.

use std::sync::Arc;

use bevy::prelude::*;
use panoply_exemplar::{Aspect, Exemplar};
use panoply_portals::{
    aperture_transform, portal_ground, portals_face_alike, Portal, PortalTarget,
};
use panoply_precinct::{PrecinctAsset, SceneryInstanceData, SceneryInstanceId};
use panoply_scenery::precinct::{precinct_origin, Precinct};

use crate::{
    instance_index::PrecinctPlace, instance_selection::ScenerySelection, mode_selector::EditorMode,
    precinct_edit::PrecinctEdits, toast::ShowToast,
};

/// How far the sizes of two openings may differ, in m, and still be the same.
const SIZE_TOLERANCE: f32 = 0.005;

/// The portal waiting for its other end, if one is.
#[derive(Resource, Default)]
pub(crate) struct PendingPortal(pub Option<PortalEnd>);

/// A placed portal, read from its precinct's asset, so that it need not be spawned.
#[derive(Clone)]
pub(crate) struct PortalEnd {
    /// Held, so that the asset stays loaded when its precinct does not.
    precinct: Handle<PrecinctAsset>,
    iid: SceneryInstanceId,
    /// Its exemplar, a `file#Label` path, and its place in the precinct, which find it again.
    exemplar: String,
    position: Vec3,
    facing: f32,
    /// Its label, or else its exemplar and place, as the instance list has it.
    name: String,
    pub realm: String,
    pub portal: Portal,
    /// Where its opening is in the world.
    pub aperture: Transform,
}

/// What the selected portal's row offers.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(Default)]
pub(crate) enum PortalLink {
    /// Connect…: no portal is pending.
    #[default]
    Start,
    /// Only to let go of it: this portal is the pending one.
    Pending,
    /// Connect to the pending portal, of this name.
    To(String),
}

pub struct PortalConnectPlugin;

impl Plugin for PortalConnectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingPortal>()
            .add_systems(Update, follow_pending.run_if(in_state(EditorMode::Scenery)));
    }
}

/// The `Portal` that `instance`, of `asset`, resolves to: its own, or its exemplar's.
fn portal_of(
    asset: &PrecinctAsset,
    instance: &SceneryInstanceData,
    server: &AssetServer,
    exemplars: &Assets<Exemplar>,
) -> Option<Portal> {
    let own = instance
        .aspects
        .0
        .iter()
        .find_map(|aspect| aspect.as_reflect().downcast_ref::<Portal>());
    if let Some(own) = own {
        return Some(own.clone());
    }
    let exemplar = server
        .get_path_id(asset.scenery_types.get(instance.id)?)?
        .try_typed::<Exemplar>()
        .ok()?;
    Exemplar::find_aspect::<Portal>(exemplars, exemplar).cloned()
}

impl PortalEnd {
    /// `instance`, of the precinct `handle`, whose asset is `asset`, if it is a portal.
    fn read(
        handle: &Handle<PrecinctAsset>,
        asset: &PrecinctAsset,
        instance: &SceneryInstanceData,
        server: &AssetServer,
        exemplars: &Assets<Exemplar>,
    ) -> Option<Self> {
        let portal = portal_of(asset, instance, server, exemplars)?;
        let place = PrecinctPlace::of_path(server.get_path(handle)?.path())?;
        let exemplar = asset.scenery_types.get(instance.id)?.clone();
        let name = match &instance.label {
            Some(label) => label.to_string(),
            None => {
                let label = exemplar.rsplit_once('#').map_or("", |(_, label)| label);
                format!("{label}, {place}")
            }
        };
        // As the precinct places its elements.
        let element =
            Transform::from_translation(precinct_origin(place.coords) + instance.position)
                .with_rotation(Quat::from_rotation_y(instance.facing.to_radians()));
        Some(Self {
            precinct: handle.clone(),
            iid: instance.iid.clone(),
            exemplar,
            position: instance.position,
            facing: instance.facing,
            name,
            realm: place.realm,
            aperture: aperture_transform(&portal, &element.into()),
            portal,
        })
    }

    /// The portal as `asset`, its precinct's, has it now. By its place first, since a save numbers
    /// instances without keys anew (D87), and another may then have its id; by its id if it is no
    /// longer there, having been moved.
    fn find_again(
        &self,
        asset: &PrecinctAsset,
        server: &AssetServer,
        exemplars: &Assets<Exemplar>,
    ) -> Option<Self> {
        let alike = |instance: &&SceneryInstanceData| {
            asset.scenery_types.get(instance.id) == Some(&self.exemplar)
        };
        let here = |instance: &&SceneryInstanceData| {
            instance.position == self.position && instance.facing == self.facing
        };
        let mut candidates = asset.scenery.iter().filter(alike);
        let instance = candidates
            .clone()
            .find(here)
            .or_else(|| candidates.find(|instance| instance.iid == self.iid))?;
        Self::read(&self.precinct, asset, instance, server, exemplars)
    }

    /// Whether this is the instance `iid` of the precinct `precinct`.
    fn is(&self, precinct: AssetId<PrecinctAsset>, iid: &SceneryInstanceId) -> bool {
        self.precinct.id() == precinct && self.iid == *iid
    }

    /// The target of a portal that leads here.
    fn target(&self) -> PortalTarget {
        PortalTarget {
            realm: self.realm.clone(),
            pos: portal_ground(&self.portal, &self.aperture),
        }
    }

    /// What will look wrong between this portal and `other` once they are connected, if anything.
    fn misfit(&self, other: &Self) -> Option<String> {
        let alike = portals_face_alike(
            (&self.portal, &self.aperture),
            (&other.portal, &other.aperture),
        );
        let (a, b) = (self.portal.size, other.portal.size);
        let sized = a.abs_diff_eq(b, SIZE_TOLERANCE);
        let sizes = format!("{} × {} m and {} × {} m", a.x, a.y, b.x, b.y);
        match (alike, sized) {
            (true, true) => None,
            (false, true) => Some("their openings do not face alike".into()),
            (true, false) => Some(format!("their openings differ in size, {sizes}")),
            (false, false) => Some(format!(
                "their openings do not face alike, and differ in size, {sizes}"
            )),
        }
    }
}

/// What the row of the instance `instance`, of the precinct `id`, whose asset is `asset`, offers;
/// `None` if it is no portal.
pub(crate) fn portal_link(
    world: &World,
    id: AssetId<PrecinctAsset>,
    asset: &PrecinctAsset,
    instance: &SceneryInstanceData,
) -> Option<PortalLink> {
    let exemplars = world.resource::<Assets<Exemplar>>();
    portal_of(asset, instance, world.resource::<AssetServer>(), exemplars)?;
    Some(match &world.resource::<PendingPortal>().0 {
        None => PortalLink::Start,
        Some(pending) if pending.is(id, &instance.iid) => PortalLink::Pending,
        Some(pending) => PortalLink::To(pending.name.clone()),
    })
}

/// Keeps the pending portal as its precinct's asset has it, through edits and reloads, and lets go
/// of it, saying so, once it is deleted or moved to another precinct.
fn follow_pending(
    mut pending: ResMut<PendingPortal>,
    assets: Res<Assets<PrecinctAsset>>,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    mut toasts: MessageWriter<ShowToast>,
) {
    let Some(end) = &pending.0 else {
        return;
    };
    let Some(asset) = assets.get(&end.precinct) else {
        return;
    };
    let found = end.find_again(asset, &server, &exemplars);
    if found.is_none() {
        let gone = format!("{} is gone, so it no longer waits to connect", end.name);
        toasts.write(ShowToast(gone.into()));
    }
    pending.0 = found;
}

/// Lets go of the pending portal: the × of the row.
pub(crate) fn cancel_pending(mut pending: ResMut<PendingPortal>) {
    pending.0 = None;
}

/// Gives the instance `iid` of `asset` the target `target`, in place of any it has.
fn set_target(
    asset: &mut PrecinctAsset,
    iid: &SceneryInstanceId,
    target: PortalTarget,
) -> Option<()> {
    let instance = asset.scenery.iter_mut().find(|i| i.iid == *iid)?;
    let aspects = &mut instance.aspects.0;
    let target: Arc<dyn Aspect> = Arc::new(target);
    match aspects.iter_mut().find(|a| a.key() == target.key()) {
        Some(aspect) => *aspect = target,
        None => aspects.push(target),
    }
    Some(())
}

/// The row's button: makes the selected portal the pending one, or, if another is pending, connects
/// the two and lets go of it.
pub(crate) fn connect_portal(
    selection: Res<ScenerySelection>,
    precincts: Query<&Precinct>,
    server: Res<AssetServer>,
    exemplars: Res<Assets<Exemplar>>,
    mut pending: ResMut<PendingPortal>,
    mut edits: PrecinctEdits,
    mut toasts: MessageWriter<ShowToast>,
) {
    let read = |handle: &Handle<PrecinctAsset>| {
        let asset = edits.asset(handle)?;
        let instance = asset.scenery.iter().find(|i| i.iid == selection.iid)?;
        PortalEnd::read(handle, asset, instance, &server, &exemplars)
    };
    let here = selection
        .precinct
        .and_then(|precinct| precincts.get(precinct).ok())
        .and_then(|precinct| read(precinct.asset.as_ref()?));
    let Some(here) = here else {
        return;
    };
    let Some(waiting) = &pending.0 else {
        pending.0 = Some(here);
        return;
    };
    let there = edits
        .asset(&waiting.precinct)
        .and_then(|asset| waiting.find_again(asset, &server, &exemplars));
    let Some(there) = there.filter(|there| !there.is(here.precinct.id(), &here.iid)) else {
        return;
    };

    let label = format!("Connect {} to {}", there.name, here.name);
    let mut connected = false;
    if here.precinct == there.precinct {
        edits.edit(&here.precinct, |asset| {
            set_target(asset, &here.iid, there.target())?;
            set_target(asset, &there.iid, here.target())?;
            connected = true;
            Some(label.clone().into())
        });
    } else {
        edits.edit_two(&here.precinct, &there.precinct, |near, far| {
            set_target(near, &here.iid, there.target())?;
            set_target(far, &there.iid, here.target())?;
            connected = true;
            Some(label.clone().into())
        });
    }
    if !connected {
        return;
    }
    let message = match there.misfit(&here) {
        None => format!("Connected {} to {}", there.name, here.name),
        Some(misfit) => format!("Connected, but {misfit}"),
    };
    toasts.write(ShowToast(message.into()));
    pending.0 = None;
}

#[cfg(test)]
mod tests {
    use bevy::{camera::visibility::RenderLayers, ecs::system::RunSystemOnce};
    use panoply_exemplar::{ExemplarData, InstanceKind};
    use panoply_portals::PortalSide;
    use panoply_precinct::{precinct_path, PrecinctIndex};
    use rapier3d::prelude::RigidBodyHandle;

    use super::*;
    use crate::{
        mode_selector::EditorModeSettings, precinct_edit::EditedPrecincts, undo::UndoStack,
        unsaved::UnsavedAssets,
    };

    const CAVE: &str = "exemplars/test.exem.json#Cave";
    const ROCK: &str = "exemplars/test.exem.json#Rock";

    /// An app with the exemplars `CAVE`, a portal open from its front, and `ROCK`, which is none.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<PrecinctAsset>()
            .init_asset::<PrecinctIndex>()
            .init_asset::<Exemplar>()
            .add_message::<ShowToast>()
            .init_resource::<UnsavedAssets>()
            .init_resource::<UndoStack>()
            .init_resource::<EditedPrecincts>()
            .init_resource::<EditorModeSettings>()
            .init_resource::<ScenerySelection>()
            .init_resource::<PendingPortal>()
            .init_resource::<Exemplars>()
            .insert_resource(State::new(EditorMode::Scenery));
        let portal = Portal {
            size: Vec2::new(1.8, 1.6),
            offset: Vec3::new(0., 0.8, 0.5),
            side: PortalSide::Front,
            ..default()
        };
        let aspects: [(&str, Vec<Arc<dyn Aspect>>); 2] =
            [(CAVE, vec![Arc::new(portal)]), (ROCK, vec![])];
        for (path, aspects) in aspects {
            let handle: Handle<Exemplar> = app.world().resource::<AssetServer>().load(path);
            let data = ExemplarData::new(InstanceKind::Wall, aspects);
            app.world_mut()
                .resource_mut::<Assets<Exemplar>>()
                .insert(&handle, Exemplar(Arc::new(data)))
                .unwrap();
            app.world_mut().resource_mut::<Exemplars>().0.push(handle);
        }
        app
    }

    /// Keeps the exemplars loaded.
    #[derive(Resource, Default)]
    struct Exemplars(Vec<Handle<Exemplar>>);

    /// A precinct of `realm` at (1, 2), holding a rock, then a cave for each of `caves`, its
    /// position and facing. Returns its entity and asset.
    fn precinct(
        world: &mut World,
        realm: &str,
        caves: &[(Vec3, f32)],
    ) -> (Entity, Handle<PrecinctAsset>) {
        let mut asset = PrecinctAsset {
            scenery_types: vec![ROCK.into(), CAVE.into()],
            ..default()
        };
        asset.add_scenery_element(0, 0., Vec3::ZERO, None);
        for &(position, facing) in caves {
            asset.add_scenery_element(1, facing, position, None);
        }
        let coords = IVec2::new(1, 2);
        let handle = world
            .resource::<AssetServer>()
            .load(precinct_path(realm, coords));
        world
            .resource_mut::<Assets<PrecinctAsset>>()
            .insert(&handle, asset)
            .unwrap();
        let entity = world
            .spawn(Precinct {
                realm: Entity::PLACEHOLDER,
                render_layer: RenderLayers::none(),
                coords,
                visible: true,
                asset: Some(handle.clone()),
                physics: RigidBodyHandle::invalid(),
            })
            .id();
        (entity, handle)
    }

    /// Selects the `index`th instance of a precinct and presses its row's button.
    fn press(world: &mut World, precinct: &(Entity, Handle<PrecinctAsset>), index: usize) {
        let assets = world.resource::<Assets<PrecinctAsset>>();
        let iid = assets.get(&precinct.1).unwrap().scenery[index].iid.clone();
        world.insert_resource(ScenerySelection::instance(
            precinct.0,
            Entity::PLACEHOLDER,
            iid,
        ));
        world.run_system_once(connect_portal).unwrap();
    }

    /// The target of the `index`th instance of a precinct.
    fn target(
        world: &World,
        handle: &Handle<PrecinctAsset>,
        index: usize,
    ) -> Option<(String, Vec3)> {
        let asset = world.resource::<Assets<PrecinctAsset>>().get(handle)?;
        asset.scenery[index].aspects.0.iter().find_map(|aspect| {
            let target = aspect.as_reflect().downcast_ref::<PortalTarget>()?;
            Some((target.realm.clone(), target.pos))
        })
    }

    fn toasts(world: &mut World) -> Vec<String> {
        world
            .resource_mut::<Messages<ShowToast>>()
            .drain()
            .map(|toast| toast.0.to_string())
            .collect()
    }

    /// Two portals in different realms connect, though the first one's precinct unloaded and its
    /// instances were numbered anew meanwhile; each leads to the ground under the other's opening;
    /// and one undo takes back both targets.
    #[test]
    fn two_portals_connect_across_realms_in_one_edit() {
        let mut app = app();
        let world = app.world_mut();
        let over = precinct(world, "over", &[(Vec3::new(10., 1., 10.), 0.)]);
        let under = precinct(world, "under", &[(Vec3::new(11., -3., 10.), 180.)]);

        press(world, &over, 1);
        assert!(world.resource::<PendingPortal>().0.is_some());
        world.despawn(over.0);
        // As a save's reload numbers them: the rock now has the cave's old id.
        {
            let mut assets = world.resource_mut::<Assets<PrecinctAsset>>();
            let mut asset = assets.get_mut(&over.1).unwrap();
            let asset = &mut *asset;
            let (rock, cave) = asset.scenery.split_at_mut(1);
            std::mem::swap(&mut rock[0].iid, &mut cave[0].iid);
        }
        world.run_system_once(follow_pending).unwrap();
        press(world, &under, 1);

        let near = |found: Option<(String, Vec3)>, realm: &str, pos: Vec3| {
            let (found_realm, found_pos) = found.unwrap();
            assert_eq!(found_realm, realm);
            assert!(found_pos.distance(pos) < 1e-3, "{found_pos}, not {pos}");
        };
        near(
            target(world, &over.1, 1),
            "under",
            Vec3::new(75., -3., 137.5),
        );
        near(
            target(world, &under.1, 1),
            "over",
            Vec3::new(74., 1., 138.5),
        );
        assert!(world.resource::<PendingPortal>().0.is_none());
        let shown = toasts(world);
        assert_eq!(
            shown,
            ["Connected Cave, over (1, 2) to Cave, under (1, 2)"],
            "a pair that fits"
        );

        world.resource_scope(|world, mut stack: Mut<UndoStack>| stack.undo(world));
        assert_eq!(target(world, &over.1, 1), None);
        assert_eq!(target(world, &under.1, 1), None);
    }

    /// Two portals of one precinct connect too, with a warning as they do not face alike; what is
    /// not a portal starts nothing, and a portal does not connect to itself.
    #[test]
    fn a_pair_that_does_not_fit_connects_with_a_warning() {
        let mut app = app();
        let world = app.world_mut();
        let caves = [(Vec3::X, 0.), (Vec3::Z, 0.)];
        let place = precinct(world, "over", &caves);

        press(world, &place, 0);
        assert!(world.resource::<PendingPortal>().0.is_none());
        press(world, &place, 1);
        press(world, &place, 1);
        assert!(world.resource::<PendingPortal>().0.is_some());
        assert_eq!(target(world, &place.1, 1), None);

        press(world, &place, 2);
        assert!(target(world, &place.1, 1).is_some() && target(world, &place.1, 2).is_some());
        let shown = toasts(world);
        assert_eq!(shown, ["Connected, but their openings do not face alike"]);
    }

    /// The pending portal is followed as it is moved, and let go of once it is deleted.
    #[test]
    fn the_pending_portal_is_followed_until_it_is_gone() {
        let mut app = app();
        let world = app.world_mut();
        let place = precinct(world, "over", &[(Vec3::X, 0.)]);
        press(world, &place, 1);

        let edit = |world: &mut World, change: fn(&mut PrecinctAsset)| {
            let mut assets = world.resource_mut::<Assets<PrecinctAsset>>();
            change(&mut assets.get_mut(&place.1).unwrap());
            world.run_system_once(follow_pending).unwrap();
        };
        edit(world, |asset| {
            asset.scenery[1].position = Vec3::new(5., 0., 0.)
        });
        let pending = world.resource::<PendingPortal>().0.as_ref().unwrap();
        assert_eq!(pending.position, Vec3::new(5., 0., 0.));

        edit(world, |asset| asset.scenery.truncate(1));
        assert!(world.resource::<PendingPortal>().0.is_none());
        assert_eq!(toasts(world).len(), 1);
    }
}
