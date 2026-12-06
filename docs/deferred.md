# Deferred

Work decided against for now, each with its gate: the event that reopens it. When a gate fires,
the entry becomes a chunk in [roadmap.md](roadmap.md) and leaves here. An entry with no event is
dropped, not deferred. Numbers are never reused.

**Next: X192.**

- **X1** Migrate exemplars to BSN. *Gate:* BSN assets released, and BSN supports shared
  (non-instanced) templates. Includes updating the exemplar migration script, which lives in the
  `faery` repo (the earlier TypeScript/three.js engine), to emit BSN. As of 2026-11, BSN assets wait
  on an overhaul of Bevy's reflection. Consuming them, with `extends` as scene inheritance, looks
  straightforward; editing is the hard part. Bevy's scene editor will edit an AST of the scene file
  and serialize it to BSN, not the spawned entities, which lose imports, type names and loading
  directives. Open: use that AST in Panoply's editor, or keep exemplars as an editor-only AST of our
  own that the editor compiles to BSN. As of 2026-11 that AST does not exist, and nothing promises
  it can be used from another editor; if it cannot, the second is forced: an in-memory form of the
  BSN subset Panoply uses, and a serializer that keeps a file's formatting, as D73's merge does for
  JSON. What Panoply needs to ask of asset BSN is in [asset-bsn.md](asset-bsn.md).
- **X2** Synthesized shared assets (successor to D6). *Gate:* a restored module needs them. Consider
  deterministic `AssetId`s from hashed params instead of a fake asset source.
- **X5** `bevy-inspector-egui` (pinned bevy 0.15). Bevy main's `bevy_inspector` crate may
  replace it. *Gate:* a compatible release is needed.
- **X6** Revisit asset bundling. The GLTF layout carries three.js-era assumptions, made to cut
  HTTP requests: small models (e.g. flora) are combined into one file, and large Blender
  catalogs are never split. Under Bevy, per-model files and labeled sub-assets may suit better.
  *Gate:* restoring terrain/flora/scenery, or a change to the asset pipeline (see D7).
- **X7** Scripting and modding in SAGA, designed in [saga.md](saga.md) and [modding.md](modding.md),
  beyond the steps the roadmap holds (PAN71, PAN104). *Gate:* PAN104d, when the next step of
  saga.md's Order of work becomes a chunk.
- **X11** Water, continued in small steps, each checked by eye in motion (`plans/lighting.py`,
  `bluff` and `shore`). D31 landed colors, alpha, the seabed and a little more sky. The sky
  weight is still well below three.js's (`mix(water, sky * 0.5, opacity * 0.5)`, about
  0.1-0.3; three.js had `mix(water, sky, opacity)`, fully sky at grazing angles); tune further
  by eye. Compared with the three.js version, the water lacks its large, soft, pale sky
  reflections over deep indigo (most of what made it read as water), is teal-gray rather than
  blue (its blue came from the sky term), and has narrower, dimmer foam without the ragged
  breakup at the seaward edge; our sun glint is new (three.js water was unlit) and large. Use
  `plans/lighting.py`'s `ocean` spot (189, 62, open water only). The sky term is the blocker:
  `water-clouds.png` is nearly binary, and the lookup follows the rippled reflection, which
  jumps between neighboring far pixels (no mips), so where the sky weight is high (grazing
  angles, far water) it reads as hard-edged blotches; near water it is weighted almost to
  zero, so it looks flat. Confirmed by turning `ENABLE_SKY` off (blotches gone). Neither a
  lower lookup frequency (`* 0.1`) nor clamping `reflect_vector /= y` toward the horizon
  helped. Next try a soft (blurred) cloud texture, then raise the sky weight; then foam; then
  the glint. Shaders now hot-reload in editor builds (D32). Optionally tie the sky colors to `HemisphereLight` so water dims at
  night and in interiors (X12). Blur the seabed with depth (`textureSampleBias`), now that
  textures have mips (D33). Water is always at sea level (the ground's underwater tint depends on it),
  so reflections of scenery could use one mirrored camera (planar reflection), if their cost
  fits the budget; Bevy's SSR needs deferred rendering and does not reach blended surfaces
  (see [notes.md](notes.md)). Texture noise in place of `snoise` was a deliberate performance
  change; keep it. Findings from a reverted attempt: restoring the old blend at full sky weight made the
  cloud texture read as fractal discoloration; replacing the clouds with a smooth elevation
  gradient lost the look of fluid. The ripple normal map loads as sRGB, offset by an
  empirical `- 0.25`; decoding it properly changes the ripples' strength and bias.
  *Gate:* author's direction.
- **X12** Art direction for lighting: painterly (pre-Raphaelite, art nouveau). D30 restored the
  three.js balance (no tone mapping, ambient over sun); tune `Sunlight` and `HemisphereLight` by eye
  with `plans/lighting.py` (`SUN=`, `AMBIENT=`, `SHOTS=`), then repaint textures in Krita where they
  still don't fit (grass and cobbles may be too high-frequency). Underground realms a little more
  gothic, still painterly (`RealmLighting::Interior`). Day/night cycle: sun shadows fade out in the
  evening before they grow long; the moon casts shadows only at night. Night uses the cinematic blue
  filter: red and green illumination reduced, blue brighter (artistic, not realistic). Outlines read
  a little thinner than in the old engine, and the dark shadows make them hard to see; compare the
  old engine's extrusion (units, any distance scaling) with `outline.wesl` when tuning. Some models
  still put `outline` on objects instead of materials, which the game ignores; the author is moving
  it in Blender. *Gate:* scenery restored, for whole scenes to judge.
- **X13** Sweep the old JavaScript/three.js engine (`../faery`) for design elements worth
  carrying over. It was far more complete than this version; it was abandoned for jankiness,
  not design. About 300k lines (TypeScript, GLSL) in 14 packages (`game`, `los-game`,
  `los-editor`, `genmap-cli`, `server`, `game-ui`, ...) plus `design/` docs. Needs its own
  session or several; produce a written catalog, not code. *Gate:* PAN3 landed, the last
  restoration. A first-pass map, with pointers per roadmap chunk, is [faery.md](faery.md); read the relevant
  section before restoring a module, and add to it rather than rescanning.
- **X14** Herb picking: picking a herb hides that instance for a while, then it regrows. Pick by
  grid cell (at most one herb per 1 m cell; a ray hit gives the cell), not by entity. Picked cells
  live in a per-realm resource keyed by world cell with a regrow time, outside the parcel so
  eviction does not regrow them (and in the save game if they must survive a reload). Flora
  placement skips picked cells. With merged flora (X15), hide an instance by collapsing its vertex
  range in the parcel's herb mesh. *Gate:* `bevy_picking` (PAN88) and gameplay input.
- **X15** Merge flora into per-parcel meshes. Flora costs about 1.5 ms at distance 20 and about
  5 ms at 40 ([notes.md](notes.md)); hiding and the show set (D19, D20) cut little, so the cost
  is the shown flora entities. Plan: cache each model once as a template (part meshes, transforms, material
  key) in an `Arc`; `gen_flora`'s async task bakes placements (`Mesh::transformed_by`) and
  merges (`Mesh::merge`), like ground meshes. Trunks (solid color, no UVs) merge into one
  vertex-colored mesh per parcel with one outline child; leaves group by texture; herbs get
  their own mesh with per-cell vertex ranges (X14). Flora outlines need their own
  `OutlineMaterial`, width times the entry's mean scale, since the shader extrudes in
  mesh-local space (until then, trunk outlines are thicker on arbor_day models, placed near
  scale 1, than on seedling ones, near 0.65). Drop a hidden parcel's merged meshes and rebuild on show (about 2-3 MB per
  parcel). Removes about 5,000 transform-only scene entities, and with them their
  `Propagate<RenderLayers>` bookkeeping (D5). *Gate:* scenery restored and a full scene measured, to see
  whether the headroom is needed.
- **X16** Revisit `avian3d` (D22). *Gate:* avian merges multiple physics worlds (issue #935)
  with game entities kept in one ECS world, per-world spatial queries, and moving a body
  between worlds (an actor crossing a portal); and a release supports the Bevy in use.
- **X17** The goals after PAN134's, as [behavior.md](behavior.md) designs them: remarks, the
  editor's goal inspector (R55) beyond the text dump, saves of goal state, and the testing tools.
  *Gate:* PAN134j, the last of PAN134's parts.
- **X20** Keep unknown aspects lossless (D25) in precincts: hold each as an opaque value that saves
  back unchanged, so the editor cannot drop data owned by a mod or module that is not loaded.
  Catalogs already keep them, since a save merges edits into the file (D73). faery's data does not
  need it: the precinct converter's merge restores what a save drops (X69). *Gate:* the first mod or
  optional module whose aspects sit on instances, or the first scripted aspect an instance keeps in
  content (PAN135 allows them), whose module may be missing or fail to compile (D108).
- **X21** A show set for precincts like D20 (scenery taller than D20's 4 m allowance also needs its
  own). *Gate:* scenery restored; take it when it is needed.
- **X22** A loading state: a game state (Bevy `States`) that holds until the scenery around the
  viewpoint has loaded, so a loading screen or other visual barrier covers the pop-in on entering
  the game. "Loaded" means the precincts in view have no `ReadPrecinctData`, their scenery scenes
  are instantiated (D26 budgets spread them over frames), and the shown parcels have ground and
  flora; later, actors too. A teleport (`GotoLocation`, portals) could reuse it. Startup's pipeline
  warm-up (D26) moves behind the title screen or lobby (new game, continue, load), which covers it,
  instead of running under the first view. Low priority; the loading aesthetics come much later, but
  a placeholder (a plain loading indicator over a black screen) is fine before then. *Gate:* a
  game-entry flow (title screen or save loading) to put it in front of.
- **X27** Mipmaps for textures inside glTFs (flora leaves, scenery), which D33 does not cover:
  Bevy's glTF loader generates none. Bevy 0.20's loader takes D33's plain KTX2 either way, without
  `KHR_texture_basisu`: an image URI loads through the asset server by extension, and an embedded
  image decodes by its `mimeType` (`image/ktx2`); `gltf-json` does not check MIME types.
  `arborDayTrees` embeds its leaf textures this way, through `pngToKtx2`, and they render. Embedded
  is the choice: arbor_day textures are unique per tree, so a separate file gains no sharing. Left:
  the other flora and scenery; alpha coverage per mip (averaged alpha thins cutouts at distance);
  and clamping, not wrapping, at the edges when downsampling non-tiling textures. *Gate:* flora
  shimmer or scenery texture aliasing worth fixing, judged once actors make whole scenes (X12).
- **X29** Restore a maximized window as maximized. `window_settings.rs` saves the size and
  position a maximized window has, so a restart gives a window of that size that the OS does not
  treat as maximized (the macOS green button does not restore it). Save the state too (winit's
  `is_maximized`) and restore it with `Window::set_maximized`. *Gate:* the author finds it worth
  doing; `arbor_day`'s `src/settings.rs` has the same code.
- **X31** A hot-reloaded texture keeps its old mips (bevy#26225): when the size, format and mip
  count are unchanged, Bevy rewrites only mip 0, so a re-exported arbor_day leaf color shows
  only up close. Restart the game to see it. The fix merged on Bevy main as bevy#26320
  (`4e2eb9911`; arbor_day's X48), which D34's commit includes. *Gate:* met; delete once a
  re-exported leaf color shows at every distance without a restart.
- **X32** Outline widths from the model: `models::process_material_extras` reads only whether a
  material has the `"outline"` extra, so every outline is drawn at `OutlineMaterial`'s default width
  (0.015) and the width arbor_day exports has no effect. One outline material per distinct width,
  cached by a key built from the material's parameters, as faery did: its `ModelCatalog.getMaterial`
  (`packages/engine/src/models/ModelCatalog.ts`, over `MaterialPool`) keyed each generated material
  by kind and parameters (`outline_<width>`, `color_<color>_<map>`, `billboard_<map>`, `flame_…`),
  the outline width read from the node, its parent or the material and rounded to 0.001 first, so
  near-equal widths share one material. The same cache would serve Panoply's other generated
  materials. *Gate:* the first arbor_day species placed in the game.
- **X36** Colliders authored in the glTF, beside the exemplar descriptors (D38): a model that
  carries its own colliders uses them, and any other keeps its `SceneryColliders`, so old content
  needs no rework, new models can be authored in Blender, and an old one moves when next touched.
  Moving all of them would mean re-authoring every scenery model. Carrier undecided: Skein
  components (untried here) or specially named collision meshes read by `pipeline.ts`. Descriptors
  and Skein both become components once exemplars are BSN (X1). Placing descriptors by hand was
  workable in faery; how well it goes here depends on the editor's property grid (translation and
  scale of standard shapes, PAN28) with the F3 view live. *Gate:* the author tries Skein, or the
  first model whose colliders are authored in Blender.
- **X40** `docs/guidelines.md`, after `../ldd_template`: judgement a maintainer would otherwise
  learn by correction, for guidance that outgrows `AGENTS.md` or is project-specific enough to
  keep in git rather than the agent's memory. *Gate:* `AGENTS.md` grows long enough that its
  rules crowd out orienting.
- **X41** Archery. `RecurveBow` in `artwork/props/weapons.blend` is a static mesh: it needs a string
  bone and a draw clip of its own, played in step with the archer's, which the shared humanoid clips
  also lack (draw, aim, release). An arrow model too, held on the string while drawn, then a missile
  (PAN87). Until then the bow is wielded as a static prop (PAN3o). *Gate:* ranged combat.
- **X42** Inventory and equipment: the player's and followers' items (R5), and the ones each has
  equipped, shown on their slots' bones (R14) in place of the `WieldedItems` aspect, which other
  NPCs keep (D152). Item exemplars keep only their model and slot; the rest of faery's item fields
  (stats, price, weight, icon) are dropped ([faery.md](faery.md), Migration scripts). *Gate:* the
  first feature that moves items: loot, trade, a quest item, or equipping a follower.
- **X43** Choosing among interactions (PAN21): a radial menu on click, or a key hint per enabled
  interaction for E's probe. In faery no object ever had two enabled at once (an unlocked door could
  offer both close and lock, but nothing in the game calls for locking one), so E performs the one
  enabled. *Gate:* content with an object that has two interactions enabled at once.
- **X45** Clips from outside sources, so the author's animation time stops limiting combat moves and
  poses, as it has so far. Candidates: Mixamo (royalty-free in projects, but no redistribution of
  the files, which a public repo or extractable assets may break) and CC0 sets such as Quaternius's;
  check each licence's current terms. Each clip needs retargeting onto the humanoid skeleton (D28)
  and a style check against the hand-keyed clips; layering in the animation graph (D44, R39) cuts
  how many are needed. PAN24's trial measures the retargeting cost. *Gate:* combat design (PAN6 or
  before) needs more moves or poses than are worth keying by hand.
- **X46** The player's start: a new game offers four avatars (a limited customization), then an
  opening cut scene places the chosen one at the start. Until then `spawn_player` drops a fixed
  avatar into the playground. Not a precinct actor (D47). *Gate:* cut scenes.
- **X48** One property editor for Panoply and arbor_day, in a crate both use. PAN28 forks
  arbor_day's instead, so each grows without satisfying the other. *Gate:* both have settled, or the
  same fix has to be made in both.
- **X50** NPCs steering apart while they travel (R23, R86), on PAN90's repulsion: a small sideways
  bias, so two actors meeting head-on do not stall, and allies' wider spacing (0.5 m). A wider berth
  still for an actor on a collision course or seen as a threat, as people give one. *Gate:* NPCs
  travel among each other (PAN16h, X17).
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
- **X52** An actor that falls out of the world goes back to the last save point, where a respawn
  after death puts it, rather than to the last place it stood (R27, PAN3m). *Gate:* save points.
- **X53** Skill trees as assets, so skills and spells are content, not engine code
  ([goals.md](goals.md)). Nodes are data: id, name, icon, description, branch, layout position, and
  prerequisites (other nodes, points spent, level; a formula only for the unusual one). A node's
  effects are of three kinds: passive modifiers (a stat, an operation, an amount, and an optional
  condition formula such as `isWielding(Sword)`); granted abilities, each an asset of its own
  (targeting, cost, cooldown, animation, an effect formula), as spells are; and named stats or flags
  that engine systems read at extension points (barter reads a price stat). Stat names are content
  too, referred to by id. A character sheet is cells (saga.md): derived stats are reactive formulas
  over other stats, and combat resolution is formulas evaluated per attack, from a ruleset asset. An
  effective stat, such as `Health`'s effective max (PAN111a), is its base with the modifiers of the
  actor's statuses summed natively, so no formula iterates statuses. A status's definition is a
  catalog entry (D90): its modifiers, duration, stacking, and its tint or particles. An applied
  status is an entity related to its actor (Bevy's relationships, `StatusOf` and `Statuses`, with
  `linked_spawn`), so two casters' poisons stack apart, each with its source, expiry deadline and
  stack count, and components of its own carry what only some statuses need (damage over time on
  X147's tick, a tint), which systems query; a status that guards or weakens is an interceptor
  (X149). It is not an aspect attached for a while: aspects are authored makeup, one of each kind,
  and attaching one changes the archetype. A status that changes behavior does it through the stats
  and flags goals read (fear raises the flee threshold, a stun suspends goals), as adjectives do
  (X148). Given up: a list component on the actor, which saves as one value but changes whole with
  any status; PAN82 saves an actor's statuses with it, adjectives included. faery's
  `design/talents.md` sketches branches and their talents. The proving slice: one stat, one modifier
  with a condition, one granted ability. *Gate:* the first three steps of saga.md's order of work.
- **X54** Graphics settings for weaker GPUs, such as `Aerdra`'s integrated one (notes.md). A
  `GraphicsSettings` resource deriving `SettingsGroup`, as `WindowSettings` does, is all that saving
  them takes. The controls go in the editor pane for now, and move to a dialog once the game has
  in-game dialogs. Plans start from empty settings, so they measure the defaults and `docs/perf.csv`
  stays comparable. The options should be the ones that matter to this engine, not a general list: a
  game whose camera cannot see the horizon has no use for a draw distance. By the measurements so
  far: MSAA (3.9 ms, and `plans/ablate.py` already switches it live); a render scale, if
  `MainPassResolutionOverride` proves to save the pixels' cost without an upscaler (about 4 ms at
  1080p's pixel count, untested); and outlines (0.5 ms). Thinning trees would save the most after
  those, but trees have colliders (`flora_physics.rs`), so a tree thinned from view alone would
  still block the player: not a setting unless collision is settled first. *Gate:* a build goes to
  players, or the author wants lower settings for their own play on `Aerdra`, whichever comes first.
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
  family. *Gate:* BSN assets (X1); then a game UI scene names the font, and the module goes.
- **X59** Wide editors: data too unwieldy for the panel's narrow column gets an editor that replaces
  the 3D view while its entry is selected, as faery's dialogue state machine editor did
  ([faery.md](faery.md), Editor, `catalogs-dialogue.png`). *Gate:* the first catalog kind whose
  entries do not fit the panel is taken up; dialogues are the likely first.
- **X61** Audio beyond transition sounds, clips' sounds (PAN134q) and ambient emitters (PAN174): the
  old engine's music, sounds from the terrain near the view (`OceanSounds`' waves) and its
  audio-effect system (`AudioFx`, `AudioFxTemplate`). Music also changed on entering a region marker
  (PAN102), as Heron Creek's armory's did on a rect; situational music is undiscussed. The proving
  slice: music per realm, on Bevy's built-in audio. *Gate:* PAN6, or the author takes up music.
- **X65** Package identity, for more than one package: ids namespaced by package, so two mods'
  `Sword` cannot collide; an order for packages that override the same exemplar or catalog entry, an
  entry's override being a redirect from its reference to the mod's, applied in `CatalogServer`
  ([modding.md](modding.md), Catalog entries); a mod's files in the editor's lists; what a save
  keeps of a removed mod's aspects (X20 covers only the editor); and a mod built against an older
  version of its game's primitives. The model for ids is WESL's imports
  ([spec](https://github.com/wgsl-tooling-wg/wesl-spec/blob/main/Imports.md)), which Panoply's
  shaders already use: `package::` names the package's own items, any other first segment names a
  dependency declared in its manifest (`wesl.toml`), and visibility (`public`, package, `private`)
  decides what a package exports, as PAN79's precinct exports do. SAGA's imports and asset ids would
  share one scheme. *Gate:* a second package loads beside the game.
- **X69** Make faery's precinct converter merge, as the archetype converter does (D56), not
  overwrite: once Panoply edits a precinct, a rerun would undo it, and faery's precincts hold much
  Panoply has not taken ([faery.md](faery.md), Migration scripts). It matches an instance by label
  where faery's name became one, otherwise by exemplar and position; adds the per-instance aspects
  an instance lacks; and keeps what Panoply has, keys and labels included. So a save may drop
  aspects no plugin registers (D25), and a rerun restores them. Like the key migration (PAN110), it
  writes faery's other names nowhere, and gives a new instance a key only if it has a reason for one
  ([instances.md](instances.md), Ids). *Gate:* the editor saves a precinct (PAN94), or one is edited
  by hand.
- **X70** Rebuild demorun's cottages. Demorun was made to film a character running through many
  biomes and kinds of scenery; its cottages (`p002-p002`) are mangled and mostly roofless, since
  they were built from wall tiles that faery's later rethink of the cottage set removed. *Gate:* the
  editor places scenery (PAN94).
- **X72** Undo of an edit that is off-screen: the camera does not move on undo, so the change can
  happen out of sight. Candidate: an action optionally reports where it happened, and the camera
  moves only if that is off-screen or in another realm. *Gate:* PAN38 or PAN94, the first edits with
  a place on the map, if it annoys in use.
- **X73** Undoing back to the saved state leaves the asset marked unsaved, so Save stays enabled.
  Harmless, since Save rewrites the same content, but PAN44's prompt would ask needlessly. The fix
  is a saved-at position per asset in the history. *Gate:* PAN44.
- **X75** The look of the interaction prompt (PAN21): the decorative box around the key, which
  should read as art nouveau, not as a modern rounded rectangle or circle, at a size too small for
  detail. At that size the silhouette carries the period more than ornament does: a cartouche or
  shield outline rather than a rectangle, an inked border of uneven weight, or the key as an
  illuminated initial in a small framed square; colour helps too, as gold or verdigris on dark.
  Drawn at twice its size and judged at its own. The key and the caption are both Corath. *Gate:*
  the HUD's visual pass.
- **X76** A layout for the HUD, so its on-screen controls have a place each and do not stomp on one
  another; the interaction prompt is the first, centred at the bottom of the view. *Gate:* the
  second on-screen control in play.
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
  each key up and falls back to English. *Gate:* before captions and other player-facing text are
  authored in quantity.
- **X78** The rest of faery's hover feedback (PAN60, `SceneView.tsx`): the disabled cursor over an
  instance offering nothing, and an actor's nameplate on hover, placed as PAN133's labels are. Its
  other cursors are in `../faery`, to copy as entries name them. *Gate:* content or play that misses
  each.
- **X79** Deleting a realm from the editor. Today its files (`realms/<name>.realm.json`,
  `terrain/maps/<name>.terrain`) are removed by hand, which also undoes a realm made by mistake
  (D65). *Gate:* realms deleted often enough to miss it.
- **X80** Nav points drawn as markers in the editor's view, those of other realms dimmed, so an
  underground level can be laid out against its overland counterpart without showing two realms at
  once. *Gate:* building a level that needs it; at the earliest, PAN36's overlays.
- **X81** A switch for the selected parcel's overlay between the contour as edited, which it shows
  now, and the smoothed ground the game draws, as faery had. *Gate:* sculpting (PAN38c) that needs
  to see where the smoothed ground lies.
- **X83** Bevy's math types handed to rapier directly. Bevy is on glam 0.34 and rapier on 0.33
  (through `glamx`), so each crossing converts with `panoply_core::rapier_math`'s `to_rapier` and
  `to_bevy`. *Gate:* a rapier release on Bevy's glam; then delete the module and its calls.
- **X84** The townsfolk stop's 1 ms lost to bevy#26371 (PAN68's bump): 11.61 and 11.82 ms in two
  runs, against 10.40 to 10.94 before it (`docs/perf.csv`). It adds `Changed<GlobalTransform>` to
  `check_entities_needing_specialization`, so every moving mesh is re-specialized each frame, though
  only transparent items' cached sort centers needed refreshing; townsfolk has the most moving
  meshes. Not confirmed by reverting it. Reported on Discord (2026-11-10); Bevy is tracking an
  alternate fix, with no PR yet. *Gate:* that fix in the Bevy we build against; then compare
  townsfolk in `perf.py`.
- **X85** Placeholders through feathers (PAN69). Bevy's `Placeholder` has no `Default`
  ([bevy#26532](https://github.com/bevyengine/bevy/issues/26532)), so `bsn!` cannot spawn it and the
  chooser's filter box gets its hint from an observer (`hint_filter`), and feathers has no
  placeholder style, so the hint sets its own: dim, by `Placeholder`'s default alpha, and italic.
  The text-entry dialog's box has no hint yet; its openers would pass one. Follow-up PRs to the
  placeholder are under discussion. *Gate:* a `Default` or a feathers style in the Bevy we build
  against; then spawn the hint in `bsn!` with the theme's style.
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
- **X89** Kinds of host function: which a formula may call and which only an effect may
  ([saga.md](saga.md), Formulas and effects), checked at compile time by a tag on each registration.
  *Gate:* the first effect.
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
- **X103** Style sheets for the game UI's widgets, as designed in
  [widget-styles.md](widget-styles.md). *Gate:* the first game-UI widget beyond the interaction
  prompt.
- **X105** Sweep the game's per-frame systems for workarounds that satisfy the borrow checker at a
  cost: a query collected into a `Vec` before mutating, a cloned handle or asset, `mem::take` or
  `resource_scope` around a resource. Each is fine alone; many in a hot path stand in for a split of
  the data. The editor (`panoply_editor`) is exempt, as its performance matters little. Read only: a
  list for the author, ranked by how often each runs. *Gate:* game-side performance work begins, or
  a frame-time regression in `docs/perf.csv` that a profile does not explain.
- **X108** R33's take damage, a one-shot clip on each hit that lands, and taking damage
  re-evaluating goals (R37). Dying and dead came with health (PAN111a). Played from an event the
  damage fires once applied, which threat (PAN111) also listens for (X149). *Gate:* goals that
  taking damage re-evaluates: PAN111's henchmen.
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
  `EditKind` moving an item from one index to another, saved as the array reordered. Dragging by a
  grip (feathers has `GRIP_VERTICAL`) is more work for something used rarely, and finds no room on
  the heading. *Gate:* the first list whose order matters is edited (PAN78's books, or dialogue).
- **X112** Widgets an aspect adds to its pane's header, beside the + and ×: an eye that shows
  `SceneryMarks`' marks as gizmos in the view is the first. *Gate:* the first gizmo an aspect can
  show.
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
- **X118** Assets imported into SAGA by name (`use exemplars::items::{WolfPelt}`), each a typed
  constant of a host type: an exemplar's handle as `Exemplar`, an entry's as its own type. The host
  resolves an import as the script compiles, the handle held as a loader dependency, and it is
  checked once its catalog loads: a missing label, or an exemplar of the wrong instance type for the
  function given it. A spawn or loot table could then be a function rather than data with paths
  written as strings. Shares X65's id scheme. *Gate:* the first spawn or loot table.
- **X119** Simulation through portals: faery simulated, and built navigation meshes for, the
  precincts within 8 m of each active portal's target in its realm (`SECONDARY_SIMULATION_RADIUS` in
  `NavigationController.ts`), after the viewpoint's (R8). *Gate:* PAN16f lands.
- **X120** Navigation meshes for large actors: a second mesh per precinct, its obstacles grown by a
  larger agent radius, built only where an actor larger than human is simulated (R83), which closes
  the doorways it does not fit. Every character is human-sized today (`CollisionSize` radius 0.3);
  the generator's radius is a constant (`AGENT_RADIUS`). *Gate:* the first actor larger than human.
- **X121** The editor flags door volumes that touch, which merge into one door polygon. A double
  door is one double-wide element today (`IronFenceGate`), whose two leaves are named as one door.
  *Gate:* the first door made of two door elements opened in tandem.
- **X122** Shoving in combat. PAN90's bump (D102) is how actors yield outside a fight; a shove in
  combat is likely a skill, and stylized ([combat.md](combat.md)), perhaps dramatic, so it may share
  nothing with the bump but the controller sweeping the shoved actor. *Gate:* combat's strategies
  are designed.
- **X123** How what a quest changes reaches the things it changes: actors' goals, lines and
  presence, realm layers (X109), and stateful walls and fixtures, such as a portcullis open once a
  stage is reached. World-side, each thing carries its own condition, naming the quest, which is
  global, and the logic is spread across the world's data. Quest-side, the quest's file holds a
  binding for each thing, by key, which the thing takes as it spawns ([instances.md](instances.md),
  Instances take their bindings from quests): a quest stays in one place, and two mods can each give
  one character lines or a quest, both surviving, which D86 gave up, but inspecting a thing does not
  show what quests do to it. Exported, the quest's `derived` booleans are D122's signals
  (`#[signal]`, `sergeant_present`), and each thing binds to one, picked rather than typed: the
  quest's stages stay private to it, the world reads a few named facts with the machinery mechanisms
  use, and the reverse index shows what binds to each, so inspecting a thing shows what quests do to
  it. A binding's source is then an instance or a global, a quest or later the game clock. With
  keys, no way needs global actors or names a precinct. Or split by kind
  ([Exemplars.md](Exemplars.md), Quest-side composition, Worked example: three quests, Leaning).
  Settled by reading one quest written each of the three ways, as example code side by side. *Gate:*
  the first quest that gives an actor goals or lines, or changes scenery: PAN120b, whose quest gives
  the guardsman lines. For presence the author leans quest-side: the quest supplies the bound
  actor's `Presence` (D123).
- **X124** Area costs by haste, faery's `hurry`: an actor rushing an enemy cuts across a lawn rather
  than keeping to the footpaths, but not through a bog. Whether some enemies are stupid enough to be
  lured across one is a tactic to weigh. Costs are per query (`NavCosts`), so it is a table the
  asker chooses. Haste also weighs manners less: a lower `squeeze_past` and `personal_space` (D145),
  so an urgent actor presses past where a calm one goes round. No marsh or bog exists yet. *Gate:*
  the first combat chunk that moves actors.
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
- **X129** Route smoothing: a pass over a route's turns (`Route::turns`) that mitres corners sharper
  than some angle and merges runs of small turns, as around a round trunk, keeping each change only
  where it stays on the mesh, by the walk that lays a bend on it (`bend::lay`). Either cuts inside a
  corner, toward what the route bends around, so the mesh's agent radius (`AGENT_RADIUS`) goes a
  little above the capsule's first; today they are equal (D110). Along a footpath in walkable ground
  the funnel's corners are the inside edge of each bend, not obstacles: cutting them is safe, a
  winding path is where small turns pile up, and the taut line hugs the path's edge where a walker
  keeps to its middle, so there the route may follow the path's middle, or the funnel run through
  crossings narrowed by a margin, rather than be smoothed after. *Gate:* corners that look stiff in
  play.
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
  loads. Revises R7, R83 and [save-games.md](save-games.md)'s followers and moved homes. *Gate:* the
  first follower or escort.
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
- **X142** A wounded character's walk: `Idle` (D123) covers standing only, and a limp or stagger
  while moving is a gait, chosen by D48's motion states, that a formula would have to select.
  *Gate:* PAN111, once actors have health.
- **X143** Showing a state field on an exemplar as the value an instance starts with, not a switch:
  a container's `open` on `Proto.Container` reads as if it would open every container. The panel
  knows a scripted aspect's state fields from its declaration, so they could sit under a heading
  such as "Starts" after its config rows; a native aspect needs an annotation to match (D107), as
  `Lock.locked` does. Little reason to look at a prototype once it is set up. *Gate:* PAN28e, once
  instances show their own values beside their exemplars'.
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
  names an asset, not a variant. *Gate:* BSN assets (X1).
- **X146** Disposition: whether one combatant is hostile to another, as state that formulas read, so
  that `Combatant`'s Attack is offered only against the hostile, and a friendly NPC turns hostile
  when struck. faery's `enemy` and `combatant` aspects mixed up whether an actor can fight with
  whether it is hostile. Hostility changes during play, so the player, followers, friendly NPCs and
  monsters share the combat aspects and differ by disposition and strategy package, not by which
  aspects they have. *Gate:* a combatant that is not hostile: PAN6's Sergeant Stone or a follower
  (X131).
- **X147** Regeneration in ticks: current health (PAN111a) rises in steps, about once a second, not
  every frame, so the formulas reading it (`badly_hurt`, PAN171's utility scores) wake once a tick
  per healing actor rather than every frame. Storing a value, its time and a rate, so that only a
  hit or a heal changes the component, wakes nothing between events, but every reader would need to
  evaluate it at the current time. *Gate:* the first thing that heals: rest between PAN111's fights,
  or a potion.
- **X148** Adjectives, so that monsters of one kind are not clones whose fixed aggro radius players
  camp just outside: most orcs are Orcs, and now and then one is a Watchful, Cowardly, Angry or
  Robust Orc. An adjective is a list of modifiers, a status that never expires (X53), and the goal
  trees read their thresholds (sense radius, flee and disengage) from stats so that an adjective
  changes behavior with no goal of its own. Appearance is a second axis, rolled from ranges on the
  exemplar (D28's colors and features, gear), which an adjective may narrow (a Robust orc larger, an
  Angry one in war paint) as a tell. Both are rolled at spawn with a seed the save keeps, so the
  combinations are never enumerated; an exemplar stays one per kit (an Orc Shaman), not one per
  adjective. The name joins adjective and exemplar through a localized pattern (X77). Camping's
  other half, pulling one at a time, is answered by allies that join a neighbor's fight (PAN171),
  not by adjectives. *Gate:* the first enemies spawned from a spawn table rather than placed.
- **X149** The combat pipeline: interceptors that read and rewrite a host command before it applies.
  Combat's skills, offensive and defensive, are mostly interceptors: armor and a protective aura
  absorb damage, poison resistance weakens each poison tick, an area spell's buff slows every skill
  used under it, so skill use goes through the pipeline as damage does. A command is a value
  (`Damage`, PAN111a), later with its source, typed entries and resist tags, as faery's damage event
  had ([faery.md](faery.md), Combat), so there is something to rewrite. Two mechanisms, unchosen: a
  pass over the effect buffer, where order is easy but each interceptor must be found from the
  target's aspects and statuses; or a custom observer propagator, which is ordered from entity to
  entity, though not among one entity's observers, walking X53's statuses (`StatusOf`) and
  equipment, where mapping the pipeline's stages onto entities, and the relation and propagator it
  takes, are the cost. Events for what follows damage (the take-damage clip, X108; threat, PAN111)
  are separate, and observers suit them. *Gate:* the first interceptor: armor, parry or a
  resistance, in PAN111.
- **X150** Additive blending for overlays, as faery drew many of its own: `AlphaMode::Add` beside
  the overlay materials' `Blend` (`panoply_overlays`' `material.rs`), chosen per overlay. It reads
  better over a dark or busy scene, and overlapping shapes brighten rather than hide each other.
  *Gate:* an overlay that alpha blending makes hard to read.
- **X151** A direction marker: a marker aspect whose overlay draws the fixture's facing, for a
  marker whose facing is data, as `tambry.ivy.counter`'s is (which way Ivy faces behind her
  counter). faery drew an arrow on any marker with `showOrientation`; PAN102 drops it, since an area
  and a path ignore their facing. *Gate:* something reads a marker's facing.
- **X152** Tooltips on the property editor's aspect panes: an inherited aspect's naming the exemplar
  it comes from, the × saying whether it reverts an override or removes an aspect, and a missing
  aspect's warning naming why it cannot attach at its defaults (D121), as the field with no default.
  The panes show the styles alone until then. *Gate:* tooltips in Bevy's editor widgets (the
  author's ticket upstream; jackdaw has them).
- **X153** An asset path given a handle without a load, as a loaded asset
  ([bevy#26692](https://github.com/bevyengine/bevy/issues/26692)), so PAN28g can add an exemplar to
  a loaded catalog under its `file#Label` path. I103 has the other candidates. *Gate:* a Bevy bump
  that includes it.
- **X154** Bindings in goal trees, `Node { ... } as name [ ... ]`: a node publishes a value, a
  component on its entity set before its children run, which formulas in its subtree read as
  `name.field`, tracked as any component read is ([behavior.md](behavior.md), Format). faery's work
  trees used one for the fixture's position, which `LookAt { target: Scenery(fixture) }` reads
  directly. *Gate:* the first goal whose subtree reads a value only it computes, such as a pursued
  target's last seen position.
- **X155** A minimum distance for a goal's `Destination` (R52): arrived only between it and the
  distance, and a route that ends outside the minimum, which `RouteQuery` cannot yet ask. An archer
  closes to shooting range without coming within reach of a blade; a follower keeps elbow room from
  the player and the other followers, so as not to be underfoot, while staying in conversation
  range. *Gate:* ranged combat's approach, or followers (R86).
- **X156** Contour thumbnails in another biome than meadow, which shows a contour's shape best: a
  group could name the biome its thumbnails render in, where its contours are meant for snow or
  desert. *Gate:* PAN142, when groups become editable and can carry the setting.
- **X157** Ivy's full day and night: PAN134j's day by daylight, and by night asleep in
  `tambry.ivy.bed`, as faery's `ivy` was (`behaviors/tambry.tsx`), the switch a condition on the
  clock. *Gate:* PAN121, PAN134b and PAN143a.
- **X158** Spooksy's later behaviors, after PAN144's, each taken up when its clips are drawn and its
  goals have landed: tagging along at the player's heel round town, and drifting home past the walls
  (followers, R86); making the rounds, sitting by a townsperson at work and leaving Sigrid be while
  she sweeps (PAN138a's reading of another actor's state; a Sit clip); begging by the cook pot while
  Ivy uses it (PAN134j); napping by the inn's hearth at night (PAN121's clock, PAN143a if he gets a
  bed); barking at guards and the Watch passing through (disposition, X146; a Bark clip and sound).
  *Gate:* PAN144, then each behavior's clip and goals.
- **X159** A `Ranked` composite (R51), an if / else-if chain: the first of its children whose `when`
  holds, as the alternatives to one step inside a longer tree. Choosing between goals is otherwise
  the roots' competition by priority, and faery's content never used its `Ranked`, so it waits for a
  tree that would otherwise copy a complex parent chain once for each alternative. It chooses by
  `when`, not as R51 has it by the first child that does not fail (D138). *Gate:* that tree, after
  PAN134b.
- **X160** Drawing and putting away with a clip: `Equip` and `Unequip` play a draw or sheathe clip
  where the actor's `ClipNames` has one, the item appearing or going with it, and stay instant where
  it has none, as a `Pose` stands for a clip its species lacks. faery played a placeholder
  (`StandPoint`, `Equip.ts`, its comment naming `WieldSide` and `WieldBack`) and attached the item
  when the clip ended. Open: whether the clip is named by the item or by the slot it is carried in
  (a sword at the hip, a staff on the back), and whether the item appears at the clip's end or at a
  marked moment, when the hand reaches it, which needs clip events. *Gate:* the first draw clips,
  made by the author.
- **X161** `CompositeLayer` on any UI node, sending its subtree offscreen, as CSS's `will-change`
  hints at an animation without naming it, for effects (fade, scale, blur) on a layer below a root.
  Bevy honours `UiTargetCamera` only on a root and strips a nested one each frame
  (`propagate_ui_target_cameras`), so it is a change to `bevy_ui_render`: extraction sends the
  subtree to an image of its size, and one composite item takes its place in the stacking order.
  PAN128's premultiplied composite and lifecycle carry over. A proof of concept upstream at most.
  *Gate:* a layer wanted below a root (a HUD panel), after PAN128.
- **X162** Upstream tickets from PAN128, for `bevy_ui_widgets`, whose game UIs want transitions;
  feathers keeps its scene and despawns at once. Panoply's modal fork (D155) is the prototype for
  the first three: Escape handled on the `ModalDialog`, which helps any structure
  ([bevy#26762](https://github.com/bevyengine/bevy/issues/26762)); the modal's click and Escape
  handling not assuming the barrier is the dialog's ancestor (`modal.rs`), so a frame can be its own
  root; and a closing state apart from exited, which an owner that despawns on `RequestClose` never
  sees ([bevy#26761](https://github.com/bevyengine/bevy/issues/26761)). Then premultiplied blending
  for an `ImageNode`, though a `UiMaterial` can set its own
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
- **X166** A read-only graph of a dialogue set's states, drawn from its text, in the editor or a VS
  Code extension beside `tools/vscode-saga/` ([dialogue.md](dialogue.md)). Its load checks catch the
  mistakes; the graph is for following the flow. *Gate:* a dialogue set whose flow is hard to follow
  from its text.
- **X167** Durable scripted state: a scripted aspect's state field marked `#[durable]`
  (`#[durable] state disarmed: bool`) outlives its precinct's eviction and goes into a save, as a
  native aspect's state does through its `Aspect::save` ([save-games.md](save-games.md), Chunk
  format); unmarked fields are forgotten, as a door's open state is. So a trap a quest needs
  disarmed stays disarmed. A scripted aspect has no Rust `save`, so the mark is how its author
  chooses. *Gate:* the first scripted state that must outlive eviction.
- **X168** `TownDoor`, a third scripted door beside `ManualDoor` and PAN104d's `SelfClosingDoor`,
  requiring `Door`: it shuts itself once the player has been farther than some distance for some
  seconds (`proximity` and a deadline), as though someone closed it, so a town the player explores
  does not fill with doors left open. Out of sight would read better than far away, but needs a
  visibility test from the camera. NPCs closing doors behind them (PAN16j) cover only the doors
  their routes pass. *Gate:* playtesting a town shows open doors piling up.
- **X169** Upstream fixes to Bevy and feathers, each found in Panoply. Each item leaves when its fix
  reaches the locked Bevy, taking its workaround (`TODO(X169)`, beside the item's name) with it; the
  unfiled ones are the author's to file. *Gate:* a Bevy bump that brings one.
  - `Selected` (`bevy_ui::interaction_states`) does not derive `Reflect`, so a plan cannot read
    which list row is highlighted ([bevy#26499](https://github.com/bevyengine/bevy/issues/26499)).
  - List view: `Overflow::scroll_y()` leaves x visible, so a row's text wider than the row draws
    past the list's edge. The chooser clips each row itself (`chooser.rs`)
    ([bevy#26754](https://github.com/bevyengine/bevy/issues/26754)).
  - Number input: no Up and Down keys to nudge by the step, a hundred steps with Cmd, as faery's had
    ([bevy#26535](https://github.com/bevyengine/bevy/issues/26535)).
  - Number input: at `SurfaceLevel::Higher` the field fill is raised to `GRAY_3`, the label's fill,
    so the X, Y and Z labels vanish into it
    ([bevy#26534](https://github.com/bevyengine/bevy/issues/26534)); `raise_input_labels`.
  - Number input: a stepped input drags a step per 100 px (`BASE_DRAG_SPEED`), so a snapped value
    sits still for an inch; faery dragged a step per pixel
    ([bevy#26533](https://github.com/bevyengine/bevy/issues/26533)). Panoply cannot set it.
  - Number input: chevrons stick on some `f32` values snapped to their step, `step_snapped_f64`
    allowing 1e-9 of a step where a widened `f32` is off by 1e-7
    ([bevy#26536](https://github.com/bevyengine/bevy/issues/26536)); `shown_f32`.
  - Tree view: `FeathersTreeView` puts rows under an inner scrolling node, but the headless tree
    looks for rows only among the `TreeView` entity's children, so nested rows would not indent and
    the arrow keys do nothing. The model picker puts `TreeView` on its scrolling node. Fixed on Bevy
    main by [bevy#26549](https://github.com/bevyengine/bevy/pull/26549).
  - Popups stretch a scroll area, open or closed, since taffy counts every absolutely positioned box
    in its containing block's overflow. `Popover` should require `FixedNode`
    ([bevy#26541](https://github.com/bevyengine/bevy/issues/26541)); `FixedPopoversPlugin`.
  - Color input: the swatch stays white, the color going to a `#swatch` in a nested `bsn!` that is a
    separate entity since bevy#26314. Fix in review,
    [bevy#26741](https://github.com/bevyengine/bevy/pull/26741); `ColorSwatchesPlugin`.
  - Color swatch: `update_swatch_color` sets its children's `BackgroundColor` by a command `insert`,
    so a swatch whose value changes in the frame something despawns it panics, as it depends on
    which command applies first. It should write through a query, or `try_insert`. Panoply avoids
    the case it hit, a mode switch showing the old mode's rows for a frame (`forget_inspected`)
    ([bevy#26755](https://github.com/bevyengine/bevy/issues/26755)).
  - A mesh whose `Mesh3d` was removed and inserted again draws nothing: its material instance is
    swept and taken back only on a change of `ViewVisibility` or `MeshMaterial3d<M>` (`bevy_pbr`'s
    `material.rs`). `panoply_overlays` hides the entity instead
    ([bevy#26756](https://github.com/bevyengine/bevy/issues/26756)).
  - A click inside a modal dialog that its target does not consume escapes it: the barrier stops
    `PointerPress` only (`modal_dialog_barrier_on_click`), and the text input handles no
    `PointerClick` ([bevy#26757](https://github.com/bevyengine/bevy/issues/26757)).
  - Checkbox: the outline keeps the default `flex_shrink`, so a wide caption squeezes the box
    ([bevy#26630](https://github.com/bevyengine/bevy/issues/26630)). Panoply cannot set it, the
    marker being private.
  - A camera's `is_active` turned on from a plan panics in `prepare_lights`, which unwraps cascades
    built only for cameras already active. `plans/ablate.py`'s `camera inactive` hits it, and once
    ended the app silently at (23, 23) in the lair
    ([bevy#26758](https://github.com/bevyengine/bevy/issues/26758)).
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
- **X176** A player opening a door from within its leaf's swing first steps back out of it, so the
  leaf never shoves them aside (push-out, R26, stays for others in the way). Split from PAN3t. The
  trigger is a probe perform that turned the door's `DoorState` from shut to open, so only the
  opener steps. The author prefers not to compute the leaf's swept area from the clip. Instead the
  actor backs up and strafes to the door's use mark on its side, facing the door all the way, within
  the transition's 0.5 s delay. `TravelTo` cannot do that: it turns the actor toward its target, and
  an actor moves only along its facing (`ActorIntent`), so strafing is a new movement. Checked in
  `plans/actors.py`'s `check_door`, from `IN_SWING`. *Gate:* PAN17b landed, if a player who opens a
  door with E from within its swing is still shoved, rather than walked to a use mark by the click.
- **X177** Snoring over a sleeping actor: the `Snoring` effect, which a test fixture shows today,
  started while an actor is parked on a `sleep` mark and stopped as it gets out. `ParticleEmitters`
  attaches only to walls and fixtures, so this is an emitter an actor's state starts, at its head.
  *Gate:* PAN143a landed.
- **X178** `panoply_overlays` in four variants, triangles, lines, points and billboards, each its
  own builder, its primitive topology an associated constant; today's `ShapeBuilder` is the
  triangles one. The lines builder draws Bevy's geometric primitives as wireframes from the gizmos'
  outlines (`GizmoPrimitive3d`, which `GizmoAsset` also takes), since a `Meshable` mesh's triangle
  edges would cross each face. Lines and points are a pixel wide on most backends. A line suits a
  subtle overlay, where a quad that thin would alias, and reads well in a contrasting color, light
  on dark above all; a stroke with width stays triangles, and a sized dot is a billboard. Terrain's
  overlays move from retained gizmos to lines, gaining the underlay, and D66 is amended. *Gate:* an
  overlay that a triangle stroke draws badly, or terrain wanting the underlay.
- **X179** Upward-facing particles: a `facing` field on `ParticleEffect`, camera or world up, the
  quad lying flat and spun by its rotation. A whirlwind is a column of swirl rings, each spinning at
  its own rate (`rotation_speed_variance`), widening as they rise, with puffs of dust at the base;
  the effect drifts so the column trails behind it. Shockwaves, ripples and magic circles take the
  same facing. The camera never shows the horizon, so a ring is never seen edge-on. *Gate:* a swirl
  ring texture that reads as a whirlwind when stacked.
- **X180** Every actor's weapon state, drawn by the attack that needs it rather than by a goal's
  `Equip`, as a work tool is: each attack names its weapon, or none (a claw, a bite), and one whose
  weapon is not in hand starts with drawing it, or switching to it, which takes time. So a creature
  with one weapon draws it at its first attack and keeps it through every attack after; one with
  several switches only for an ability that needs the other, the switch's time counted against that
  ability in PAN171's choice. Putting it away is an act too: a goal that stands down after the
  fight, or `Converse`'s `Unequip`. The player's key toggles it, and opening a door or a chest
  leaves it as it was. Instant until X160's clips, then played with them. Open: whether talking puts
  the player's away, as NPCs' `Converse` does. *Gate:* PAN111a's Attack.
- **X181** Support roles: henchmen outside the circle who act on the fight rather than on the hero
  (grappler, weapon passer, blocker, and the rest of [combat.md](combat.md)'s Support roles), each a
  chunk of its own, with the tactics that choose it (PAN171). *Gate:* the author judges basic combat
  fun, playing PAN111d's arena.
- **X182** Followers' pools, each follower's own ([combat.md](combat.md), Followers), on PAN170a's
  pool. *Gate:* the party model is decided ([goals.md](goals.md), Party).
- **X183** A worker moved a little off its stand point steps straight back, tool in hand, and
  resumes its clip, rather than its `Contingent` putting the tool away and travelling back; or one
  goal that travels, stands and works. Both are D153's alternatives. *Gate:* something moves a
  working actor that a clip's footing does not stop, as combat's knockback (PAN111).
- **X184** Play pauses behind the system menu. Pausing `Time<Virtual>` leaves the game's dialogs
  working: their transitions run on `Time<Real>`, and their focus waits on layout, not a clock
  (`panoply_game_ui`'s `transition.rs`); what keeps running is the design. *Gate:* combat (PAN111),
  where play going on behind the menu costs the player.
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
- **X190** A task's parameters in its formulas: passed as arguments to the formula's function, so
  `task Guard(post: SceneryLabel) { ... when: near(self, post) }` compiles, where SAGA refuses it
  now ([behavior.md](behavior.md), Format). *Gate:* the first task whose `when` or formula field
  needs one of its parameters.
- **X191** A turn's stride by its rate: the turn clip blended over the stand by a weight that grows
  with the turn rate, so a slow turn takes small steps, beside its cadence, which already slows by
  the square root of the rate (`TURN_NOMINAL`). `AnimationTransitions` sets the clips' weights each
  frame, so a steady partial blend is weighting of our own beside it. *Gate:* slow turns reading as
  too big a step for how little the actor turns.
