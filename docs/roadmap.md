# Roadmap

Work not done, as chunks. What has landed is in [changelog.md](changelog.md), why things are as
they are in [decisions.md](decisions.md), work put off until an event in
[deferred.md](deferred.md), and findings not yet routed in [issues.md](issues.md).

A chunk's id, `PAN<n>`, is permanent: taken from the counter below and never reused, and named in
its commit subjects. Code waiting for a chunk is marked `TODO(PAN<n>)`, or `TODO(X<n>)` for a
deferral. Uncompiled code kept as reference until a chunk replaces it is marked
`REFERENCE(PAN<n>)`. When a chunk lands, its entry here is deleted and a line added to the
changelog.

**Next: PAN204.**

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
  terrain cursor (`terrain_cursor.rs`). They edit the contour, so every parcel that uses it changes:
  the contours table becomes saveable here (`terrain/terrain_contour_undo.rs`).
- **PAN38e Flora drawing.** Draw trees, shrubs and herbs into the contour, and erase them, with a
  cursor around the cell under the pointer (the Quill editor's `DecalRectCursor`,
  `ui/overlays/terrain_cursor.rs`, and `terrain_pick_pos`), which the flora tools lack today.
- **PAN142 Contour catalog.** *Needs:* PAN38d. Create, delete, group and order contours in the
  contour list (`contour_chooser.rs`; faery's + − ▲ ▼, `terrain.png`), saved to
  `terrain.groups.json` and the contours table. A new or edited contour's thumbnail re-renders
  alone, where today any change to the table re-renders them all.
- **PAN40 Water and biome.** In terrain mode, buttons that toggle whether the selected plot is water
  or terrain, and a selector for the current parcel's biome (faery's `PlotEditPanel.tsx`,
  `terrain.png`).
- **PAN80 Biome blend sliders.** Biome blend properties as data, with sliders: move
  `BiomeSurfaceAttrs` out of the constants in `ground_material.rs` into `terrain.biomes.json`,
  reflectable and live-editable, so a surface's transition can be tuned by eye. The file lists
  biomes, several sharing a surface (the meadows), and the properties are per surface, so where they
  sit in it is to be decided. `blend_var` sets how much of a parcel the transition spans and the gap
  between `blend_t0` and `blend_t1` the sharpness of a clump's border; separate fields for the two
  would suit sliders better.

## Water

PAN85, Water currents, for rivers, in lettered parts; partly built. Flow cannot move vertices, which
would stretch or compress where a current meets still water. Instead the fragment shader mixes noise
layers, each scrolling in its own direction (`FRAGMENT_WAVES` in `water.wesl`: four directions, +x,
+z, -x, -z, three frequencies each), and the current vector varies each layer's amplitude: still
water weights all directions equally (standing chop), and a current boosts the layers that agree
with it, e.g. a base weight plus `max(0, dot(direction, current))`. Normalizing by the total weight,
as the loop already does, keeps ripple strength even across the boundary. The current is the water
mesh's `depth_motion.yz` (written as zero in `water_mesh.rs`; `.x` is depth); the unused `motion`
variable and the commented strength gate in the loop are the start. The ripples are the only carrier
of flow, so water shading changes (X11) must keep them readable as moving bumps.

- **PAN81 Surface tuning.** Live tuning of surface looks: a reflected resource (like `Sunlight` and
  `HemisphereLight`) holding the water's look (water and sky colors, sky scale and weight, alpha,
  chop, glint) and the seabed tint, copied into the materials on change, with sliders in the editor
  panel, in a sub-mode (e.g. of terrain or realm). Tuning water (X11) one rebuild and screenshot at
  a time was slow; shaders now hot-reload (D32), but uniforms set from Rust do not.
- **PAN85a Current shading.** The effect, on test data: `water_mesh.rs` writes currents from a test
  function of position into `depth_motion.yz` (a straight channel, a bend, and a still edge), judged
  by eye in motion at a plan spot. With four axis directions, a diagonal current may read as two
  crossing patterns; six or eight directions would cover angles better, at more texture samples (now
  12); how many is settled here.
- **PAN85b Currents mode.** *Needs:* PAN85a. An editor mode for drawing river currents, saved with
  the terrain data. Where they live is decided here: a contour is shared by every parcel that uses
  it, so a river crossing parcels likely needs data per parcel or per realm map, not per contour.
- **PAN85c Currents in the water.** *Needs:* PAN85b. `water_mesh.rs` reads PAN85b's currents in
  place of the test function, and a water mesh rebuilds when they are edited.

## Scenery

A chunk that adds a mode or a tool starts from faery's design for it ([faery.md](faery.md), Editor,
its tool survey and screenshots), each chunk naming its faery source; then from what Blender does,
scoped down. Scenery mode's overlays (faery's grid, floor cutaway, colliders, marks and portals) are
`panoply_overlays` shapes in `mode_overlays.rs`. `src/editor`, written for the Quill editor, is
reference (`REFERENCE(PAN95)`): each chunk that replaces a part of it deletes that part.

- **PAN95 Place floors**, on PAN94's saving and PAN74a's floor entries: floors drawn on the current
  tier, with the floor tool's shapes (`TODO(PAN95)` in `scenery_panel.rs`). With the floor tool's
  options, each tool's panel becomes its own: its `construct` emits its options row and its list, as
  faery's modes were each a component, and `show_tool_options`, which shows the wall toolbar and
  moves the list's grid row from outside, goes.
- **PAN98 Paint terrain effects**, on PAN94's saving and PAN74b's entries: the terrain effect tool
  (`SceneryTool::DrawTerrainFx`) painting effects into the precinct.
- **PAN77 Scenery rect selection.** The RectSelect tool, whose button does nothing yet: drag out a
  rect on the current tier of the precinct under the pointer, snapped to the wall snap size, drawn
  as an overlay and kept as the scenery selection with its precinct. As faery's
  `editor/src/tools/SelectSceneryRectTool.ts`, where a drag that began on the same precinct grew the
  rect to include it.
- **PAN130 Picking colliderless scenery**, on PAN88's picking. Selection mode cannot pick an element
  whose exemplar has no solid or marker collider: about three dozen walls, mostly roofs, skirts and
  gables (`CottageWallSkirt`, `TiledRoof`, `SepiaBrickWallGable`). Bevy's mesh picking backend,
  `MeshPickingPlugin` with `require_markers`, picks them by their triangles: such an element gets
  `Propagate(Pickable)`, and the primary camera `MeshPickingCamera` only in `SelectInstance`, so
  nothing else is tested and play is untouched. Its hits fall on the model's meshes, which a click
  bubbles up from to the element; the hover outline walks up to its instance too. Picking sorts both
  backends' hits by depth, so nothing is picked through a wall. A decision beside D93: markers stay
  the handle of what is invisible, meshes pick what is visible and has no collider.

- **PAN76b Cutaway editing.** *Needs:* PAN77. On its selection, adding, removing and resizing a
  tier's cutaway rects, each edit undoable and marking the precinct unsaved, and a Show menu item
  drawing them, as faery's Cutaway Rects did ([faery.md](faery.md), Editor). How faery's
  `SelectSceneryRectTool` made a rect into a cutaway is read in the chunk.
- **PAN133 Instance labels.** A Show menu item drawing each labelled wall and fixture's label above
  it in the selected precinct, as faery's Show Instance IDs did (`SceneryInstanceIdsOverlay.tsx`): a
  UI text node a label, placed each frame by `Camera::world_to_viewport`, hidden behind the camera.
  The placing is the foundation the game's nameplates use too (X78), so it is a crate's, not the
  editor's: a UI node anchored to a world entity, above it or beside it, that neither lags nor
  jitters as the camera or the entity moves. That takes reading the frame's order in the locked
  Bevy: the node placed after both transforms are final, and before UI layout reads it.
- **PAN157 Corner roof colliders.** The cottage's corner roof tiles (`CottageRoofShinglesConvex`,
  `...Concave`) each collide as one straight tile's ramp, shifted 0.5 m along the ridge, as in
  faery, while their models span 2.5 m both ways. A valley is the union of two ramps, so two
  descriptors fit it; a hip is their intersection, which no descriptor shape makes, so it needs a
  shape of its own or a hull. PAN3j fixed the same copied ramp on the 2- and 3-wide tiles.
- **PAN162 Marble palace doors.** `MarbleWallDoor`, `MarbleWallUpperDoor` and
  `MarbleWallDoubleDoors` get a door collider per leaf, following its node, `ManualDoor`, and
  `SceneryAnimations` from `marble-palace.glb`'s `DoorCmpAction`, `DoorCmpUpperAction` and
  `DoorCmpDoubleLeftAction`/`...RightAction` (0.833 s each), as the cottage door has them. faery may
  never have made them work, so the leaves' sizes, hinges and node names come from the model.
  Checked by eye, then in `plans/actors.py` if the palace is in reach of its checks.

## Review

The engine's design, seen whole, and what follows from it.

- **PAN109 Engine review.** A de novo review of the engine's design: about 50,000 lines of Rust,
  which fit no one context, so map, then reduce. The map is distillation by a cheap model, file by
  file, as `local_sweep.py` does now: a fixed set of factual questions (what a file defines, the
  systems it runs and where they are scheduled, the components, resources and events it reads and
  writes, what it cites from the ledgers), answered with line citations and never judgments, since a
  weaker model drifts and invents sooner. It gains a DeepSeek backend beside Ollama's, the author's
  choice over a week of Claude's tokens; sending the source to a hosted API is the author's to
  approve, and a local DeepSeek through Ollama is the other way. A checker, `sweep_check.py`, tests
  each citation mechanically: the lines exist and hold the identifier the claim names, so drift is
  caught before anything builds on it. Then Claude reduces: per crate, a brief from its files'
  answers (responsibilities, data flow, public surface, dependencies, where it disagrees with the
  decisions it cites, and what looks accidental: duplication, faery-shaped structure, D23, dead
  ends); then one pass over the briefs with the ledgers and design docs, for what no crate shows
  alone: layering, which code owns which fact, identity and lifetime, systems' order across crates.
  Findings go to [issues.md](issues.md) for the author to route; any acted on is read at the source
  first.

## Aspects

What an aspect is, and how an instance overrides its exemplar's, for behavior and for the scripted
aspects that mechanisms, containers and signs are built on.

PAN104, Scripted aspects, in lettered parts: an aspect declared in a SAGA script, as faery's
scripted aspects were, with fields and hooks. Precedents for its field kinds: Unreal's
`EditDefaultsOnly` and `EditInstanceOnly`, Verse's `@editable`, Svelte's `$props`, `$state` and
`$derived`, Verilog's `parameter`, `reg` and `assign`.

- **PAN104d Hooks.** An aspect's hooks are not methods but a fixed set of reactive callbacks the
  engine knows, written `on <name>(...)` and checked by name against a table the host registers, as
  an interaction's fields are (D120), so a misspelled hook is an error. The first fires when a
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
where each is: from the bottom, the combat action bar (PAN111e), the interaction prompt, and the
remark line. Out of combat the bar's slot stays empty. A remark's card is centered and wide. A
conversation takes the whole stack, its actor's card narrower, left of the options.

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
- **PAN167 Map generator.** A tool that draws a realm's map image offline from its precincts, as
  faery's `genmap-cli` drew `holm-overland.map.png` from faery's map data, which Panoply no longer
  has; the image's colours are then remapped for an antique look. Its language is proposed in the
  chunk. Checked by eye against faery's image of `holm-overland`.
- **PAN165 Map dialog.** *Needs:* PAN167. The map, opened from play with M and closed by M or
  Escape, as faery's `MapDialog.tsx`: the realm's image (PAN167) scrolled to the player, a marker
  for the player, and each nav point with an `icon` drawn at its place (faery's village, town, keep,
  cave, ruin and camp, in `game-ui/src/icons/map-icons/`). Each realm names its map, so realms can
  differ; `holm-underground` names `holm-overland`'s, as faery's did, and a realm naming none has no
  map. Travel from the map is X56.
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
  keyboard's in `PlayerControl` (`panoply_actors/src/lib.rs`): the left stick walks and turns,
  `Stick` with a radial dead zone in place of `AxisButtons`, a shoulder or stick press is Fast, and
  `South` interacts, or bevy_action_map's accept role if its chunk 191 has landed, so a Nintendo pad
  interacts on its A. The free camera (`ViewpointControl`) and the editor stay keyboard-only. The
  interaction prompt (`update_interaction_key` in `actor_probe.rs`) asks with `PromptScope::ANY` and
  shows the first binding, so it always says E: here it shows the control of the device family used
  last, in the pad's own words ("A", "Cross"), switching as the player does. Whether the paired pad
  reports a brand the crate recognizes over Bluetooth is checked and, if not, noted. Proved in
  `plans/actors.py` with the driver's virtual gamepad: the stick walks the player, the prompt
  changes to the pad's label once the pad is used, and the pad's button opens the chest.

## Interaction

- **PAN125 Presence, idle and derived fields.** D123's two native aspects, each embedding a formula,
  and their first source of logic longer than a line: `Presence { when }`, read by the native
  present component (D105) in place of the conditions D106 combined, and `Idle { clip }`, naming a
  clip from `ClipNames` that standing plays in place of D48's chain, which stays the fallback.
  Proved with an actor whose `Idle` switches clips on a scripted aspect's `derived` field, and one
  whose `Presence` follows a global, since quests do not exist yet; the latch is PAN6's. Checked in
  `plans/actors.py`.
  - A scripted aspect's `derived` field (`derived staggering: bool = hurt > 0.6`) is a formula
    recomputed as what it reads changes, a cell per attached aspect (PAN105), named bare inside its
    aspect and read through its accessor, never stored or saved. It writes nothing, so it needs no
    queue of later passes. PAN79's gates, PAN106's `open` and X123's exported quest signals are its
    later customers.
- **PAN79a Plate and spears.** *Needs:* PAN116. The first mechanism, from faery's `spearTrap2` and
  `pressurePlate` (`game/src/behaviors/playground.ts`, `game/src/aspects/mechanisms.ts`). The
  puzzle: the spears are down only while something stands on the plate, so the player must get a
  follower or a weight onto it to pass.
  - A native sensor on the `PressurePlate`'s sensor collider, whose config names the collision
    layers it senses (actors only, as faery's `canSense` sensed), and from whose contacts physics
    writes `SensorState { active }`. Physics reports and scripts read: nothing calls a script from
    the physics step, so faery's per-pair `canSense` has no counterpart.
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
    to use as a weight (X140). No relay, and no damage until actors have health (PAN111). Where it
    is placed is decided in the chunk.
- **PAN79 Mechanisms.** *Needs:* PAN71, PAN79a, PAN104d. The stock elements puzzles are built from,
  and how they are wired together, on SAGA's cells and reactions (PAN105) and scripted aspects.
  faery had doors, push and toggle buttons, pressure plates, remotely controlled openables,
  automatic doors, spear traps and fireball traps (whose fixed period, PAN87, becomes scripted: when
  a trap fires), wired by reactive formulas so that elaborate puzzles combine simple parts
  ([faery.md](faery.md), How far faery got; the aspects the converter dropped are under Migration
  scripts). The first sensor collider is the `PressurePlate` wall tile's (`wall-tiles.exem.json`).
  Which collision layers a sensor senses is native config, since physics reads it; a finer filter is
  a formula over the sensor's occupants (a heavy enough object on a plate), once a puzzle needs one
  (X140). Beside them: triggers (a circle or rectangle the player enters), encounter zones, waymarks
  for scripted NPC events, and patrol paths, fixtures that goals name ([behavior.md](behavior.md),
  Format). One element signals another through cells, a formula over the other's state, wherever a
  formula can say it, and through an event only where none can: engines built on events, such as the
  Creation Kit, tangle when several signals must be correlated. Which parts are native aspects and
  which are SAGA is to decide. A door that only a mechanism opens is a `Door` with no scripted
  aspect, so nothing offers Open, and the mechanism's effect opens it by writing its `door.open`.
  Elements are wired by D122's signal bindings, each held by the sink and filled two ways, never by
  typing: by picking in the world, or from a popup listing instances to browse, with a filter, as
  PAN35's chooser does. The popup lists the labelled instances in the index, across the game, and
  the loaded precincts' unlabelled keyed instances by exemplar and place. A bound instance gets a
  key (D87). The editor draws a selected sink's wires, and a selected source's from the reverse
  index (D122), and lists the bindings that name a selected instance; copying a trap with its source
  binds the copy to the copied source. Hovering or focusing a binding's row highlights its wire: the
  row, a binding's own kind as `ExemplarRef`'s is, names its source, and its picking observers and
  `InputFocus` set the wire that is drawn highlighted. Logic over several signals is a gate, a
  placed instance with a native visualization aspect giving its gizmo in the editor (icon, shape,
  color) and a scripted logic aspect whose inputs are bindings and whose output is a signal. faery's
  `triggerGroup`, plates carpeting an area acting as one, is `SignalInputs` set to any; each plate
  still depresses under whatever is on it. Precedents: Planet's Edge's logic tiles beyond the map's
  edge, Source's `logic_relay`, and Unreal's placed Blueprint actors with picked references. A
  precinct is named by its realm and coordinates, and is like a module: its walls and fixtures that
  others can refer to are its exports, by key ([instances.md](instances.md), Ids). A reference into
  a precinct that is not loaded suspends the formula reading it ([saga.md](saga.md), Values).
  faery's notes, of unknown currency, and likely to differ from what Panoply builds: in
  `design/Scripting.md`, a reference syntax, an `Instance` observable that is null while its target
  is not loaded, a `StructureRefNode` watching structures load and unload, and global variables or
  lazily loaded scope objects for long-range wiring; global references by realm and coordinates in
  `design/scripting/predicates.md`; animated instances (moving parts) kept apart from static
  instancing in `engine/src/models/InstancedModels.ts`. The first gate is PAN79a's trap's second
  part, which faery never built: once past the spears, the player throws a switch that locks them
  down, so the follower on the plate can rejoin the party; the trap is then open while the plate is
  pressed or the switch is on, logic across three entities. Then PAN6's door opened by a button
  ([goals.md](goals.md), step 4).
- **PAN181 Town doors.** *Needs:* PAN104d. `TownDoor`, a third scripted door beside `ManualDoor` and
  PAN104d's `SelfClosingDoor`, requiring `Door`: it shuts itself once the player has been farther
  than some distance for some seconds (`proximity` and a deadline), as though someone closed it, so
  a town the player explores does not fill with doors left open. Out of sight would read better than
  far away, but needs a visibility test from the camera. NPCs closing doors behind them (PAN16j)
  cover only the doors their routes pass.

PAN78, Signs and books, in lettered parts: things to read. The frames are in `assets/modals/books/`
and the first documents in `assets/documents/`. A carried book is `Readable`, and is read from the
inventory, as a document on scenery is read off a lectern, a notice board or a table.

- **PAN78b Documents.** The text is a Markdown file (D143, `*.doc.md` in `assets/documents/`), not
  an exemplar, loaded as an asset and checked by `cargo test` on the documents already there: `#`
  its title, `##` a heading, paragraphs as written, `*` emphasis. YAML frontmatter (`title`,
  `subtitle`) heads every entry in its file. A file may hold several entries, as a multi-volume
  tract and a region's short notices do: a heading of any level carrying a label
  (`## Book 2: Magick and Geography {#Geography}`) starts one, referenced as `file#Label` as D91's
  entries are; a heading without one is a heading within the entry, and a file with no labels is one
  entry. An entry has no fields of its own; one that needs them gets a file. `---` past the
  frontmatter separates nothing (a page or scene break, the chunk's choice). A heading is centered
  by a class (`# Reward Offered {.center}`); a paragraph is aligned by a blockquote opening with a
  marker in the GitHub alert form, `> [!CENTER]` or `> [!RIGHT]` (a signature), and a blockquote
  without one is a quotation. faery's book held a `quest` and `gostage`; here the quest watches for
  the book being read, so the file holds only text. It is read by the reader's parser
  (`parse_writing`, D158), keeping emphasis, and without the line breaks a sign keeps. Its heading
  attributes (`ENABLE_HEADING_ATTRIBUTES`) give the labels and classes; its alerts (`ENABLE_GFM`)
  know only GitHub's five kinds, so a marker of ours arrives as a plain blockquote whose first text,
  possibly split across events, reads `[!RIGHT]`. `sign` and `plaque` centre their text unless a
  marker says otherwise.
- **PAN78c Corath Italic.** Emphasis is an italic Corath, a slanted copy that `font_corath.py`
  builds; there is no bold.
- **PAN78e Books.** *Needs:* PAN78b, PAN78c. `Writing` gains a document entry, shown in place of its
  text, and a style, `codex`, two pages facing: text broken into pages, turned by arrow widgets and
  by keys, the arrows coloured by the style. Titles and headings are in Fondamento (OFL, Google
  Fonts), for now (I126). A sign opens in its own style, whether its text is a phrase or a document.
  The play plan reads a book and turns a page.
- **PAN78f Parchment, scroll and sounds.** *Needs:* PAN78e. faery's `parchment` and `scroll` frames,
  each style setting whether pages turn sideways or scroll (a plaque too long for its face scrolls),
  and its open, page and close sounds. `parchment` is in Felipa (OFL, Google Fonts), the free face
  nearest faery's Quill, a handwriting still legible; the sounds are faery's `book-page-turn.ogg`
  and `scroll-page-turn.ogg`, in `los-assets/src/sfx/`.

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
- **PAN28f Nav points.** A root for the realm panel's selected nav point (faery's `NavPointEditor`),
  saved as the realm's `NavPointsAsset` is now.
- **PAN28g New, Clone and Rename.** The scenery panel's New… and Clone… (`TODO(PAN28g)`), which add
  exemplars to a catalog: saving merges edits into the file (D73), so a new exemplar needs an insert
  beside it. A new exemplar goes into the loaded catalog under its `file#Label` path through
  `AssetServer::add_with_path` (bevy#26696), as though the file had held it all along; I103 lists
  the alternatives, and the label's later load must not reload the catalog. Renaming an exemplar,
  whose old name joins its `alias` list, so that precincts naming it keep working until they are
  saved again. And Make Exemplar on a selected instance: a New whose `extends` is the instance's
  exemplar and whose aspects are its overrides, after which the instance names the new exemplar and
  its overrides are cleared, as one undoable edit (Unreal's Blueprint from selection, Unity's prefab
  variant). Until then, `precinct.py show --label` prints an instance's overrides as catalog JSON.
  Catalogs mode's New… and Clone… (`TODO(PAN28g)` in `catalogs_panel.rs`) add catalog entries the
  same way.
- **PAN152 Editor fixes.** Small fixes found in use, each proved by `cargo test` or the editor plan
  of its area; split by letter if it runs long.
  - Removing an aspect checks again the formulas of its exemplar and those extending it:
    `missing_aspects` runs only as a chain loads (`script_components.rs`), so a formula reading the
    removed aspect's component errors only once the catalog reloads.
  - A map's + focuses the new entry's empty key, scrolling it into view. Today the entry lands below
    the panel's scroll, and + does nothing while an empty key is there.
  - The rotate left and right tools move from the toolbar into the terrain and scenery panels, the
    only modes where they mean anything.
  - A `Skin`'s model picker leaves out scenes whose node carries the `feature` extra (PAN28k), so it
    lists bodies only: D77's reversal without the scene extras it planned.
  - An instance whose only colliders are animated (`SpearTrapProximity`) draws a selection outline:
    `ColliderDesc::footprint` takes an animated collider at rest, where it now leaves it out.
  - An exemplar extending one of another kind (a wall extending `Proto.Container`) is an error as
    the catalog resolves `extends`.
  - An actor placed over ground with no colliders falls back to the tier's plane
    (`PlacementGesture::update`), and `start_actor_physics` waits for a ray down to meet something,
    so it gets no collider and cannot be picked. Refuse the placement, or start its physics anyway.
  - `update_se_aspects` queues `UpdateAspects` with `queue_handled`, so an element despawned in the
    same frame does not panic (seen once in `plans/scenery.py`).
  - The Cut setting is saved with the other editor settings.
  - Furniture in `holm-underground` cannot be picked where the same exemplars are above ground;
    those that fail stand below y = 0, so the pick may stop at a ground plane. Investigated first.
  - `CliffHintFullWide` (`wall-tiles.exem.json`), a wall with only a `hint` collider, so unseen and
    unpickable, deleted, in the converter too, or the next conversion brings it back.
  - Alt held during a wall tool drag erases the rectangle, whatever is chosen, where erasing now
    takes choosing `(erase)` and then the wall again. Some Linux window managers take Alt-drag.
  - Markers' overlays get a Show toggle, so the ground under one can be judged in its true color.
  - `plans/smoke.py`'s floor test raises a floor under actors, who stay embedded, since Rapier's
    controller depenetrates only when asked for no movement; the test raises one no actor stands on.
- **PAN153 Zoomed-out editor.** Zoomed all the way out, scenery floats past the loaded ground:
  parcels and precincts load within one radius (`camera_distance() * 0.75 + 20`), but each rounds it
  to its own size, so precincts (64 m) reach a precinct further than parcels (16 m). Parcels should
  reach further than precincts instead, since distant parcels show the terrain work left. Trees
  limit it: candidates are distant parcels with ground and water but no flora, or with an impostor
  per tree model, rendered as the contour thumbnails are; at the least, parcels under every loaded
  precinct, though that is more than the cache's 128 at the widest zoom. Zoomed out, the editor need
  only stay usable, measured there rather than at `plans/perf.py`'s stops. With it, the view's speed
  (`CAMERA_SPEED`, `src/input.rs`) scales by the camera's distance over the game's, never below it,
  so the map is quick to cross zoomed out and play is unchanged.
- **PAN188 Overlay variants.** `panoply_overlays` in four variants, triangles, lines, points and
  billboards, each its own builder, its primitive topology an associated constant; today's
  `ShapeBuilder` is the triangles one. The lines builder draws Bevy's geometric primitives as
  wireframes from the gizmos' outlines (`GizmoPrimitive3d`, which `GizmoAsset` also takes), since a
  `Meshable` mesh's triangle edges would cross each face. Lines and points are a pixel wide on most
  backends. A line suits a subtle overlay, where a quad that thin would alias, and reads well in a
  contrasting color, light on dark above all; a stroke with width stays triangles, and a sized dot
  is a billboard. Terrain's overlays move from retained gizmos to lines, gaining the underlay, and
  D66 is amended.
- **PAN193 Unused slot keys.** The property panel shows a map whose type gives its keys
  (`PropertyMapKeys`) as a row per given key only, so `Colors` and `Features` keys naming no slot of
  the actor's skin go unseen. Changing an exemplar's prototype to one with another skin keeps the
  old skin's keys, which is right, since it keeps the work, but nothing shows them; only
  `asset_xref.py` does, later. They become rows after the slots, marked as unused, each with a ×
  that removes it. To make some: color a follower's tunic, then extend another prototype whose skin
  has no `Tunic` slot. `cargo test` checks the rows; no plan.

## Actors

PAN3, Actors, in lettered parts. Requirements, from faery's actor module, are in
[actor-requirements.md](actor-requirements.md) (draft, for the author to edit). Layers by time scale
(existence, goals, planning, body, presentation) talk through components, with readiness as
components and every layer restartable from saved state (R104).

- **PAN164 Dabori to place.** The dabori have only abstract exemplars (`Proto.Dabori`,
  `Proto.DaboriArmored` in `characters.exem.json`), so none can be placed. A few concrete ones
  extending each, with display names as `Farmer1` has, and colors where the skin has slots. They
  stand and idle until PAN161 gives them clips.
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
  reach, facing it.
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
  author to make in Blender. Checked in `plans/actors.py`: an actor of each species reaching, as the
  player does at the chest.
- **PAN16h Route queue.** A queue for NPCs' route requests, for PAN111's henchmen, the first NPCs
  walking somewhere at once. Goals already ask as PAN17a's click does (PAN134a), and `plan_routes`
  searches every request the tick it is made, on the main thread, under a millisecond across the
  lair and village fixtures (`tests/route.rs`), an unreachable goal included. Queued, NPCs' requests
  run each frame until a budget is spent, the player's click ahead of them; a search paused across
  frames, which restarts when a precinct it touched gets a new mesh, only if one search alone
  exceeds the budget; tasks off the main thread only if both fall short.
- **PAN16k Portals in routes.** *Needs:* PAN4c. The portal area is set per query, open to the
  player's click-to-move routes and closed to NPCs' (R31), as faery's portal areas were.
- **PAN16l Crowd and follower scenarios.** Crowd and follower behavior (R86, R87) staged in driver
  plans, in the goal lab's arena with a doorway added: eight skeletons rushing the player, two
  followers through a doorway. They judge whether the actors spread out, for room to fight and apart
  from their leader (R86's open question), not only whether they get through.

## Goals

PAN134, Goals, in lettered parts: the goal trees of [behavior.md](behavior.md), a slice at a time,
from poses to faery's first demo, a guardsman walking a patrol path (`Patrol.tsx` in
`game/src/goals`). Travel, Pursue, Wander and Patrol are the goals that navigate, Travel the
simplest. What comes after these (the goal inspector of R55, saves of goal state) waits in X17.

The goal lab is the playground's flat ground several precincts out in +z, beyond the load radius of
`plans/perf.py`'s spots and of `plans/actors.py`'s steps at (0, 0), so its actors cost neither. It
is a row of stages 20–30 m apart, each staging one situation with its own actors, so a plan step
goes to one stage and sees only it. Each stage is built by the first chunk that tests there, from
the warehouse and village kit's exemplars, its fixtures labelled `lab.<stage>.…` and its actors
colored by stage. Tambry stays the place to judge a routine's believability; the lab stages what
real content cannot cheaply or repeatably: failures, contention, pre-emption, crowds.

- **PAN134p Use a fixture.** faery's UseCookPot and UseCuttingBoard (`work.ts`) are one SAGA
  `task UseFixture`, taking only the fixture, whose `Workstation` (D131) gives the tool, the clip
  and the distance: a Contingent of the Travel to its `use` mark, LookAt, an `Equip` of its tool, a
  Pose held 4 s (R80), and an `Unequip`. `CookPot` and `CuttingBoard` in `furnishings.exem.json` get
  theirs (`StirringSpoon` and `KitchenStir`, `KitchenKnife` and `KitchenWork`), and constants learn
  to read config through an accessor, here of the fixture. Each `distance` is where a worker stands
  at contact with the collider (D154), as `plans/actors.py`'s fixture stage measures it, so the
  doc's default and the cook pot's 0.4 change. Proved on a lab actor at a cutting board.
- **PAN134j Ivy's day.** *Needs:* PAN134p. `ivy` works the inn as faery's `ivy` did by day
  (`behaviors/tambry.tsx`, R99): a looping Sequence of a no-repeat Random among the cook pot
  (`tambry.inn.cookpot`), the two cutting boards (`tambry.inn.worktable.0`, `.1`), sweeping
  (`tambry.ivy.sweep`, UseBroom in `behaviors/tambry.saga`) and standing at the counter
  (`tambry.ivy.counter`) for 10 s, then a 2 s wait. The counter is a Travel to a fixture named by
  its label, and an `Unequip` first, since sweeping leaves the broom in her hand. Her night is
  X157's, and her conversation PAN120a's `Converse`, given lines of her own.
- **PAN134q Poul's day.** *Needs:* PAN134p. `poul` works the Ryba smithy as faery's did by day
  (`behaviors/tambry.tsx`, `UseForge` and `UseAnvil` in `work.ts`): a looping Sequence of a
  no-repeat Random between the forge (`tambry.bsmith.forge`, a wall, `WorkForge`, tongs) and the
  anvil (`tambry.bsmith.anvil`, `WorkAnvil`, hammer and tongs), then a 2 s wait. PAN138 later
  replaces the Random with utility.
  - `Workstation`'s `tool` becomes a list, which `Equip` takes up together: the hammer in the right
    hand, `SmithingTongs` in the left, the bar in them red hot (its `RedHotSteel` material in
    `props/weapons.glb`; whether it glows here is checked by eye).
  - He never puts the tools down between stations: he carries the hot steel from anvil to forge.
    `Workstation` gains `put_away`, true by default and false on the forge and anvil, which skips
    the `Unequip` ending `UseFixture`, so the next station's `Equip` finds them in hand. Whether
    that is a `when` (PAN134b) or a constant folded as the tree compiles is the chunk's to find.
  - A clip's sounds: a sound at a time in a clip, played each time the clip passes it, so on every
    loop and only when the motion is reached, as faery's `anvil-strike` at 0.3 s with `repeat`. A
    property of the clip, so every actor playing `WorkAnvil` strikes audibly: Bevy's animation
    events, set from the clip's data (where it lives is the chunk's to find), heard by D63's falloff
    as transition sounds are. One loop of `WorkAnvil` is one strike, as of `Labor`, so the count is
    the hold's loops; a varying count, if wanted, is a hold drawn from a range as the pose starts.
  - Proved: the clip's sound once, on the lab's smith working its anvil with `WorkAnvil`, hammer and
    tongs; Poul's day by the author in Tambry.
- **PAN134e Pursue.** A moving target (R52): replanning as it moves 1 m, pace by distance, and
  getting as near as possible where it cannot be reached. PAN111's henchmen close on the hero with
  it. Proved in the lab's arena, open ground with a few pillars, which PAN16l's crowd and follower
  scenarios share.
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
- **PAN138a Choose.** *Needs:* PAN134p. PAN171's mechanism, proved without combat: `Choose`, a
  composite picking one child by its `utility`, a node field and a reactive formula as `when` is, at
  random among the children within a margin of the best, the roll native and seeded; the chosen
  child is state on the node, which other actors' formulas read. A station scores higher the nearer
  it is, and near nothing while someone else works it. Proved on a lab stage of contention alone:
  two stations and three workers, so one always waits, never two at one station, and a rerun with
  the same seed picks the same.
- **PAN138b Workstation state and tools.** *Needs:* PAN138a. The time since a station was worked is
  state on its `Workstation`, which `UseFixture` sets as its work ends: the first goal that writes
  state (R52's mutate state), as an effect field, and a score's second term, the longer the higher.
  Proved on PAN138a's stage: the station left longest is picked first more often than not.
- **PAN138 Utility choice.** *Needs:* PAN134j, PAN134q, PAN138b. Poul and Sigrid share the Ryba
  smithy in holm-overland by a division of labor, each choosing its next work by utility. faery's
  Poul chose at random between the forge and the anvil (`tambry.bsmith.forge`,
  `tambry.bsmith.anvil`, `UseForge` and `UseAnvil` in `work.ts`); here both choose among the
  smithy's stations, the forge, the anvil and the grindstone, and Sigrid's sweeping.
  - All are placed in `holm-overland/p010-p016`. The forge is a wall tile (`wall-tiles.exem.json`),
    so its `Workstation` is on a wall, as D131's `SceneryLabel` allows.
  - The grindstone (`tambry.bsmith.gs.wheel`) has use marks but no clip of its own yet, so its
    `Workstation` plays `Labor`, as faery's `UseGrindstone` did, with no tool. Its stool
    (`tambry.bsmith.gs.stool`) waits for parking (`PAN143a`), so it is worked standing.
  - Each worker's leaning to its own trade, which stations each favours, is config its formulas
    read, the author's to set.
  - Proved in `plans/actors.py`: the two are never at one station at once, and each works more than
    one station over a dozen picks.
- **PAN143a Parking.** `Park { fixture }`, sitting in a chair or sleeping in a bed (R56): the actor
  travels to the fixture's nearest `enter` mark, gets in by R82's steps onto its `sit` or `sleep`
  mark, and stays parked until the goal ends; however it ends, its exit runs the steps back out, a
  scoped goal (D130). The clips are in `humanoid-armature.glb` (`SitPrep`, `Sit`, `SleepPrep`,
  `SleepBed`).
  - Each step's motion is a precise move (R32): a straight line to an exact point, height included,
    with physics off while parking, parked and unparking (R78), since `TravelTo` goes through the
    character controller and furniture would stop it.
  - Getting out picks where to stand: the nearest `enter` mark the actor would not collide at, so a
    player standing at one side of the bed sends it out the other; with none free, the nearest point
    on the mesh beside the fixture that is free. A parked actor unparks before any other body action
    or speech (R57).
  - Not yet: saving parking state (R58), with goal state's saves (X17); snoring (PAN184).
  - It serves Ivy's night (X157) and the grindstone's stool (PAN138).
  - Proved on the lab's park stage, a bed and a table with chairs: `lab.park.actor` alternates
    between a chair and the bed; with the player on the `enter` mark it would use, it gets out at
    another.
- **PAN184 Snoring.** *Needs:* PAN143a. The `Snoring` effect, which a test fixture shows today, over
  a sleeping actor: started while it is parked on a `sleep` mark and stopped as it gets out.
  `ParticleEmitters` attaches only to walls and fixtures, so this is an emitter an actor's state
  starts, at its head.
- **PAN143 Talking to the parked.** *Needs:* PAN143a. Talked to, PAN120a's `Converse` pre-empts
  `Park`, whose exit stands the actor up, and the conversation is held standing; there are no seated
  conversations. It serves Sergeant Stone seated as "Up in Arms" begins (PAN6). Proved on the park
  stage: talked to while parked, the actor gets out at a free `enter` mark and the conversation
  opens.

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
- **PAN144 Spooksy explores.** *Needs:* PAN134e. Three behaviors on PAN134's goals, and one native
  body feature.
  - Explore: a Wander of `tambry.spooksy.explore` at a trot, each stop a Pose of Sniff or Dig, new
    clips in `canine.glb`.
  - Greet: within about 8 m of the player he runs up (Pursue), wags and circles once, then a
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
- **PAN174 Ambient sounds.** A scenery aspect that plays a looping sound while its instance is near
  the view, as faery's `soundSource` did (`audio/SoundSources.ts`): its sound, volume and the
  distances it is at full volume within and heard to, its loudness D63's curve from the viewpoint,
  followed as the view moves rather than set once as a transition sound's is, and stopped as its
  precinct goes. On faery's users of it: the `Forge` (`loop-fireplace-heavy`), `Hearth`, `BrickOven`
  and `Campfire` (`loop-fireplace-light`), each heard to 8 m, and the `RiverCurrent` marker
  (`stream-loop-lowpass`, 10 m to 24 m). D63's falloff is tuned here, against Poul Ryba at his forge
  in Tambry: his hammer faint from just off-screen and louder on walking up to him. Music and the
  terrain's sounds stay X61's.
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
  native memo over it, coupled with the day/night lighting X12 describes: the sun moving with the
  hour, its shadows fading out before evening, the night's blue filter. The first slice is the clock
  driving the sun and the predicate; the moon's shadows and tuning by eye are X12's.

## Outlines and clips

- **PAN24 Clip repairs.** `Punch` keys `upper_arm.R` rolled about 140° from its roll in `Stand` (and
  70-90° from the mirrored left arm), wringing the shoulder; the keys hold no quaternion sign flips,
  so the poses themselves are wrong. A Blender Python script rolls the bone back about its own axis
  on every key, by an angle judged in catwalk, and counter-rotates `forearm.R`'s keys so the forearm
  and hand stay where they are. A clip audit in `scripts/`, as `outlines.py`, lists clips whose
  bones' roll strays far from their mirror or from `Stand`. The broken female clips are I6. A trial
  for PAN186: retarget one CC0 combat clip onto `HumanoidArmature` and play it beside the hand-keyed
  ones, to measure the cost per clip and whether the styles mix.
- **PAN186 Quaternius clips.** *Needs:* PAN24. Clips from Quaternius's CC0 sets, so the author's
  animation time stops limiting combat moves and poses. First its licence's current terms, then a
  list, chosen with the author, of the clips worth taking against [combat.md](combat.md)'s moves and
  the goals' poses, likely many; then each retargeted onto the humanoid skeleton (D28) at the cost
  PAN24's trial measured, and checked in style against the hand-keyed clips. Layering in the
  animation graph (D44, R39) cuts how many are needed. Mixamo stays out: its files may not be
  redistributed, which a public repo or extractable assets may break.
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

- **PAN71 Imports**, modeled on WESL's ([saga.md](saga.md), Modules), of a `.saga` module's `pub`
  functions, and `#[require]` of another module's aspect, by its path. Its constants wait on X91,
  its structs on X87, and imported exemplars on X118. `ModuleResolver`, implemented on Bevy's
  `LoadContext`: check how Bevy main loads a dependency from within a loader. A module recompiles
  when one it imports reloads, and an import cycle is a compile error. The parser also takes a bare
  `import a::b;`, which becomes a namespace (`b::f`) or an error. UseBroom (PAN134i) moves out of
  `behaviors/tambry.saga` into `behaviors/work.saga`, and the Tambry packages import it.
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
- **PAN72 SAGA language reference.** *Needs:* PAN71, PAN104. For mod authors, in
  `docs/saga-language.md`: syntax, types, literals and their suffixes, operators and casts, locals,
  `if`, functions, modules and imports, how a formula embeds in an asset (PAN45b), and the host
  functions and component reads a formula may use, each with a short example. It describes the
  language as it is, not [saga.md](saga.md)'s plans, and later chunks that change the language
  update it.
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
  same reset for one actor. The reset covers play's resources too: the goal clock, dialogue memory,
  the speech floor, and voice and remark cooldowns. Plans call it before each stage (`reset` in
  `plans/_panoply_driver.py`, D173), so no stage depends on the ones before; measure what it adds to
  a plan, the navigation mesh's rebuild most of all.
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

- **PAN200 Faery's inventories.** What faery's actors and containers carried ([faery.md](faery.md),
  Inventories) becomes `StartingContents` on the instances Panoply has of them, so the playground's
  chests and Holm's townsfolk hold their items. Settled in the chunk: whether a script writes them
  into the precincts or the author enters them in the editor's dialog.
- **PAN201 Item exemplars in the editor.** An item exemplar is placed nowhere, so no editor mode
  selects one, and its aspects (`Item`'s name, category, icon and description, `Stackable`, a
  `Writing`) are edited only in JSON. Catalogs mode lists them as a kind beside the catalog entries,
  their aspects in the property editor as an instance's are, saved into their files as exemplars are
  (D73). Settled in the chunk: whether the list shows every exemplar with `Item`, or the files under
  `exemplars/` holding items.
- **PAN106 Containers.** *Needs:* PAN71, PAN125. What a container holds. An open chest shows its
  contents on an inventory screen whose style its container type names (`chest` and `stone` in
  `assets/modals/containers/`), with the container's name and its item list placed where the art
  leaves room for them, and items move between it and the player, listed by category, each making
  its sound as it moves; a locked one opens for the key its instance names. Built as D105 divides
  it: the scripted `Container` (`scripts/container.saga`) already holds whether it is open; its Open
  now opens the screen rather than raising the lid, and it requires a native `Contents`, the item
  list, which scripts reach through host functions (`has_item(actor, key)`), since a container makes
  no sense without contents (D121). `Lock` becomes scripted too. The screen is native, a
  `GameScreen` as the reader is, opened by a host command naming its style and the container.
  `Container`'s `open` becomes a `derived` field (PAN125), `showing(self)`, a native memo true while
  the screen shows this container, so the lid stays open as long as the screen does, the screen
  never writes a script's field, as faery's wrote the container's `open` ([faery.md](faery.md),
  Aspects), and a game saved with the screen up never loads an open chest. It opens once
  `SceneryAnimations` reports the lid's clip done, not after faery's fixed `openDelay`, which needs
  that event.
- **PAN198 Lootable bodies.** *Needs:* PAN106. A body killed in combat (PAN111a) is looted as a
  chest is, on the container screen in its `corpse` style ([goals.md](goals.md), step 7):
  `Combatant` requires `Contents` (D121), so every body has contents, filled from its
  `StartingContents`, which hold only what is worth collecting, apart from what it wielded (D152). A
  body has no lid, so nothing reads its `showing`.

## A Free Lunch

PAN120, the first quest, in lettered parts: "A Free Lunch", whose steps are in [goals.md](goals.md).
It needs no combat, so the quest path (dialogue, quest stages, inventory) is proved before "Up in
Arms". faery's `Guardsman.Remarks`, `Guardsman.Dialogue` and `Guardsman.Lunch`
(`los-data/meta/regional/tambry.json`) and its `Freelunch` quest (`regional/playground.json`) are
converted; Panoply has the `Guardsman` exemplar and `GuardLunch`.

- **PAN120b Quest and inventory.** The `Quest` catalog kind and quest state: stages whose conditions
  are reactive formulas (`has_item(player, GuardLunch)`), set from dialogue by `gostage`, and a
  stage's entry taking the lunch from the player. `has_item` and host commands to give and remove
  items, wrapping `add_items` and `remove_items`; `add_items` needs its definition resolved, so a
  gift of an item still loading waits for it. The lunch in a stone sarcophagus near the guardsman,
  its `StartingContents`. The character menu's Quests mode, listing the player's quests and their
  stages. `Guardsman.Lunch` is the guardsman's second set, so `Dialogues` gains `inherit` and the
  walk up the exemplar chain ([Exemplars.md](Exemplars.md), Dialogue and remarks); its "Goodbye."
  takes `id: @exit`. Settled in the chunk: whether a quest is JSON with embedded formulas, as
  faery's were and as json-schema completion serves, or a SAGA module; whether taking the lunch uses
  PAN106's container screen or a plain Take; and X123, whose gate this quest meets.
- **PAN120h Variants.** [dialogue.md](dialogue.md)'s Variants: control lines and their checks (a
  group left open, a reply that could speak no line), and the guardsman greeting the player by
  gender, a native `Gender` aspect on `Proto.HumanMale` and `Proto.HumanFemale` read as
  `player().gender`.
- **PAN120j Topics.** What the player has heard of. A remark's or an option's `topic:`, a string
  (`tambry.festival`), teaches it as the remark is said or the option chosen, into the player's
  known topics, kept with the dialogue memory (saved with PAN82). `knows("tambry.festival")`, a memo
  reading them, gates options and remarks, so the guardsman offers "You mentioned a festival?" only
  to a player who heard his festival remark. dialogue.md's `knows(Topic::Expeditioners)` becomes the
  string form.
- **PAN120i Exchanges.** [dialogue.md](dialogue.md)'s Exchanges: the format and its checks, the
  `Exchange` goal, the speech floor held by an exchange for its cast rather than by one actor, the
  cast's Voice lanes taken and their bodies left alone, earshot, and the early end. Proved on two
  guards at Tambry's gate; the party's scheduler is X193.
- **PAN163a Portrait look.** Spans several sessions, each landing its values in its own commit and
  weighing each change against the choices already made. The author tunes `PortraitStyle` (lights,
  ambient, band, rim, hair shine, grading) in the inspector, on play's portraits and the Show
  menu's, using the portrait trial (`portrait_trial.rs`) only to compare four actors side by side;
  the values chosen become its defaults, and the halo's palette may give `shade` and `rim`. The look
  is weighed between four poles: Mucha's posters, cel animation, early Pixar's CGI, and today's
  hybrids of the last two, smooth shading with line art. Mucha's suits humans, his subject, but
  leaves fur and chitin a flat shape of one color in outline, and the back light stands out on dark
  characters; the dark kreekin's washed-out values were mostly mended by PAN163c's lights. Easier
  once the inspector leaves the portrait in view (I140) and number inputs drag. At the end, on
  Aerdra, four `perf.py` runs, without portraits and with `PORTRAITS=once`, `every_frame` and
  `shared`, whose means join the portrait cost note in [notes.md](notes.md). Then the trial goes.
- **PAN182 Equipment.** What the player and followers have equipped from their inventories, shown on
  their slots' bones (R14) in place of the `WieldedItems` aspect, which other NPCs keep (D152),
  equipped from the character menu's inventory by Equip and Unequip. Equipping marks an entry
  `Equipped(slot)` (D175), and `EquipSlot` gains the slot an item excludes, as a bow or two-handed
  weapon takes both hands (faery's `equipSlotExclude`). Likely split in lettered parts, such as the
  player's equipment, then a follower's.

## Combat

PAN111, Combat arena, in lettered parts: the first test of combat's fun, the biggest fun risk
([goals.md](goals.md)), before PAN6 wraps it in a quest: the hero against a few henchmen in the
playground (`p002-p001`). Basic combat comes first, with no talents, since it is what a player
starts with and has to be fun alone; then the opportunity mechanism, then the primitives talents are
built from (PAN170). Numbers and timings are assets that reload while the game runs, their formulas
waiting on X53 (I81). Placeholder clips are enough to judge the decisions; whether players accept
enemies waiting as a convention depends on presentation, and is judged here only roughly. Each part
ends with the author playing the arena. The arena's plan is `plans/combat.py`, made by PAN111b.

- **PAN111b Tempo.** *Needs:* PAN16h, PAN134e. Each player action hands tempo points to the enemies,
  who act once they have banked enough ([combat.md](combat.md), Tempo). The plain actions are
  attack, guard and step. Guard is the first interceptor, so this part chooses X149's mechanism.
  combat.md's open questions on tempo are settings in the arena's asset, decided by playing: one
  pool for the enemies or one each, a floor on an action's price, what the hero recovers by, and
  whether followers hand over points. No turns are taken while a screen is open (D156). A blow that
  lands on the hero with no target makes its attacker the target (`PlayerTarget`,
  [portraits.md](portraits.md), Targeting). Proved in `plans/combat.py`: two henchmen act only after
  the hero does.
- **PAN111c The circle.** *Needs:* PAN111b. At most about two enemies engage one character; the rest
  hold back and idle, and the next steps in when an engaged one falls ([combat.md](combat.md), The
  circle). Where the waiting stand is R86's open question. Proved with four henchmen, two engaged at
  a time.
- **PAN187 Taking damage.** *Needs:* PAN111b. R33's take damage: a one-shot clip on each hit that
  lands, and taking damage re-evaluating goals (R37), so a struck henchman reacts. Dying and dead
  came with health (PAN111a). Played from an event the damage fires once applied, which threat also
  listens for (X149). Proved in `plans/combat.py`: a struck henchman plays the clip.
- **PAN111d Wind-ups.** *Needs:* PAN111b. An enemy banking for a heavy blow shows it by posture and
  outline ([combat.md](combat.md), Signals), and guard or step answers it: basic combat's first
  decision, to strike now or deal with the threat. Proved by a wind-up, guarded.
- **PAN111e The bar.** *Needs:* PAN111b. The action bar's constant actions on hotkeys, hovering one
  previewing its tempo price ([combat.md](combat.md), Signals). Its look is plain until the author
  redesigns it: faery's (`docs/faery-screenshots/combat.png`) falls short of its other UI, and
  resized with its background pattern unstretched, which its SVG did; Bevy's nine-slice can tile its
  edges and center (`SliceScaleMode::Tile`) rather than stretch them. It sits in the bottom stack's
  lowest slot (Game UI), spawned with `StackSlot::ActionBar`; the slot is empty and has no height
  until then.
- **PAN168 Combat simulator.** *Needs:* PAN111d. Combat resolved headless, without presentation, an
  encounter run thousands of times by two bots, one greedy and one searching a few beats ahead,
  reporting win rates and how often each action is chosen and used ([combat.md](combat.md), The
  action bar). It comes before the opportunity mechanism, since tuning basic combat needs it, and
  its measure of depth holds with no talents.
- **PAN169 Opportunity actions.** *Needs:* PAN111e, PAN168. D150's bar: triggers, windows, loadout
  slots that light up in place, and a loadout chosen before the fight from a plain list. Proved by a
  riposte that comes with the weapon, not a talent, lit after guarding a wind-up.
- **PAN171 Henchman tactics.** *Needs:* PAN111d, PAN138. Combat strategy in goals, faery's weakest
  area: rush the player, shoot from a distance, or heal a comrade. Priorities stay fixed, so a band
  still wins over the bands below it; within a band a utility score decides, a formula computed from
  the situation (threat, range, health, what is ready), as dual utility (Kevin Dill, _Game AI Pro_)
  has it, priority the rank and utility the weight. `utility` is a node field as `when` is
  ([behavior.md](behavior.md), Format), read by whichever parent chooses: the root, among goals of
  one band, or `Choose`, a composite picking one child, as "kill the player" picks its tactic.
  `Random`'s constant `weight` is the same choice without the formulas. PAN138a builds the
  mechanism, and PAN138 proves it on the smithy's work; what is left is combat's scores. A
  henchman's abilities are the hero's assets (D151), so the tactics choose among attack, wait and
  wind up.
  - The score is a memo, so it wakes goals only when it changes (R49), and a rival tactic takes over
    only when it leads by a margin, so close scores do not flap.
  - Henchmen differ: the choice is weighted at random among the options near the best, the roll made
    natively as the actor chooses, from the seeded generator, since a reactive formula may not roll
    ([saga.md](saga.md), Formulas and effects). Temperament (prefers the bow, reckless) is config
    the formulas read, variety the author sets.
  - Coordination: a tactic scores lower when allies already hold it (two in melee, one healing), as
    _F.E.A.R._'s squads did, so the chosen tactic is state on its node that other actors' formulas
    read.
- **PAN172 Followers fight.** *Needs:* PAN171. One follower, placed in the arena, fights by the same
  utility choice, as Dragon Age's party did: AI unless the player steps in. It commits to its next
  move a beat ahead and chooses again only when the move stops making sense (its target falls or
  leaves reach), as an enemy's wind-up commits. It is the first combatant not hostile, so
  disposition (X146) comes with it. A follower who travels with the party is X131's.
- **PAN173 Follower intent.** *Needs:* PAN172. A follower's committed move shows, so the player can
  plan around it ([combat.md](combat.md), Followers): a decal under its target with a symbol for the
  kind of move, an area move's whole footprint before it lands, and the follower turned to face its
  target, all quieter than an enemy's signals.

PAN170, Combat primitives, in lettered parts: the mechanisms talents are built from, each proved by
one talent asset and by an NPC able to choose it (D151), roughly in the order of what each opens and
how cheaply it can be tested. Each needs PAN169's opportunity actions, and talents need X53's skill
assets. A talent's name comes from the author's pool (faery's `design/talents.md`), matched to the
mechanism, not taken with the mechanic the brainstorm gave it.

- **PAN170a Resolve.** *Needs:* PAN169, X53. A pool: a value, the triggers that fill and drain it,
  and what overflow and empty do. The hero's is Resolve, filled by taking hits, driving the comeback
  ([combat.md](combat.md), The comeback). Followers' pools are X182.
- **PAN170b Morale.** *Needs:* PAN170a. The morale of the enemies waiting outside the circle: a
  henchman felled hard, or stared down, makes the rest hesitate or flee.
- **PAN170c Deferred damage.** *Needs:* PAN170a. Damage paid later, over beats or at once, as a debt
  on the target: an ally's spike spread out, or marks that land together. An interceptor (X149).
- **PAN170d Area states.** *Needs:* PAN170a. A shape (ring, cone, line, burst), a duration in beats,
  rule modifiers for whoever is inside, and a tell ([combat.md](combat.md), Areas). Proved by a ring
  that admits no third fighter; a mage's fire is the same primitive.
- **PAN170e Displacement and props.** *Needs:* PAN170a. Pushing, pulling and swapping places, and
  attacking with an adjacent prop ([combat.md](combat.md), Props).
- **PAN170f Wounds after combat.** *Needs:* PAN170a. A status that outlasts the fight: a blow
  dismissed now lands as an injury once combat ends, needing rest or a healer.
- **PAN170g Rate.** *Needs:* PAN170a. An actor's own rate of earning and spending tempo, slowed or
  hastened.
- **PAN170h Copied techniques.** *Needs:* PAN170a. A technique seen used becomes one the copier can
  use, for the rest of the fight.

## First playable

- **PAN166 Health bars.** A bar over each living actor whose health is below its max (PAN111a), as
  faery's nameplates showed one (`ActorNameplates.tsx`): a fill for the current value, pulsing when
  it drops, above the head in screen space. The name on hover is X78. Proved in `plans/actors.py`,
  striking the skirmisher.
- **PAN199 Cutscenes.** *Needs:* PAN120i. [dialogue.md](dialogue.md)'s Cutscenes: the `scene` flag,
  the cast bound by label, directions as goal literals and host commands, passages, the cast's lanes
  taken and other actors' goals paused, skipping a line and the scene, settling, the checks, and
  `play_scene` and `talk`. The camera and fade commands a first scene needs, no more. Proved on
  faery's `start` (`los-data/meta/scenes.json`), converted: Ivy walks to the player and wakes them,
  then hands them to her conversation. faery's other scenes are not cutscenes: `start-dev` and
  `debug` are starting contents (PAN196), and `player-death` waits for death.
- **PAN6 Up in Arms.** *Needs:* PAN16h, PAN79, PAN106, PAN111, PAN120, PAN125, PAN143, PAN198. The
  first playable: the "Up in Arms" quest, end to end. Its steps and what each needs are in
  [goals.md](goals.md). Its quest phases Sergeant Stone and the Crimson Watch, so it builds on
  presence (D123), with both latches: an actor appears and disappears only out of view, whether its
  presence changes or its precinct is evicted ([instances.md](instances.md), Actors far from home).
  Revises R10, which latches only disappearing.

## Performance

Improvement, not only holding the line. On `Falryn` the frame is the render thread's own work, not
drawing ([notes.md](notes.md), the cost survey and the entries after it). What is Bevy's to fix is
in X169, the executor choice in X212.

- **PAN203 Cost survey.** *In progress; the rest runs on `Aerdra`.* Done on `Falryn`, all in
  [notes.md](notes.md): `plans/ablate.py` brought up to date (SSAO off, SMAA off, ground under
  water, flora `NotShadowCaster` and `NoCpuCulling`, the `ocean` spot, several spots a launch with a
  table at the end); one survey run (the table, dated 2026-12-12); a samply profile and a
  `trace_chrome` capture of the frame; the Metal submit's cost; the executors, pipelining, and
  release against dev. Switches for comparing, read at startup: `PANOPLY_SINGLE_THREADED=1` (the
  main world on the single-threaded executor) and `PANOPLY_NO_PIPELINING=1` (no pipelined rendering,
  and with the first, the render world single-threaded too). What remains, on `Aerdra`, whose Vulkan
  backend records GPU time per pass, which Metal does not:
  1. One survey run, about 25 minutes with the window kept in front; townsfolk last, since its actor
     experiments cannot be undone. Each experiment's line, and the table at the end, carry GPU ms
     beside frame ms:
     `AT=forest,trees,ocean,portal,townsfolk ~/.local/bin/bevy-remote-driver <panoply>/plans/ablate.py`
     (the absolute path of the plan).
  2. The executor and pipelining comparison for X212, the three cases alternated, each twice:
     `AT=forest,ocean ABLATE=camera` with no switch, with `PANOPLY_SINGLE_THREADED=1`, and with
     `PANOPLY_NO_PIPELINING=1`.
  3. In [notes.md](notes.md), `Aerdra`'s table beside `Falryn`'s, dated, with the baseline's GPU
     time per pass at each spot, and the comparison under X212's note.
  4. PAN112's two experiments settled by those figures. `NoCpuCulling` saved nothing on `Falryn`:
     its paragraph goes unless `Aerdra` saves 0.5 ms or more. The shadow stand-ins are bounded by
     `flora casts no shadow`, which `Falryn` cannot show, its GPU being idle: their paragraph goes
     unless `Aerdra` saves 0.5 ms or more of GPU time at forest or trees.
  5. This section reordered by measured win, with a chunk proposed for each win of 0.5 ms or more on
     either machine; then PAN203's landing as AGENTS.md has it.
- **PAN112 Entity budget.** The playground's mine entrance holds about 37,500 entities, 15,600 of
  them meshes, and every camera checks each mesh's visibility, so a portal pays for them again
  ([notes.md](notes.md), a portal's cost). Flora is most of them: a tree is about seven entities
  (its scene root, a node and a mesh each for bark and leaves, and outline children), and about
  3,800 trees and shrubs were loaded; outline children are 5,900 more. First the rest of the census:
  parcels shown and hidden, and flora per parcel, since D101 loads the simulated precincts' parcels
  with their flora's models though actors need only their colliders. Then, from what it shows: flora
  models only for parcels near the view; trees spawned as their meshes, without the glTF scene's
  root and nodes; flora instanced, an entity per parcel, model and part; or outlines drawn by a pass
  of their own rather than as child entities. The last two are structural, proposed before code.

  An experiment to run with the census: give flora meshes `NoCpuCulling`. Each frame, Bevy visits
  every entity with `Visibility` three times, the culling pass once per camera, even under a parcel
  already hidden, since it has no hierarchical culling; with the marker, flora leaves those passes
  and the cascades' culling, the parcel's show test culls coarsely, and the GPU culls the rest (the
  Mac logs "GPU preprocessing is fully supported"). Measure `AT=portal plans/ablate.py` with and
  without it, on the Mac and on Aerdra, and check that flora shadows and outlines still draw. If it
  pays, the instancing above may not be needed.

  A second experiment: flora shadows cast by simpler stand-ins. First an ablation giving flora
  `NotShadowCaster`, which bounds the win, since the shadow pass's GPU cost is unmeasured
  (`per_view_shadow_pass` reads 0.01 ms). The stand-ins keep a canopy's dappled, crisp-edged shadow,
  not a blob, and drop the alpha test: arbor_day generates each leaf card from its sprig's layout
  (`generator/leaf.rs`), so it can also emit, per card, the leaves' outlines without serration,
  flattened to opaque polygons on the card's plane, with the bark decimated. That trades the card's
  two triangles for a few dozen, against a shadow pass with no texture reads or discards, which
  keeps early depth testing; measured, not assumed. Render layers make a stand-in cast without being
  drawn, since a directional light takes as casters the meshes sharing its layers, not the camera's
  (`check_dir_light_mesh_visibility`): the sun on layers 0 and 1, the camera on 0, the stand-in on
  1, the model `NotShadowCaster`. Checked first: whether a light's layers also limit which meshes it
  lights. A stand-in per tree adds back the entities it saves, so it pays merged per parcel, with
  the instancing above.

- **PAN151 Retained physics gizmos.** F3's cost grows with everything the session has loaded: each
  frame, rapier's `debug_render` turns every collider in the realm into immediate-mode lines, and
  scenery colliders are drawn for every loaded precinct, shown or not (`debug_views.rs`). In
  `plans/smoke.py` on battery, F3 frames ran 21 to 28 ms, and about 3 FPS after a visit to the stick
  village. Retained gizmos (`GizmoAsset`, `Gizmo`) instead, built once per parcel or precinct from
  rapier's lines grouped by owner, as the owner's child, so a hidden owner hides its lines and F3
  and the group checkboxes only switch visibility; actors' capsules stay immediate. Checked first:
  whether retained gizmos are frustum-culled or only follow `Visibility`.

## Plans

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
- **PAN159 Unlit extension kept.** `pipeline.ts` sets `KHR_materials_unlit` on `black` and `unlit`
  materials, but the extension is not registered on the `NodeIO`, so gltf-transform drops it on
  writing, with a warning the error-only logger hides; those materials work only through their
  extras at runtime. Register it, and let warnings through.

## Sweeps

Passes over a whole document or module, a unit at a time, each unit small enough for one session.

- **PAN15 Design out of decisions.** Many decisions carry mechanism (how it works now) beside
  their reason, D10, D35 and D38 most. Move the mechanism into a new `docs/design.md`, in
  numbered sections (`TD<n>`), leaving each decision its choice, its reason and what reversing it
  would break. One area per unit (physics, rendering, loading, plans, ...), taken when a chunk
  touches that area.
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
