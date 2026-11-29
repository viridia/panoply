# Issues

Triage: findings awaiting the author's decision, whether to make each a chunk in
[roadmap.md](roadmap.md), a deferral or a decision, or to drop it. Each says whether it was
confirmed by running something or only by reading. Numbers are never reused.

**Next: I119.**

- **I4** A model and clip viewer, as faery's `catwalk` was (`../faery-catwalk`, Electron and
  three.js): load a glTF, pick a character in a multi-model file, play its clips from a menu.
  Undecided whether a Bevy version is worth it. If so, a candidate home is the editor's catalogs
  mode, previewing an archetype as the game assembles it, colors and features included, rather than
  a separate tool. PAN24's repairs and X45's outside clips make it more pressing. A smaller step: a
  component that plays a named clip on an actor in the game, set through the remote protocol (as
  `TravelTo` is) or a debug key, which shows a clip with the game's outlines, crossfades and layers,
  which catwalk cannot.
- **I5** Landing from a fall feels like stepping onto a shock absorber. The fall itself is right: a
  probe of a 4 m drop showed speed growing at the set gravity until touchdown. The likely cause is
  the camera's chase (D42), which also trails in height and eases out over its last half metre, so
  the view keeps sinking for about a second after the actor lands. Candidates: a faster vertical
  catch-up, or none until PAN3j's landing clip, whose leg flex is part of the effect. Confirmed in
  the author's video of a fall from the playground's wooden stairs (at 2.45 m/s² gravity): the
  actor's fall accelerates steadily, but the camera did about 70% of its descent after touchdown,
  sliding for 1.2 s and creeping for 1.5 s more.
- **I6** Two female gait clips in `humanoid-armature.glb` look broken in catwalk: `WalkFastFemale`
  has stiff arms (perhaps a bad bone export), and `RunFemale` is broken. Female archetypes' `Run`
  plays `RunMale` meanwhile; `WalkFast` still plays `WalkFastFemale`. Seen by the author in catwalk.
  After PAN48's re-export from Blender 5.2, `RunFemale` looks odd but no longer broken, seen by the
  author in catwalk and the game, though its poses compare equal to the 3.5 export's.
- **I9** The cottage's corner roof tiles (`CottageRoofShinglesConvex`, `...Concave`) each collide as
  one straight tile's ramp, shifted 0.5 m along the ridge, as in faery, while their models span 2.5
  m both ways. A valley (concave) is the union of two ramps, so two descriptors fit it; a hip
  (convex) is their intersection, which no descriptor shape makes. PAN3j fixed the same copied ramp
  on the 2- and 3-wide tiles. Seen by the author in the F3 view; the corners read, not run.
- **I12** Physics drawing (F3) costs grow with everything the session has loaded: each frame,
  rapier's `debug_render` turns every collider in the realm into immediate-mode gizmo lines, and
  scenery colliders are drawn for every loaded precinct, shown or not (`debug_views.rs`). In
  `plans/smoke.py` on battery, F3 frames ran 21-28 ms after a visit to (60.5, 41.5), and fell to
  about 3 FPS in runs that had visited the stick village (35.5, 114.5) first. Not a fixed-step
  spiral: a frame catching up 16 physics steps took 23 ms. Candidate fix: retained gizmos
  (`GizmoAsset`, `Gizmo`), built once per parcel or precinct from rapier's lines grouped by collider
  owner, as a child of the owner, so hidden owners hide their lines and F3 and the group checkboxes
  only switch visibility; actors' capsules stay immediate. Unchecked: whether retained gizmos are
  frustum-culled or only follow `Visibility`. Confirmed by running.
- **I15** In the Go To filter box, holding Up or Down steps the list once rather than repeating:
  `chooser` binds them as `Button` actions, and the mapper passes OS key repeats only to class
  bindings. The fix is `bevy_action_map`'s chunk 208, a `.key_repeat()` condition; then bump the
  lock here and add it to the two bindings. Seen by the author; the cause read, not run.
- **I17** Every overrun run rewrites the terrain textures (`assets/terrain/textures/*.ktx2`, 14
  files) and `assets/terrain/models-new/temperate.glb` with different bytes, sizes shifting under
  1%, though their sources and `pipeline.ts` are unchanged; no difference shows. Likely a
  nondeterministic encoder; each run leaves unrelated binary changes to revert. Part of the
  discussion of replacing overrun. Confirmed by running (`git diff --stat` after a run).
- **I18** `humanoid-armature.blend`'s `Face` and `Eyes` materials read `face-texture.png` from the
  old `fta-tiles` repo, which is nowhere on this machine, so `HumanMaleForm` exports without that
  texture. Candidates: find the image in faery's assets under another name, or drop the texture.
  Reported by `blend_inventory.py`; the effect read, not run.
- **I21** The chaparral biome has no ground texture: `GroundMaterialCache::get_material` leaves its
  surface out of the layers, so the ground fades to bare dirt toward a chaparral corner. faery
  painted it as moss is painted, with its own texture, between taiga and sand. Read, not run.
- **I23** The marble palace's walls are smooth-shaded in many places that should be flat, so flat
  surfaces look rounded; a fix for the author in Blender. Possibly from PAN50's move to 5.2, which
  replaced Auto Smooth: comparing a wall's vertex count in the 3.5 and 5.2 exports would tell, and
  if so other scenery may share it. Any batch repair leaves out the stick walls, whose smooth
  shading looks good. Hard edges split the normals `outline.wesl` extrudes along, so check the
  corners for cracks (PAN23). Seen by the author; the cause unconfirmed.
- **I24** Scenery has no hemisphere light: only `ground.wesl` applies it, and other materials get
  `GlobalAmbientLight` at the average color (D16), so a shaded wall's ambient is uniform. faery lit
  everything with it, amber on undersides and lower faces. Candidate: patch `StandardMaterial`'s
  ambient term. The darkening at the bottom of the stick walls, which the author likes, cannot be
  this light; an `SSAO=off` shot at the stick village (35.5, 114.5) would show whether it is SSAO.
  Read, not run.
- **I25** A gap shows between scenery bases and the terrain on dirt areas. Seen by the author; the
  cause not looked into.
- **I26** The character can tunnel through doors by pressing against them. Seen by the author.
  Likely cause: door colliders are not built at all (`ColliderDesc::shape` returns `None` for them),
  read, not run. PAN59 builds them.
- **I28** Bevy's `StandardMaterial` anisotropy lights a surface white where its directions are not
  computed, since the lighting is gated only on `STANDARD_MATERIAL_ANISOTROPY`. In
  `pbr_fragment.wesl` they need the `pbr_anisotropy_texture` feature even for an untextured
  material, and are skipped under `LOAD_PREPASS_NORMALS` (a normal prepass with MSAA off, as SSAO
  has). Worth reporting upstream. Hair rendered white with the feature off and on; that the prepass
  is the remaining cause is read, not run.
- **I29** `pipeline.ts` sets `KHR_materials_unlit` on `black` and `unlit` materials, but the
  extension is not registered on the `NodeIO`, so gltf-transform drops it on writing, with a warning
  the error-only logger hides. Those materials work only through their extras at runtime. Confirmed
  in the same writer path for anisotropy; the unlit case read, not run.
- **I30** `plans/scroll.py` turns on the hitch log by setting `PANOPLY_HITCH_LOG` in `os.environ`
  when it is imported. A directory run imports every plan into one process, so each plan after it in
  the run logs hitches too, and the same plan run alone does not: `smoke.py` logged hitches in the
  directory run and none by itself. Candidates: set it only for `scroll.py`'s own launch, if the
  driver takes a per-plan environment, or turn it on for every plan. Confirmed by running.
- **I33** Formulas in exemplar JSON are not highlighted: the `.saga` grammar (`tools/vscode-saga/`)
  needs an injection into JSON, which must know the keys that hold a formula (only `when` so far).
  Read, not run.
- **I34** Bevy's `Selected` (`bevy_ui::interaction_states`) does not derive `Reflect`, so a plan
  cannot read which list row is highlighted; `plans/smoke.py` checks the saved choice and leaves the
  highlight to a screenshot. Likely an oversight upstream, worth a one-line PR
  ([bevy#26499](https://github.com/bevyengine/bevy/issues/26499)). Confirmed by running.
- **I35** Feathers' list view scrolls its rows with `Overflow::scroll_y()` (`listview.rs`), which
  leaves x visible, so a row's text wider than the row draws past the list's right edge. Measured:
  rows 386 px wide, a long name's text 452. The chooser clips each row itself (`TODO(I35)` in
  `chooser.rs`); upstream, the list's scrolling node would clip x as well. Confirmed by running.
- **I36** Feathers' number input has no Up and Down keys: faery's nudged a focused number by its
  step, a hundred steps with Cmd (`obsidian/src/components/NumberInput.tsx`), which aligning
  colliders leaned on. Feathers has drag and chevrons, snapped to the step since PAN28c. Candidates:
  an upstream PR ([bevy#26535](https://github.com/bevyengine/bevy/issues/26535)), or an observer in
  Panoply until then. Read, not run.
- **I37** Feathers' number input draws its label (the X, Y and Z beside an axis's sigil) in the same
  gray as its input area in the property editor, where the label should be a different gray: the
  surface level (`ThemeContext`) adjusts the input's background but not the label's
  (`TEXT_INPUT_LABEL_BG`). Likely a feathers bug, worth an upstream fix
  ([bevy#26534](https://github.com/bevyengine/bevy/issues/26534)). Seen by the author. The cause,
  read in `dark_theme.rs`: at `SurfaceLevel::Higher` the field fill is raised to `GRAY_3`, which is
  also the label's solid fill. Panoply gives the label a fill of its own, a step lighter there
  (`raise_input_labels`, `TODO(I37)`).
- **I38** Feathers' number input drags a step's worth only every 100 logical pixels: with a
  `NumberInputStep`, the drag speed is the step times `BASE_DRAG_SPEED` (0.01) per pixel
  (`scrubber_on_drag_start`, `number_input.rs`), and an integer drags as step 1 at the same rate.
  With `NumberInputSnapToStep` the value stays put for about an inch, then jumps one step, so
  `LightSource.offset` at `@Step(0.05)` is hard to nudge. faery dragged one step per pixel. Shift
  already slows a drag tenfold. Candidates upstream
  ([bevy#26533](https://github.com/bevyengine/bevy/issues/26533)): a factor near 0.1 to 0.25 for a
  stepped input, or a drag speed the input can be given. Panoply cannot set it meanwhile
  (`DragState` is set as the drag starts). Seen by the author; the rate read in the code.
- **I39** Feathers' number input chevrons stick on some values of an `f32` input snapped to its
  step: `step_snapped_f64` (`number_input.rs`) allows 1e-9 of a step for rounding, and an `f32`
  widened to `f64` is off by about 1e-7 relative. 0.35f32 is 0.3499999940, 6.9999999 steps of 0.05,
  so the next multiple up is 7 steps, 0.35 again; 0.3f32 going down stays at 0.3 the same way. The
  fix upstream: a tolerance for the value's format (near 1e-6 relative for `F32`), with a test
  stepping `0.35f32`. Meanwhile the property editor gives the input an `f32` field as the `f64` of
  its shortest decimal (`shown_f32`, `TODO(I39)`). Seen by the author on collider dimensions; the
  arithmetic reproduced in Python. ([bevy#26536](https://github.com/bevyengine/bevy/issues/26536)).
- **I41** Feathers' tree view (`FeathersTreeView`, `tree_view.rs`) puts its rows under an inner
  scrolling node, but the headless tree (`bevy_ui_widgets`' `tree.rs`) looks for rows only among the
  `TreeView` entity's own children, both to derive each row's indent level and to list the visible
  rows that Up and Down step through. So nested rows would not indent, and the arrow keys would do
  nothing. The model picker puts `TreeView` on its scrolling node itself (`model_picker.rs`), and
  there rows indent. Likely worth an upstream fix. Read, not run.
- **I42** Removing an aspect in the editor does not check the exemplar's formulas again:
  `missing_aspects` runs only as an exemplar's chain loads (`script_components.rs`), on the
  assumption that an exemplar extending another never loses an aspect. A formula reading a removed
  aspect's component, in the exemplar or one extending it, errors only after the catalog reloads.
  Read, not run.
- **I44** The property panel scrolls well past its last row on `MossyBrickWallTee`, leaving a large
  gap after the aspects. Feathers hides a closed select's or menu's popup with `Visibility::Hidden`
  (`select.rs`, `menu.rs`), so it stays in layout, and taffy adds every absolutely positioned box to
  its containing block's scrollable overflow (`perform_oof_layout`, `compute/oof.rs`), as CSS does.
  In Bevy every node is a containing block, so a popup hanging below the last select (each
  collider's `Type`, seven options) stretches the scroll area, open or closed. `Display::None` or
  `FeathersMenuLazy` fixes only the closed case. The real fix is upstream: popups as portals, root
  nodes that `Popover` places by an anchor entity rather than by their parent, as a browser's top
  layer does. Bevy's `FixedNode` is that: a node laid out as a root of its own, keeping its parent.
  The editor makes it a required component of `Popover` (`FixedPopoversPlugin`, `TODO(I44)`);
  upstream, `Popover` would require it
  ([bevy#26541](https://github.com/bevyengine/bevy/issues/26541)). Seen by the author; the mechanism
  read in taffy.
- **I45** A map's + adds its entry last, which on a long pane is below the panel's scroll, and
  nothing scrolls to it or gives its key input the keys; while an entry with an empty key is there,
  + does nothing. Candidate: focus the empty key's input on +, scrolling it into view, which covers
    both. Seen in `plans/smoke.py`'s `map_property` screenshot.
- **I47** The toolbar's rotate left and right tools mean something only in terrain and scenery
  modes, yet take a toolbar row in every mode. Candidate: move each into its mode's panel, freeing
  the row. Seen by the author.
- **I48** Feathers' color input never shows its color: the swatch stays white while the picker edits
  the value (map entries in `Colors`; a `LightSource` color too, unnoticed since it is near white).
  Its scene names the swatch `#swatch` inside the nested `@caption: bsn!` it passes to
  `FeathersMenuToolButton`, and refers to it from the outer macro as `ButtonEntityRefs(#swatch)`;
  since bevy#26314 a nested macro keeps its own call site, so the two are separate entities and the
  color goes to one never drawn. It had worked because both names were index 0 of their macro, the
  collision bevy#25407 reported. Whether a name should reach into a nested `bsn!` is awaiting cart's
  ruling: if it should, the fix is in BSN, keying names across nested macros; if not, in feathers,
  finding the swatch without one. The editor copies the color to the drawn swatch meanwhile
  (`ColorSwatchesPlugin`, `TODO(I48)`). The color landing elsewhere confirmed by running (a probe
  read each entity's `ColorSwatchValue`); the cause read in the commit.
- **I49** A `Skin`'s model picker still lists the features (hair, hats) beside the bodies (D77).
  Since PAN28k a feature's node carries the extra `feature`, so the picker could leave those scenes
  out, which is D77's reversal without the scene extras it planned. Read, not run.
- **I51** `plans/smoke.py` once failed at the characters catalog's save (`expect_disabled` after
  `click("Save")`): Save stayed enabled, and no save ran or failed in the log, so the click reached
  nothing. The plan alone passed right after. The previous step was the redo of an `ActorScale`
  edit, which a field's keys and the history settle over a few frames. Candidate: wait on something
  the redo changes before clicking. Seen once, in a directory run (PAN4a); the cause not looked
  into.
- **I52** faery chose scenery tools by key, `w` for walls and `f` for floors
  (`SceneryEditPanel.tsx`, `createShortcuts`), which Panoply leaves out: W is the editor camera's
  forward (`ViewpointControl` in `src/input.rs`), so tool keys need other letters, or a modifier.
  Read, not run.
- **I53** Bevy draws nothing for a mesh whose `Mesh3d` was removed and inserted again:
  `late_sweep_material_instances` drops the entity's material instance when its `Mesh3d` goes, and
  `extract_mesh_materials` takes it back only on `Changed<ViewVisibility>` or
  `Changed<MeshMaterial3d<M>>`, neither of which a returning `Mesh3d` sets (`bevy_pbr`'s
  `material.rs`). Worth reporting upstream. `panoply_overlays` hid an empty shape by removing its
  mesh, so the fixture tool's dial showed on the first drag only; it now hides the entity instead.
  Confirmed by running (PAN96): a probe read the dial's bounds and visibility, and screenshots
  showed it missing, then drawn after the change.
- **I54** `plans/smoke.py` once failed at `collider_layout` on code unchanged since PAN97: after a
  collider item's toggle was clicked, its `offset` row was still there (`absent` timed out). The
  next run passed the step. Seen once (PAN74a's baseline run); the cause not looked into.
- **I55** Two floors differ from faery's `floor-tiles.json`: `RoughStone` uses `rough-stone.png`
  with no raise where faery used `rough-stone-warm.png` raised 0.02 (the texture `SlideyStone`
  uses), and `IceCavefloor` has `sides: false` where faery drew its sides. Which is meant is the
  author's call; the catalog keeps Panoply's. Read, not run.
- **I56** Raising a floor type in the editor (PAN74a's live edit of `raise`) rebuilds its floors'
  colliders in place, pushing the slab up through actors standing on it, and they stay embedded:
  Rapier's controller depenetrates only when asked for no movement ([notes.md](notes.md), the
  editor's fall to 3 fps). Lowering it again drops them. Candidate: when `insert_floor_meshes`
  replaces a floor's collider, re-ground the actors over it, as R27's put-back does for returning
  ground. Seen by the author; the mechanism read, not run.
- **I57** `plans/smoke.py` failed in PAN74a's directory run at `fixture_tool`: a drag to the right
  read 160° where 270° is expected (`FacingReadout`). It had passed alone with the same code. Two
  candidates, neither checked: actors embedded by the floor test's raise (I56) slowing frames past
  the drag's three-frame wait, or the hitch log scroll.py leaves on for later plans (I30).
- **I59** Whether inventory items are exemplars or catalog entries, to be discussed. An item is
  always in a container, a pile if nothing else, which is the entity in the world; its icon, its
  wielded model and its pile's look show it, and none is the item. Picking up a coin merges it into
  the stack held: a slot is the item's handle, a count and any state of its own, stacking only
  without state. For exemplars: aspects shared with scenery (a book read as a sign is, the reading
  interface needing only the aspect's data) and `extends` for families. Leaning: an exemplar spawned
  once per item type as an invisible, stateless entity kept in memory, its aspects resolved there as
  on any instance; a slot refers to it and is copied by value, and an aspect's action runs on that
  entity as scenery's do. D90's test would then read "composes aspects, or shares them with things
  that do". Discussed with the author.
- **I60** A terrain effect's `Effect` shows in the property editor as its bits, read-only (`2` for
  soil): `TerrainTypes` is a bitflags newtype over `u8`. Candidate: a checkbox per flag, as a map
  with keys from its type has a row per key. Seen in `plans/smoke.py`'s `terrain_effect_entry`
  screenshot (PAN74b); the aspect showed it the same.
- **I61** `CliffHintFullWide` in `wall-tiles.exem.json` is a wall with nothing but a `hint`
  collider, so it cannot be seen or picked. The author takes it for a removed feature, perhaps of
  terrain flattening. Candidate: delete it, in the converter, or the next conversion brings it back.
  Read, not run.
- **I62** Widgets that show a value (list rows, a select's chosen value, an id in a pane) are set in
  the same Fira Sans Regular as buttons, which act. The author would set values a weight lighter, as
  widget collections usually set actions heavier than values. Feathers bundles only Regular and Bold
  (`bevy_feathers/src/assets/fonts`), and its buttons and labels are Regular. Candidate: ship Firava
  ([hellogreg/firava](https://github.com/hellogreg/firava), OFL 1.1, not on Google Fonts), Fira Sans
  4.2 made variable, weights 100 to 900 on one axis, regular and italic, as `Firava.ttf` and
  `FiravaItalic.ttf`. Set `FontWeight::LIGHT` on the value text Panoply builds (`chooser.rs`'s rows,
  the summaries and values in `properties.rs`, `instance_list.rs`'s id), or move all of Panoply's
  text to it. One font then serves every weight, and Panoply proves the move feathers has discussed
  but not made, which would bring its own value widgets (select, text and number inputs) along. Its
  family is presumably Firava rather than Fira Sans, so Panoply's text names the families in order,
  Firava first, Fira Sans for what it lacks, then Key Symbols (Bevy's text takes a list of families
  since the last cycle). It holds about 450 characters to Fira Sans's 1,700, which matters for
  feathers more than for an English editor. Unchecked: the family name in its name table, and how
  Bevy's text picks a weight from a variable font. Seen by the author; the font read on its repo.
- **I63** A click inside a modal dialog that its target does not consume escapes the dialog: the
  text input (`bevy_ui_widgets`' `text_input`) handles no `PointerClick`, and the modal stops only
  presses at its body (`modal_dialog_barrier_on_click` observes `PointerPress`), so a click in the
  rename dialog's box bubbles through the dialog and the UI root to the window, past picking hygiene
  (D94). Selection mode once took it for a click on the ground and cleared the selection. The
  modal's observer is named for clicks but observes presses (`modal.rs`), and a press and the click
  picking sends on its release bubble each on their own, so stopping one leaves the other. Upstream
  candidates: the barrier and the dialog body consuming `PointerClick` too, as the name intends, the
  cleanest; and the text input consuming the clicks it uses for focus and the caret. Confirmed by
  running (PAN88's probe: original target `TextEntryDialog/…/Entry`, arriving at the window).
- **I64** The actor tool places an actor among generated trees on the ground, and its physics then
  lifts it onto the canopy 2 m up (D39): the placement cast passes through the canopy (`cast_filter`
  in `placement.rs`), while the actor's capsule overlaps it and is pushed out upward. So the actor
  stands where the author did not put it. Candidates: land the placement on the canopy, as physics
  will, or refuse forest cells for actors. Confirmed by running (PAN89's probe: Marcus placed at the
  playground's tree line stood at y 2.01, over ground near 0).
- **I65** The driver's plans fail when the author uses the machine during a run: the real pointer
  moving over the game's window sends its own `CursorMoved` beside the plan's, and a blanked or
  covered screen makes a screenshot come back empty. On battery the author has to move the mouse now
  and then to keep the screen from blanking. Both happened in PAN16b's run of `smoke.py`: an empty
  `cut.png`, then 2,009 scenery elements where 2,008 were expected, after the pointer moved during a
  placement. Candidates, in `bevy_remote_driver`: drop the OS's pointer events while a plan drives,
  keeping only those it injects; and hold the display awake for the run (as `caffeinate -d` does on
  macOS), or read the frame from the render target rather than the screen. Seen by the author; the
  causes read, not run. Again in PAN4b's directory run, the author's mouse moving: a click on a wall
  row after `text_property`'s saves left the choice on `SpearTrap`; `smoke.py` alone, untouched,
  passed.
- **I67** Navigation takes a footpath from a terrain effect's look: a cell is a path when its effect
  is cobbled (`footpaths` in `panoply_nav`'s `input.rs`), as faery took its road and stone. The
  author expects two dirt effects that look the same but navigate differently, a trail through a
  forest (a path) and a patch with no grass (not one), which the look cannot tell apart. Candidate:
  a field on the terrain effect entry (`Surface`) saying whether it is a footpath, set on the roads
  and trails, which the capture reads through the precinct's effect table rather than the vertex
  attributes. Discussed with the author.
- **I68** Roofs have navigation polygons: shingles under about 45° pass the walkable slope
  (`WALKABLE_NORMAL_Y`), though no route reaches them. A click on a roof makes it the goal, and the
  route ends at the reachable point nearest it, which may be the floor under it indoors rather than
  the ground outside, as a click on a wall did before D109. Candidates: leave roofs out of the mesh
  (an element's collider kind, or polygons no route can reach), or treat a click on an unreachable
  surface as a wall click. Seen by the author in the navigation view; the click read, not run.
- **I69** Feathers' checkbox squeezes its box when its caption is wider than the space it is given:
  the outline node has a fixed width and height but the default `flex_shrink` (`checkbox.rs`), so in
  the actor features' two-column grid `FacialHairMuttonChops` narrows its box to a sliver. The fix
  upstream: `flex_shrink: 0` on the outline
  ([bevy#26630](https://github.com/bevyengine/bevy/issues/26630)). Panoply cannot set it meanwhile
  without matching the node by position, since its marker (`CheckboxOutline`) is private. The
  caption then overflows its column rather than squeezing the box; how the grid should take long
  keys is a separate question. Seen by the author; the cause read in `checkbox.rs`.
- **I70** Whether an actor can climb onto furniture at sitting height (benches, hay bales, about
  0.45 m), above R105's 0.25 m step. The author leans to yes, with resistance: slower than walking,
  perhaps a clip of its own, rather than the stride that takes a curb. A new feature, not part of
  stepping. Discussed with the author.
- **I71** Every launch warns that `editor.history.undo` and `.redo` read `KeyZ` twice: `undo.rs`
  binds each once with Ctrl and once with Super, as it should. A false positive in
  `bevy_action_map`: its duplicate check (`plan.rs`, `DuplicateBinding`) compares a binding's
  `input` and not its `chord`, where `.with()` puts the modifiers, so two chords of one key count as
  one binding. The fix is in the mapper, comparing the chord too; then bump the lock here. Panoply
  has nothing to change. Seen in every run's log; the cause read in `plan.rs` and `builder.rs`.
- **I72** Five portals have no target, in faery's precincts as in Panoply's: in the playground,
  `sp1`, `mbep1` and `mbep2` (`p000-p000`) and `kwbp0` (`p002-p000`) name no realm; in
  `holm-underground/p016-p013`, a portal with no instance id targets `holm-overland` at `[0, 0, 0]`.
  Candidates: set them by hand once PAN4d's portal chooser lands, or delete the test portals no one
  needs. Read in the precinct files by `repair_portal_targets.mts` (faery's `scripts/`), which
  restored the targets the converter had zeroed.
- **I73** `plans/ablate.py`'s `camera inactive` panics the app when it switches the primary camera
  back on: `prepare_lights` unwraps the camera's shadow cascades (`light.rs:1918`), which
  `build_directional_light_cascades` builds only for cameras already active, and a BRP write lands
  after it in the frame. Any camera's `is_active` set from a plan does the same; the game, setting
  none, is safe. Candidates: measure without rendering some other way, or report it upstream, the
  cascades lookup skipping a view it has none for. Confirmed by running (PAN4b's portal ablation).
- **I75** A SAGA native declares its parameters twice, as a `HostParam` list at registration and in
  the order of its `ctx.arg()` calls, and a mismatch shows only when it runs (`call_native` checks
  the result's slot count, not the arguments). Candidate: register natives from their Rust
  signature, `|v: Vec3, k: f32| -> f32`, through a trait over function types as Bevy's systems are,
  deriving both the declared types and the reads. Bevy's reflected functions (`IntoFunction`) box
  each argument, the cost value slots removed. Read, not run.
- **I76** SAGA's promise that no script panics is tested only on hand-picked inputs
  (`tests/no_panic.rs`). Candidate: a `cargo-fuzz` target compiling arbitrary formulas and running
  what compiles, a new dependency for the author to approve. Read, not run.
- **I77** SAGA's emitter rebuilds a struct's layout from its `TypeInfo` at every field access
  (`Emitter::field`, `emit.rs`), compile time only. Candidate: cache layouts in `HostState` by
  `TypeId`, perhaps with I75. Read, not run.
- **I78** SAGA formulas compile as their asset loads, on the assumption that compiling is cheap
  enough for loading to stay bound by I/O; nothing has measured it. Proposed: count the formulas the
  game loads (exemplar catalogs' `when`s, any in precincts), time a realistic formula's compile in a
  release-mode test, and compare the product with a precinct's load time, the numbers going to
  [notes.md](notes.md). If compiling shows, the first remedy is compiling a formula on its first
  evaluation; a bytecode cache comes after, keyed by the source's hash and a fingerprint of the
  host, since bytecode holds host member indices and layouts' offsets. Not measured.
- **I79** A reload that arrives after the editor's save barrier lifts overwrites edits made since
  the save. The barrier waits `SAVE_WAIT_TIMEOUT` (1 s, `unsaved.rs`) for the watcher to report the
  saved file, on the assumption that it reports within a fraction of a second; in PAN107's directory
  run it reported after 1.27 s. So `smoke.py`'s `floor_entries` saved, timed out ("No reload after
  saving"), undid the `raise` edit, and then the late reload put the saved `raise: 0.5` back, which
  the next save wrote. Candidates: a longer timeout, or the real fix, a reload of an asset edited
  since its save not replacing it. Confirmed by running (the run's `app.log`: save 07.823, timeout
  08.829, undo 08.996, reload 09.092, save 09.153).
- **I81** Combat, the first fun risk ([goals.md](goals.md)), waits on SAGA's reactive runtime:
  PAN111 needs X53, whose gate is saga.md's Order of work (whose steps left are PAN71 and PAN105),
  so the riskiest test of fun comes after the riskiest engine work rather than before it. Candidate:
  PAN111 with native skills whose numbers and timings are assets that reload, as its entry already
  asks, its formulas left to X53; D115 allows native code with a reason, and a fun test that must
  come early is one, for a prototype. PAN111a starts sooner, with health and a plain attack, and no
  formulas. Read, not run.
- **I82** A formula reading an instance whose precinct is not loaded suspends, and each consumer
  falls back silently in its own way ([saga.md](saga.md), Values): a cell keeps its last value, a
  condition is false, an effect is discarded. An author cannot see that a quest's condition is false
  only because its target is unloaded. Candidate: a suspension is visible, logged once per formula
  and target, and marked on the formula in the editor, with the chunk that first reads across
  precincts. Read, not run.
- **I83** PAN105's proof is its first customer, an animation's `when`, a handful of cells; nothing
  measures the reaction passes at the size [goals.md](goals.md)'s Scale implies (a dense precinct's
  dozen actors, doors and containers, each with formulas, across the simulated precincts), and X90's
  gate trips only once the cost shows in play. Candidate: a synthetic case in `plans/perf.py`,
  thousands of cells polling, with a spatial memo (`proximity`) under moving actors, so that both
  the polling cost and how far a spatial read's change ripples are numbers before content depends on
  them. Read, not run.
- **I84** An instance whose only collider is animated cannot be picked in the world: an animated
  collider is not built until PAN59 makes colliders follow their nodes, and picking and the
  footprint take only `Solid` and `Marker` colliders (`scenery_colliders.rs`, `footprint`). Placing
  `SpearTrapProximity` (PAN105) needed the Go To filter's unlabeled instances to select it.
  Candidate: an instance with no pickable collider is picked by its model's bounds. Seen by the
  author.
- **I85** Underground realms have no ceiling, so an actor that physics lifts (a collider rising
  under it, as faery's spear trap tossed the player) can end up on top of the walls, in the
  cutaway's black rock. A flat ceiling does not fit tiers joined by ramps. Candidates: ceilings
  drawn with the floor tool (PAN95), with no mesh, an editor overlay toggled from Show, and a
  collision group that the actor controller meets and the world pick and cutaways leave out, a
  ramp's as a `Ramp` collider; or ceilings derived from each floor region's tier level plus a fixed
  headroom, if dungeon tiers are always further apart than that headroom. That spacing decides
  between them. Read, not run. faery's necropolis (`docs/faery-screenshots/necropolis.png`, at
  holm-underground 1094, 880) answers the spacing: tiers a metre or two apart, side by side rather
  than stacked, a raised floor meeting the tops of the walls of the room below, joined by short
  stairs; outside the walls is solid, drawn black. Neither ceiling covers a wall top, which has no
  floor region. A third candidate: the outside is solid, so in an underground realm (a flag on the
  realm) wall colliders reach well above any toss, or the cells with no floor get a tall blocking
  volume, leaving no wall top to land on. Unchecked: the invisible lip that puts where a raised
  floor meets a wall's top flush.
- **I87** `plans/scroll.py`'s check that the walk creates no pipelines misses most of the walk: the
  walk starts near frame 70, and the hitch log names pipelines only after `SKIP_FRAMES` (240). With
  the log naming them from frame 30, the walk created 10 or 11, among them `SKINNED` variants of
  `opaque_mesh_pipeline` and `pbr_opaque_mesh_pipeline`, at frames 70, 133 and 229 to 240, each a
  single frame of 50 to 130 ms. So startup's warm-up does not cover skinned meshes. Candidates:
  count pipelines from the walk's start, not from a frame number; warm up the skinned variants. Run.
- **I88** `plans/ablate.py`'s `camera inactive` experiment ended the app (exit code 0, nothing in
  its log) at a spot in the playground's lair, (23, 23). Not tried again at the plan's own
  locations. Run once.
- **I89** An exemplar may extend one of another kind, and nothing reports it: the sarcophagi, walls,
  extended `furnishings.exem.json#Proto.Container`, a fixture, until PAN104c gave them
  `Proto.WallContainer`. It should be an error as the catalog resolves `extends`.
- **I90** An instance whose `SceneryAnimations` move more than one of its models binds only the last
  to spawn: `bind_scenery_animations` runs per model and inserts the instance's one
  `BoundAnimations`, so the second replaces the first, and the first's cells are dropped with it. No
  instance animates two models yet; the switches animate the lever and not the wall behind it.
- **I91** The editor cannot delete a precinct: one emptied of everything is saved as an empty file,
  and stays in its realm's precinct index (PAN100), so the game loads it for nothing. Candidate:
  saving an empty precinct removes its file and its index line. Read, not run.
- **I92** `plans/scenery.py`'s selection step once found the instance filter's Fixture still checked
  after clicking Wall and then Fixture (step 300), in PAN100's run; the plan passed when run again,
  and the log held no error. Perhaps the second click lands before the menu settles from the first.
  Seen once by running; the cause unconfirmed.
- **I93** The selection outline of a scenery element may be drawn off the element in any precinct
  but (0, 0): `element_outline` (`instance_selection.rs`) places the footprint at
  `SceneryElement::position`, which is relative to the precinct, on an overlay with no parent, so in
  the world's coordinates. The instance gizmo is placed by the element's `GlobalTransform`, so the
  two would part. Read, not run.
- **I94** Erasing a row of walls takes choosing `(erase)` in the wall tool's list, then the wall
  again, or deleting each in selection mode. Candidates: Alt (Option) held during a drag erases the
  rectangle whatever is chosen, though some Linux window managers take Alt-drag; or Delete removing
  what a rectangle selection holds. Found by the author repairing two precincts (PAN92).
- **I95** On a laptop with tap-to-click, a tap while scrolling with two fingers places walls,
  unnoticed until later, when undoing them would undo the work since. Candidate: the wall tool
  ignores a press within about 300 ms of a scroll. Deleting them in selection mode loses nothing.
  Found by the author (PAN92).
- **I96** The actor tool places an actor over ground with no colliders, such as a parcel with no
  terrain: with nothing under the pointer, the placement falls back to the tier's plane
  (`PlacementGesture::update`). The actor never starts its physics, since `start_actor_physics`
  waits for a ray down to meet something, so it gets no collider and cannot be picked; the instance
  list still selects it. The instance gizmo refuses such a move (PAN92). Read, not run.
- **I99** A scenery element marked `SceneryElementRebuildAspects` and despawned in the same frame
  panics: `update_se_aspects` queues `UpdateAspects` on it, and the command meets the despawned
  entity ("Entity despawned: The entity with ID 39021v0 is invalid"), which the default error
  handler turns into a panic. Seen once, in `plans/scenery.py`'s walls step (the release of a drag,
  line 218), while a second copy of the game was open and the author was closing it, which may have
  sent the run stray input; the run alone passed, and its log was overwritten, so what despawned the
  element is unknown. Candidate: `queue_handled` for `UpdateAspects`, as for any command on an
  entity something else may despawn. Run, not reproduced (PAN28e).
- **I103** New, Clone and Rename of exemplars (roadmap's PAN28g) cannot work in memory: Bevy gives
  an asset a path only by loading it, and has no public way to add a label to a loaded catalog
  (`get_or_create_path_handle` is `pub(crate)`), while precincts, tools and property roots name
  exemplars by `file#Label`. Loading a label the file lacks reloads the whole catalog, losing its
  unsaved edits, then fails with `MissingLabel`. Candidates: write each creation or rename through
  to the file at once, with undo actions that write files; or catalogs that own their exemplars as a
  map, an exemplar named by catalog and name rather than by a labeled asset, the precinct format
  unchanged, so creating and renaming are edits like any other. The second also drops the aliases'
  duplicate assets (`Exemplar::edit`'s `ptr_eq` scan) and the loader's Bevy #10549 workaround, and
  would cover `EntryCatalog` too, which has the same limit. glTFs keep labels: Panoply only reads
  them. Read in the locked commit's `bevy_asset`. A third, proposed on the Bevy Discord: an upstream
  `AssetServer::reserve_path_handle`, giving a path its handle without a load, the asset then
  inserted under it and kept by the catalog; a later load of the file matches the label to it. As
  proposed it leaves the handle `NotLoaded`, and `load` requests a load in that state (`info.rs`,
  `HandleLoadingMode::Request`), which reloads the whole catalog, so the reservation must also
  record the asset as loaded. Filed as
  [bevy#26692](https://github.com/bevyengine/bevy/issues/26692). Also: PAN28f and PAN28g are reused
  ids in the roadmap, both landed (changelog); letters from n on are free.
- **I104** A marker's pins hide behind walls and floors, though its other overlays show through,
  fainter, as the overlay crate draws them where hidden. The pins are `StandardMaterial` quads,
  depth-tested, while a path's points are handles picked in screen space since PAN102c, so a hidden
  point can still be clicked. Candidates: a material for the pins that draws a faint pass over what
  hides them, as an overlay's underlay does; or the pin as an overlay shape, if the crate takes a
  texture. Seen by the author in the editor.
- **I106** The editor's Cut setting is not saved with the other settings: it resets on the next
  launch. Seen by the author.
- **I107** Markers' overlays cannot be turned off, so the ground under a marker cannot be seen in
  its true color, as when judging a terrain texture. Seen by the author in the editor.
- **I108** Many instances in `holm-underground` cannot be picked, though the same exemplars are
  picked above ground: furniture such as tables and chairs, not animated, with colliders. Those that
  fail stand below y = 0, so picking may stop at a ground plane or clamp its ray there. Not
  investigated. Seen by the author.
- **I110** The guardsman's `Dance1` puts his arm through the lair's wall at his path's north-east
  corner: the clip, AI-generated, wanders from the origin, the generator ignoring prompts to dance
  in place. Candidates: a clip that stays in place, or a pose corner further from the wall. Seen by
  the author (PAN134a).
- **I111** How an actor responds to a goal's failure is undecided: today the leaf fails, its
  Sequence fails, and the root warns and leaves the actor idle for good. The way to decide is to
  provoke failures in play and judge what reads right dramatically, character by character, before
  committing to a mechanism. Discussed with the author (PAN134a). Settled for a `Random`, which
  picks another child (D135); open for the rest.
  - Responses to try: emote, as the character would (a shrug, a curse, a remark); wait and retry; do
    something else; give up and go home; for a scheduled NPC no one is watching, arrive anyway, as
    Bethesda's RPGs teleport a stuck NPC.
  - Failures to provoke: the player standing in the guard's doorway; a door locked after the route
    was planned; a fixture another actor holds; a target across water. They go in one of the goal
    lab's stages (roadmap, Goals), one actor per failure on a single Travel: a doorway one actor
    wide, a fenced pen with no way out (built: `lab.enclosed.actor` inside, bound for
    `lab.enclosed.exterior`), and a door and a pond once PAN59 and PAN40 land.
  - Mechanisms, from prior art: try/catch, the tree's own children as the body and another relation
    as the fallbacks, which assumes one response per failure; a higher-priority goal whose `when`
    reads the failure, which needs the failure as data. Behavior trees handle failure in the parent
    composite: a selector (R51's `ranked`) is try/catch with ordered fallbacks, and branches tell
    failures apart by conditions on state, not by kind of failure, a failing goal writing down why
    (Unreal's blackboard) only when a branch needs it. GOAP records the cause in working memory and
    replans around it. Utility AI scores a recent failure down, or puts it on cooldown, so something
    else wins; The Sims shows the failure as a balloon, so it reads as character, not a bug.
  - A failed root left idle for good is the one response that is plainly wrong; a retry after a
    delay is the smallest default.
  - The author's lean (PAN134c): a `Fallback [ ... ]` relation any goal may have, beside its
    `Subgoals`, as a try/catch whose body is the goal and whose catch is the fallback. Several
    children run as one response in steps, an implicit sequence; alternatives are a Fallback nested
    in the fallback. Open: whether a fallback that ends satisfies the goal, the failure caught, or
    plays and passes the failure up.
- **I112** Travel turns on a dime at each waypoint, which suits a test but not an actor walking a
  patrol, whose turns would be softened, rounding the corner. Candidates: a turn radius in
  `travel_actors` at a pace's speed, or cutting the corner once within a distance of it, as `passed`
  already allows past a waypoint. Seen by the author in the guardsman's walk (PAN134a).
- **I113** PAN134h does not say what an interrupted patrol does once it resumes: start again from
  the first point, go on to the point it was heading for, or go to the path's nearest point. faery's
  `Patrol` was a looping Sequence of Travels, so it did whatever resetting a pre-empted Sequence
  did; here that is PAN134b's (R50). Raised by the author (PAN134a).
- **I114** One or two contours were authored in a rotation other than 0, so their thumbnails in
  PAN39's chooser show the back of the slope, not the face that identifies them. Left unfixed when
  too much map data used them. A script can now fix each mechanically: rotate its height and flora
  arrays to rotation 0 in `terrain.contours`, then shift the rotation of every parcel using it in
  each `.terrain` map by the same quarter-turns, leaving the world unchanged. The script can also
  find them: contours fit together by a standard edge profile (flat, small step of 2 m, large step
  of 4 m, small corner, large corner), so each contour's edge heights give its profile, and a rule
  gives its rotation: the high side away from the thumbnail camera, which looks toward +x+z
  (`contour_thumbnails.rs`), so a corner's high corner at +x+z and a step's high edge at +x or +z,
  the rule fixing which. Contours fitting no profile are listed for the author rather than turned.
  Raised by the author (PAN39).
- **I115** Placing a contour from PAN39's chooser keeps the parcel's rotation, so a contour that
  fits needs Rotate until its edges meet the neighbours'. With I114's edge profiles, a click could
  instead pick the rotation whose edges match the neighbouring parcels, keeping the current one when
  none or several match. Raised in discussion (PAN39).
- **I116** Quitting with Cmd+Q, which exits at once, sometimes hangs about 10 s (a beachball) before
  the window closes: five times while trying PAN39's build, each after at least 30 s of use, then
  not in ten runs more. Plan runs, which quit by Escape, have not hung. Unknown whether PAN39 causes
  it: the hangs came after its thumbnails had long finished, so not its pipelines compiling. Settled
  by where the app waits: during the next hang, `sample panoply 5` in a terminal, or Activity
  Monitor's Sample Process, shows the stuck threads. Seen by the author, not reproduced.
- **I117** Zoomed all the way out, scenery floats in space past the edge of the loaded ground.
  Parcels and precincts load within the same radius of the viewpoint
  (`camera_distance() * 0.75 + 20`, `spawn_parcels`, `spawn_precincts`), but each rounds it out to
  its own size, so precincts (64 m) reach up to a precinct further than parcels (16 m). Seen by the
  author; the code read, not measured.

  The author would rather parcels reach further than precincts: when editing terrain, distant
  parcels show what work remains. Trees are what limits it, being costly to draw. faery drew them as
  billboards zoomed out in its editor, but with one tree image, so a biome's kinds of tree showed
  only up close. Candidates: distant parcels drawn with ground and water but no flora, or with
  impostors, one per tree model, rendered as the contour thumbnails are; and, at the least, parcels
  loaded under every loaded precinct, though that is more than the cache's 128 at the widest zoom.
  The editor zoomed out needs only to stay usable, not to match the game's frame rate, which is the
  one that matters; so trees out to the further reach may do, measured zoomed out rather than held
  to `plans/perf.py`'s stops.
- **I118** The view moves at one speed whatever the zoom (`CAMERA_SPEED`, `src/input.rs`), so zoomed
  out in the editor, crossing the map takes long. Candidate: scale the speed by the camera's
  distance over the game's, never below it, which leaves play unchanged. Raised by the author
  (PAN39).
