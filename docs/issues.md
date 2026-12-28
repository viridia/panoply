# Issues

Triage: findings awaiting the author's decision, whether to make each a chunk in
[roadmap.md](roadmap.md), a deferral or a decision, or to drop it. Each says whether it was
confirmed by running something or only by reading. Numbers are never reused.

**Next: I191.**

- **I4** A model and clip viewer, as faery's `catwalk` was (`../faery-catwalk`, Electron and
  three.js): load a glTF, pick a character in a multi-model file, play its clips from a menu.
  Undecided whether a Bevy version is worth it. If so, a candidate home is the editor's catalogs
  mode, previewing an archetype as the game assembles it, colors and features included, rather than
  a separate tool. PAN24's repairs and PAN186's outside clips make it more pressing. A smaller step:
  a component that plays a named clip on an actor in the game, set through the remote protocol (as
  `TravelTo` is) or a debug key, which shows a clip with the game's outlines, crossfades and layers,
  which catwalk cannot. Held items are another use: whether one clears the body through a clip, as
  Sigrid's broom does not while walking (I124).
- **I17** The terrain textures (`assets/terrain/textures/*.ktx2`) and
  `assets/terrain/models-new/temperate.glb` change bytes, though not looks, when the author and an
  agent take turns running overrun. The two run different Nodes: `pipeline.ts` compresses with
  Node's `zlib`, and Homebrew's Node (26.6.0, zlib 1.2.12) and nvm's (26.13.0, Chromium's zlib)
  compress the same data differently. The committed textures match Homebrew's exactly and nvm's, the
  agent's, not at all. Confirmed by running, for the textures; `temperate.glb` is presumed the same.
  Candidates: compress with a JavaScript library (`fflate`), the same under any Node and on Aerdra;
  or run the pipeline under one pinned Node.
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
  (#26643), subpixel text positioning (#26010). PAN211's bump (to `1370959`) took 0.2 to 0.3 ms off
  most stops but left 128 at 8.19, against 8.24 to 8.34 that day. The run that settles it: `perf.py`
  against Bevy at a midpoint of the range, bisecting while the stop at 128 stays over 7.9 ms.
- **I135** The target's ring (`target.rs`) is faery's `TargetingCircle` as it was, two flat yellow
  rings pulsing in opacity and size, unlit and blended, a stand-in for the design in
  [portraits.md](portraits.md), Target ring. Seen by the author (PAN192).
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
- **I151** The editor's list filters are lost on switching modes: the panel is respawned for each
  mode (`PanelBody` in `shell.rs`), and the filter's text lives only in its text box (`chooser.rs`).
  Switching scenery tools respawns the list too, so likely loses it the same way. Candidate: keep
  each list's filter text in a resource, as `choices` keeps each tool's selection, and spawn the box
  with it. Seen by the author; the cause read, not run.
- **I153** The sun's glint on water shows fine stripes inside its larger patches, at distance 20 and
  closer. Seen in PAN81's screenshots and in October's. Likely the normal map's 8 bits: one step of
  it changes the sharp highlight visibly. Not checked. If so, a larger `glint_size` hides it, and a
  16-bit normal map cures it.
- **I154** Bevy's entity inspector ignores a `Step` on a `Vec3` field, so the arrows move
  `PortraitStyle`'s and `PortraitFraming`'s `aim` by a meter. `children` in `bevy_inspector`'s
  `details_panel/walk.rs` hands a field's step, range, precision and unit on to list items and an
  `Option`'s value, but not to a struct's fields, which is how it walks a `Vec3`. An upstream fix;
  until then Shift and Alt with the Up and Down keys scale the step, or type the number. The
  property editor is not affected for a `Vec3`, but is for a `Vec2` (`Portal`'s `size`). The
  inspector also makes a `ValueRange` only a `HardLimit`; as a `SoftLimit` too, it would show a
  slider and drag at a speed to suit the range. Read, not run.
- **I155** A `Travel` to a fixture or its marks searches a route to each mark as the goal is
  evaluated (`choose_stand` in `travel.rs`), outside the queue and its budget (D188), then asks for
  the route it chose, which is searched again. So a village's workers all setting out as its mesh is
  built, each retrying every 0.5 s until then, may search in one frame. Candidates: the goal asks
  the queue to choose among its points, its stand being the end of the route that comes back; or
  leave it, if a measurement shows no hitch. PAN215 changes the same function. Read, not run.
- **I156** faery's rect tool also acted on the scenery in the selected rect, on the current tier:
  Delete cleared it, and four arrows moved it a meter at a time, each undoable
  (`SelectSceneryRectMode.tsx`, `SceneryShiftControl.tsx`, `clearTierRect` and `shiftTier`).
  Panoply's rect tool only selects a rect (PAN77), which nothing uses yet, and edits cutaways apart
  from it (PAN76b). Candidate: a chunk of its own. Read, not run.
- **I157** Flora drawn in the editor rebuilds the canopies (D39) of the parcels that use the
  contour, but not their neighbors', whose flood fill looks 4 cells into them. So a clearing closed
  or opened across a parcel edge keeps its old cover until the parcel reloads. Candidate:
  `spawn_parcels` marks the neighbors of a parcel whose flora changed `ParcelFloraChanged` too.
  Read, not run.
- **I158** faery's terrain effect tool chose the effect under the pointer when clicked with Shift,
  Alt or Command held (`PlaceTerrainFxTool.ts`, `beginStroke`), to carry on a road without knowing
  its name. Panoply's tool (PAN98) does not, nor do its floor and wall tools, which could share the
  key. Read, not run.
- **I159** Narrow rivers and small lakes have the ocean's large waves and sea foam: `water.wesl`
  moves every water vertex by the same four waves, up to 0.2 m together, and draws foam along every
  shore. Candidate: both fade with distance from the nearest parcel of contour 0, the open water
  faery's `OceanSounds` went by: full within a parcel of it, so on the sea's shores, and calm two
  parcels away. Small lakes are shorelines back to back, with no contour 0, so they come out calm; a
  large lake counts as a small sea, as the author wants. The strength goes in the water mesh per
  vertex, as the current does, and going by distance leaves no seam between parcels. It depends on
  parcels two away, where a parcel now knows only its neighbors (`Parcel::contours`). Rivers beside
  land not yet filled in, which is contour 0 too, stay rough until it is filled. PAN212 changes the
  foam too. Raised by the author; the cause read, not run.
- **I163** The editor shows no asset's load errors: a dialogue file's, a SAGA module's or a
  catalog's reach only the console, so an author working in the editor misses them. A place for
  them, such as a list of the files that failed, each error clickable to its line, or a toast as one
  arrives. Raised by the author while writing dialogue (PAN226).
- **I167** There is one lying pose, face down with the head forward (`Dead`, where `Dying` ends),
  while `Knockdown` ends on the back with the head behind, on the humanoid and the dabori alike. So
  an actor killed while knocked down would flip end to end as `Dying` and `Dead` play. The author
  had meant to have several lying poses. Candidate: a pose on the back, held from `Knockdown`'s last
  frame, and an actor who dies lying down going straight to the dead pose of the way it lies. Seen
  by the author on the lab's dabori; the humanoid's measured from its clips (PAN230).
- **I168** A foe's aggro radius is a distance alone (`draw_aggro`), so a henchman notices the player
  through a wall or a floor. The arena is open grass, where it cannot show. Candidates: a ray from
  the foe's eyes, as R91's territorial monsters would want, or the nav mesh's distance. Only by
  reading (PAN111b).
- **I169** The first actor placed in a precinct that has no file yet is not placed: the click shows
  nothing, and the next click places one as usual, so two clicks gave one actor in `p001-p003`. Seen
  once, through the driver, placing the arena's henchmen; not looked into (PAN111b).
- **I171** A foe's swing starts on the beat its blow lands, and connects 0.24 to 0.42 s later, so
  the player's answer, a parry or a dodge, plays after the beat it was used on. An action queued to
  follow cuts it off as it starts, so one who plays fast never sees himself dodge. Candidate: start
  the swing early enough to connect on the beat, which the clock can foretell while an action plays
  out, though not while the player walks.
- **I172** How long a body lies where it fell is undecided. PAN198 makes bodies lootable, and an
  actor its precinct did not place goes when the precinct does (R7), but nothing says whether one
  goes sooner, once looted or after a time. The arena's stay until its next fight, or until the
  player leaves. Raised by the author (PAN234a).
- **I180** The plans run at each chunk's end take longer than the author would like: 7 min 57 s for
  the game's five on Falryn, of which `actors.py` is 4 min 6 s and `combat.py` 2 min 19 s, then 46 s
  for `perf.py`. The species' fights have since left `combat.py`, now 1 min 42 s, for `species.py`,
  42 s, which runs only when named. First, where those two spend their time, step by step. Run
  (PAN250).
- **I184** A wounded foe's health bar cannot be read without color: in gray, the red fill is as dark
  as the empty glass over a dark body, so where it ends does not show, and under simulated
  protanopia it barely does. A lighter fill, or a bright line at its end, would tell it. The orbs
  and the action bar's ready slots passed the same check, in gray and all three kinds of color
  blindness. Run, on one screenshot of a half-full bar (PAN111d).
- **I185** `plans/combat.py`'s `check_kiting` fails on some draws: once, a waiting henchman stood
  2.56 m from the player and an engaged one 2.67 m. Foes draw from the clock's seed. The engaged one
  had just jabbed, and stands while he swings, as the player walks on. The waiting one, by reading,
  had overshot: his route leads a second ahead of a retreating player (`FOLLOW_LEAD`), 1.5 m inside
  the outer ring's band once they stop, and the check looks 10 frames later. Candidate: the check
  waits for the foes to settle after the player stops. Run (PAN143a).
- **I188** What loads a module that fails because of a module it imports, as a dialogue file does a
  quest's, is not reloaded when only the import is fixed; saving the module itself reloads it. Bevy
  drops the dependencies of a nested load that fails, and `LoadContextResolver` records only the
  failed module. By reading (PAN120l).
- **I189** `plans/actors.py`'s `check_guard_talks` sometimes fails with no `Option0`. Its click must
  land while the options fade in, and it slows game time for that, but the fade runs on real time
  (`fade_options`), 0.2 s whatever the speed; a click after it chooses the option. Candidate: drop
  the click from the plan and check by `cargo test` that a disabled option is not chosen. The
  failure run once, its cause by reading (PAN273).
- **I190** An actor flickers and stutters slightly as it parks (`actor_parking.rs`). Seen by the
  author; the cause not found. Not the drawing between ticks, which `move_actors` and
  `interpolate_actors` do for a parked actor as for any other. Candidates, by reading: each step's
  move starts and stops at full speed (`ActorParking::advance`); the actor stands for a moment
  between arriving at its `enter` mark and its first step, so `Stand` starts to fade in; or a clip's
  first use adds it to the animation graph, which may cost a frame (`ActorClips::pose`), and would
  show only the first time each actor parks. First, which step it shows in, and whether it does
  again the second time (PAN17b).