//! Goal trees declared in SAGA: a package's `goals` block, tasks expanded in place, constants
//! built through reflection, node fields, and errors that disable only their aspect (D108).

use std::sync::Arc;

use bevy::{
    ecs::{component::Component, entity::Entity, world::World},
    math::Vec3,
    reflect::{FromReflect, Reflect},
};
use futures_lite::future;
use panoply_saga::{
    CompilationError, Formula, HostState, NoImports, Required, ScriptModule, compile_module,
    scripted::{self, GoalNodeDecl, ScriptedFields},
};

/// Stand-ins for the goal types a game registers.
#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Seq {
    looping: bool,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Pick {
    no_repeat: bool,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Pose {
    #[reflect(@Required)]
    clip: String,
    hold: Option<f32>,
}

#[derive(Reflect, Debug, PartialEq)]
enum Target {
    Point(Vec3),
    Named(String),
}

impl Default for Target {
    fn default() -> Self {
        Self::Point(Vec3::ZERO)
    }
}

#[derive(Reflect, Default, Debug, PartialEq)]
enum Pace {
    #[default]
    Walk,
    Run,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Go {
    to: Target,
    pace: Pace,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Repeat {
    count: Option<u32>,
    clips: Vec<String>,
}

#[derive(Component, Reflect, Default, Debug, PartialEq)]
struct Idle;

#[derive(Component, Reflect, Default, Debug)]
struct Face {
    #[reflect(@Required)]
    target: Formula<Entity>,
}

#[derive(Reflect, Debug, PartialEq)]
enum Band {
    Idle,
    Social,
}

#[derive(Reflect, Debug, PartialEq)]
enum Lane {
    Body,
    Voice,
}

fn host() -> HostState {
    let mut host = HostState::new();
    host.add_goal::<Seq>("Sequence");
    host.add_weighted_goal::<Pick>("Random");
    host.add_goal::<Pose>("Pose");
    host.add_goal::<Go>("Travel");
    host.add_goal::<Repeat>("Repeat");
    host.add_goal::<Idle>("Idle");
    host.add_goal::<Face>("Face");
    host.set_goal_priority::<Band>();
    host.set_goal_lane::<Lane>();
    host
}

const PATH: &str = "behaviors/test.saga";

fn module(src: &str) -> Result<Arc<ScriptModule>, CompilationError> {
    future::block_on(compile_module(PATH, src, &host(), &mut NoImports)).map(ScriptModule::share)
}

/// The module `src`, which disables none of its aspects.
fn compiled(src: &str) -> Arc<ScriptModule> {
    let module = module(src).unwrap();
    assert!(
        module.disabled_aspects().is_empty(),
        "{:?}",
        module.disabled_aspects()
    );
    module
}

fn value<T: FromReflect>(node: &GoalNodeDecl) -> T {
    T::from_reflect(node.value.as_partial_reflect()).unwrap()
}

#[test]
fn nodes_set_their_fields_on_the_goals_default() {
    let module = compiled(
        r#"aspect Guard for Actor {
            goals {
                Idle { priority: Social, timeout: 5, cooldown: 2.5, lane: Voice, weight: 3 },
                Sequence { looping: true } [
                    Travel { to: Point([5.5, -0.02, 6]), pace: Run },
                    Travel { to: Named("gate") },
                    Random [
                        Pose { clip: "Wave" },
                        Pose { clip: "Labor", hold: 4, weight: 2 },
                    ],
                    Repeat { count: 3, clips: ["a", "b"] },
                ],
            }
        }"#,
    );
    let goals = &module.aspects()[0].goals;
    assert_eq!(goals.len(), 2);
    let idle = &goals[0];
    assert_eq!(idle.goal.name, "Idle");
    assert_eq!(
        idle.priority
            .as_ref()
            .and_then(|p| Band::from_reflect(p.as_ref())),
        Some(Band::Social)
    );
    assert_eq!(
        idle.lane
            .as_ref()
            .and_then(|l| Lane::from_reflect(l.as_ref())),
        Some(Lane::Voice)
    );
    assert_eq!(
        (idle.timeout, idle.cooldown, idle.weight),
        (Some(5.0), Some(2.5), Some(3.0))
    );

    let sequence = &goals[1];
    assert_eq!(value::<Seq>(sequence), Seq { looping: true });
    let [travel, named, random, repeat] = &sequence.children[..] else {
        panic!("{:?}", sequence.children);
    };
    assert_eq!(
        value::<Go>(travel),
        Go {
            to: Target::Point(Vec3::new(5.5, -0.02, 6.0)),
            pace: Pace::Run
        }
    );
    assert_eq!(value::<Go>(named).to, Target::Named("gate".into()));
    let labor = &random.children[1];
    assert_eq!(
        value::<Pose>(labor),
        Pose {
            clip: "Labor".into(),
            hold: Some(4.0)
        }
    );
    assert_eq!(labor.weight, Some(2.0));
    assert_eq!(value::<Pose>(&random.children[0]).hold, None);
    assert_eq!(
        value::<Repeat>(repeat),
        Repeat {
            count: Some(3),
            clips: vec!["a".into(), "b".into()]
        }
    );

    // Each node knows the line that wrote it.
    assert_eq!(sequence.source.to_string(), format!("{PATH}:4:17"));
    assert_eq!(labor.source.line, 9);
    assert!(labor.via.is_empty());
}

#[test]
fn tasks_expand_where_they_are_used() {
    let module = compiled(
        r#"
        task Flourish(first: String, hold: f32 = 2) {
            Random [ Pose { clip: first, hold: hold }, Pose { clip: "Bow" } ]
        }

        task Visit(place: String) {
            Sequence [ Travel { to: Named(place) }, Flourish { first: "Wave" } ]
        }

        aspect Guard for Actor {
            goals {
                Visit { place: "gate", timeout: 30 },
                Flourish { first: "Labor", hold: 4, cooldown: 1 },
            }
        }"#,
    );
    let goals = &module.aspects()[0].goals;
    let visit = &goals[0];
    assert_eq!(visit.goal.name, "Sequence");
    // The use's node fields go on the task's root.
    assert_eq!(visit.timeout, Some(30.0));
    assert_eq!(
        value::<Go>(&visit.children[0]).to,
        Target::Named("gate".into())
    );
    let flourish = &visit.children[1];
    assert_eq!(
        value::<Pose>(&flourish.children[0]),
        Pose {
            clip: "Wave".into(),
            hold: Some(2.0)
        }
    );
    // A node names where it is written, then each use it was expanded through.
    let pose = &flourish.children[0];
    assert_eq!(pose.source.line, 3);
    let via: Vec<_> = pose.via.iter().map(|at| at.line).collect();
    assert_eq!(via, [12, 7]);

    let flourish = &goals[1];
    assert_eq!(flourish.cooldown, Some(1.0));
    assert_eq!(value::<Pose>(&flourish.children[0]).hold, Some(4.0));
    assert_eq!(
        flourish.via.iter().map(|at| at.line).collect::<Vec<_>>(),
        [13]
    );
}

#[test]
fn a_when_compiles_as_a_formula_of_the_module() {
    let module = module(
        r#"aspect Guard for Actor {
            alert: bool = true,
            goals { Idle { when: alert && !false } }
        }"#,
    )
    .unwrap();
    let decl = &module.aspects()[0];
    let when = decl.goals[0].when.clone().unwrap();
    assert_eq!(when.source, "alert && !false");
    let index = when.index;
    let host = host();
    // It runs on the actor, its package's fields named bare.
    let mut world = World::new();
    let actor = world.spawn_empty().id();
    let when = |world: &World| module.run_formula::<bool>(world, &host, actor, index).ok();
    assert_eq!(when(&world), None);
    for alert in [true, false] {
        let config = ScriptedFields::new(decl.clone(), false, vec![Box::new(alert)]).unwrap();
        scripted::insert(&mut world.entity_mut(actor), config);
        assert_eq!(when(&world), Some(alert));
    }
}

#[test]
fn a_formula_field_compiles_as_a_function_of_the_module() {
    let module = compiled(r#"aspect Guard for Actor { goals { Face { target: self } } }"#);
    let node = &module.aspects()[0].goals[0];
    let [(field, formula)] = node.formulas.as_slice() else {
        panic!("{:?}", node.formulas);
    };
    assert_eq!(
        (field.as_str(), formula.source.as_str()),
        ("target", "self")
    );
    let mut world = World::new();
    let actor = world.spawn_empty().id();
    let target = Formula::<Entity>::in_module(module.clone(), formula.index, "self");
    assert_eq!(target.evaluate(&world, &host(), actor), Some(actor));
}

/// The same module, `Bad`'s goals `goals`, with an aspect beside it that compiles.
fn with_good(tasks: &str, goals: &str) -> String {
    format!(
        r#"{tasks}
        aspect Good for Actor {{ goals {{ Idle }} }}
        aspect Bad for Actor {{ goals {{ {goals} }} }}"#
    )
}

#[test]
fn an_error_disables_only_its_aspect() {
    let cases: &[(&str, &str, &str)] = &[
        ("", "Dance", "Unknown goal or task: Dance"),
        (
            "",
            "Pose { clip: \"a\", speed: 1 }",
            "Unknown field: Pose.speed",
        ),
        (
            "",
            "Pose { clip: 4 }",
            "clip must be a constant of type String",
        ),
        (
            "",
            "Travel { to: Nowhere }",
            "to must be a constant of type Target",
        ),
        (
            "",
            "Travel { to: Point([1, 2]) }",
            "to must be a constant of type Vec3",
        ),
        (
            "",
            "Sequence [ Idle { priority: Social } ]",
            "priority is only taken on a tree's root",
        ),
        (
            "",
            "Sequence [ Idle { weight: 2 } ]",
            "weight is only taken by the child of a goal that picks by weight, or a tree's root",
        ),
        (
            "",
            "Sequence [ Idle { lane: Voice } ]",
            "lane is only taken on a tree's root",
        ),
        (
            "",
            "Idle { lane: Loud }",
            "lane must be a constant of type Lane",
        ),
        (
            "",
            "Idle { timeout: 1, timeout: 2 }",
            "Name redefinition: timeout",
        ),
        ("", "Idle { when: 3 }", "Cannot assign type i32 to bool"),
        ("", "Pose { hold: 2 }", "Pose needs clip"),
        ("task T(a: String) { Idle }", "T", "T needs a"),
        (
            "task T(a: String) { Idle }",
            "T { a: \"x\", b: 1 }",
            "Unknown field: T.b",
        ),
        (
            "task T(a: String) { Idle }",
            "T { a: 1 }",
            "a must be a constant of type String",
        ),
        ("task T { Idle }", "T [ Idle ]", "Task T takes no children"),
        ("task T { U } task U { T }", "T", "Task T uses itself"),
        (
            "task T(a: bool) { Idle { when: a } }",
            "T { a: true }",
            "Not supported yet: a task's parameters in a formula",
        ),
        (
            "task T(a: bool) { Face { target: a } }",
            "T { a: true }",
            "Not supported yet: a task's parameters in a formula",
        ),
        (
            "",
            "Face { target: true }",
            "Cannot assign type bool to Entity",
        ),
    ];
    for (tasks, goals, message) in cases {
        let src = with_good(tasks, goals);
        let module = module(&src).unwrap_or_else(|err| panic!("{goals}: {err}"));
        let names: Vec<_> = module.aspects().iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Good"], "{goals}");
        let [(name, err)] = module.disabled_aspects() else {
            panic!("{goals}: {:?}", module.disabled_aspects());
        };
        assert_eq!(
            (name.as_str(), err.to_string()),
            ("Bad", message.to_string()),
            "{goals}"
        );
    }
}

#[test]
fn a_task_shares_its_namespace_with_goal_types() {
    let err = module("task Pose { Idle }").unwrap_err();
    assert_eq!(err.to_string(), "Name redefinition: Pose");
}
