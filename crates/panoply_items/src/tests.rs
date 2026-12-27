//! The item model: stacks, containers, definitions read through, and saved contents.

use std::sync::Arc;

use bevy::{
    ecs::{entity::Entity, world::World},
    reflect::TypeRegistry,
};
use futures_lite::future::block_on;
use panoply_exemplar::{
    add_interaction_fields, Aspect, Exemplar, ExemplarData, InstanceKind, ScriptedAspect,
};
use panoply_saga::{
    compile_effect, compile_formula, compile_module, scripted, ExprType, HostState, NoImports,
    ScriptModule, ScriptVm, TrackingScope,
};

use crate::{definition::tests::resolve, read_through_definition, *};

const COIN: &str = "exemplars/items.exem.json#Coin";
const LANTERN: &str = "exemplars/items.exem.json#Lantern";
const LANTERN_KEY: &str = "scripts::lantern::Lantern";

/// A lantern: config read through its definition, state on each entry.
const LANTERN_SRC: &str = r#"aspect Lantern for Item {
    reach: f32 = 2,
    state lit: bool = false,
    interaction light {
        caption: "Light",
        when: !lit && reach > 1.0,
        perform: { lit = true },
    }
}"#;

/// The host formulas run with in play: interactions, and entries reading through.
fn host() -> HostState {
    let mut host = HostState::new();
    add_interaction_fields(&mut host);
    host.set_read_through(read_through_definition);
    host
}

fn lantern_module(host: &HostState) -> Arc<ScriptModule> {
    block_on(compile_module(
        "scripts/lantern.saga",
        LANTERN_SRC,
        host,
        &mut NoImports,
    ))
    .unwrap()
    .share()
}

/// A world as the plugin sets one up, without systems.
fn world() -> World {
    let mut world = World::new();
    let registry = AppTypeRegistry::default();
    registry.write().register::<Stackable>();
    world.insert_resource(registry);
    world.insert_resource(Assets::<Exemplar>::default());
    world.init_resource::<ItemDefinitions>();
    world.register_disabling_component::<ItemDefinition>();
    world
}

fn exemplar(world: &mut World, aspects: Vec<Arc<dyn Aspect>>) -> Handle<Exemplar> {
    world
        .resource_mut::<Assets<Exemplar>>()
        .add(Exemplar(Arc::new(ExemplarData::new(
            InstanceKind::Item,
            aspects,
        ))))
}

/// The definition of `path`, resolved from an exemplar of `aspects`.
fn defined(world: &mut World, path: &str, aspects: Vec<Arc<dyn Aspect>>) -> Entity {
    let exemplar = exemplar(world, aspects);
    let definition = item_definition(world, path);
    resolve(world, definition, &exemplar);
    definition
}

fn coins(world: &mut World, max: u32) -> Entity {
    defined(world, COIN, vec![Arc::new(Stackable { max })])
}

fn lantern(world: &mut World, host: &HostState) -> Entity {
    let module = lantern_module(host);
    let registry = TypeRegistry::new();
    let aspect = ScriptedAspect::new(&module.aspects()[0], &registry).unwrap();
    defined(world, LANTERN, vec![Arc::new(aspect)])
}

/// Each entry's count, in order.
fn counts(world: &World, container: Entity, definition: Entity) -> Vec<u32> {
    entries_of(world, container, definition)
        .into_iter()
        .map(|entry| world.get::<StackCount>(entry).unwrap().0)
        .collect()
}

fn lit(world: &World, entry: Entity) -> Option<bool> {
    let (_, state) = scripted::get(world, entry, LANTERN_KEY, true);
    state?.get("lit")?.downcast_ref::<bool>().copied()
}

#[test]
fn stacks_fill_to_the_cap_then_spill() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    let chest = world.spawn_empty().id();
    add_items(&mut world, chest, coin, 15).unwrap();
    add_items(&mut world, chest, coin, 30).unwrap();
    assert_eq!(counts(&world, chest, coin), [20, 20, 5]);
}

#[test]
fn removing_drains_the_last_entries_first() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    let chest = world.spawn_empty().id();
    add_items(&mut world, chest, coin, 45).unwrap();
    assert_eq!(remove_items(&mut world, chest, coin, 10), 10);
    assert_eq!(counts(&world, chest, coin), [20, 15]);
    assert_eq!(remove_items(&mut world, chest, coin, 100), 35);
    assert!(counts(&world, chest, coin).is_empty());
    assert_eq!(world.query::<&StackCount>().iter(&world).count(), 0);
}

#[test]
fn an_item_that_cannot_stack_is_one_per_entry() {
    let mut world = world();
    let sword = defined(&mut world, "exemplars/weapons.exem.json#Sabre", Vec::new());
    let chest = world.spawn_empty().id();
    add_items(&mut world, chest, sword, 3).unwrap();
    assert_eq!(counts(&world, chest, sword), [1, 1, 1]);
}

#[test]
fn an_unresolved_definition_takes_no_items() {
    let mut world = world();
    let coin = item_definition(&mut world, COIN);
    let chest = world.spawn_empty().id();
    assert!(add_items(&mut world, chest, coin, 1).is_err());
}

#[test]
fn contents_go_with_their_container() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    let chest = world.spawn_empty().id();
    add_items(&mut world, chest, coin, 50).unwrap();
    world.despawn(chest);
    assert_eq!(world.query::<&StackCount>().iter(&world).count(), 0);
    assert!(world.get_entity(coin).is_ok(), "the definition stays");
}

/// A system acting on items in the world never finds the definition they share.
#[test]
fn definitions_stay_out_of_other_queries() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    assert_eq!(world.query::<&Stackable>().iter(&world).count(), 0);
    let named: Vec<Entity> = world
        .query_filtered::<Entity, With<ItemDefinition>>()
        .iter(&world)
        .collect();
    assert_eq!(named, [coin]);
}

#[test]
fn an_entry_reads_config_through_its_definition() {
    let host = host();
    let mut world = world();
    let lantern = lantern(&mut world, &host);
    let pack = world.spawn_empty().id();
    add_items(&mut world, pack, lantern, 2).unwrap();
    let entries = entries_of(&world, pack, lantern);
    assert_eq!(entries.len(), 2, "an item with state never stacks");
    let (_, state) = scripted::get(&world, lantern, LANTERN_KEY, true);
    assert!(state.is_none(), "the definition holds no state");

    let module = lantern_module(&host);
    let light = &module.aspects()[0].interactions[0];
    let when = light.field("when").unwrap();
    let offered = |world: &World, entry| module.run_formula::<bool>(world, &host, entry, when);
    assert!(offered(&world, entries[0]).unwrap());
    module
        .run_effect(&world, &host, entries[0], light.field("perform").unwrap())
        .unwrap()
        .apply(&mut world);
    assert_eq!(lit(&world, entries[0]), Some(true));
    assert_eq!(
        lit(&world, entries[1]),
        Some(false),
        "each entry has its own state"
    );
    assert!(!offered(&world, entries[0]).unwrap());
}

/// A stack moved merges into the stacks there; an item with state moves as itself, its state
/// kept.
#[test]
fn a_moved_entry_merges_or_keeps_its_state() {
    let host = host();
    let mut world = world();
    let coin = coins(&mut world, 20);
    let lantern = lantern(&mut world, &host);
    let (chest, pack) = (world.spawn_empty().id(), world.spawn_empty().id());
    add_items(&mut world, chest, coin, 15).unwrap();
    add_items(&mut world, pack, coin, 10).unwrap();
    let stack = entries_of(&world, chest, coin)[0];
    move_entry(&mut world, stack, pack).unwrap();
    assert_eq!(counts(&world, pack, coin), [20, 5]);
    assert!(counts(&world, chest, coin).is_empty());

    add_items(&mut world, chest, lantern, 1).unwrap();
    let entry = entries_of(&world, chest, lantern)[0];
    let module = lantern_module(&host);
    let light = &module.aspects()[0].interactions[0];
    module
        .run_effect(&world, &host, entry, light.field("perform").unwrap())
        .unwrap()
        .apply(&mut world);
    move_entry(&mut world, entry, pack).unwrap();
    assert_eq!(entries_of(&world, pack, lantern), [entry]);
    assert_eq!(lit(&world, entry), Some(true));
}

/// A reloaded exemplar settles the entries already out: a lower cap splits them.
#[test]
fn a_reloaded_exemplar_splits_its_entries() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    let chest = world.spawn_empty().id();
    add_items(&mut world, chest, coin, 18).unwrap();
    let smaller = exemplar(&mut world, vec![Arc::new(Stackable { max: 5 })]);
    resolve(&mut world, coin, &smaller);
    assert_eq!(counts(&world, chest, coin), [5, 5, 5, 3]);
}

/// A reloaded exemplar gives its entries the state of an aspect it gained.
#[test]
fn a_reloaded_exemplar_gives_entries_new_state() {
    let host = host();
    let mut world = world();
    let lamp = defined(&mut world, LANTERN, Vec::new());
    let pack = world.spawn_empty().id();
    add_items(&mut world, pack, lamp, 1).unwrap();
    let entry = entries_of(&world, pack, lamp)[0];
    assert_eq!(lit(&world, entry), None);
    let module = lantern_module(&host);
    let aspect = ScriptedAspect::new(&module.aspects()[0], &TypeRegistry::new()).unwrap();
    let lantern = exemplar(&mut world, vec![Arc::new(aspect)]);
    resolve(&mut world, lamp, &lantern);
    assert_eq!(lit(&world, entry), Some(false));
}

/// Stackable with state is the author's mistake: the item holds one per entry.
#[test]
fn an_item_with_state_never_stacks() {
    let host = host();
    let mut world = world();
    let module = lantern_module(&host);
    let aspect = ScriptedAspect::new(&module.aspects()[0], &TypeRegistry::new()).unwrap();
    let lantern = defined(
        &mut world,
        LANTERN,
        vec![Arc::new(aspect), Arc::new(Stackable { max: 10 })],
    );
    assert_eq!(stack_limit(&world, lantern), 1);
}

fn round_trip(entries: &[SavedEntry]) -> (Vec<SavedEntry>, usize) {
    let bytes = rmp_serde::to_vec(entries).unwrap();
    (rmp_serde::from_slice(&bytes).unwrap(), bytes.len())
}

#[test]
fn contents_save_and_restore() {
    let host = host();
    let mut world = world();
    let coin = coins(&mut world, 500);
    let lantern = lantern(&mut world, &host);
    let pack = world.spawn_empty().id();
    add_items(&mut world, pack, coin, 340).unwrap();
    add_items(&mut world, pack, lantern, 2).unwrap();
    let lit_one = entries_of(&world, pack, lantern)[1];
    scripted::get_mut(&mut world, lit_one, LANTERN_KEY, true)
        .unwrap()
        .get_mut("lit")
        .unwrap()
        .apply(&true);

    let mut table = ItemTypeTable::default();
    let saved = save_contents(&world, pack, &mut table).unwrap();
    assert_eq!(saved.len(), 3);
    assert_eq!(table.get(saved[0].item_type), Some(COIN));
    assert!(
        saved[1].extras.state.is_empty(),
        "authored state is not saved"
    );
    assert!(saved[2].extras.state.contains_key(LANTERN_KEY));
    // An array of two, a fixint and a 16-bit 340.
    let size = rmp_serde::to_vec(&saved[0]).unwrap().len();
    assert_eq!(size, 5, "a stack of coins saves in {size} bytes");
    let (read, _) = round_trip(&saved);
    assert_eq!(read, saved);

    let other = world.spawn_empty().id();
    restore_contents(&mut world, other, &read, &table);
    assert_eq!(counts(&world, other, coin), [340]);
    let lanterns = entries_of(&world, other, lantern);
    assert_eq!(
        lanterns.iter().map(|&e| lit(&world, e)).collect::<Vec<_>>(),
        [Some(false), Some(true)]
    );
}

/// Contents restored before their definition resolves get their saved state as it does.
#[test]
fn restored_state_waits_for_its_definition() {
    let host = host();
    let mut world = world();
    let mut table = ItemTypeTable::default();
    let mut state = serde_json::Map::new();
    state.insert(LANTERN_KEY.into(), serde_json::json!({ "lit": true }));
    let saved = [SavedEntry {
        item_type: table.intern(LANTERN),
        count: 1,
        extras: EntryExtras { state },
    }];
    let pack = world.spawn_empty().id();
    restore_contents(&mut world, pack, &saved, &table);
    let definition = world.resource::<ItemDefinitions>().get(LANTERN).unwrap();
    let entry = entries_of(&world, pack, definition)[0];
    assert_eq!(lit(&world, entry), None);

    let module = lantern_module(&host);
    let aspect = ScriptedAspect::new(&module.aspects()[0], &TypeRegistry::new()).unwrap();
    let lantern = exemplar(&mut world, vec![Arc::new(aspect)]);
    resolve(&mut world, definition, &lantern);
    assert_eq!(lit(&world, entry), Some(true), "the saved state stands");
}

#[test]
fn an_entry_naming_no_listed_item_is_left_out() {
    let mut world = world();
    let pack = world.spawn_empty().id();
    let saved = [SavedEntry {
        item_type: 7,
        count: 1,
        extras: EntryExtras::default(),
    }];
    restore_contents(&mut world, pack, &saved, &ItemTypeTable::default());
    assert!(world.get::<Contents>(pack).is_none());
}

/// The host with the functions scripts reach items through.
fn item_host() -> HostState {
    let mut host = host();
    add_item_functions(&mut host);
    host
}

/// Runs `src` as an effect on `owner`.
fn perform(world: &mut World, host: &HostState, owner: Entity, src: &str) {
    block_on(compile_effect("test.saga", src, host, &mut NoImports, &[]))
        .unwrap()
        .run_effect(world, host, owner, 0)
        .unwrap()
        .apply(world);
}

#[test]
fn a_script_gives_and_takes_items() {
    let host = item_host();
    let mut world = world();
    let coin = coins(&mut world, 20);
    let pack = world.spawn_empty().id();
    let give = format!("give_item(self, {COIN:?}, 25)");
    perform(&mut world, &host, pack, &give);
    assert_eq!(counts(&world, pack, coin), [20, 5]);

    // Too few to take: it takes what there is.
    let take = |count: i32| format!("take_item(self, {COIN:?}, {count})");
    perform(&mut world, &host, pack, &take(10));
    assert_eq!(counts(&world, pack, coin), [15]);
    // No number of items, which must not wrap round to a great many.
    perform(&mut world, &host, pack, &take(-1));
    assert_eq!(counts(&world, pack, coin), [15]);
    perform(&mut world, &host, pack, &take(100));
    assert!(counts(&world, pack, coin).is_empty());
}

#[test]
fn a_gift_waits_for_its_item() {
    let host = item_host();
    let mut world = world();
    let pack = world.spawn_empty().id();
    let give = format!("give_item(self, {COIN:?}, 2)");
    perform(&mut world, &host, pack, &give);
    perform(&mut world, &host, pack, &give);
    script::hand_over_gifts(&mut world);
    assert!(world.get::<Contents>(pack).is_none());
    assert!(world.entity(pack).contains::<script::WaitingGifts>());

    let coin = world.resource::<ItemDefinitions>().get(COIN).unwrap();
    let exemplar = exemplar(&mut world, vec![Arc::new(Stackable { max: 20 })]);
    resolve(&mut world, coin, &exemplar);
    script::hand_over_gifts(&mut world);
    assert_eq!(counts(&world, pack, coin), [4]);
    assert!(!world.entity(pack).contains::<script::WaitingGifts>());
}

/// `has_item` tracks what it reads, so a reaction runs again as the item comes and goes, and even
/// when nothing had asked for the item before.
#[test]
fn has_item_notices_items_coming_and_going() {
    let host = item_host();
    let mut world = world();
    let lantern = defined(&mut world, LANTERN, Vec::new());
    let pack = world.spawn_empty().id();
    let src = format!("has_item(self, {COIN:?})");
    let when = block_on(compile_formula(
        "test.saga",
        &src,
        &host,
        &mut NoImports,
        ExprType::Boolean,
        &[],
    ))
    .unwrap();
    // Whether the pack has a coin before `change`, and whether the reads then notice `change`.
    let check = |world: &mut World, change: &dyn Fn(&mut World)| {
        let mut tracking = TrackingScope::default();
        let held = ScriptVm::new(world, &host, &mut tracking)
            .set_owner(pack)
            .run_index_as::<bool>(&when, 0)
            .unwrap();
        let last_run = world.change_tick();
        world.increment_change_tick();
        change(world);
        let this_run = world.change_tick();
        (held, tracking.changed_since(world, last_run, this_run))
    };
    let coin = |world: &World| world.resource::<ItemDefinitions>().get(COIN).unwrap();
    let define = |world: &mut World| {
        coins(world, 20);
    };
    let give = |world: &mut World| add_items(world, pack, coin(world), 2).unwrap();
    let take = |world: &mut World, count| {
        remove_items(world, pack, coin(world), count);
    };
    let give_another = |world: &mut World| add_items(world, pack, lantern, 1).unwrap();
    assert_eq!(check(&mut world, &define), (false, true));
    assert_eq!(check(&mut world, &|_| {}), (false, false));
    assert_eq!(check(&mut world, &give_another), (false, true));
    assert_eq!(check(&mut world, &give), (false, true));
    // One of two taken: it still has the item, and need not run again.
    assert_eq!(check(&mut world, &|world| take(world, 1)), (true, false));
    assert_eq!(check(&mut world, &|world| take(world, 1)), (true, true));
    assert_eq!(check(&mut world, &|_| {}), (false, false));
}

/// A chest starting with `coins` coins, marked for filling.
fn chest_of(world: &mut World, coins: u32) -> Entity {
    let starting = StartingContents([(COIN.to_string(), coins)].into());
    world.spawn((starting, starting::FillContents)).id()
}

#[test]
fn starting_contents_fill_the_container() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    let chest = chest_of(&mut world, 45);
    starting::fill_starting_contents(&mut world);
    assert_eq!(counts(&world, chest, coin), [20, 20, 5]);
    assert!(!world.entity(chest).contains::<starting::FillContents>());
}

#[test]
fn starting_contents_wait_for_their_items() {
    let mut world = world();
    let chest = chest_of(&mut world, 3);
    starting::fill_starting_contents(&mut world);
    let coin = world.resource::<ItemDefinitions>().get(COIN).unwrap();
    assert!(
        world.get::<Contents>(chest).is_none(),
        "the coin has not resolved"
    );
    assert!(world.entity(chest).contains::<starting::FillContents>());

    let exemplar = exemplar(&mut world, vec![Arc::new(Stackable { max: 20 })]);
    resolve(&mut world, coin, &exemplar);
    starting::fill_starting_contents(&mut world);
    assert_eq!(counts(&world, chest, coin), [3]);
}

#[test]
fn changed_starting_contents_replace_what_the_container_held() {
    let mut world = world();
    let coin = coins(&mut world, 20);
    let chest = chest_of(&mut world, 5);
    starting::fill_starting_contents(&mut world);
    remove_items(&mut world, chest, coin, 2);

    // The same contents reattached, as any edit to the chest's aspects does: play's changes stay.
    world.entity_mut(chest).insert((
        StartingContents([(COIN.to_string(), 5)].into()),
        starting::FillContents,
    ));
    starting::fill_starting_contents(&mut world);
    assert_eq!(counts(&world, chest, coin), [3]);

    world.entity_mut(chest).insert((
        StartingContents([(COIN.to_string(), 8)].into()),
        starting::FillContents,
    ));
    starting::fill_starting_contents(&mut world);
    assert_eq!(counts(&world, chest, coin), [8]);

    world
        .entity_mut(chest)
        .remove::<StartingContents>()
        .insert(starting::FillContents);
    starting::fill_starting_contents(&mut world);
    assert!(counts(&world, chest, coin).is_empty());
}
