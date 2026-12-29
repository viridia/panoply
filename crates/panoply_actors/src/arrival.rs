//! `arrived(location, distance)` in formulas: whether the player has reached a nav point, for a
//! quest's stage to wait on.

use bevy::prelude::*;
use panoply_core::{NavPointsAsset, NavPointsHandleResource, Realm};
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};

use crate::{Actor, ScriptPlayer};

/// Adds `arrived(location, distance)` to the host.
pub fn add_arrived(host: &mut HostState) {
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    host.add_function(
        "arrived",
        arrived,
        vec![
            param("location", ExprType::String),
            param("distance", ExprType::F32),
        ],
        ExprType::Boolean,
    );
}

/// Whether the player is in the realm of the nav point named `location` and within `distance`
/// meters of it, measured level, since a nav point's height is only near the ground's.
fn arrived(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let location: String = ctx.arg()?;
    let distance: f32 = ctx.arg()?;
    let points = ctx
        .resource::<Assets<NavPointsAsset>>()
        .zip(ctx.resource::<NavPointsHandleResource>())
        .and_then(|(assets, handle)| assets.get(&handle.0));
    let Some(points) = points else {
        return ctx.ret(false);
    };
    let Some(point) = points.0.iter().find(|point| point.name == location) else {
        return Err(VMError::UnknownLocation(location));
    };
    let player = ctx.resource::<ScriptPlayer>().and_then(|player| player.0);
    let near = player.is_some_and(|player| {
        let realm = ctx
            .component::<Actor>(player)
            .and_then(|actor| ctx.component::<Realm>(actor.realm));
        let at = ctx.component::<GlobalTransform>(player);
        realm.is_some_and(|realm| realm.name == point.realm)
            && at.is_some_and(|at| at.translation().xz().distance(point.pos.xz()) < distance)
    });
    ctx.ret(near)
}

#[cfg(test)]
mod tests {
    use panoply_core::NavPoint;
    use panoply_saga::{compile_module, Formula, NoImports, Reactions, ScriptModule};

    use super::*;

    /// A world with the nav point `armory` in the realm `overland`, 100 m along x, and the player
    /// at `x` in `realm`; and the host.
    fn world_with_player(realm: &str, x: f32) -> (World, Entity, HostState) {
        let mut world = World::new();
        let mut assets = Assets::<NavPointsAsset>::default();
        let handle = assets.add(NavPointsAsset(vec![NavPoint {
            name: "armory".into(),
            realm: "overland".into(),
            pos: Vec3::new(100.0, 0.0, 0.0),
            caption: None,
            icon: None,
        }]));
        world.insert_resource(assets);
        world.insert_resource(NavPointsHandleResource(handle));
        let realm = world
            .spawn(Realm {
                name: realm.into(),
                ..default()
            })
            .id();
        let actor = Actor {
            exemplar: Handle::default(),
            realm,
        };
        // Up a hill, which does not count.
        let at = GlobalTransform::from_xyz(x, 30.0, 0.0);
        let player = world.spawn((actor, at)).id();
        world.insert_resource(ScriptPlayer(Some(player)));
        let mut host = HostState::new();
        add_arrived(&mut host);
        (world, player, host)
    }

    fn condition(host: &HostState, src: &str) -> Formula<bool> {
        let src = format!("fn test() -> bool {{ {src} }}");
        let mut imports = NoImports;
        let module = compile_module("test.saga", &src, host, &mut imports);
        let module = futures_lite::future::block_on(module)
            .map(ScriptModule::share)
            .unwrap_or_else(|err| panic!("{err}"));
        // The module's one function.
        Formula::in_module(module, 0, src)
    }

    #[test]
    fn a_player_in_the_realm_and_near_has_arrived() {
        for (realm, x, expected) in [
            ("overland", 95.0, true),
            ("overland", 85.0, false),
            // The armory's basement is under it.
            ("underground", 100.0, false),
        ] {
            let (world, player, host) = world_with_player(realm, x);
            let arrived = condition(&host, r#"arrived("armory", 10.0)"#);
            let value = arrived.evaluate(&world, &host, player);
            assert_eq!(value, Some(expected), "{realm} {x}");
        }
    }

    #[test]
    fn a_condition_notices_the_player_arriving() {
        let (mut world, player, host) = world_with_player("overland", 0.0);
        let mut reactions = Reactions::default();
        let cell = reactions.add(player, condition(&host, r#"arrived("armory", 10.0)"#));
        reactions.refresh(&world, &host);
        world.increment_change_tick();
        assert_eq!(reactions.value(cell), Some(false));

        world
            .entity_mut(player)
            .insert(GlobalTransform::from_xyz(95.0, 0.0, 0.0));
        reactions.refresh(&world, &host);
        assert_eq!(reactions.value(cell), Some(true));
    }

    #[test]
    fn a_nav_point_that_does_not_exist_is_an_error() {
        let (world, player, host) = world_with_player("overland", 95.0);
        let arrived = condition(&host, r#"arrived("armoury", 10.0)"#);
        assert_eq!(arrived.evaluate(&world, &host, player), None);
    }
}
