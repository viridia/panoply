//! Interactions declared in an aspect: their fields, checked against the host's interaction type,
//! and the effects they perform.

use std::sync::Arc;

use bevy::{
    ecs::{component::Component, entity::Entity, world::World},
    reflect::Reflect,
};
use futures_lite::future;
use panoply_saga::{
    CompilationError, ExprType, FieldKind, HostParam, HostState, InvocationContext, NoImports,
    ScriptModule, VMError, compile_effect, compile_module,
    scripted::{self, AspectDecl, InteractionDecl, ScriptedFields},
};

const SWITCH: &str = r#"
    #[accessor(toggle_switch)]
    aspect ToggleSwitch for Wall, Fixture {
        state on: bool = false,
        state presses: i32 = 0,

        interaction use {
            caption: "Use",
            perform: {
                on = !on;
                presses += 1;
                // A write is buffered: the field still reads as it was.
                if on { presses += 10; }
            },
        }
        interaction reset {
            caption: "Reset",
            when: self.toggle_switch.on || presses > 0,
            distance: 0.5,
            perform: { on = false; presses = 0 },
        }
    }
"#;

/// A host whose interactions have a caption and a perform, and may have a `when` and a distance.
fn host() -> HostState {
    let mut host = HostState::new();
    host.add_interaction_field("caption", FieldKind::Constant(ExprType::String), true);
    host.add_interaction_field("when", FieldKind::Formula(ExprType::Boolean), false);
    host.add_interaction_field("distance", FieldKind::Constant(ExprType::F32), false);
    host.add_interaction_field("perform", FieldKind::Effect, true);
    host
}

fn module(src: &str, host: &HostState) -> Result<Arc<ScriptModule>, CompilationError> {
    future::block_on(compile_module(
        "scripts/toggle_switch.saga",
        src,
        host,
        &mut NoImports,
    ))
    .map(ScriptModule::share)
}

fn spawn_switch(world: &mut World, decl: &Arc<AspectDecl>, on: bool, presses: i32) -> Entity {
    let state: Vec<Box<dyn Reflect>> = vec![Box::new(on), Box::new(presses)];
    let mut entity = world.spawn_empty();
    scripted::insert(
        &mut entity,
        ScriptedFields::new(decl.clone(), true, state).unwrap(),
    );
    entity.id()
}

fn state(world: &World, entity: Entity, decl: &AspectDecl) -> (bool, i32) {
    let (_, fields) = scripted::get(world, entity, &decl.key, true);
    let fields = fields.unwrap();
    (
        *fields.get("on").unwrap().downcast_ref::<bool>().unwrap(),
        *fields
            .get("presses")
            .unwrap()
            .downcast_ref::<i32>()
            .unwrap(),
    )
}

fn interaction<'a>(decl: &'a AspectDecl, name: &str) -> &'a InteractionDecl {
    decl.interactions.iter().find(|i| i.name == name).unwrap()
}

#[test]
fn an_aspect_declares_its_interactions() {
    let host = host();
    let module = module(SWITCH, &host).unwrap();
    let decl = &module.aspects()[0];
    let names: Vec<_> = decl.interactions.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["use", "reset"]);
    let reset = interaction(decl, "reset");
    // Constants are values in the declaration; formulas and effects are functions.
    assert_eq!(reset.constant::<String>("caption").unwrap(), "Reset");
    assert_eq!(reset.constant::<f32>("distance"), Some(&0.5));
    let fields: Vec<_> = reset.fields.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(fields, ["when", "perform"]);
    assert!(!interaction(decl, "use").sets("when"));
    // The aspect finds its module while the module is shared.
    assert!(Arc::ptr_eq(&decl.module().unwrap(), &module));
}

#[test]
fn formulas_read_the_aspect_and_effects_write_its_state() {
    let host = host();
    let module = module(SWITCH, &host).unwrap();
    let decl = module.aspects()[0].clone();
    let mut world = World::new();
    let switch = spawn_switch(&mut world, &decl, false, 0);

    let field = |interaction_name: &str, field: &str| {
        interaction(&decl, interaction_name).field(field).unwrap()
    };
    let when = |world: &World| -> bool {
        module
            .run_formula(world, &host, switch, field("reset", "when"))
            .unwrap()
    };
    assert!(!when(&world));

    // The effect's writes wait in its buffer, and read the values from before it ran.
    let effects = module
        .run_effect(&world, &host, switch, field("use", "perform"))
        .unwrap();
    assert_eq!(effects.len(), 2);
    assert_eq!(state(&world, switch, &decl), (false, 0));
    effects.apply(&mut world);
    assert_eq!(state(&world, switch, &decl), (true, 1));
    assert!(when(&world));

    // Now `on` reads true, so the third write is made, and the last write to a field wins.
    module
        .run_effect(&world, &host, switch, field("use", "perform"))
        .unwrap()
        .apply(&mut world);
    assert_eq!(state(&world, switch, &decl), (false, 11));

    module
        .run_effect(&world, &host, switch, field("reset", "perform"))
        .unwrap()
        .apply(&mut world);
    assert_eq!(state(&world, switch, &decl), (false, 0));
}

#[test]
fn a_write_to_an_entity_that_lost_its_aspect_is_skipped() {
    let host = host();
    let module = module(SWITCH, &host).unwrap();
    let decl = module.aspects()[0].clone();
    let mut world = World::new();
    let switch = spawn_switch(&mut world, &decl, false, 0);
    let perform = interaction(&decl, "use").field("perform").unwrap();
    let effects = module.run_effect(&world, &host, switch, perform).unwrap();
    scripted::remove(&mut world.entity_mut(switch), &decl.key, true);
    effects.apply(&mut world);
    assert!(scripted::get(&world, switch, &decl.key, true).1.is_none());
}

/// What `ring` has done to an entity: the sum of its counts.
#[derive(Component, Default)]
struct Rung(i32);

/// `ring(target, times)`, a host command adding `times` to the target's [`Rung`].
fn ring(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let target: Entity = ctx.arg()?;
    let times: i32 = ctx.arg()?;
    ctx.queue(move |world: &mut World| {
        world.entity_mut(target).get_mut::<Rung>().unwrap().0 += times;
    })
}

fn host_with_ring() -> HostState {
    let mut host = host();
    let param = |name: &str, ty| HostParam {
        name: name.into(),
        ty,
    };
    host.add_command(
        "ring",
        ring,
        vec![
            param("target", ExprType::Entity),
            param("times", ExprType::I32),
        ],
    );
    host
}

#[test]
fn a_host_command_applies_with_the_effects_writes() {
    let host = host_with_ring();
    let src = r#"aspect Bell for Fixture {
        state on: bool = false,
        interaction ring { caption: "Ring", perform: { ring(self, 2); on = true; ring(self, 3) } }
    }"#;
    let module = module(src, &host).unwrap();
    let decl = module.aspects()[0].clone();
    let mut world = World::new();
    let bell = world.spawn(Rung::default()).id();
    let state: Vec<Box<dyn Reflect>> = vec![Box::new(false)];
    scripted::insert(
        &mut world.entity_mut(bell),
        ScriptedFields::new(decl.clone(), true, state).unwrap(),
    );
    let perform = interaction(&decl, "ring").field("perform").unwrap();
    let effects = module.run_effect(&world, &host, bell, perform).unwrap();
    // Queued, not yet applied.
    assert_eq!(effects.len(), 3);
    assert_eq!(world.get::<Rung>(bell).unwrap().0, 0);
    effects.apply(&mut world);
    assert_eq!(world.get::<Rung>(bell).unwrap().0, 5);
}

#[test]
fn a_host_command_outside_an_effect_is_an_error() {
    let host = host_with_ring();
    let cases = [
        (
            "aspect A for Wall { interaction use { caption: \"Use\", when: { ring(self, 1); true }, perform: {} } }",
            "Only an effect may call ring",
        ),
        (
            "fn helper() { ring(self, 1) }",
            "Only an effect may call ring: helper is a pure function; declare it an `action` to let \
             it change the world",
        ),
    ];
    for (src, message) in cases {
        let err = module(src, &host).unwrap_err();
        assert_eq!(err.to_string(), message, "{src}");
    }
}

/// A native component effects may write, as a door's open state.
#[derive(Component, Reflect, Default)]
struct Hatch {
    open: bool,
    turns: i32,
}

/// A native component scripts read but may not write.
#[derive(Component, Reflect, Default)]
struct Seal {
    broken: bool,
}

fn host_with_hatch() -> HostState {
    let mut host = host();
    host.add_writable_component::<Hatch>("hatch");
    host.add_component::<Seal>("seal");
    host
}

#[test]
fn an_effect_writes_a_writable_component() {
    let host = host_with_hatch();
    let src = r#"aspect Crank for Fixture {
        interaction open {
            caption: "Open",
            when: !self.hatch.open && !self.seal.broken,
            perform: { self.hatch.open = true; self.hatch.turns += 2; self.hatch.turns += 3 },
        }
    }"#;
    let module = module(src, &host).unwrap();
    let decl = module.aspects()[0].clone();
    let mut world = World::new();
    let hatch = world.spawn((Hatch::default(), Seal::default())).id();
    let open = interaction(&decl, "open");
    let when = open.field("when").unwrap();
    assert!(
        module
            .run_formula::<bool>(&world, &host, hatch, when)
            .unwrap()
    );
    let effects = module
        .run_effect(&world, &host, hatch, open.field("perform").unwrap())
        .unwrap();
    // Buffered: each `+=` read `turns` as it was, 0.
    assert_eq!(effects.len(), 3);
    assert!(!world.get::<Hatch>(hatch).unwrap().open);
    effects.apply(&mut world);
    let written = world.get::<Hatch>(hatch).unwrap();
    assert!(written.open);
    assert_eq!(written.turns, 3);
    assert!(
        !module
            .run_formula::<bool>(&world, &host, hatch, when)
            .unwrap()
    );
}

/// Where the read-through of the test below goes.
#[derive(Component)]
struct Through(Entity);

/// An entry holding a scripted aspect's state reads its config, and a native component, from the
/// entity its read-through names; its writes stay on the entry.
#[test]
fn a_read_through_supplies_what_the_entity_lacks() {
    let src = r#"aspect Lantern for Item {
        reach: f32 = 2,
        state lit: bool = false,
        interaction light {
            caption: "Light",
            when: !lit && reach > 1.0 && !self.seal.broken,
            perform: { lit = true },
        }
    }"#;
    let mut host = host_with_hatch();
    let module = module(src, &host).unwrap();
    let decl = module.aspects()[0].clone();
    let mut world = World::new();
    let mut definition = world.spawn(Seal::default());
    let reach: Vec<Box<dyn Reflect>> = vec![Box::new(2.0f32)];
    scripted::insert(
        &mut definition,
        ScriptedFields::new(decl.clone(), false, reach).unwrap(),
    );
    let definition = definition.id();
    let mut entry = world.spawn(Through(definition));
    let lit: Vec<Box<dyn Reflect>> = vec![Box::new(false)];
    scripted::insert(
        &mut entry,
        ScriptedFields::new(decl.clone(), true, lit).unwrap(),
    );
    let entry = entry.id();
    let light = interaction(&decl, "light");
    let when = light.field("when").unwrap();

    assert!(
        module
            .run_formula::<bool>(&world, &host, entry, when)
            .is_err(),
        "without a read-through, the entry has no config"
    );
    host.set_read_through(|world, entity| world.get::<Through>(entity).map(|through| through.0));
    assert!(
        module
            .run_formula::<bool>(&world, &host, entry, when)
            .unwrap()
    );

    module
        .run_effect(&world, &host, entry, light.field("perform").unwrap())
        .unwrap()
        .apply(&mut world);
    let (_, lit) = scripted::get(&world, entry, &decl.key, true);
    assert_eq!(
        lit.unwrap().get("lit").unwrap().downcast_ref::<bool>(),
        Some(&true)
    );
    let (_, state) = scripted::get(&world, definition, &decl.key, true);
    assert!(state.is_none(), "the write stays on the entry");
    assert!(
        !module
            .run_formula::<bool>(&world, &host, entry, when)
            .unwrap()
    );
}

#[test]
fn a_write_to_an_entity_without_the_component_is_skipped() {
    let host = host_with_hatch();
    let src = r#"aspect Crank for Fixture {
        interaction open { caption: "Open", perform: { self.hatch.open = true } }
    }"#;
    let module = module(src, &host).unwrap();
    let decl = module.aspects()[0].clone();
    let mut world = World::new();
    let bare = world.spawn_empty().id();
    let perform = interaction(&decl, "open").field("perform").unwrap();
    module
        .run_effect(&world, &host, bare, perform)
        .unwrap()
        .apply(&mut world);
    assert!(world.get::<Hatch>(bare).is_none());
}

#[test]
fn bad_component_writes_are_errors() {
    let host = host_with_hatch();
    let cases = [
        (
            "perform: { self.seal.broken = true }",
            "Scripts may read seal but not write it",
        ),
        (
            "when: { self.hatch.open = true; true }, perform: {}",
            "Only an effect may write open",
        ),
        (
            "perform: { self.hatch.ajar = true }",
            "Unknown field: interactions::Hatch.ajar",
        ),
        (
            "perform: { self.hatch.open = 1 }",
            "Cannot assign type i32 to bool",
        ),
    ];
    for (fields, message) in cases {
        let src =
            format!("aspect A for Wall {{ interaction use {{ caption: \"Use\", {fields} }} }}");
        let err = module(&src, &host).unwrap_err();
        assert_eq!(err.to_string(), message, "{src}");
    }
}

#[test]
fn bad_interactions_are_errors() {
    let host = host();
    let aspect = |body: &str| {
        format!("aspect A for Wall {{ label: String = \"a\", state on: bool, {body} }}")
    };
    let cases = [
        (
            "interaction use { caption: \"Use\", perform: { on = true }, captoin: \"x\" }",
            "Interactions have no field captoin",
        ),
        (
            "interaction use { caption: \"Use\" }",
            "Interaction use must set perform",
        ),
        (
            "interaction use { caption: \"Use\", caption: \"Again\", perform: {} }",
            "Name redefinition: caption",
        ),
        (
            "interaction use { caption: \"Use\", perform: {} } interaction use { caption: \"Use\", perform: {} }",
            "Name redefinition: use",
        ),
        (
            "interaction use { caption: 3, perform: {} }",
            "caption must be a literal of type String",
        ),
        (
            "interaction use { caption: label, perform: {} }",
            "caption must be a literal of type String",
        ),
        (
            "interaction use { caption: \"Use\", when: 1, perform: {} }",
            "Cannot assign type i32 to bool",
        ),
        (
            "interaction use { caption: \"Use\", when: { on = true; on }, perform: {} }",
            "Only an effect may write on",
        ),
        (
            "interaction use { caption: \"Use\", perform: { label = \"b\" } }",
            "label is config; only state fields can be written",
        ),
    ];
    for (body, message) in cases {
        let src = aspect(body);
        let err = module(&src, &host).unwrap_err();
        assert_eq!(err.to_string(), message, "{src}");
    }
}

/// An effect embedded in an asset, as a dialogue option's `effect:` (D162).
fn embedded_effect(src: &str, host: &HostState) -> Result<ScriptModule, CompilationError> {
    future::block_on(compile_effect(
        "dialogue/test.dialogue.md",
        src,
        host,
        &mut NoImports,
        &[],
    ))
}

#[test]
fn an_embedded_effect_calls_commands_and_writes_components() {
    let mut host = host_with_ring();
    host.add_writable_component::<Hatch>("hatch");
    let module = embedded_effect(
        "ring(self, 2); self.hatch.open = true; ring(self, 3)",
        &host,
    )
    .unwrap();
    let mut world = World::new();
    let owner = world.spawn((Rung::default(), Hatch::default())).id();
    let effects = module.run_effect(&world, &host, owner, 0).unwrap();
    assert_eq!(effects.len(), 3);
    effects.apply(&mut world);
    assert_eq!(world.get::<Rung>(owner).unwrap().0, 5);
    assert!(world.get::<Hatch>(owner).unwrap().open);
}

#[test]
fn an_embedded_effect_has_no_state_of_its_own() {
    let host = host_with_ring();
    let err = embedded_effect("on = true", &host).unwrap_err();
    assert_eq!(err.to_string(), "Cannot assign to this expression");
}
