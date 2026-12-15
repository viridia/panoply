# Exemplar Architecture

An `Exemplar` is a blueprint or template for creating an entity. The concept is not new,
and is called by various names such as "schematic" in other frameworks.

The name `Exemplar` comes from _Sim City 4_ (and other Maxis "Sim" games). It was introduced
to me by the late Paul Pedriana, the lead engineer on the project. In particular, it reflects a
design philosophy in which game levels are not loaded as monolithic "scenes", but rather are
composed at runtime out of many individual parts, where each part is authored independently.
In _Sim City 4_, each type of building was defined by an exemplar; so was each editing tool
(for example, there was an exemplar for the "flatten terrain" sculpting mode).

Like ECS entities, exemplars have (almost) no properties by themselves. Instead, exemplars
contain a list of _apsects_, which are component-like objects.

Exemplars have the following features:

- **Serializable**: Exemplars support serde serialization and deserialization, and can be
  encoded in formats such as JSON or MsgPack.
- **Composable**: A given entity can only have a single exemplar, but the exemplar can
  combine multiple aspects. Different aspects represent different kinds of appearance or
  behavior. For example, a sword might be combination of an `Item` aspect (which allows
  it to be placed in the character's inventory), an `Equippable` aspect (which allows it
  to be held in the character's hand), and a `Weapon` aspect (which allows it to do damage).
- **Inheritable**: An exemplar can "extend" another exemplar. This is a form of _prototype
  inheritance_, a type of inheritance where an object inherits all the property values
  from its prototype. In the case of exemplars, what is inherited are all of the prototype's
  aspects.
- **Overrides**: An exemplar which extends another exemplar can also override specific aspects,
  or add new ones.
- **Editing**: Exemplars can be edited interactively, and changes will be immediately reflected
  in the game state. This means that all game entities which use an exemplar will be updated
  whenever any of the following happens:
  - An aspect is added or removed from an exemplar.
  - The properties of an aspect are modified.
- **Reflection**: All aspects support reflection via the `bevy_reflect` crate. This allows their
  properties to be edited interactively in an editor via a property grid.

Note that the design of exemplars is still evolving. The design of exemplars reflects the needs
of Panoply, which is to have large game worlds with many interactive objects, many of whom share
a common prototype.

## Aspects

An exemplar is made up of a collection of `Aspects`.

`Aspects` can also be attached directly to a serialized entity without an exemplar. Many entities
will use a combimation of aspects which are inherited from the exemplar and ones that are directly
owned.

For example, portals are scenery elements that contain both a `Portal` and `PortalTarget` aspect.
The `Portal` aspect defines the shape and appearance of the portal aperture, and is generally
attached to the exemplar since there will be many instances of a given portal type. However,
each portal will reference a different target location, so the `PortalTarget` aspect is separate,
and is generally attached directly to the instance rather than to the exemplar.

An aspect is native, a Rust type, or scripted, declared in a `.saga` module ([saga.md](saga.md),
Aspects); behavior packages are scripted aspects (Packages written in SAGA, below). The two are one
kind of thing wherever aspects are handled (D107): the union, `OwnedAspects`, the editor, undo and
the files know an aspect by its key (`Aspect::key`), never a `TypeId`: a native aspect's short type
name, a scripted one's module path and name, whose `::` keeps the two apart.

Attaching an aspect inserts its config as components, and its state, if it has any, where the entity
lacks it; detaching removes the config and leaves the state. So systems query config, formulas track
it, and a reapplied aspect reaches them as a change; reactions and saves treat the state of both
kinds alike.

- A native aspect implements `NativeAspect`, whose `Config` is a `Bundle`: usually the aspect
  itself, several components where systems want them apart, `()` where nothing queries it. Detaching
  removes the bundle. `attach_state` inserts its state. A blanket impl of `Aspect` over
  `NativeAspect` is the typed layer behind the trait object, so `Aspect` stays dyn-compatible.
- A scripted aspect, `ScriptedAspect`, has a registered component for its config, none when it
  declares no config, and one for its state ([saga.md](saga.md), Aspects).

The editor shows both kinds alike: one aspect list, one add menu, the same inherited and overridden
display, rows edited through reflection, and an aspect grouped with those it requires (Config and
state), so an author never needs to know which kind an aspect is.

Two links between things that hold aspects, named apart:

- **Inheritance**, an exemplar's `extends`: its prototype chain, resolved once as an instance
  spawns, an aspect overriding the one of its key and the result copied onto the instance. Its words
  are extend, inherit and prototype.
- **Sharing**, an item's entries and their definition (D174): a shared instance, marked
  `SharedAspectConfig`, holds config that entities read through on every read, each holding only its
  own state and overriding no config. Its words are share and read through, never inherit or
  prototype.

## Config and state

An aspect's fields are config, what is authored, or state, what play changes (D88). State is a
component of its own, which the aspect inserts starting from the authored value, so the asset stays
the author's, editable while the game runs, and a saved game keeps state only where play changed it
([save-games.md](save-games.md), Chunk format; D74). An aspect with state says so
(`Aspect::has_state`), and an instance any of whose aspects has state, its own or its chain's, gets
a key as its precinct saves ([instances.md](instances.md), Ids).

Config is authored at two stages: on the exemplar, as a kind is designed, and on the instance, as it
is placed. A chest has all three:

- its container type, which background the inventory screen shows when it opens, set on the
  exemplar;
- its key id, which key unlocks it, set on the instance;
- whether it is open, changed in play.

Fields set at different stages go in different aspects (D103): the container type in `Container`,
the key id in `Lock`, as `Portal` and `PortalTarget` already split a portal's shape from its target.
An override replaces a whole aspect, so an instance that overrides `Lock` leaves `Container`
inherited, and no field inherits on its own (X99).

An instance may add aspects its exemplar lacks, and never removes an inherited one (D104). So `Lock`
is a mixin any chest takes, and a lockable chest needs no exemplar of its own. An added aspect shows
in the property editor as an aspect, beside the inherited ones; dropping inherited content is the
aspect's own, as `Dialogues`' `inherit` flag does (Dialogue and remarks, below).

- Bevy's required components do not express this. `Container` cannot require `Lock`, since not every
  container is locked, and `Lock` cannot require `Container`, since doors take it too. What the
  editor wants is the "suggested components" idea floated for Bevy and not taken far: aspects known
  to work with another, which the add menu offers first. Which side declares the pairing is open;
  whichever it is, native and scripted aspects declare it the same way (D107).
- A formula on the exemplar may read an aspect only some instances add: `Proto.Container`'s "Open"
  is offered not while locked, reading `LockState`. The container's entries read a missing
  `LockState` as unlocked through SAGA's `Option` (`?.`, `??`; [saga.md](saga.md), Values), and D71
  checks such a read as optional, rather than composing entries from the aspects an instance has.
- An aspect that needs another requires it, by key: a native one through `NativeAspect::requires`, a
  scripted one by `#[require(SignalInput)]` ([saga.md](saga.md), Aspects). A scripted aspect whose
  fields span both stages, as a sign's frame and text or a trap's tuning and input, is two aspects,
  the first requiring the second, as `Portal`'s instance part is `PortalTarget` (D121).

  A requirement is checked as an instance spawns, against the aspects it resolves to, its own and
  then its chain's, and never against an exemplar. So a base exemplar holds no empty default for the
  required aspect, and an instance and a derived exemplar override it alike, whole. A required
  aspect the resolved aspects lack attaches at its defaults, and so do those it requires in turn. If
  a field of it has no default it cannot, and the aspect requiring it is not attached, nor anything
  only that aspect brought in, logged with the instance and the field. So a field without a default
  is one an instance or a derived exemplar must supply. The requiring aspect's interactions read the
  required one's fields through its accessor, not bare. The editor shows an aspect with those it
  requires.

## Catalogs

An asset type is an exemplar when its instances may differ in which parts they have, and gain from
composing aspects into entities: walls, fixtures, actors, items. Every other asset type the game
loads and the editor saves is a catalog entry, a typed record with no aspects and no prototype:
floors, terrain effects, books, quests, dialogues, spawn tables (D90). Both are kept in catalogs,
JSON files mapping labels to what they hold, and named `file#Label`.

- A catalog of exemplars (`wall-tiles.exem.json`) may give an exemplar an `alias` list, other labels
  that name it. The editor puts a new exemplar into a loaded catalog under its `file#Label` path
  (`ExemplarCatalog::add`, through `AssetServer::add_with_path`), as though the file had held it.
- A catalog of entries holds one kind, its extension naming the kind (`floors.floor.json`), any
  number of files per kind (D91). An entry has no aliases, so a rename rewrites its references. A
  kind is a Rust type implementing `CatalogEntry`, read through reflection onto its default, so a
  file leaves out what is at its default. Code shared across kinds is generic over the kind: the
  loader, `EntryCatalog<T>`, and the editor's root, `EntryRoot<T>`, and list, a line per kind.

### Loading

Exemplars and entries are loaded by path through `CatalogServer`, never
`AssetServer::load("file#Label")` (D27). `CatalogServer::get` loads the catalog's root, held in the
`CatalogRoots` resource, and returns `None` until it has loaded, then the labeled handle; labels are
registered before the root counts as loaded. The catalog holds every label's handle, aliases
included, so labels stay loaded. A precinct waits for its catalogs (`ReadPrecinctData`). In the
loader, an `extends` within the same catalog takes `LoadContext::get_label_handle`, since a load by
path would reload the file being loaded; a missing target is a warning.

An aspect type no plugin has registered is skipped with a warning, not an error that fails the whole
catalog or precinct (D25), and so are the aspects of a module that fails to load. Saving a precinct
drops skipped aspects (X20); saving a catalog keeps them (Saving, below).

### Attaching

`UpdateAspects` attaches an exemplar to an entity. It merges the aspects of the instance and of each
exemplar along the chain, instance first, an aspect keeping the nearest of its key. If the entity
already had aspects attached, it detaches those no longer resolved, through their old definitions,
and attaches the rest, so the state of an aspect that stays is kept.

The entity's `OwnedAspects` holds the definition of each aspect attached, shared with the asset
(`Arc<dyn Aspect>`), in the order they were resolved. Gathering like data from aspects of different
kinds, which Bevy's queries cannot, iterates it, calling trait methods: an actor's goals from
several packages. Read without an entity, an aspect comes from the asset along the chain
(`Exemplar::find_aspect`).

### Saving

Saving a catalog writes its edits into the file's own JSON, read again at save time (D73). Each
edited exemplar or entry is serialized as loaded and as it is now, and only where the two differ
does the file change, so what neither serialization holds survives: aspect types no plugin
registers, fields no type has. The file omits defaults, so a field edited back to its default leaves
it, and writes `extends` relative to itself. A key the file lacks goes after the nearest key before
it in the type's serialization. An exemplar the editor put into the catalog (New…, Clone…) is
written whole after the file's last, and one it took out leaves the file. An aspect's map with
string keys is a `BTreeMap`, and the catalogs keep each such map sorted by key, so a save changes
only the lines of the keys edited (D85).

## Editing workflow

In most cases, the editor will not edit instances directly, but rather it will edit the assets
used to spawn those instances; the game engine will then update the instances (using asset
change detection) to reflect the new state. This avoids most of the problems of converting
runtime instance data back into a form which is serializable.

## Composing behavior

Open for goal trees, remarks among them (D172); dialogue is settled (D86), and so is presence
(D123). It decides how X17's behavior reaches an actor. An instance may add aspects its exemplar
lacks (D104), so whatever a piece of behavior becomes, an instance can take one.

An actor's behavior is goal trees, its remarks among them, dialogue sets and presence, and a
character combines pieces of it that vary independently: a town guard has the guards' patrol and
dialogue, the town's regional lines, and one guard also a quest's questions and remarks. faery's
guardsman (`packages/game/src/behaviors/demo.tsx`) lists three dialogue sets: generic, regional and
quest. faery wrote an aspect type per character, and so does Panoply: the union keys aspects by
`Aspect::key` (D107), so each piece of behavior is a scripted aspect with a key of its own, and two
pieces never displace each other as the nearest of one type would.

Whatever the mechanism, these hold:

- A piece of behavior is an asset named by path, so a precinct's table can hold it while the
  precinct is live (X115).
- Behavior is authored, never added or removed at runtime. A higher-priority goal overrides an
  inherited one, and a `when` switches one off.
- Formulas cannot ask which pieces an actor has, since that would tie content to how its files are
  split. Role, faction and alliance are native aspects.
- Dialogue draws on the union of the actor's sets, by the rules in [behavior.md](behavior.md), so
  the order of the pieces matters: farthest ancestor first, the instance last. `UpdateAspects` walks
  the other way, instance first.

### Dialogue and remarks

Dialogue composes apart from goals: a goal puts an actor into conversation, and what it can say
comes from one native aspect, `Dialogues { inherit, sets }`, a list of dialogue set assets. Until
PAN120b it is `Dialogues { sets }`, without the chain walk below: the nearest `Dialogues` is used.
Resolving it walks from the instance up the chain to the first `Dialogues` whose `inherit` is false,
and takes the sets farthest first, the order behavior.md's union needs. `inherit` is true by
default, so a guard given a quest's lines lists only the quest's set; `inherit: false` starts over,
which is how an inherited set is dropped. `Proto.NPC` carries an empty `Dialogues`, so a guard's
quest lines override an aspect it has rather than add one. The panel shows the list and the flag,
and while the flag is on, the inherited sets above them, read-only.

Remarks are not listed this way: they are voice trees in packages, composed as goal trees are, each
package's remarks competing with the others' by weight ([behavior.md](behavior.md), Trees), their
lines in dialogue files ([dialogue.md](dialogue.md), Remarks).

Two mods each adding lines to one guard override the same `Dialogues`, and the later wins; quest
roles would let both survive (X123).

### Alternatives

**A list in one aspect.** One native aspect, `BehaviorPackages`, lists the actor's packages; a merge
annotation makes the list append along `extends` and the instance, dropping duplicates. Aspects stay
one per component, and a package is a plain asset reference. Against: a second merge rule, inside
one field, unlike every other field; packages are absent from the aspect list where the rest of an
actor's makeup is; the editor has to show inherited entries inside the field. A variation drops the
merge: when the aspect is added to an instance, the editor fills it with the inherited list.
Overrides stay uniform (the list replaces), the file shows the whole list, and removing or
reordering an inherited package is free. But the copy goes stale: when the guard package gains a set
or is split, every guard holding a copy must be edited.

**A dynamic component per package.** Each package registers a zero-sized component at load
(`register_component_with_descriptor`, `insert_by_id`), and the aspect union, keyed by
`ComponentId`, composes packages unchanged. A package is then an aspect in every sense, queryable by
Bevy. Against: component ids are per run, so files and saves still use names; the editor, the
serializer and `Aspect::id` assume Rust types. Its distinctive gains, querying an actor by package
and gating an interaction on one (D114), are excluded above.

**Keyed aspects.** An aspect type may name a key field, and the union keys on type and key. One
reflected type, `BehaviorPackage { path }`, keyed by `path`, adds its path to a runtime component
when attached. No new merge rule: packages appear in the aspect list, inherit along `extends`, and
show as inherited or overridden as other aspects do. Against: whatever iterates aspects by type
(D71's checks, the add menu, saving) must learn keys, and the grid shows a package as a struct with
a `path` field.

**Native and scripted aspects.** Keyed aspects in their best form: a native aspect is a Rust type
and a component; a scripted aspect is declared in a SAGA module, keyed by its module's path and its
name, its config and state each a component of its own (D107, D113). The list shows `tambry:poul`
itself. Both share the aspect list, the union, adding and removing, and the inherited display, so
most of what an author touches is shared. faery's aspects split the same way
([modding.md](modding.md), What mods need): its 15 per-character scripts had no fields. It is two
mechanisms presented as one, and the presentation shows at the seams:

- A scripted aspect's fields are types declared in data, which the property grid walks from the
  declaration and edits each through reflection (PAN104b).
- A formula reads a scripted aspect through its accessor (D117); one without an accessor is not part
  of `self`'s interface.
- Detaching one despawns its goal trees and drops its saved state, and its formulas need their own
  check, as X96's do.

Mods author scripted aspects, which gives them aspects without declaring Rust types.

**Aspects as definitions.** An aspect stops being a component: it is a definition in an exemplar or
instance, keyed by a Rust type's name or an asset path, and what it does when attached is its own. A
native aspect's `attach` inserts components (its state, as D74 already has `LockState`, and the
config its systems read); a package's spawns goal trees. The aspect list, the union and the editor
work on definitions alone, so the native and scripted split moves from what an aspect is to how one
is implemented.

- Uniqueness moves to the components: no two aspects may attach the same component, checked as an
  exemplar loads and reported in the editor. Two packages never collide.
- Aspect identity no longer needs a Rust type, which scripted aspects need.
- [behavior.md](behavior.md)'s reason for keeping goals out of aspects, several goals of one type
  with different parameters, no longer constrains aspects.
- For native aspects the contract changes more than the code. Each of the 19 inserts a clone of
  itself, and most would keep doing so:
  - 11 are built on later by a system: `SceneryModels`, `SceneryColliders`, `SceneryAnimations`,
    `Skin`, `Armature`, `ClipNames`, `CollisionSize`, `ActorScale`, `Colors`, `Features` and
    `WieldedItems`. The work cannot happen in `attach`: a model loads after the aspects are applied,
    colliders are rebuilt in Rapier's world when an element moves and bodies when a model reloads,
    all through rebuild markers (`SceneryElementRebuildColliders`, `ActorRebuildModels`). The system
    then needs the definition per entity, as the instance resolved it over its chain, and the
    component is that resolved view; `Exemplar::find_aspect` reads the chain without the instance.
    So `attach` inserts a component holding the aspect's own data, as now.
  - `Portal`, when it lands, is queried by the engine, and stays a component.
  - `Lock` supplies play state (`LockState`), which D74 already keeps apart from the aspect.
  - `ItemModel` and `EquipSlot` are read from the exemplar, since an item in an inventory is not an
    entity. They are definitions already, and the components they insert go unread.
  - `WallSize`, `SceneryMarks` and `LightSource` are not read yet.

  So reading a native aspect from its definition by Rust type, along the chain, has to keep working.
  The registries already tell a component from the aspect that supplies it (`ScriptComponents` maps
  `LockState` to `Lock`). The union (`UpdateAspects`, `OwnedAspects`), the editor and the files know
  an aspect by its key (`Aspect::key`), not its type, as keyed aspects and native and scripted
  aspects both need. Over native aspects this alternative and native and scripted aspects then do
  the same; they differ in what a package is called and where uniqueness is checked.
- D114's "an exemplar's aspects are the interface `self` has" becomes the components its aspects
  attach, which is what formulas read.
- A BSN entity is one component per type, so definitions, several of one kind among them, do not map
  onto it directly. They compile to it: an exemplar to a patch, `extends` to an `@` mixin, and
  aspects that can repeat to related entities, as goal trees already are
  ([behavior.md](behavior.md)). Since native aspects stay components in practice, they map onto BSN
  as they do now; only packages need more.

**Mixins.** An exemplar extends several others (`extends: [guard, lunch-quest]`), and a package is
an exemplar without a model. This is BSN's own composition: what it calls inheritance is a mixin, an
`@` patch, applied any number of times, in order. One concept covers kinds and behavior, and reuse
along independent axes is native. But patches merge by field, and a list is one field, so two mixins
each listing goals still leave one list: repeatable pieces need keys, a list merge or related
entities anyway. And it puts things that cannot be placed in catalogs of things that can. It is how
the others would compile to BSN rather than a rival to them.

**Single `extends`.** All behavior inline in a character's own exemplar, reused by a chain (village
guard, Tambry guard, lunch guard). The simplest, and faery's guardsman fits it. But a chain is one
axis: a Tambry innkeeper and a Tambry guard both want Tambry's regional lines from different role
branches, which means duplication or a chain per combination. And behavior inline in a catalog stays
resident with it.

**Bundles or lists per kind.** Settled for dialogue, which composes on its own, as faery's
`Converse` list did; remarks, which faery listed too, went with the goals (D172). A bundle of goals,
dialogue, remarks and presence would have given a quest one name to travel and page by; a quest's
goals and its lines are now edited in two places.

**Quest-side composition.** The other alternatives put a piece of behavior on the actor that has it.
This one lets a quest name the actors it involves and carry what it gives each, as the Creation
Kit's quest aliases do: a role, bound to an actor by name, holding goals, lines and presence. A role
names its actor by key, which needs no precinct's path, and the actor stays a precinct actor: it
takes the role's bindings as it spawns ([instances.md](instances.md), Instances take their bindings
from quests), so the quest never needs it loaded. The binding is authored and static, so behavior is
still never added or removed at runtime; the quest's stage gates what a role gives through `when`,
as any goal is gated. What a role gives joins the actor's own in one union, competing by priority,
its dialogue sets after the actor's own. It is a relay for actors: PAN79's argument for keeping
wiring off its participants applies, and a quest's goals and lines travel as one bundle again, and
two mods that each give one guard a quest both survive, since neither edits the guard. Against:
inspecting an actor does not show what quests do to it, so the editor lists the quests that name an
actor, as PAN79 lists relays; and a role's target may be missing (D47).

A quest changes scenery too, and the choice is the same there: realm layers that appear at a stage
(X109), and stateful walls and fixtures, such as a castle's portcullis open only once a stage is
reached. Each is a reactive formula testing the quest. World-side, it is written on the thing, a
layer's `when` as X109 has it or a formula on the portcullis's open state, naming the quest, which
is global; the logic is spread across the world's data. Quest-side, the quest names the thing and
gives its condition, as a role does an actor: a layer by realm and name, a wall or fixture by key,
which the thing pulls as it spawns, as an actor does ([instances.md](instances.md)). A sketch, in a
`.saga` module beside scripted aspects:

```rust
quest UpInArms {
    state stage: Stage = Stage::Offered,

    role sergeant = actor("stone") {
        present: stage < Stage::Complete,
        lines: ["tambry.dialogue#Stone.UpInArms"],
    }

    role leader = actor("keep-leader") {
        goals {
            Attack { when: self.sees(player()), target: player(), priority: Mission }
        }
    }
}
```

### BSN

Exemplars stay in Panoply's own JSON (D160), so the alternatives are judged as JSON, not by how they
would compile to BSN.

### Packages written in SAGA

A variation of native and scripted aspects, or of aspects as definitions: a package is a scripted
aspect (PAN104), declaring its fields, goal trees, interactions and presence together, with formulas
inline, in place of an asset of data. It composes as any other aspect does; what changes is how it
is written. Two forms:

- **Aspects as values.** A function or constant returns an aspect, and goal trees are SAGA values of
  types the native goals expose, written as literals, as a Python dict display is. Parameters are a
  package's fields, and the language builds trees (a patrol from a list of points) and reuses them.
  But a tree mixes two times: what the function computes once, as the package loads, and the
  conditions that must stay formulas, evaluated as the world changes, so SAGA has to tell them
  apart, and the editor sees a tree only by running code. Against.
- **Declarations.** A tree is declared, as a scripted aspect is, with formulas embedded, as BSN
  embeds Rust expressions. Its shape is static, read without evaluating anything, so the editor sees
  its fields and trees. Whether a field is a formula is the goal type's: a `Formula<bool>` such as
  `when` compiles its expression as a formula, re-evaluated as the world changes; any other field
  takes a constant or a parameter of its tree, fixed as the tree is instantiated, as BSN's props
  are. A `task` declares its parameters with types, and a node that publishes a value to its subtree
  is bound by name (`as interaction`). Nodes nest as QML's objects do, children in `[ ... ]` as in
  BSN. Settled as [behavior.md](behavior.md)'s Format, with faery's trees written in it.

  Against JSON, which a prototype tried before this: parameters are typed in the signature, checked
  as the module compiles rather than by a schema that cannot know which tree a node uses; faery's
  four work trees are one; and the trees are about as long as faery's TSX, where the JSON was twice
  as long, mostly its nesting of `subgoals`.

Either way:

- faery's first goal editor drew trees and was abandoned: one diagram showing type, structure and
  execution at once is hard to read, and text keeps them apart. Its later trees were TSX, JSX
  without a compiler, and syntactically awkward; SAGA has a compiler, so its syntax can be designed
  for them.
- A package is checked as it compiles, and find references covers what it names. The native goal
  runtime runs its trees, so scripts still hold no memory but the world's.
- Behavior then needs no formulas embedded in assets.
- A field declared in SAGA is a type declared in data, so setting one per actor goes through the
  editor's walk of its declaration (PAN104b) and an aspect of the instance's own (D121). Values that
  vary by placement are mostly references: a patrol path is a fixture, edited in the world, which a
  guard package's field names (naming across precincts is PAN79's).
- Each declaration fails alone, as a formula in an asset does: a `task` that fails to compile
  disables the aspects that use it, not its module.
- Against: SAGA grows from formulas to declarations, with tooling to match, though scripted aspects
  (PAN104) already pay most of it.

### Worked example: three quests

The first three quests of one chain, beats told only as far as the engine sees them. **Asset** is
content, **formula** is SAGA, **native** is Panoply's Rust. Where the two leading forms differ,
**actor-side** is packages as scripted aspects on the actors (Packages written in SAGA, with D104)
and **quest-side** is roles (above).

The first quest, *Up in Arms*:

1. **Beforehand.** *Asset:* the quest, with its stages and its state. A sergeant placed in Tambry's
   inn; animals, a squad and its leader placed in an abandoned keep; a switch and a door, wired by a
   relay (PAN79); a ledger placed on a table; a letter in the leader's inventory. The animals and
   the squad attack on sight through a generic hostile package on their exemplars, the same either
   way.
2. **The sergeant offers it.** *Native:* the player targets him; his conversation goal draws on his
   dialogue sets ([behavior.md](behavior.md)). *Asset:* the quest's lines. Actor-side, his instance
   lists them in `Dialogues` (D86); quest-side, his role does. *Formula, effect:* the accepting
   option starts the quest. *Formula, on demand:* until the player returns with the letter, an
   option asks him about the task, offered across every step between.
3. **The keep.** *Native:* combat, routing through the switched door (PAN16j), the relay (PAN79). No
   quest behavior; nothing differs.
4. **The leader.** *Asset:* her goal, on sight, to bark and attack. Actor-side, a package on her
   instance, as faery's `heroncreek:cwLeader` was; quest-side, her role.
5. **The ledger and the letter.** *Native:* taking an item; looting a corpse (PAN198). *Formula,
   reactive:* the stage advances when the player holds the ledger.
6. **Paid, and gone.** *Formula, on demand:* the sergeant's option is offered while the player holds
   the letter. *Formula, effect:* it takes the letter, pays, and advances the stage. *Asset:* his
   presence, ending once the next stage is accepted (D123); he stays where he is until then, and the
   latch keeps him until he is off the screen, so he never leaves in view and needs no goal to walk
   out. Actor-side, his instance holds it, and each later appearance is another instance with its
   own (R85); quest-side, each chapter's quest binds its own sergeant.

The second, at an inn in Marheim:

7. **The way in.** *Formula, on demand:* the innkeeper's option naming the sergeant is offered only
   once the first quest is done, reading its stage.
8. **The guards' own day.** *Asset:* a patrol package on the guards' exemplar: a route through the
   district, and a shift break at the inn by the hour (R89). Persistent, placed, the same either
   way. *Native:* routes through doors (PAN16j), fixtures named across precincts (PAN79).
9. **Waiting.** *Asset:* patrons' lines that change with the stage: entries in their sets with
   conditions on it, the same either way.
10. **The shakedown and the duel.** *Asset:* goals on three of those guards, only while the quest is
    at its evening stage: approach the player and start a conversation; for the leader, an unarmed
    duel; for his men, to watch. Actor-side, a package added on each of three instances, placed in
    whatever precinct their patrol starts in; quest-side, three roles in the quest. *Native:* the
    duel, and a yield the stage reads.
11. **After.** *Native:* the quest goals' `when` fails and the patrol package wins again. *Formula,
    reactive:* later quests read this one's stage, which is the grudge.

The third, at a boarded-up shop:

12. **Getting in.** *Asset:* the shop's door with a `Lock`, and a way to force it, as an interaction
    of its scripted `Lock` (D114) whose effect clears native lock state (D105).
13. **The evidence.** *Asset:* a notice on the door and records inside, documents the player takes
    (PAN78). *Formula, reactive:* the stage advances once the player holds both. A clue is an object
    the player carries, never a fact only read, so the player never knows what their character does
    not, and the quest reads it as possession.
14. **The official.** *Asset:* four options, one gated on an item the player found and shows.
    *Formula, effect:* each advances the stage and records the method chosen, which later quests
    read.
15. **Released.** *Asset:* the freed weaver placed in the town, present once released, and another
    in the camp, present until then (R85). Actor-side, each instance holds a `Presence`; quest-side,
    each is a role.

What the walk shows:

- **Behavior falls in two kinds.** A character's own (the patrol, the hostility, a character's
  habits) belongs on its exemplar, the same in both forms. What exists because of a quest (steps 2,
  4, 6, 10, 15) is where the forms differ, and it is most of what a quest adds. The same holds for
  scenery a quest changes (Quest-side composition, above), which these quests do not exercise.
- **Actor-side scatters a quest.** Step 10 edits three instances, wherever their patrol starts, and
  a quest's goals, lines and presence spread over each instance it touches; a second quest for the
  same guard edits him again. Quest-side keeps each quest in one place.
- **Each side references the other's things.** Actor-side, an actor's package names quests, which
  are global already, by name. Quest-side, a quest names actors, by key, and each takes what its
  roles give as it spawns, so the actors stay in their precincts ([instances.md](instances.md),
  Instances take their bindings from quests).
- **A quest's state is its stage alone.** Objectives that complete in any order are subquests, and
  the method chosen in step 14 is a branch, its own span of stages ([instances.md](instances.md),
  Quest state).
- **What a quest gives an actor spans its states** (step 2's question about the task). It is listed
  once, for the quest's whole life, and each entry conditions itself by a formula over the quest's
  state, as a dialogue set's entries already do ([behavior.md](behavior.md)); by default a quest
  gives it while it is offered or in progress, so few entries repeat that.
- **Clues are possessions** (steps 6, 13), so quests read inventory through host functions and need
  no record of what the player has read.
- **A quest's roles apply from the start of play,** before it is offered: the sergeant offers it.
  Its `when`s and presence keep them inert until a stage asks.
- **A missing target** (D47): a role whose instance is gone stays unbound and is logged, as a
  missing fixture is; actor-side, a package whose module is missing waits on X20.

### Dialogue text

Under any alternative, dialogue is an asset type of its own, in a text format of its own
([dialogue.md](dialogue.md)).

### Leaning

Settled by D107: native and scripted aspects, packages among the scripted ones, with no package
asset type of their own, and composition kept in the aspect list, where an instance can add them
(D104). Aspects as values are against.

After the worked example, both sides of composition, by kind: a character's own behavior is a
package on its exemplar, and what exists because of a quest is a role in that quest, declared in
SAGA as packages are, joining the actor's union as the actor spawns ([instances.md](instances.md)).
Instances then rarely take packages; D104 still lets them.

## Aspect example

Each `Aspect` has a Rust class which is constructable via reflection. The `PortalTarget` aspect
gives an example of a basic aspect:

```rust
/// Defines the remote location of a portal.
#[derive(Component, Debug, Reflect, Clone, Default)]
#[reflect(Aspect, Default)]
pub struct PortalTarget {
    pub(crate) realm: String,
    pub(crate) pos: Vec3,
}

impl NativeAspect for PortalTarget {
    /// What attaching inserts and detaching removes.
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    /// Which kinds of instance the aspect can be attached to, as the aspect chooser offers it.
    fn can_attach(&self, kind: InstanceKind) -> bool {
        matches!(kind, InstanceKind::Wall | InstanceKind::Fixture)
    }
}
```

## Planned aspects

A list of aspects that are planned to be implement in panoply:

- `scenery::Models` - list of glb models to display
- `scenery::Colliders` - physics colliders
- `scenery::Marks` - interaction marks
- `scenery::Container` - open / close / lock behaviors
- `scenery::Door` - open / close / lock
- `scenery::Stairs` - allows click-to-climb
- `scenery::Ladder` - allows click-to-climb
- `scenery::Sign` - click to read
- `scenery::PortalAperture` - portal dimensions
- `scenery::PortalTarget` - portal target location
- `scenery::LightSource` - point light source location
- `scenery::SoundSource` - ambient sound emitter
- `scenery::WallSize` - grid alignment options
- `mechanics::PushButton` - click to interact
- `mechanics::ToggleButton` - click to interact
- `mechanics::PressurePlate` - senses being walked on
- `mechanics::ControlledOpenable` - change state via remote signal
- `mechanics::AutoDoor`
- `trigger::Circle` - detects when player is within circle
- `trigger::Rect` - detects when player is within rect
- `trigger::Encounter` - increases chance of enemy spawn based on proximity
- `scenery::Waymark` - used for NPC scripted events
- `sfx::Music`
- `sfx::WaterFx`
- `sfx::Particles`
- `actor::Model`
- `actor::Colors` - allows recoloring of an actor
- `actor::Features` - allows optional features (hat, beard, hair style)
- `actor::EquippedSlots`
- `actor::Equipped`
- `actor::Skills`
- `actor::Physics`
- `actor::Gender`
- `actor::Ally`
- `actor::Portrait`
- `actor::Goals`
- Items' aspects are [items.md](items.md)'s.
