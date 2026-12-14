# Issues

Triage: findings awaiting the author's decision, whether to make each a chunk in
[roadmap.md](roadmap.md), a deferral or a decision, or to drop it. Each says whether it was
confirmed by running something or only by reading. Numbers are never reused.

**Next: I151.**

- **I4** A model and clip viewer, as faery's `catwalk` was (`../faery-catwalk`, Electron and
  three.js): load a glTF, pick a character in a multi-model file, play its clips from a menu.
  Undecided whether a Bevy version is worth it. If so, a candidate home is the editor's catalogs
  mode, previewing an archetype as the game assembles it, colors and features included, rather than
  a separate tool. PAN24's repairs and PAN186's outside clips make it more pressing. A smaller step:
  a component that plays a named clip on an actor in the game, set through the remote protocol (as
  `TravelTo` is) or a debug key, which shows a clip with the game's outlines, crossfades and layers,
  which catwalk cannot. Held items are another use: whether one clears the body through a clip, as
  Sigrid's broom does not while walking (I124).
- **I17** Every overrun run rewrites the terrain textures (`assets/terrain/textures/*.ktx2`, 14
  files) and `assets/terrain/models-new/temperate.glb` with different bytes, sizes shifting under
  1%, though their sources and `pipeline.ts` are unchanged; no difference shows. Likely a
  nondeterministic encoder; each run leaves unrelated binary changes to revert. Part of the
  discussion of replacing overrun. Confirmed by running (`git diff --stat` after a run). It does not
  happen when the author runs overrun by hand.
- **I52** faery chose scenery tools by key, `w` for walls and `f` for floors
  (`SceneryEditPanel.tsx`, `createShortcuts`), which Panoply leaves out: W is the editor camera's
  forward (`ViewpointControl` in `src/input.rs`), so tool keys need other letters, or a modifier.
  Read, not run.
- **I57** `plans/smoke.py` failed in PAN74a's directory run at `fixture_tool`: a drag to the right
  read 160° where 270° is expected (`FacingReadout`). It had passed alone with the same code. Two
  candidates, neither checked: actors embedded by the floor test's raise (PAN152) slowing frames
  past the drag's three-frame wait, or the hitch log scroll.py leaves on for later plans (PAN158).
- **I60** A terrain effect's `Effect` shows in the property editor as its bits, read-only (`2` for
  soil): `TerrainTypes` is a bitflags newtype over `u8`. Candidate: a checkbox per flag, as a map
  with keys from its type has a row per key. Seen in `plans/smoke.py`'s `terrain_effect_entry`
  screenshot (PAN74b); the aspect showed it the same.
- **I64** The actor tool places an actor among generated trees on the ground, and its physics then
  lifts it onto the canopy 2 m up (D39): the placement cast passes through the canopy (`cast_filter`
  in `placement.rs`), while the actor's capsule overlaps it and is pushed out upward. So the actor
  stands where the author did not put it. Candidates: land the placement on the canopy, as physics
  will, or refuse forest cells for actors. Confirmed by running (PAN89's probe: Marcus placed at the
  playground's tree line stood at y 2.01, over ground near 0).
- **I67** Navigation takes a footpath from a terrain effect's look: a cell is a path when its effect
  is cobbled (`footpaths` in `panoply_nav`'s `input.rs`), as faery took its road and stone. The
  author expects two dirt effects that look the same but navigate differently, a trail through a
  forest (a path) and a patch with no grass (not one), which the look cannot tell apart. Candidate:
  a field on the terrain effect entry (`Surface`) saying whether it is a footpath, set on the roads
  and trails, which the capture reads through the precinct's effect table rather than the vertex
  attributes. Discussed with the author.
- **I81** Combat, the first fun risk ([goals.md](goals.md)), waits on SAGA's reactive runtime:
  PAN111 needs X53, whose gate is saga.md's Order of work (whose steps left are PAN71 and PAN105),
  so the riskiest test of fun comes after the riskiest engine work rather than before it. Candidate:
  PAN111 with native skills whose numbers and timings are assets that reload, as its entry already
  asks, its formulas left to X53; D115 allows native code with a reason, and a fun test that must
  come early is one, for a prototype. PAN111a starts sooner, with health and a plain attack, and no
  formulas. Read, not run.
- **I87** `plans/scroll.py`'s check that the walk creates no pipelines misses most of the walk: the
  walk starts near frame 70, and the hitch log names pipelines only after `SKIP_FRAMES` (240). With
  the log naming them from frame 30, the walk created 10 or 11, among them `SKINNED` variants of
  `opaque_mesh_pipeline` and `pbr_opaque_mesh_pipeline`, at frames 70, 133 and 229 to 240, each a
  single frame of 50 to 130 ms. So startup's warm-up does not cover skinned meshes. Candidates:
  count pipelines from the walk's start, not from a frame number; warm up the skinned variants. Run.
- **I91** The editor cannot delete a precinct: one emptied of everything is saved as an empty file,
  and stays in its realm's precinct index (PAN100), so the game loads it for nothing. Candidate:
  saving an empty precinct removes its file and its index line. Read, not run.
- **I93** The selection outline of a scenery element may be drawn off the element in any precinct
  but (0, 0): `element_outline` (`instance_selection.rs`) places the footprint at
  `SceneryElement::position`, which is relative to the precinct, on an overlay with no parent, so in
  the world's coordinates. The instance gizmo is placed by the element's `GlobalTransform`, so the
  two would part. Read, not run.
- **I95** On a laptop with tap-to-click, a tap while scrolling with two fingers places walls,
  unnoticed until later, when undoing them would undo the work since. Candidate: the wall tool
  ignores a press within about 300 ms of a scroll. Deleting them in selection mode loses nothing.
  Found by the author (PAN92).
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
  record the asset as loaded. Landed as `AssetServer::add_with_path`
  ([bevy#26696](https://github.com/bevyengine/bevy/pull/26696)), which sends the asset through a
  loader's path, so it should read as loaded; unchecked at runtime (PAN190). Also: PAN28f and PAN28g
  are reused ids in the roadmap, both landed (changelog); letters from n on are free.
- **I104** A marker's pins hide behind walls and floors, though its other overlays show through,
  fainter, as the overlay crate draws them where hidden. The pins are `StandardMaterial` quads,
  depth-tested, while a path's points are handles picked in screen space since PAN102c, so a hidden
  point can still be clicked. Candidates: a material for the pins that draws a faint pass over what
  hides them, as an overlay's underlay does; or the pin as an overlay shape, if the crate takes a
  texture. Seen by the author in the editor.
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
    `lab.enclosed.exterior`), a door (the path stage's pen has one, since PAN16j), and a pond once
    PAN40 lands.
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
- **I115** Placing a contour from PAN39's chooser keeps the parcel's rotation, so a contour that
  fits needs Rotate until its edges meet the neighbours'. Contours fit together by a standard edge
  profile (flat, a 2 m or 4 m step, a small or large corner), read from each contour's edge heights,
  so a click could instead pick the rotation whose edges match the neighbouring parcels, keeping the
  current one when none or several match. Raised in discussion (PAN39).
- **I119** Chair backs are hard to pick in the editor: they have no collider, on purpose, since
  navigation does not need one and it would get in the way, but the editor's pick meets only
  colliders. Candidate: a collider in a group only the pick meets, as the canopy is a group of its
  own. Raised by the author.
- **I125** The game's modal dialogs (`panoply_game_ui`'s `modal.rs`, D155) carry no accessibility
  role, where Bevy's modal gives a `Role::Dialog` node: Bevy no longer re-exports `accesskit`, so
  the fork would need it as a dependency, at Bevy's version. Nothing in Panoply reads roles yet.
  Read, not run (PAN128).
- **I127** A feathers text input given `InteractionDisabled` stays editable: `text_input.rs`'s
  `update_text_input_styles` would make it read-only, but its query asks the input for
  `InheritableThemeTextColor`, which the scene puts on the container only. `disable_inherited_rows`
  makes inherited rows' inputs read-only itself, which goes once Bevy fixes it; an upstream report
  for the author. Found by typing into an inherited pane's key, confirmed by reading (PAN78a).
- **I128** Previewing a writing from the editor: a button in the `Writing` pane, reusing the eye
  icon, that opens the reader on the selected instance's text, perhaps shown on any aspect whose
  type carries an attribute naming the preview. Checking a sign now takes seven steps: travel to it,
  select it, edit its text, enter play, travel to the nearest bookmark, walk to it, press E. Not for
  PAN78d. Found by trying the reader (PAN78d).
- **I129** Pasting on Aerdra under Wayland: `system_clipboard` (PAN78d) reaches the system
  clipboard, but Bevy's Wayland clipboard needs its `wayland` feature too, which forwards to
  `bevy_clipboard/wayland`; without it, paste may work only under X11 or XWayland. Read in Bevy's
  `bevy_internal/Cargo.toml`, not run on Aerdra.
- **I130** A goal's missing marker can mean three things it cannot tell apart: the label's precinct
  is not loaded yet, the label is in another precinct (the playground's copy of Sigrid, whose
  package names `tambry.sigrid.sweep`), or no instance has it (a typo). Each wants its own answer:
  wait quietly, say nothing, warn at once. `InstanceIndex` maps each label to its realm and
  precinct, but it lives in `panoply_editor`, so reading it at runtime means moving it or what it
  holds out of the editor. For now a missing marker warns after 3 s, whichever it is. Found by
  reading, and by the warning in play.
- **I132** Bevy's sliced UI image mirrors its texture under `flip_x` or `flip_y` but not its
  `TextureSlicer` border (`ui_texture_slice_pipeline.rs`, the atlas corners swapped before
  `compute_texture_slices`), so a flipped image with unequal insets draws each end's art in the
  other end's slice, squeezed and stretched. The speech card's mirrored rule halves swap their
  insets themselves (`rule_half` in `speech.rs`), which goes once Bevy mirrors the border too. An
  upstream report for the author. Seen in the speech card's left halves, confirmed by reading.
- **I133** PAN190's Bevy bump (`a35f1b5` to `d2a69a4`, 188 commits) made `perf.py`'s stops 80 to 128
  and townsfolk about 0.2 to 0.4 ms slower on Falryn: 128 at 8.08 ms against 7.70 and 7.66 in the
  day's two runs before. Not the inspector: with it off, the stops came within 0.1 ms of the run
  with it on, the editor stop 0.17 ms faster without it (9.29 against 9.46). Candidates among the
  commits: Taffy 16 (#26647), parley 0.13 (#26512), contiguous batching and indexed change tracking
  (#26643), subpixel text positioning (#26010). The run that settles it: `perf.py` against Bevy at a
  midpoint of the range, bisecting while the stop at 128 stays over 7.9 ms.
- **I135** The target's ring (`target.rs`) is faery's `TargetingCircle` as it was, two flat yellow
  rings pulsing in opacity and size, unlit and blended, a stand-in for the design in
  [portraits.md](portraits.md), Target ring. Seen by the author (PAN192).
- **I136** `plans/actors.py`'s `check_lab_wander` failed in PAN192's directory run: the wander actor's
  last two spots were 0.37 m apart (`[2.66, 231.04]`, `[2.87, 230.73]`), under the 0.5 m it
  asks. It passed alone minutes before on the same code. Candidates, neither checked: the plan
  counts as a spot where a failed route ended (`RouteTo` gone, the actor barely moved) before the
  tree's next try; or two random samples landing that close. Run.
- **I138** Bevy's render debug overlay (`bevy_dev_tools`'s `render_debug.rs`, `update_overlay`, in
  `Update`) panics when a camera is despawned on the frame it first sees it: it queues
  `insert(RenderDebugOverlay)` on every camera lacking one, and the default error handler panics
  when the despawn applies first. The portrait trial does it at launch with `PORTRAITS=once`,
  replacing its row as actors load, before its cameras draw. `main.rs` disables the plugin, which
  nothing uses (its keys are off by default), until Bevy fixes it. An upstream report for the
  author: `try_insert` there. Confirmed by running, with a probe naming the despawning path
  (PAN191).
- **I140** The entity inspector (PAN190) covers the portrait being tuned in it, so `PortraitStyle`
  cannot be watched while edited. Seen by the author (PAN163c).
- **I141** A portrait's outline thins with its species' framing: `outline_width` is in mesh units,
  one outline material for every portrait, so a canine framed from further off (PAN191) has outlines
  under half a human's on screen. Scaling the width by the framing's distance over the style's, an
  outline material per framing, would even them. Seen by the author (PAN163c).
- **I144** `perf.py` on Falryn runs 0.5 to 0.7 ms a stop above PAN156's line with the code
  unchanged, and no cleanup short of a reboot brought it back ([notes.md](notes.md), drift). Settled
  by a reboot, then `perf.py` at HEAD: back near 8.4 ms at `16_16` puts it on the desktop, and a
  reboot joins the cleanup; still up points at the code since PAN156's run, or the machine. Run
  (PAN197). PAN106a's run read 0.4 to 0.7 ms a stop above PAN203's from the same day, within the
  day's spread (`a065fff`), adding no per-frame work with no screen open. PAN134p's read 0.55 ms a
  stop above PAN207's (`2779cde` against `9cf879b`), as `da65fe9` read above `524efe6`; its goals
  run only in the goal lab, beyond the stops' load radius.
- **I145** A preview pane in the asset file picker (PAN204) for kinds a thumbnail cannot show: a
  sound played as its row is selected, with a play button; an image shown larger than its row's
  thumbnail. Raised by the author.
- **I148** The grinding wheel has no way for its operator to turn it: a clip of cranking or
  pedalling would have to keep time with the wheel, which has no pedals. Options: the wheel turns
  from the operator's clip phase (its angle a whole number of turns per loop of the clip); it spins
  while in use, with no crank shown; a second actor cranks it. `SceneryAnimations`
  (`panoply_scenery`) is there to build on. Raised by the author (PAN134p).
- **I150** A plan's failed assertion ends a bevy-remote-driver run with a traceback from `run_plan`
  (`run.py`), so the plans after it never run, though the driver's help says a failed plan does not
  stop the rest. Run (PAN133's plans, `actors.py` first of five).
