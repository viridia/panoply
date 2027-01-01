# Behavior

Actors' goals: the goal-tree AI of the three.js version (`engine/src/world/actors/goals`), moved to
ECS, with trees declared in SAGA. The capabilities required are R47 to R55 and R99, in
[actor-requirements.md](actor-requirements.md); the goals still to build wait in X17. The runtime
is the `panoply_goals` crate.

Goals are not aspects, since an actor can hold several goals of one type with different
parameters. Behavior packages own them, and packages are most of what a mod holds
([modding.md](modding.md)).

## Trees

Each actor spawns its own copy of each goal tree its packages hold: an entity per node, joined by
`SubgoalOf` / `Subgoals` (ordered, despawned with the parent, outside transform propagation) and
rooted at the actor by `GoalOf` / `Goals`, so a tree despawns with its actor.

Each goal type is its own component of immutable parameters (`Pose { clip, hold }`), so BSN writes a
tree as components and `Subgoals [ ... ]`. It requires its state, a separate reflected component
whose default is the reset state, and a `GoalEval::of::<Self>()`: function pointers, monomorphized
for the type, that evaluate it, exit it (Format, Scoped goals) and reset it. An evaluation is given
the goal and its state, and what it leaves in the state is stored after. The walk goes from each
root through those pointers, because a combinator evaluates its active child and acts on the result
in the same pass. The Rust goal types are a closed set per build; mods compose them.

Evaluating a goal gives `Satisfied`, `Failed`, `Waiting`, `Act`, with the body action to take (R48),
or `Skipped`, unavailable for now, which is no error: its parent passes over it, as it will a node
whose `when` is false. A leaf returns its action rather than taking it, so the root can choose
between trees before any is applied. An actor's trees are evaluated when one is rooted at it, when
its body action finishes (`ActionFinished`) or gives up (`ActionFailed`), at a wake a goal asked for
(`GoalWake`), and when a `when` in them changes, never every tick (R49); the action's events are
triggered once its component is gone, so a goal sees the action over.

An actor's trees share its body by priority (R47, D159): they are evaluated from the highest band
down, those in one band in the order their packages declare them, until one acts or waits, and that
tree's action is taken; the trees below it are not evaluated. A tree that is satisfied, failed or
skipped passes to the next, and one whose trees all do leaves its actor idle. The tree that ran
last, if one above it now wins, is pre-empted: its action stops and it resets, as leaving play
resets it, so it starts afresh when it next wins. A worker called away walks back to its station,
faces it and takes its tool up again, where resuming mid-sequence would have it work with the tool
put away; keeping a composite's place is X186.

An actor's trees run in two lanes, its body and its voice, each choosing its own tree, so a guard
remarks on his patrol and a maid at her chores (D172). A goal type's `Goal::LANE` says which lane
its trees need: `Speak` the voice, the goals that act the body, and the composites, `Wait` and
`Conversation` neither (`Derived`). A tree's lane is resolved as it is rooted, tasks already
expanded: the body if any goal in it acts, else the voice if any speaks, else the body. A root's
`lane` states it; a stated `Voice` over a goal of the body is reported, naming the goal, and the
tree runs in the body's lane, which that goal needs. The body chooses as above. The voice:

- **Its floor** is the band of the tree running the body: no voice tree below it is chosen or kept,
  so a fight silences idle talk without a check in every remark, and a fight's barks are voice trees
  of its band.
- **In each band** from the top, the tree that has the voice is evaluated first and keeps it while
  it acts or waits. Otherwise the band's trees are drawn by their `weight` from `GoalRng`, as a
  `Random` picks, one that does not act or wait put aside and another drawn. A weight is how much a
  thought matters to the character; there is no margin cut, as PAN171's tactics have, so a mild
  thought still surfaces now and then. PAN138a's `utility`, how pressing it is now, will multiply
  it.
- **After any remark** the voice draws nothing new for `REMARK_COOLDOWN` (20 s), though a voice tree
  under way finishes. A tree's own `cooldown` or `no_repeat` keeps one thought from coming again
  soon.

The speech floor (`SpeechFloor`) lets one actor speak at a time: a remark's speaker holds it while
it speaks, and a conversation while it is open, taking it from a remark, which ends. A `Speak` that
finds it taken waits, woken as it frees, half a second after its release so lines do not run
together; one whose `when` turns false meanwhile drops, with no queue.

Goals run only in play (`GameMode::Play`), so actors hold still while they are edited. Entering play
evaluates every actor's trees. Leaving it ends each actor's body action, as a pre-emption, and
resets its trees, so the next play starts them afresh rather than resuming where an edit may have
changed them. It also puts each precinct actor back where its precinct places it, as Unreal's play
in editor restarts the world, so an actor is edited where it was placed.

| Goal | Does |
| --- | --- |
| `Sequence { looping }` | Each child once, in order, never back; looping, from the first again, the children reset. A child's failure fails it; a skipped child is passed over. A looping sequence that passes through its children without one acting waits, so it cannot spin. |
| `Contingent` | Each child in order, each a prerequisite of the next: at every evaluation the steps before the one pursued are checked again, and one that no longer holds is returned to, the actor's action stopped and that step and those after it reset. A step's failure fails it; a skipped step is passed over. |
| `Repeat { count }` | Its child `count` times, or forever without one, reset between passes. Its child's failure fails it, a skip skips it. |
| `Random { no_repeat }` | One child, picked by the `GoalWeight` each child may carry (1 without one), picked again on restart. A child that fails or is skipped is put aside and another picked, in the same evaluation; once none is left it is skipped if a child was, and fails if all failed, an empty one at once. With `no_repeat`, never the child picked last, unless no other is left. A weight on a node whose parent is not a Random, or one not a positive number, is reported when the tree is rooted. |
| `Pose { clip, hold }` | Plays `clip` once, or looped for `hold` seconds, through `PlayClip`; satisfied when it ends, and from then on. A species without the clip stands for as long. |
| `Travel { to, pace, distance }` | Goes to within `distance` (0 without one) of `to` at a `Pace` (R17), by a `RouteTo`. A `Point` is gone to as it is. For a fixture or its marks, which no one stands on, it chooses once where to stand: the end of the shortest route that comes within `distance` of the fixture or of one of the marks, the walkable place nearest it. A mark within a metre of its fixture's base, as a table top's, is taken at the fixture's floor; a higher one, as a stair's top, at its own height. Satisfied on arrival, checked first at every evaluation: within 0.25 m of a point beyond `distance`, or 0.1 m of a place to stand, across the ground, height counting for nothing within a metre and for 5 m more beyond it, faery's floor test; then until pushed 0.5 m beyond `distance` (D153). Fails if no route comes near enough, or the route gives up blocked. Waits while the fixture, its marks or the mesh are missing. |
| `Approach { target, range, urgency }` | Goes to within `range` (1.5 m without one) of `target`, an entity, a formula (`player`), which may move: by a `RouteTo` to where it is, and another once it has gone 1 m from there, though not while at a door (D187). `urgency` sets the pace: `Leisurely` a walk, `Chasing` a run, and `Prompt`, the default, a run beyond 4 m from the range, a trot beyond 1 m, and a walk nearer. The actor stops 0.25 m inside the range, and is satisfied until the target is beyond it, so a `Contingent` returns to it once the target moves off. Fails with no target in the actor's realm, if no route comes near enough, or if the route gives up blocked; then until reset, unless the target comes into range, so a tree needs a fallback. |
| `Wander { area, pace }` | Goes to a random point within `area`, a `MarkerArea` fixture in the actor's precinct by its label, at a `Pace`, by a `RouteTo`. The point is sampled uniformly in the shape at the fixture's height and put on the navigation mesh beneath it, on the polygon nearest in height. A point off the mesh, or whose route does not reach it or gives up blocked, is put aside and another sampled, as a `Random` picks again; the fifth fails it. Satisfied on arrival, as `Travel`. Waits while the area is missing or its mesh unbuilt. |
| `Maneuver` | Goes to the actor's stand in the fight, which the circle sets for each foe with threat ([combat.md](combat.md), The circle), and follows it as it moves, at `Approach`'s `Prompt` pace: by a `RouteTo` that ends facing the player, so that a way of up to 3 m back from the player is backed up, facing them, and another once the stand has gone 0.5 m from where it leads, though not while at a door. Satisfied within 0.2 m, or once a route took the actor as near as it could, and until the stand moves 0.5 m; waits while the actor has no stand. |
| `Patrol { path, pace }` | Goes round the points of `path`, a `MarkerPath` fixture in the actor's precinct by its label, in order, at a `Pace`, a `RouteTo` per leg, rounding the corners (D147). Satisfied at the last point; fails if a route to one fails. Reset, it starts at the end of the leg nearest the actor, across the ground, or at that leg's start if the actor is short of it, as one coming from off the path; at the last point already, at the first. Waits while the path is missing. |
| `Park { fixture, pace }` | Goes to the nearest `enter` mark of `fixture`, a chair or bed in the actor's precinct by its label, gets onto its nearest `sit` or `sleep` mark, and stays while its child runs, or without one until pre-empted. Once the child ends, gets out, and then ends as the child did; a child that is skipped leaves it parked. The child may play clips but not move the actor. Fails if the fixture has no such marks or no route reaches it. Scoped (Format, Scoped goals). |
| `LookAt { target, brisk }` | Turns in place to face `target`, a `Point`, a fixture by `Scenery`, or the nearest of its marks by `Mark`, through `TurnTo`, at ease, or promptly if `brisk`. Satisfied while the actor faces it within 0.05 rad, checked first at every evaluation; turns again if pushed aside while it turns. |
| `FaceToward { target, brisk }` | Turns in place to face `target`, an entity, a formula (`player`), through `TurnTo`, at ease, as to glance at someone passing, or promptly if `brisk`, as to one who speaks to the actor. Satisfied once the actor faces it within 0.05 rad, and from then on until the target is 0.3 rad off, checked first at every evaluation, so a `Contingent` goes back to it once the target has moved and not for every step. A turn that ends short of a target that moved meanwhile is followed by another. Fails only with no target. |
| `Wait { delay }` | Does nothing for `delay` seconds, asking for a wake when they are up; satisfied then. |
| `Equip { item }` | Takes up `item`, an item exemplar's path, on the bone its `EquipSlot` names, unless the actor holds it, putting away what the hands it takes held. It stays in hand until an `Unequip`, or an `Equip` into a hand it takes, puts it away. Satisfied once it has run, until it is reset, whatever the actor holds since. |
| `Unequip` | Puts away whatever the actor holds, the `WieldedItems` aspect's items too, at once; satisfied then. |
| `Speak { line }` | Says the remark `line` names, `dialogue/x.dialogue.md#Entry/id` ([dialogue.md](dialogue.md), Remarks), on the remark line, a line at a time for each one's reading time, holding the speech floor; satisfied after the last, and from then on. Waits while the floor is taken and while the entry loads; fails if the entry has no such remark. Cut off by a conversation, it ends. Reset while it speaks, as its tree's `when` turns false or a higher band pre-empts it, it leaves its remaining lines to the floor, which says them and then quiets the voice: a speaker finishes what they started, and the player reads the remark line wherever they are. A voice goal. |

What an actor holds is its own state, not a goal's: a body rebuilt in play takes up again what the
old one held, and leaving play puts back the `WieldedItems` aspect's items alone.

## Behavior packages

A package is a scripted aspect (D107) declaring goal trees, with a say in presence through a field
`Presence` reads (D123). Whether a quest's behavior reaches an actor through a package on it or a
role in the quest is PAN311's. Dialogue sets are listed apart, by the `Dialogues` aspect (D86), and
each actor has one conversation, drawing on the union of its sets in order, then those of its roles
in quests (D216). faery's rules carry over (`engine/src/dialogue/DialogueController.ts`): the
greeting is the first intro whose conditions hold, a later set's before an earlier's
([dialogue.md](dialogue.md), Model); each state's options are pooled by state name across sets,
sorted stably by `order`, and the first option with a given `id` hides the rest. Remarks are voice
trees in packages, each package's competing with the others' (Trees).

## Format

A package is a scripted aspect for actors whose `goals` block declares its trees, and a `task` is a
subtree that packages and other tasks use with arguments, how to do something, both in `.saga`
modules ([saga.md](saga.md), Aspects). Why declarations rather than values or JSON is in
[Exemplars.md](Exemplars.md), Packages written in SAGA. faery's work trees (`behaviors/work.ts`):

```rust
// behaviors/work.saga
const BROOM: ItemRef = "exemplars/weapons.exem.json#Broom";

// Sweeps a random spot in `area`, a MarkerArea fixture, carrying the broom on to the next.
pub task Sweep(area: SceneryLabel) {
    Sequence [
        Wander { area },
        Equip { item: BROOM },
        Pose { clip: "WorkBroom", hold: 3 },
        Wait { delay: 1 },
    ]
}

// Stands on the nearest `use` mark of `fixture`, a worktable, and chops facing its nearest `work`
// mark, the board. Turned away, as to talk, she faces the board again, takes up the knife if she
// put it away, and starts again. The knife is not carried off.
pub task Chop(fixture: SceneryLabel) {
    Contingent [
        Travel { to: Mark(fixture, "use") },
        LookAt { target: Mark(fixture, "work") },
        Equip { item: "exemplars/weapons.exem.json#KitchenKnife" },
        Pose { clip: "KitchenWork", hold: 4 },
        Wait { delay: 0.5 },
        Unequip,
    ]
}
```

A task per kind of work, as in faery: `Stir` at a cook pot, with the spoon and `KitchenStir`;
`Forge` and `Anvil`, which keep their tools in hand. The steps differ by the work, not only the
values: the anvil takes two tools, and an alembic none and several poses. A fixture gives only its
marks, so a table is a worktable because a package works at it. A worktable's `use` marks are where
a worker stands, on the floor beyond its collider, and its `work` marks what it faces.

Talking with the player, its lines from the actor's `Dialogues` (Behavior packages, above). A
speaking character takes `Conversant`, or a package requires it, as the playground's guardsman does.
Its Talk interaction sets `self.talk.asked`, its goal answers it with the conversation, and the
conversation's end clears it:

```rust
// behaviors/standard.saga
task Converse {
    Sequence [
        Unequip,
        FaceToward { target: player, brisk: true },
        Conversation [ Repeat [ Pose { clip: "StandGesture" } ] ],
    ]
}

#[require(Dialogues)]
aspect Conversant for Actor {
    interaction talk {
        caption: "Talk",
        cursor: "speak",
        when: !self.talk.asked && !in_combat(),
        perform: { self.talk.asked = true },
    }
    goals {
        Converse { when: self.talk.asked, priority: Social },
    }
}
```

`Unequip` puts away whatever the actor holds, so no blade passes through the player; a character who
talks armed uses a task without it. `Converse` becomes `pub` with PAN210, when an imported task may
hold a formula.

Tambry's sweeper and innkeeper by day (`behaviors/tambry.tsx`):

```rust
// behaviors/tambry.saga
import package::behaviors::work::{Chop, Stir, Sweep};

aspect Sigrid for Actor {
    goals {
        Sequence { looping: true } [ Sweep { area: "tambry.sigrid.sweep" } ],
    }
}

aspect Ivy for Actor {
    goals {
        Sequence { looping: true } [
            Random { no_repeat: true } [
                Stir { fixture: "tambry.inn.cookpot" },
                Chop { fixture: "tambry.inn.worktable.0" },
                Chop { fixture: "tambry.inn.worktable.1" },
                Sweep { area: "tambry.ivy.sweep" },
                Contingent [
                    Unequip,
                    Travel { to: Scenery("tambry.ivy.counter") },
                    Wait { delay: 10 },
                ],
            ],
            Wait { delay: 2 },
        ],
    }
}
```

The playground's guardsman, a package on his instance, walks his path and strikes a pose, and turns
to face the player who comes near, turning again every quarter second as the player moves:

```rust
// behaviors/playground.saga
aspect Guardsman for Actor {
    goals {
        Contingent { when: proximity(self, player, 2.0, 2.5), priority: Social } [
            FaceToward { target: player },
            Repeat [ Wait { delay: 0.25 } ],
        ],
        Sequence { looping: true } [
            Patrol { path: "playground.guard.path" },
            Random { no_repeat: true } [
                Pose { clip: "Wave" },
                Pose { clip: "Labor", hold: 4, weight: 2 },
                Pose { clip: "StandPoint" },
                Pose { clip: "StandGesture" },
            ],
        ],
    }
}
```

Before his path, the same loop of Travels to points: `Travel { to: Point([10.5, 0.05, 2.5]) }`.

His remarks are a voice tree, which runs as he walks, and a second package on his exemplar adds a
grudge, a thought that comes to him half as often as his own remarks:

```rust
// behaviors/playground.saga
aspect Guardsman for Actor {
    goals {
        // ... his conversation and patrol, as above
        Random { no_repeat: true, when: proximity(self, player, 3.0, 4.0), priority: Social } [
            Speak { line: "dialogue/playground.dialogue.md#GuardsmanRemarks/festival" },
            Speak { line: "dialogue/playground.dialogue.md#GuardsmanRemarks/ivy" },
        ],
    }
}

aspect Grumbler for Actor {
    goals {
        Speak {
            line: "dialogue/playground.dialogue.md#GuardsmanGripes/expeditioners",
            when: proximity(self, player, 3.0, 4.0),
            priority: Social,
            weight: 0.5,
        },
    }
}
```

- **Packages.** Each node in a `goals` block is the root of one tree. A package attaches to an
  exemplar or an instance as any aspect does (D104, D107). Attaching it spawns its trees on the
  actor, each root carrying a `GoalPackage` naming the package's key, and detaching it despawns
  them; a reattached package, after an edit or a reload, respawns them (Saves). A townsperson's
  package goes on their instance in the game map, not their exemplar: every actor also appears in
  the playground's townsfolk area, where the package's fixture labels (`tambry.bsmith.anvil`) do not
  resolve and each visit would log errors.
- **Nodes.** `Type { field: value, ... } [ child, ... ]`, the braces left out with no fields and the
  brackets with no children, fields and children separated by commas, a trailing one allowed. A
  field is `name: value`, or `name` alone for `name: name`, as Rust's shorthand: `Wander { area }`
  in a task whose parameter is `area`. The type is a goal type the host registers or a `task` the
  module declares or imports, the two sharing a namespace, or a task named through an imported
  module, `work::Chop` ([saga.md](saga.md), Modules).
- **Goal types.** The host registers each one (`add_goal::<Pose>("Pose")`), and the compiler reads
  its fields from its `TypeInfo`, as it reads a native component's for formulas. A `Formula<T>`
  field is a formula; any other is a constant. A field type with no literal form is an error as the
  goal registers. A field left out takes its value from the type's `Default`, unless the field is
  marked `#[reflect(@Required)]`, when leaving it out is a compile error. A node is built as an
  aspect's data is, a default patched through reflection, and its `GoalEval` comes with it.
- **Node fields.** Any node takes six fields beyond its type's, each a component of its own on the
  node's entity, so no goal type declares them (one that does is an error as it registers):
  - `when`, a `GoalWhen` formula, at any depth: the node is skipped while it is false, and restarts
    when it turns true (R50). It is a cell of the reaction pass ([saga.md](saga.md), Memos), and a
    change of its value evaluates the actor's trees. Turning false, the node resets, and the actor's
    action stops if the node's subtree held it.
  - `priority`, a `GoalPriority`, one of R47's bands, written bare (`Social`), on a root only. A
    root without one is `Idle`. Priorities are fixed; goals in one band are ordered by a utility
    score, a formula, when PAN171 brings it, and until then by declaration.
  - `weight`, a `GoalWeight`, the relative chance of a child of a `Random`, or of a voice tree in
    its band's draw (Trees), 1 without one; on a `Random`'s child or a root only.
  - `lane`, a `GoalLane`, `Body` or `Voice`, on a root only: the lane the tree states, checked as it
    is rooted (Trees).
  - `timeout`, a `GoalTimeout` in seconds, at any depth: the node fails if it runs longer, its
    actor's action stopped.
  - `cooldown`, a `GoalCooldown` in seconds, at any depth: the node is skipped if it would start
    again within that time of its last end, with a wake asked for when the time is up. A node reset
    after it started ends then, so one cut short has had its turn.

  A `priority` or `lane` below a root, or a `weight` on a node that is neither a root nor a
  `Random`'s child, is a compile error, since the compiler sees each tree whole. A weight on a body
  tree's root, whose lane is known only once the tree is rooted, is reported then.
- **Constants.** A literal, a parameter of the enclosing task, a config field of the enclosing
  aspect (bare, as an interaction names it), a module `const`, or a variant or list of these; no
  arithmetic or calls. A constant is fixed as its tree spawns on an actor: the trees respawn when
  their aspect is applied again. State is never read, since it changes; a value that changes is a
  formula's. Literals: `true`, a number (an integer where a float is wanted), a string, `[a, b, c]`
  for a list or a `Vec3`, an enum variant by its name (`Social`, `Walk`), and a variant holding
  values with them in parentheses (`Mark(fixture, "use")`). An `Option` field is left out for none.
- **Formulas.** A formula field compiles as a function of the module, run with the actor as `self`
  and its package's fields named bare, so one compiled formula serves every use of the task and
  every actor. A goal's formula field returns a `bool`, an `Entity`, an `f32` or a `Vec3`. A task's
  parameters cannot be read in one yet, nor can a formula be written in an imported task (PAN210).
  Its memo cells live on its node (Formulas, below), and it may not roll, as no reactive formula may
  ([saga.md](saga.md), Formulas and effects).
- **Units.** Seconds and metres, with no suffixes. A field in other units names them.
- **References** are typed and written as strings. A `SceneryLabel` is the label of a fixture or
  wall (`"tambry.inn.cookpot"`; the smithy's forge is a wall), unique across the game
  ([instances.md](instances.md), Ids), which a lint checks against the index, since a script
  compiles without the world (D183). The tree finds the instance as it spawns, in the actor's
  precinct until goals read across precincts (PAN79); one not found leaves its node waiting, looking
  again, and is logged with the actor (D108). An `ItemRef` is an item exemplar's path, checked as
  the module loads; a missing one fails the trees that use it. A clip is a `String`, the name the
  engine asks for, which the actor's `ClipNames` maps; a species without it stands (`Pose`, above).
  `GoalTarget`, a place to go to or face, is `Point(Vec3)`, `Scenery(label)`, or
  `Mark(label, name)`, an instance's marks of that name (`SceneryMarks`, R79): a `Travel` goes to
  the nearest by route length, and a `LookAt` faces the nearest in a straight line, the one its
  actor stands at once arrived.
- **Tasks.** `task Name(param: Type, param: Type = default) { node }`, one root node, each default a
  literal, the parentheses left out with no parameters; `pub task` for one other modules import. A
  use is a node whose fields are its arguments, by name, a parameter without a default required; it
  takes no children, and its node fields go on the task's root. A task has no lane of its own: its
  goals count as its user's tree's. Each use is expanded in place as the package compiles, so a
  spawned tree is whole and the path of child indices that saves key state by reaches into it. An
  imported task's names are its own module's, and its nodes' source lines name that module. A task
  that uses itself is a compile error. A task that fails to compile disables the aspects that use it
  (D108).
- **Scoped goals** do something as they start, run their children, and undo it as they end, however
  they end: satisfied, failed, pre-empted, or reset by a `Contingent` going back or by leaving play.
  The undoing is the goal type's `exit`, which a reset calls on a node that has started. So a
  character called into a fight from a conversation never keeps the dialogue screen. When a scoped
  goal ends is its type's:
  - `Conversation` opens a conversation with the actor as speaker, and the dialogue screen; it is
    satisfied when the conversation ends, its child running meanwhile, and its exit ends the
    conversation. One already open with the actor, from its other lane, it joins. It fails if the
    actor has no `Dialogues`, or a conversation with someone else is open. The speaker is
    `ScreenExempt` while it lasts, so its goals run on behind the screen that holds everyone else's
    (D156); its child should need no `Wait`, since the goal clock stays held.
  - `Park` seats the actor or lays it down, and its exit starts the actor getting out, which
    outlasts the goal (D213). It gets out at the nearest `enter` mark with room to stand, or with
    none, at the nearest free place on the mesh. Until it stands, any goal that acts or speaks
    waits, and its voice starts no remark.
- **Bindings.** `Node { ... } as name [ ... ]` would let formulas in its subtree read a value the
  node publishes, as `name.field`; no tree needs one yet (X154).

The compiled trees are data, node types, constants and formulas' sources, so the editor and the goal
inspector (R55) read a package without evaluating anything.

What faery's trees needed that this leaves out or changes:

- **Fallback clips.** faery's `Pose` took a list (`KitchenStir`, `KitchenWork`, `Stand`), the first
  the model had. Here a `Pose` takes one clip, and a species without it stands, so a second choice
  is lost; the actor's `ClipNames` can map a missing clip to another.
- **Equip read the hand.** faery's `Equip` was satisfied while the actor held its item, so its work
  trees' closing `Unequip` returned a Contingent to it forever. Here an `Equip` is satisfied once it
  has run, so `Chop` closes the same way. A task whose tool should not be carried (a knife, a spoon)
  ends with `Unequip`, and one wanting empty hands (talking, minding a counter) begins with one, as
  `Converse` does. Nothing puts away the tool of a tree pre-empted: what pre-empts it clears the
  hands if it needs them, and the pre-empted tree, reset, takes its tool up again as it restarts.
  Both are instant for now; a clip where the actor has one is PAN223's.
- **Counted loops.** faery's `Sequence { loop: 4 }` is a `Repeat` (R51).

## Formulas

A goal's condition is a reactive formula; an effect is usually a Rust type with parameters, but can
be a formula. Both are written inline in the tree's declaration, so goals need no formulas
embedded in assets. A node's memo cells live on its entity. Landing re-evaluates an actor's goals
(R37).

## Saves

Saves (PAN82) hold only state that differs from the reset state: per package, a hash of its goal
definition and each changed node's state, keyed by its path of child indices. When the hash no
longer matches (a mod or content edit changed the tree), that package's state is dropped and its
goals restart, which goals tolerate (R50). The same read-out, respawn and write-back is hot
reload, so an edit reaches every actor, and it is what an actor recovers from (R104).

## Testing

Testing is the slow part of authoring behavior: a sequence takes time to play out, and much can go
wrong on the way (the innkeeper going to bed from the kitchen). The runtime needs to start a
character in a given state at a given hour, run time fast, show the active goal and why its
siblings lost (their `when` and priority), and replay a run deterministically.

The runtime's own tests build their trees in Rust, so a composite's bug reproduces without the
compiler; SAGA's tests cover parsing, task expansion and fields. Each spawned node carries its
declaration's source location, so a warning names the line that wrote the goal. An actor's trees
dump as text, a node a line with its state and source line: F4 logs those of the viewpoint's realm,
and the remote method `panoply.goal_trees` returns them to a plan.
