# Deferred

Work decided against for now, each with its gate: the event that reopens it. When a gate fires, the
entry becomes a chunk in [roadmap.md](roadmap.md) and leaves here. An entry with no event is
dropped, or goes to [later.md](later.md). Numbers are never reused.

**Next: X298.**

- **X7** Scripting and modding in SAGA, designed in [saga.md](saga.md) and [modding.md](modding.md),
  beyond the steps the roadmap holds (PAN104, PAN210). *Gate:* PAN104d, when the next step of
  saga.md's Order of work becomes a chunk.
- **X11** Water's look, beyond the roadmap's chunks, each step checked by eye in motion
  (`plans/lighting.py` with `SPOTS=ocean,shore,bluff,far`). Foam is narrower and dimmer than the
  three.js version's and lacks its ragged seaward edge. The water, its sky and its foam are unlit,
  so they do not dim at night or in interiors; tying them to `HemisphereLight` would. Reflections of
  scenery could use one mirrored camera (planar reflection) while water is all at sea level, if the
  cost fits the budget; Bevy's SSR does not reach blended surfaces ([notes.md](notes.md)). Texture
  noise in place of `snoise` was a deliberate performance change; keep it. *Gate:* author's
  direction.
- **X14** Herb picking: picking a herb hides that instance for a while, then it regrows. Pick by
  grid cell (at most one herb per 1 m cell; a ray hit gives the cell), not by entity. Picked cells
  live in a per-realm resource keyed by world cell with a regrow time, outside the parcel so
  eviction does not regrow them (and in the save game if they must survive a reload). Flora
  placement skips picked cells. With merged flora (X15), hide an instance by collapsing its vertex
  range in the parcel's herb mesh. *Gate:* PAN235 has landed, for the potions herbs make (X258).
- **X17** What goals still lack after PAN134's parts, as [behavior.md](behavior.md) designs them:
  the editor's goal inspector (R55) beyond the text dump, saves of goal state and of parking (R58),
  and the testing tools. *Gate:* PAN134s, the last of PAN134's parts.
- **X20** Keep unknown aspects lossless (D25) in precincts: hold each as an opaque value that saves
  back unchanged, so the editor cannot drop data owned by a mod or module that is not loaded.
  Catalogs already keep them, since a save merges edits into the file (D73). faery's data does not
  need it: what remains of it comes over only with the chunk that registers its aspect
  ([faery.md](faery.md), Migration scripts). *Gate:* the first mod or optional module whose aspects
  sit on instances, or the first scripted aspect an instance keeps in content (PAN135 allows them),
  whose module may be missing or fail to compile (D108).
- **X22** A loading state: a game state (Bevy `States`) that holds until the scenery around the
  viewpoint has loaded, so a loading screen or other visual barrier covers the pop-in on entering
  the game. "Loaded" means the precincts in view have no `ReadPrecinctData`, their scenery scenes
  are instantiated (D26 budgets spread them over frames), and the shown parcels have ground and
  flora; later, actors too. A teleport (`GotoLocation`, portals) could reuse it. Startup's pipeline
  warm-up (D26) moves behind the title screen or lobby (new game, continue, load), which covers it,
  instead of running under the first view. Low priority; the loading aesthetics come much later, but
  a placeholder (a plain loading indicator over a black screen) is fine before then. *Gate:* a
  game-entry flow (title screen or save loading) to put it in front of.
- **X29** Restore a maximized window as maximized. `window_settings.rs` saves the size and position
  a maximized window has, so a restart gives a window of that size that the OS does not treat as
  maximized (the macOS green button does not restore it). Save the state too (winit's
  `is_maximized`) and restore it with `Window::set_maximized`. *Gate:* the author finds it worth
  doing; `arbor_day`'s `src/settings.rs` has the same code.
- **X32** Outline widths from the model: `models::process_material_extras` reads only whether a
  material has the `"outline"` extra, so every outline is drawn at `OutlineMaterial`'s default width
  (0.015) and the width arbor_day exports has no effect. One outline material per distinct width,
  cached by a key built from the material's parameters, as faery did: its `ModelCatalog.getMaterial`
  (`packages/engine/src/models/ModelCatalog.ts`, over `MaterialPool`) keyed each generated material
  by kind and parameters (`outline_<width>`, `color_<color>_<map>`, `billboard_<map>`, `flame_…`),
  the outline width read from the node, its parent or the material and rounded to 0.001 first, so
  near-equal widths share one material. The same cache would serve Panoply's other generated
  materials. *Gate:* the first arbor_day species placed in the game.
- **X40** `docs/guidelines.md`, after `../ldd_template`: judgement a maintainer would otherwise
  learn by correction, for guidance that outgrows `AGENTS.md` or is project-specific enough to keep
  in git rather than the agent's memory. *Gate:* `AGENTS.md` grows long enough that its rules crowd
  out orienting.
- **X43** Choosing among interactions (PAN21): a radial menu on click, or a key hint per enabled
  interaction for E's probe. In faery no object ever had two enabled at once (an unlocked door could
  offer both close and lock, but nothing in the game calls for locking one), so E performs the one
  enabled. *Gate:* content with an object that has two interactions enabled at once.
- **X46** The player's start: a new game offers four avatars (a limited customization), then an
  opening cut scene places the chosen one at the start and fills their inventory, as faery's story
  and debug scenes did. Until then `spawn_player` drops Abigail (`PlayerAvatar`, which the choice
  will set) into the playground carrying `PLAYER_CARRIES`. Not a precinct actor (D47). A new game is
  a reset (D225) that starts nowhere, with no player and `Viewpoint::realm` `None`, until the
  scene's first command places them, so the playground is not loaded for nothing. The app already
  starts so, before its realms load: by reading, not by running, the view is black and what looks up
  the player allows for none. It also evicts the precincts the last game left cached, rather than
  filling them again. *Gate:* PAN199 has landed.
- **X48** One property editor for Panoply and arbor_day, in a crate both use. PAN28 forks
  arbor_day's instead, so each grows without satisfying the other. *Gate:* both have settled, or the
  same fix has to be made in both.
- **X51** Wake only the resting actors near a collider change. Today any insertion or removal of a
  collider actors stand on wakes every resting actor in the realm for a tick (PAN3p), so while
  precincts and parcels stream in, the count changes on most ticks and a crowd stays awake. Instead,
  `RealmPhysics`, through which every insertion and removal goes, keeps each changed collider's
  bounding box (read before removal) in a `SmallVec`, so the common case allocates nothing;
  `move_actors` wakes the resting actors whose capsules overlap one, and clears it. The search
  starts as a test of each resting actor against each box; a spatial hash grid or a BVH when actor
  counts need one, or rapier's own, now that actors are colliders (D95), an intersection query in
  the `ACTOR` group. Or, before the exact test, a filter: a bitmask of x and z cells taken modulo
  its width, whose aliasing only wakes extra actors, though a parcel's ground fills much of it.
  *Gate:* a frame-time hitch measured while walking into a crowd as its precincts load.
- **X52** An actor that falls out of the world goes back to the safe point where a respawn after
  death puts it, rather than to the last place it stood (R27, PAN3m). *Gate:* PAN233.
- **X53** Skill trees as assets ([goals.md](goals.md)): the progression that grants skills. Skills
  come first, made one at a time with combat (PAN170) and given straight to actors to test, then
  renamed and arranged into trees. Nodes are data: id, name, icon, description, branch, layout
  position, and prerequisites (other nodes, points spent, level; a formula only for the unusual
  one). A node grants a skill or a passive modifier, or sets a named stat or flag that engine
  systems read at extension points (barter reads a price stat). [talents.md](talents.md) sketches
  branches and their talents. *Gate:* enough of PAN170's talents to arrange.
- **X54** Graphics settings for weaker GPUs, such as `Aerdra`'s integrated one (notes.md). A
  `GraphicsSettings` resource deriving `SettingsGroup`, as `WindowSettings` does, is all that saving
  them takes. The controls go in the editor pane for now, and move to a dialog once the game has
  in-game dialogs. Plans start from empty settings, so they measure the defaults and `docs/perf.csv`
  stays comparable. The options should be the ones that matter to this engine, not a general list: a
  game whose camera cannot see the horizon has no use for a draw distance. By the measurements so
  far, on `Aerdra` ([notes.md](notes.md), the cost survey): SSAO, 2.8 to 5.2 ms, and SMAA, 0.6 to
  1.1 (`plans/ablate.py` switches both live); a render scale, drawing a quarter of the pixels saving
  3.7 to 7.1 ms, if `MainPassResolutionOverride` proves to save the pixels' cost without an
  upscaler; and outlines (0.5 ms in November, 0.3 or less now). Thinning trees would save the most
  after those, but trees have colliders (`flora_physics.rs`), so a tree thinned from view alone
  would still block the player: not a setting unless collision is settled first. *Gate:* a build
  goes to players, or the author wants lower settings for their own play on `Aerdra`, whichever
  comes first.
- **X55** Tracy, for frame-to-frame problems the averages hide. An opt-in build
  (`--features bevy/trace_tracy`, so `Cargo.toml` need not change). `tracy-capture` records a run
  headless, and `tracy-csvexport` should turn it into a table an agent can read, so nobody need read
  the timeline; its versions must match the client's, as Bevy's `docs/profiling.md` explains. It
  would not help a GPU bottleneck: `plans/ablate.py`'s GPU figures and vendor tools cover that, and
  samply already covers CPU cost. *Gate:* a hitch that the hitch log (`PANOPLY_HITCH_LOG=1`) cannot
  explain.
- **X56** Travel from the map (PAN165): faery asked to confirm, then moved the player to the nav
  point and turned them to its `viewAngle`, the heading on arrival. faery's `INavPoint` also had
  `center`, the icon's position on the map where it differs from the point's; add each to `NavPoint`
  when something reads it. *Gate:* play that wants fast travel, after PAN165.
- **X57** A modal makes focus visible as it opens (`modal_dialog_barrier_on_spawn` in
  `bevy_ui_widgets`' `modal.rs`), so the Go To dialog's filter box shows a focus ring with no
  keyboard navigation, which closes up the gap between it and the list. The author is fixing it
  upstream (bevy#26445). *Gate:* a Bevy bump that includes the fix; then check it in the dialog.
- **X58** The game UI's font in assets, not code: `panoply_core::fonts` loads Corath and names its
  family. *Gate:* BSN assets released; then a game UI scene names the font, and the module goes.
- **X59** Wide editors: data too unwieldy for the panel's narrow column gets an editor that replaces
  the 3D view while its entry is selected, as faery's dialogue state machine editor did
  ([faery.md](faery.md), Editor, `catalogs-dialogue.png`). *Gate:* the first catalog kind whose
  entries do not fit the panel is taken up; dialogues are the likely first.
- **X61** Audio beyond transition sounds, clips' sounds (PAN209) and ambient emitters (PAN174): the
  old engine's music, sounds from the terrain near the view (`OceanSounds`' waves) and its
  audio-effect system (`AudioFx`, `AudioFxTemplate`). Music also changed on entering a region marker
  (PAN102), as Heron Creek's armory's did on a rect; situational music is undiscussed. The proving
  slice: music per realm, on Bevy's built-in audio. *Gate:* PAN6, or the author takes up music.
- **X65** Package identity, for more than one package: ids namespaced by package, so two mods'
  `Sword` cannot collide; an order for packages that override the same exemplar or catalog entry, an
  entry's override being a redirect from its reference to the mod's, applied in `CatalogServer`
  ([modding.md](modding.md), Catalog entries); a mod's files in the editor's lists, its asset files
  among them (PAN204's chooser lists, and its rows check, the default source only, so a `mymod://`
  path shows as an error); what a save keeps of a removed mod's aspects (X20 covers only the
  editor); and a mod built against an older version of its game's primitives. The model for ids is
  WESL's imports ([spec](https://github.com/wgsl-tooling-wg/wesl-spec/blob/main/Imports.md)), which
  Panoply's shaders already use: `package::` names the package's own items, any other first segment
  names a dependency declared in its manifest (`wesl.toml`), and visibility (`public`, package,
  `private`) decides what a package exports, as PAN79's precinct exports do. SAGA's imports and
  asset ids would share one scheme. *Gate:* a second package loads beside the game.
- **X77** Localization. Player-facing text stays English in the assets, where it is authored: a
  catalog of ids would make dialogue trees unwritable. A script, as `asset_xref.py` is, extracts it
  into gettext `.po` catalogs, one per language, from a list of the fields that hold such text (an
  exemplar's `display_name`, `InteractionDesc::caption`, later a dialogue line and a book's
  content), which grows in the chunk that adds a field. Each string is keyed by where it lives
  (asset, object, field path; a dialogue's state, option and line, as [dialogue.md](dialogue.md)'s
  Translation gives them), so nothing is written back into the assets, and renaming an exemplar
  follows its aliases (PAN28e). Each entry keeps the English it was translated from, so a changed
  line is marked stale, not lost; the extractor attaches what its place knows (speaker and the
  speaker's gender, quest, asset) for the translator, with the author's own notes
  ([dialogue.md](dialogue.md), Translation), as gettext's extracted comments (`#.`). Lines are
  fixed, with no variables or plurals, so every line can be voiced: a voice file is named by its
  line's key and goes stale with it, and a line that would need a variable is written as variants, a
  branch per form, as voiced RPGs do. Gender is the exception a translator may add, since a language
  can need a split English does not (French *fatigué* or *fatiguée*): a translation may split any
  line on a fixed set of selectors, the player's gender first, as a `msgctxt` suffix
  (`key|player=female`). The game looks for the suffixed key, then the bare one, and each variant is
  voiced on its own. A follower as a line's subject would be a second selector. Interface text
  avoids sentences ("Coins: 3"). The English game reads its assets directly; another language looks
  each key up and falls back to English. Text written in Rust escapes the extractor, as the
  conversation screen's "Goodbye." (`controller.rs`) does: it moves to an asset or gets a key of its
  own; until then an author replaces it with an `id: @exit` option. *Gate:* before captions and
  other player-facing text are authored in quantity.
- **X78** The rest of faery's hover feedback (PAN60, `SceneView.tsx`): the disabled cursor over an
  instance offering nothing. Its other cursors are in `../faery`, to copy as entries name them.
  *Gate:* content or play that misses each.
- **X79** Deleting a realm from the editor. Today its files (`realms/<name>.realm.json`,
  `terrain/maps/<name>.terrain`) are removed by hand, which also undoes a realm made by mistake
  (D65). It will need to despawn the realm and its sun and free its render layer, which no code
  does. *Gate:* realms deleted often enough to miss it.
- **X80** Nav points drawn as markers in the editor's view, those of other realms dimmed, so an
  underground level can be laid out against its overland counterpart without showing two realms at
  once. *Gate:* building a level that needs it; at the earliest, PAN36's overlays.
- **X81** A switch for the selected parcel's overlay between the contour as edited, which it shows
  now, and the smoothed ground the game draws, as faery had. *Gate:* sculpting (PAN38d) that needs
  to see where the smoothed ground lies.
- **X83** Bevy's math types handed to rapier directly. Bevy is on glam 0.34 and rapier on 0.33
  (through `glamx`), so each crossing converts with `panoply_core::rapier_math`'s `to_rapier` and
  `to_bevy`. *Gate:* a rapier release on Bevy's glam; then delete the module and its calls.
- **X86** Dynamic lists in SAGA, beyond fixed-size arrays ([saga.md](saga.md), Values). Open: how
  one lives on a stack that holds no owned data, and whether lists weaken the rule that sets of
  entities are native aggregates. *Gate:* a helper module that needs a list whose length is not
  fixed.
- **X87** Struct types declared in SAGA, laid out in slots as host-declared ones are
  ([saga.md](saga.md), Values). Not scripted aspects, which the editor and saves see: these live
  only within scripts. *Gate:* a helper module that needs one.
- **X88** A SAGA language server, for semantic tokens and diagnostics ([saga.md](saga.md), Editor
  support). The compiler stops at the first error; the server needs recovery, to report more than
  one. *Gate:* modules long enough that fixing one error per compile slows writing them.
- **X90** Scans in place of polling, for SAGA's reactions ([saga.md](saga.md), When reactions run):
  a reverse index from `(Entity, ComponentId)` to cells, a `Changed<C>` system per watched type,
  `summary_tick` on rarely changing components, and observers for removals. Only a component's own
  crate can give it `summary_tick`, so Bevy's built-ins (`GlobalTransform`, `Visibility`) get it
  only from upstream, as bevyengine/bevy#26739 proposes. *Gate:* the reaction pass's polling shows
  in `plans/perf.py`, or reactive cells number in the hundreds.
- **X91** Module-level `let` and `const` in SAGA: constants a helper module shares among its
  functions. They parse, and compile to an unsupported-feature error. *Gate:* a helper module needs
  one.
- **X92** Closures in SAGA, downward only ([saga.md](saga.md), Values): lambda syntax, function
  types as parameter types, structural unification of function types, and host functions that call
  back into the VM. The VM's single stack makes a capture an absolute index. *Gate:* the first
  native aggregate that wants a script predicate.
- **X93** A corpus of realistic SAGA formulas, for benchmarks and as a regression suite: a few dozen
  of faery's predicates (`design/scripting/predicates.md` in faery) and its aspects' conditions,
  translated to `.saga` under `crates/panoply_saga/tests/corpus/`, run over a world of a few hundred
  actors. It measures the reaction pass, tracking's dedup among its costs. *Gate:* the read counts
  of the reactions step ([saga.md](saga.md), Order of work) show tracking as a cost, or X90's gate
  fires.
- **X94** An editor list of the formulas that failed to compile, each naming its asset and the
  object it belongs to, with a way to open it to fix. Each `Formula` keeps its error
  (`Formula::error`). *Gate:* PAN28's property editor, which edits a formula field.
- **X95** JSON schemas for exemplar files, for VS Code's completion and validation when editing them
  by hand. Generate them from the type registry, as `bevy_remote`'s `registry.schema` does for each
  reflected type, so only the envelope (names to entries with `type` and `aspects`) is written by
  hand. faery's schemas (`packages/schemas`) describe a format Panoply no longer has and are not
  ported. *Gate:* hand-editing exemplar JSON becomes routine again.
- **X96** Check the formulas in a precinct instance's own aspects, as exemplars' are (D71), against
  the instance's aspects and its exemplar's chain, once the precinct's exemplars have loaded. Until
  then such a formula is checked only as it runs: a missing component fails its evaluation, logged
  once. *Gate:* the first precinct instance with a formula of its own.
- **X98** Port the property editor's walk and apply (PAN28) to `bevy_reflect2`, as an early customer
  whose findings go upstream. Worth it only while Bevy is still shaping the crate; once its own
  crates have moved, Panoply follows with them. *Gate:* `bevy_reflect2` can reach a field by path,
  read its attributes and make a default value, soon enough that a report can still change it.
- **X99** Inheritance of single fields within an aspect, which faery had for its archetypes' own
  fields through JavaScript prototypes. An aspect that wants it bears the cost: a field of type
  `Inherit<T>`, whose `Inherited` is a key the file omits, `Absent` a `null`, and `Present(v)` a
  value, resolved where the chain is, at evaluation: an `Aspect::inherit` hook that `UpdateAspects`
  calls with each farther aspect of the type. The editor shows an `Inherited` field dimmed with the
  value it resolves to. An exemplar's `display_name` is the plain case, an `Option` read along the
  chain. *Gate:* an aspect that needs one field overridden and the rest inherited, likely colors.
- **X100** A report of the fields catalogs hold that no type reads, to adopt (as PAN28b adopted
  colliders' `margin`) or retire: the keys in a file's JSON missing from its exemplars serialized as
  loaded, which is half of what saving does (D73). *Gate:* the first pass to retire fields.
- **X101** Gizmos in the view for the field being edited, such as a collider's box or an offset's
  point, dragged to fit the visible mesh, where today the numbers are nudged in the panel. *Gate:*
  the property editor has a selected field, which a gizmo would follow.
- **X102** A collider switched to another shape starts the dimensions it does not share at their
  types' default, 0, so a box made a sphere has no size, and the physics drawing shows nothing of
  it. Candidates: dimension newtypes with sizable defaults (`Radius`, `HalfExtents`, D45), judged
  clutter for now; or marking a collider of no size where colliders are drawn. *Gate:* the editor
  draws colliders itself (X101, or PAN151's retained gizmos).
- **X105** Sweep the game's per-frame systems for workarounds that satisfy the borrow checker at a
  cost: a query collected into a `Vec` before mutating, a cloned handle or asset, `mem::take` or
  `resource_scope` around a resource. Each is fine alone; many in a hot path stand in for a split of
  the data. The editor (`panoply_editor`) is exempt, as its performance matters little. Read only: a
  list for the author, ranked by how often each runs. *Gate:* game-side performance work begins, or
  a frame-time regression in `docs/perf.csv` that a profile does not explain.
- **X109** Scenery phasing, by layers: scenery that appears with a quest stage, such as the harvest
  festival's booths. A realm has named layers, each with a reactive `when` formula (SAGA's cells,
  X7). A layer's content is a patch of walls, fixtures and floors, kept with the precinct or apart
  from it, and only ever adds: a layer never removes what the base or another layer placed. Actors
  phase by their own aspect (R10). A layer that switches applies only while its precinct is off
  screen or behind a cut, as R10 has actors do, so nothing appears or vanishes in view. In the
  editor, layers are shown or hidden for authoring, and a control picks the current layer, to which
  every wall, fixture and floor placed then belongs; the scenery palette's Layers button
  (`SceneryTool::Layers`) is its place. faery had layers too (`engine/src/world/structures/`), not
  ported, and never finished their editor: the editor is designed anew. A switch rebuilds the
  navigation mesh of each precinct holding scenery on that layer, and only those, by queueing
  `MarkNavMeshStale` for it, since a removal despawns elements without the markers that rebuild a
  mesh otherwise (D100). No phased terrain or terrain effects: possible, with no customer. A mod's
  scenery is the same additive patch: it adds walls, fixtures and actors to the game's precincts,
  and precincts where the game has none, so a mod ships its own precinct index (PAN100), joined with
  the game's, and its own instance index. Loading reports a key that two mods, or a mod and the
  game, both hold, naming both owners ([instances.md](instances.md), Ids). *Gate:* the first quest
  stage that changes scenery, or the first mod that adds scenery.
- **X107** Ladders. The `Ladder` wall tile (`wall-tiles.exem.json`) has a `ladder` collider and
  `top` and `bottom` marks, the climb's ends; nothing reads either. *Gate:* actors climb.
- **X111** Reordering list items in the property editor. No list edited so far has an order that
  matters (colliders, models); dialogue responses and a book's contents will. Only on lists marked
  as ordered, by an annotation on the field, so others never show it. "Move up" and "Move down" in
  the item heading's menu, as faery's ▲ ▼ did, with no button of its own; each one edit, a new
  operation moving an item from one index to another, saved as the array reordered. First `EditKind`
  goes, which the operation already tells (PAN109). Dragging by a grip (feathers has
  `GRIP_VERTICAL`) is more work for something used rarely, and finds no room on the heading. *Gate:*
  the first list whose order matters is edited (PAN78's books, or dialogue).
- **X112** Widgets an aspect adds to its pane's header, beside the + and ×: an eye that hides the
  gizmos an aspect draws for the selection, as `SceneryMarks`' marks are drawn, is the first.
  *Gate:* an aspect's gizmos get in the way of the view, or a second aspect draws them.
- **X113** Lists collapsed by default in the property editor: always, past a length, or remembered
  per type rather than per pane. Quests and dialogue will make property grids several screens tall.
  *Gate:* the first property grid more than a screen tall.
- **X114** faery's parcel and precinct readiness grid in the Show menu, drawn from the survey's data
  (`TerrainPending::survey`, `SceneryPending::survey`, PAN10). *Gate:* tuning load distances needs
  it on screen.
- **X115** Catalogs held by their owners: a live precinct holds the catalog roots and behavior
  packages (X17) its tables name, and they unload when it leaves the cache; a global set holds the
  rest: items, generic exemplars and the player. A global actor holds its own definitions while it
  is embodied ([instances.md](instances.md), Global actors). Now `CatalogRoots` holds every catalog
  it loads for good (D27), as one global set. No LRU: every path has an owner, and the precinct
  cache already keeps a precinct a while after it leaves the view; faery's LRU made up for
  references with no owner. A root keeps its labels only because its loader stores their handles in
  it (D27; Bevy drops its own once the load is processed), so a package's loader must do the same.
  First measure the memory a catalog holds and the hitch of loading one. *Gate:* the first regional
  behavior packages (Marheim's).
- **X116** faery's button by a world-location field (`WaypointFieldEditor.tsx`,
  `PlaceWaypointTool.ts`), which set the field by a click on the map, converted into the fixture's
  frame. A path's points are edited in the world since PAN102c, so it is wanted only for a field no
  fixture owns. *Gate:* an aspect field holding a place in the world, such as an actor's home.
- **X117** Regional bundles: one file per region holding catalog entries of several kinds, as faery
  grouped its catalogs ([faery.md](faery.md), Catalog entries), holding the same typed entries, so
  `file#Label` references and entry types stay as D91 has them. Open: whether a bundle marks each
  entry's kind by a section per kind or a `type` field per entry. The need may go: a text format for
  dialogues and remarks ([dialogue.md](dialogue.md)), and spawn and loot tables as SAGA functions
  over imported exemplars (X118). *Gate:* the first regional kind.
- **X118** Assets imported into SAGA by name (`import exemplars::items::{WolfPelt};`), each a typed
  constant of a host type: an exemplar's handle as `Exemplar`, an entry's as its own type. The host
  resolves an import as the script compiles, the handle held as a deferred dependency, not a loader
  dependency, since an exemplar already loads its modules as loader dependencies and the reverse
  would be the cycle D183 avoids; the handle is checked once its catalog loads: a missing label, or
  an exemplar of the wrong instance type for the function given it. A spawn or loot table could then
  be a function rather than data with paths written as strings, and a keeper's collection (X218)
  could ask whether a container holds one exemplar. Until then, `has_item` with a misspelt path is
  false, and nothing says why. Shares X65's id scheme. *Gate:* the first spawn or loot table, or
  X218.
- **X120** Navigation meshes for large actors: a second mesh per precinct, its obstacles grown by a
  larger agent radius, built only where an actor larger than human is simulated (R83), which closes
  the doorways it does not fit. Every character is human-sized today (`CollisionSize` radius 0.3);
  the generator's radius is a constant (`AGENT_RADIUS`). *Gate:* the first actor larger than human.
- **X121** The editor flags door volumes that touch, which merge into one door polygon. A double
  door is one double-wide element today (`IronFenceGate`), whose two leaves are named as one door.
  *Gate:* the first door made of two door elements opened in tandem.
- **X123** How what a quest changes reaches the things it changes: actors' goals and presence (their
  lines come by role, D216), realm layers (X109), and stateful walls and fixtures, such as a
  portcullis open once a stage is reached. World-side, each thing carries its own condition, naming
  the quest, which is global, and the logic is spread across the world's data. Quest-side, the
  quest's file holds a binding for each thing, by key, which the thing takes as it spawns
  ([instances.md](instances.md), Instances take their bindings from quests): a quest stays in one
  place, and two mods can each give one character a quest, both surviving, but inspecting a thing
  does not show what quests do to it. Exported, the facts a quest offers (D198) are D122's signals
  too, and each thing binds to one, picked rather than typed: the world reads them with the
  machinery mechanisms use, and the reverse index shows what binds to each, so inspecting a thing
  shows what quests do to it. A binding's source is then an instance or a global, a quest or later
  the game clock. With keys, no way needs global actors or names a precinct. Or split by kind
  ([Exemplars.md](Exemplars.md), Quest-side composition, Worked example: three quests, Leaning).
  Settled by reading one quest written each of the three ways, as example code side by side. *Gate:*
  PAN6, whose quest gives actors goals and presence. For presence the author leans quest-side: the
  quest supplies the bound actor's `Presence` (D123).
- **X125** Seams beside obstacles: each precinct's mesh is built from its own geometry alone, so an
  obstacle just across a seam does not narrow this side's mesh, and a route along the seam may pass
  within the agent's radius of it. *Gate:* a route seen clipping an obstacle across a seam.
- **X126** Ladders in routes: the mesh has no links off it, so a ladder is joined into a route by
  the search, as a crossing between the polygons at its foot and its top. faery cut a route short at
  its first ladder, for the actor to climb and ask again. *Gate:* the first ladder an actor climbs.
- **X127** Pathfinding queries: the nearest reachable place that meets a predicate, by path distance
  over the loaded navigation meshes (R8), searching outward from the actor and stopping at the first
  place that passes or at a cost limit, with none found a result of its own. Customers: `Exit`, a
  goal that sends an actor to the nearest place out of the player's view, if there is one, so a
  released or dismissed actor walks out of sight rather than standing until the player leaves
  ([instances.md](instances.md), Becoming global, and going home); fleeing to nearby allies (R95);
  and R79's nearest use mark, which a plain path search covers until then. *Gate:* `Exit`, or the
  first actor that flees.
- **X128** Keyboard-only and mouse-only playthroughs: driver plans that play the major features,
  combat and a quest's actions, end to end, once with only the keyboard and once with only the
  mouse, so that neither way of playing loses a feature. Long, so tagged `manual`, which a run of
  `plans/` leaves out unless asked for. *Gate:* PAN6, the first quest with combat end to end.
- **X130** Cheaper portal views: about 1.6 ms a frame each on an M1 Pro ([notes.md](notes.md), a
  portal's cost), beyond what fewer entities (PAN112) saves; four on screen in the playground's lair
  cost 7.8 ms, a frame budget ([notes.md](notes.md), four portals on screen). Shadows stay: a portal
  sits in a frame (a cave mouth, an arch) whose mesh is repeated at the far end, and the illusion
  holds only if both ends' shadows match. Candidates: no redraw while neither the camera nor the far
  end moves, which freezes water and animation seen through it; fewer per-view buffer uploads and
  less staging-buffer churn, most of the view's cost. *Gate:* PAN112 lands, then two portals on
  screen at once, or one that costs a frame budget.
- **X131** Global actors, as [instances.md](instances.md)'s Global actors section has them:
  `ActorRoster`, an actor becoming global as a travelling goal starts and released by `Release`, a
  kernel while far from the player, and going home with its state, which the home takes as it next
  loads. A dismissed follower walks out of sight and waits at a place of their own. Revises R7, R83
  and [save-games.md](save-games.md)'s followers and moved homes. *Gate:* PAN303d, the first
  follower, or the first escort.
- **X132** Saved state across patches. Once a release has shipped saves, two edits lose an
  instance's saved state. A patch that moves a keyed instance to another precinct strands its
  entries in the old precinct's chunk, which the new precinct never reads. And an instance whose
  reason for a key goes loses the key at save ([instances.md](instances.md), Ids); if the reason
  returns it gets a new key, which old saves do not match. Proposed: a map of every key to its
  precinct, built when the game is packaged (the checked-in index lists only labelled and
  cross-referenced instances), so that on load an entry whose chunk's precinct no longer holds its
  key moves to the precinct that does; and saving stops taking keys from instances that shipped in a
  release. *Gate:* the first release with save games (PAN82 or later).
- **X133** The instance list filtered by exemplar within a kind, beside its kind toggles. *Gate:* a
  precinct holding more instances than the kind toggles and the filter box can narrow.
- **X134** The instance list's funnel (`adornment_menu_button`) offered to feathers, which has no
  adornment that opens a popup for a text input's box. *Gate:* the author's call, once the editor
  has used it for a while.
- **X135** Tuple types and literals written in SAGA, `(f32, i32)` and `(a, b)`, laid out in slots as
  the host's tuples are ([saga.md](saga.md), Values). *Gate:* a helper module that needs one.
- **X136** Assigning to a field or an element of a SAGA local, `v.x = 1.0` and `a[i] = x`: a store
  at a slot offset, fixed for a field and computed for an element. *Gate:* loops, or a helper module
  that needs one.
- **X137** A reflection fallback for SAGA natives' arguments and results ([saga.md](saga.md),
  Values), for value types without a `FromSlots` or `ToSlots` impl: slots to a dynamic struct and
  `FromReflect`, and a reflection walk the other way. *Gate:* a native that takes or returns such a
  type.
- **X139** The accessor index, as D117 decides it and [saga.md](saga.md)'s Aspects has it, so that a
  formula reads a scripted aspect its catalog file does not name, as a derived exemplar in another
  catalog, a quest or a dialogue would. *Gate:* the first such formula.
- **X140** Movable weights: something the player pushes or carries onto a pressure plate, as faery's
  sliding blocks and stones pushed in front of a fireball emitter would also have been
  ([faery.md](faery.md), How far faery got). A movable is a fixture marked movable, not an actor or
  a new instance kind: an actor's goals, aspects and weighted push (D102) would all need
  suppressing, and its drift suits no puzzle. The fixture's placement is its home; its pose at run
  time is not saved, and it returns home when its precinct unloads or it crosses a boundary the
  fixture names, which keeps it in its dungeon. What persists is the plate's latch, not the weight's
  place. It moves by mode: sliding a cell per push, held against, or carried and set down; physics
  only for a puzzle that needs it. A plate's sensor senses movables beside actors (PAN79a). Open:
  routing around a resting movable. Either a cost per query, as an immovable actor blocks (D145),
  with box footprints; or rebuilding the precinct's mesh off the main thread when it settles (16 to
  28 ms, D99); or faery's capped polygons patched locally, last, since the cap changes every mesh.
  *Gate:* the first puzzle that needs a weight.
- **X141** The loaders that compile formulas (exemplars, catalog entries, precincts) on
  `bevy_reflect2`, which has no deserializer yet (bevy#26356). They need two things of it: a
  processor that sees each field of a given type as nested values deserialize, as `FormulaQueue`
  finds every `Formula` (a type that serde deserializes is never walked, so `InteractionDesc` and
  `SceneryAnimation` are reflected field by field); and a field the file leaves out taking its
  container's `Default`. Report both upstream while the deserializer is still being shaped; X98 is
  the editor's side. *Gate:* `bevy_reflect2` gains a deserializer.
- **X144** Enums in SAGA: a formula reading a component's or scripted aspect's enum field, comparing
  it against a variant (`self.door.state == DoorState::Open`) and matching on it, and a scripted
  aspect declaring a field of a host enum. Today an enum field is unreadable (D124). A fieldless
  enum fits one slot as its variant index, checked against the type's `TypeInfo` where it is read
  and converted back at the boundary, which keeps the stack free of references; a variant with
  fields is the harder half, laid out as its largest variant or left unreadable. *Gate:* a component
  or aspect a formula reads that needs a state with more than two values.
- **X145** The game UI's dialog styles and widget style sheets as BSN asset files, out of the `bsn!`
  scenes in Rust that name them by string (roadmap, Game UI), so a mod adds a dialog style without
  code. X58's font goes with them. A style keeps PAN128's fade and scale by extending the shared
  modal root (`modal()` in `styles.rs`), which holds `DialogTransition`. The reader's styles too
  (`reader.rs`), so a new face is an asset: its frame as the scene, and its lettering (face, size,
  title scale, colour, the two shadows' colours), now `CarvedLook` constants, as a reflected
  component on the style, which the renderer reads in place of the constants; `ReaderStyle` then
  names an asset, not a variant. *Gate:* BSN assets released.
- **X146** Disposition: whether one combatant is hostile to another, as state that formulas read, so
  that `Combatant`'s Attack is offered only against the hostile, and a friendly NPC turns hostile
  when struck. faery's `enemy` and `combatant` aspects mixed up whether an actor can fight with
  whether it is hostile. Hostility changes during play, so the player, followers, friendly NPCs and
  monsters share the combat aspects and differ by disposition and strategy package, not by which
  aspects they have. *Gate:* the first combatant that is not hostile, PAN172's follower.
- **X147** Regeneration in ticks: current health (PAN111a) rises by the tick ([stats.md](stats.md),
  Statuses), not every frame, so the formulas reading it (`badly_hurt`, PAN171's utility scores)
  wake once a tick per healing actor rather than every frame. Storing a value, its time and a rate,
  so that only a hit or a heal changes the component, wakes nothing between events, but every reader
  would need to evaluate it at the current time. *Gate:* PAN235, the first thing that heals.
- **X148** Adjectives, so that monsters of one kind are not clones whose fixed aggro radius players
  camp just outside: most orcs are Orcs, and now and then one is a Watchful, Cowardly, Angry or
  Robust Orc. An adjective is a list of modifiers, a status that never expires
  ([stats.md](stats.md), Statuses), and the goal trees read their thresholds (sense radius, flee and
  disengage) from stats so that an adjective changes behavior with no goal of its own. Appearance is
  a second axis, rolled from ranges on the exemplar (D28's colors and features, gear), which an
  adjective may narrow (a Robust orc larger, an Angry one in war paint) as a tell. Both are rolled
  at spawn with a seed the save keeps, so the combinations are never enumerated; an exemplar stays
  one per kit (an Orc Shaman), not one per adjective. The name joins adjective and exemplar through
  a localized pattern (X77). Camping's other half, pulling one at a time, is answered by allies that
  join a neighbor's fight (D210), not by adjectives. *Gate:* the first enemies spawned from a spawn
  table rather than placed.
- **X149** The rest of the combat pipeline, past the statuses' interceptors of blows (D204).
  Interceptors on equipment, as armor's, and on skill use, as an area spell's buff that slows every
  skill used under it. Damage with its source, typed entries and resist tags, as faery's damage
  event had ([faery.md](faery.md), Combat), for an interceptor to match: poison resistance weakens
  each poison tick. What follows damage observes `DamageTaken`; threat does not yet, since a skill
  gives it whether or not it does damage. What a resistance does is proposed in
  [stats.md](stats.md), Resistances. *Gate:* the first armor or resistance.
- **X150** Additive blending for overlays, as faery drew many of its own: `AlphaMode::Add` beside
  the overlay materials' `Blend` (`panoply_overlays`' `material.rs`), chosen per overlay. It reads
  better over a dark or busy scene, and overlapping shapes brighten rather than hide each other.
  *Gate:* an overlay that alpha blending makes hard to read.
- **X151** A direction marker: a marker aspect whose overlay draws the fixture's facing, for a
  marker whose facing is data, as `tambry.ivy.counter`'s is (which way Ivy faces behind her
  counter). faery drew an arrow on any marker with `showOrientation`; PAN102 drops it, since an area
  and a path ignore their facing. A water current draws its own, along x (D191). *Gate:* something
  else reads a marker's facing.
- **X152** Tooltips on the property editor's aspect panes: an inherited aspect's naming the exemplar
  it comes from, the × saying whether it reverts an override or removes an aspect, and a missing
  aspect's warning naming why it cannot attach at its defaults (D121), as the field with no default.
  The panes show the styles alone until then. *Gate:* tooltips in Bevy's editor widgets (the
  author's ticket upstream; jackdaw has them).
- **X154** Bindings in goal trees, `Node { ... } as name [ ... ]`: a node publishes a value, a
  component on its entity set before its children run, which formulas in its subtree read as
  `name.field`, tracked as any component read is ([behavior.md](behavior.md), Format). faery's work
  trees used one for the fixture's position, which `LookAt { target: Scenery(fixture) }` reads
  directly. *Gate:* the first goal whose subtree reads a value only it computes, such as a pursued
  target's last seen position.
- **X155** The rest of `Approach`'s range (PAN134e): a least distance, arrived only between it and
  the greatest, with a route that ends outside it, which `RouteQuery` cannot yet ask; and line of
  sight (R89). An archer closes to shooting range without coming within reach of a blade. *Gate:*
  ranged combat's approach, or `Accompany` (X226).
- **X157** Ivy's full day and night: her day's work (`behaviors/tambry.saga`) by daylight, and by
  night asleep in `tambry.ivy.bed`, as faery's `ivy` was (`behaviors/tambry.tsx`), the switch a
  condition on the clock. *Gate:* PAN121 and PAN134b.
- **X158** Spooksy's later behaviors, after PAN144's, each taken up when its clips are drawn and its
  goals have landed: tagging along at the player's heel round town, and drifting home past the walls
  (followers, R86); making the rounds, sitting by a townsperson at work and leaving Sigrid be while
  she sweeps (PAN138a's reading of another actor's state; a Sit clip); begging by the cook pot while
  Ivy uses it; napping by the inn's hearth at night (PAN121's clock, `Park` if he gets a bed);
  barking at guards and the Watch passing through (disposition, X146; a Bark clip and sound).
  *Gate:* PAN144, then each behavior's clip and goals.
- **X159** A `Ranked` composite (R51), an if / else-if chain: the first of its children whose `when`
  holds, as the alternatives to one step inside a longer tree. Choosing between goals is otherwise
  the roots' competition by priority, and faery's content never used its `Ranked`, so it waits for a
  tree that would otherwise copy a complex parent chain once for each alternative. It chooses by
  `when`, not as R51 has it by the first child that does not fail (D138). *Gate:* that tree, after
  PAN134b.
- **X161** `CompositeLayer` on any UI node, sending its subtree offscreen, as CSS's `will-change`
  hints at an animation without naming it, for effects (fade, scale, blur) on a layer below a root.
  Bevy honours `UiTargetCamera` only on a root and strips a nested one each frame
  (`propagate_ui_target_cameras`), so it is a change to `bevy_ui_render`: extraction sends the
  subtree to an image of its size, and one composite item takes its place in the stacking order.
  PAN128's premultiplied composite and lifecycle carry over. A proof of concept upstream at most.
  The speech card wanted one, and fades its parts one by one instead (D164). *Gate:* a layer wanted
  below a root (a HUD panel), after PAN128.
- **X162** Upstream tickets from PAN128, for `bevy_ui_widgets`, whose game UIs want transitions;
  feathers keeps its scene and despawns at once. Panoply's modal fork (D155) is the prototype for
  the first two: the modal's click handling not assuming the barrier is the dialog's ancestor
  (`modal.rs`), so a frame can be its own root; and a closing state apart from exited, which an
  owner that despawns on `RequestClose` never sees
  ([bevy#26761](https://github.com/bevyengine/bevy/issues/26761)). Then premultiplied blending for
  an `ImageNode`, though a `UiMaterial` can set its own
  ([bevy#26760](https://github.com/bevyengine/bevy/issues/26760)). With X161 upstream, the frame
  could stay the barrier's child. Bevy's review queue is the constraint, short of reviewers. *Gate:*
  PAN128 lands, and the author judges the queue has room.
- **X163** GPU particles, as [particles.md](particles.md) designs them beyond PAN86a's CPU path:
  spawn and update dispatches in the lower layer, with both consumers that test its boundary, the
  curated uber-shader and WGSL compiled per effect. *Gate:* an effect whose particle count the CPU
  path cannot carry within the frame, measured in `plans/perf.py`.
- **X164** Mesh particles (particles.md's requirement 2), aligned to the camera, the direction of
  travel or world up. *Gate:* an effect that billboards cannot draw, such as a spell's shards.
- **X165** A browser build, against D141: first only compiling the game for `wasm32` on WebGPU and
  measuring its frame time in a busy spot, before any design for assets, saves or threads. *Gate:* a
  browser demo wanted, such as one on itch.io.
- **X166** A read-only graph of a dialogue set's states, drawn from its text: a panel of PAN228's
  extension, redrawn on save from the checker's states and `next:` links, by Mermaid, a box per
  state and an arrow per option, unreachable states red, a click going to the heading
  ([dialogue.md](dialogue.md)). The checks catch the mistakes; the graph is for following the flow.
  *Gate:* PAN228 landed, and a dialogue set whose flow is still hard to follow from its text.
- **X167** Durable scripted state: a scripted aspect's state field marked `#[durable]`
  (`#[durable] state disarmed: bool`) outlives its precinct's eviction and goes into a save, as a
  native aspect's state does through its `Aspect::save` ([save-games.md](save-games.md), Chunk
  format); unmarked fields are forgotten, as a door's open state is. So a trap a quest needs
  disarmed stays disarmed. A scripted aspect has no Rust `save`, so the mark is how its author
  chooses. *Gate:* the first scripted state that must outlive eviction.
- **X169** Upstream fixes to Bevy and feathers, each found in Panoply. Each item leaves when its fix
  reaches the locked Bevy, taking its workaround (`TODO(X169)`, beside the item's name) with it; the
  unfiled ones are the author's to file. *Gate:* a Bevy bump that brings one.
  - Bevy's inspector overlay adds `FeathersPlugins` itself, so an app that adds them too panics; it
    should add them only when they are missing. `EditorPlugins` leaves them out (D166).
  - Number input: at `SurfaceLevel::Higher` the field fill is raised to `GRAY_3`, the label's fill,
    so the X, Y and Z labels vanish into it
    ([bevy#26534](https://github.com/bevyengine/bevy/issues/26534)); `raise_input_labels`.
  - Number input: a stepped input drags a step per 100 px (`BASE_DRAG_SPEED`), so a snapped value
    sits still for an inch; faery dragged a step per pixel
    ([bevy#26533](https://github.com/bevyengine/bevy/issues/26533)). Panoply cannot set it.
  - A camera's `is_active` turned on from a plan panics in `prepare_lights`, which unwraps cascades
    built only for cameras already active. `plans/ablate.py`'s `camera inactive` hit it with a
    portal in view, and once ended the app silently at (23, 23) in the lair; it now ends the portal
    views while the camera is off (`camera_off`)
    ([bevy#26758](https://github.com/bevyengine/bevy/issues/26758)).
  - `NoCpuCulling` inserted or removed on a mesh being drawn panics ("Binning main entity ... when
    it was already binned", `render_phase/mod.rs`). `plans/ablate.py` hides flora for a few frames
    around the change (`flora_marker`).
  - A camera's `RenderLayers` emptied and then restored panics in `prepare_lights` (`light.rs`, no
    cascades yet for the view), kin to the item above. `plans/ablate.py` no longer blinds a portal
    camera, so nothing works around it.
  - Bevy re-uploads whole buffers every frame through `Queue::write_buffer`, each batch set's binned
    instance buffers above all, and wgpu creates and frees a staging buffer for each call: about 1.5
    ms of `Falryn`'s frame ([notes.md](notes.md), the submit). Retaining what has not changed is the
    likely fix. No workaround. [bevy#26580](https://github.com/bevyengine/bevy/pull/26580), batching
    the scene-unpacking uploads, saved nothing measurable on `Falryn` (`plans/perf.py`, two runs
    each against Bevy main, 2026-12-12), so it likely misses the binned instance buffers.
- **X170** Holding Up or Down in the Go To list steps once: `chooser` binds them as `Button`
  actions, which see no OS key repeats. *Gate:* `bevy_action_map`'s chunk 208; then bump the lock
  and add `.key_repeat()` to the two bindings.
- **X171** Climbing onto furniture at sitting height (benches, hay bales, about 0.45 m), above
  R105's 0.25 m step. The author leans to yes, with resistance: slower than walking, perhaps a clip
  of its own. A new feature, not part of stepping. *Gate:* content that needs it.
- **X172** A formula reading an instance whose precinct is not loaded suspends, and each consumer
  falls back silently ([saga.md](saga.md), Values), so an author cannot see that a quest's condition
  is false only because its target is unloaded. A suspension logged once per formula and target, and
  marked on the formula in the editor. *Gate:* the first chunk that reads across precincts.
- **X173** An instance whose `SceneryAnimations` move more than one of its models binds only the
  last to spawn: `bind_scenery_animations` runs per model and inserts the instance's one
  `BoundAnimations`, so the second replaces the first. *Gate:* the first instance animating two
  models.
- **X174** SAGA's promise that no script panics is tested only on hand-picked inputs
  (`tests/no_panic.rs`): a `cargo-fuzz` target compiling arbitrary formulas and running what
  compiles. *Gate:* the author's approval of the dependency.
- **X175** SAGA type definition files. A script compiles only in a running game, which supplies the
  host's types. Instead the host's definitions would be extracted to a source file of intrinsic
  declarations, as TypeScript's `.d.ts` files are, so a script compiles or validates without the
  game. It needs the language to declare intrinsics, and every host type to be expressible in SAGA.
  *Gate:* a need to compile or validate scripts offline.
- **X181** Support roles: henchmen outside the circle who act on the fight rather than on the hero
  (grappler, weapon passer, blocker, and the rest of [combat.md](combat.md)'s Support roles), each a
  chunk of its own, with the tactics that choose it (PAN171). *Gate:* the author judges basic combat
  fun, playing PAN111d's arena.
- **X182** Followers' pools, each follower's own ([combat.md](combat.md), Followers), on PAN170i's
  pool. *Gate:* the party model is decided ([goals.md](goals.md), Party).
- **X183** A worker moved a little off its stand point steps straight back, tool in hand, and
  resumes its clip, rather than its `Contingent` putting the tool away and travelling back; or one
  goal that travels, stands and works. Both are D153's alternatives. *Gate:* something moves a
  working actor that a clip's footing does not stop, as combat's knockback (PAN111).
- **X185** Options in the system menu, which faery's had. *Gate:* the first setting a player
  changes.
- **X186** Resuming a composite where it was: `resumable: true` on a `Sequence` or `Contingent`
  keeps its place across a pre-emption, which otherwise resets its tree (PAN134b), as a counted
  `Repeat` keeping its count or a long errand not starting over. *Gate:* a tree that reads wrong
  restarted.
- **X187** Directional focus scoped to the open modal: Bevy's `AutoDirectionalNavigator` picks
  candidates by camera and visibility alone (bevy#21679), so with anything focusable behind a
  dialog, a press inside it could land there. A step gathering candidates only below the innermost
  modal `TabGroup` holding focus, scored with Bevy's public `find_best_candidate`, as Tab is already
  trapped there. *Gate:* something outside a dialog takes focus while one is open, as an accessible
  HUD would.
- **X188** A carved face cut by a shader, not stacked copies of its text (`carved` in `reader.rs`):
  the text drawn once offscreen as a mask, as `CompositeLayer` draws a dialog while it fades, and a
  pass cutting it into the face with a blurred inner shadow and highlight, at any scale and stroke
  width, in place of a copy per physical pixel of shade, which is hard-edged and grows with the
  scale factor. *Gate:* the author takes up the experiment, or a face the stacked copies render
  badly.
- **X189** An `attach` hook: an effect run once as an aspect attaches, whose results a save keeps,
  as faery's `enemy` rolled its loot in `init`, beside PAN104d's deadline hook in the same table.
  *Gate:* the first aspect that must roll or set up state as it attaches, such as rolled loot.
- **X191** A turn's stride by its rate: the turn clip blended over the stand by a weight that grows
  with the turn rate, so a slow turn takes small steps, beside its cadence, which already slows by
  the square root of the rate (`TURN_NOMINAL`). `AnimationTransitions` sets the clips' weights each
  frame, so a steady partial blend is weighting of our own beside it. *Gate:* slow turns reading as
  too big a step for how little the actor turns.
- **X192** Ask Bevy for what widget style sheet files need from BSN asset files: a scene loaded from
  a file that resolves more than once, and list values ([widget-styles.md](widget-styles.md), Sheets
  in files). Drafted for the author to post as a HackMD or gist. *Gate:* Bevy's BSN asset loader
  under design (X145), or sooner if a design discussion for it opens.
- **X193** The followers' exchanges ([dialogue.md](dialogue.md), Followers): the party's scheduler,
  `prompt`, the cooldown and seeded draw, `played()`, none in combat, and the played `once`
  exchanges in the save. *Gate:* two followers travel with the party (X131) and PAN120i has landed.
- **X194** Animated portraits, as a quality option: a portrait clip made for the close view (the
  stand clip looks twitchy there), and either the portraits taking turns at one camera a frame
  (`PortraitUpdates::Shared`, about 1 ms for four) or one orthographic camera drawing every copy
  into a cell of one image, so one camera's cost covers all (D165). Live portraits have been
  measured only on Falryn ([notes.md](notes.md)): measure on Aerdra too. *Gate:* a portrait clip
  exists.
- **X195** Remove `panoply_render::cascade_layers`, which drops a directional light's cascades for
  cameras outside its layers, once Bevy builds them only for cameras that share them
  ([bevy#26867](https://github.com/bevyengine/bevy/issues/26867)). *Gate:* a Bevy bump that includes
  the fix; then `perf.py` with and without it.
- **X196** Metal in portraits: `shade_portrait_copies` keeps only a `MetalMaterial`'s base, so its
  painted-sky reflection (D132) is lost; a banded version, as PAN163c gives hair its shine. *Gate:*
  a character whose head or shoulders wear metal.
- **X197** A load check warning of an actor exemplar, not abstract, that can be neither talked to
  (`Conversant`) nor attacked (`Combatant`), so no click on it leads anywhere
  ([portraits.md](portraits.md), Targeting). Most actors have neither while the game's content is
  unwritten. *Gate:* the pre-ship stage, when incomplete content is sought out.
- **X198** A name on two lines, on the tall ribbon, where the display name does not fit squeezed
  ([portraits.md](portraits.md), Names). The art, `portrait-nameplate-tall.png`, has room for two
  lines of the 12 px name, set close, as a plain image; for more, it slices between its rows 66 and
  80, above the folds. Until then a long name overflows the ribbon. *Gate:* a display name too long
  for the ribbon at 70%.
- **X199** Portraits hidden while the game is not interactive ([portraits.md](portraits.md),
  Layout): play's `show_play_portraits` shows them in `GameMode::Play` alone, which knows no cut
  scene. *Gate:* PAN199 has landed.
- **X200** Disabled dialogue options: `enabled:`, a second formula beside `when:`
  ([dialogue.md](dialogue.md), Conditions), shows an option the hero cannot yet take dimmed and
  refused rather than hidden, so the player learns it may open later. Legacy of Storms gates such
  options on a skill ([virtues.md](virtues.md), Gates) and marks them with the virtues' icons
  (`opt-just`, `opt-merc`, `opt-wit`, `opt-grit` in `artwork/icons/dialogue/`); the engine names
  neither. Open: the disabled look, apart from a chosen option's dimming. *Gate:* the first dialogue
  with a skill-gated option.
- **X201** A conversation's skip on the pad, and the pad's guesses at it (D171): X skips, since A
  chooses an option, and A or B while a line follows shows "[X] Continue". *Gate:* PAN129 binds the
  gamepad.
- **X202** A remark's gesture and turn to the player (R53): an upper-body clip and a head turn while
  the body walks on. The remarks of PAN120c go without, since the animation has no layers yet; the
  head turn is PAN178's gaze, set by `Speak` without a goal. *Gate:* PAN178, or animation layers
  that play an upper-body clip over a walk.
- **X203** Temperament: how often an actor speaks, its voice's cooldown per actor rather than one
  constant (`REMARK_COOLDOWN`), long for the taciturn and short for the chatty, and later how
  temperament scales a thought's salience (a gossip leaning to news). *Gate:* the first character
  who should talk more or less than the others.
- **X204** Loot tables: what a container or corpse holds, rolled rather than placed, as faery's
  `ItemTable` rolled it (`engine/src/world/tables/ItemTable.ts`: a weight per entry, a count range
  and a distribution curve). A catalog kind (D90), authored apart from what an NPC wields (D152);
  not `StartingContents`, which are placed ([items.md](items.md), Starting contents). *Gate:* the
  first container or corpse whose contents should vary.
- **X205** Price, currency and barter: an item's base price, which item is money (a ruleset setting
  naming its exemplar, not an aspect), a shop's panel showing the count of it held, and selling,
  which a quest item's category forbids ([items.md](items.md), Categories). Food is what gives coin
  a steady use ([combat.md](combat.md), Healing), so a cook or a grocer is the natural first
  merchant, if eating heals (X270). *Gate:* PAN235, or the first merchant if sooner.
- **X206** Dropping an item into a pile: the world entity a dropped item's entry is moved into, its
  look from the item's `ItemModel` or a sack for several ([items.md](items.md)). *Gate:* the
  inventory screen offering Drop.
- **X207** Weight and encumbrance: an item's weight, in `Item`, and a penalty for carrying more than
  a limit, so that hoarding has a cost. The limit may be a stat ([stats.md](stats.md)). Skyrim and
  The Witcher slow an overloaded player, which punishes winning: after a boss's loot, a crawl home
  rather than drop anything valuable. The lean, cinematic rather than realistic
  ([goals.md](goals.md), Art): the penalty falls in fights, the overloaded hero handing over more
  tempo per action ([combat.md](combat.md), Tempo), never on the walk; and weight is for the bulky
  (armor, weapons, pelts), valuables and quest items weighing little or nothing, so a big haul
  rarely overloads. Also open: the loot screen showing what taking an item does to the load, and
  somewhere for the surplus to go (a follower, a stash). *Gate:* the player's inventory screen,
  where a load can be shown.
- **X208** The talent screen, opened over the character menu by a Talents button in its Skills tab
  ([character-menu.md](character-menu.md), Not tabs). *Gate:* PAN170a's talent asset, the first
  talent to show.
- **X209** The character menu's Party tab ([character-menu.md](character-menu.md), Tabs): the hero's
  stats ([stats.md](stats.md)), virtues and equipment, then each follower's, with a biography.
  *Gate:* the first stat besides health, or the first follower.
- **X210** A cutscene that changes for who is present ([dialogue.md](dialogue.md), Cutscenes):
  optional roles and variants within a passage. Until then a scene plays the same for any cast.
  *Gate:* a scene that must change for who is present, as a follower's lines in a shared scene.
- **X212** The main world on Bevy's single-threaded executor: 14 to 20% off `Falryn`'s frame
  (`PANOPLY_SINGLE_THREADED=1`), and steady from launch to launch where the multi-threaded executor
  varies by up to 1.5 ms; on `Aerdra`, no difference ([notes.md](notes.md), the main world on the
  single-threaded executor). Decided against for now: nthtensor's forte executor, Bevy's coming
  replacement, may change the answer, and the switch stays for the comparison. Its integration is
  public but experimental, the `forte_integration` branch of NthTensor's Bevy fork, from early
  November 2026, not yet proposed upstream. *Gate:* forte can be tried in Panoply; then both
  executors against it on `Falryn` and `Aerdra`, and a decision.
- **X213** A nav point's map icon as an `IconFile` (PAN204), not a name from a set of six written
  into `NavPoint`'s comment (`village`, `keep`, …): a closed set is content in the engine, which
  other games of the genre would not share ([modding.md](modding.md), Why). `NavPoint` is not
  reflected and no editor row shows the field, so it took no part in PAN204. *Gate:* the in-game map
  drawing nav points' icons.
- **X214** Putting items into a container (PAN106a takes only). Many games of the genre never allow
  it. A container that takes anything is a bank, which makes the player's inventory unlimited unless
  something collects what is left behind, and the containers' art leaves no room for controls in
  that direction. *Gate:* a quest that has the player place an item in a container, or a design for
  storage.
- **X215** Picking an actor by its posed mesh, not its capsule (D180). Bevy's mesh ray cast tests a
  skinned mesh in its bind pose, arms out where the standing clip has them relaxed, so the mesh
  would be skinned on the CPU for the test: each vertex by its joints' matrices, only for a mesh
  whose posed bounds (`DynamicSkinnedMeshBounds`) the ray crosses. *Gate:* a capsule missing or
  stealing a click on a living actor, as on a raised arm; a body picks by its posed bounds (PAN198).
- **X216** Paged text upstream (D182): `PagedText`, `TextPage` and their fragments as a proof of
  concept for a Bevy feature, text shaped once and shown across several nodes, with what Panoply
  found: a document wants a column of blocks, not one layout, for its alignments, gaps and indents.
  *Gate:* the Bevy maintainer who sketched it, or another, wanting it.
- **X217** Chained shelves: a container whose contents can be read (PAN206) but not taken, as early
  modern libraries chained their books to the shelf, so the rule explains itself without a crime
  system. A flag on `Container` saying whether its entries may be taken, true by default; a row that
  cannot be taken says why ("Chained to the shelf"). Fixtures that are books stay fixtures, read by
  their interaction. *Gate:* the academy's library, or the first other shelf that must not be
  emptied.
- **X218** A keeper's collection: a container someone watches over, its theme all data, so the
  mechanism serves more than one story. The first is the academy's library: leaving past her desk
  while one of its shelves is short of its authored contents, the librarian remarks "Please return
  those books when you are finished with them", a check on the shelf, not a crime; in conversation
  she takes the books back and returns them to the shelf, through `take_item` and `give_item`.
  Pressure without prohibition, so the shelf stays takeable. The same giving makes a quest: the
  keeper also takes items the player found elsewhere, and a stage's condition, a reactive formula as
  PAN120b's are, is true once the container holds enough that are not among its authored contents,
  so an item taken and returned does not count. Native: two host functions on any container, by
  exemplar against its `StartingContents`, one counting what is missing and one what was added,
  optionally of one category or of exemplars the script names, as a collection of one person's
  belongings is, which X118's imports check as the script compiles. Either counts items or distinct
  exemplars, as the mineralogical survey office, a second use, wants different rocks, not a stack of
  one. The keeper, the remark, the dialogue, what counts and how many are each use's own. *Gate:*
  the academy's librarian, and remarks a place sets off (PAN120's dialogue and an area the player
  enters).
- **X219** Long signs: a sign or plaque too long for its face pages, as a scroll does, its arrows
  above and below. The carved letters are copies of the text, each with a shadow, which a page's
  fragments do not carry (D182): either the fragments carry `TextShadow`, or each copy is a
  `PagedText` of its own. *Gate:* the first sign whose text does not fit its face.
- **X220** Uses a fixture offers: a fixture's aspect declares named routines (`uses { chop: … }`)
  that run under the actor using it, its config fields bound in, so a caller works a fixture without
  knowing what it is for, as *The Sims*' objects advertise their uses; it needs a goal that finds
  the use and spawns it under its user, given up for now (D131). *Gate:* an actor choosing among
  fixtures by what they offer, not by a label its package names.
- **X222** Chopping at a board, not a table: `Chop` names a `CuttingBoard`, already a fixture, whose
  own marks are its `work` mark and one `use` mark on the floor in front of it, so each board placed
  brings its stand and its turn picks the side. Until then a worker stands at any reachable `use`
  mark of its table, so every such mark needs a board placed by hand, and cordon posts close the
  sides that have none. *Gate:* a worktable with a reachable `use` mark its author leaves bare.
- **X223** The rest of WESL's import syntax ([saga.md](saga.md), Modules): `as` renaming, nested
  braces, `*` imports, names qualified through a package with no import (`package::a::f()`), which
  only formulas embedded in assets have, and `public import` to re-export. *Gate:* two imports
  binding one name, or a package wanting to re-export another's.
- **X224** An exemplar's info dialog, opened by an icon button in its pane's caption (a "Rename"
  text button would crowd the caption, and no Lucide or Material icon says rename), holding Rename,
  whose old name joins the `alias` list so precincts naming it still load, and Move to another
  catalog, which is also how an exemplar reaches a new, empty catalog: New and Clone use the chosen
  exemplar's. Both are rare, done today by editing the JSON. *Gate:* a rename or move wanted while
  editing, or a catalog with no exemplars to choose that New should fill.
- **X225** Footsteps: a gait clip gives the moment each foot lands, sent as an event on the actor,
  and an observer picks the sound, one of several takes, by the actor (boots, bare feet, paws) and
  the ground under it, so a clip's entry cannot name the file as D185's do. Dust or footprints would
  be observers of their own. The moments are named times in a clip, as PAN221's pose markers are,
  which PAN223 uses first. Open: whether they live there, with the motion, or in the catalog beside
  the clip's sounds. *Gate:* the first footstep recordings (I143).
- **X226** `Accompany`, the goal of a follower with nothing else to do (R86): on hand, not
  underfoot. It shares `Approach`'s range and PAN214's places but never finishes, in a low band that
  any interaction pre-empts. The range is wide, about 2 to 5 m, and the follower moves only once its
  leader is well outside it, so it does not answer every step; it yields when the leader walks at
  it; and its place is apart from the leader's and the other followers', out of doorways and the
  leader's line of fire. Catching up unseen and crossing portals (R84) are goals of their own beside
  it and `Approach`, not rules inside them: each has a `when` that brings it in and a higher
  `utility` (PAN138a). Whether a follower is following is state on the actor, which those formulas
  read and a test sets. *Gate:* the first follower (X131).
- **X227** A worker asks whoever is in its way to move. Where the player or a follower holds the
  last of a fixture's marks (`MarksBlocked`, PAN215), it stops just short, faces them and complains,
  a remark in its voice, rather than shoving at once. A follower steps aside (X226); the player has
  a few seconds, after which the worker pushes past or goes to other work, as its temperament has
  it. The first is Philo at his alchemy table in Tambry, a healer with no patience for oafish
  adventurers: a short wait, a sharp line, and he pushes past. *Gate:* PAN215, and Philo's work
  scripted (X228).
- **X228** Philo's day in Tambry: at work at his alchemy table (`tambry.philo.table`), and each
  morning a walk to the inn, where he sits at one of the tables for about a game hour, on any of
  `tambry.inn.bench.1` to `.6` with a free seat. So `Park` skips a fixture whose seats are taken,
  and a `Random` over the benches tries the next. The hour counts from when he sits, not from when
  he sets out: at faery's clock, 100 times real time (R99), it is 36 s, which the walk could use up.
  *Gate:* PAN121.
- **X229** Route searches that outgrow the queue (D188). First, a search paused across frames, which
  restarts when a precinct it touched gets a new mesh; then, if that falls short, searches in tasks
  off the main thread. *Gate:* one search measured well over `ROUTE_BUDGET`, or a crowd seen walking
  on the wrong way while it waits its turn.
- **X230** Non-lethal fights: bouts and brawls ([combat.md](combat.md), Lethality). They need a
  fight as state of its own (its members and sides, level and outcome), where R62 has only a combat
  mode set by distance; the bar's swap to bare hands; interceptors (X149) that stop a brawl's damage
  at its line and turn a bout's on pride, a pool (PAN170i); and a yielded state. Open: whether a
  player may turn a brawl into a battle, which the virtues might judge; at first they cannot.
  *Gate:* X231 becomes a chunk, for the bout alone; for the brawl, the first NPC the player can
  fight and must not kill.
- **X231** "Have a Nice Trip", the quest with the first bout (X230), parallel to "Up in Arms"
  (PAN6), neither waiting on the other. It has two parts, the first a delivery: Fiona Cooper, in
  Tambry, has the player take a wagon wheel, a quest item, to a farmhouse, whose farmer is
  PAN303c's; it needs an icon for the wheel, and none of what follows. Then she challenges the
  player to spar, and explains pride in her own words, since no gauge on screen is labeled.
  Accepted, she stands on open grass, her combat stance alternating with a taunting dance, which is
  only for show, and fights as the player does (tempo, PAN111b). She keeps trying to trip the player
  (Sprawling, [combat.md](combat.md)), and calls one who strays a coward. Winning teaches Trip
  ([learned-skills.md](learned-skills.md)), the first combat skill earned; until then, a player who
  lost or strayed can challenge her again, through dialogue. Needs the first status with the bar of
  icons that shows the player's statuses, and clips: a leg sweep, a fall into a sprawl, getting up.
  Open: how pride's gauge looks, so that it is not taken for health. *Gate:* PAN170i has landed.
- **X232** Walkable corner ramps. Navigation takes the top of a walkable collider that blocks the
  ground from its largest upward face (`top_face` in `clipping.rs`), and a corner ramp has two, so
  the ground at the foot of the other would be blocked. It needs a mark under both planes. *Gate:*
  the first walkable `corner_ramp`.
- **X233** The health bar in a non-lethal fight (X230): in a bout it holds pride, its liquid gold
  instead of red, from `#b78400` through `#d9ad00` to `#edd600` (`artwork/widgets/healthbar.svg`),
  and in a brawl a line across it marks where a fighter yields. The liquid's colors are already the
  material's (`HealthBarMaterial`); the line is new. *Gate:* a bout or a brawl exists.
- **X234** A bar slot's cooldown: how a slot shows that its action cannot be used again yet, and
  when it can, in place of graying it. Several looks are open, to be chosen with the author. *Gate:*
  the first action that cannot be used again at once.
- **X235** Threat lost by a condition: an actor's script says when it gives up its threat toward the
  player, as a brawler who yields (X230) or a guard who calms once the player leaves his post, where
  now only death takes it (`PlayerThreat`). Perhaps a `when` on the aspect, read as threat is.
  *Gate:* the first actor that stops fighting while still alive.
- **X236** An empty chest's cursor: `Container` offering its open with another cursor while it holds
  nothing, as a body does (PAN198), through the same `is_empty`. *Gate:* PAN198, and the author
  wanting it for chests.
- **X237** A read-only text input's selection, as an inherited aspect's, is made and copies but is
  not drawn: Bevy draws a focused input's selection in the focused color only while it is editable,
  and feathers' unfocused one is transparent
  ([bevy#27086](https://github.com/bevyengine/bevy/issues/27086)). Panoply keeps no workaround.
  *Gate:* a Bevy bump that includes the fix; then select in an inherited field.
- **X238** `action` in aspects, as quests have it (D198), `derived` being PAN125a's:
  `action toggle { on = !on }` lets another script change a `ToggleSwitch` without writing its
  state. *Gate:* the first script that must change another scripted aspect's state.
- **X239** Quests with parameters, one shape serving several, as "bring N pelts" would, much as a
  `task` serves several goal trees. *Gate:* two quests that share a shape.
- **X240** Remarks in a fight: a line from a foe or a follower about what has just happened in it (a
  heavy blow stepped, a second riposte running, the hero still up at little health), where
  [dialogue.md](dialogue.md)'s exchanges never run in combat. Each is said once, at surprises, first
  times and turning points, and floats over the fight without waiting for a click. When the hero
  tries again after a defeat, the foe remarks on that rather than repeating himself. A line may also
  warn of a blow, beside another signal and never as the only one. *Gate:* the first named opponent.
- **X241** The rest of the player's death (R97), past PAN233's respawn: the first death's cutscene
  (PAN199), and the player down but not dead while followers fight on, to be revived by one who
  survives. While the player is down, beats pass by themselves until the fight is settled. *Gate:*
  PAN172 for the followers, PAN199 for the cutscene; either may go first.
- **X243** The player sleeps: lying in a bed passes the night and restores all health
  ([combat.md](combat.md), Healing). The player comes back from death with little health (R97), so
  each safe point needs somewhere to sleep near it. Open: where else one may sleep (an inn's room
  for a price, a camp), and whether a bed's owner objects. *Gate:* PAN121's clock.
- **X244** A ranged foe's line of fire: his bearing keeps off those of the engaged melee foes
  between him and the hero, one more gap along the ring ([combat.md](combat.md), The circle).
  *Gate:* the first ranged foe.
- **X246** Escalation: a host command for a foe's goals, `self.engage()`, taking a place though none
  is free ([combat.md](combat.md), The circle); giving one up is X260's `StandReady`. Over-booked,
  the circle refills only once the places held fall below its size. When to escalate is the goals'
  call, on damage waking them, as it does (`wake_on_damage`). *Gate:* the first brute.
- **X247** The off hand. With a one-handed weapon, what it holds replaces the weapon's Parry or its
  counter (D214), and costs the hand's other uses: no two-handed weapon, no bow.
  - A shield, round, a targe or a buckler rather than a heater, which would read as medieval:
    firearms, which drove shields off our battlefields, are absent, and the Highland broadsword and
    targe lasted into the 1740s. Its Block must differ from Parry, or the broadsword never needs it:
    by meeting heavy blows, or by opening a shield bash in place of the riposte. The model is
    authored, unused.
  - A dagger, as a main-gauche, whose Bind catches the blade and costs the foe beats.

  *Gate:* PAN236 builds the weapon classes.
- **X248** Sidestep, an advanced skill, which must offer something Dodge does not (D205), enough to
  pay for looking two beats ahead ([combat.md](combat.md), Basic skills). Dodge has the step aside
  that ends back where it began (`SidestepLeft`, `SidestepRight`), so it needs a look of its own.
  PAN111f's first Sidestep moved the hero 1 m around his target, to the side with more room from the
  other foes, and the author judged it slow, and moving him unasked a thing not to do lightly. Also
  for a showier evade: `BackFlip`, "a wonderful evasion clip". The blow's `line` chooses Dodge's
  clip, across or down; a low sweep jumped and a high one ducked would be more lines. *Gate:* PAN236
  gives the bar skills beyond the basic group.
- **X252** What hovering shows in combat, without a pointer: a foe's name, PAN218's tooltips. On a
  gamepad, the bar could have a focused slot, which stands for the hovered one and is used by a
  second button; on a touch screen, a press held on a slot could show its tooltip, and sliding off
  it cancel. *Gate:* PAN129 binds the gamepad, or PAN218 starts.
- **X256** The rest of a blow's sounds. One that takes health sounds by what struck: the weapon's
  `StrikeSound`, else the skill's. One softened has only its answer's clip's (D185), so `Parry`
  clangs even when what it meets is a kreekin's claw, and `Block` is silent. Each sound has one
  take, so every hit with a weapon sounds alike. *Gate:* a second take of any of them is chosen.
- **X257** Keys that target farther than E's reach and Tab's `TARGET_RANGE`, for ranged attacks, and
  which foe they pick first. *Gate:* the hero's first ranged attack.
- **X258** Recipes: ingredients an alchemist makes into potions, when his stock is not enough
  ([combat.md](combat.md), Healing). The herbs grow already (`terrain.biomes.json`), as plants and
  not items: buckberry in meadows; eldenthorn, dreamsage and wracknettle there and in chaparral;
  whitespear there and in desert; fireweed in desert alone. Foes give others: kreekin venom sacs,
  their loot in faery, make anti-venom, dropped seldom enough that poison still matters. To begin
  from the potions fights call for, not from the herbs. Proposed: two ingredients each, a common
  base (whitespear) and the one that matters: buckberry to heal, wracknettle to stop bleeding,
  fireweed for haste, dreamsage for calm. Picking them is X14. *Gate:* PAN235 has landed.
- **X259** A leap backward that ends in a shot, perhaps a fortune card, dealt only with clear ground
  behind the hero. Foes close again, so it buys about the beat Snap Shot does
  ([combat.md](combat.md), The bow), and must earn its place by more than that. *Gate:* PAN241 and
  PAN170e have landed.
- **X260** `StandReady`, a combat goal: in the fight and in his stance, on the outer ring, but by
  choice not joining the circle, which passes him over when it gives out places. So a fight is
  composed by its foes' conditions, later by utility (PAN171), and not by a fixed sequence, and
  adapts when the player upsets the order: a brute stands ready while his allies fight. The circle
  still makes foes who all want in wait their turn. A foe with a place who turns to it frees the
  place. Open: foes who each wait for the others, so a condition should count only allies not
  standing ready, and the circle perhaps takes the nearest if nobody else will come; and what times
  a rest between foes, which is the fight's pacing and no one foe's. *Gate:* the first fight more
  complex than a few like foes, as one with a brute, or PAN171 starts.
- **X264** Cries for the other species, in their exemplars' `CombatCries` (D224), several takes for
  each occasion so that three henchmen do not die alike; `screech1`, 2 s, may suit a kreekin. And
  the thud of a fall, which can be the clip's (D185). *Gate:* the sounds are chosen.
- **X267** An icon by the health bar of a foe winding up a special action, a spell or an area
  attack, but not a plain blow ([combat.md](combat.md), Wind-ups). A skill has an icon already; what
  is new is which skills count as special. *Gate:* the first foe with an action that is not a blow.
- **X270** Food: eating from an item's row in the inventory, which uses it up. What it does is not
  settled; healing slowly is one candidate ([combat.md](combat.md), Healing), and sleep restores
  health whatever is chosen (X243). *Gate:* the author settles what eating does.
- **X271** Beasts, undead and dungeon critters in combat: feral dogs and wolves, nighthounds, bears,
  war wasps, red jackets, skeletons, wraiths, rusalkas, rats, spiders, snakes and slimes, each with
  the moves and trait [species.md](species.md) gives it, a chunk for each. Only the dogs, wolves,
  nighthounds and snake have a move yet, one bite with placeholder numbers. Skeletons and slimes
  need damage types too (X149), wraiths and rusalkas their model (I186), and the critters models of
  their own, the slime's from PAN270. *Gate:* PAN269 has tried the rhythms.
- **X273** The `quests` namespace beyond dialogue and modules: in exemplars' formulas and in other
  quests (D198, D217). *Gate:* the first of either that must read a quest.
- **X274** The editor lists the quests whose roles name the selected actor, as PAN79 lists the
  relays that name an instance (D216). *Gate:* inspecting the playground's guardsman, whom "A Free
  Lunch" gives lines, misleads.
- **X275** An `inherit` flag on `Dialogues`, by which an instance adds sets to its exemplar's rather
  than replacing them (D86, D216). *Gate:* the first instance that must add to its exemplar's sets.
- **X276** Crafting, on a screen a workstation opens, as a chest opens its own
  ([character-menu.md](character-menu.md), Not tabs). *Gate:* the author settles what crafting is.
- **X277** The bandits' quest, not yet named. The notice on the board in Tambry's inn
  (`documents/tambry.bandits.doc.md`) offers the Alcaldesa's bounty for the bandits who attack
  travelers on the road to Corath. Their camp, southwest of the way to Heron Creek Armory, is large:
  all of them at once are too many for a starting player, who must take it apart a few at a time. So
  how the camp is laid out decides the fight, with how near a bandit notices the player and how near
  his allies must be to join him (D210, `ALLY_RANGE`). The camp, half built, is at (827, 895), its
  palisade about 13 m by 26, so at 12 m that range spans it: a shorter one for them, or bandits
  posted outside. If only the leader must die, the others are replaced while he lives, slowly and
  out of view; some weeks after, the lair has a new tenant. Both count days since the new game. The
  `Bandit` exemplars have no `Ally` and cannot fight yet. *Gate:* PAN249 has landed, by which a
  bandit gives up the chase.
- **X278** "Plough Share", the Dreeses' quest, one of Tambry's farms': a plough stolen from their
  barn. A clue near the farm leads to a furrow, where the thieves tired of carrying it and dragged
  it, and the furrow to their hideout, apart from the bandits' camp (X277). The furrow is a terrain
  effect, a new catalog entry told apart from trails, and is there for good (X109). Plough and
  thieves are there from the start, so a player who comes on them first moves the quest straight to
  its found stage by talking to them; no step needs the one before. The player reports where the
  plough is, or has the thieves drag it back: by talk at first, and by a brawl once X230 is built,
  until when they cannot be attacked. At the end the thieves leave (X123), and the plough moves to
  the farm (X109). *Gate:* PAN6 has landed, with presence by quest.
- **X279** Quests that notice a defeat, a death or a yield (X230), whoever in the player's party
  dealt it: of one actor, by label, or of a few of a kind, by exemplar, those that extend it
  included. The defeat is an event that moves the quest to another stage, and the stage is the only
  record. So that one beaten before the quest began counts, it can move an unstarted quest too,
  which no `next` does now. A few are a stage for each defeat, with no counter, since a quest has no
  state but its stage ([instances.md](instances.md), Quest state). *Gate:* the first quest won by a
  defeat that no item on the body can show.
- **X280** Stuck rescue, the backstop for traps the canopy (D39) does not cover (trees against
  walls, canopy bowls too steep to climb, clearings enclosed beyond its margin): an actor that is
  not grounded, or makes no progress against its intent, for some seconds moves to the nearest free
  spot. One that spawns inside solid scenery is rescued the same way at once: in an authored place
  that a phased layer (X109) or a mod covered, or a doorway whose door loads shut
  ([save-games.md](save-games.md)). Each rescue goes in PAN34's log with what trapped the actor, so
  the content can be fixed. *Gate:* an actor is seen stuck, or something can load over one: saves,
  phased scenery or mods.
- **X281** Water shaded by its depth, then refraction. The shader reads the depth prepass, which
  SSAO already pays for (`prepass_depth`), for how much water lies in front of what is behind it,
  and light falls off with that, replacing `WaterSurface`'s opacity and the ground's sea-level tint;
  foam gathers around anything standing in the water. Portal views and contour thumbnails have no
  prepass and keep the mesh's depth. Refraction, the ground wobbling with the ripples and blurring
  with depth, needs Bevy's transmissive pass (`reads_view_transmission_texture`) and a copy of the
  screen, so it is measured on `Aerdra` first. Put off because the water is murky: the bottom barely
  shows, and the only actors wholly under it are drowning, and not for long. *Gate:* the author
  wants clearer water, or water away from sea level.
- **X282** The followers' target rings, one for each, showing whom they attack
  ([portraits.md](portraits.md), Target ring). *Gate:* PAN276 has landed, and followers choose
  targets.
- **X283** A check in `plans/combat.py` that foes sidestep (D221). They seldom do in a fight now, so
  the one it had (`check_sidestep`, in git) set a henchman down off his stand, and failed twice
  running, by reading for how it did that: it moved one only when he drew an Overhead, and 40° round
  from where he stood, which may not have been his stand. *Gate:* PAN171 has landed, whose tactics
  should have foes sidestep often enough to check in an ordinary fight.
- **X284** Fitting a leaping attack to its gap. The clip carries the body a fixed distance (PAN160),
  while a foe stands about 1.25 m from the player's body and may strike from 1.5 m, or from nearer
  if the player steps in. The engine would shift the drawn model by the difference as the blow
  connects, the actor's position staying at its stand. *Gate:* a leaping attack visibly misses, or
  goes through its target.
- **X289** Clips of the nighthound's own, whose way of moving should look unnatural, where today it
  plays the dogs'. They go in `canine.blend` beside the dogs', on the same rig, named in its
  `ClipNames`: a slinking walk and run, bending from side to side at the waist (`spine.rear`); a
  combat stance with the head held low on its long neck, raised as it attacks; and a leap backward.
  Made by script, as the leaping bites were (`beast_clips.py`). *Gate:* the nighthound's moves are
  being built (X271).
- **X290** The serpent's chain of bones, further. Its body bends as it turns, following the path its
  head took, where PAN284's clips turn it like a rod; done in the engine, over the clip, on the
  springs' handling of chains (PAN283). A worm, a swelling that runs along the body from the bones'
  scale, tried first on the snake's model by script (`serpent_clips.py`). Tentacles, and other
  bodies. *Gate:* the snake's turns look stiff in play, or one of the others is wanted.
- **X291** A long body and walls. An actor collides by one capsule about its center, so a snake,
  whose nose is 1.3 m ahead of hers as she crawls, pokes her head through a wall she faces. A second
  shape at the head would stop her as she moves, and as she turns, which no actor's collision does
  today; her routes would have to keep clear by as much. Her tail may go on passing through what she
  turns beside. *Gate:* a snake is to be placed indoors or among walls.
- **X295** Whether to keep the virtues' deeds ([virtues.md](virtues.md), Deeds). They work only if
  the content has enough virtue choices to make a pattern, which authoring it will tell. Until then
  such choices are placeholders, dialogue options marked by their virtue's `icon:` and nothing more,
  so that a search counts them; each follower's recruitment has at least one, PAN303b's the first.
  If deeds stay: counting and saving them, telling the player one was earned, and a mark for
  skill-gated options (X200) apart from theirs. *Gate:* the followers' recruitments are written, or
  the first skill earned by deeds.
- **X297** Choosing who stays behind. With the party full (R87), `invite` and `join` (D233) open a
  dialog of its own in place of the invitation: the two followers and the one who would join, one of
  whom is left out, or none if the player cancels. A follower dropped there, with no conversation to
  say it in, says a parting line as a remark. *Gate:* a third follower can be recruited.
