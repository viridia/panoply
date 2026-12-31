//! Quests as modules declare them: their stages, facts and actions, and what they refuse. Running
//! one is `panoply_quests`' to test.

use std::sync::Arc;

use bevy::ecs::{entity::Entity, resource::Resource, world::World};
use futures_lite::future;
use panoply_saga::{
    CompilationError, ExprType, HostParam, HostState, InvocationContext, ModuleResolver, NoImports,
    ScriptModule, ScriptVm, TokenLocation, TrackingScope, VMError, compile_effect, compile_formula,
    compile_module,
    quest::{QuestDecl, QuestInstance, QuestOutcome, QuestStage, RunningQuests},
    scripted::{self, MemberKind},
};

const LUNCH: &str = r#"
    #[accessor(free_lunch)]
    quest FreeLunch {
        title: "A Free Lunch",
        description: "The guardsman has not eaten.",

        derived seeking = stage in Accepted..Found;
        derived busy = seeking || can_deliver_soon();
        derived early = stage in ..Found;
        derived late = stage in Found..;
        derived middle = stage in Accepted..=Found;

        action accept { stage = Accepted }
        action deliver { if !busy { stage = Done } }

        stages {
            Accepted {
                hint: "Find the lunch, \
                       wherever it is.",
                next: Starved when hungry(),
                next: Found when { let full = !hungry(); full && seeking },
            }
            Found { }
            #[complete]
            Done { on enter { accept() } }
            #[fail]
            Starved { hint: "Too late." }
        }
    }

    fn can_deliver_soon() -> bool { false }
"#;

/// What `hungry()` returns.
#[derive(Resource)]
struct Hungry(bool);

fn host() -> HostState {
    let mut host = HostState::new();
    host.add_function(
        "hungry",
        |ctx: &mut InvocationContext| -> Result<(), VMError> {
            let hungry = ctx.resource::<Hungry>().is_some_and(|hungry| hungry.0);
            ctx.ret(hungry)
        },
        Vec::new(),
        ExprType::Boolean,
    );
    host
}

fn module(src: &str, host: &HostState) -> Result<Arc<ScriptModule>, CompilationError> {
    future::block_on(compile_module(
        "quests/lunch.saga",
        src,
        host,
        &mut NoImports,
    ))
    .map(ScriptModule::share)
}

fn spawn(world: &mut World, quest: &QuestDecl, stage: QuestStage) -> Entity {
    let state = quest.state_at(stage).unwrap();
    let mut entity = world.spawn_empty();
    scripted::insert(&mut entity, state);
    entity.id()
}

fn stage_of(world: &World, entity: Entity, quest: &QuestDecl) -> QuestStage {
    let (_, state) = scripted::get(world, entity, &quest.state.key, true);
    let stage = state.unwrap().get(QuestDecl::STAGE).unwrap();
    *stage.downcast_ref().unwrap()
}

#[test]
fn a_module_declares_a_quest() {
    let module = module(LUNCH, &host()).unwrap();
    let [quest] = module.quests() else {
        panic!("{:?}", module.quests())
    };
    // Neither the editor nor an exemplar sees its state as an aspect.
    assert!(module.aspects().is_empty());
    assert!(module.self_aspects().is_empty());
    assert_eq!(&*quest.state.key, "quests::lunch::FreeLunch");
    assert_eq!(quest.accessor, "free_lunch");
    assert!(Arc::ptr_eq(quest, module.quest("free_lunch").unwrap()));
    assert!(Arc::ptr_eq(&quest.state.module().unwrap(), &module));
    assert_eq!(quest.title, "A Free Lunch");

    let stages: Vec<_> = quest
        .stages
        .iter()
        .map(|stage| (stage.name.as_str(), stage.outcome, stage.on_enter.is_some()))
        .collect();
    assert_eq!(
        stages,
        [
            ("Accepted", None, false),
            ("Found", None, false),
            ("Done", Some(QuestOutcome::Completed), true),
            ("Starved", Some(QuestOutcome::Failed), false),
        ]
    );
    let accepted = quest.stage_named("Accepted").unwrap();
    let next: Vec<_> = quest
        .stage(accepted)
        .unwrap()
        .next
        .iter()
        .map(|next| (next.target, next.when.source.as_str()))
        .collect();
    assert_eq!(
        next,
        [
            (QuestStage(4), "hungry()"),
            (QuestStage(2), "{ let full = !hungry(); full && seeking }")
        ]
    );

    // A stage without a hint shows the quest's description, and unstarted shows nothing.
    assert_eq!(
        quest.hint(accepted),
        Some("Find the lunch, wherever it is.")
    );
    assert_eq!(
        quest.hint(QuestStage(2)),
        Some("The guardsman has not eaten.")
    );
    assert_eq!(quest.hint(QuestStage::UNSTARTED), None);
}

#[test]
fn facts_follow_the_stage() {
    let host = host();
    let module = module(LUNCH, &host).unwrap();
    let quest = &module.quests()[0];
    // Each fact, and the stages it holds at, from unstarted (0) to Starved (4).
    let facts: [(&str, &[i32]); 9] = [
        ("unstarted", &[0]),
        ("active", &[1, 2]),
        ("completed", &[3]),
        ("failed", &[4]),
        ("seeking", &[1]),
        ("busy", &[1]),
        ("early", &[0, 1]),
        ("late", &[2, 3, 4]),
        ("middle", &[1, 2]),
    ];
    for (fact, stages) in facts {
        let index = quest.state.member(MemberKind::Derived, fact).unwrap();
        for stage in 0..=4 {
            let mut world = World::new();
            let entity = spawn(&mut world, quest, QuestStage(stage));
            let holds: bool = module.run_formula(&world, &host, entity, index).unwrap();
            assert_eq!(holds, stages.contains(&stage), "{fact} at {stage}");
        }
    }
    assert!(quest.state.member(MemberKind::Derived, "accept").is_none());
}

#[test]
fn actions_move_the_stage() {
    let host = host();
    let module = module(LUNCH, &host).unwrap();
    let quest = &module.quests()[0];
    let mut world = World::new();
    let entity = spawn(&mut world, quest, QuestStage::UNSTARTED);
    let run = |world: &mut World, index: usize| {
        let effects = module.run_effect(world, &host, entity, index).unwrap();
        effects.apply(world);
        stage_of(world, entity, quest).0
    };
    let action = |name: &str| quest.state.member(MemberKind::Action, name).unwrap();
    assert_eq!(run(&mut world, action("accept")), 1);
    // Its own fact, `busy`, stops it.
    assert_eq!(run(&mut world, action("deliver")), 1);
    let found = quest.state_at(QuestStage(2)).unwrap();
    scripted::insert(&mut world.entity_mut(entity), found);
    assert_eq!(run(&mut world, action("deliver")), 3);
    // A hook is an effect of the same kind, and calls the quest's own actions.
    let on_enter = quest.stage(QuestStage(3)).unwrap().on_enter.unwrap();
    assert_eq!(run(&mut world, on_enter), 1);
}

#[test]
fn ranges_hold_any_ordered_type() {
    let host = host();
    let cases = [
        ("3 in 0..3", false),
        ("3 in 0..=3", true),
        ("-1 in -2..0", true),
        ("5 in ..3", false),
        ("5 in 3..", true),
        ("5 in 3.. && false", false),
        ("1 + 1 in 2..(1 + 2)", true),
        ("0.5 in 0.0..1.0", true),
        ("1.5 in 1. ..=1.5", true),
        ("{ let index = 4; index in 0..10 }", true),
        // The block is the `if`'s, not the range's upper bound.
        ("if 5 in 3.. { true } else { false }", true),
    ];
    for (src, expected) in cases {
        let formula = future::block_on(compile_formula(
            "test",
            src,
            &host,
            &mut NoImports,
            ExprType::Boolean,
            &[],
        ))
        .unwrap_or_else(|err| panic!("{src}: {err}"));
        let mut world = World::new();
        let owner = world.spawn_empty().id();
        let holds: bool = formula.run_formula(&world, &host, owner, 0).unwrap();
        assert_eq!(holds, expected, "{src}");
    }
}

#[test]
fn bad_quests_are_errors() {
    let host = host();
    let stages = "stages { A { hint: \"a\", next: B when true } #[complete] B { hint: \"b\" } }";
    let bare = |items: &str| format!("quest Q {{ title: \"Q\", {items} {stages} }}");
    let with = |items: &str| format!("#[accessor(q)] {}", bare(items));
    let staged =
        |stages: &str| format!("#[accessor(q)] quest Q {{ title: \"Q\", stages {{ {stages} }} }}");
    let cases = [
        // What a quest holds.
        (format!("quest Q {{ {stages} }}"), "Q needs title"),
        (bare(""), "Q needs #[accessor(name)]"),
        (
            format!("{} {}", with(""), with("").replace("quest Q", "quest R")),
            "Name redefinition: q",
        ),
        (
            "#[accessor(q)] quest Q { title: \"Q\" }".into(),
            "Expected at least one stage",
        ),
        (with("reward: \"gold\","), "A quest has no field reward"),
        (
            with("description: 3,"),
            "description must be a literal of type String",
        ),
        (with("on enter { }"), "There is no hook enter here"),
        (
            format!("#[icon(\"a.png\")] {}", with("")),
            "Unknown attribute: #[icon]",
        ),
        (format!("{0} {0}", with("")), "Name redefinition: Q"),
        (
            format!("aspect Q for Wall {{ }} {}", with("")),
            "Name redefinition: Q",
        ),
        (format!("fn Q() {{ }} {}", with("")), "Name redefinition: Q"),
        // Names, all of which a formula uses bare.
        (with("derived A = true;"), "Name redefinition: A"),
        (with("action active { }"), "Name redefinition: active"),
        (
            with("derived x = true; action x { }"),
            "Name redefinition: x",
        ),
        // Roles.
        (
            with("role A = actor(\"a\") { lines: [\"x\"] }"),
            "Name redefinition: A",
        ),
        (
            with("role guard = prop(\"a\") { lines: [\"x\"] }"),
            "Expected a role as actor(\"label\")",
        ),
        (
            with("role guard = actor(3) { lines: [\"x\"] }"),
            "Expected a role as actor(\"label\")",
        ),
        (with("role guard = actor(\"a\") { }"), "guard needs lines"),
        (
            with("role guard = actor(\"a\") { lines: [\"x\"], present: true }"),
            "A role has no field present",
        ),
        (
            with("role guard = actor(\"a\") { lines: \"x\" }"),
            "Expected a list of dialogue sets, each a string",
        ),
        // Settings.
        (with("setting A = location(\"a\");"), "Name redefinition: A"),
        (
            with("setting inn = actor(\"a\");"),
            "Expected a setting as location(\"name\")",
        ),
        (
            with("setting inn = location(3);"),
            "Expected a setting as location(\"name\")",
        ),
        (
            with("setting inn = location(\"a\"); derived x = inn;"),
            "Cannot assign type String to bool",
        ),
        // Stages.
        (
            staged("A { }"),
            "Stage A needs a hint, since its quest has no description",
        ),
        (
            staged("A { hint: \"a\", next: C when true }"),
            "Unknown stage: C",
        ),
        (
            staged("#[complete] A { hint: \"a\", next: A when true }"),
            "The quest ends at A, which leads nowhere",
        ),
        (
            staged("A { hint: \"a\", on leave { } }"),
            "There is no hook leave here",
        ),
        (
            staged("A { hint: \"a\", on enter { } on enter { } }"),
            "Name redefinition: on enter",
        ),
        (
            staged("A { hint: \"a\", marker: \"b\" }"),
            "A stage has no field marker",
        ),
        (
            staged("#[complete] #[fail] A { hint: \"a\" }"),
            "Expected one of #[complete] and #[fail]",
        ),
        (
            staged("#[done] A { hint: \"a\" }"),
            "Unknown attribute: #[done]",
        ),
        (
            staged("A { hint: \"a\", next: A when 1 }"),
            "Cannot assign type i32 to bool",
        ),
        // Formulas change nothing.
        (
            with("action go { stage = B } derived gone = go();"),
            "Only an effect may call go",
        ),
        (
            staged("A { hint: \"a\", next: A when go() } } action go { stage = A "),
            "Only an effect may call go",
        ),
        (
            with("action go { stage = B } derived gone = { go(); true };"),
            "Only an effect may call go",
        ),
        (
            with("derived gone = { stage = B; true };"),
            "Only an effect may write stage",
        ),
        // A stage is no number.
        (
            with("action go { stage = 2 }"),
            "Cannot assign type i32 to stage",
        ),
        (
            with("action go { stage += A }"),
            "Invalid types for binary operator +: stage and stage",
        ),
        (
            with("derived x = stage > 1;"),
            "Cannot assign type i32 to stage",
        ),
        // Facts call only those above them.
        (
            with("derived x = y; derived y = x;"),
            "A derived may use only those declared above it, and y is not",
        ),
        (
            with("derived x = x;"),
            "A derived may use only those declared above it, and x is not",
        ),
        (with("derived x = 3;"), "Cannot assign type i32 to bool"),
        (
            with("derived x = self == self;"),
            "A quest is not an instance, so it has no self",
        ),
        // Nor other quests, nor itself from outside.
        (
            with("derived x = quests.q.active;"),
            "Not supported yet: quests named here",
        ),
        (
            staged("A { hint: \"a\", next: A when quests.q.active }"),
            "Not supported yet: quests named here",
        ),
    ];
    for (src, message) in cases {
        let err = module(&src, &host).unwrap_err();
        assert_eq!(err.to_string(), message, "{src}");
    }
}

#[test]
fn a_role_names_its_actor_and_lines() {
    let src = r#"#[accessor(q)] quest Q {
        title: "Q",
        role guard = actor("lunch-guard") {
            lines: ["dialogue/lunch.dialogue.md#Guard", "dialogue/lunch.dialogue.md#Late"],
        }
        role cook = actor("cook") { lines: ["dialogue/lunch.dialogue.md#Cook"] }
        stages { A { hint: "a" } }
    }"#;
    let module = module(src, &host()).unwrap();
    let roles: Vec<_> = module.quests()[0]
        .roles
        .iter()
        .map(|role| (role.name.as_str(), role.label.as_str(), role.lines.len()))
        .collect();
    assert_eq!(roles, [("guard", "lunch-guard", 2), ("cook", "cook", 1)]);
}

/// A setting is its location's name wherever the quest's formulas use it.
#[test]
fn a_setting_names_a_location() {
    let mut host = host();
    host.add_function(
        "is_inn",
        |ctx: &mut InvocationContext| -> Result<(), VMError> {
            let is_inn = ctx.arg::<&str>()? == "tambry.inn";
            ctx.ret(is_inn)
        },
        vec![HostParam {
            name: "location".into(),
            ty: ExprType::String,
        }],
        ExprType::Boolean,
    );
    let src = r#"#[accessor(q)] quest Q {
        title: "Q",
        setting inn = location("tambry.inn");
        setting mill = location("tambry.mill");
        derived at_inn = is_inn(inn);
        derived at_mill = is_inn(mill);
        stages { A { hint: "a" } }
    }"#;
    let module = module(src, &host).unwrap();
    let quest = &module.quests()[0];
    let settings: Vec<_> = quest
        .settings
        .iter()
        .map(|setting| (setting.name.as_str(), setting.location.as_str()))
        .collect();
    assert_eq!(settings, [("inn", "tambry.inn"), ("mill", "tambry.mill")]);
    let world = World::new();
    let holds = |fact| {
        let index = quest.state.member(MemberKind::Derived, fact).unwrap();
        let owner = Entity::PLACEHOLDER;
        let value: bool = module.run_formula(&world, &host, owner, index).unwrap();
        value
    };
    assert!(holds("at_inn") && !holds("at_mill"));
}

/// Resolves the quests of one module.
struct QuestsOf(Arc<ScriptModule>);

impl ModuleResolver for QuestsOf {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        NoImports.resolve(location, package, path).await
    }

    async fn quest(
        &mut self,
        location: TokenLocation,
        name: &str,
    ) -> Result<Arc<QuestDecl>, CompilationError> {
        self.0
            .quest(name)
            .cloned()
            .ok_or_else(|| CompilationError::UnknownQuest(location, name.into()))
    }
}

fn formula(
    src: &str,
    host: &HostState,
    module: &Arc<ScriptModule>,
) -> Result<ScriptModule, CompilationError> {
    let mut resolver = QuestsOf(module.clone());
    let typ = ExprType::Boolean;
    future::block_on(compile_formula("test", src, host, &mut resolver, typ, &[]))
}

fn effect(
    src: &str,
    host: &HostState,
    module: &Arc<ScriptModule>,
) -> Result<ScriptModule, CompilationError> {
    let mut resolver = QuestsOf(module.clone());
    future::block_on(compile_effect("test", src, host, &mut resolver, &[]))
}

/// A formula reads a quest's facts, and an effect runs its actions, on the quest's entity, and
/// goes on with its own `self`.
#[test]
fn formulas_and_effects_name_a_running_quest() {
    let mut host = host();
    let same = |name: &str| HostParam {
        name: name.into(),
        ty: ExprType::Entity,
    };
    host.add_function(
        "same",
        |ctx: &mut InvocationContext| -> Result<(), VMError> {
            let (a, b): (Entity, Entity) = (ctx.arg()?, ctx.arg()?);
            ctx.ret(a == b)
        },
        vec![same("a"), same("b")],
        ExprType::Boolean,
    );
    let module = module(LUNCH, &host).unwrap();
    let quest = &module.quests()[0];
    let mut world = World::new();
    world.init_resource::<RunningQuests>();
    let speaker = world.spawn_empty().id();

    let seeking = formula("quests.free_lunch.seeking", &host, &module).unwrap();
    let read = |world: &World| seeking.run_formula::<bool>(world, &host, speaker, 0);
    let not_running = Err(VMError::QuestNotRunning("free_lunch".into()));
    assert_eq!(read(&world), not_running);

    let entity = spawn(&mut world, quest, QuestStage::UNSTARTED);
    let instance = QuestInstance::new(quest.clone()).unwrap();
    world.entity_mut(entity).insert(instance);
    assert_eq!(read(&world), Ok(false));

    let accept = effect("quests.free_lunch.accept();", &host, &module).unwrap();
    let writes = accept.run_effect(&world, &host, speaker, 0).unwrap();
    writes.apply(&mut world);
    assert_eq!(stage_of(&world, entity, quest).0, 1);
    assert_eq!(read(&world), Ok(true));

    // `self` is the speaker's again once the fact returns.
    let src = "let me = self; quests.free_lunch.seeking && same(me, self)";
    let after = formula(src, &host, &module).unwrap();
    assert_eq!(after.run_formula(&world, &host, speaker, 0), Ok(true));

    world.despawn(entity);
    assert_eq!(read(&world), not_running);
}

/// An evaluation tracks the quest it names, so that a reaction would notice the quest starting,
/// its stage changing and its declaration being replaced.
#[test]
fn a_formula_tracks_the_quest_it_names() {
    let host = host();
    let module = module(LUNCH, &host).unwrap();
    let quest = &module.quests()[0];
    let mut world = World::new();
    world.init_resource::<RunningQuests>();
    let seeking = formula("quests.free_lunch.seeking", &host, &module).unwrap();
    let changed = |world: &mut World, change: &dyn Fn(&mut World)| {
        let mut tracking = TrackingScope::default();
        let _ = ScriptVm::new(world, &host, &mut tracking).run(&seeking, ScriptModule::DEFAULT);
        let last_run = world.change_tick();
        world.increment_change_tick();
        change(world);
        let this_run = world.change_tick();
        tracking.changed_since(world, last_run, this_run)
    };
    let start = |world: &mut World| {
        let entity = spawn(world, quest, QuestStage::UNSTARTED);
        let instance = QuestInstance::new(quest.clone()).unwrap();
        world.entity_mut(entity).insert(instance);
    };
    let entity = |world: &World| world.resource::<RunningQuests>().get("free_lunch").unwrap();
    assert!(changed(&mut world, &start));
    assert!(!changed(&mut world, &|_| {}));
    assert!(changed(&mut world, &|world| {
        let state = quest.state_at(QuestStage(1)).unwrap();
        let entity = entity(world);
        scripted::insert(&mut world.entity_mut(entity), state);
    }));
    assert!(changed(&mut world, &|world| {
        let entity = entity(world);
        let instance = QuestInstance::new(quest.clone()).unwrap();
        world.entity_mut(entity).insert(instance);
    }));
}

#[test]
fn bad_names_of_quests_are_errors() {
    let host = host();
    let module = module(LUNCH, &host).unwrap();
    // Each formula, what is wrong, and the text the error is located at.
    let formulas = [
        ("quests.lunch.active", "Unknown quest: lunch", "lunch"),
        (
            "true && quests.free_lunch.hungry",
            "Quest free_lunch has no fact or action hungry",
            "hungry",
        ),
        (
            "quests.free_lunch.stage == 1",
            "Quest free_lunch has no fact or action stage",
            "stage",
        ),
        (
            "{ quests.free_lunch.accept(); true }",
            "Only an effect may call accept",
            "accept",
        ),
        (
            "quests.free_lunch",
            "Expected a quest's fact or action, as quests.name.fact",
            "quests",
        ),
        (
            "let quests = true; quests",
            "Name redefinition: quests",
            "let quests = true;",
        ),
        (
            "quests.free_lunch.active()",
            "Call expression requires function",
            "quests.free_lunch.active()",
        ),
    ];
    for (src, message, at) in formulas {
        let err = formula(src, &host, &module).unwrap_err();
        assert_eq!(err.to_string(), message, "{src}");
        let span = err.location();
        assert_eq!(&src[span.start()..span.end()], at, "{src}");
    }
    // An action named without its call does nothing, so it is refused.
    for src in ["quests.free_lunch.accept;", "quests.free_lunch.accept"] {
        assert!(effect(src, &host, &module).is_err(), "{src}");
    }
    let err = future::block_on(compile_formula(
        "test",
        "quests.free_lunch.active",
        &host,
        &mut NoImports,
        ExprType::Boolean,
        &[],
    ))
    .unwrap_err();
    assert_eq!(err.to_string(), "Not supported yet: quests named here");
}

/// A module's functions name quests as a formula does, several sharing one list of the members
/// they name.
#[test]
fn a_modules_functions_name_quests() {
    let host = host();
    let lunch = module(LUNCH, &host).unwrap();
    let quest = &lunch.quests()[0];
    let compile = |src: &str| {
        let mut resolver = QuestsOf(lunch.clone());
        future::block_on(compile_module("test.saga", src, &host, &mut resolver))
    };
    let src = r#"
        fn started() -> bool { quests.free_lunch.active }
        fn over() -> bool { quests.free_lunch.completed || quests.free_lunch.failed }
        fn running() -> bool { quests.free_lunch.active && !over() }
    "#;
    let named = compile(src).unwrap().share();
    let mut world = World::new();
    world.init_resource::<RunningQuests>();
    let entity = spawn(&mut world, quest, QuestStage::UNSTARTED);
    let instance = QuestInstance::new(quest.clone()).unwrap();
    world.entity_mut(entity).insert(instance);
    // Each stage, and what `started`, `over` and `running` answer at it.
    for (stage, expected) in [
        (0, [false, false, false]),
        (1, [true, false, true]),
        (3, [false, true, false]),
        (4, [false, true, false]),
    ] {
        let state = quest.state_at(QuestStage(stage)).unwrap();
        scripted::insert(&mut world.entity_mut(entity), state);
        let answers = [0, 1, 2].map(|index| {
            named
                .run_formula::<bool>(&world, &host, Entity::PLACEHOLDER, index)
                .unwrap()
        });
        assert_eq!(answers, expected, "at {stage}");
    }

    let err = compile("fn f() -> bool { quests.supper.active }").unwrap_err();
    assert_eq!(err.to_string(), "Unknown quest: supper");
    let err = compile("fn f() -> bool { quests.free_lunch.accept(); true }").unwrap_err();
    assert!(
        err.to_string()
            .starts_with("Only an effect may call accept")
    );
}

/// A module's functions cannot see its quests' stages, which are private to them (D198).
#[test]
fn stages_are_private_to_their_quest() {
    let host = host();
    let src = format!("{LUNCH} fn f() -> bool {{ stage == Done }}");
    let err = module(&src, &host).unwrap_err();
    assert_eq!(err.to_string(), "Can't find the name 'stage' in this scope");
    // An action may use a fact declared below it.
    let src = r#"#[accessor(q)] quest Q {
        title: "Q",
        action go { if ready { stage = A } }
        derived ready = unstarted;
        stages { A { hint: "a" } }
    }"#;
    module(src, &host).unwrap();
}
