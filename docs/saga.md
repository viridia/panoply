# SAGA

SAGA, Scripts for Animated Graphic Adventures, a name the author chose in 1992, is Panoply's
scripting language, and the only code a mod can ship ([modding.md](modding.md)). Scripts are for
what the runtime gives them, not for syntax: behaviors that hot reload, and logic that ships outside
the engine. Most scripts are like spreadsheet formulas: short, not long-running, holding no memory
but the world's. The game's logic emerges from many of them working together. This doc records the
design; what the roadmap does not yet hold is X7.

## Early customers

- **Dialogue enabling conditions:** whether a dialogue option is shown.
- **Quest stage advancement.**
- **Character goals** (X17).
- **Actor presence:** whether an actor exists at all, as by quest stage.

Dialogue conditions, like interactions' `when` (PAN21), are evaluated on demand, when the options
are listed. Quest stages, goals and presence react to change.

The first customers each add one mechanism:

1. **An interaction's `when`** (PAN45c), on demand: a chest's "Open" and "Close" are offered by
   whether it is open, and "Open" not while it is locked. It needs no cells or reaction passes.
   Interactions are declared in scripted aspects (D114), their `perform` the first effects.
2. **An animation's `when`**, reactive: an object that changes state as the player comes near,
   through the `proximity` memo (Memos). The first cells, memos and reaction pass.
3. **The first character goal** (PAN134b): an NPC that waves when the player comes in range, the
   same memo driving a goal.

PAN79's mechanisms, such as a door opened by a button, follow.

## The crate

`crates/panoply_saga` has a Rust-like language, a PEG parser, a type inference solver, basic blocks,
and a bytecode interpreter on a stack VM. It came from `bevy_reactor`'s formulas
(`../bevy_reactor_3/crates/bevy_reactor_formulae`), with only the recording half of its
`TrackingScope`: what a formula read, as a list (When reactions run).

- A VM is built per evaluation, so its heap of temporaries is freed when the call returns.
- The VM holds `&World` only. A script's result is its effect, applied by the host as a command.
- Host reads of components record dependencies in the tracking scope.
- No script panics it, since a mod's is untrusted input. A feature not yet supported, a runtime
  fault (division by zero) and even a compiler bug are errors; integer arithmetic wraps; nesting
  deep enough to overflow the stack is refused before parsing. Nor does one hang it: an evaluation
  whose calls nest too deep, or are too many, is an error (`MAX_CALL_DEPTH`, `MAX_CALLS`).
- Its arenas own nothing, since a `Bump` never runs destructors: names and strings are arena `&str`,
  child lists arena slices, and a type in the typed tree is a handle into a table outside the arena.
  A `needs_drop` assertion on each node type keeps it so.

## Values

- **Value types are flattened into stack slots.** A struct whose fields are all primitives or value
  types is laid out from its `TypeInfo` when registered with the host: `Vec3` is 3 slots, `Quat` 4,
  `Transform` 10. Field access is a slot offset fixed at compile time. Calls, returns and local
  indices count slots, not values. Fixed-size arrays are laid out the same way (`[f32; 4]` is 4
  slots), for passing data to helper functions. Tuple structs and tuples are laid out as structs,
  their fields read as `v.0`. Every reflected struct has a layout: a field that is not a primitive,
  an entity, a string or itself laid out (an enum, a list, a handle) is one opaque slot, which keeps
  the offsets of the fields after it, and a formula that reads it, or a value holding it, does not
  compile (D124). Struct types declared in scripts are X87, tuples written in scripts X135, and
  dynamic lists X86.
- **The stack holds no owned data**, so slots are `Copy` and dropping one costs nothing. A string is
  an index into the evaluation's table of strings, each borrowed from the module's constants (a
  literal) or the world (a component's string), or owned by the evaluation (a computed string),
  freed when it ends. A value leaving the VM, as a result or a memo cell's value, is owned,
  converted once at the boundary.
- **Casts are between primitives only:** `as` among `i32`, `i64`, `f32` and `f64`, and from `bool`
  to an integer. Numbers never convert implicitly, and converting other types would need traits,
  which SAGA lacks.
- **Components are read through compiled accessors.** `self.transform.translation.x` is one
  instruction: the entity on the stack, an accessor built at registration that tracks the
  component and copies the fields read onto the stack.
- **`self` is the entity a formula runs on**, an `Entity`. A component the host registers with the
  aspect that gives it (`lock`, `LockState`, from `Lock`) is a property of every entity. A formula
  is checked in two steps:
  - Compiling checks its fields and types as if every component were there, and lists the components
    it reads from `self`.
  - Once an exemplar and its `extends` chain have loaded, each of those needs its aspect somewhere
    along the chain, or the formula is an error naming it. A formula is checked only in the exemplar
    that writes it, since one that extends it never loses an aspect, and an aspect that only
    instances add does not count.

  Another entity's components cannot be checked at load. A host type such as `Actor` that guarantees
  them will prove them, or reading them gives an `Option` (below). Until then, a read of a component
  the entity lacks fails the evaluation, logged once per formula.
- **Native functions take and return slots** through traits (`FromSlots`, `ToSlots`), implemented
  for the glam and Bevy types that matter; a reflection fallback for other value types is X137.
- **References name things by stable id** (a fixture in the actor's precinct, the player), resolved
  to an `Entity` when read.
- **Absent is `Option`.** A field nobody set, or a reference with no target, is `None`; the type
  solver makes scripts handle it. `??` is sugar for `unwrap_or`, and `?.` for mapping to a field.
  There is no null.
- **Not loaded is not absent.** Reading a reference whose target's precinct is not loaded suspends
  the evaluation, as React's Suspense does, and the formula's dependency on the reference queues it
  again when the target loads. Scripts never see it; the host applies the fallback of each kind of
  consumer:
  - a reactive cell keeps its last value, so a door stays as its save left it;
  - an on-demand condition counts as false: the interaction or dialogue option is not offered;
  - an effect is discarded whole, and since its writes are buffered, it leaves no partial change.

  A formula that could decide without the missing part (an OR whose other input is true) holds
  instead. Kleene's three-valued logic, with unknown a value that propagates through every operator,
  would decide it, at the cost of a third case in every operator that leaks into scripts as SQL's
  NULL does. Not until a puzzle needs it.
- **Opaque values stay boxed or borrowed:** handles, names, collections. The per-call heap bounds
  them.
- **Closures only go down (X92).** A lambda is only ever a call argument, never stored or returned,
  so that a native aggregate can take a script predicate:
  `count(hostiles(self), |e| e.distance(target) < 4.0)`. A closure is then a `Copy` pair of function
  index and frame base, its captures read and written in place in the enclosing frame, with no heap.
- **Nothing outlives the evaluation.** The per-call heap is the collector: a region freed when the
  call returns. Should a value ever need to outlive it, as an escaping closure would, SAGA gets a
  garbage collector, not reference counting. The stack already suits one, since every reference on
  it is an id (a string's is an index into the evaluation's table), so a collector changes only
  where ids point:
  - one heap, moving and not generational: moving an object updates its id's entry, and short
    evaluations leave no old generation to exploit;
  - each object headed by a layout id, its runtime type: a host struct's layout comes from its
    `TypeInfo` at registration, as for value slots, and marks which slots are ids; a string is a
    layout with none, so the collector never traces into it. Strings need no heap of their own,
    since a struct with a `String` field holds a string's id;
  - the layout id checked against the compiler's static type on access, in debug builds;
  - roots found by slot tags (Open, Untagged slots).
- **Enums are not flattened.** Scripts see colors as `LinearRgba`, converted at the boundary. An
  enum scripts need is wrapped by the host in a newtype with access methods of its own.
- **Sets of things are native aggregates, not collections.** "The hostiles near X" is asked through
  functions like `count_within`, `best_cluster` and `lowest_health`, as a spreadsheet's `COUNTIF`,
  so scripts need neither loops over entities nor heap-allocated lists.

## Formulas and effects

- A **formula** (a condition, a computed value) is read-only and returns a value.
- An **effect** may also write, but its writes are commands buffered in the invocation context
  (`damage(target, 5)`), applied between passes. Writes are values, never borrowed data. A read
  within the effect sees the value from before it ran. An effect writes its own aspect's `state`
  fields, by bare name (`on = !on`), and never config; a write in a formula is a compile error.
  Anything else it changes, it changes through a **host command** (D127), a native function such as
  `damage(target, amount)` that queues a value, a Bevy `Command`, in the same buffer, applied in
  order with the state writes; a command named in a formula is a compile error. It also writes the
  fields of native components the host registers writable (`add_writable_component`), through their
  accessor, as `self.door.open = true`; each write goes into the same buffer.
- A **`fn`** is a pure function: it answers a question and changes nothing, so any formula may call
  it. An **`action`**, `pub action reward(tier: Tier) { ... }`, does something: it may do what an
  effect may, only an effect or another action may call it, and its writes go into the caller's
  buffer. It returns nothing, and has no state of its own (D208).
- The `RunAction` component, which a plan inserts through the remote protocol, runs a `pub` action
  without parameters on an entity, by its full name.
- Which host functions a script may call depends on its kind, checked at compile time.
- **Randomness** is for effects and on-demand formulas only: a roll in a reactive formula would
  change its value on every pass. Rolls draw from a seeded generator, so a fight replays.
- **Interceptors** rewrite commands before they apply: damage absorption, resistance and reaction
  abilities are a pipeline over pending commands, not skills reaching into each other (X149).
- Entry points take parameters: an ability's `on_hit(caster, target)` runs once per target.
- Inside a script, locals and loops are ordinary and mutable.
- As in Rust, a block or an `if` is an expression anywhere (`1 + if on { 2 } else { 3 }`), but one
  that starts a statement is the whole statement. `x in a..b` tests a range, of any type that has an
  order; either end may be left out, and `..=` includes the last. A range is not a value. A `\` at
  the end of a line continues a string on the next.

## Modules

A formula is a module embedded in an asset; a `.saga` file is a module of functions, aspects and
tasks. A module imports another's `pub` functions and tasks, and its aspects, which need no `pub`
since exemplars name any aspect by its key.

Imports are modeled on WESL's
([Imports](https://github.com/wgsl-tooling-wg/wesl-spec/blob/main/Imports.md),
[Visibility](https://github.com/wgsl-tooling-wg/wesl-spec/blob/main/Visibility.md)):

- `import package::behaviors::work::{Chop, Sweep};` imports names from `behaviors/work.saga` in the
  importer's own asset source ([modding.md](modding.md), Packages). `super::` is the importer's
  directory, `super::super::` the one above it. Any other first segment is another package, the
  asset source of that name.
- A bare `import a::b;` binds `b`, which its uses decide: named through (`b::f()`, `b::Chop { }`,
  `#[require(b::Lock)]`), it is the module `a/b.saga`; otherwise it is the declaration `b` of
  `a.saga`. Modules and declarations are separate namespaces.
- An imported name that clashes with a declaration of the module, or another import, is an error. An
  import does not re-export what it imports.
- An imported aspect can be required by name (`#[require(Lock)]`), and its fields read through its
  accessor (`self.lock.locked`).

Where SAGA diverges from WESL (D184):

- **`pub` is the one level of visibility**, and an unmarked declaration is private to its module.
  WESL makes declarations visible across their package by default, with `public` for other packages
  and `private` for the module. A mod's scripts are untrusted input that other packages import, so
  exporting is explicit, and one level serves until a package wants helpers of its own.
- **A cycle of imports is an error.** WESL allows one, since it links declarations into one shader.
  A SAGA module compiles against the compiled code and types of the modules it imports, so they
  compile first, and a cycle cannot.
- **Not yet:** `as`, nested braces, `*`, full names in a module (Formulas in assets has them), and
  `public import` (X223).

Compiling is `async` and takes a resolver, which compiles the modules a module imports. Bevy's asset
loader implements it with nested immediate loads, which Bevy records as loader dependencies, so
editing a module reloads each module importing it, and what loaded those in turn. Each nested load
carries the chain of modules importing it, which is how a cycle is found.

## Aspects

A module declares aspects ([Exemplars.md](Exemplars.md), Aspects):

```rust
#[accessor(toggle_switch)]
aspect ToggleSwitch for Wall, Fixture {
    state on: bool = false,

    interaction use {
        caption: "Use",
        perform: { on = !on },
    }
}
```

- Its key is the module's path from the asset root and its name:
  `scripts::toggle_switch::ToggleSwitch`, declared in `scripts/toggle_switch.saga`. A catalog names
  it by that key, as `"scripts::toggle_switch::ToggleSwitch": {}`; the `::` tells it from a native
  aspect's type name.
- `for` lists the kinds of instance it attaches to (`Actor`, `Wall`, `Fixture`, `Item`), as a file
  writes an exemplar's `kind`.
- A field is config, or `state`, which play changes and a save keeps, starting from its authored
  value (D74). Its type is one the host knows (`bool`, `i32`, `f32`, `String`, `Vec3`, …); a file
  under `assets/` is `IconFile`, `TextureFile` or `SoundFile` (D179), which the editor offers a
  chooser for. Its default is a literal, of a primitive or a string; without one, it takes its
  type's default, so a file field starts empty. A file that leaves out a field gives it its default,
  and a field a file names that the aspect does not declare is skipped, so a file written before the
  module changed still loads; a save keeps state by field name the same way.
- `#[accessor(name)]` lets formulas read its fields from an entity, `self.toggle_switch.on`. An
  aspect without it cannot be read. A formula sees the scripted aspects its catalog file names,
  until the accessor index (X139):
  - An accessor joins the namespace of native components (D117), so a formula anywhere reads it,
    typed, without an import. Two loaded modules declaring one accessor is a load error naming both.
  - The modules that declare accessors are listed in their package's `scripts/index.json` and load
    at startup; the rest load when a catalog names one of their aspects. A module outside the index
    that declares an accessor is an error as it loads, and a `cargo test` over `assets/` checks the
    index. It lists modules, not accessors, which loading them gives.
  - An aspect whose state others read is small and has an accessor; a behavior package is large,
    regional, and has none. One that needs both keeps its readable state in a small aspect beside
    it, so a large file in the index is a question for review.
  - A reloaded module recompiles the formulas that read its accessors, found through the list of
    what each formula reads.
- `#[require(Plate, Health)]` names the aspects it needs: a name the module declares an aspect by is
  that aspect, any other a native aspect. How a requirement is met, and what a required field
  without a default does, is [Exemplars.md](Exemplars.md)'s (Config and state).
- Its other attributes, and those on its fields, are a table the host registers, as it does the
  interaction type (D120), so a misspelled one is a compile error. Each takes literals of the types
  the host gives, and becomes an annotation only the host reads, as `#[reflect(@...)]` does on a
  native aspect. Panoply's change only how the editor shows it:
  `#[icon("editor/icons/lucide/lock.png")]` names its pane's icon, and on a field
  `#[range(0.0, 4.0)]`, `#[step(0.5)]` and `#[precision(2)]` limit a number, step it and round it
  while dragged, and `#[read_only]` shows a field the editor does not edit. One is not for the
  editor: `#[signal]` marks a `bool` field as an output, which another instance's `SignalInput` may
  follow (D122).
- An aspect declares the interactions it offers (D114). An interaction is a struct literal of the
  interaction type the host registers (D120), each field `name: value`, and a field the type lacks,
  a repeated one, or a missing required one is a compile error. Panoply's type has:
  - Constants, literals fixed in the declaration: `caption` (required), `cursor` and `distance` (1.5
    m without one). An interaction whose caption changes is two interactions, each with its own
    `when`, as a chest's Open and Close are, so the prompt and the cursor follow only `when`.
  - `when`, a formula, without which the interaction is always offered.
  - `perform`, an effect (required), run when the player chooses it.

  Inside an aspect, its own fields are named bare (`on`), which an aspect without an accessor needs.
  Each formula or effect field compiles as a function of the module, run on the entity.
- Attached, its config and its state are each a component, registered at runtime (D113): the config
  inserted as it attaches and removed as it detaches, the state inserted only where the entity has
  none.

## Quests

A module declares quests:

```rust
#[accessor(free_lunch)]
quest FreeLunch {
    title: "A Free Lunch",
    description: "The guardsman has not eaten.",

    role guard = actor("lunch-guard") { lines: ["dialogue/tambry.dialogue.md#GuardsmanLunch"] }

    derived can_deliver = stage == Found;

    action accept { stage = Accepted }
    action deliver { if can_deliver { stage = Done } }

    stages {
        Accepted {
            hint: "Find the lunch.",
            next: Found when has_lunch(),
        }
        Found { }
        #[complete]
        Done { on enter { reward() } }
    }
}
```

- Its state is `stage`, a state field on an entity of its own (D215). `stage` compares only with the
  names of stages, in the order they are declared: `stage < Done`, `stage in Accepted..=Found`, and
  `..Found`, which includes unstarted.
- `#[accessor(name)]` is required: it is the quest's name everywhere outside it, and its line in
  `quests/index.quests.json`, a map from accessor to module path. A quest missing from the index
  never loads, which a `cargo test` over `assets/` catches.
- Outside the quest, `quests.free_lunch.can_deliver` reads a fact and `quests.free_lunch.accept()`
  asks for an action, with no import (D198). Both run on the live quest, by name (D217); a misspelt
  one is a compile error. Dialogue may name quests, and so may a module's functions and aspects, a
  goal's `when` among them, but not exemplars' formulas or other quests yet (X273).
- A **`role`** names an actor by its label and what the quest gives it: `lines`, dialogue sets
  ([Exemplars.md](Exemplars.md), Dialogue and remarks). Goals and presence wait for PAN311.
- `title` is required. A stage without a `hint` shows the quest's `description`, and having neither
  is an error.
- `#[complete]` and `#[fail]` mark final stages, which lead nowhere.
- A **`derived`** is a fact, a formula returning a `bool`. It may use only the facts declared above
  it, so that none can depend on itself. `unstarted`, `active`, `completed` and `failed` are built
  in.
- An **`action`** is an effect others ask for, and takes no parameters yet. Nothing stops one from
  moving a finished quest: whoever offers it guards that.
- **`on enter`** is a hook, an effect run once as its stage is reached. One that fails is logged,
  and the quest goes on (D108).
- Each **`next`** names a stage and, after `when`, a reactive formula, alive only while its stage is
  current. Of two that hold, the first written wins, and an action beats both.
- A quest is no instance, so its members have no `self`.

`crates/panoply_quests` runs them, once a frame after the reaction pass. A quest moves at most one
stage a frame, so a stage whose `next` already holds is still entered, and stages in a circle cannot
hang the game. A quest whose module is edited as it runs stays at its stage, by name, without
entering it again; if the stage is gone, it goes back to unstarted, with a warning.

## Formulas in assets

- A formula is a string in the field it drives, a `Formula<T>` in Rust returning a `T`:
  `"when": "!self.container.open"`. A JSON string holds one line, so anything longer goes in a
  `.saga` module that the formula calls.
- A formula embedded in an asset is read-only: it binds a native aspect's config to state, as an
  animation's `when` or a dialogue option's condition does (D116). Anything with an effect lives in
  a module, but for a dialogue option's `effect:`, which calls host commands and actions (D162).
- Having no imports, a dialogue's formulas and effects call a module's `pub` functions and actions
  by their full names: `package::trials::playground::one_henchman()`. Other assets' formulas cannot
  yet: `FormulaQueue` finds no modules.
- It compiles as its asset loads, against one host, `SagaHost`. Plugins register types and functions
  on `SagaHostBuilder` while they build, and `SagaPlugin` freezes it when the app finishes building.
  A loader deserializes aspects through a `FormulaQueue`, a reflection processor that collects every
  `Formula` field, and compiles them once the file is read.
- A formula that fails to compile fails alone: it keeps its error, and the rest of the asset loads.
  The error names the formula's line and column in a JSON file, through the string's escapes; in a
  binary asset (a precinct), its line and column in the formula.

## Memos

Most predicates call a memo rather than reading noisy state:
`proximity(subject, object, enter, leave)` reads transforms that change every frame, but returns a
boolean that rarely does. It turns true within `enter` and false only beyond `leave`, from its own
last value, so an object at the edge does not flicker; `isHourBetween(a, b)` reads a `GameHour`
resource that changes once per game hour, not the clock. faery organized its predicates this way
(`design/scripting/predicates.md` in faery).

- A memo is a cell: a value, the tick it last changed, and its own tracking scope. Its tick advances
  only when its value changes, so readers compare ticks as Bevy's change detection does. Each cell
  and memo compares only its own output, and what reads it trusts that; a value with no cheap
  equality counts as changed (D119).
- A memo outlives the evaluations of the cell that calls it, since its state (`proximity`'s last
  value) must. A call compares its arguments with the last call's: the same, and the memo's value
  stands; different, and it computes anew.
- Native memos are formulas written in Rust; script formulas are cells too, compiled.
- An actor's cells live on its goal nodes ([behavior.md](behavior.md), Formulas), indexed by call
  site. They go when the node goes, so they need no relation or reference count of their own. Two
  call sites with the same arguments compute twice, as does one inside a function called from two.
- A tracking scope depends on components, resources and memo cells.

## When reactions run

Bevy has no mutation hooks: a hook on every `&mut` would cost every writer
(`bevy_ecs/src/component/mod.rs`, on `Mutability`). So changes in the world are noticed on the read
side, and pushed inside the graph.

A tracking scope records what its formula read: a list of `(Entity, ComponentId, present)`,
resources and memo cells. It checks nothing itself. World to cells comes in two stages:

- **First, polling.** Each pass, every live cell compares its components' and resources' change
  ticks with the tick it last ran at, as `bevy_reactor` did. A random access per dependency per
  pass, cheap while reactive cells are few, as for PAN79's button and door.
- **Later, scans (X90).** On commit, a cell's list is compared with its last, and any difference
  applied to a reverse index from `(Entity, ComponentId)` to cells. A system per component type
  scripts read, registered with its accessor, runs a `Changed<C>` query, skipped while no cell
  watches `C`, and queues the cells the index names. Components that change rarely (health,
  inventory, quest and door state) take `#[component(summary_tick)]`, so the scan skips tables
  unchanged since it last ran. An `On<Remove, C>` observer catches removals and despawns, which
  `Changed` misses; watched resources are polled, once per resource type. A pass then costs a lookup
  per changed entity of a watched type, not an access per dependency. A type that changes on most of
  its entities every frame (`Transform`) may still be cheaper polled, so the choice may be per type.

The stages differ only in cost: both notice the same changes at the same point in the schedule, so
neither the language nor the host's API changes between them, and a test can run both on one world
and compare the cells they queue. What keeps them interchangeable is that a component type reaches
scripts only through its typed registration with the host, never by `ComponentId` alone, so a scan
has a typed system to attach to it.

Inside the graph:

- **Cell to cell: push.** A memo whose value changes queues its dependents.
- **Effects: push.** Effects' writes go through the buffer, so each pass knows what it wrote and
  queues the dependents.
- **Time: deadlines.** A status's expiry, a cooldown, a combat clock's turn: each registers a
  deadline with a timer queue, which queues its dependents when it passes. Nothing reads the clock
  every frame.

Pass one, at one point in the schedule after gameplay systems, starts from the polls (later, the
scans). Later passes run the queue only, memos before formulas, until it is empty, with
`run_reactions`'s divergence limit.

## Worked example: an ice storm

An enemy wizard casts Ice Storm on the party. **Asset** is content, **formula** is SAGA, **native**
is Panoply's Rust. Combat timing follows faery's combat clocks (`design/combat.md` in faery).

1. **Beforehand.** *Asset:* `IceStorm`, ground-targeted, radius 4, range 15, costing 20 mana and 3 s
   of combat clock, with a cooldown, cast animations, particles, a timeline and an effect formula.
   `Chilled`, a status whose modifier slows movement by 30% for 6 s. The wizard's archetype grants
   Ice Storm, as a skill tree node grants the player an ability (X53).
2. **The wizard decides.** *Native:* its fight goal (X17) gets a turn when its personal clock falls
   behind the global clock; until then it idles in a fighting stance. *Formula, on demand:* each
   ability it knows scores itself, by a default in the ability asset that a monster's strategy may
   override: `count_within(hostiles(self), best_cluster(hostiles(self), 4.0), 4.0) * 2`, less a
   penalty when mana is short. *Native:* the aggregates.
3. **It commits.** *Native:* its clock advances 3 s and the action locks. The executor walks it
   into range, faces the target and starts the wind-up. The frost circle shows on the ground before
   the storm lands: the audience sees the blow coming.
4. **The timeline.** *Native:* the channel animation at 0 s, particles (PAN86a) at 1.2 s, the hit at
   1.5 s.
5. **The hit.** *Native:* finds the actors in the circle. *Formula, effect:* `on_hit(caster,
   target)` runs per target, buffering `damage(target, Frost, roll(8, 14) * caster.stat(Intellect) /
   10)` and `apply(target, Chilled, 6.0)`. *Native, with formulas from the ruleset asset:*
   interceptors rewrite the buffer: absorption from a talent lowers the damage, frost resistance (a
   derived-stat cell, already current) scales it, and a party member's evade reaction leaps clear.
6. **Application and reactions.** *Native:* the buffer applies; `Health` changes, `Chilled` attaches
   with an expiry deadline. *Formula, reactive:* on the next pass the victims' speed cells recompute
   and locomotion reads them; `badly_hurt(ally)` flips for one victim, waking the healer's goal;
   threat from the damage retargets the party's AI. *Native:* hit reactions (D211), damage numbers,
   a frost tint from the status. A death wakes any quest condition watching it.
7. **Six seconds later.** *Native:* `Chilled`'s deadline passes; the modifier goes and the speed
   cells recompute. The global clock moves on to the party's turn.

Only steps 2, 5 and 6 run formulas, each a line or two; everything with timing or animation is
native.

The timeline is data in abstract time: the hit is at 1.5 s because the ability asset says so, and
the animation and particles follow it as presentation. So combat resolves without presentation,
which a headless balance simulator needs ([combat.md](combat.md)).

## Sketch: a quest as a module

Quests are SAGA modules, rather than JSON with embedded formulas, as faery's were. This is faery's
"Up in Arms" (`los-data/meta/regional/heroncreek.json`) written as a module, its state the stage
index of [instances.md](instances.md) (Quest state). Not built yet: its roles' goals and presence
([Exemplars.md](Exemplars.md), Quest-side composition), its `item`s and `marker`s.

```rust
import package::quests::common::{holds, reward};

#[accessor(up_in_arms)]
quest UpInArms {
    title: "Up in Arms",

    derived seeking = stage in Accepted..=Investigating;
    derived can_report = stage == Found;

    action accept { stage = Accepted }
    action report { stage = Reported }
    action finish { stage = Done }

    setting armory = location("heron-creek-armory");
    setting keep = location("armory-keep");
    item orders = "quest-items#ArmoryOrders";

    role sergeant = actor("stone") {
        present: stage < Done,
        lines: ["dialogue/heroncreek.dialogue.md#Stone.UpInArms"],
    }

    role leader = actor("rosseau") {
        goals {
            Attack { when: self.sees(player()), target: player(), priority: Mission }
        }
    }

    stages {
        Accepted {
            hint: "Sergeant Stone has asked you to travel to the Heron Creek Armory and \
                   investigate any suspicious activity.",
            marker: armory,
            next: Investigating when arrived(armory, 10.0),
        }
        Investigating {
            hint: "Look around the armory for any suspicious activity.",
            marker: keep,
            next: Found when holds(orders),
        }
        Found {
            hint: "Report your findings to Sergeant Stone.",
            marker: sergeant,
        }
        Reported {
            hint: "Report your findings to Sergeant Stone.",
            marker: sergeant,
        }
        #[complete]
        Done {
            hint: "You discovered evidence of a conspiracy by members of the Crimson Watch.",
            on enter {
                take(player(), orders);
                reward(Tier::Starter);
            }
        }
    }
}
```

and in `quests/common.saga`, shared by every quest:

```rust
/// Anyone in the party holds `item`, since a quest cannot assume who carries it.
pub fn holds(item: ItemKey) -> bool {
    party_has_item(item)
}

/// Gives the player a quest's reward, by tier.
pub action reward(tier: Tier) {
    // ...
}
```

- **`on` is what the engine tells a script; `action` is what others may ask of it.** A hook's name
  comes from the host's table, and the engine runs it (PAN104d); an action's is the author's, and
  other scripts and dialogue call it. Underneath they are one kind of member: a name, optional
  parameters, and an effect that writes its owner's state by bare name. One keyword for both would
  take a misspelled hook for a new action that is never called.
- **Only `stages` is the quest's own syntax** (D199). `derived`, `action` and `on` are members any
  declaration with state could have, so a quest is close to an aspect with a `stages` block.
- **What faery wrote by name and parameters is a call.** `{"pred": "hasItem", "params": {...}}` is
  `holds(...)`, checked as the module compiles. A rule for every quest, such as reading the party's
  packs rather than the player's, changes in one helper.
- **A quest names each thing it involves once.** A `role` names an actor and what the quest gives
  it; a `setting` names a location, a nav point of `world.locations.json` (D226); an `item` names a
  kind of item by key, its kind given by the keyword. Stages, formulas and markers use the names, so
  `actor("stone")` is written once, and the quest's head lists everything it touches, which the
  editor's index of what quests name reads without compiling formulas. In a formula, a setting is
  its location's name, as `arrived(location, distance)` takes: whether the player is in the
  location's realm and within `distance` meters of it, measured level.
- **The world reads facts and runs actions, never stages** (D198). Where faery's dialogue had
  `"ifstage": [["start", "investigate"]]` and `"gostage": "end"`, strings resolved at runtime, an
  option has `when: quests.up_in_arms.seeking` and `effect: quests.up_in_arms.finish()`, with no
  import, a misspelt name a compile error. `stage in Accepted..` is rarely what is meant, since it
  holds after the quest ends: `active` is.
- **A static declaration can be checked.** faery's `confront` stage is unreachable, since no stage
  or line leads to it, and its `next` repeats `investigate`'s; a compiler could warn of both (X272).
  The quest log and the editor read stages, hints and markers without running anything.
- **Roles live with the stages.** Exemplars.md's leaning already declares roles in SAGA, so as JSON
  a quest would be split across two formats.
- **Hints have stable ids by their place:** `UpInArms.Accepted` is the key of that stage's hint in a
  translation's `.po` catalog (X77), so the text stays in the module, and a translation loses a hint
  only when its quest or stage is renamed.
- **A renamed stage or quest keeps its old names** in `#[alias("Killed")]`, as a renamed aspect and
  an exemplar do ([save-games.md](save-games.md)). Aliases are read only by deserialization: a save
  holding the old stage name and a translation keyed by it both still find it, and formulas use only
  the current name.

Against:

- **No authoring in the editor.** Stages, hints and transitions are written in a text editor; the
  editor shows them and jumps to the source. Authoring there is mixed: the property editor is a
  narrow column half the window tall, so a long list of stages means scrolling between them, and
  long text is easier to write in a text editor than in a text input. Its advantage is the diagram,
  every stage and the transitions between them in one view. Since the module is a static
  declaration, the editor can still draw it, read-only, as Yarn Spinner draws its nodes from text;
  what is lost is editing in the diagram.
- **The middle way:** a JSON quest whose formulas can import keeps editor authoring and gains the
  helpers, and leaves the roles in SAGA and the stages in JSON. It needs X139's accessor index
  extended to functions.
- **Markdown,** as dialogue is written ([dialogue.md](dialogue.md)): it suits dialogue because a set
  is mostly prose. A quest is mostly structure (conditions, effects, settings, roles) around a line
  or two of hint per stage, so nearly all of it would be special syntax.

## Editor support

- **Syntax highlighting:** a VS Code TextMate grammar in `tools/vscode-saga/`, installed as a local
  extension (its README), for `.saga` files.
- **Semantic tokens and diagnostics** need a language server over `panoply_saga`'s parser and type
  solver (X88).

## Open

- Spatial predicates ("any enemy within 10 m") depend on a set of entities. First answer: depend on
  the spatial index as a whole, and let the memo's unchanged result stop the ripple.
- Sharing memos across call sites and actors, if measured cost asks for it.
- Untagged slots: `StackValue`'s tag repeats what the type solver proved. But a collector's roots
  are the slots that hold ids, and the tag finds them for free; without it, the compiler would emit
  a map of each slot's type at every point a collection can happen. Decide the two together.

## Order of work

The hour predicate comes with the game clock (PAN121), the queue of later passes with the first
effects run inside a pass, hooks (PAN104d).
