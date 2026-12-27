# Roadmap

Work not done, as chunks. What has landed is in [changelog.md](changelog.md), why things are as they
are in [decisions.md](decisions.md), work put off until an event in [deferred.md](deferred.md), work
for a more complete game in [later.md](later.md), and findings not yet routed in
[issues.md](issues.md).

A chunk's id, `PAN<n>`, is permanent: taken from the counter below and never reused, and named in
its commit subjects. Code waiting for a chunk is marked `TODO(PAN<n>)`, or `TODO(X<n>)` for a
deferral. Uncompiled code kept as reference until a chunk replaces it is marked `REFERENCE(PAN<n>)`.
When a chunk lands, its entry here is deleted and a line added to the changelog. A chunk broken up
keeps its id, its parts lettered (PAN38a, PAN38b) under a lead paragraph, so citations of the id
still cover the series.

**Next: PAN274.**

Chunks are grouped by thread, a day's area of concern. Within a thread they are in order, foundation
first, but the order is preference: what a chunk cannot start without is its `*Needs:*`, after its
title, naming each open chunk, deferral or issue it waits for directly (what those wait for is
theirs to name). `xref.py` checks that each is still open. Work waiting on something outside the
roadmap, such as an upstream fix, is a deferral with that gate, not a chunk; a chunk that turns out
to wait on one keeps its id and names a new deferral in its `*Needs:*`.

## Terrain

PAN38, Terrain mode's panel, in lettered parts: its layout, then its tools. PAN142 and PAN40 fill
the rest of it. Ported from the Quill editor (`src/editor`, `ui/mode_terrain.rs`,
`ui/tool_terrain_edit.rs`) and faery's `PlotEditPanel.tsx` (`terrain.png`). Each edit marks its
asset unsaved and goes on the undo stack.

- **PAN38d Terrain sculpting.** Raise, lower and flatten, each by brush or by rectangle, through the
  terrain cursor (`terrain_cursor.rs`). They edit the contour, through `ContourEdits`
  (`contour_edit.rs`), so every parcel that uses it changes, and its neighbors, whose ground blends
  with it.
- **PAN142 Contour catalog.** *Needs:* PAN38d. Create, delete, group and order contours in the
  contour list (`contour_chooser.rs`; faery's + − ▲ ▼, `terrain.png`), saved to
  `terrain.groups.json` and the contours table.
- **PAN40 Water and biome.** In terrain mode, buttons that toggle whether the selected plot is water
  or terrain, and a selector for the current parcel's biome (faery's `PlotEditPanel.tsx`,
  `terrain.png`).
- **PAN80 Biome blend tuning.** Biome blend properties as data: move `BiomeSurfaceAttrs` out of the
  constants in `ground_material.rs` into `terrain.biomes.json`, held in a reflected resource and
  tuned by eye in the entity inspector (PAN190), so no editor UI. The file lists biomes, several
  sharing a surface (the meadows), and the properties are per surface, so where they sit in it is to
  be decided. `blend_var` sets how much of a parcel the transition spans and the gap between
  `blend_t0` and `blend_t1` the sharpness of a clump's border; separate fields for the two would be
  easier to tune.

## Water

- **PAN212 Water depth.** The water shader reads the depth prepass, which SSAO already pays for
  (`prepass_depth`), for how much water lies between the surface and what is behind it. Light falls
  off with that distance, replacing `WaterSurface`'s opacity and the ground's sea-level tint, so
  submerged scenery and actors fade too and the shading no longer needs water at sea level (the mesh
  still does: `WATER_HEIGHT`). Foam follows it as well, around anything standing in the water.
  Portal views and contour thumbnails have no prepass and keep the mesh's depth.
- **PAN213 Refraction.** *Needs:* PAN212. The ground seen through water wobbles with the ripples and
  blurs with depth, and red fades with depth before blue, which blending cannot do: the water moves
  to Bevy's transmissive pass (`reads_view_transmission_texture`), at the cost of one copy of the
  screen while water is in view. Measured on `Aerdra` first, and dropped if it costs too much.

PAN85, Water currents, for rivers, in lettered parts; partly built. Flow cannot move vertices, which
would stretch or compress where a current meets still water. Instead the fragment shader mixes noise
layers, each travelling in its own direction (`FRAGMENT_WAVES` in `water.wesl`: three bands of
sizes, each with four directions a quarter turn apart), and the current vector varies each layer's
strength: still water weights all directions equally (standing chop), and a current boosts the
layers that agree with it. The ripples are the only carrier of flow, so water shading changes must
keep them readable as moving bumps.

- **PAN85b Current shading.** How a current looks, tuned by eye in motion on Holm's river, which has
  straights, bends and still edges. Each band has four directions, so a current between two of them
  may read as crossing patterns; more would cover angles better, at more texture samples (now 12);
  how many is settled here, with how much chop is left in a full current (`CHOP_IN_CURRENT`).

## Scenery

A chunk that adds a mode or a tool starts from faery's design for it ([faery.md](faery.md), Editor,
its tool survey and screenshots), each chunk naming its faery source; then from what Blender does,
scoped down. Scenery mode's overlays (faery's grid, floor cutaway, colliders, marks and portals) are
`panoply_overlays` shapes in `mode_overlays.rs`. `src/editor`, written for the Quill editor, is
reference (`REFERENCE(PAN95b)`): each chunk that replaces a part of it deletes that part.

- **PAN95b Floor vertices**, on PAN95a's floor tool. The floor tool's one mode that is not a boolean
  operation, faery's `EditFloorTool`: a floor's vertices dragged.
- **PAN162 Marble palace doors.** `MarbleWallDoor`, `MarbleWallUpperDoor` and
  `MarbleWallDoubleDoors` get a door collider per leaf, following its node, `ManualDoor`, and
  `SceneryAnimations` from `marble-palace.glb`'s `DoorCmpAction`, `DoorCmpUpperAction` and
  `DoorCmpDoubleLeftAction`/`...RightAction` (0.833 s each), as the cottage door has them. faery may
  never have made them work, so the leaves' sizes, hinges and node names come from the model.
  Checked by eye, then in `plans/actors.py` if the palace is in reach of its checks.

## Review

The engine's design, seen whole, and what follows from it.

- **PAN109 Engine review.** A de novo review of the engine and its editor, about 107,000 lines of
  Rust, for what would make them simpler, easier to understand and easier to maintain. Its output is
  a refactoring plan for the author to approve; it changes no code. Claude subagents read the source
  itself, each phase fed by the last:
  1. **Units.** One fresh agent for each unit below, which reads all of it. It returns a brief
     (responsibilities, data flow, public surface, dependencies, systems and their schedules) and
     its findings: duplication, structure that is faery's or not ECS (D23), dead code, needless
     indirection, disagreement with a decision the code cites. No findings is a good answer.
  2. **Themes.** One agent for each, over all the briefs and then the source, for what no unit shows
     alone: helpers written more than once; layering and crate boundaries; which code owns which
     fact, with identity and lifetime; systems' order across crates; code that Bevy now replaces.
  3. **Refutation.** Another agent reads each finding at the source, with its callers and the
     decisions it touches, and argues for leaving the code alone. What it refutes is dropped.
  4. **Plan.** The lead merges what survives into `docs/engine-review.md`: at most 15 refactors,
     ranked by what they save against their risk, each a diff the author can review in one sitting,
     moves apart from changes in logic. An editor refactor ranks below an engine one unless it eases
     a chunk in this file. Lesser findings are a line each after them.

  A finding names its files and lines, what is deleted or merged, the lines it saves, its risk, the
  test or plan that would catch a break, and any decision it reverses. Style is out of scope, and a
  new abstraction must remove more than it adds. The author approves each refactor or not: the
  approved become chunks here, lesser findings worth keeping go to [issues.md](issues.md), and
  `engine-review.md` is deleted once every finding is routed.

  The units, 5,000 to 8,000 lines each. The nav unit goes first, alone through phases 1 and 3, and
  the prompts are corrected from it before the rest run. `src/editor` is left out, being reference
  code for PAN95b.
  - `panoply_saga`, the front: `syntax`, `sema`.
  - `panoply_saga`, the rest: `codegen`, `vm`, `host`, the crate's root, its tests.
  - `panoply_exemplar`, `panoply_items`.
  - `panoply_precinct`, `panoply_portals`, `panoply_particles`, `panoply_overlays`, `panoply_core`.
  - `panoply_terrain`, `panoply_render`, the game's own `src/`.
  - `panoply_scenery`.
  - `panoply_nav`.
  - `panoply_goals`.
  - `panoply_dialogue`, `panoply_game_ui`.
  - `panoply_actors`, combat: `combat_*`, skills, targets, threat, health, hit reactions.
  - `panoply_actors`, bodies: the other `actor_*`, clip sounds, the crate's root.
  - `panoply_actors`, UI: action bar, portraits, nameplates, meters, menus, `world_pick`.
  - `panoply_editor`, properties: `properties`, `scenery_properties`, exemplar edits, text entry.
  - `panoply_editor`, tools: `*_tool`, gizmo, placement, selection, paths.
  - `panoply_editor`, panels: panels, lists, choosers, dialogs, precinct edits, unsaved work.
  - `panoply_editor`, the rest: shell, modes, terrain and contours, overlays, undo, diagnostics.

## Aspects

What an aspect is, and how an instance overrides its exemplar's, for behavior and for the scripted
aspects that mechanisms, containers and signs are built on.

PAN104, Scripted aspects, in lettered parts: an aspect declared in a SAGA script, as faery's
scripted aspects were, with fields and hooks. Precedents for its field kinds: Unreal's
`EditDefaultsOnly` and `EditInstanceOnly`, Verse's `@editable`, Svelte's `$props`, `$state` and
`$derived`, Verilog's `parameter`, `reg` and `assign`.

- **PAN104d Hooks.** An aspect's hooks are not methods but a fixed set of reactive callbacks the
  engine knows, written `on <name>(...)` and checked by name against a table the host registers, as
  an interaction's fields are (D120), so a misspelled hook is an error. The parser has `on` already,
  and compiles its body as a member (`MemberFn`), for a quest's `on enter`. The first fires when a
  deadline the aspect set passes ([saga.md](saga.md), When reactions run), for a door's auto-close
  or a button's release, where faery's `init` subscribed to every frame; `attach` is X189.
  - The reaction pass gains its queue: hooks are the first effects run inside a pass, so later
    passes run the cells their writes queue, memos before formulas, until it is empty, with
    `run_reactions`'s divergence limit ([saga.md](saga.md), When reactions run).
  - Proved by a hook writing state that a formula reads, and by `MossyBrickButton` as faery's
    `pushButton`: Use presses it, a deadline releases it after 0.7 s, and its
    `MossyStoneToggleAction` animation plays with faery's release sound, delayed 0.5 s. The toggle
    switch is not offered while it animates, as faery's `toggleButton` timed it. Wiring across
    entities is PAN79's.
  - And by a door that shuts itself: `SelfClosingDoor` in `door.saga`, beside `ManualDoor` and
    requiring `Door` as it does, whose Open sets a deadline a few seconds on, which closes it.

## Game UI

The game's dialogs, on the art in `assets/modals/` and `assets/widgets/` (SVG sources, where there
are any, in `artwork/`). A dialog's look is data, not engine code: each style is a `bsn!` scene
named by a string that content gives (a container type's `chest`, a book's frame `codex`), holding
its background, its slicing and where its parts sit, so another style is another scene and the
engine never names an image. faery hard-coded its styles in the UI (`frameStyles` in
`BookReader.tsx`). The scenes become BSN asset files with X145. Only the system menu's frame
(`column-dialog-middle.png`, between flourishes above and below, which the load and save dialogs
share) and the button border are sliced; the other dialogs are a fixed size. faery's coordinates for
placing parts were measured on its art: the containers' were SVGs (now `artwork/modals/`), so they
are measured again on the PNGs; the books' were PNGs of the same size as these, so theirs likely
carry over.

Play's own UI is a stack at the bottom of the screen, below the action, each part in a slot of its
own, kept whether or not it is showing, so a part never moves while it is open and the player learns
where each is: from the bottom, the interaction prompt, the remark line, and the combat action bar.
Out of combat the bar is hidden, its slot keeping its height. A remark's card is centered and wide.
A conversation takes the remark's and the bar's slots, its actor's card narrower, left of the
options.

- **PAN127b Dialog button.** faery's dialog button (`DialogControls.css.ts` in
  `../faery/packages/game-ui`) in dullgreen, its layers as parts
  ([widget-styles.md](widget-styles.md), Layers): the fill, `button-border.png` nine-sliced
  (exported again at 192 dpi; today's is 13 by 12), the author's two glows, and a focus ring. Its
  hover, visible-focus and disabled looks are a sheet in Rust, building widget-styles.md's first
  slice: states (the built-ins, and declared ones), conditions, parts, the deduplicated table,
  applying on a change of state, components a state requires, `StylePreview`, diagnostics as values,
  and the dead-rule check. Transitions, sheet files and the other widgets are PAN180's. Proved on
  PAN126's menu.
- **PAN180 Widget style sheets.** *Needs:* PAN127b. The rest of [widget-styles.md](widget-styles.md)
  past PAN127b's slice: transitions, and style sheets for the game UI's other widgets.
- **PAN272 Character menu's two panes.** The frame every tab shares, as
  [character-menu.md](character-menu.md) has it, still a wireframe: the tabs, the list, and the
  detail of the selected row. The inventory moves into it (`character_menu.rs`), its description and
  its rows' buttons going to the detail, and a click selecting where hovering now does. The list and
  detail take what a tab gives them, so PAN120n and PAN263 add only their contents. Proved in
  `plans/actors.py`'s inventory step: a note selected shows its description, and Read opens it from
  the detail.
- **PAN218 Tooltips.** faery's tooltip (`Tooltip.tsx` in
  `../faery/packages/game-ui/src/components`), its art nouveau frame, opened on hovering a bar slot,
  a status or a health gauge, each giving its own content. Proved on a bar slot in
  `plans/actors.py`.
- **PAN167 Map generator.** A tool that draws a realm's map image offline from its precincts, as
  faery's `genmap-cli` drew `holm-overland.map.png` from faery's map data, which Panoply no longer
  has; the image's colours are then remapped for an antique look. Its language is proposed in the
  chunk. Checked by eye against faery's image of `holm-overland`.
- **PAN165 Map dialog.** *Needs:* PAN167, PAN246. The map, opened from play with M and closed by M
  or Escape, as faery's `MapDialog.tsx`: the realm's image (PAN167) scrolled to the player, a marker
  for the player, and each nav point visited (R97) with an `icon` drawn at its place (faery's
  village, town, keep, cave, ruin and camp, in `game-ui/src/icons/map-icons/`). Each realm names its
  map, so realms can differ; `holm-underground` names `holm-overland`'s, as faery's did, and a realm
  naming none has no map. Travel from the map is X56.
- **PAN132 Application icon.** The game's icon in the Dock and the taskbar, from faery's
  `artwork/icons/menus/magic.svg` (copied to `artwork/icons/`; 48 px, its glow a Gaussian blur, so
  rendered by `rsvg-convert`, which `lucide_icons.sh` already needs), with nothing installed. Bevy
  has no setting for it, so each platform's way goes through `WinitWindows`: on macOS, AppKit's
  `setApplicationIconImage` at startup (winit's `set_window_icon` does nothing there); on Linux
  under X11, `set_window_icon`, and under Wayland, where an app cannot set its icon, a `.desktop`
  file and icon under `~/.local/share/` matching the window's app id, written by a script; on
  Windows, the icon compiled into the `.exe` and winit's `set_taskbar_icon`. Checked by eye on the
  Mac and on Aerdra.

## Controls

- **PAN129 Controller support.** Play from a gamepad, beside the keyboard, tested on the author's
  Bluetooth-paired pad on Aerdra (Linux, through Bevy's gilrs backend). Pad bindings join the
  keyboard's in each context, by an Xbox pad's names:
  - The left stick walks and turns, the right stick turns too, and L3, held, is Fast. Walking has a
    threshold of its own beyond the radial dead zone, since `drive_player` reads only its sign, and
    a push to the side a little off level would start a trot.
  - A, X and Y are the bar's slots 1 to 3; with RT held, 4 to 6. LT is kept for fortune, 7 to 9, and
    LT+B for Fate (D219). Settled in the chunk: whether B is Dodge in combat. A chord must not also
    fire the plain button, which `PlayerControl` reads in another context.
  - A is bound to interact alone, or to bevy_action_map's accept role if its chunk 191 has landed,
    so a Nintendo pad interacts on its A. Interacting already attacks a foe in reach; with the
    target out of reach and nothing else in front, it uses slot 1 instead, which walks to him.
  - LB and RB choose the previous and next target. D-pad up peeks at the bar, and down changes
    weapon, once PAN244 has a way to. Left and right are kept for X252.
  - B does as Escape does, closing a dialog or letting go of the target. Start opens the system menu
    and View the inventory, where LB and RB step through the character menu's tabs. A dialog the pad
    opens shows focus at once, not at the first d-pad press (D170).

  The free camera (`ViewpointControl`) and the editor stay keyboard-only. The interaction prompt
  (`update_interaction_key` in `actor_probe.rs`) asks with `PromptScope::ANY` and shows the first
  binding, so it always says E: here it, and the bar's slots, show the control of the device family
  used last, in the pad's own words ("A", "Cross"), switching as the player does. Whether the paired
  pad reports a brand the crate recognizes over Bluetooth is checked and, if not, noted. Proved in
  `plans/actors.py` with the driver's virtual gamepad: the stick walks the player, the prompt
  changes to the pad's label once the pad is used, the pad's button opens the chest, and RT+A uses
  slot 4 without interacting.

## Interaction

- **PAN125a Derived fields.** A scripted aspect's `derived` field, as a quest's facts are
  ([saga.md](saga.md), Quests): `derived staggering: bool = hurt > 0.6`, named bare inside its
  aspect and read through its accessor, never stored or saved. PAN125b's `Idle`, PAN79's gates and
  PAN106b's `open` are its customers. Quests brought the syntax, the compiling of one to a function
  of its owner, and the rule that it uses only those declared above it. What is left:
  - An aspect may declare one; today only a quest may.
  - It gives its type, where a quest's fact is always a `bool`: `Idle`'s clip is a string.
  - An accessor reads it from outside its module (`self.wounds.staggering`), in an asset's formula
    too. The VM finds the function by name in the aspect as attached, as it does a quest's (D217),
    so a formula outlives an edit of the aspect.
  - It is a plain call, with no cell of its own: its reads are its caller's, which reruns as any of
    them changes. A cell, which would wake callers only as its value changes, waits until the reruns
    show as a cost.
  - One that calls a memo is a compile error. A memo is the calling cell's, kept by its place in the
    code, so two reads of one `derived`, as on two entities, would share it (X273).
  - Checked by `cargo test`: a formula reading one through its accessor reruns as what it reads
    changes, and as the aspect is edited.
- **PAN125b Presence and idle.** *Needs:* PAN125a. D123's two native aspects, each embedding a
  formula, and their first source of logic longer than a line: `Presence { when }`, read by the
  native present component (D105) in place of the conditions D106 combined, and `Idle { clip }`,
  naming a clip from `ClipNames` that standing plays in place of D48's chain, which stays the
  fallback. The combat stance, native until then (`combat_stance.rs`), becomes one. Proved with an
  actor whose `Idle` switches clips on a scripted aspect's `derived` field, and one whose `Presence`
  follows a global, since only dialogue can read a quest yet (X273); the latch is PAN6's. Checked in
  `plans/actors.py`.
- **PAN79a Pressure plate.** *Needs:* PAN116. The first mechanism's sensor, from faery's
  `pressurePlate` (`game/src/aspects/mechanisms.ts`): a native sensor on the `PressurePlate`'s
  sensor collider, whose config names the collision layers it senses (actors only, as faery's
  `canSense` sensed), and from whose contacts physics writes `SensorState { active }`. Physics
  reports and scripts read: nothing calls a script from the physics step, so faery's per-pair
  `canSense` has no counterpart. The plate sounds as it is pressed. Proved by the player stepping on
  and off it. Where it is placed is decided in the chunk.
- **PAN79b Spears.** *Needs:* PAN79a. The first signal binding, from faery's `spearTrap2`
  (`game/src/behaviors/playground.ts`). The puzzle: the spears are down only while something stands
  on PAN79a's plate, so the player must get a follower or a weight onto it to pass.
  - The first signal binding (D122): `SpearTrapControlled` requires a `SignalInput`, bound on the
    instance to the plate's `SensorState.active`, marked `@Signal`, and its `SceneryAnimations` open
    the spears while the input reads true; how a formula reads a binding is decided here, as is
    `#[signal]` for scripted outputs. Which way the `SpearsAction` clip plays is read in the chunk.
    Its collider already follows the animated node, as a door's leaf does.
  - `SignalInput`'s source is the first field without a default that an instance must supply, the
    error case of `#[require]` (D121) met in a game.
  - The first collider that rises under an actor: as the spears start up, actors whose footprint
    overlaps the trap are woken and pushed sideways out of it (`ActorMotion::push`, as `bump_actors`
    shoves), before the collider rises, so that none is lifted onto the wall.
  - Picking the binding comes with it: the plate in the world, then its aspect and output, each
    chosen for the author where only one is offered; the popup chooser stays PAN79's.
  - Proved by the player standing on the plate, since there are no followers yet (X131) and nothing
    to use as a weight (X140). No relay, and no damage until actors have health (PAN111).
- **PAN79 Mechanisms.** *Needs:* PAN79b, PAN104d. The stock elements puzzles are built from, and how
  they are wired together, on SAGA's cells and reactions (PAN105) and scripted aspects. faery had
  doors, push and toggle buttons, pressure plates, remotely controlled openables, automatic doors,
  spear traps and fireball traps (whose fixed period, PAN87, becomes scripted: when a trap fires),
  wired by reactive formulas so that elaborate puzzles combine simple parts ([faery.md](faery.md),
  How far faery got; the aspects the converter dropped are under Migration scripts). The first
  sensor collider is the `PressurePlate` wall tile's (`wall-tiles.exem.json`). Which collision
  layers a sensor senses is native config, since physics reads it; a finer filter is a formula over
  the sensor's occupants (a heavy enough object on a plate), once a puzzle needs one (X140). Beside
  them: triggers (a circle or rectangle the player enters), encounter zones, waymarks for scripted
  NPC events, and patrol paths (encounters are PAN234b), fixtures that goals name
  ([behavior.md](behavior.md), Format). One element signals another through cells, a formula over
  the other's state, wherever a formula can say it, and through an event only where none can:
  engines built on events, such as the Creation Kit, tangle when several signals must be correlated.
  Which parts are native aspects and which are SAGA is to decide. A door that only a mechanism opens
  is a `Door` with no scripted aspect, so nothing offers Open, and the mechanism's effect opens it
  by writing its `door.open`. Elements are wired by D122's signal bindings, each held by the sink
  and filled two ways, never by typing: by picking in the world, or from a popup listing instances
  to browse, with a filter, as PAN35's chooser does. The popup lists the labelled instances in the
  index, across the game, and the loaded precincts' unlabelled keyed instances by exemplar and
  place. A bound instance gets a key (D87). The editor draws a selected sink's wires, and a selected
  source's from the reverse index (D122), and lists the bindings that name a selected instance;
  copying a trap with its source binds the copy to the copied source. Hovering or focusing a
  binding's row highlights its wire: the row, a binding's own kind as `ExemplarRef`'s is, names its
  source, and its picking observers and `InputFocus` set the wire that is drawn highlighted. Logic
  over several signals is a gate, a placed instance with a native visualization aspect giving its
  gizmo in the editor (icon, shape, color) and a scripted logic aspect whose inputs are bindings and
  whose output is a signal. faery's `triggerGroup`, plates carpeting an area acting as one, is
  `SignalInputs` set to any; each plate still depresses under whatever is on it. Precedents:
  Planet's Edge's logic tiles beyond the map's edge, Source's `logic_relay`, and Unreal's placed
  Blueprint actors with picked references. A precinct is named by its realm and coordinates, and is
  like a module: its walls and fixtures that others can refer to are its exports, by key
  ([instances.md](instances.md), Ids). A reference into a precinct that is not loaded suspends the
  formula reading it ([saga.md](saga.md), Values). faery's notes, of unknown currency, and likely to
  differ from what Panoply builds: in `design/Scripting.md`, a reference syntax, an `Instance`
  observable that is null while its target is not loaded, a `StructureRefNode` watching structures
  load and unload, and global variables or lazily loaded scope objects for long-range wiring; global
  references by realm and coordinates in `design/scripting/predicates.md`; animated instances
  (moving parts) kept apart from static instancing in `engine/src/models/InstancedModels.ts`. The
  first gate is PAN79b's trap's second part, which faery never built: once past the spears, the
  player throws a switch that locks them down, so the follower on the plate can rejoin the party;
  the trap is then open while the plate is pressed or the switch is on, logic across three entities.
  Then PAN6's door opened by a button ([goals.md](goals.md), step 4).
- **PAN181 Town doors.** *Needs:* PAN104d. `TownDoor`, a third scripted door beside `ManualDoor` and
  PAN104d's `SelfClosingDoor`, requiring `Door`: it shuts itself once the player has been farther
  than some distance for some seconds (`proximity` and a deadline), as though someone closed it, so
  a town the player explores does not fill with doors left open. Out of sight would read better than
  far away, but needs a visibility test from the camera. NPCs closing doors behind them (PAN16j)
  cover only the doors their routes pass.

## Editor

A chunk that adds a mode, a tool or a field widget starts from faery's design for it
([faery.md](faery.md), Editor), as the Scenery thread's do; a field's widget is chosen by its type
(D45), and a debug view of faery's joins the Show menu with the feature it shows.

PAN28, Property editor, in lettered parts. A fork of arbor_day's `properties.rs` into
`panoply_editor`, so each develops for its own needs (sharing later is X48); its attributes replaced
by `bevy::annotations` where they overlap, as arbor_day's X25 plans for its own. faery's editor is
in [faery.md](faery.md), Editor, its screenshots included; bevy_reactor_3's `Inspectable`
(`crates/bevy_reactor_prop_inspect/src/inspectable.rs`) is a model for roots and field handles.
Widgets ask for edits rather than writing values (D72); each part adds its operations to the closed
set an edit is one of (`EditKind`).

- **PAN147 Curve editor.** arbor_day's scalar curves and their widget (`src/curve/`, about 4,300
  lines) forked into Panoply as its property editor was (PAN28; sharing is X48): `ScalarCurve` and
  its model in an engine crate, since effects store it, the widget in `panoply_editor`, shown for a
  field of that type. A particle effect's size and alpha become `ScalarCurve`s, replacing their
  `CurveKey` lists, and `particles.particles.json` is converted. Smooth segments cost the CPU path a
  curve evaluation per particle; the GPU path bakes them anyway ([particles.md](particles.md)).
- **PAN148 Color gradient editor.** A field holding a color over a parameter, a particle effect's
  color over age (`Vec<CurveKey<HexColor>>` today), edited as a strip drawn with the gradient (Bevy
  UI's `LinearGradient`): a stop per key, dragged along it, added by a click, removed by its ×, and
  the selected stop's color in feathers' color input. Its own type (`ColorGradient`), so the
  property editor picks the widget by type (D45). Neither faery nor arbor_day has one.
- **PAN28q Nav points.** A root for the realm panel's selected nav point (faery's `NavPointEditor`),
  saved as the realm's `NavPointsAsset` is now.
- **PAN28o Make Exemplar.** On a selected instance: a new exemplar (`ExemplarCatalog::add`, as New…
  makes one) whose `extends` is the instance's exemplar and whose aspects are its overrides, after
  which the instance names the new exemplar and its overrides are cleared, as one undoable edit
  (Unreal's Blueprint from selection, Unity's prefab variant). Until then,
  `precinct.py show --label` prints an instance's overrides as catalog JSON.
- **PAN28p Catalogs mode's New and Clone.** Catalogs mode's New… and Clone… (`TODO(PAN28p)` in
  `catalogs_panel.rs`, and the floor and terrain effect tools' in `scenery_panel.rs`) add catalog
  entries and item exemplars as the scenery panel adds exemplars (`exemplar_edit.rs`):
  `EntryCatalog` needs the same `add`, `remove` and save insert.
- **PAN152b Editor fixes.** The rest of the small fixes found in use, PAN152a having taken the
  easiest, each proved by `cargo test` or the editor plan of its area.
  - Removing an aspect checks again the formulas of its exemplar and those extending it:
    `missing_aspects` runs only as a chain loads (`script_components.rs`), so a formula reading the
    removed aspect's component errors only once the catalog reloads.
  - A map's + focuses the new entry's empty key, scrolling it into view. Today the entry lands below
    the panel's scroll, and + does nothing while an empty key is there.
  - A `Skin`'s model picker leaves out scenes whose node carries the `feature` extra (PAN28k), so it
    lists bodies only: D77's reversal without the scene extras it planned.
  - An actor placed over ground with no colliders falls back to the tier's plane
    (`PlacementGesture::update`), and `start_actor_physics` waits for a ray down to meet something,
    so it gets no collider and cannot be picked. Refuse the placement, or start its physics anyway.
  - Furniture in `holm-underground` cannot be picked where the same exemplars are above ground;
    those that fail stand below y = 0, so the pick may stop at a ground plane. Investigated first.
  - Alt held during a wall tool drag erases the rectangle, whatever is chosen, where erasing now
    takes choosing `(erase)` and then the wall again. Some Linux window managers take Alt-drag.
  - Markers' overlays get a Show toggle, so the ground under one can be judged in its true color.
  - A contour with neither terrain nor water shows a black diamond in the contour list, where its
    thumbnail is now blank.
  - `plans/smoke.py`'s floor test raises a floor under actors, who stay embedded, since Rapier's
    controller depenetrates only when asked for no movement; the test raises one no actor stands on.
- **PAN153 Zoomed-out editor.** *Needs:* PAN245. Zoomed out, the ground should reach the edges of
  the screen, since distant parcels show the terrain work left. Today it stops short, and scenery
  floats past it: parcels and precincts load within one radius (`camera_distance() * 0.75 + 20`, 86
  m at the widest zoom, where the view reaches some 220 m), but each rounds it to its own size, so
  precincts (64 m) reach a precinct further than parcels (16 m). Only the editor zooms out, so
  detail can go. Trees limit it: candidates are distant parcels with ground and water but no flora,
  or with a billboard per tree model, as faery had, rendered as the contour thumbnails are. The
  cache's 128 parcels are too few. A town zoomed out slows to a crawl, so small fixtures and actors
  may be left out as well. Zoomed out, the editor need only stay usable, measured there, over a
  town, rather than at `plans/perf.py`'s stops. With it, the view's speed (`CAMERA_SPEED`,
  `src/input.rs`) scales by the camera's distance over the game's, never below it, so the map is
  quick to cross zoomed out and play is unchanged.
- **PAN188a Line overlays.** `panoply_overlays` in variants, each its own builder, its primitive
  topology an associated constant: today's `ShapeBuilder` is the triangles one, and lines the first
  new one. The lines builder draws Bevy's geometric primitives as wireframes from the gizmos'
  outlines (`GizmoPrimitive3d`, which `GizmoAsset` also takes), since a `Meshable` mesh's triangle
  edges would cross each face. Lines are a pixel wide on most backends. A line suits a subtle
  overlay, where a quad that thin would alias, and reads well in a contrasting color, light on dark
  above all; a stroke with width stays triangles. Proved by scenery mode's tile grid, whose
  centimetre strokes alias today, drawn as lines (`TileGrid` in `mode_overlays.rs`).
- **PAN188b Terrain overlays as lines.** *Needs:* PAN188a. Terrain's overlays move from retained
  gizmos to PAN188a's lines, gaining the underlay, and D66 is amended.
- **PAN188c Points and billboards.** *Needs:* PAN188a. The last two variants: points, a pixel wide
  as lines are, and billboards, for a sized dot.
- **PAN224 Inherited inputs look disabled.** An inherited aspect's text inputs are read-only
  (`disable_inherited_rows`) but drawn as editable ones: feathers dims a disabled input's text only
  when the input holds `InheritableThemeTextColor`, which `text_field` gives its container, for the
  error red. The container takes feathers' disabled text color while its input is disabled. Its
  selection is X237's.

## Actors

PAN3, Actors, in lettered parts. Requirements, from faery's actor module, are in
[actor-requirements.md](actor-requirements.md) (draft, for the author to edit). Layers by time scale
(existence, goals, planning, body, presentation) talk through components, with readiness as
components and every layer restartable from saved state (R104).

- **PAN34 Incident log.** Unusual events, recorded for later analysis: what happened, to which
  actor, where and when. First PAN3m's put-backs, which log nothing today, and PAN3q's rescues; a
  rescue's record says what trapped the actor, so traps can be found and fixed in the content. Where
  the log is kept, and whether a plan reads it, decided when it is written; what else counts as
  unusual is added as it turns up.
- **PAN3q Stuck rescue.** *Needs:* PAN34. The backstop for traps the canopy (D39) does not cover
  (trees against walls, canopy bowls too steep to climb, clearings enclosed beyond its margin): an
  actor that is not grounded, or makes no progress against its intent, for some seconds moves to the
  nearest free spot; before navigation, the nearest cell outside the canopy cover. An actor that
  spawns inside solid scenery is rescued the same way at once: an authored place that a phased layer
  (X109) or a mod covered. Each rescue goes in PAN34's log, so the content can be fixed. Tune the
  canopy and trunk height (`CANOPY_HEIGHT`, D39).
- **PAN30 Aspect hot reload.** An edited exemplar's aspects reach the actors already spawned from
  it; today only a changed precinct respawns its actors (`precinct_actors.rs`). Checked in
  `plans/actors.py`: edit an exemplar file, wait for the change on its actor, and restore the file.
- **PAN136 Appearance edits in place.** Editing an actor's appearance no longer flickers. An
  instance's aspect edit changes its `PlacedAs`, which compares aspects, so `spawn_precinct_actors`
  despawns the actor and spawns another (`precinct_actors.rs`); an exemplar's edit keeps the entity
  but rebuilds every model (`ActorRebuildModels`). Here an entry whose aspects alone changed keeps
  its entity and takes the new aspects, and a change of `Colors` alone recolors the meshes in place,
  as `color_actor_part` does on spawn, for an instance's edit and an exemplar's alike; any other
  change rebuilds as now. Checked in `plans/properties.py`: a color edit leaves the actor's entity,
  its body's and its wielded items' entities as they were, and the mesh takes the color.
- **PAN17b Click to interact.** A click on a fixture that offers an interaction, which the cursor
  over it already shows (`pick_world`), walks the player into position to use it, then performs it
  with its pose, as E does at the probe (R92). The position is its nearest use mark where it has
  them (R79), which this chunk introduces, or else within the interaction distance (1.5 m, the
  probe's reach), facing it. A door is clicked the same way. W or S on the way cancels it, as for a
  ground click. An actor is clicked the same way: the skirmisher's Attack (PAN111a), within its
  reach, facing it. For one that is parked, the position leaves it room to get out: off its
  fixture's `enter` marks.
- **PAN183 Out of a door's swing.** *Needs:* PAN17b. A player opening a door from within its leaf's
  swing first steps back out of it, so the leaf never shoves them aside (push-out, R26, stays for
  others in the way). The trigger is a probe perform that turned the door's `DoorState` from shut to
  open, so only the opener steps. The author prefers not to compute the leaf's swept area from the
  clip. Instead the actor backs up and strafes to the door's use mark on its side, facing the door
  all the way, within the transition's 0.5 s delay. `TravelTo` cannot do that: it turns the actor
  toward its target, and an actor moves only along its facing (`ActorIntent`), so strafing is a new
  movement. First checked: whether PAN17b's walk to a use mark already spares a player who opens
  with E from within the swing; if so, the chunk ends there. Checked in `plans/actors.py`'s
  `check_door`, from `IN_SWING`.
- **PAN161 Sentient species' clips.** The reshari and the dabori, on rigs of their own, have the
  minimal set of clips a sentient actor plays, whatever the humanoids have that they lack: the reach
  to open a door or a chest (`StandPoint`), the poses goals play, and so on. The humanoids gain a
  reach with the left hand, so an actor holding a weapon in the right reaches without it passing
  through the door (a mirror of `StandPoint`, if the rig mirrors cleanly). First an inventory of the
  clips each file has against the humanoid set and the clips the engine names, then the gaps mapped
  through each species' `clip_names` where a clip of theirs serves, and the rest listed for the
  author to make in Blender, or retargeted onto the dabori's rig (`retarget_quaternius.py`). The
  dabori do not lean on counters, which are too high for them. Checked in `plans/actors.py`: an
  actor of each species reaching, as the player does at the chest.
- **PAN16k Portals in routes.** *Needs:* PAN4c. The portal area is set per query, open to the
  player's click-to-move routes and closed to NPCs' (R31), as faery's portal areas were.
- **PAN214 Places around a target.** Each actor approaching a target claims a place of its own
  within its range, scored by its distance from the places others have claimed, not only from where
  they stand, so a band spreads out as it closes rather than once it has bunched up. It answers
  R86's question of where each aims; a limit on who may claim the inner places (R88) is PAN111's.
  Proved in the lab's arena: several henchmen approaching one target end apart from each other.
- **PAN16l Crowd and follower scenarios.** *Needs:* PAN214. Crowd and follower behavior (R86, R87)
  staged in driver plans, in the goal lab's arena with a doorway added: eight skeletons rushing the
  player, two followers through a doorway. They judge whether the actors spread out, for room to
  fight and apart from their leader (R86's open question), not only whether they get through.

## Goals

PAN134, Goals, in lettered parts: the goal trees of [behavior.md](behavior.md), a slice at a time,
from poses to faery's first demo, a guardsman walking a patrol path (`Patrol.tsx` in
`game/src/goals`). Travel, Approach, Wander and Patrol are the goals that navigate, Travel the
simplest. What comes after these (the goal inspector of R55, saves of goal state) waits in X17.

The goal lab is the playground's flat ground several precincts out in +z, beyond the load radius of
`plans/perf.py`'s spots and of `plans/actors.py`'s steps at (0, 0), so its actors cost neither. It
is a row of stages 20–30 m apart, each staging one situation with its own actors, so a plan step
goes to one stage and sees only it. Each stage is built by the first chunk that tests there, from
the warehouse and village kit's exemplars, its fixtures labelled `lab.<stage>.…` and its actors
colored by stage. Tambry stays the place to judge a routine's believability; the lab stages what
real content cannot cheaply or repeatably: failures, contention, pre-emption, crowds.

- **PAN134s Missing markers skip.** A goal whose marker (a path, an area, a fixture) is not in its
  actor's precinct is `Skipped`, not `Waiting`, still asking for its retry wake, so the trees below
  it run, and the tree wins again once the marker turns up. As it is, a waiting tree wins the
  priority walk (D159) and holds the body: the playground's copy of Sigrid, whose package is on her
  exemplar and names `tambry.sigrid.sweep`, would never run a lower tree there. Telling a label in
  another precinct from one that does not exist is I130's. Proved by `cargo test`: a lower tree runs
  under a tree whose marker is missing, and gives way to it once the marker comes.
- **PAN178 Gaze.** An actor turns its head to look at something, not only its body, for drama as
  much as for life: a guard's eyes following the hero, a speaker looking from one listener to the
  next. Procedural, not a clip: each frame, after the clips have posed the skeleton and before
  transforms propagate, the neck and head bones turn part of the way toward the target, clamped to a
  natural range (yaw about ±70°, pitch about ±30°), at a limited angular speed so the head lags the
  target as a body's reaction does, and blend back to the clip's pose when the gaze ends.
  - The API. `FaceToward` gains `head_only: bool`, false by default:
    `FaceToward { target: player, head_only: true }` turns only the head, satisfied at once and
    holding the gaze until it is reset, as a scoped goal does ([behavior.md](behavior.md), Scoped
    goals); without it, the head leads and the body follows past a threshold (about 60°), its turn
    eased as turns in place are, so small movements of the target move only the head. Underneath, an
    `ActorGaze { target, head_only }` on the actor, which the goal inserts and its exit removes, and
    which cutscenes and dialogue can set without a goal. The target is an entity, looked at at its
    eye height where it has one, or a point.
  - Which bones turn is the species' (`ClipNames` names its clips; a counterpart names its neck and
    head), a species without them turning its body only.
  - Settled in the chunk: whether the gaze is a lane of its own beside the Body and Voice, so a
    guard watches the player while his patrol walks on rather than pre-empting it.
  - Proved on the lab's path actor: its head follows the player walking slowly round it, the body
    turning only past the threshold; checked by eye in a plan screenshot, the head's angle against
    the player's by the plan.
- **PAN215 Occupied marks.** A `Travel` to a fixture's marks passes over one that another actor
  stands on, whether working there or only idling, and takes the next nearest by route. Claiming a
  station (PAN138a) does not cover a bystander, who claims nothing. `choose_stand` already routes to
  each mark and keeps the shortest, so this filters its marks by the standing actors and leaves the
  navigation mesh alone (D145).
  - With every mark occupied, one held by an actor who can be pushed is still gone to, the push
    parting them (D102); with all held by immovable ones (D153), the goal is `Skipped`, asking for a
    retry wake.
  - While every mark is occupied, the actor carries `MarksBlocked { by }`, naming who is in the way,
    which formulas read, so a voice tree can complain of it (X227).
  - The choice is made once, so a mark taken while the actor walks is looked for again on the way.
  - Proved on a lab stage: a bystander on the nearer of a table's two marks, the worker uses the
    other.
- **PAN138a Choose.** PAN171's mechanism, proved without combat: `Choose`, a composite picking one
  child by its `utility`, a node field and a reactive formula as `when` is, at random among the
  children within a margin of the best, the roll native and seeded; the chosen child is state on the
  node, which other actors' formulas read. A station scores higher the nearer it is, and near
  nothing while someone else works it. Proved on a lab stage of contention alone: two stations and
  three workers, so one always waits, never two at one station, and a rerun with the same seed picks
  the same.
- **PAN138b Workstation state and tools.** *Needs:* PAN138a. The time since a station was worked is
  state on the station, an aspect of the fixture's, which the work's task sets as it ends: the first
  goal that writes state (R52's mutate state), as an effect field, and a score's second term, the
  longer the higher. Proved on PAN138a's stage: the station left longest is picked first more often
  than not.
- **PAN138 Utility choice.** *Needs:* PAN138b, PAN210. Poul and Sigrid share the Ryba smithy in
  holm-overland by a division of labor, each choosing its next work by utility. faery's Poul chose
  at random between the forge and the anvil (`tambry.bsmith.forge`, `tambry.bsmith.anvil`,
  `UseForge` and `UseAnvil` in `work.ts`); here both choose among the smithy's stations, the forge,
  the anvil and the grindstone, and Sigrid's sweeping.
  - All are placed in `holm-overland/p010-p016`. The forge is a wall tile (`wall-tiles.exem.json`),
    so the station is a wall, which a `SceneryLabel` may name.
  - The grindstone (`tambry.bsmith.gs.wheel`) has use marks but no clip of its own yet (I148), so
    its task plays `Labor`, as faery's `UseGrindstone` did, with no tool. Its stool
    (`tambry.bsmith.gs.stool`) is a `SmallStool`, which needs `enter` and `sit` marks before `Park`
    can seat a worker on it; until then it is worked standing.
  - Each worker's leaning to its own trade, which stations each favours, is config its formulas
    read, the author's to set.
  - Proved in `plans/actors.py`: the two are never at one station at once, and each works more than
    one station over a dozen picks.
- **PAN184 Snoring.** The `Snoring` effect, which a test fixture shows today, over a sleeping actor:
  started while it is parked on a `sleep` mark and stopped as it gets out. `ParticleEmitters`
  attaches only to walls and fixtures, so this is an emitter an actor's state starts, at its head.
- **PAN143 Talking to the parked.** Two kinds of conversation, chosen for each character by
  temperament. In one, PAN120a's `Converse` pre-empts `Park`, whose exit stands the actor up, and
  the conversation is held standing. In the other, the actor stays in its seat and speaks from it,
  an exception to R57. It serves Sergeant Stone seated as "Up in Arms" begins (PAN6). Settled first:
  how a package chooses, and what a seated speaker does for a gesture, since `Converse`'s
  `StandGesture` is a standing clip. Proved on the park stage, talked to while parked: one actor
  gets out at a free `enter` mark and the conversation opens; another keeps its seat as it opens.
- **PAN267 Places, everyone!** After a hard cut (Go To, a respawn, a load, a cutscene that moves the
  player), the player finds the NPCs already where their goals put them, seated, asleep or at work,
  not setting out from their authored places (D80), since no actor can be authored in a sitting or
  sleeping pose. It runs once the area's navigation meshes are built, before the player sees it.
  - Settled first: how they get there. Either game time runs fast while the view is hidden, which
    needs nothing of the goals, but at the 4× that D68's cap allows, a 20 s walk is a 5 s wait; or
    each goal is settled at once, as a skipped cutscene's are ([dialogue.md](dialogue.md),
    Settling), `Travel` at its route's end and `Park` on its mark. The second is proposed: it takes
    no time to watch, and PAN199 needs it too.
  - Also settled: where a goal with no end, a patrol or a wander, leaves its actor; and whether a
    precinct reached on foot does the same while still out of view.
  - A plan's `goto` can leave it out, since plans watch actors walk from their authored places.
  - Proved on the lab's park stage: arriving there finds `lab.park.actor` already parked.

## Spooksy

Tambry's dog (`spooksy`, the `Spooksy` exemplar), who has no quest: behavior to entertain the
player, each piece staged in a lab stage of its own first, a small region and one dog, then judged
for charm in Tambry. faery's looped a Wander of `spooksy.explore` and a 2 s Wait whose comment asked
for "some doggy thing". `canine.glb`'s clips are combat's and Sleep, so what he can do waits on the
clips the author makes; the behaviors after the first chunk are X158's.

- **PAN160 Canine clips by script.** Whether Claude can write a rich set of actions for
  `canine.blend`'s rig, keyframed through bpy in Blender 5.2, headless where possible. Animation is
  the hardest art for the author, and text-to-motion models do only humans, but a dog's uncanny
  valley is shallower than a person's, so stylized motion may pass. First the rig read: its bones,
  their rest poses and the existing clips' ranges. Then a few clips the dog needs: Sniff and Dig for
  PAN144, a trot, a sit and a stretch, each a new action exported with `blend_export.py`, judged by
  the author in the game. The finding goes to [notes.md](notes.md): which kinds of motion came out
  well, which need the author's hand, and the recipe.
- **PAN144 Spooksy explores.** Three behaviors on PAN134's goals, and one native body feature.
  - Explore: a Wander of `tambry.spooksy.explore` at a trot, each stop a Pose of Sniff or Dig, new
    clips in `canine.glb`.
  - Greet: within about 8 m of the player he runs up (Approach), wags and circles once, then a
    cooldown of a few minutes before he greets again.
  - Nap: now and then he lies down where he is, the Sleep clip, for a Wait.
  - The wag is procedural, an oscillation of the tail bones over whatever clip plays, so it needs no
    clip, and any later behavior can turn it on.
  - He cannot open doors (R52): his routes close the door area (`NavCosts`' `door`, infinite), set
    per actor as PAN16k sets the portal area per query. So the buildings his circle overlaps are
    unreachable to him, shut or opened by another, and Wander samples again where it picks one.
  - Proved in `plans/actors.py`: he stops at several points in his region, none indoors, and runs to
    the player placed near him, then not again within the cooldown.

## Portals

PAN4, Portals, in lettered parts: a rewrite, not a restoration (D21). What an aperture shows is
D111.

- **PAN4c Crossing.** The player crosses a portal into the target realm, keeping offset and velocity
  (R31), detected by a volume at the aperture, which brings actors into `panoply_portals`. Decide
  here, once crossing can be felt, how the view changes at a crossing (D64) and which way a hard cut
  faces: `follow_snapped` keeps the heading, while `follow_active_entity`'s far jump turns to the
  actor's facing.
- **PAN4d Portal editing.** Helpers that keep a portal's two ends in step: a portal chooser
  (`chooser_dialog`) to pick the far end, which sets both ends' `PortalTarget`, and whatever else
  syncing them needs, decided in the chunk.

## Effects

- **PAN202 Hemisphere ambient everywhere.** Shiny materials that are not metal, as Proto.Wasp's
  carapace and the iron gates, show a bright rim on their silhouettes, brightest along their unlit
  lower edges, as though lit from below. Two causes: every material but the ground gets Bevy's
  `GlobalAmbientLight`, the same from every direction at the average of D16's sky and ground colors;
  and Bevy's `ambient_light` (`pbr_ambient.wesl`) adds a specular term which, on a smooth surface,
  nears the whole ambient color at grazing angles. Replace that function for every material through
  a shader override: diffuse from the sky-to-ground blend by the normal, as the ground's is, and
  specular from the hemisphere along the reflected direction, taken below the horizon as a dark
  occluded ground rather than the bounced amber, so a rim facing down stays dark and one facing up
  catches the sky. Leaves `MetalMaterial`'s matcap (D132) as it is. Checked by eye against
  screenshots of Proto.Wasp and the gates, before and after, with `plans/lighting.py`; settled in
  the chunk: whether the occluded ground is a color of its own in `HemisphereLight` or a fraction of
  the ground color, and whether the ground's shader then shares the override.

  Then one measurement, at `plans/perf.py`'s stops on `Falryn` and `Aerdra`, of three ambients:
  Bevy's flat `GlobalAmbientLight`, this override, and the same hemisphere baked once into a small
  cubemap and given to the camera as an `EnvironmentMapLight`, filtered once rather than every frame
  as `GeneratedEnvironmentMapLight` does. D16 measured image-based lighting at about 4 ms a frame
  whatever the cubemap's size; Bevy's answer to hemisphere lights (bevy#17468) is a simple
  environment map, and no one there has weighed its cost. The figures go in [notes.md](notes.md),
  and, as an outline of facts, to the author for that issue.
- **PAN75 Point lights.** A `LightSource` (walls and fixtures; three lit fixtures so far, each 2 m)
  spawns a Bevy `PointLight` as a child of its instance, so it streams in and out with the precinct:
  `range` from `radius`, `color`, `intensity` (none set yet, so a default chosen by eye), at
  `offset`, shadows off. faery capped a scene at about six point lights, since three.js lit every
  fragment with every light; Bevy's clustered forward renderer bins lights into cells of the view
  and lights a fragment only with its cell's, so the cost follows the lights reaching a fragment,
  here 0 or 1, and `range` is what keeps a light's cells few. Measure it in `plans/perf.py`: a spot
  with many lit fixtures, against the same spot without them. Shadows are left for later: each
  shadowed point light renders the depth around it six times a frame, a cube map, which is the cost
  that stays. Later: `enabled`, which needs instance properties, and missiles, which `can_attach`
  does not yet allow.
- **PAN87 Missiles.** Entities without automatic instancing that collide, light, sound and emit
  particles, as faery's particles did and GPU particles cannot ([particles.md](particles.md), Two
  layers). The first are the fireball traps: `FireballEmitter` and `FireballEmitterRapid`
  (`furnishings.exem.json`), placed in the playground (`p002-p001`) and the necropolis
  (`holm-underground/p017-p013`). faery's `particles` aspect on them fired `particles:Fireball` and
  `particles:FireballTrapRapid` (`los-data/meta/particles.json`): a fireball that collides
  (`collisionMask`), lights within 4 m, sounds on spawn and on hitting, and bursts into additive
  particles. faery timed a trap's shots by the effect's emission rate (`emissionRate` 0.5 with
  `maxParticles` 1, a shot every 2 s); here launching is the trap's own, not a particle setting: a
  fixed period on its aspect for now, scripted in PAN79. Its fire damage waits for actors to have
  health, in PAN6's combat.
- **PAN185 Upward-facing particles.** A `facing` field on `ParticleEffect`, camera or world up, the
  quad lying flat and spun by its rotation. A whirlwind is a column of swirl rings, each spinning at
  its own rate (`rotation_speed_variance`), widening as they rise, with puffs of dust at the base;
  the effect drifts so the column trails behind it. Shockwaves, ripples and magic circles take the
  same facing. The camera never shows the horizon, so a ring is never seen edge-on. It needs a swirl
  ring texture from the author that reads as a whirlwind when stacked.
- **PAN20 Outline width by distance.** An experiment: flatten the curve by which outlines thin with
  distance, without making them constant. `outline.wesl` extrudes in mesh-local units, so on screen
  the width falls as 1 / depth. Scale the extrusion by `(depth / reference)^k`: `k = 0` is today,
  `k = 1` a constant screen width; try values between. Depth to the mesh's origin rather than each
  vertex, so a long model's outline does not taper along it. `k` and the reference as one setting
  for every outline material, tuned by eye in the editor at several zooms; in play the camera
  distance is fixed (11), so there it only evens out the near and far rows of the view. Divide the
  extrusion by the model's scale too, so an actor's outline keeps its width under `ActorScale`,
  which today thickens it. Portraits (`portrait.rs`) draw outlines of their own width through a 10°
  lens at a fixed distance: scaling by pixels per meter at the model's origin, which takes in the
  lens and the viewport, rather than by depth alone, would cover them too, and they could drop their
  own width; scaling by depth thins them, and their width is retuned once.
- **PAN121 Game clock and day/night.** A game clock and the hour scripts read, a `GameHour` resource
  changing once per game hour, with saga.md's hour predicate (`isHourBetween(a, b)`, Memos) as a
  native memo over it, coupled with day/night lighting: the sun moving with the hour, its shadows
  fading out in the evening before they grow long, and the night's cinematic blue filter, red and
  green reduced and blue brighter, artistic rather than realistic. The first slice is the clock
  driving the sun and the predicate; later, the moon, which casts shadows only at night. Tuning by
  eye is I173.

## Outlines and clips

- **PAN221 Clip markers.** A Blender 5.2 extension, kept in the repo, whose glTF export hook
  (`gather_gltf_hook`) writes each clip's pose markers into its animation's extras, as
  `{"markers": [{"name": …, "time": …}]}`: seconds on the clip's own timeline, mapped through its
  NLA strip's start, scale and repeat. A hook is the only way out: the exporter gives a clip baked
  from an NLA track (D55) no extras, not even its action's custom properties. Each machine adds the
  extension's folder as a local extension repository once; `blend_export.py` enables it for its
  session, since `--factory-startup` loads none. `glb_compare.py` reports a clip's markers gained or
  lost, so an export from a Blender without the extension shows, and `Blender.md` gives the clicks
  for adding a pose marker. Proved by a marker on `DrawWeapon` reaching `humanoid-armature.glb`.
- **PAN222 Bevy main past 63abb41.** For
  [bevy#27019](https://github.com/bevyengine/bevy/pull/27019): `Gltf::animations` holds
  `GltfAnimation`s, each a clip and its extras, and `Gltf::named_animations` maps a name to an index
  into it. The four readers that take a handle from `named_animations` (`actor_animation.rs`,
  `clip_sounds.rs`, `animation_aspect.rs`) take `animations[i].clip`, and whatever else the bump
  breaks is fixed with it.
- **PAN268 The hip draw by script.** Whether Claude can make I175's `DrawWeapon` by editing a clip
  from the packs (D197) rather than inventing one, whose timing would be a machine's: precise and
  lifeless. The donor gives the timing and the body's motion; the script gives what must be exact.
  - Donors, found by measuring the packs' right hand against a hilt at the left hip, and not yet
    watched: `Farm_ScatteringSeeds` comes within 16 cm at 0.37 s, then by its name sweeps outward;
    `Sword_Light_B` begins 31 cm off and swings out, for the follow-through. The author watches both
    in the packs' viewer first.
  - Exact: `Stand` at the start, the hand meeting the hilt, the blade leaving along the scabbard's
    line, the feet planted, and `CombatStance`'s first pose at the end. Each correction is spread
    over shoulder, ribs and hips with staggered timing, not left to the arm's IK.
  - The clip as a score, text that Claude can read and edit: its phases, when each joint starts,
    peaks and settles, overshoot, arcs, weight shift. Compared with the packs' sword clips' scores,
    it shows defects (joints in lockstep, dead holds, speed spikes, sliding feet, straight hand
    paths), not beauty: tuned to the packs' average, a clip turns bland. Only what this clip needs
    is built.
  - Made in a copy of `humanoid-armature.blend` and judged by the author, in motion. Close but
    wrong, the author adjusts two or three key poses and the script retimes around them. Plainly bad
    after two or three rounds, I175 stays the author's. The finding goes to [notes.md](notes.md),
    for PAN160 too, though a dog has no packs to borrow from.
- **PAN270 A slime moved by code.** Whether a creature can be animated with no bones and no clips
  ([species.md](species.md), Moved by code), from a plain blob, perhaps with the skeleton's skull
  afloat inside. A vertex shader deforms it, its volume kept constant, driven by a few springs:
  - the hop: it flattens, stretches upward, lands and flattens again;
  - the jiggle: it overshoots after each move and hit, over a slow ripple of the surface;
  - the attack: it draws back and swells as its beats are counted, then lunges;
  - the split: it pinches in the middle and parts in two.

  The outline must deform with the body, and the translucent material must look right with it, which
  settles the wraith's too. Combat is X271's. Judged by the author, in motion.
- **PAN223 Drawing and sheathing.** *Needs:* PAN221, PAN222, I175. `Equip` plays the actor's draw
  clip where its `ClipNames` has one (`DrawWeapon`, in `humanoid-armature.blend`), the item riding
  its carry bone (`sheath`, `sheathback`) until the clip's `handoff` marker moves it to its slot's
  bone, and is satisfied as the clip ends; `Unequip` plays a sheathe clip, the item moving the other
  way at its marker. An actor without the clip stays instant, as a `Pose` stands for a clip its
  species lacks. Markers load from `GltfAnimation::extras` beside the clips. faery played a
  placeholder and attached the item at the clip's end (`Equip.ts`). The clip goes by the carry bone.
  A sword is drawn from the hip by a new `DrawWeapon` (I175), since on the back it would show that
  it has no scabbard. A staff or an axe is drawn from the back by the packs' `Sword_Enter` and put
  away by `Sword_Exit`; at 1.3 s each, over two beats, they may need speeding up for a switch within
  a fight (PAN244). Settled in the chunk: where an item names its carry bone (beside `EquipSlot`'s,
  likely), whether a put-away item stays on it or goes, and whether sheathing at the hip is a clip
  of its own or `DrawWeapon` played backward, as `Sword_Exit` appears to be `Sword_Enter` backward
  (each joint's peak speed is the same, at the mirrored time). Proved in `plans/actors.py`: an actor
  draws, the sword at the hip before the marker and in hand after.
- **PAN24 Clip audit.** A script in `scripts/`, as `outlines.py`, lists clips whose bones' roll
  strays far from their mirror or from `Stand`, as the hand-keyed `Punch` had until a Quaternius
  punch replaced it, its right arm rolled about 140°. What it finds is repaired or replaced. The
  broken female clips are I6.
- **PAN186 Quaternius clips.** More clips from Quaternius's CC0 packs (D197), as the author picks
  them in the packs' viewer, against [combat.md](combat.md)'s moves and the goals' poses, or with a
  skill built around a clip: sword and bow attacks, blocks, unarmed strikes, hits by body part,
  talking and leaning poses, farm work. Each is a line of `retarget_quaternius.py`, checked in style
  against the hand-keyed clips, and committed in batches, since each commit stores the `.blend`
  again. Layering in the animation graph (D44, R39) cuts how many are needed. The packs name nothing
  for a dagger or a staff, nor a sweep, a trip, a throw, a hook or a shove, though `Sword_Heavy_A`
  swings so wide that it should strike each foe in reach, as a Sweep does. Their zombie set (idle,
  walks and runs, a bite, a scratch, a rise) would suit a rusalka, once the author models one. The
  dabori need a clip to rise with after `Knockdown`, perhaps `LayToIdle`. The reshari are PAN257.
  The kreekin, insects that fight with teeth and claws, need only a jump, taking damage and falling
  down; they have `TakeDamage` and `Dying`.
- **PAN257 Quaternius clips on the reshari.** Their swings look mild beside the henchmen's, and
  their jab, for want of a `SlashDiagonal`, plays `SlashHorizontal`: fastest at 0.28 s where the
  blow connects at 0.24, and its whoosh, timed for the humanoid, loudest at about 0.36.
  `retarget_quaternius.py` gains their rig, whose digitigrade leg is a human one on its toes:
  `thigh`, `hock` for the shin, `cannon` for the foot, `foot` for the toes. The hips and the ball of
  each foot go where the source's go, scaled by the leg, to the rig's own targets (`ikFoot`,
  `ikKnee`), and the bones between are solved. Three can bend many ways, so one rule picks: the
  cannon keeps near parallel to the thigh, or the leg may twitch from frame to frame. The tail holds
  its `CombatStance` pose until it has a spring (X263). The rig may change if that serves the clips
  better. For clips whose feet stay planted; walks, kneeling, lying down and deaths keep their
  hand-keyed clips for now, since the leg's mapping suits them less. First the three sword swings,
  the author judging the legs in Blender before the file is saved, then the hit clips PAN187 gave
  the humanoid. The `ClipNames` stand-in goes. Proved by the blade's fastest moment measured against
  each skill's `connects`, and by eye on the Reshari Ambushers' trial.
- **PAN46 Blender procedures.** In the same Blender session as PAN24, so that new clips and
  characters are looked up rather than relearned. A section in `artwork/characters/Blender.md`, for
  Blender 5.2, click by click with the traps at their steps: a new character on the shared armature
  (parent with automatic weights, fix the weights, play the existing clips). The author follows the
  draft once in Blender and corrects it.
- **PAN47 Clip panel.** A Panoply add-on for Blender 5.2, replacing the NLA editor for clip work, so
  clips are never renamed or edited through it. A panel lists the clips; selecting one makes it the
  action being edited (no tweak mode to forget), with play. New and Delete change a clip's NLA track
  and action together, a new clip's action named as its track; Rename renames the track only, since
  other files link actions by name (D55). Export uses the file's remembered settings (D55), and
  `blend_inventory.py`'s report shows after each. Keying stays in the Dope Sheet and Graph Editor;
  the NLA editor's blending and timing go unused, since the animation graph blends clips in the
  game. `Blender.md` gains a section on installing the add-on and using it, and the author tries it
  in the same session as PAN46.

## SAGA

- **PAN210 Task templates.** A task compiles once, in its own module, to a template with typed
  parameters, and a use instantiates it as the user's module compiles, rather than expanding the
  task's AST in place (D131), which an importer now does by parsing the task's module again. Its
  formulas become functions of its module that take the task's parameters as arguments, so
  `task Guard(post: SceneryLabel) { ... when: near(self, post) }` compiles, and a goal formula
  carries its module and its bound arguments, so a formula written in an imported task compiles,
  both refused now ([behavior.md](behavior.md), Format). Arguments are still checked as the user
  compiles, and nothing is spawned at run time. `standard.saga`'s `Converse` then becomes `pub`, for
  a package that talks its own way, since `FaceToward`'s target is a formula; PAN138's station
  scores need it too, a station's score reading its fixture parameter. Proved by a compiler test: an
  imported task whose `when` reads its parameter.
- **PAN115 Equality, integer fields and literal types** in SAGA. `target == self`,
  `name == "chest"`, and `!=`: today `==` takes only numbers and booleans (`binary_op_accepts`,
  `check.rs`). Entities compare as values; strings by content, through the evaluation's `SlotStore`.
  A component's unsigned and narrow integer fields, now opaque and unreadable (`Leaf::of`,
  `layout.rs`), widened as they are read: `u8`, `u16`, `u32`, `i8` and `i16` to `i32`, `u64` and
  `usize` to `i64`. And literals that take their type from context, so that `let x: i64 = 5;` and
  `let y: f64 = 1.0;` need no suffix: unsized integer and float literal types that unify with any
  integer or float, defaulted to `i32` and `f32` after solving, an integer's range checked once its
  type is known.
- **PAN116 Absent values**, as [saga.md](saga.md)'s Values has them: `Option`, `??` and `?.`, and a
  read of another entity's component giving an `Option`, where it now fails the evaluation. Before
  PAN105, whose memos read the entities they are given.
- **PAN72 SAGA language reference.** *Needs:* PAN104. For mod authors, in `docs/saga-language.md`:
  syntax, types, literals and their suffixes, operators and casts, locals, `if`, functions, modules
  and imports, how a formula embeds in an asset (PAN45b), and the host functions and component reads
  a formula may use, each with a short example. It describes the language as it is, not
  [saga.md](saga.md)'s plans, and later chunks that change the language update it.
- **PAN154 Natives from their signatures.** A native declares its parameters twice, as a `HostParam`
  list and in the order of its `ctx.arg()` calls, and a mismatch shows only when it runs
  (`call_native` checks the result's slots, not the arguments). Natives registered from their Rust
  signature, `|v: Vec3, k: f32| -> f32`, through a trait over function types as Bevy's systems are,
  deriving both; Bevy's `IntoFunction` boxes each argument, the cost value slots removed. With it,
  the emitter caches struct layouts in `HostState` by `TypeId`, where it now rebuilds one from
  `TypeInfo` at every field access (`Emitter::field`, `emit.rs`).
- **PAN155 SAGA's costs measured.** Two numbers for [notes.md](notes.md) before content depends on
  them. Compiling: formulas compile as their asset loads, assumed cheap beside I/O; count the
  formulas the game loads, time a realistic one's compile in a release-mode test, and compare with a
  precinct's load. If it shows, compile on first evaluation, and a bytecode cache, keyed by the
  source's hash and a fingerprint of the host, after. Reacting: a synthetic case in `plans/perf.py`,
  thousands of cells polling and a `proximity` memo under moving actors, at the size
  [goals.md](goals.md)'s Scale implies, since X90's gate trips only once the cost shows in play.

## Saves

- **PAN19 New game.** Resets every precinct, and the actors in it, to its authored state: despawn
  them and spawn them again from their assets and exemplars. Saves are sparse, holding only what
  play changed (PAN82), so loading a save is a new game with the save's changes applied. R12 is the
  same reset for one actor. The player starts over too, with their first place, facing, health,
  skills and inventory, and the camera with its first angle and distance. The reset covers play's
  resources: the goal clock, dialogue memory, the speech floor, voice and remark cooldowns, and any
  fight, target, conversation or screen. In the game an opening cutscene then sets the scene (X46).
  Plans call the reset before each stage (`reset` in `plans/_panoply_driver.py`, D173), so no stage
  depends on the ones before, and `STAGES` can be trusted to run one alone. Theirs leaves the player
  and the camera where they are, so that a run of bouts is not a teleport to the start and back each
  time, but still restores the player's health, skills and inventory. Measure what it adds to a
  plan, the navigation mesh's rebuild most of all.
- **PAN82 Save games.** *Needs:* PAN19. Save games with structural sharing: one chunk of play
  changes per precinct, written on eviction; a save is only a root index of chunk versions. Design
  and what it asks of the engine in [save-games.md](save-games.md). X14's picked cells would live in
  the precinct chunk. The camera angle is saved too; a load follows the player with
  `Viewpoint::follow_snapped`, which keeps it. Open and shut does not save, so the first state to
  save is a chest unlocked (`LockState`), or its contents. Its save and load dialogs are styles on
  PAN126's sliced column frame, taller than the menu, opened from the system menu. As faery's
  (`SaveGameDialog.tsx`, `LoadGameDialog.tsx` and `SavedGameList.tsx` in
  `../faery/packages/game-ui/src`): a list of saves, newest first, each its name, the character's
  name and the real date and time (dimmed), and game time, with a delete button that asks PAN126's
  confirmation; "No Saved Games" when empty. Save adds a name field and Save and Cancel; Load has
  Load, disabled until a save is chosen, and Cancel. Screenshots: `save-game.png`,
  `load-game-delete.png`, `load-game-empty.png` in `docs/faery-screenshots/`.

## Inventories

Items (PAN150) put to use: the player's inventory, chests and bodies. [items.md](items.md) owns
their design.

- **PAN106b Lid follows the screen.** *Needs:* PAN125a. `Container`'s `open` becomes a `derived`
  field, `showing(self)`, a host function true while the screen shows this container, its read
  tracked but no memo, which a `derived` may not call, so the lid stays open as long as the screen
  does, the screen never writes a script's field, as faery's wrote the container's `open`
  ([faery.md](faery.md), Aspects), and a game saved with the screen up never loads an open chest.
  The screen opens once `SceneryAnimations` reports the lid's clip done, not after faery's fixed
  `openDelay`, which needs that event.
- **PAN206 Read from a container.** A `Readable` entry's row on the container screen
  (`container_screen.rs`) shows a Read button, `assets/cursors/read.png`, as faery's `InventoryList`
  did (`packages/game-ui/src/modals/container/InventoryList.tsx`): the reader opens over the screen
  and returns to it, and the book stays where it was, so a library can be read without being
  emptied. The button holds a column on every readable row, so rows keep their layout; a title that
  fills the row is cut short with an ellipsis. Settled in the chunk: where the full title shows,
  since the screen has no detail pane as the character menu will (PAN272), and how the keyboard
  reaches Read when the row itself is Take.
- **PAN106c Scripted locks.** A locked container opens for the key its instance names, checked by a
  scripted `Lock` in its own module, which `Container` requires through an import; scripts reach the
  player's items through host functions (`has_item(actor, key)`). Doors keep their locked state
  native, since routing reads it (D105), so what moves into script is settled in the chunk: the
  state, or only the key check.
- **PAN198 Lootable bodies.** A body killed in combat (PAN111a) is looted as a chest is, on the
  container screen in its `corpse` style ([goals.md](goals.md), step 7): `Combatant` requires
  `StartingContents` (D121), as `Container` does, so every body has contents, filled from its
  `StartingContents`, which hold only what is worth collecting, apart from what it wielded (D152). A
  body has no lid, so nothing reads its `showing`.
  - Two interactions once the fall has played, both opening the screen: Search while it holds
    something, and one with an empty body's cursor while it holds nothing, through a host function,
    `is_empty(self)`, which `when` must re-read as the contents change.
  - No nameplate on hover.
  - It picks by a box from its posed bounds (`DynamicSkinnedMeshBounds`) taken once the fall has
    played, in place of the standing capsule.
  - It is walked through: the bump (D102) leaves the dead out, where it now shoves them.
- **PAN182 Equipment.** What the player and followers have equipped from their inventories, shown on
  their slots' bones (R14) in place of the `WieldedItems` aspect, which other NPCs keep (D152),
  equipped from the character menu's inventory by Equip and Unequip. Equipping marks an entry
  `Equipped(slot)` (D175), and respects the slot an item `excludes`, as a broom takes both hands. A
  bow has a ranged slot apart from the melee weapon's (D207), and one of the two shows in hand.
  Likely split in lettered parts, such as the player's equipment, then a follower's.

## Quests

PAN120, Quests, in lettered parts: what quests are built from, proved by the first, "A Free Lunch",
whose steps are in [goals.md](goals.md). It needs no combat, so the quest path (dialogue, quest
stages, inventory) is proved before "Up in Arms". The parts that grew from it but belong to no quest
are the Dialogue thread's.

- **PAN120k Items in scripts.** `has_item`, a reactive host function, and host commands to give and
  take items, wrapping `add_items` and `remove_items`. `add_items` needs its definition resolved, so
  a gift of an item still loading waits for it. Proved by `cargo test`, each called from a dialogue
  option.
- **PAN120m A Free Lunch.** *Needs:* PAN120k. The quest itself, converted from faery's
  `Guardsman.Lunch` (`los-data/meta/regional/tambry.json`) and `Freelunch`
  (`regional/playground.json`): accepted in conversation, advanced by the lunch in the player's
  inventory, completed by handing it over, which takes it. The lunch is in a stone sarcophagus near
  the guardsman, its `StartingContents`, taken on the container screen; the quest's "Goodbye." takes
  `id: @exit`. Leaving play in the editor puts quests' stages and the dialogue memory back, so the
  quest can be tried again without a restart. Proved in `plans/actors.py`, from the offer to the
  end.
- **PAN120n Quests in the character menu.** *Needs:* PAN120m, PAN272. The Quests tab, on L
  ([character-menu.md](character-menu.md)): the active quests by title, the chosen one's current
  hint, or else its description, and the finished ones after them, completed or failed. faery's
  `QuestPanel.tsx` filtered by status instead.
- **PAN120o Notices.** *Needs:* PAN120n. A quiet line telling the player a quest was accepted,
  advanced, completed or failed: an icon, the quest's title and a soft sound, in a place of its own
  away from the bottom stack, with no panel and nothing to dismiss, fading after a few seconds.
  - Notices queue, and wait while a conversation or a screen is open, so none competes with a line
    being read.
  - While one shows, the Quests key opens the menu on its quest. The quest is marked new there until
    seen, so a missed notice costs nothing.
  - Accepting shows the title, finishing the title and how it ended; a new stage shows only that the
    quest changed, its hint left to the menu.
  - Where it sits and how loud it is are judged by the author, in play.
- **PAN120p Rewards.** *Needs:* PAN120k, PAN120o. What a quest or a conversation gives the player is
  shown as a notice, the item's icon, name and count; so is a quest item handed over. Money is an
  item ([items.md](items.md), Categories), so it needs nothing more. A skill learned is a notice of
  the same kind, added with the first skill a quest teaches (X231). `reward`, shared by every quest
  in `quests/common.saga`, gives by tier. "A Free Lunch" gains a small reward to prove it.
- **PAN120q Reaching a place.** A quest names a fixture by its label, as a `setting`, and a stage
  advances as the player nears it (`arrived`, over `proximity`), false while its precinct is not
  loaded. The player may already be there as the stage begins, which counts. Proved by `cargo test`;
  its first customer is "Up in Arms" (PAN6).
- **PAN120r Map hints.** *Needs:* PAN165, PAN120q. A stage's `marker`, the setting or actor it
  points to, shown on the map for each active quest. The place must be known while its precinct is
  not loaded, so the instance index carries it. Settled in the chunk: whether a stage may mark an
  area rather than a point, where finding the place is the play.

## Dialogue

What dialogue still lacks, needed by no quest yet. The ids are PAN120's, from when these were parts
of the first quest.

- **PAN120h Variants.** [dialogue.md](dialogue.md)'s Variants: control lines and their checks (a
  group left open, a reply that could speak no line), and the guardsman greeting the player by
  gender, a native `Gender` aspect on `Proto.HumanMale` and `Proto.HumanFemale` read as
  `player().gender`.
- **PAN120j Topics.** What the player has heard of. A remark's or an option's `topic:`, a string
  (`tambry.festival`), teaches it as the remark is said or the option chosen, into the player's
  known topics, kept with the dialogue memory (saved with PAN82). `knows("tambry.festival")`, a memo
  reading them, gates options and remarks, so the guardsman offers "You mentioned a festival?" only
  to a player who heard his festival remark. dialogue.md's `knows(Topic::Expeditioners)` becomes the
  string form. An intro's `once:` names a topic (D196), and a bare `once` on an intro is an error.
- **PAN120i Exchanges.** [dialogue.md](dialogue.md)'s Exchanges: the format and its checks, the
  `Exchange` goal, the speech floor held by an exchange for its cast rather than by one actor, the
  cast's Voice lanes taken and their bodies left alone, earshot, and the early end. Proved on two
  guards at Tambry's gate; the party's scheduler is X193.
- **PAN228 Dialogue linter.** A dialogue file's errors as it is edited, in VS Code. A command-line
  checker runs `panoply_dialogue`'s own parser and checks on one file and prints its problems as
  JSON, each at its line and column; `tools/vscode-saga` runs it on save and as typing pauses, and
  shows them as diagnostics. It checks what the file settles alone: the format, reachability, names,
  variants, icons, formulas that fail to parse. What needs other assets, such as a quest and its
  stages, stays with the test `the_dialogue_files_load`.
- **PAN271 Imports in dialogue files.** A dialogue file's front matter imports modules,
  `import: package::trials::playground`, so an effect calls `playground::one_henchman()` in place of
  the action's full name. For modules only: quests keep their namespace (D198).

## Combat

PAN236, The weapon's skills, in lettered parts: what each weapon's special is, then the building of
it. The broadsword's Thrust came first, being the yardstick.

- **PAN236a Weapon specials planned.** Design, with the author, in the prototype, and no game code:
  the battleaxe's and the hammer's skills, and the cutlass's Crescent Cut, roughly as good as the
  sword's (D214). Those in [combat.md](combat.md), Basic skills, are candidates with guessed
  numbers. The sword's are the yardstick, its Thrust the prototype's Lunge.
  - Each special takes Lunge's place on a bar otherwise the same, and the searching bot plays it
    through the same set of fights: a duel, a brute and a henchman, two, three and four henchmen,
    and a swarm. The health each fight costs a hero with too much to die is compared with Lunge's,
    as `tools/experiments/run.ts` measures it ([combat.md](combat.md), Healing). Each counter takes
    Riposte's place likewise, and then each class's whole set is run, since its skills can compound,
    as Hook does into Hew.
  - Roughly as good means close over the whole set, not in each fight: a class should be the best
    choice somewhere and hopeless nowhere. Its regular attack may be tuned too.
  - The author plays those that pass, since the bots miss some skills' worth (Flurry), and a
    mechanic must feel unlike the others as well as measure like them.
  - One more candidate, with no weapon yet: an attack that grows as it is used without pause, tried
    both ways, its count on the hero, who takes it to the next foe, and on the foe, where changing
    targets loses it.
  - Each one kept is written down with its numbers, its clip, whose status it leaves and where that
    shows ([combat.md](combat.md), Statuses on foes), and what it needs that is not built, as
    displacement (PAN170e) or facing. A class with nothing good yet waits, and does not hold up
    PAN236c.
- **PAN236c Weapon specials built.** *Needs:* PAN236a. The bar's six slots go by the type of weapon
  in hand, or bare hands, and change with it (D219), so the combat rules' lists, `armed_skills` and
  `armed_prepared` and those for bare hands, become each type's default set, which the player cannot
  yet change. A tool dims what it lacks. A cooldown belongs to the skill, whichever set is up. Dodge
  moves to a slot of its own at the bar's left end. Its key is `Backquote`, and `IntlBackslash` too,
  which some European Mac keyboards have left of 1; its slot shows `~`, since a backquote is too
  faint to read there. Guard with a weapon is named Parry. The skills PAN236a chose are built, each
  with its clips. For bare hands the author picked `Melee_Hook`, strong, `Melee_Knee` and
  `Melee_Uppercut`, from the Quaternius packs. The first special to leave a lasting status on a foe,
  as sunder, brings the row of debuffs beside the target's portrait ([portraits.md](portraits.md),
  Statuses).
- **PAN263 Skills tab.** *Needs:* PAN236c, PAN272. The character menu's Skills tab, on K
  ([character-menu.md](character-menu.md)), to view the player's skills and choose each weapon
  type's six, which begin as PAN236c's defaults and are saved once changed, with a button to go back
  to the defaults. A skill that cannot work with the type is not offered (D219). The fortune deck
  joins it once PAN219 settles how a deck is built.
- **PAN244 Weapons drawn to attack.** *Needs:* PAN236c. Every actor's weapon state, drawn by the
  attack that needs it rather than by a goal's `Equip`, as a work tool is: each attack names its
  weapon, or none (a claw, a bite), and one whose weapon is not in hand starts with drawing it, or
  switching to it, which takes time. So a creature with one weapon draws it at its first attack and
  keeps it; one with several switches only for an ability that needs the other, the switch's time
  counted against that ability in PAN171's choice. Putting it away is an act too: a goal that stands
  down after the fight, or `Converse`'s `Unequip`. The player's key toggles it, and opening a door
  or a chest leaves it as it was. Instant until PAN223's clips, then played with them. Settled in
  the chunk: a second weapon slot in the hero's equipment, one press swapping the two, so that the
  pair is chosen before a fight; and the swap's key, perhaps Q, and its price in beats, since the
  bar's set changes with it (D219); the bow's costs none (D207). Open: whether talking puts the
  player's away, as NPCs' `Converse` does.
- **PAN251 Foes' weapons differ.** *Needs:* PAN236c. What a foe holds changes how he fights, so the
  player reads the weapon and answers it. Today it is only looks: every armed foe has the same Jab
  and Overhead, whether he carries a sabre or a warhammer. His moves come from his weapon's class,
  as the hero's do ([combat.md](combat.md), Basic skills), and differ in what the player can act on:
  the beats they take, how hard they hit, the line they come on, their reach, and any status they
  leave on him. They need not be equal, only call for different answers. They are variants of the
  hero's skills, not the same ones (D151): his Cut takes one beat where a Jab takes two, he has no
  count for a Slam to set back, and a Crescent Cut means little to a hero alone. Tools have no
  special, for foes too. Proved in the arena with the weapons carried there now: broadsword,
  warhammer, mace, sabre, cutlass and battle axe.
- **PAN234b Encounters.** *Needs:* PAN249. Random fights in the world, after faery's `encounter.ts`
  and `SpawnTable.ts`: a spawn table, a catalog entry (D90) of exemplars by weight, and an encounter
  fixture naming a table, how many, a radius and a cooldown. The player coming within the radius
  spawns a group drawn from the table, as the arena's trials spawn theirs, at reachable spots out of
  view, where faery's appeared in sight; the cooldown runs once all are dead, or gone from play, as
  when the player flees. The group is linked by an `Ally` of its own, as faery's was, whatever kinds
  were drawn. Proved by `cargo test`, for the draw and the cooldown, and one walk into a radius in
  `plans/combat.py`.
- **PAN249 Territorial.** faery's `territorialAspect`, which its kreekin had (R93): an aspect that
  gives threat toward a player who comes within a distance (13 m in faery), only while its actor is
  within 3 m of home, clears it past 20 m from home, and sends him home, to within 2 m, whenever he
  has none. Today nothing but death or leaving play clears threat, so a foe follows the player for
  good, and no goal travels home, where the precinct placed him or the trial spawned him. A foe who
  loses his threat gives up his place, his count and his stand in the circle. Settled in the chunk:
  whether its distance replaces `CombatMoves`' `aggro_radius` or that one serves; and whether one
  walking home ignores a player beside him, as faery's did until he was back, or only one who does
  not strike him; and, if kreekin placed as scenery should not attack, whether they get exemplars of
  their own or a passive goal that overrides combat. On `Proto.Kreekin`. Proved in
  `plans/combat.py`: a kreekin led past the leash turns back, combat ends, and he stands at home
  again.
- **PAN256 Fight workbench.** One exchange, played over and over, to tune how it looks and sounds
  without setting up a fight. An editor mode, also opened straight from the command line, in the
  game rather than a tool of its own, since what is tuned is the game's crossfades, answers' timing,
  flinch, sounds and outlines. Two actors of any fighting species face each other at reach, spawned
  as the arena's trials spawn foes; each one's weapon is chosen, and the attack, which of its clips,
  and the defense, or none, so that no draw differs. It loops, or plays once, with sliders for speed
  and for time within the exchange if that proves easy; sounds start on time but keep their pitch.
  The skill, its clips' sounds and the flinch's style are edited beside it, heard and seen on the
  next pass. It answers I4 for the fighters. Proved in its own plan: a cut against a guard loops
  twice at half speed, the same clips each time.
- **PAN255 Foes sidestep.** A foe who shifts around the hero turns his side to them and walks, which
  looks reckless. Given a route's end facing, an actor going a short way sideways keeps that facing
  and steps across, as one backs up now. An actor moves only along its facing today, so its intent
  needs a direction of travel apart from it. The clips are the packs' `Walk_L_Loop` and
  `Walk_R_Loop` (D197), for the humanoid and the dabori. Settled in the chunk: how far off its
  facing, and how far away, an actor still steps sideways rather than turning; and what the reshari
  and kreekin play, who have no such clips. Proved in `plans/combat.py`: an engaged foe whose
  bearing shifts faces the player all the way to his new stand.
- **PAN248 A parry turns the blade.** A parried swing passes through the one who parried. As it
  connects, the attacker's clip stops and rebounds, played backward for a moment or faded to his
  stance, with a spark where the blades would meet, and the parry's clang, already in time with it.
  The blades will not touch exactly. A dodged blow plays out. Proved in `plans/combat.py`: a parried
  foe leaves his swing as it connects.
- **PAN261 Wind-up posture.** An experiment: a foe holds his attack's drawn-back pose while he
  counts, and strikes from it ([combat.md](combat.md), Wind-ups). Settled by the author's play:
  whether the pose reads at the camera's distance, and which clips need replacing. Kept or taken out
  in the same chunk.
- **PAN258 A wasted Dodge dims.** An experiment: while no blow would land during it, Dodge's icon
  alone dims, its slot as bright as ever, to say that it can be used but would gain nothing. It
  still works if pressed. Quieter than the gray of a slot with no occasion, or the bar would flash
  as blows come and go ([combat.md](combat.md), During an action). Settled by the author's play:
  whether it reads, whether it is still too busy, and whether Dodge becomes a button to press
  whenever it lights. Kept or taken out in the same chunk; if taken out, `forecast_blows` goes too.
- **PAN235 Potions.** *Needs:* PAN254a. The first healing ([combat.md](combat.md), Healing): one
  potion, drunk from its row in the inventory, or from a prepared slot for a price in beats. It is
  used up and leaves a status that heals by the tick (X147); a second potion replaces the first's.
  The status is the first buff, and brings the row of buffs beside the player's portrait
  ([portraits.md](portraits.md), Statuses). Proved in `plans/combat.py`: a potion drunk in a fight
  heals as beats pass, and not while they stand still. Food is X270, and sleep X243.
- **PAN241 Shoot.** *Needs:* PAN87, PAN182, PAN236c, I174. The hero's first ranged attack
  ([combat.md](combat.md), The bow): a prepared skill, dark while the ranged slot is empty, that
  brings out the bow, winds up, is interrupted by any blow taken undefended, and looses an arrow
  that flies to its target. The bow's draw clip plays in step with the archer's, the arrow held on
  the string until it is loosed, then a missile (PAN87). Its price and damage are first tried in the
  prototype, as an opener against two and three henchmen: it should be worth a slot, and not needed
  on every bar. Targeting at a distance is X257. Proved in `plans/combat.py`: a shot from afar
  lands, one with a foe striking is interrupted, and a Cut after it has the sword in hand.
- **PAN219 Fortune and fate.** D194's fortune group, dealt as the prototype dealt it, only cards
  whose triggers hold, each staying a few beats ([combat.md](combat.md), The action bar). It begins
  with one slot and two cards: the prototype's Clout, lit when a blow is a beat from landing, which
  starts its count over, and Send back, lit when a foe is waiting, which swaps him in for an engaged
  one. Playing it settles whether there are three slots, how the deck is built (a card for every
  moment is the proposal); D194, whose empty slots assume blind dealing, is revised to match. Fate's
  taking back an action is tried in the prototype first, whose bots already play on copies of the
  fight, and judged by the author's play, since bots make no impatient mistakes. If it is worth
  having, building it is a chunk of its own: the game must put back positions, animations and
  followers too. If not, its slot becomes a prepared one (D219).
- **PAN168 Combat simulator.** *Needs:* PAN219. The prototype's bots, one greedy and one searching a
  few beats ahead, over the game's own rules and skill assets, headless, reporting the health each
  fight costs a hero with too much to die, whose sum over a run of fights sets his health
  ([combat.md](combat.md), Healing), and how often each action is chosen and used (The action bar).
  The prototype serves until then, for basic combat and the first cards; this is for PAN170's
  talents, which it will not have. It also answers whether a mid-game or end-game fight can be won
  at all: the searching bot, the nearest thing to perfect play, fights it with a hero build meant
  for it, a named set of health, weapon and skills given directly, without waiting for X53's trees.
  Proved by the prototype's fight with two henchmen, whose result should come out about the same,
  and by the Dabori Forgesworn, who beat a starting hero and lose to a mid-game build.
- **PAN171 Henchman tactics.** *Needs:* PAN138a, PAN251. Combat strategy in goals, faery's weakest
  area: rush the player, shoot from a distance, or heal a comrade. Priorities stay fixed, so a band
  still wins over the bands below it; within a band a utility score decides, a formula computed from
  the situation (threat, range, health, what is ready), as dual utility (Kevin Dill, _Game AI Pro_)
  has it, priority the rank and utility the weight. `utility` is a node field as `when` is
  ([behavior.md](behavior.md), Format), read by whichever parent chooses: the root, among goals of
  one band, or `Choose`, a composite picking one child, as "kill the player" picks its tactic.
  `Random`'s constant `weight` is the same choice without the formulas. PAN138a builds the
  mechanism; what is left is combat's scores. A henchman's abilities are the hero's assets (D151),
  so the tactics choose among attack, wait and wind up.
  - One competing goal for each class of attack, "melee", "missile" and "area" at the coarsest, and
    the tactics narrow it to a skill. A goal for each skill is too fine: the choice that matters is
    whether to close or stand off, and code that predicts the fight should be able to weigh that. It
    replaces `draw_move`'s draw among whatever reaches.
  - The score is a memo, so it wakes goals only when it changes (R49), and a rival tactic takes over
    only when it leads by a margin, so close scores do not flap.
  - What a tactic costs to get into range for is part of its score, so the best one can change on
    the way: the bow at 10 m, the knife at 2 m. Distance changes every frame, so formulas read it in
    coarse bands with hysteresis, and a new tactic's route takes over from the old one's without
    stopping the actor.
  - Henchmen differ: the choice is weighted at random among the options near the best, the roll made
    natively as the actor chooses, from the seeded generator, since a reactive formula may not roll
    ([saga.md](saga.md), Formulas and effects). Temperament (prefers the bow, reckless) is config
    the formulas read, variety the author sets.
  - Coordination: a tactic scores lower when allies already hold it (two in melee, one healing), as
    _F.E.A.R._'s squads did, so the chosen tactic is state on its node that other actors' formulas
    read.
  - No foe can shoot or heal yet, so it is proved on the melee moves PAN251 gives each weapon: by
    `cargo test`, that the same situation and seed choose the same tactic, and one ally's choice
    lowers another's; and in the arena, by the author's play.
- **PAN269 Species' rhythms tried.** In the prototype, and no game code: foes with the beats of
  [species.md](species.md) and none of their traits, to learn how far timing alone tells species
  apart, by the author's play, and what damage makes each group cost what two henchmen do, by the
  searching bot. Then the two traits cheapest to try there: the dabori's armor and the war wasp's
  counted dodges, which the page's light feet nearly are. The numbers found go to species.md.
- **PAN266 More foes in the circle.** *Needs:* PAN269. Three reshari fit in the circle, where two
  henchmen do, each taking two thirds of a place (`CombatMoves`' `places`, 0.667), and four kreekin,
  each taking half of one. In the prototype a third henchman engaged cut the bot's wins from 80% to
  30% ([combat.md](combat.md), The circle), so each is weaker than a henchman to match, in health or
  in blows, tuned in play. Proved by the author's play of the Reshari Ambushers' trial and the
  kreekin's, and in `plans/species.py`: three reshari engaged at once.
- **PAN252 Reshari in combat.** *Needs:* PAN171, PAN251, PAN257, PAN266. Moves and tactics of the
  reshari's own, as [species.md](species.md) has them, in place of the henchmen's, with
  [foe-tricks.md](foe-tricks.md) to draw from for an elite. Proved on the Reshari Ambushers' trial.
- **PAN253 Dabori in combat.** *Needs:* PAN171, PAN251, PAN269. The same for the dabori, whose armor
  is the first interceptor to take off a fixed amount. Proved on the Dabori Forgesworn's trial.

PAN254, Kreekin in combat, in two parts: the venom, which needs no tactics, then the tactics.

- **PAN254a Venomous bite.** The kreekin's Bite poisons, as faery's did (`KreekinBiteAttack` in
  `packages/game/src/sim/skills.ts`), and the player sees that he is poisoned. The first status that
  harms, where statuses now only soften blows, and the first to outlast a fight.
  - Ticks, as [stats.md](stats.md), Statuses, has them: every status counts them, in combat and out.
    A status that harms has an amount and an interval in ticks. Slow poisons are not built.
  - To begin with, Bite deals 6 and then 1 a tick for 10 ticks, where it now deals 14.
  - Venom needs contact, so each defense says whether it keeps a blow off its user. Guard, a parry,
    and Dodge do, and a bite met by either does not poison.
  - A second bite starts the count again, and does not add to the first, whoever bit.
  - Venom can kill, after the fight as well as in it. Nothing cures it until there are potions
    (PAN235) or anti-venom (X258).
  - One row of debuffs beside the player's portrait ([portraits.md](portraits.md), Statuses), each
    with its icon, `icons/effects/poison.png` here, and the ticks left as a digit, as a recovering
    slot has. Guard and Dodge are over too soon to show. The row of buffs is PAN235's, and the
    target's debuffs PAN236c's.
  - Settled in the chunk: whether bare hands, which block with the arms, keep a bite off; and the
    icons' size, tuned by the author.
  - Proved by `cargo test`, and in `plans/species.py`'s kreekin stage: a bite taken poisons, one
    guarded does not, and the count goes on after the last kreekin falls.
- **PAN254b Kreekin tactics.** *Needs:* PAN171, PAN254a, PAN266. Tactics and any further abilities
  of the kreekin's own, settled with the author as the chunk starts. Candidates: they bite a hero
  not yet poisoned, then claw; and the venoms by color and the scout's call
  ([species.md](species.md)). Proved on the kreekin's trial.
- **PAN172 Followers fight.** *Needs:* PAN171. One follower, placed in the arena, fights by the same
  utility choice, as Dragon Age's party did: AI unless the player steps in. It commits to its next
  move a beat ahead and chooses again only when the move stops making sense (its target falls or
  leaves reach), as an enemy's wind-up commits. It is the first combatant not hostile, so
  disposition (X146) comes with it, and targeting it shows no action bar. With two to attack, a foe
  must choose, so what threat is gets designed here: faery's was an amount, which set whom a foe
  targeted, where ours is only whether a foe is after the player. A follower who travels with the
  party is X131's.
- **PAN173 Follower intent.** *Needs:* PAN172. A follower's committed move shows, so the player can
  plan around it ([combat.md](combat.md), Followers): a decal under its target with a symbol for the
  kind of move, an area move's whole footprint before it lands, and the follower turned to face its
  target, all quieter than an enemy's signals.

PAN170, Combat primitives, in lettered parts: the mechanisms talents are built from, each proved by
one talent asset and by an NPC able to choose it (D151), roughly in the order of what each opens and
how cheaply it can be tested. A talent's action is a skill asset ([combat.md](combat.md), How a
skill is built), given straight to an actor to test, and renamed and arranged into trees later
(X53). A talent's name comes from the author's pool ([talents.md](talents.md)), matched to the
mechanism, not taken with the mechanic the brainstorm gave it.

- **PAN170a First talent.** The talent asset, which grants a skill asset, prepared or fortune as the
  skill says, proved by a talent that needs nothing beyond damage, beats and a status.
- **PAN170b Morale.** *Needs:* PAN170a. The morale of the enemies waiting outside the circle: a
  henchman felled hard, or stared down, makes the rest hesitate or flee.
- **PAN170c Deferred damage.** *Needs:* PAN170a. Damage paid later, over beats or at once, as a debt
  on the target: an ally's spike spread out, or marks that land together. An interceptor (X149).
- **PAN170d Area states.** *Needs:* PAN170a. A shape (ring, cone, line, burst), a duration in beats,
  rule modifiers for whoever is inside, and a tell ([combat.md](combat.md), Areas). Proved by a ring
  that admits no third fighter; a mage's fire is the same primitive.
- **PAN170e Displacement and props.** *Needs:* PAN170a. Pushing, pulling and swapping places, and
  attacking with an adjacent prop ([combat.md](combat.md), Props).
- **PAN170f Wounds after combat.** *Needs:* PAN170a, PAN254a. A blow dismissed now lands as an
  injury once combat ends, a status with no count of ticks, needing rest or a healer.
- **PAN170g Beats given and taken.** *Needs:* PAN170a. An actor slowed or hastened by whole beats: a
  wind-up lengthened, an action that costs one less (D200 rules out a steady rate).
- **PAN170h Copied techniques.** *Needs:* PAN170a. A technique seen used becomes one the copier can
  use, for the rest of the fight.
- **PAN170i Pools.** *Needs:* PAN170a. A value, the triggers that fill and drain it, and what
  overflow and empty do. Pride in a bout (X230) needs one, and followers' (X182) may. An absorb is
  one, drawn on before health, and the hero's winds, a count (his Resolve), each give him one
  ([combat.md](combat.md), Conventions that are mechanics). Both are built here, once tried in the
  prototype, with the absorb's band in the gauge ([portraits.md](portraits.md), Health gauge).

## First playable

- **PAN199 Cutscenes.** *Needs:* PAN120i. [dialogue.md](dialogue.md)'s Cutscenes: the `scene` flag,
  the cast bound by label, directions as goal literals and host commands, passages, the cast's lanes
  taken and other actors' goals paused, skipping a line and the scene, settling, the checks, and
  `play_scene` and `talk`. The camera and fade commands a first scene needs, no more. Proved on
  faery's `start` (`los-data/meta/scenes.json`), converted: Ivy walks to the player and wakes them,
  then hands them to her conversation. faery's other scenes are not cutscenes: `start-dev` and
  `debug` are starting contents (PAN196), and `player-death` waits for death.
- **PAN246 Safe points.** Which nav points the player has visited, and which of them are safe to
  return to (R97). `NavPoint` gains `safe`, off by default, set in `world.locations.json` by hand
  until PAN28q. Every nav point can be visited, since the map shows more than the safe ones
  (PAN165): one is when the player, not the camera, comes within about 30 m of it in its realm.
  Visits are play state, a set of names and the last safe point visited, kept by a save (PAN82).
  - One lookup gives where to return: the nearest visited safe point in the realm, or else the last
    visited anywhere, or else, with none visited, where the game started the player.
  - A few points in the playground are marked safe, one near the arena; those in Holm are the
    author's to choose, its towns and villages first, where faery revived the player.
  - Proved by `cargo test`, for the lookup, and by one walk up to a point in `plans/actors.py`.
- **PAN233 Player death.** *Needs:* PAN246. The player's death, by a lost fight or by venom after
  one, ends as R97 has it, for a player alone: a short pause on the aftermath, a slow fade to black,
  and a fade in on the player getting up, with a new player's health and no status left, at the safe
  point PAN246 finds. The black holds until the ground there has loaded, and is where the first
  death's cutscene will go (X241). The fade is a host command, which PAN199 reuses. The rest of R97
  is X241.
  - Settled first: how testing a fight stays as quick as it is now, with the player lying where they
    fell and F5 starting the fight over.
  - Proved in `plans/combat.py`: a lost fight returns the player to the visited safe point, not to a
    nearer one never seen.
- **PAN6 Up in Arms.** *Needs:* PAN79, PAN120p, PAN120q, PAN125b, PAN143, PAN198, PAN233. The first
  playable: the "Up in Arms" quest, end to end. Its steps and what each needs are in
  [goals.md](goals.md). Its quest phases Sergeant Stone and the Crimson Watch, so it builds on
  presence (D123), with both latches: an actor appears and disappears only out of view, whether its
  presence changes or its precinct is evicted ([instances.md](instances.md), Actors far from home).
  Revises R10, which latches only disappearing.

## Performance

Improvement, not only holding the line. On `Falryn` the frame is the render thread's own work, not
drawing; on `Aerdra` it is the GPU's ([notes.md](notes.md), the cost surveys and the entries after
them). Lower settings for weaker machines are X54, what is Bevy's to fix X169, the executor choice
X212.

- **PAN112 Entity budget.** The playground's mine entrance holds about 37,500 entities, 15,600 of
  them meshes, and every camera checks each mesh's visibility, so a portal pays for them again
  ([notes.md](notes.md), a portal's cost), 2.9 ms a frame on `Aerdra`. Flora is most of them: a tree
  is about seven entities (its scene root, a node and a mesh each for bark and leaves, and outline
  children), and about 3,800 trees and shrubs were loaded; outline children are 5,900 more. Most are
  in hidden parcels: at game zoom the view is about 28 m about the viewpoint, while D101 keeps up to
  64 parcels of the simulated precincts loaded and D19's cache up to 128. PAN203's survey hid
  things, and a hidden entity still costs its transforms, visibility checks and extraction, which
  only despawning measures: despawning the townsfolk's 98 actors saved 3.5 ms on `Aerdra`, where
  hiding them or stopping their animation saved nothing.

  First, on both machines: two `plans/ablate.py` experiments, flora despawned in hidden parcels and
  all flora despawned, each respawned after; a profile at townsfolk of where the actors' 3.5 ms
  goes; and the census of parcels shown and hidden and flora per parcel. Then, only as far as those
  justify, in order: a parcel's ground, water and flora spawned only while it is shown (D20), its
  colliders still built for every loaded parcel, so simulation and actors' footing (D67) do not
  change; trees spawned as their meshes, without the glTF scene's root and nodes, which also makes
  spawning on show cheaper; flora cut off finer than a parcel, at the view plus D20's shadow sweep,
  with a margin and a per-frame spawn budget so a band spawns ahead of the camera; flora instanced,
  an entity per parcel, model and part; or outlines drawn by a pass of their own rather than as
  child entities. The last two are structural, proposed before code. The actors' remedy comes from
  their profile.

  Also: flora shadows cast by simpler stand-ins. Flora casting no shadow at all bounds the win: on
  `Aerdra`, whose frame is the GPU's, 1.3 ms at forest, 0.8 at trees and 2.6 at the portal; on
  `Falryn` 0.1 ([notes.md](notes.md), the cost survey). The stand-ins keep a canopy's dappled,
  crisp-edged shadow, not a blob, and drop the alpha test: arbor_day generates each leaf card from
  its sprig's layout (`generator/leaf.rs`), so it can also emit, per card, the leaves' outlines
  without serration, flattened to opaque polygons on the card's plane, with the bark decimated. That
  trades the card's two triangles for a few dozen, against a shadow pass with no texture reads or
  discards, which keeps early depth testing; measured, not assumed. Render layers make a stand-in
  cast without being drawn, since a directional light takes as casters the meshes sharing its
  layers, not the camera's (`check_dir_light_mesh_visibility`): the sun on layers 0 and 1, the
  camera on 0, the stand-in on 1, the model `NotShadowCaster`. Checked first: whether a light's
  layers also limit which meshes it lights. A stand-in per tree adds back the entities it saves, so
  it pays merged per parcel, with the instancing above.

- **PAN245 Precincts let go.** Zooming all the way out and back in leaves the frame rate low for the
  rest of the session, and the game slow to quit (seen by the author). The likely cause, only by
  reading: `PrecinctCache` holds 128 precincts, which few sessions reach, so what a wide view loads
  stays, a town's fixtures and actors with it, and nothing hides a precinct out of view as D20 hides
  a parcel. Measured first: the frame time and the entities at game zoom, before and after a visit
  to the widest, and the time to quit after each, which says whether quitting has the same cause.
  Then a far smaller cache, and precincts still loaded but in no camera's view hidden, with a height
  allowance for scenery taller than D20's 4 m. PAN112's budget is for parcels' flora.
- **PAN151 Retained physics gizmos.** F3's cost grows with everything the session has loaded: each
  frame, rapier's `debug_render` turns every collider in the realm into immediate-mode lines, and
  scenery colliders are drawn for every loaded precinct, shown or not (`debug_views.rs`). In
  `plans/smoke.py` on battery, F3 frames ran 21 to 28 ms, and about 3 FPS after a visit to the stick
  village. Retained gizmos (`GizmoAsset`, `Gizmo`) instead, built once per parcel or precinct from
  rapier's lines grouped by owner, as the owner's child, so a hidden owner hides its lines and F3
  and the group checkboxes only switch visibility; actors' capsules stay immediate. Checked first:
  whether retained gizmos are frustum-culled or only follow `Visibility`.

## Plans

PAN216, Plans on Aerdra, in two parts, one for each machine: plans run on the other laptop,
commanded from the Mac, so that the author can use the Mac meanwhile. Screenshots need the game's
window in front and `perf.py` a quiet machine, so a run on the Mac, even with PAN117, would still
hold it.

- **PAN216a Aerdra ready for plans.** Done on Aerdra. It stays awake, its display on and unlocked,
  while plugged in with the lid open: GNOME's `sleep-inactive-ac-type` `nothing`, `idle-delay` 0 and
  `lock-enabled` false. It takes SSH from the Mac by key. The driver, Rust and the build's packages
  are there, and the author stays logged in to the desktop, whose session the game's window needs.
  Proved by one plan started over SSH, with the desktop session's environment (`WAYLAND_DISPLAY`,
  `XDG_RUNTIME_DIR`, `DBUS_SESSION_BUS_ADDRESS`), whose screenshots are not empty.
- **PAN216b Plans sent from the Mac.** *Needs:* PAN216a. Done on the Mac. A script in `scripts/`,
  with its allow rule, that takes the driver's arguments: it syncs the working tree, uncommitted
  changes included, to a directory on Aerdra kept for this, apart from any checkout there; runs the
  driver; and copies back the reports, logs, screenshots and any new line of `docs/perf.csv`, which
  must still name the right commit. It exits as the driver did. `AGENTS.md`'s Verify then says which
  runs go to Aerdra and which stay on the Mac: Aerdra draws through Vulkan and Wayland, not Metal,
  and its frame is the GPU's, so a run on the Mac now and then still checks Metal and keeps
  `Falryn`'s line in `perf.csv` going.
- **PAN117 Hands-off runs.** In `../bevy_remote_driver`, so that the author can keep working while a
  plan runs. First, the pointer. Plans inject `CursorMoved` messages (`plans/_panoply_driver.py`,
  `move_pointer`), and the real mouse over the window overwrites them. The candidate is for the
  driver to turn the window's cursor hit-test off (`CursorOptions`' `hit_test`) for the run, so the
  real mouse passes through to the window behind and only injected messages reach picking. Try it on
  macOS first, and check what keys typed while the window has focus do. Second, the screen:
  `caffeinate -i` stops only idle system sleep, so the driver starts `caffeinate -d -w <game pid>`
  on macOS to keep the display awake for the game's life, and an equivalent (`systemd-inhibit`) on
  Aerdra.
- **PAN158 Hitch log per plan.** `plans/scroll.py` turns on the hitch log by setting
  `PANOPLY_HITCH_LOG` in `os.environ` when it is imported, and a directory run imports every plan
  into one process, so each plan after it logs hitches too. Set it only for `scroll.py`'s own
  launch, if the driver takes a per-plan environment, or for every plan.
- **PAN189 Clean plan logs.** Every plan's `app.log` without an ERROR line, before the driver's
  chunk 47 fails a plan on any that no step of the plan expects. Bevy colours the log, so search it
  with the colour stripped. On 2026-12-07, `realm.py` logged 4 and `scenery.py` 3, all
  `bevy_asset::server: Path not found`, for files the plans delete (`plan-realm.realm.json` and its
  terrain map, the `p002-p002` precinct). Each error is either the game's to fix, as loading an
  asset it has just deleted would be, or the plan's own doing, which gets chunk 47's `expect_error`
  step where the plan provokes it. Every plan runs once to find the rest. WARN lines are left as
  they are.

## Technical debt

Code that works but stands in the way: a pattern the rest of the code has moved past, or a
workaround for what should be fixed at its cause. Each is taken when its area is next touched, or
sooner when it bites.

- **PAN103 Tools on picking events.** The editor's world tools read the mouse by polling
  `PointerState`, which passes by picking's routing: what a widget or dialog in front of the view
  does with a press does not reach them. So closing a dialog by clicking outside it, which despawns
  the barrier the press landed on, reads as a press in the view, and starts a wall stroke or a
  placement (selection mode had the same until PAN88 moved it to events). Move the wall tool
  (`wall_tool.rs`), the placement gesture of the fixture and actor tools (`placement.rs`) and the
  terrain brushes (`terrain_cursor.rs`) to picking backends and `Pointer<Press>`, `Pointer<Drag>`
  and `Pointer<DragEnd>` observers, as terrain mode's parcel selection and selection mode take
  theirs (`parcel_selection.rs`, `instance_selection.rs`). Each gesture spans frames, press to
  release, and Escape cancels one mid-drag. And the click observers that handle a click without
  consuming it, which D94 asks of them, do: `select_parcel` (`parcel_selection.rs`), and the
  chooser's and the model picker's rows (`chooser.rs`, `model_picker.rs`).
- **PAN145 Actors stored as scenery is.** A precinct stores each actor as a map with named fields,
  its exemplar's path written out in full (`actor_instance.rs`), where scenery is a tuple naming its
  exemplar by index into `scenery_types`. Actors become tuples too,
  `[type, facing, position, id, aspects?]`, the type an index into an `actor_types` table of paths,
  its label in the id as scenery's is. Still paths, not handles, so a missing exemplar cannot hold
  up the load. Every precinct is rewritten once: a loader that reads both forms, then each saved
  through `to_bytes`, as `tests/round_trip.rs` loads them all; then the old form's reader goes.
  `aspect_keys.rs` reads the new form. Aspect keys stay strings: most instances have no aspects.
- **PAN91 One reload per save.** An edit made just after saving can be lost: the save barrier
  (`update_save_barrier`, `unsaved.rs`) lifts on the saved file's first reload, and one save can
  bring a second, which replaces the exemplars with the file as saved. Seen in `plans/smoke.py`'s
  `slots_property` (an undo after the save, then a reload, then a save with nothing to write); its
  log showed a lone "Reloaded exemplars/characters.exem.json" after the save, then "Reloading folder
  exemplars" with another. Likely cause, unconfirmed: the catalogs load as a folder and as files, so
  a save fires a file reload and a folder reload. Read in Bevy's source how a folder reload treats a
  file already loaded; then make a save cause one reload, or have the barrier wait for every reload
  it causes.
- **PAN101 Changes on disk, by notice.** The watcher reloads every change in a source as it arrives
  (`reload_path` in `bevy_asset`'s server), with no veto per asset. So the editor waits out the echo
  of its own saves with a barrier and a timeout, a reload replaces unsaved edits without a word, and
  a change made outside (a checkout, a converter run) is applied file by file in whatever order the
  watcher reports, though a save or a checkout is several files with no transaction. The shape, as
  VS Code does it: a watcher of Panoply's own on the default source (`AssetSourceBuilder` takes one;
  unconfirmed that it can wrap Bevy's file watcher), passing on only the events the editor lets
  through. A save keeps the hash of the bytes it wrote; an event whose file hashes the same is the
  save's echo, and is dropped, so a save is done when its files hold its bytes, a check rather than
  a timeout. Only the file an event names is hashed, and a reload reads it anyway. The other events
  for the editor's assets (precincts and their indices, catalogs, terrain maps, nav points, the
  instance index) are gathered into a notice, "4 files changed on disk", whose Reload reloads them
  together once the person, who knows when the checkout is done, says so; one with unsaved edits
  says so, and keeping the edits lets the next save overwrite the file. Assets another app makes
  (models from Blender, shaders, textures) stay reloaded as they change. It would end the save
  barrier, a late reload undoing edits made since the save, and likely PAN91's second one, and two
  symptoms of the echo: in `plans/smoke.py` a catalog written back by the plan reloaded 0.11 s after
  the next save, the barrier took it for that save's reload, and the real one then overwrote the
  undo that followed (`saved_diff`, PAN94's runs); and each catalog save respawns the models of
  every element of that catalog (`rebuild_changed_se_aspects`, `spawn_se_models`), so the walls in
  view vanish for a few frames. Propose before code, settling: whether a source's watcher can be
  wrapped; plans restoring files, which then arrive as outside changes; and external ids written
  into memory at save rather than arriving with the reload (D88). The alternative: a second source
  over `assets/` with no watcher for the editor's assets, an outside change then needing a restart
  or a reload command, whose cost is paths that cross sources (precincts name exemplars as plain
  paths, catalogs extend relative to themselves). An upstream one: the asset server skipping the
  reload of a file it wrote through its own `AssetWriter`
  ([bevy#26572](https://github.com/bevyengine/bevy/issues/26572)); check it first.

## Sweeps

Passes over a whole document or module, a unit at a time, each unit small enough for one session.

- **PAN15 Design out of decisions.** Many decisions carry design (how it works now) beside their
  reason, so it is found only by date. Move each decision's design into the section of the design
  doc that owns its subject, leaving the decision its choice, its reason, what was given up and what
  reversing it would break, and a citation of that section. A principle found split across files
  gets one owner, stated whole, which the others cite. An area with no design doc (physics, loading,
  plans: D10, D35 and D38 most) gets one with its first unit. One design doc per unit, each a
  lettered part. Exemplars.md landed as PAN15a; decisions left for the docs that own them:
  [saga.md](saga.md) (D105, D113, D116, D117, D120), [items.md](items.md) (D174),
  [behavior.md](behavior.md) (D86, D123, D172), and an editor doc, which none yet is (D78, D128).
- **PAN131 faery destinations.** Every faery module gets a destination in a Destinations section of
  [faery.md](faery.md): the chunk or deferral that carries it, a new one-line deferral with a gate,
  or dropped with a reason. Gaps get gates, not designs; each is designed when its gate comes, as
  combat was for PAN111a. Units, a session or less each: `game`, `game-ui`, the engine's game side
  (`quests`, `dialogue`, `items`, `skills`, `stats`, `player`, `behaviors`, `audio`), then `design/`
  and the root `TODO.md`. `local_sweep.py` reads each file, its claims checked at the source. faery
  is frozen, so one pass is final, and nothing checks it but `xref.py`. Seen from file names alone:
  `sim/`, `ParticleDamage`, `PlayerDeath`, the HUD's `HealthGauge`, `PlanPreview` and `BuffGrid`;
  `stairs`, `encounter.ts`, `FollowerTeleport`, `OceanSounds`; `work.ts`, the `Sleep`, `Sit` and
  `Converse` goals, `parking.ts`, nameplates, portraits; `CutSceneSystem`, `pronouns.ts`; the shop,
  and the character menu's inventory and quest panels.
- **PAN195 Crates by concept.** *Needs:* PAN6. D176 applied to the crates there are, and
  [goals.md](goals.md)'s data over code asked of the whole engine, in two stages. First, a crate at
  a time, a session or less each: its types mapped to the concept they belong to, what sits with its
  first user rather than its concept listed; and the same questions of every crate: the names,
  enums, constants and string matches an author would want to vary, the registries and catalogs it
  builds, what it reads from assets and what it builds in Rust. A script lists the mechanical part
  (string literals in `match` arms, `const` tables, enums whose variants are content), and
  `local_sweep.py` reads for the rest. Second, the summaries together: moves to each type's concept,
  in order, each mechanical once agreed; and what moves to data, in order, each routed to a chunk or
  a deferral. The summaries are working files; only the proposals land. Gated before content grows
  past the first playable, since a move to data costs by the content written against what it
  replaces. First candidate for a move: reading, whose `Writing`, `Readable`, `read` command and
  reader screen sit in `panoply_scenery` and `panoply_game_ui` beside PAN78's documents, though
  books and notes are carried too.
