//! Imports between modules: names bound by item and by namespace, calls into other modules, tasks
//! expanded from them, aspects required and read through them, and the errors they report.

use std::sync::Arc;

use bevy::{
    ecs::{component::Component, entity::Entity, world::World},
    platform::collections::HashMap,
    reflect::{FromReflect, Reflect},
};
use futures_lite::future;
use panoply_saga::{
    CompilationError, HostState, ModuleResolver, ScriptModule, ScriptVm, TokenLocation,
    TrackingScope, compile_module,
    scripted::{GoalNodeDecl, SourceLine},
};

/// Resolves imports among modules already compiled, by path. Compiling, [`compile`], goes in
/// the order its files are given, so each module's imports come before it. Cycles are the asset
/// loader's to find (`loads_imports_and_refuses_cycles`, below).
struct Compiled(HashMap<String, Arc<ScriptModule>>);

impl ModuleResolver for Compiled {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        match (package, self.0.get(path)) {
            (None, Some(module)) => Ok(module.clone()),
            _ => Err(CompilationError::UnresolvedImport(
                location,
                path.into(),
                String::new(),
            )),
        }
    }
}

/// The last of `files`, compiled after the others, in order, each importing those before it.
fn compile(
    host: &HostState,
    files: &[(&'static str, &'static str)],
) -> Result<Arc<ScriptModule>, CompilationError> {
    let mut resolver = Compiled(HashMap::default());
    let mut last = None;
    for (path, src) in files {
        let module = future::block_on(compile_module(path, src, host, &mut resolver))
            .map(ScriptModule::share)?;
        resolver.0.insert(path.to_string(), module.clone());
        last = Some(module);
    }
    Ok(last.expect("a file to compile"))
}

fn run_i32(module: &ScriptModule, function: &str, host: &HostState) -> i32 {
    let world = World::new();
    let mut tracking = TrackingScope::default();
    let mut vm = ScriptVm::new(&world, host, &mut tracking);
    vm.owner = Entity::PLACEHOLDER;
    vm.run_as(module, function).unwrap()
}

const MATH: &str = r#"
    pub fn double(x: i32) -> i32 { x * 2 }
    pub fn quadruple(x: i32) -> i32 { double(double(x)) }
    fn hidden() -> i32 { 0 }
"#;

#[test]
fn imported_functions_run_in_their_module() {
    let host = HostState::new();
    let module = compile(
        &host,
        &[
            ("util/math.saga", MATH),
            (
                "util/both.saga",
                // `super::` is the importer's own directory; `quadruple` calls `double`, its
                // module's, which this module never imports.
                r#"import super::math::{quadruple};
                   import package::util::math;
                   pub fn test() -> i32 { quadruple(1) + math::double(10) }"#,
            ),
        ],
    )
    .unwrap();
    assert_eq!(run_i32(&module, "test", &host), 24);
}

#[test]
fn calls_chain_across_modules() {
    let host = HostState::new();
    let module = compile(
        &host,
        &[
            ("math.saga", MATH),
            (
                "middle.saga",
                "import package::math::{quadruple}; pub fn sixteen() -> i32 { quadruple(4) }",
            ),
            (
                "top.saga",
                "import package::middle::sixteen; fn test() -> i32 { sixteen() + 1 }",
            ),
        ],
    )
    .unwrap();
    assert_eq!(run_i32(&module, "test", &host), 17);
}

#[test]
fn import_errors() {
    let host = HostState::new();
    let error = |src: &'static str| {
        compile(&host, &[("math.saga", MATH), ("top.saga", src)]).unwrap_err()
    };
    assert!(matches!(
        error("import package::math::{hidden};"),
        CompilationError::PrivateImport(..)
    ));
    assert!(matches!(
        error("import package::math; fn f() -> i32 { math::hidden() }"),
        CompilationError::PrivateImport(..)
    ));
    assert!(matches!(
        error("import package::math::{missing};"),
        CompilationError::UnresolvedImport(..)
    ));
    assert!(matches!(
        error("import package::nowhere::{f};"),
        CompilationError::UnresolvedImport(..)
    ));
    assert!(matches!(
        error("import package::math::{double}; fn double() -> i32 { 1 }"),
        CompilationError::FunctionRedefinition(..)
    ));
    assert!(matches!(
        error("import package::math::{double}; import package::math::{double};"),
        CompilationError::NameRedefinition(..)
    ));
    // Above the source's root.
    assert!(matches!(
        error("import super::super::math::{double};"),
        CompilationError::UnresolvedImport(..)
    ));
}

/// Stand-ins for the goal types a game registers.
#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Seq {
    looping: bool,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Pose {
    clip: String,
    hold: Option<f32>,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Wander {
    area: String,
}

#[derive(Reflect, Debug, PartialEq)]
enum Band {
    Idle,
    Social,
}

fn goal_host() -> HostState {
    let mut host = HostState::new();
    host.add_goal::<Seq>("Sequence");
    host.add_goal::<Pose>("Pose");
    host.add_goal::<Wander>("Wander");
    host.set_goal_priority::<Band>();
    host
}

const WORK: &str = r#"// Work.
pub task Sweep(area: String, hold: f32 = 3) {
    Sequence [
        Wander { area },
        Pose { clip: "WorkBroom", hold },
    ]
}

pub task Rest {
    Pose { clip: "Rest" }
}

task Secret {
    Pose { clip: "Hush" }
}
"#;

fn value<T: FromReflect>(node: &GoalNodeDecl) -> T {
    T::from_reflect(node.value.as_partial_reflect()).unwrap()
}

fn line(source: &SourceLine) -> (&str, u32) {
    (&source.path, source.line)
}

#[test]
fn imported_tasks_expand_from_their_module() {
    let host = goal_host();
    let module = compile(
        &host,
        &[
            ("behaviors/work.saga", WORK),
            (
                "behaviors/town.saga",
                r#"import package::behaviors::work::{Sweep};
import package::behaviors::work;
aspect Sweeper for Actor {
    goals {
        Sequence { looping: true, priority: Social } [
            Sweep { area: "town.square" },
            work::Rest,
        ],
    }
}"#,
            ),
        ],
    )
    .unwrap();
    let root = &module.aspects()[0].goals[0];
    let [sweep, rest] = &root.children[..] else {
        panic!("{root:?}")
    };
    // The task's nodes are located in its own module, reached through the use in this one.
    assert_eq!(line(&sweep.source), ("behaviors/work.saga", 3));
    let via: Vec<_> = sweep.via.iter().map(line).collect();
    assert_eq!(via, [("behaviors/town.saga", 6)]);
    let [wander, pose] = &sweep.children[..] else {
        panic!("{sweep:?}")
    };
    // `Wander { area }`, shorthand for `area: area`, the argument; `hold` its default.
    assert_eq!(
        value::<Wander>(wander),
        Wander {
            area: "town.square".into()
        }
    );
    assert_eq!(
        value::<Pose>(pose),
        Pose {
            clip: "WorkBroom".into(),
            hold: Some(3.0),
        }
    );
    assert_eq!(line(&rest.source), ("behaviors/work.saga", 10));
}

#[test]
fn imported_task_errors() {
    let host = goal_host();
    let error = |src: &'static str| {
        let files = [("work.saga", WORK), ("town.saga", src)];
        let module = compile(&host, &files).unwrap();
        let (_, err) = &module.disabled_aspects()[0];
        format!("{err}")
    };
    let private = error(
        "import package::work; aspect A for Actor { goals { work::Secret } }",
    );
    assert!(private.contains("private"), "{private}");
    // A formula in an imported task compiles in the module using it, whose names are not the
    // task's module's, so it is refused, and reported at the use, with its place in the task.
    let files = [
        (
            "watch.saga",
            "pub task Watch { Pose { clip: \"Look\", when: alert() } }\n\
             fn alert() -> bool { true }",
        ),
        (
            "town.saga",
            "import package::watch::{Watch}; aspect A for Actor { goals { Watch } }",
        ),
    ];
    let module = compile(&host, &files).unwrap();
    let (_, err) = &module.disabled_aspects()[0];
    let CompilationError::InTask(_, task, message) = err else {
        panic!("{err:?}")
    };
    assert_eq!(task, "Watch");
    assert!(message.starts_with("watch.saga:1:"), "{message}");
    assert!(message.contains("a formula in an imported task"), "{message}");
}

#[test]
fn shorthand_compiles_as_its_long_form() {
    let host = goal_host();
    let tree = |task: &'static str| {
        let files = [(
            "town.saga",
            if task == "short" {
                "task T(area: String) { Wander { area } } aspect A for Actor { goals { T { area: \"x\" } } }"
            } else {
                "task T(area: String) { Wander { area: area } } aspect A for Actor { goals { T { area: \"x\" } } }"
            },
        )];
        let module = compile(&host, &files).unwrap();
        value::<Wander>(&module.aspects()[0].goals[0])
    };
    assert_eq!(tree("short"), tree("long"));
}

const LOCKS: &str = r#"
#[accessor(lock)]
aspect Lock for Container, Door {
    state locked: bool = false,
}
"#;

#[test]
fn aspects_are_required_and_read_through_imports() {
    let host = HostState::new();
    for src in [
        r#"import package::scripts::lock::{Lock};
           #[require(Lock)]
           aspect Chest for Container { }
           pub fn shut() -> bool { self.lock.locked }"#,
        r#"import package::scripts::lock;
           #[require(lock::Lock)]
           aspect Chest for Container { }
           pub fn shut() -> bool { self.lock.locked }"#,
    ] {
        let files = [("scripts/lock.saga", LOCKS), ("scripts/chest.saga", src)];
        let module = compile(&host, &files).unwrap();
        let chest = &module.aspects()[0];
        assert_eq!(&chest.requires[..], [Arc::from("scripts::lock::Lock")]);
        // The required aspect is found among the module's, for its defaults.
        let keys: Vec<_> = module
            .required_decls()
            .iter()
            .map(|decl| &*decl.key)
            .collect();
        assert_eq!(keys, ["scripts::chest::Chest", "scripts::lock::Lock"]);
        let read: Vec<_> = module.self_aspects().iter().map(|a| &*a.key).collect();
        assert_eq!(read, ["scripts::lock::Lock"]);
    }
}
