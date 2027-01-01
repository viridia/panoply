# Decisions

Why Panoply is the way it is, for choices expensive to reverse. A decision names the chunk that
made it, where there is one. A superseded decision stays, pointing at its successor; numbers are
never reused.

**Next: D234.**

- **D1** Superseded by D34. Build against crates.io Bevy releases, not git main.
- **D2** Settings use `bevy_settings` (`SettingsGroup` resources, `settings.toml`).
  `bevy_prefs_lite` and `bevy_basic_prefs` are abandoned. Window position falls back to winit's
  `outer_position()` via `bevy::winit::WINIT_WINDOWS` (a stopgap API, Bevy issue #17667).
- **D3** Shaders are WESL (`.wesl`); naga_oil is gone from Bevy. Material bindings use
  `@group(constants::MATERIAL_BIND_GROUP)`. Bevy modules are `bevy_pbr::render::*` etc.
- **D4** Exemplars stay as the composition mechanism for now. Keep the `panoply_exemplar` API the
  boundary, so that scenery/actors depend on "entity with aspects", not on exemplar internals.
- **D5** GLTF models spawn via `WorldAssetRoot`. A model instance (flora, scenery element,
  warm-up) carries `Propagate(realm layer)`, and Bevy's `HierarchyPropagatePlugin<RenderLayers>`
  (added by `PanoplyCorePlugin`, in `PostUpdate` before `CheckVisibility`, so a new scene never
  draws on layer 0) gives every descendant the layer, including children spawned later, such as
  outlines. It replaced an observer that copied layers once, on `WorldInstanceReady`.
- **D6** Removed the "inline" asset source (`InlineAssetReader` / `InlineAssetParams`); it had
  been unused since `d0d2b9b`.
- **D7** Asset preprocessing happens in `packages/build-assets/pipeline.ts`, run by `overrun` (a
  TypeScript build orchestrator in the style of grunt/gulp), not in Bevy's asset processor.
  Bevy's processor handles 1:1 transformations well, but not merging or splitting files, which
  this pipeline needs. In watch mode (`npm run build:watch`), overrun notices Blender exports,
  writes the processed output into `assets/`, and Bevy hot-reloads it.
- **D8** `crates/bevy_saga` was a failed experiment, never integrated into the game, and has
  been removed (along with `assets/scripts/` and `src/scripting.rs`). Compiling to wasmtime is a
  dead end: its support for garbage-collected types is too immature to use. Scripting and
  modding will build on the SAGA prototypes in `bevy_reactor` instead, a bytecode VM interpreter
  with a possible later move to something like Cranelift (see X7).
- **D9** Input goes through `bevy_action_map` (actions and contexts in `src/input.rs`).
  `panoply_core` exposes the `Viewpoint` API (`rotate`, `move_local`) and has no input
  dependency.
- **D10** Automated runtime checks use the `bevy-remote-driver` package (`../bevy_remote_driver`,
  installed with `uv tool install git+…`), as AGENTS.md says. The game enables BRP itself in
  `src/remote_driver.rs`, only when `BEVY_REMOTE_DRIVER_PORT` is set, with Bevy's `bevy_remote`
  feature. Plans live in `plans/` and set `DRIVER = PanoplyDriver`, whose steps
  (`plans/_panoply_driver.py`) hold what plans repeat: `goto` writes `GotoLocation` and waits
  for `panoply_editor::diagnostics::ViewReady` (nothing loading or building in any loaded parcel
  or precinct, and warm-up done), then two frames for the render; `camera` finds the primary
  camera. `key(hold=…)` returns at the press, before the release, so a step
  that is not input (a screenshot, a timing) runs during the hold: a plan that needs the hold
  over presses, waits `frames`, and releases (`smoke.py`, `scroll.py`). Replaced the in-tree
  fork, `crates/bevy_remote_driver`, whose server methods all went upstream.
- **D11** Layering: `panoply_core` (realm, both grid sizes) <- `panoply_terrain` <-
  `panoply_scenery`, which also uses `panoply_render` (materials, models).
  `PRECINCT_SIZE` lives in `panoply_core::metrics`, which removed terrain's only import from
  scenery. Scenery pushes terrain effects into parcels through `ParcelTerrainFx`, defined in
  `panoply_terrain`. At runtime, ground meshes and flora still wait for scenery: a parcel spawns
  with `RebuildParcelTerrainFx`, and only scenery's `terrain_fx_map` clears it, once the
  precinct's effects are written. This is deliberate (no ground before its roads and holes).
- **D12** WESL has no in-file `#define`. Shader-local feature toggles (`water.wesl`) are `const`
  bools with `if` branches, which fold at compile time.
- **D13** The map editor and its aids are development-only, behind the `editor` Cargo feature
  (on by default, not shipped). Zoom and the location overlay are editor-only; in the game the
  camera distance is fixed (`CAMERA_DISTANCE` in `main.rs`).
- **D14** Outlines are central to the art style (art nouveau, specifically Mucha). They use
  normal extrusion (an inverted hull), not jump flooding; this is an aesthetic choice. Terrain
  contours have no outlines; actors and scenery do. Flora is a special case: leaf textures have
  outlines baked in, and trunks use the outline material. Each outline is a child entity that
  shares the mesh, with a dedicated `OutlineMaterial`. Details in [outlines.md](outlines.md).
- **D15** Retired with D10's package, which runs each plan with `BEVY_SETTINGS_DIR` set to its own
  `settings/`, so plans never change the developer's saved settings without a separate identity
  (was `org.viridia.panoply.driven`; that folder in `~/Library/Preferences` is now unused). Plans
  that measure set the camera distance through `goto`.
- **D16** Ambient light is a hemisphere light (`panoply_terrain::HemisphereLight`: sky color,
  ground color, brightness), as in the three.js version, not a camera-wide `EnvironmentMapLight`
  (about 4 ms a frame at any cubemap size). The ground shader applies it per pixel in place of
  Bevy's ambient term; other materials get `GlobalAmbientLight` at the average color. It is
  reflected, so it can be tuned live over BRP.
- **D17** The camera distance in play is 11, as faery's was (PAN55). It trades reading the detail of
  characters and scenery against seeing enough of the surrounding terrain not to feel
  claustrophobic, and a typical combat must fit on screen, so no untargetable opponent hits from
  off-stage. Performance targets assume it: a rock-solid 120 fps, with terrain leaving room for
  scenery and actors.
- **D18** Shadows: one cascade fitted to the camera distance, 0.4x to 2.5x (8-50 m at 20), refitted
  on zoom (`panoply_core::viewpoint::fit_shadow_cascades`); `ShadowFilteringMethod::Hardware2x2`.
  Crisper shadows, as the painterly style wants, and 1.7 ms cheaper than Bevy's default four
  cascades with Gaussian filtering. A depth prepass costs 0.5 ms more, so rendering stays plain
  forward.
- **D19** The parcel cache (LRU, 128 parcels) keeps parcels outside the view alive, so it holds
  about as many entities at distance 20 as at 40. `spawn_parcels` now hides them
  (`Visibility::Hidden` from `Parcel::visible`), and parcel children (ground, water, flora) use
  `Visibility::Inherited`, never `Visible`, which would ignore the parent.
- **D20** Loaded is not shown. The load rectangle stays generous (prefetch for scrolling), but a
  loaded parcel is shown only if its bounds intersect the frustum of an active camera whose render
  layers include the parcel's realm, so portal cameras count without special cases. The far plane is
  left out, since zoomed out the top of the view lies past it (PAN153a). Bounds: the parcel's 16 m
  square, its contour's height range plus 4 m for flora (tallest model 4.45 m at scale 0.8), 2 m
  slack, swept along each shadow-casting directional light in the realm (sun, moon) by the shadow
  length, clamped for a sun below about 15 degrees. `parcel_cache::parcel_show_bounds`. Scenery
  taller than 4 m will need its own allowance.
- **D21** Portals will be rewritten from scratch: Bevy has changed a lot since the old code, and
  third-party portal crates are unlikely to handle multiple realms on separate render layers.
  Survey them for technique anyway, and propose the design before writing code. Constraints:
  portals are small (a double doorway, about 2 m square), so a portal camera should get an
  off-axis projection fitted to the portal opening; then its `Frustum` is the tight one, and
  D20 shows only what can be seen through the opening. `spawn_parcels` loads only around the
  main viewpoint (its "including portals" TODO); a portal view needs its own load region, the
  ground under that small frustum out to a distance cap.
- **D22** Physics stays on `rapier3d`, not `avian3d`. Realms need separate physics worlds (one per
  realm, `RealmPhysics`), all within one Bevy ECS world, so actors can cross portals without
  duplicating resources. Avian has one physics world per app; multiple worlds is open as avian issue
  #935 (needs design; an unmerged prototype gave each world its own `Collisions` and
  `SpatialQueryPipeline` as components). The three.js version's physics, read in full, is summarized
  in [faery.md](faery.md).
- **D23** Panoply's modules were written before a full grasp of ECS, and the three.js version
  was not ECS at all, so parts may be mis-architected. When restoring a module, first review it
  for ECS fit (state in resources or caches that belongs on entities, objects passed between
  systems that should be components, hand-kept hierarchies that relationships now cover,
  polling where observers or change detection fit) and recommend keeping or restructuring it;
  restructuring is proposed before code. From the three.js version take the design, not the
  structure.
- **D24** A precinct is the unit of authored content: one asset holds all of a 64 m area's scenery,
  floors, terrain effects and actors (everything but terrain). The goal is open worlds larger than
  fit in memory, built by a solo creator: walls, floors and fixtures are placed on a grid (an homage
  to isometric tile games, with perspective and looser quantization), and floors are extruded
  polygons that the editor stamps and merges like tiles, with free vertex editing when wanted. So
  actors are owned by their home precinct and despawn when it leaves the cache; most NPCs stay near
  their spawn point. Followers (global asset) and random monsters (transient, per encounter) are the
  exceptions. Ownership is a relationship whose despawn is linked, replacing `Precinct.actors`.
  Within a precinct, each tier (a floor level with its own cutaways) is an entity, a child of the
  precinct, with its floor regions as its children. Persisted play state follows the same unit
  (PAN82).
- **D25** An aspect type no plugin has registered is skipped with a warning, not an error that fails
  the whole catalog or precinct ([Exemplars.md](Exemplars.md), Loading), so modules can be restored
  one at a time (the wall-tile catalog uses portals' `Portal`). Given up: saving such a precinct
  drops the skipped aspects (X20).
- **D26** No pipeline compiles while scrolling. Bevy 0.20 creates render pipelines
  synchronously on macOS (`bevy_render` `create_pipeline_task`), about 35 ms each, the first
  time a material and mesh-layout combination is drawn. `panoply_render`'s warm-up loads the model folders
  (`terrain/models`, `scenery/models`) at startup and draws every scene of each glTF once, tiny
  and below the ground at the view center, then despawns it; any glTF loaded later is warmed
  the same way. Instances follow the view center while they live: one left behind by a
  teleport is culled and warms nothing (outlines, added a frame after their scene, most often). Instantiating scenes is budgeted too, 64 per frame for flora and for scenery
  (`FLORA_SCENES_PER_FRAME`, `SCENERY_SCENES_PER_FRAME`): parcels' flora and a precinct's
  scenery otherwise arrive as 300-500 scenes in one frame. `plans/scroll.py` fails if a
  pipeline is created during its cold walk.
- **D27** Exemplars and catalog entries (D91) are loaded by path through
  `panoply_exemplar::CatalogServer`, never `AssetServer::load("file#Label")`
  ([Exemplars.md](Exemplars.md), Loading). Bevy 0.20 starts a separate load of the whole file for
  each `file#Label` requested before the file has loaded (`bevy_asset` `load_internal`,
  `HandleLoadingMode::Force`; Bevy issue #10549): the playground's first precinct read
  `wall-tiles.exem.json` 128 times. Checked with a temporary log in the loader: `plans/scenery.py`
  loads each of ten catalogs once. A parcel's ground waits for its precinct as before (D11), and the
  precinct for its catalogs.
- **D28** Actor models stay one glTF per species as authored (`humanoid-male.glb` holds every male
  body and feature; `humanoid-armature.glb` the shared clips), with no split transform. Bevy always
  loads a glTF whole, labels included, and uploads all its meshes; the files are small (humanoid
  male about 1.3 MB of mesh data, 40 clips about 0.5 MB, all characters about 8.5 MB on disk, almost
  no textures), so keeping a species resident costs little, and one file warms in one pass (D26).
  Load the root `Gltf` and look up `named_scenes`: loading `file.glb#Scene` by label hits Bevy issue
  #10549 as exemplars did (D27). Clips bind by bone name path (`AnimationTargetId`), so shared clips
  drive any file's armature with matching bones. Assembly, as in the three.js `SkinnedModel.ts`: one
  skeleton per actor (the body scene's armature and one `AnimationPlayer`); each selected feature
  (hair, hat, beard) spawns its named scene, which `modelOpt` gives its own copy of the armature:
  once it is ready, each `SkinnedMesh`'s joints are repointed to the body's bones matched by `Name`,
  and the copy is despawned. Building a feature's meshes from the `Gltf` asset instead would repeat
  the loader's per-primitive work (the `StandardMaterial` found by label through `bevy_pbr`'s hook,
  `GltfMaterialName` and `GltfMaterialExtras`, which coloring and outlines key on, bounds), and
  break as the loader changes. *Revisit* if Bevy can spawn a skinned mesh against another scene's
  skeleton (bevyengine/bevy#17114), or makes the loader's primitive spawning public. Color slots are
  material names; an actor's `Colors` replace a slot material's base color with a clone cached by
  (material, color). Exemplar hex colors are sRGB (`Srgba::hex`); glTF `baseColorFactor` is linear.
  Colors for slots a mesh lacks are ignored. Expect little sharing: nearly every actor has its own
  colors. *Revisit* if actors gain real textures, or a character file passes about 10 MB.
  `pipeline.ts` ran gltf-transform's `draco()`, but no output used Draco (the encoder was never
  registered); the call is removed, since Bevy's glTF loader cannot decode Draco. Output was
  unchanged.
- **D29** Hair shine uses Kajiya-Kay (specular from strand direction T: `sin(T, H)^shininess`, a
  band across the strands) with Scheuermann's two lobes (a bright primary, a hair-tinted secondary),
  in an `ExtendedMaterial` (`hair.wesl`). The three.js `HairMaterial` approximated a band with
  `pow(sin(dot(R, V) * PI), shininess)`, which follows the surface, not the strands, and shows in
  close-ups. Hair UVs are auto-unwrapped, so T comes from a procedural comb in `pipeline.ts`,
  written as each hair mesh's `TANGENT` attribute (Bevy skins tangents): the direction from a crown
  point (top of the mesh bounds, a little back) projected onto the surface, with a fallback where
  the projection vanishes. Only materials with extras `material: hair` are combed, so facial hair is
  not. Both lobes' colors grow with the base color, so the shine fades with the hair's luminance.
  Not `StandardMaterial` anisotropy, which lights hair white on a camera with a normal prepass, and
  could not tint the band. Light hair also has its terminator softened and its shaded side lifted by
  a wrapped diffuse term scaled by luminance (PAN65): without it, the lack of scattering showed on
  platinum hair, and dark hair absorbs the light anyway. It treats a cast shadow as self-shadow, so
  light hair glows a little in a wall's shade.
- **D30** Lighting follows the three.js version, so painted textures read as painted. The camera
  uses `Tonemapping::Linear` (identity, like three.js's default; `None` would also turn off deband
  dithering), not TonyMcMapface, which desaturated the palette. Ambient outweighs the sun, as there
  (hemisphere 0.5, sun 0.4): sky `#c8d1d8`, ground `#b97a20`. Three.js 0.152 used legacy light units
  (intensities scaled by π), so at Bevy's default exposure (about 1/1000) the sun is 0.4 · π · 1000
  ≈ 1250 lux and the hemisphere 0.5 · 1000 = 500; the defaults are 1.4 times both (1750, 700), which
  matched the old screenshots better. The sun's color and illuminance are `panoply_core::Sunlight`,
  reflected like `HemisphereLight`, applied to each realm's `RealmSun` light. Values are a starting
  point for tuning by eye (I173).
- **D31** The seabed follows the three.js version: underwater ground shows only its under layer
  (dirt), as in the three.js `TerrainMaterial` ("No top coats underwater"): `under_mix` rises to 1
  by 0.33 m below sea level. The port had kept the grass top coat, whose high-frequency detail made
  the water read as clear. Departure, by eye: brown dirt under the water looked gray and dark, so
  the seabed tint is blue-green (three.js: dark blue (0, 0.1, 0.3)), up to 0.8 (three.js 0.7). The
  water's surface followed three.js too, until D186.
- **D32** Shaders are embedded (`embedded_asset!`, `embedded://<crate>/...`), in the app and in
  every crate under `crates/`. Crates are split out to cut compile times, and a crate cannot
  have its own asset folder: Bevy has no mechanism for one, and a crate that found a path to
  its own folder could not be distributed. Embedding keeps each shader with the crate that
  defines its bindings. Terrain's shaders were asset files (`assets/terrain/shaders/`) until
  terrain moved into `panoply_terrain` (`3e29f50`). Textures are still loaded from the app's
  `assets/` by path, so `panoply_terrain` relies on the app to provide `terrain/textures/`.
  Embedded shaders hot-reload in editor builds: the `editor` feature turns on Bevy's
  `embedded_watcher`, which watches each embedded file's source path, so saving a `.wesl`
  recompiles it in the running game. Shipped builds (no `editor`) do not watch. One
  exception: `FloorNoisyMaterialExt` loads `assets/shaders/floor_noise.wesl` as an asset (the
  app, not a crate, so it hot-reloads through `file_watcher`).
- **D33** Terrain textures have mipmaps, made by `pipeline.ts` (D7). The PNGs exported from Krita
  live in `artwork/terrain/textures/` beside their `.kra` sources; the `terrain-textures` target
  writes `assets/terrain/textures/*.ktx2`: RGBA8, a full mip chain averaged with a 2x2 box filter in
  linear light (so mips do not darken; edges wrap, since the textures tile), zlib supercompression
  (Node's built-in `zlib`; Bevy's `zlib` feature). Converter: `pngjs` and `ktx-parse`, written into
  `pipeline.ts` itself, because overrun runs that one file in a VM and cannot import local modules.
  Every texture is stored as sRGB, since Bevy loaded the PNGs as sRGB and the shaders were tuned
  against that; Bevy takes sRGB-ness from `ImageLoaderSettings::is_srgb`, not the file, so the water
  normal map is read as stored, through `load_tiling_data_texture`. Loaders use
  `panoply_terrain::load_tiling_texture` (or `tiling_sampler` in an asset loader): repeat on every
  axis, linear mip filtering. The shaders no longer wrap UVs with `fract`, which with mips would
  draw seams where UVs jump; this replaced the disabled `config_textures_modes`, which set `Repeat`
  on U only and matched a folder no texture was in. Alternatives: Bevy's asset processor
  (`CompressedImageSaver`) would run a second processor beside overrun, and its block compression is
  lossy on painted textures; Bevy's `MipGenerationJobs` is for render targets and has no sRGB
  formats; `sharp` needs native libvips; zstd needs another npm package on Node 18. Size: 6.7 MB of
  KTX2 for 4.3 MB of PNG. Textures inside glTFs (flora leaves, scenery) lack mips, with no visible
  cost so far.
- **D34** Bevy is git main, not releases (supersedes D1): Panoply will not ship before 0.21 (BSN
  assets), and main has what the editor needs (split pane, tabs, tree view, `bevy_inspector`). Every
  repo in the family names it exactly
  `git = "https://github.com/bevyengine/bevy.git", branch = "main"`: Cargo treats a `branch` and a
  `rev` as different sources even at the same commit, so a `rev` would build a second Bevy beside
  the dependencies'. `Cargo.lock` holds the commit, which the dependencies are built against too,
  whatever their own locks say. `bevy_action_map` is its git `main` too (0.2.0-dev). Bump all repos
  together, one chunk per bump, with `cargo update -p bevy_ecs --precise <commit>`; a plain
  `cargo update` takes main's head. API source: Cargo's checkout of that commit, per AGENTS.md.
- **D35** `rapier3d` 0.36, used directly (D22), not through `bevy_rapier`, so not tied to a Bevy
  version. Its math is glam, the same release as Bevy's (0.33), so `Vec3` passes without conversion.
  `RealmPhysics` wraps rapier's `PhysicsWorld`, which bundles the sets; queries go through
  `RealmPhysics::world()`, whose query pipeline is built on demand from the broad phase (no stored
  `QueryPipeline`). Each step's `dt` is `Time<Fixed>`'s timestep: rapier's default 1/60 s against 64
  Hz ticks ran physics about 7% fast. Only the viewpoint's realm is stepped (a realm seen through a
  portal would freeze). Ground colliders stay the smoothed render mesh, holes and terrain-effect
  elevation included, not the coarser contour grid: some effects flatten the ground, and only the
  smoothed mesh has them. Collision groups are `panoply_core::realm_physics::collision_groups`,
  defined as each kind of collider arrives, after faery's ([faery.md](faery.md), Physics); Terrain,
  Floor, Wall and Fixture so far (D38). Editor builds (D13) have debug views
  (`panoply_editor::debug_views`, D37): `DebugViews`, saved with `bevy_settings`, holds physics on
  or off and a mask of groups to draw; F3 toggles physics. Rapier's debug render draws through a
  gizmo backend, only for colliders of shown parcels (D20), matched by the parcel entity in each
  collider's `user_data`: a trimesh is three lines per triangle, about 25k a parcel, so all 128
  cached parcels would be about 3M lines a frame. Even so, drawing halves the frame rate, which is
  accepted for a debug view. `GroundProbe` holds where a ray cast down at the view center hits,
  drawn as a sphere.
- **D36** As few dependencies as possible. A crate that depends on Bevy has to be forked to
  follow Bevy main (D34), so each one (character controller, particle engine, navigation mesh
  generator) is a fork to maintain. A crate with no Bevy dependency, such as `rapier3d` (D35),
  needs no fork. Prefer, in order: Bevy's own, a crate without Bevy, our own code, a Bevy crate.
- **D37** The editor is its own crate, `panoply_editor`, an optional dependency behind the app's
  `editor` feature (D13); feathers and `bevy_immediate` are its dependencies only, and `main.rs`
  adds `EditorPlugins`. It sees the engine crates, never the app. Engine crates own neutral knobs
  (resources, components, messages: `ViewportInset`, `ViewOverlay`, `Viewpoint`); the editor sets
  them and spawns entities of its own, overlays included, and engine crates do not test the `editor`
  feature. So an editor mode for a module waits until the module is in a crate (PAN7). The shell
  (`panoply_editor::shell`) is a feathers split pane: the panel at the left, hidden by default so
  plans, which start from empty settings, see the whole window; T toggles it; `EditorPanelSettings`
  saves its width and visibility. While it shows, the primary camera's viewport follows the view
  pane through `ViewportInset`; hidden, the inset is left alone, so plans can set it. HUD nodes
  marked `ViewOverlay` move into the view pane. The Show menu's popup holds checkboxes, not menu
  items: picking an item closes a menu, and a checkbox takes the focus without closing it, so
  several views toggle in one visit.
- **D38** Static scenery colliders come from the exemplars' `SceneryColliders` descriptors, not the
  glTFs. Each precinct has one fixed body at its origin (`Precinct::physics`, removed with the
  precinct); not one per tier, since elements are the precinct's children and cutaways (PAN76a) test
  each element anyway. Each element and floor region owns its colliders through
  `panoply_core::OwnedColliders`, an immutable component whose discard hook removes them, so a moved
  or replaced element rebuilds alone (`SceneryElementRebuildColliders`). `ColliderDesc::shape`
  places shapes exactly as faery's `createCollider.ts` did, since the content was authored against
  it: `size` is half-extents, `offset` the bottom center, shapes other than ellipsoids are raised by
  their half-height, and only ramps turn by `facing`. Ellipsoids and ramps are convex hulls. Only
  static solids are built (walkable or not); shapes are built per instance, not cached per exemplar,
  since only hulls cost anything and 3 of 580 descriptors are ellipsoids. A floor region is one
  closed trimesh with `FIX_INTERNAL_EDGES`, built in its mesh task: `PHYSICS_FLOOR_THICKNESS` thick
  under the drawn top (`level + raise + TIER_OFFSET`), holes included, faces oriented in code
  whatever the rings' winding (unit test in `floor_mesh.rs`). One shape per region leaves no seams
  on its top for the controller to catch on; faery's convex pieces did, and dropped holes. Floor
  depressions (planned, for sliding-block puzzles: a property of the floor surface) move the top, so
  the collider follows them. Groups: Floor, Wall, Fixture (by the exemplar's `kind`). Colliders'
  `user_data` is the owning entity, for picking later; the F3 view draws every scenery collider, and
  ground only for shown parcels.
- **D39** Generated trees get a trunk capsule each (blocks walking) and a canopy over the forest
  (catches what falls onto it, so an actor dropped there cannot land in a pocket between trunks 0.4
  m apart). Design in `panoply_terrain::flora_physics`'s module doc: the canopy is quantized to the
  terrain grid, covering tree cells and enclosed clearings found by a flood fill that looks 4 cells
  into neighbouring parcels, one continuous trimesh 2 m over the ground, never over cells with
  terrain effects. Both are computed in the flora task and owned by the parcel's flora entity
  (`OwnedColliders`, D38); `user_data` is the parcel, so the F3 view draws them for shown parcels
  only. Every trunk's radius is 0.3 m, scaled with its tree; shrubs and herbs have none. Trees
  placed as fixtures are authored: they get their descriptors' colliders and no canopy, and a pocket
  among them is an authoring error. The canopy collides with everything for now: when picking and
  sight rays arrive (PAN88, PAN3), their query filters exclude `CANOPY`.
- **D40** Actors are a crate, `panoply_actors`, since the editor sees only engine crates (D37) and
  will edit actors. The precinct file format is a crate of its own, `panoply_precinct`
  (`PrecinctAsset`, its loader and saver, and the instance data it holds), which `panoply_scenery`
  and `panoply_actors` both depend on: a precinct holds both scenery and actors (D24), and with the
  format in scenery, scenery would have to name actor types, a dependency cycle. Scenery still
  registers the asset and spawns precincts. (PAN3a)
- **D41** Actors move with `rapier3d`'s `KinematicCharacterController` (D36: no fork), in
  `FixedUpdate` after the realm steps, so colliders inserted since the last tick are in the broad
  phase. Bevy main has no transform interpolation, so `panoply_actors::actor_physics` draws each
  actor between its last two ticks' positions, as Bevy's `physics_in_fixed_timestep` example does.
  The capsule (`CollisionSize`, R4) is swept as a query shape; that it was not also a collider is
  superseded by D95. An actor gets physics when its footprint is built (D67) and a ray down from it
  hits a collider. (PAN3f)
- **D42** The camera follows an entity named in `Viewpoint::follow` (R102's active entity), set to
  the player's actor at spawn. Moving the viewpoint any other way (`GotoLocation`, the free camera's
  arrow keys) clears it, so plans and the editor look anywhere without fighting the actor; W or S
  sets it again. It trails the entity as faery's camera did, rather than sticking to it, so falls
  and starts show on screen; locked to the actor, a fall read as the ground rising, at the right
  speed but mushy to the eye. Keys follow faery's player controller: W walks away from the camera, S
  backs toward it, A and D turn the camera, and the actor travels along its facing while turning
  toward the key's heading, so it curves rather than strafes (R29). W and S left the free camera,
  which flies on the arrows alone. An actor counts as grounded only on walkable ground (a cast down
  finds a normal with y at least 0.7): rapier's own `grounded` includes steep slopes, where an actor
  that stopped falling would stick instead of sliding (R24). (PAN3g)
- **D43** Character models face -Z in their files, and an actor faces +Z at heading 0, so Bevy's
  loader turns each character scene's root around (`GltfConvertCoordinates::rotate_scene_entity`).
  It is set by a `.glb.meta` beside each file, written by `pipeline.ts` (D7) for every model in
  `artwork/characters`: a meta file applies to every load, including the warm-up's folder load,
  where a setting passed in code would depend on which load came first. Not `GltfPlugin`'s default,
  which would turn scenery too, and not props, which hang from the hand's bone. (PAN3i)
- **D44** An actor's clip follows its measured speed along its facing over the last fixed tick, not
  its intent, so an actor stopped by a wall stands rather than walking in place, and backing up
  plays the walk backward. Gaits and their thresholds follow faery (R18): above 3.5 m/s, not at it,
  is a run, so the player's jog stays a fast walk. Crossfades are Bevy's `AnimationTransitions` over
  one `AnimationGraph` per skeleton, every clip a node under the root, so a layer (R39's gestures)
  adds nodes and a mask. Species name their clips their own way through the `ClipNames` aspect,
  faery's `actionMap`. (PAN3i)
- **D45** What a field's value refers to is its type, not an annotation. faery's reflection marked
  plain types with a `subtype` for the property editor (a string marked `dialogueState` showed a
  drop-down of the dialogue's states; see [faery.md](faery.md), Editor); in Panoply such a field is
  a newtype (`struct DialogueStateId(String)`, serialized as its inner value), and the editor picks
  a widget by the field's reflected type. JavaScript had no runtime types, so faery needed
  annotations; Bevy's reflection has them, and the newtype also stops code passing a realm name
  where a model path belongs. Annotations remain for how a primitive (`f32`, `String`) is shown, not
  what it means: a range, a step, a multi-line text box, as reflect custom attributes.
- **D46** Facings are stored in degrees (0 faces +z, 90 faces +x), for scenery and actors alike, and
  turned to radians once, at spawn. Ease of editing no longer decides it (feathers' number input
  shows units), but degrees hold authored angles exactly: quarter turns and snapped increments are
  whole numbers, where radians are never exact, so comparing facings (axis-aligned walls, whether an
  edit changed anything, stable saves) needs no tolerance. Radians would match the runtime values
  (`ActorMotion::facing`) and save the conversion. (PAN3l)
- **D47** A precinct's actors name their exemplars by path, as scenery's type tables do, rather than
  as handles loaded with the precinct, so a missing exemplar cannot keep the precinct (and its
  scenery) from loading. The player is not a precinct actor: a new game places the player (X46).
  (PAN3l)
- **D48** Animation states are a fixed enum in code, each with faery's clip fallback chain, fade and
  playback, rather than data in the species' assets: species differ by which clips they have, which
  the chains absorb, and by names, which `ClipNames` maps (D44). The state is chosen each frame from
  the body's measured motion, as gaits are: falling is physics' flag (more than 0.7 m above the
  ground since leaving it, so steps down and slides are not falls), turning is a measured turn rate
  while standing. A landing is an envelope: the crossfade in, a hold at the clip's first frame (its
  deepest crouch, which the crossfade would otherwise blend away), the clip's rise, the crossfade
  out. Moving cuts it short after the hold, so input waits on a clip no longer than that. (PAN3j)
- **D49** Undo history addresses what it changes by a stable key: the asset's key and a property
  path within it, never an `Entity`. Values may be component values edited through reflection, as
  aspects are (assets realized as components); what history must not hold is entities or the
  relationships between them (hierarchies), since undoing a spawn would then rewrite `Entity`
  references across the history, the problem that stalled the author's undo PR (bevy#23373). A
  changed asset is realized again.
- **D50** A frame-rate regression is fixed before more features land: once measured, it becomes the
  first chunk in the roadmap. Slowdowns that overlap are hard to tell apart, so none is left to
  accumulate behind another. The target is D17's. (PAN3p is the first.)
- **D51** Parcel ground collides as a trimesh, not a height field: terrain has holes
  (`TerrainOptions::Hole`), which a height field cannot have. Actors fell through the seams between
  parcels only in an early faery that used height fields; they have never fallen through the
  trimeshes, here or in faery's later versions. So off the map's edge and through a hole are the
  only ways out of the world. Off the map, and where no tile is placed, a realm has its default
  contour, usually open water or the empty tile, which has no ground; the playground's is the empty
  tile, and it has a large hole at (23, 43).
- **D52** Widgets get their keys from the action mapper, not from Bevy's `InputDispatchPlugin`,
  which the app disables; how is in `src/widget_keys.rs`. One arbiter then decides every key: with
  Bevy's dispatch beside the mapper, a key typed in a text field also reached game actions, and a
  consuming context could not keep a key from a focused widget. Feathers stays unmodified, since the
  mapper delivers the `FocusedInput` its widgets already read; a context per widget kind,
  `bevy_action_map`'s D23 pattern, would have meant reimplementing keyboard handling for every
  feathers widget. Where a key goes follows focus, read from marker components the plugin makes
  required by each widget: a zero-sized type per kind rather than an enum, so a game links only the
  widgets it uses. Meant for any game pairing a mapper with feathers, so the module names no Panoply
  type and can move to `bevy_action_map` (its X14). Reversing it lets typing reach game actions
  again. (PAN33)
- **D53** The app's mode is a Bevy state, `GameMode`, of two values, play and edit; the editor's
  modes (realm, terrain, scenery, catalogs) will be sub-states of edit, not siblings of play with a
  computed state for what the editor modes share. A build without the editor has only play, and what
  every editor mode shares (the free camera, Go To moving the view) is then the parent state itself.
  Each mode's keys are a context active only in it (`active_in_state`), so WASD and the arrows drive
  the free camera in edit and the player's actor in play, as in faery. Reversing it means the
  computed state and an editor-modes list kept in step with it. (PAN22)
- **D54** The editor edits assets in memory and saves them only when asked. An edit changes the
  loaded asset (`Assets::get_mut`), so the world shows it at once, and marks it in `UnsavedAssets`;
  the save button writes every marked asset, each type registered with `register_saveable`, through
  a temporary file renamed over the original. faery showed many edits only after a save, through the
  file watcher's reload; Panoply's never wait for it. Asset events never mark an asset, so the
  reload of a file just saved leaves it saved; an asset whose reload is expensive (a precinct, which
  respawns its actors) must also ignore the reload of its own save, which its first editing chunk
  handles. Writes are synchronous until an asset is large enough to need a task. JSON is written in
  the authored files' form (faery's `JSON.stringify`): arrays of numbers on one line, whole floats
  as integers, so a save changes only what was edited. Reversing it means edits that show only after
  saving. (PAN29)
- **D55** Character, scenery and prop files are Blender 5.2 files, exported with the settings each
  file remembers (`EXPORT_SETTINGS` in `scripts/blendtools.py`), which File > Export > glTF 2.0
  opens with and `blend_export.py` uses. A clip is an NLA track, named by the track (NLA Tracks
  mode): Actions mode also exports hidden objects' actions and doubles the channels of an action two
  strips use. Remembered settings, not 4.2's collection exporters: an exporter cannot sit on a
  scene's root collection, and one on a collection leaves out any object later added outside it.
  Actions keep their names, since other files link them from `humanoid-armature.blend` by name.
  Blender 5.2 exports 3.5's characters differently in ways `blend_cleanup.py` repairs in the file,
  each matching what 3.5 exported; the one that was never well defined is IK/FK switches, constraint
  influences some clips leave unkeyed, which take whatever value Blender last evaluated, so every
  clip now keys them. Specular is the exception, left as 5.2 exports it: 3.5 wrote tints above 1,
  derived from the base color, and exporters before it wrote none. `blend_inventory.py` reports a
  file's departures from all this, and `glb_compare.py` what a re-export changed. Reversing it means
  going back to 3.5, whose exporter read the stash tracks and shortened strips correctly only by
  accident. (PAN48, PAN50)
- **D56** faery's archetypes reach Panoply by merge, through `convert_archetypes.mts`, not by hand
  as each feature lands. faery's world was built unevenly, some kinds of content far more complete
  than others, so each feature that lands has data waiting in faery; with the merge, adding the
  aspect's case to the converter and rerunning brings it to every exemplar at once, while hand edits
  in Panoply stay. It relies on Panoply's catalogs and exemplar names matching faery's one for one,
  as they did when it was written. How it merges is in [faery.md](faery.md), Migration scripts.
  Reversing it means freezing the converter and porting each aspect by hand. (PAN51) Since PAN102a a
  run merges only the aspects it is told to: Panoply's catalogs had moved on (a renamed `kind`,
  slots and terrain effects moved elsewhere), so a full run would undo them, and no full migration
  is to come. The converter stays as the reference for how each faery aspect maps to Panoply's.
- **D57** The primary camera uses SSAO at Low quality with SMAA, in place of 4x MSAA. Faces in shade
  get only ambient light, which alone leaves their relief flat. SSAO requires MSAA off, and dropping
  MSAA pays for most of it: at `perf.py`'s one stop at play distance the pair costs about 0.7 ms
  more than MSAA did, on Aerdra and the Mac alike (`docs/perf.csv`). High costs up to 3 ms more than
  Low, and Low shows no noise. SMAA has been judged only on the two high-density displays, Mac and
  Aerdra, where aliasing hardly shows. Reversing it means giving up the occlusion to have MSAA back,
  and leaves the prepass unused. (PAN52)
- **D58** The editor has one undo history, not a context per asset as bevy#23373 has per entity. One
  mode edits several assets and two modes edit one (the terrain map, from PAN37 and PAN38), and
  separate histories would lose the order of those edits. Each entry records the mode it was made
  in, and undoing or redoing returns there, so the change lands where its panel shows it. Switching
  modes is not an entry: browsing would add steps to undo and clear redo. Reversing it means
  deciding which history Ctrl+Z means in each mode. (PAN42)
- **D59** Superseded by D114. What can be done to a thing is one universal aspect, `Interactions`, a
  list of entries in the asset, on anything: a mod can add assets and formulas but no Rust aspects,
  and actions like Unlock cross kinds of thing, where faery wrote them per aspect. Aspects for a
  kind (`Container`) hold its data and native code and no entries, and an exemplar's aspects are the
  interface `self` has. An entry's `when` is a formula, `None` meaning always offered; its `action`
  names a native event registered with the aspect it needs, so an exemplar without that aspect
  cannot perform it. An override replaces the whole list. The probe sweeps a box from feet to head
  rather than casting a ray, to find a chest on the ground and a sign at eye level alike. Reversing
  it means per-kind entries, which only Rust could extend. (PAN21)
- **D60** UI that shows or edits dynamic data is written as if Bevy had a reactive framework, as
  faery had solid.js, so that adopting one when it arrives changes little. A view is a function of
  its state: it reads the model where the model lives and keeps no copy, each read standing in for a
  future tracked dependency. Children that depend on data are built by `bevy_immediate`, keyed and
  owned by their parent, never by a queued spawn into a remembered entity, which can be despawned
  before the spawn lands. What is computed from the data is a plain function of its inputs
  (`filtered_items`), a future memo. A widget's own state (a filter, a selection) sits in a
  component on its root, a future signal. A widget that edits changes the model through a named
  operation (`NavPointEdits`) and does not update its own display, which follows from the model. A
  system that derives a property outside a view (`enable_buttons`) recomputes it from the model and
  writes only on a difference, a future effect. Reversing it means settling on push updates per
  widget, as `build_rows` was, each with its own staleness to manage.
- **D61** The game's world picking casts the pointer's ray at rapier colliders, not meshes, as faery
  did: colliders are what the probe and physics already agree on, and an animated or many-meshed
  model needs no special handling. Behind every hit stands `WorldBackstop`, an entity that exists to
  be hovered during play and carries the game's cursor; the editor's panels keep the system cursor,
  since `DefaultCursor` is global and a window's `EntityCursor` is not read. The editor's view pane
  ignores the pointer, so hits reach the world through it. Reversing it means mesh picking, whose
  hits on terrain and instanced foliage would have to be filtered. (PAN60)
- **D62** How scenery moves is one aspect, `SceneryAnimations`, a list in the exemplar of clips
  played together, each following a named boolean input or looping, as faery's `animations` did for
  all its doors, containers, switches and traps. An aspect for a kind (`Container`) owns the state
  an input reads and knows nothing of clips. Inputs are an enum, each read natively, until SAGA can
  read them. Reversing it means each kind binding and playing its own clips. (PAN63)
- **D63** The listener is not the character's head or the camera but the part of the screen the
  player is attending to, so a sound's loudness is faery's curve from the viewpoint, set when it
  starts, and left and right are the screen's: Bevy's spatial audio only pans it, from a listener on
  the camera. A tiny `SpatialScale` holds rodio's inverse-square distance term at 1, which would
  otherwise measure from the camera and change with zoom. Reversing it means tuning the scale
  against the camera distance and losing the authored cut-off at 16 m. (PAN64) An ambient sound's
  loudness follows the view instead, and all the sources of one file in earshot play as one loop, as
  loud as the loudest, as faery's did: a loop each would play the recording over itself. (PAN174)
- **D64** The camera works as film and theatre do: a jump in space or time (another realm, a
  teleport, a passage of time) is a hard cut, and movement within a scene a smooth change of view. A
  gliding camera across a jump reads as travel that did not happen. `Go To` and
  `Viewpoint::follow_snapped` cut; D42's trailing is the smooth case. In play, restoring a saved
  game and respawning after death always cut, however near; a cut scene's change of focus to another
  character is smooth when the two are near, for continuity, which setting `follow` already gives,
  and cuts when they are far. A portal is neither (D220). (PAN56)
- **D65** Creating a realm writes its files at once, rather than waiting for Save: a realm exists
  only as files, and an asset with no path cannot go through `UnsavedAssets`. So creation is not on
  the undo stack. Reversing it means giving in-memory assets a path and letting realms load without
  a file. (PAN35)
- **D66** Editor overlays are retained meshes from `panoply_overlays`, forked from
  `bevy_reactor_gizmoids` without its reactive scope, which Panoply does not use; its `ShapeBuilder`
  was rewritten to fix its stroke bugs. An overlay is a component holding just what its shape
  depends on, written only on a difference, and the mesh is rebuilt when it changes: faery's many
  tool overlays without a reactive framework, each a shape and a short update system. The crate
  holds no Panoply types, so it can leave the workspace. Reversing it means immediate gizmos,
  redrawn every frame and without the faint underlay where the scene hides them. (PAN36) Terrain
  overlays are lines instead, Bevy's retained gizmos (`Gizmo`, `GizmoAsset`), rebuilt the same way:
  a contour seen edge-on loses a flat stroke but not a line, and the underlay, which shows where an
  overlay passes through scenery, matters little on the ground. (PAN38b)
- **D67** An actor moves, and gets physics, only where its footprint is built: every parcel and
  precinct under its capsule plus half a metre is loaded and has no colliders still to build
  (`GroundReady`, the `area_waiting` of `TerrainPending` and `SceneryPending`). Elsewhere it holds
  as it is, mid-fall included. Physics ground comes from the parcel and precinct caches, which
  follow the view and evict what they drop with its colliders, so an actor away from the view can
  lose its ground; moved then, it fell through where it stood (notes, the 3 fps spiral). The
  alternative, keeping what lies under actors out of eviction, ties physics further to the drawing
  caches. No step count is kept for new colliders: `move_actors` runs after the realm steps, and
  only the stepped realm's actors move. Reversing it means actors simulate on ground that may be
  gone. faery's `isPhysicsReady` was the same check (faery.md, Actors and navigation). (PAN66b)
- **D68** A frame catches up at most four fixed steps (`MAX_CATCH_UP_STEPS`: `Time<Virtual>`'s
  `max_delta` at 62.5 ms, in place of Bevy's 250 ms, 16 steps at 64 Hz); time past that is dropped.
  A step that costs more than its 15.6 ms otherwise freezes the game: each frame owes more steps
  than the last until the cap, which at 16 steps held the editor at 3 fps (notes, the 3 fps spiral).
  Capped at four, overload slows the game instead, at R + 4c a frame for a step cost c and the rest
  of the frame R. Play is not timed finely, and below about 12 fps the game stops being watchable
  ([goals.md](goals.md), Art), so slowing is acceptable where freezing is not; four still absorbs an
  ordinary hitch without losing time, where two would drop time on any frame over 31 ms. The clamp
  is on virtual time, so animation, camera easing and the fixed steps slow together. The hitch log
  names frames over the cap and the time each dropped. Reversing it means overload freezes the game.
  (PAN66c)
- **D69** A formula in an asset is a string in the field it drives, typed `Formula<T>`, compiled as
  the asset loads against one host frozen at startup ([saga.md](saga.md), Formulas in assets). A
  string keeps assets plain JSON, and compiling at load reports an error when the content changes,
  not when a player first meets the formula. One that fails compiles alone and keeps its error,
  since a typo would otherwise drop every exemplar in its catalog, and the editor can list them
  (X94). Reversing it means a tagged form in the asset, or compiling on first use. (PAN45b)
- **D70** A save chunk's entries are written by aspects, keyed by the aspect's name, with serde
  payloads as MessagePack maps of named fields ([save-games.md](save-games.md), Chunk format). A
  name is short and survives code moving between modules, where a type path does neither; named
  fields give schema evolution by presence and absence, with no version number; and serde ignores a
  field it does not know, where Bevy's reflect deserializer rejects it. Reversing it means a format
  version with migrations, or saves that break on refactors. (PAN45c)
- **D71** Whether a formula's `self` has the components it reads is checked once its exemplar's
  `extends` chain has loaded, not as it compiles ([saga.md](saga.md), Values). A formula compiles as
  its catalog loads (D69), before an `extends` naming another file may have, so the compiler checks
  types and lists the components, and each exemplar's `LoadedWithDependencies` checks them against
  the aspects along its chain. Checking when an instance spawns would find the error only once one
  was placed; checking only at runtime would give up the check. Reversing it means compiling only
  after every chain has loaded, or no check before play. (PAN45c)
- **D72** The property editor's widgets read values and never write them. Each changed widget asks
  for an edit, a root (where the value lives, named by a stable key, D49), a path within it and a
  new value of the field's real type; one system makes the frame's edits after the panel has run,
  records each in the undo history, then copies the shown values for the next frame. Only the walk
  that draws the rows and the roots touch reflection, so a new place to edit (an instance, a nav
  point) is a new root, a type a mod declares (PAN104b) is another walk and root beside
  reflection's, and moving to `bevy_reflect2` (X98) touches those alone. arbor_day's panel, which it
  forked, wrote through `&mut dyn PartialReflect` as it drew, which undo could not record. Reversing
  it means widgets bound to the data again, with undo snapshotting whole values. (PAN28a)
- **D73** Saving a catalog writes its edits into the file's own JSON, read again at save time,
  rather than writing the exemplars out ([Exemplars.md](Exemplars.md), Saving). The exemplars are
  not the whole file: the loader skips aspect types no plugin registers, serde ignores fields no
  type has, and the file omits defaults and writes `extends` relative to itself. A merge keeps all
  of that, and a save's diff shows only the edit. Reversing it means saving the model and losing all
  of that, or a model that keeps every unknown. An exemplar created in the editor is inserted whole
  beside the merge (PAN28n). (PAN28b)
- **D74** A stateful aspect is its authored state, serialized in the exemplar or the authored
  instance; the state play changes is a separate component the aspect inserts
  ([Exemplars.md](Exemplars.md), Config and state). The asset stays the author's, editable while the
  game runs, and a save holds only what play changed. `Lock` and `LockState` worked so first.
  Reversing it means aspects whose fields play overwrites, so saves must hold whole aspects and an
  edited asset cannot reach a saved game. (PAN28b)
- **D75** A text input's edit is committed on Enter or on losing focus, and Escape puts its text
  back, through one observer pair on every Bevy `TextInput` (`text_commit.rs`), which triggers
  Bevy's own `ValueChange<String>` with `is_final` set, the event whose doc already covers "input
  lost focus". Bevy's text input reports only keystrokes, and an edit per keystroke would rebuild
  instances for every half-typed path. The module holds no Panoply types, so when Bevy commits text
  itself ([bevy#26500](https://github.com/bevyengine/bevy/issues/26500)), it goes. Reversing it
  means each widget handling Enter and focus on its own. (PAN28c)
- **D76** A property root lends its value to the edit (`PropertyRoot::modify`) rather than writing
  values itself, and the editor makes every kind of edit in one place (`EditOp`): a write, an item
  put into a list, an item taken out, each returning the edit that undoes it. Bevy's `apply` never
  shortens a list, so a list needs edits of its own, and with the operations in one place each new
  root (an instance, a nav point) gets them all by lending its value. A variant switch is a write of
  the whole enum, built from the fields the variants share and the rest's defaults. Reversing it
  means every root implementing every operation. (PAN28f)
- **D77** A model picker lists every named scene of its kind's folders under a row per file, as
  faery's grouped them: `characters/` for a `Skin`, `scenery/models/` and `terrain/models/` for a
  `SceneryModel`. A `Skin`'s list includes the features (hair, hats). Bodies and features are
  sibling scenes, and nothing in the glTF tells them apart. Leaving out the scenes that archetypes
  list as features, or matching name prefixes, would guess. Reversing it means marking body scenes
  in Blender, as scene extras, and re-exporting every character file. (PAN28g)
- **D78** What a property editor root can do beyond `PropertyRoot` is a trait of its own, found on
  the root by a cast through reflection (`#[reflect_trait]`, as the loader finds `Aspect`): roots
  derive `Reflect` and are registered, and an exemplar's root registers `AspectHolder`, which adds
  and removes aspects. A root that lacks the trait refuses the edit. Methods on `PropertyRoot` with
  failing defaults would put each kind of root's operations on every root: nav points, quests and
  dialogues hold no aspects. Reversing it means those methods. (PAN28d)
- **D79** Superseded by D90. An asset type is an exemplar when its instances may differ in which
  parts they have, and gain from composing aspects: walls, fixtures, actors, items, terrain effects,
  and floors (PAN74). A sequence or a state machine, as a quest or a dialogue, is an asset type of
  its own, since aspects would not compose it. Floors were made assets in 2024, when a floor's only
  aspect was its material; as exemplars they get the list, the property editor and saving that
  exemplars have, and room for footsteps, slipperiness and depressions. Reversing it means an editor
  of its own for each asset type that is not an exemplar. (PAN28d)
- **D80** An actor's place is not saved with its home precinct, on eviction or on save: when the
  precinct loads again, or a save is loaded, its actors start at their authored places and their
  goals take them to wherever the hour puts them. Time passes while a precinct is away, and its
  people go about their day rather than wait, frozen, where the player left them; arriving at night
  may find someone already in bed. A load is a hard cut (D64), so actors moving back across it does
  not read as vanishing in view, and a saved place can never come back stale, inside scenery a later
  phase added (PAN310). What play changed that goals cannot redo (a death, an inventory, an actor's
  home) is still saved ([save-games.md](save-games.md)). Followers travel with the player and keep
  their places in the player's chunk. Reversing it means saving every moved actor's place, and a
  world that waits for the player.
- **D81** Code and content are licensed apart, by path, in one repo: code stays MIT or Apache 2.0,
  so others can build on the engine, and content (`assets/`, `artwork/`: models, textures, sounds,
  music, maps, exemplars, writing) is CC BY-NC-SA 4.0, so it can be remixed but not sold. Content
  made by others keeps its own licence, listed in [CREDITS.md](../CREDITS.md), as Bevy lists its
  assets, and must be one that lets the repo carry it, so nothing bought under a licence (faery's
  Quill, Agfa's, gave way to Felipa). The game's name is kept, so a fork renames itself and the name
  always means the official, free release. The threat is a stranger selling the game, or a copy
  carrying malware, abroad where a lawsuit cannot reach; the stores they sell through act on a
  takedown notice, which a non-commercial licence makes clean and MIT does not. One repo, since a
  content repo of its own would slow every chunk that touches both. Reversing it means the content
  is anyone's to sell.
- **D82** A mod is data and SAGA, never native code or shaders: no plugins, no dynamic libraries, no
  WESL ([modding.md](modding.md), What a mod can do). SAGA has no file or network access, so a mod
  cannot reach the player's machine; a shader can still hang the GPU, so mods ship none. A mod's
  files are untrusted input: each loader rejects a malformed one without panicking, as SAGA's
  compiler does. Reversing it means vetting every mod as a program.
- **D83** The property editor's layout, mocked up as boards B, C and D of
  https://claude.ai/artifact/YPCJCQ8fXaev38pqT3Dmm9. A row is a caption in a column of fixed width
  at its left and a widget filling the rest; a vector's three inputs share its row. Every × sits in
  one column at the right, in headers and rows alike: headers keep the rows' right padding, and the
  × is no wider than the column. Captions are in sentence case ("Half extents"), each given by a
  `DisplayName` annotation on its field rather than derived from the field's name; list items are
  "#1". A struct's or item's fields are set in behind one stripe, and a variant's fields sit beside
  their siblings, not deeper. Panes, structs and items collapse behind a chevron, and a collapsed
  one shows a summary on its header (a list's length, a collider's shape and size). An aspect's pane
  header has an icon beside its title. The rows still to come: colors a swatch per slot, an unset
  one dashed; features a checkbox per slot in two columns, with "3 of 14" on the header; a map's
  entries a key input and a value; an inherited aspect dimmed, "inherited" on its header. Chosen
  over a Blender-style split with stacked vectors (A), too tall for a 328 px panel, and over a
  restyle after feathers' Figma (inset sub-panes, one ⋯ menu per header, captions inside widgets),
  which read less clearly. Reversing it means restyling every kind of row. (PAN28l)
- **D84** An actor's feature and color slots are read from its skin's character file, marked in
  Blender, rather than listed by hand in `FeatureSlots` and `ColorSlots` aspects. A feature is a
  top-level object with the custom property `feature`, which `pipeline.ts` makes a scene of its name
  (the file's own scene, holding every object, is not a feature); a color slot is a material with
  `color_slot`, which the body scene or a feature scene uses. The hand lists had drifted from the
  meshes: 16 exemplars held 25 colors for materials their skins lacked (deleted here), one prototype
  listed a slot its mesh lacked and missed the material it had, and one listed a feature its file
  lacked. Color slots are opt-in, so a material such as an eye, which varies from model to model, is
  never a slot by accident. The editor reads the slots from the loaded `Gltf`'s scene worlds
  (`GltfMaterialName`, extras), not from the file, through `PropertyMapKeys`, a reflected trait by
  which a map aspect gives the keys it may hold. A key outside the slots stays in the file, unused
  and not shown; `asset_xref.py` reports it. Reversing it means hand lists again, which a validator
  would have to check against the meshes. (PAN28k)
- **D85** An aspect's map with string keys is a `BTreeMap`, and the catalogs keep each such map
  sorted by key, so saving changes only the lines of the keys edited ([Exemplars.md](Exemplars.md),
  Saving). A `HashMap` serialized in hash order, so a renamed key, or one whose removal was undone,
  landed on an arbitrary line. Order means nothing to these maps: each is looked up by key, and the
  panel shows keys sorted anyway. The catalogs' maps were sorted once, here. Reversing it means an
  ordered map keeping each file's order, with undo putting a removed key back at its index. (PAN28k)
- **D86** Revised by D172 for remarks, and by D216 for quests' lines and the flag. Dialogue and
  remarks compose apart from goals, each through one native aspect listing set assets, with a flag
  to inherit the parent's list ([Exemplars.md](Exemplars.md), Dialogue and remarks). An aspect per
  package needs keyed or external aspects, still open for goals; one ordinary aspect needs neither,
  can be built now, and keeps a guard's quest lines an override, not an added aspect. Given up: a
  quest's goals and lines travelling as one bundle, and two mods adding lines to one character both
  surviving (PAN311). Reversing it means dialogue in behavior packages. (PAN99)
- **D87** A precinct instance's `SceneryInstanceId` is `Keyed`, a key saved with it, or `Internal`,
  a number assigned as the precinct loads, neither saved nor stable across edits. Its label, the
  name text uses, is kept beside the id, so a rename changes no identity. Scripting and saved state
  ([save-games.md](save-games.md)) refer to instances by key only, so an instance has one while it
  has a reason, and saving gives and takes keys ([instances.md](instances.md), Ids). Other walls and
  fixtures, most of a precinct, carry none, which keeps them featherweight. Whether a door or chest
  is open does not save, so it needs no key for that. Reversing it means internal ids saved and kept
  stable through every edit. (PAN99, PAN110)
- **D88** An aspect's config is what is authored, on an exemplar or on an instance overriding it,
  and its state what play changes and a saved game keeps ([Exemplars.md](Exemplars.md), Config and
  state). Exemplar and instance are layers of one kind, not two kinds as faery's props and config
  were; app preferences are settings (`SettingsGroup`). Since an aspect declares its state, an
  instance with one gets a key (D87) as its precinct saves. Reversing it means a save game finding
  an instance some other way. (PAN94, PAN110)
- **D89** A placing tool only places: a press puts the instance where its own shapes, cast along the
  pointer's ray, first touch, dropped onto what is under them, and a drag turns it toward the
  pointer on a dial, before the release commits it (`placement.rs`). So a mug goes on a table
  without selecting the table, and the turn that most often follows a placement needs no mode
  switch. Picking what is there is selection mode's (PAN88), and moving or turning it afterwards the
  gizmos' (PAN92). A drag's turn is that placement's alone; the keys set the tool's facing, since a
  vase set at an angle is more often followed by a bed square to a wall than by another vase.
  Wall-hung fixtures need no case of their own: they are raised in their exemplars, and land against
  a wall. Reversing it means place mode also selecting, as a sequencer's notes do, and an instance
  on another losing to the instance under it. (PAN96)
- **D90** An asset type is an exemplar when its instances may differ in which parts they have, and
  gain from composing aspects into entities; every other asset type loaded and saved is a catalog
  entry, a typed record with no aspects and no prototype ([Exemplars.md](Exemplars.md), Catalogs).
  Catalog entries share one generic loader, list, property editor root (D78) and save path, so a new
  kind needs its type, not an editor of its own, as faery's `IMetadata` was the base of everything
  its editor loaded and saved. Floors and terrain effects compose nothing: a floor has no parts,
  every terrain effect holds the one aspect `TerrainEffect` but the hole, which holds `TerrainHole`,
  none extends another, and none spawns. D79 made them exemplars for the editor exemplars had.
  Reversing it means aspects on records that have no parts.
- **D91** A file of catalog entries holds one kind, its extension naming it, and a kind is a Rust
  type, so code shared across kinds is generic over the kind, not type-erased
  ([Exemplars.md](Exemplars.md), Catalogs). An entry has no aliases, so a rename rewrites its
  references. Files mixing kinds, as regional bundles of spawn tables and dialogues might want, are
  X117. Reversing it means type data per kind and untyped handles throughout. (PAN74a)
- **D92** A loader of a catalog entry does no GPU work: an entry is data, and what is built from it,
  as a floor's material, is built by a system and rebuilt on `AssetEvent::Modified`. So an edit in
  the property editor, or a reload, shows at once; the floor loader built its material once, and no
  change reached it. Reversing it means a reload per edit. (PAN74a)
- **D93** The editor picks a small or invisible thing by its `marker` colliders: chalk marks on the
  stage, such as patrol paths, music cues, the sensors of traps and quests, and wandering's tethers.
  They are colliders in the `MARKER` group, which the game's own casts and movement leave out by
  filtering on `BLOCKING`, so a marker is the editor's handle alone and the game reads the mark
  itself. Hints and markers are collider types rather than aspects of their own so that one editor
  places every collider-like volume. A hint is for navigation alone (PAN16f), never built as a
  collider nor picked, as faery built none: beside a door or a stair, it would take the click meant
  for it. Selection mode's ray is the game's (D61) with other groups, stopping at walls, floors and
  ground, so nothing is picked through a wall. Reversing it means a pick shape of another kind, and
  queries that need no filter to miss it. (PAN88)
- **D94** The editor's world tools take the pointer through picking: a backend reports what the
  pointer is over in the world, and the tool observes picking's events on it. So whatever is in
  front, the panel, a widget over the view or a dialog's barrier, takes the press first, as picking
  routes it; a tool polling `PointerState` sees every press, and has to guess which were meant for
  it (PAN103). Picking hygiene: an observer that handles a picking event consumes it
  (`propagate(false)`), so it reaches nothing behind or above its target, unless the observer only
  adds to what another does. Reversing it means each tool filtering presses itself. (PAN88)
- **D95** An actor's capsule is also a collider in its realm's world, in the `ACTOR` group, so that
  picking, the probe and selection mode can hit an actor; the controller's casts filter on
  `BLOCKING`, which leaves `ACTOR` out, so actors never block each other (R86). The collider has no
  body: rapier treats it as fixed, and its broad phase drops pairs of fixed colliders before the
  narrow phase sees them, so no contacts are computed and it need not be a sensor. Its filter is
  every group, since a query meets only colliders whose filter holds the query's groups. It follows
  the actor's tick pose, set only when that moved, because any mutable access marks a collider for
  the broad phase's update; and its insertions and moves do not count as changes to the world, which
  wake resting actors (PAN3p), since nothing stands on an actor. The F3 view still draws actors'
  capsules itself, at their drawn pose, rather than rapier's at the tick's. The collider may be
  taller than the capsule that moves (`CollisionSize::pick_height`, PAN166): a human's stops at 1.4
  m to pass under low arches, short of the head a player clicks on. Reversing it means filtering
  every pick by hand against a list of actors. (PAN89)
- **D96** Cutaways (R15) are chosen as the three.js version chose them ([faery.md](faery.md),
  Scenery), but by the triangle between the ray up from the player and the line to the camera, where
  faery tried a point on each: on each tier the triangle is a segment from under the player toward
  the camera, and every rect it crosses is chosen, so a ceiling anywhere between the player and the
  camera is caught. The camera always looks down, so what lies above it is never in view and the
  segment may stop there. Elements and actors are hidden by their origin, as in faery, not their
  bounds, which would also hide the ground floor's walls beside a rect, reaching up into its volume;
  floor regions by their outline, each on its own, where faery hid a tier's whole floor. The
  player's cutaways and the editor's (Cut, the wall tool's) are lists in one `Cutaways` resource,
  and only what it changes, or what was added or moved, is tested again. Picking and placement pass
  through what is hidden by asking whether the collider's owner is drawn (`owner_shown`, its
  `InheritedVisibility`), not by a group of their own as faery cleared its Visible bit: whatever
  hides an entity, cutaways or anything later, then hides it from picking too, and no collider
  changes when a cutaway does. Reversing it means rewriting colliders' groups as cutaways change.
  (PAN76a)
- **D97** Navigation's input and mesh are Panoply's own types in `panoply_nav`, in the precinct's
  coordinates (its corner at the origin), so a boundary edge lies exactly on x or z = 0 or 64 and a
  saved input does not depend on where its precinct is. The input is plain data: scenery as its
  `ColliderDesc`s where each element stands, so a collider's type, margin and walkability reach the
  generator, and tree trunks as solid cylinders beside them, and each portal's aperture as a
  `Portal` collider, which the generator marks as a portal area, as faery's builder did, so a route
  crosses it or not by who asks: the player's click-to-move may, NPCs may not (R31, PAN16d); floors
  as triangles; and the ground at one vertex per meter, taken from the ground collider's corners,
  not its sixteen triangles to the cell, so its heights carry the smoothing and terrain effects but
  not the 0.25 m detail between; and each 1 m cell's footpath flag (cobbled effects), with a ring of
  the neighbours' cells, as faery's builder took them for its path regions (PAN16c). The canopy
  (D39) is left out, since no route goes over the trees. Rapier's own shapes were the alternative,
  but saving them needs its `serde-serialize` feature and writes each trimesh's BVH, tying the
  fixtures to parry's version. The mesh holds 3D vertices, not faery's plane and 2D vertices per
  polygon, which stay inside the generator (PAN16d); the detail triangles that carried Recast's
  non-planar polygons went with it (D99). Reversing it means changing the generator's input and
  output. (PAN16a)
- **D98** The port of faery's builder (`panoply_nav::clipping`) favours a lean mesh over an exact
  one: navigation approximates how a creature moves, an actor's capsule is round, and its motion
  smooths the corners of a route, so a turn's exact curvature goes unseen, while each vertex costs
  in every later step, the route search included. So footprints are faery's per shape, a box
  square-cornered and a round shape an octagon, grown by the agent's radius and margin; footprints
  grown exactly, as rounded hulls, tripled the lair's polygons (2,878 to 997). Outlines are cut in
  one fixed-point space, about a millimeter, so the same point from two operations is one point and
  neighbours are found by their shared edges, each split first where another piece's vertex lies on
  it; faery's R-trees went. A surface removes whatever lies under it within an agent's height; at
  one height only one keeps the part, a floor over the ground and otherwise the first built, since
  two that both win leave a gap between them. Surfaces whose edges meet within half a climb join,
  where faery rounded a floor's height to the meter to join it. A walkable collider blocks the
  ground and floors but not other walkable colliders' tops, so a piece's ramps and platform join, as
  faery's ramps did not cut ramps; its top past its own edge is held to its highest point, so a
  stair does not cut the floor it climbs to. Floors are not obstacles, as in faery, but the ground
  beside one raised past a climb is cleared by the agent's radius. (PAN16d)
- **D99** Navigation meshes are built by the port of faery's builder (D98), not Recast. On the two
  fixtures it built a precinct in 16 to 28 ms at under 1 MB, where Recast at 0.1 m cells took 103 to
  123 ms and 29 MB, for about as many polygons (1,014 to Recast's 1,044 in the lair); and its edges
  follow the obstacles exactly, where Recast's fall on its grid, which squeezed stairways and needed
  doorways and footpaths widened to survive. Its costs: about 1,100 lines Panoply maintains, against
  a crate, and polygons that are planar, the ground's heights rounded to a quarter meter as faery
  did, so a mesh lies up to 0.125 m off the ground; routes need only where to go, and actors stand
  on physics. Faery's joining of surfaces (`isSamePlane`, `projectVertexToPlane`) adds nothing the
  port lacks, read rather than ported: it merged one plane's regions, which the port does by plane,
  and joined edges collinear in 3D, which shared fixed-point vertices and the join tolerance cover.
  So `rerecast`, the editor's choice of generator and the polygons' detail triangles are gone.
  Reversing it means a generator filling the same `NavMesh` from the same input. (PAN16e)
- **D100** A precinct's navigation mesh is rebuilt when one of the markers that rebuild what it is
  built from is inserted (its scenery, an element's colliders, a floor, its terrain effects, a
  parcel's ground or flora), not when a tool's edit ends: one rule covers every tool, the catalog's
  live edits and a reload, and a drag's rebuilds mid-way cost about 20 ms each off the main thread.
  Only a precinct that has a mesh or a build is marked, so loading builds none unasked. A stale
  build is dropped, which cancels its task, in place of a generation count; the old mesh stays until
  the new one lands. What changes navigation without those markers queues `MarkNavMeshStale`. A door
  polygon names its door by element, so a gate's two leaves are one door, and the element's entity
  is held because a door's state lives there; the mesh's lifetime fits within the entity's, except
  while the old mesh outlives a despawned door, which a reader takes as stale. Reversing it means a
  counter on the precinct and an end-of-edit signal from each tool. (PAN16f)
- **D101** The simulated precincts (R8, `Viewpoint::simulated_precincts`) stay loaded with every
  parcel under them, whatever the camera sees: the precinct and parcel caches load them beside the
  camera's own area, and a parcel out of every camera's view stays hidden, colliders built but not
  drawn. A navigation mesh needs all sixteen of a precinct's parcels, and the camera's area at game
  zoom (about 28 m about the viewpoint) is smaller than one precinct, so before this a mesh waited
  until wandering had cached them all; actors there need the same ground. The box's rule has one
  owner, read by both caches and `SimulatedPrecinct`. No ring of parcels beyond is needed: a
  parcel's edges blend its neighbours' contours, but from the realm map, copied into the parcel. The
  cost is at most 64 parcels building ground and flora out of view. Reversing it means meshes that
  wait on the camera, or built from the parcels loaded. (PAN16f)
- **D102** Actors push each other apart as a velocity added to their travel, eased and capped at 4
  m/s, rather than as contacts between bodies, so the controller still sweeps a pushed actor against
  the world (`actor_bump.rs`). The push starts once two capsules overlap by 0.1 m: a capsule is
  personal space, wider than the body, so overlapping capsules still read as one actor stepping
  aside, and a player walking up to talk does not shove. Who yields is decided by weight, computed
  from the capsule's volume, not set in an aspect, since size is already authored; an `ActorFooting`
  of immovable makes it infinite, a state a goal sets, as for a guard blocking a door. The player
  weighs what its size does; a heavier player made NPCs give way unnaturally. Routes do not read
  weights (D145). Reversing it means rapier bodies for actors, or an authored weight. (PAN90)
- **D103** An override replaces a whole aspect, and fields set at different stages go in different
  aspects, as `Portal` and `PortalTarget` do: a chest's container type in `Container`, its key in
  `Lock` ([Exemplars.md](Exemplars.md), Config and state). No field inherits alone; X99 keeps its
  gate. In faery no field was set at both stages, and instances changed an aspect's config only
  twice, by mistake ([faery.md](faery.md), Aspects), so the split follows lines its aspects already
  drew. A scripted aspect splits the same way, into aspects of its own that `#[require]` joins
  (D121). Given up: an instance that wants a field of its exemplar's stage restates that whole
  aspect. Reversing it means `Inherit<T>` fields and a property editor that shows each as inherited
  or set. (PAN99)
- **D104** An instance may add aspects its exemplar chain lacks, but never remove an inherited one,
  as in faery, which added them 23 times, for per-character behavior and for logic doors
  ([faery.md](faery.md), Aspects). So `Lock` is a mixin any chest takes, rather than a chest and a
  lockable chest being two exemplars ([Exemplars.md](Exemplars.md), Config and state). Reversing it
  means behavior and wiring on per-instance exemplars. (PAN99)
- **D105** State that native systems read is a native component, and behavior over it may be
  scripted. A scripted aspect writes its own state and the native components declared for scripts to
  write, never another scripted aspect's fields, so native code never knows a script's field names,
  and one scripted aspect drives another only through native state or formulas reading it. faery's
  aspects composed through one namespace of fields per instance, so `wall:directDoor` drove `door`'s
  `open` by name, and its container screen closed the lid by writing it ([faery.md](faery.md),
  Aspects). A door's open and locked state stays native, since routing reads it (PAN16j), while a
  key check or a trap's timing can be a script (PAN106c). Reversing it means native systems reading
  scripted fields by name. (PAN99)
- **D106** Superseded by D123. Whether an actor is present (R10) is a native component, since the
  actor controller, the editor and paused goals read it (D105), and the conditions it combines come
  from aspects: a behavior package's `present` hook, a reactive formula in PAN104's set, and a
  native `Presence { when }` aspect, which an instance placed for one quest stage adds (R85, D104).
  The actor is present when it has no condition or any condition holds, as in faery, whose three
  uses phase *Up in Arms*' Sergeant Stone and Crimson Watch (`heroncreek.tsx`); the latch that keeps
  an actor on screen until it leaves, and the editor showing every actor, stay native. faery's other
  actor hook, `idle`, has no successor: its one use, `combatant`'s stance while in combat, is an
  animation state (D48) that comes with combat, falling back to `Stand`; a character's own idle clip
  is `ClipNames`', and idle activities are `Pose` goals. Reversing it means presence decided by one
  aspect, or an idle hook choosing clips. (PAN99)
- **D107** An aspect is native, a Rust type, or scripted, declared in a `.saga` module (PAN104), and
  both are aspects in every sense, known by a key rather than a `TypeId`; behavior packages are
  scripted aspects ([Exemplars.md](Exemplars.md), Aspects). Config is inserted as components by
  default, as every native aspect's already was, so systems query it, formulas track it, and a
  reapplied aspect reaches them as a change; an aspect whose config nothing queries may skip it,
  where memory or archetype counts ask. A native aspect's config is a `Bundle`, so skipping is a
  type and detaching a generic `remove`, rather than a hand-written detach per aspect. The entity's
  union keeps each aspect's resolved definition, since gathering like data from aspects of different
  kinds (an actor's goals from several packages) is beyond Bevy's queries; gathering across kinds
  for every entity every frame stays dear, and nothing needs it. The editor shows the two kinds
  alike, so an author never needs to know which kind an aspect is. Given up: a package as an asset
  type of its own. Reversing it means behavior kept out of the aspect list. (PAN99)
- **D108** A missing piece costs only itself. A quest role whose actor is missing stays unbound and
  is logged, as a missing fixture is, and the quest goes on (D47). A scripted aspect whose module is
  missing or fails to compile is not attached, and its instance's data for it is kept as written, so
  a save writes it back unchanged (X20). A goal `task` that fails to compile disables the aspects
  that use it, not its module, as a formula in an asset fails alone (D69). Reversing it means a
  module's error taking its precinct or its character with it. (PAN99)
- **D109** Routes come from a port of faery's `NavRouteTask`, not a crate, since Panoply builds its
  own meshes; it keeps faery's costs per area and its getting as near as it can, and fixes its
  search, which took the first route found rather than the cheapest (`route.rs`), and which entered
  each polygon at its crossing's middle: a long edge, as along a precinct's seam, cost metres no
  route walks, and turned routes aside, so a polygon is entered where the walk toward the goal is
  shortest (PAN17a). A goal off the mesh is reached as near as can be, or within the query's reach,
  as a chest is opened from any side, so a route fails only for a start off the mesh or a precinct
  whose mesh is not built. A click on a wall routes to the ground at its foot on the side clicked,
  not to the floor just behind it, which is nearer. Reversing it means a crate's mesh format, or
  routes that fail outright where faery got close. (PAN16g)
- **D110** Following a route is a body action, `TravelTo` through the route's turns, below a
  request, `RouteTo`, that plans it, waits while a mesh is not built, and replans when blocked; the
  player's click and NPCs' behaviors make the same request, as faery gave its player a temporary
  action of the kind it gave NPCs (R92). Blocked (R22) counts from where the stall began, not tick
  by tick as faery's did: pressed against a slope, an actor climbs a little and slides back, and a
  tick's climb reset faery's count, so it never replanned. A waypoint overshot slightly is passed if
  the actor is near the next leg, rather than turned back to; the slack is after the corner, not
  before it, since a route's corners lie the agent's radius from what they bend around, and that is
  the humanoids' capsule radius with no margin. Reversing it means a planner per kind of actor,
  actors that stay pressed against a slope, or actors that turn back at a corner. (PAN17a)
- **D111** A portal's view is a camera of its own (D21): the primary camera moved by the offset from
  the near aperture to the far one, keeping its rotation and lens, as faery's was, so a portal
  translates and never turns. Its projection, `PortalProjection`, is the primary camera's
  perspective cut to the aperture's rectangle on screen, with Lengyel's oblique near plane at the
  far aperture, built into one matrix. Bevy's `SubCameraView` makes the same cut for drawing only: a
  camera's frustum comes from `get_clip_from_view`, which ignores the sub view, and the camera
  system resets the aspect ratio to the camera's own viewport, so culling, Bevy's and D20's, and the
  shadow cascade would fit a frustum centered on the view. The camera renders into the corner of an
  image the size of the primary camera's viewport, which the aperture shows texel for pixel. The
  aperture is on a render layer of its own (`PORTAL_APERTURE_LAYER`), which the primary camera
  renders and portal cameras do not: a portal may look into its own realm, and a camera may not read
  the image it writes. The far end loads 8 m about, as the viewpoint's surroundings do, for every
  portal within 24 m of the viewpoint, so that it is there before the aperture comes into view;
  nothing there is simulated (X119). Reversing it means culling that drops what an aperture shows,
  or a camera that can read its own image. (PAN4b)
- **D112** Plans are run by what a failure costs. A broken game reaches players; a broken editor
  reaches only its author, who fixes it on noticing. So a chunk's end runs a few smoke stages across
  the game, every stage of the game's areas it touched, and the plans of the editor areas it
  touched; and the first chunk to end each day runs every plan, so that a break elsewhere is found
  with at most a day's chunks behind it. The game's plans all ran at every chunk's end until they
  took 9 minutes, against 2 and a half for the smoke stages. `smoke` is opted into: a stage without
  it still runs with its area and once a day, where a tag to opt out would let each new stage slow
  every run, as they had. An area is required, and one not listed is an error. Rejected: sizes, as
  Google's small to large, since every plan launches the game. The logic under a rarely used editor
  feature (a floor's height raised) is checked by `cargo test`, with no window, and its plan clicks
  it at most once, to show it is wired. Plans do not check overlays or layout: overlays are
  debugging aids, used to find bugs themselves, and layout is visual, seen when the pane is next
  used. The species' fights (`species.py`) run only when a species or combat's code changes, since
  `combat.py` covers the rules they share. Reversing it means every chunk's end paying for the whole
  game and editor again. (PAN118, PAN299)
- **D113** A scripted aspect's config and state are each a component with an id of its own,
  registered at runtime (`ComponentDescriptor::new_with_layout`), all laid out as one Rust type,
  `ScriptedFields`, which holds the aspect's declaration and its values ([saga.md](saga.md),
  Aspects). So change ticks, queries and formula tracking tell scripted aspects apart as they do
  native ones, and a clone handler of its own copies them when an entity is cloned. They are read by
  id through `ScriptedComponents`, never `ReflectComponent`, which would go by `ScriptedFields`' own
  id. A scripted aspect's key is its module's path from the asset root and its name
  (`scripts::toggle_switch::ToggleSwitch`), absolute, so no `package::`. A formula reads it by the
  accessor its `#[accessor(...)]` names; one without it cannot be read. Until D117's index (X139), a
  formula sees the scripted aspects its own catalog file names, the modules its loader loads anyway.
  Given up: a scripted aspect is opaque to Bevy's reflection, so the inspector, BRP and saves reach
  its fields only through Panoply's code. Reversing it means one component holding every scripted
  aspect of an entity, whose change ticks cannot tell them apart. (PAN104a)
- **D114** Interactions are declared in scripted aspects, beside the state they act on, each with a
  caption, a `when` and an effect run as it is performed (D105); the JSON `Interactions` aspect and
  `register_interaction_action` go. D59 made one universal aspect because a mod could add no Rust
  aspect; a scripted aspect is how a mod adds behavior, so the reason holds, and an aspect's
  behavior stays in one place. An exemplar offers the interactions of every aspect it has, and its
  aspects are the interface `self` has, as in D59. The probe sweeps a box from feet to head, as D59
  had it. Reversing it means interactions written in exemplars again, apart from the state they
  change.
- **D115** Behavior lives in assets, not Rust ([goals.md](goals.md), Data over code). Rust holds the
  state that native systems read (physics, routing, animation), host functions and host commands;
  what is done with them is SAGA by default: a sensor's filter, a lock's key check, a trap's timing,
  an interaction's action. Native code needs a reason, a system that reads the result or a cost a
  script cannot meet. So a mod reaches as far as the game's own content does, and game design is
  tuned without a rebuild. With D105, which keeps the state native. Reversing it means behavior that
  only Rust can change.
- **D116** A native aspect follows scripted state through a read-only formula in its config: a
  scenery animation's `when`, replacing the `AnimationInput` enum, plays its clips forward while it
  is true. Native code holds the author's formula and never a script's field name, so D105 holds.
  Not marker components that a script sets: those need a marker per state (open, active, ...), and
  give a save two sources of truth to keep in step; with a formula the state is the one source, and
  a save loaded mid-transition snaps to the pose its `when` gives. The line between assets and
  modules: a read-only formula that binds a native aspect's config stays embedded in the asset (an
  animation's `when`, `Presence { when }`, a dialogue option's condition); anything with an effect
  lives in a module. Reversing it means native state mirrored for every scripted state an animation
  shows.
- **D117** Scripted accessors share one namespace with native components, so a formula embedded in
  an asset reads `self.toggle_switch.on`, typed, without an import: the import's only job was the
  type, which a dynamically typed language would not need. An accessor is unique across loaded
  modules. The modules that declare one are listed in an index and load at startup, so behavior
  packages, large and regional, need not ([saga.md](saga.md), Aspects). Given up: a pass reading
  only declarations, which reads every regional file at startup, and finding a module from an
  accessor's name, which a renamed file breaks. Reversing it means imports in assets that embed
  formulas. (X139)
- **D118** An instance's kind is a closed enum, `InstanceKind` (PAN119): native systems branch on it
  (colliders, cutaways, the placing tools), so a kind a mod added would have nothing that builds or
  places it. A floor is no instance and has no kind. The kind is on the exemplar, not on each placed
  instance, so a precinct's file never decodes one. Reversing it means a registry of kinds, each
  with what builds and places it.
- **D119** SAGA's cells live in one `Reactions` resource, not in components on their owners: a
  cell's formula reads the world while the reaction pass writes the cell, and the pass takes the
  resource out of the world to do both. That makes the pass an exclusive system, so it runs in a
  schedule of its own after `Update`, where it holds up no parallel systems, and what `Update` reads
  of a cell is a frame old. Ownership stays by entity, as [saga.md](saga.md), Memos has it: whatever
  adds a cell removes it when the component holding its id goes. Every cell and memo compares its
  new value with its last, and only a difference counts as a change, so there is no memoized and
  unmemoized computation for an author to choose between; a value type with no cheap equality, as
  lists will be, counts as always changed. A memo outlives its cell's evaluations, its state must,
  so a call compares its arguments with the last call's. (PAN105) Reversing it means cells as
  components, read and written by a system that cannot also hand the world to the VM.
- **D120** What an aspect declares besides fields is a keyword form, `interaction use { ... }` and
  later `on attach`, whose contents the host checks: an interaction is a struct literal of the
  interaction type the host registers, its fields each a constant, a formula or an effect, and hook
  names will be a table the same way. So the parser knows two keywords, the SAGA crate knows nothing
  of captions, and a misspelled field is a compile error. The alternative, one general declaration
  whose slots may hold functions, checked against a schema per kind, gives the parser no keywords
  but makes every effect a closure and gives fields and hooks one shape. An interaction's fields are
  constants but for `when` and `perform`, so `when` is the one thing that changes what is offered,
  and the prompt and the cursor need not follow their own formulas; a changing caption is two
  interactions. Its fields are written `name: value`, with no shorthand ([saga.md](saga.md),
  Aspects). (PAN104c) Reversing it means hosts registering whole declaration kinds, or prompts that
  react to formula captions.
- **D121** A scripted aspect has no `instance` block: fields set at different stages are different
  aspects, scripted as native ones are (D103), and an aspect that needs another names it,
  `#[require(SignalInput)]`, checked against the aspects an instance resolves to, never against an
  exemplar ([Exemplars.md](Exemplars.md), Config and state). So a base exemplar holds no empty
  default for the required aspect, and an instance and a derived exemplar override it alike, whole.
  A field without a default is required, as QML's `required property` is, rather than taking its
  type's default, and its absence is logged (D108). Given up: an instance's fields named bare in its
  aspect's interactions and read through that aspect's accessor; they are read through the required
  aspect's. Reversing it means instance overrides that differ from a derived exemplar's. (PAN104b)
- **D122** Mechanisms are wired by signal bindings, pulled by the sink: a binding names an instance,
  one of its aspects and a field of it, is held in an aspect of the sink, and is never known to the
  source. Only a field marked as an output can be bound, `#[signal]` on a scripted field and
  `@Signal` on a native one, so the picker offers outputs alone, usually leaving one aspect and one
  field and so choosing them for the author, and renaming an output visibly breaks what binds it.
  Each source's output is its own field (a lever's `on`, a plate's `SensorState.active`), so there
  is still no shared `active` such as faery's `controlledOpenable` read. Before each frame's
  reactions, a native system reads each binding into a component of the sink, which formulas read as
  `self.signal_input.active`, D71 checking it, and native systems read directly: a `Door` with a
  `SignalInput` is open exactly while it is true. The poll is a lookup per bound input and runs no
  script; a memo, `signal(self)`, would escape D71's check and leave the door needing a system all
  the same. A binding whose instance is not loaded reads `false`, and so does one whose aspect or
  field is gone, which is logged (D108). A mechanism taking an input requires a general input
  aspect, one source (`SignalInput`) or several combined, any or all (`SignalInputs`). The editor
  draws a sink's wires from its bindings and a source's from a reverse index it builds, of the
  loaded precincts as they load and are edited, and across the game in the instance index, which
  gains a line per binding that `asset_xref.py` checks. Relays are only gates, logic over several
  signals giving a new one (not, and, or, a latch, a timer): placed instances whose inputs are
  bindings and whose output is a signal. PAN79 proposed relays holding all wiring because faery's
  wiring, stored on the parts it joined, left no list of what was wired; the reverse index is that
  list. Signals are booleans until a counter or a level needs more, when the picker filters outputs
  by the input's type. Reversing it means wiring held on relays, or formulas typed as wiring.
  (PAN79, PAN79c)
- **D123** Whether an actor is present (R10) and what it plays while standing each come from one
  native aspect embedding a formula, as `SceneryAnimations` does: `Presence { when }`, a `bool`, and
  `Idle { clip }`, a clip name from the actor's `ClipNames`. Keyed by type, an entity holds at most
  one of each, so nothing combines conditions or picks between clips, which faery's `present` and
  `idle` hooks on scripted aspects never specified; an instance placed for one quest stage replaces
  its exemplar's `Presence` whole (D103). Behavior packages have no `present` hook: a package that
  has a say exposes a field, and the formula reads it. A formula embedded in an asset imports no
  module (D117), so logic longer than a line goes in a scripted aspect's `derived` field, read
  through its accessor (`self.wounds.staggering`). The actor is present without a `Presence`; the
  latch that keeps it on screen until it leaves, and the editor showing every actor, stay native.
  Without an `Idle`, or with a clip the model lacks (warned of once), standing falls back to D48's
  chain, and a `Pose` goal plays over either; faery's combatant stance is an `Idle` reading combat.
  How a quest reaches an actor's presence is PAN311's; if quest-side, the quest supplies the bound
  actor's `Presence`, overriding its own. Reversing it means conditions combined from several
  aspects, or an idle hook choosing clips. (PAN125)
- **D124** A SAGA slot holds only a primitive, an entity or a string. A value scripts cannot see
  into (an enum, a list, a handle) keeps its slot in its struct's layout, so the fields after it
  keep their offsets, but a formula that reads it, or a value holding it, does not compile; enums
  are X144. Such slots once referred to the reflected value, but nothing read them, and a native
  taking one would have taken `&dyn PartialReflect` with no type checked. The VM still borrows the
  world for `'w`, for a component's strings, which are borrowed rather than copied. Reversing it
  means a slot kind for reflected values again, with the type of what it refers to checked where it
  is read. (PAN124)
- **D125** The game loads only the precincts a realm's index lists
  (`scenery/precincts/<realm>/index.precincts.json`, `PrecinctIndex`), rather than reading the
  folder, which packaged and web builds may not allow, or asking for every precinct in view. A
  precinct with no file is spawned with no asset (`Precinct::asset` is `None`), and counts as built.
  The index's loader claims `.precincts.json`. The editor gives such a precinct a handle at its
  first edit by loading its path, which fails and logs once, as Bevy has no public way to make a
  path's handle without loading it; saving writes the file and lists it in the index. A new realm
  starts with an empty index. The game reads an index only when it spawns a precinct, and nothing
  reacts to one changing: a save writes several files with no transaction, so nothing should hang on
  the order the watcher reports them in. A precinct whose file appears while the game runs shows
  once the cache spawns it again. Reversing it means folder loads, or a request per precinct in view
  again. (PAN100)
- **D126** The selected instance's gizmo is the editor's own (`instance_gizmo.rs`), drawn as
  overlays, not Bevy's `TransformGizmoPlugin`. Instances turn only about y, as a precinct holds
  their facing: a tilt, such as a wagon wheel leaning on a wall, is built into the exemplar. So the
  gizmo needs one ring, and shows its three arrows and its ring at once, with no modes. Moves were
  all along one axis in the author's first use, so it has no handle for moving on the level, and
  dropping is a key (End, or F where there is no End), since a handle under the instance hid behind
  it. Bevy's is modal (one global `TransformGizmoSettings::mode`), always offers rings about x, z
  and the view, snaps the change of a turn rather than the facing, reads the mouse button directly
  rather than through picking, so a press on a handle also selects, has no cancel and no events, and
  draws through an overlay camera of its own whose order, MSAA, tonemapping and render layer clash
  with Panoply's cameras (`docs/notes.md`). A drag shows the instance where it would go and edits
  the precinct once, at the release; a fixture shows by its transform, an actor by its motion while
  `ActorHeld`. Actors fall in the editor too, so a moved actor is saved where its capsule lands, not
  where it was let go, and the precinct holds where it stands. Reversing it means Bevy's gizmo, with
  mode buttons, and systems after its drag that hide the extra rings and snap the facing again.
  (PAN92)
- **D127** A host command is a native function only an effect may call (`damage(target, amount)`), a
  compile error in a formula or a helper function; it queues a Bevy `Command` into the effect's
  buffer, which applies it in order with the effect's state writes, once the effect has returned.
  The buffer is Panoply's own rather than Bevy's `CommandQueue`, and a command is a value
  (`Damage`), not a closure, so that the combat pipeline can read and rewrite what is queued before
  it applies (X149); applying it now is all it does. Given up: an observer event as the command,
  since observers on one entity run in no set order, and interception needs order. Reversing it
  means scripts writing native components directly, with nowhere for an interceptor to stand.
  (PAN111a)
- **D128** Overriding an inherited aspect is explicit: its pane shows its fields disabled until its
  pencil copies it into the root's own aspects, since an override replaces the whole aspect
  ([Exemplars.md](Exemplars.md)), and an edit that overrode it implicitly would freeze every other
  field against the exemplar unseen. An exemplar's panes and an instance's are the same, each
  against its chain, in the chain's order from its farthest exemplar, an override keeping its
  inherited place, so the pencil and × never move a pane. An instance's root is named by its
  precinct and its place in the precinct's list, not by its id, since a save renumbers internal ids
  as the precinct reloads (D87), while file order holds and an undo meets the lists as its edit left
  them. Given up: field-by-field inheritance's implicit override, as Blender's library overrides
  have, which waits on X99. Reversing it means every field of an inherited aspect live, and an
  aspect copied on its first edit. (PAN28e)
- **D129** A part of an instance is chosen within the selection (`ScenerySelection::part`), not in
  an edit mode such as Blender's Tab enters: while a path is selected its point pins are handles, a
  click on one chooses it, and the instance's gizmo moves to it with its arrows alone, since a point
  has no facing. Delete and End act on the chosen part, and Escape goes back to the whole instance.
  Alt+Left and Alt+Right step between points: Tab belongs to a focused widget, and is kept for
  stepping between instances later, the bare arrows drive the camera, and Ctrl+arrows are macOS's. A
  point is moved by the gizmo, not dragged across the ground, since a cast suits a first placement
  (Ctrl+click puts a point where the pointer meets the world) and arrows suit adjusting one. A
  path's points are offsets from its fixture, which is no point of the route: moving the fixture
  moves the route, and every point can be deleted or have one inserted before it. A point's edit
  overrides the instance's `MarkerPath` without its pencil, against D128, since the path has no
  field but its points for the override to freeze. Reversing it means an edit mode, whose toggle
  decides what the gizmo and Delete act on. (PAN102c)
- **D130** Goal trees are declarations in SAGA, in a package's `goals` block and in `task`s used
  with arguments ([behavior.md](behavior.md), Format); the JSON prototype is dropped. A node's
  fields come from its Rust goal type's reflection, a `Formula<T>` field a formula and any other a
  constant: a literal, a task's parameter, a package's config field or a module `const`, fixed as
  the tree spawns. So a goal type is written once, in Rust, and SAGA learns it by registering it.
  `when`, `priority` and `weight` are components of their own, not fields of every goal type, and a
  misplaced one is a compile error, since a `task` use expands in place and the compiler sees each
  tree whole. What a goal must undo (a conversation's screen) is a scoped goal whose `exit` runs
  however it ends. A tool is not: it is taken up by an `Equip` step and stays in hand, since a scope
  fits no tree (around a pose, a sweeper puts the broom away at every spot; around her loop, she
  holds it through whatever else she does), so a character called away keeps it unless what called
  her clears her hands. Given up: computed constants, and a tree built by code (a patrol from a
  list), which aspects as values allowed. Reversing it means trees as values or as data in assets.
  (PAN134k, PAN134r)
- **D131** The work is the actor's, as in faery: a task per kind of work (`Chop`, `Stir`), which a
  package uses with the fixture's label, and the fixture gives only its marks
  ([behavior.md](behavior.md), Format). The steps differ by the work, not only the values (the anvil
  takes two tools, an alembic none and several poses), so a `Workstation` of tool, clip and distance
  that one `UseFixture` read would not have served. A task's use is expanded as the package
  compiles, so its arguments are checked there and nothing is spawned at run time. Expanding the
  task's AST in place was for simplicity; a task compiled once as a template its uses instantiate
  (PAN210) keeps both. A worker stands on the fixture's marks rather than at a distance from them,
  which let the stand slide toward a corner, and a table is a worktable because a package works at
  it. Given up: a caller that uses a fixture without knowing what it is for, as *The Sims*' objects
  advertise their uses (X220). Reversing it means a goal that finds a fixture's routine and spawns
  it under its user. (PAN134k, PAN134p)
- **D132** Polished metal reflects a matcap, not an environment map: `MetalMaterial` replaces the
  ambient light's flat reflection with a painted sphere looked up by the view-space normal, in
  proportion to `metallic`, scaled by the ambient color and occlusion. It costs one texture read on
  metal pixels, against about 4 ms a frame for a camera-wide environment map, and suits the outlined
  look better than a physically right one. Given up: reflections of the room around the object,
  which `LightProbe` volumes would give at a cost never measured. (PAN83)
- **D133** `Travel` is designed afresh, not ported from faery's `createRoutePlanner.ts`, which made
  its arrival test in four places, managed a search worker's requests, and woke its goal after each
  step. Arrival is one pure test of position against a `Destination`, checked first at every
  evaluation, so a goal that is there is satisfied however its route ended; the search is
  synchronous, so the request is a component (`RouteTo`) that removing cancels; and a route that
  gives up triggers `ActionFailed`, which the goal reads as failure. A route that cannot reach its
  point fails the goal rather than walking to the nearest point it can, since a goal that settles
  for near is a different goal. Given up: faery's `maintain`, which a Travel under a Contingent
  becomes. Reversing it means the goal tracking the route's progress itself. (PAN134a)
- **D134** Contour thumbnails render once each, two at a time, from a preview parcel spawned in a
  hidden realm for the render and despawned after it (`contour_thumbnails.rs`). The old engine kept
  a parcel per contour alive and stalled when many drew at once; here the work spreads over the
  frames, the rows in view first, and an image is kept until the contours change. A thumbnail counts
  as drawn only after a frame, not its first, that the render world began with no pipeline
  compiling, since a camera's draws are skipped while one compiles. The preview parcel's ground
  ignores its neighbors, so a step keeps its edge heights. Every thumbnail has one size and scale,
  fitting the contour that reaches furthest up the image (spans run to 6 m), each centered in it, so
  heights compare and the list's grids align. The camera looks down at 35°, shallower than the
  editor's 45°, which made thumbnails taller for what they showed and fewer rows fit. Given up:
  rendering only the rows in view, which saves memory not needed and stalls the scroll. (PAN39)
- **D135** A `Random` whose pick fails picks another, and fails only when every child has
  ([behavior.md](behavior.md)): a random choice prefers none of its children, so a pick that fails
  is an unlucky roll, as a pick that never came up would have been. The failed child is put aside
  until the Random restarts, since a leaf like Travel can fail within one evaluation, and drawing it
  again could spin without acting. The absorbed failure is logged at `debug`, so a branch that
  always fails is found by looking, not shown in play. Given up: failing like `Sequence`, leaving
  every failure to I111's responses, which would make a random choice brittle for nothing. (PAN134g)
- **D136** Goals draw from `rand`'s `SmallRng`, held in a `GoalRng` resource, seeded from the clock
  in the game and fixed in tests. `rand` is the one crate added against D36's few dependencies:
  `bevy_math` already builds the same version, to sample shapes, without re-exporting it, and Wander
  will sample its area through `bevy_math`'s `ShapeSample`, which takes a `rand` generator. Given
  up: a hand-written generator, which `ShapeSample` could not take. (PAN134g)
- **D137** A goal asks to be evaluated again at a time (`GoalContext::wake_at`, R49), kept as one
  `GoalWake` on the actor, the earliest asked for. Each evaluation removes it before walking the
  trees, and a goal still waiting asks again, so a wake no goal wants any more never fires and
  nothing has to cancel one. Time is `Time<Virtual>`'s, named outright, since actions end in
  `FixedUpdate`, where `Time` is the fixed clock. Given up: a timer per node, which would need
  cancelling whenever its node is reset or pre-empted. (PAN134c)
- **D138** A goal that is unavailable for now is `Skipped`, not `Failed`, since failure is for
  errors and is not a way to choose ([behavior.md](behavior.md), Trees): a node cooling down is
  skipped, as one whose `when` is false will be (PAN134b), and its parent passes over it. A `Random`
  puts a skipped child aside as it does a failed one, and is skipped itself, not failed, when only
  skipped children were left. Given up: a cooldown that fails, which a `Sequence` over it would take
  for an error. (PAN134c)
- **D139** `timeout` and `cooldown` are node fields, components on any node applied by the walk
  around the node's own evaluation (`node_fields.rs`), not wrapper goals: a tree says
  `Travel { ..., timeout: 20 }` rather than nesting the Travel a level deeper, the fields combine on
  one node, and no goal type knows of them. A timeout over several siblings goes on a `Sequence` of
  them. A cooldown's last end is kept apart from its state, so the reset that restarts its node
  keeps it. Given up: R51's `Timeout` and `Cooldown` nodes. (PAN134c)
- **D140** A `Contingent` checks the steps before the one it pursues again at every evaluation, by
  evaluating them, and returns to the first that is no longer satisfied: it stops the actor's
  action, resets that step and the ones after it, and evaluates it afresh. So a step's goal must
  answer for itself alone: a Travel or LookAt tests its condition first, a Pose stays satisfied once
  its clip has ended, and a Travel takes only a route to its own point for its own, so an earlier
  step checked again does not stop a later one's route. Steps are checked again only when an
  evaluation happens, at an action's end or a wake, not as conditions change, which `when` brings
  (PAN134b). (PAN134c)
- **D141** Panoply ships native only, as downloads from Steam and itch.io, not in a browser. Bevy in
  a browser normally runs on one thread, where a frame Panoply spreads across cores natively would
  likely miss 60 fps; assets would come over HTTP and saves go to browser storage; and SAGA's
  possible move to native code (D8) could not follow. WebGPU itself is not the obstacle, though as
  of 2026-11 it is partial on Linux and absent from Firefox on Android. So rendering may use what
  WebGL2 lacks, such as compute shaders and storage buffers. A browser build is X165.
- **D142** A field naming a catalog entry is `EntryRef<T>`, its kind a type parameter, rather than a
  newtype per kind as D45 put it: the kinds share their code generically (D91), and so does the
  reference, written as its bare `file#Label`. The editor finds a field's kind through type data
  registered on `EntryRef<T>` with the kind (`ReflectEntryRef`), which lists that kind's entries, so
  the property editor names no kind. (PAN146)
- **D143** A kind whose entries are prose is not a catalog kind (D90): each entry is a file of its
  own, in a text format, written in a text editor, since the property editor's narrow column of
  short inputs is a poor place to write prose. A book is Markdown, one file per book (PAN78);
  dialogue's format is [dialogue.md](dialogue.md)'s, and a quest's PAN120b's. Catalog files keep the
  small records (floors, terrain effects, spawn tables, particle effects), many to a file, where
  parsing the whole file to load one entry costs too little to matter. Reversing it means prose in
  JSON strings again.
- **D144** Whether a route may open a shut door is native config on `Door` (`routes_open`, true by
  default), with `LockState` making a locked door shut, not the `when` of its scripted aspect's
  `open` interaction: matching an interaction by name is brittle, and what the player may open and
  what an NPC may open differ. An actor on a route opens and shuts a door by writing `DoorState`,
  the state the script writes, so the door's clips and sounds follow either way. Routes ask each
  door once per query; at its mark the actor checks again, replanning at one locked meanwhile and
  leaving one opened meanwhile open behind it. Shutting behind is a pull of the handle, so the actor
  does not turn round, and plays no clip for it. Reversing it means routes evaluating SAGA
  interactions, which `plan_routes` would read the world for. (PAN16j)
- **D145** Actors standing still are routed around per query, not cut out of the navigation mesh
  (R86). The search charges a step that passes between a standing actor and the mesh's edge, too
  close for the agent to get by, a flat `squeeze_past`, as meters walked; an immovable one blocks.
  Then each stretch of the funnel's route is bent around the standing actors near it, on the
  tangents of a ring of their radius, the agent's and `personal_space`, the margin shrinking where
  there is no room, and never more than halfway round. Actors whose rings overlap are one circle
  enclosing them, grouped until no two such circles overlap, or the route weaves into the gap
  between a circle and a neighbour it swells over. Where nothing fits, the route stays straight and
  the push parts them (D102), since replanning finds the same route. Standing aside is manners, not
  strength, so routes read no weights, and no rule is exact: organic movement need not be
  consistent. Actors in a field cost nothing, so polygons need no cap, which faery's cut-in actors
  needed (`REGION_QUANTA`). Reversing it means cutting actors into the mesh, faery's way, whose cost
  is changing the mesh as actors stand and leave. (PAN16i)
- **D146** What an actor plays as it performs an interaction is the interaction's `gesture`, a
  constant clip name declared beside its caption (D114), and the probe, which knows the actor, plays
  it, since an interaction's effect runs on the instance alone. A list of interactions the probe
  gestures for would keep a script's behavior out of the script, and a mod could not add to it.
  Reversing it means the probe choosing clips itself. (PAN3t)
- **D147** A patrol is a route per leg, not one body action for the whole path: the point it is
  heading for is the goal's state, so whatever ends a route, the patrol goes on from that point,
  while an action holding every leg would lose its place when removed (R45). The cost is evaluating
  the tree at each corner. A pre-emption resets the tree (D159), so a reset patrol starts at the end
  of the leg nearest the actor, never walking back, or at its first point from its last, so a
  looping patrol walks its next lap rather than being satisfied where it stands; amended by PAN134b,
  where it started at its first point. A corner is rounded by the route asking for it
  (`RouteTo::then`): within a distance of the corner the actor steers at a point that far ahead on
  the next leg, and the route ends once it faces along that leg, the actor walking on as it was
  until the next route comes, so it neither pivots nor stops. The actor's turn rate stays as it is:
  a turn radius would slow every actor's turns, and rounding is the patrol's. Reversing it means an
  action that walks the whole path and reports its leg back. (PAN134h)
- **D148** A dialogue set is Markdown read as an email reply: `##` states, the player's options
  quoted, the actor's lines as paragraphs, and an option's properties in a fenced block anywhere in
  its span ([dialogue.md](dialogue.md), Format). Not a SAGA construct, though it would type-check
  state names and own its imports: it is harder to type, with prose in quotes, harder to teach the
  language models that will write some dialogue, and it widens SAGA. Reversing it means rewriting
  every set. (PAN120a)
- **D149** A goal type registers on the SAGA host with its default and a function inserting it
  (`add_goal`), so a package compiles to finished goal values, its constants checked as it compiles,
  and spawns without the type registry. The trees spawn through `PackageAttached` and
  `PackageDetached`, which a scripted aspect with goals triggers, so `panoply_exemplar` knows
  nothing of goals. Every application of an actor's aspects attaches its packages again, which
  respawns their trees at their starting state; saves (PAN82) carry state across. Reversing it means
  SAGA reading goal types through the registry, and the exemplar crate depending on goals. (PAN134d)
- **D150** Superseded by D194. The action bar is never dealt at random. It holds constant actions,
  from the weapon or stance, and loadout slots chosen before an encounter; an opportunity action in
  a slot lights up in place while its trigger holds, or for a window after it, so its hotkey never
  moves ([combat.md](combat.md), The action bar). No action is taken out of turn: a reaction is a
  window after an event (a riposte), a window during a wind-up (an interrupt), or automatic, with no
  button. Given up: a hand drawn from a deck, which rewards thinning the deck until it is a fixed
  bar again, and prompts during an enemy's action. Reversing it means a deck, a draw, and a bar
  whose slots move. (PAN111)
- **D151** The hero, followers and enemies use the same ability assets, built from one vocabulary of
  triggers and effects: an actor's abilities are config on its exemplar, and an NPC chooses among
  them by utility (PAN171). A primitive is proved with an NPC able to use it. Virtues group talents
  in the tree and are not read by combat's rules. Given up: abilities for monsters apart from the
  hero's. Reversing it means two vocabularies, and two sets of rules to balance. (PAN111)
- **D152** What an NPC or monster wields and what it drops are separate: its wielded items are
  config on its exemplar (the `WieldedItems` aspect), naming its model and its attacks, and its loot
  is authored apart, so a weapon is loot only where its author lists it. Only the player and
  followers wield from an inventory (PAN182). The loot dialog shows only what is worth collecting,
  as the genre does, and a creature can fight with what could never be loot (a branch, claws). Given
  up: dropping what a defeated enemy held, and its bags of rusty swords. Reversing it means every
  NPC's wielded items drawn from an inventory, and loot derived from it. (PAN134n)
- **D153** An actor playing a clip cannot be pushed (`ActorFooting::now`), so a worker stays where
  its fixture's marks put it, and a `Travel` that has arrived holds until its actor is half a metre
  beyond its distance, so a jostle between clips does not send it back. A worker is far more often
  called away, into a conversation, than shoved, and the `Contingent` it works in already returns it
  then. Rejected: arrival tracked as a reactive value that wakes the tree, which nothing could then
  trigger; a worker stepping back into place without leaving its work (X183); a use goal with the
  travel as its parent, which nests every step and undoes what `Contingent` is for. Reversing it
  means bumping working actors, and a response to it. (PAN134o)
- **D154** A scenery collider's `margin` is clearance kept beyond contact, which the navigation mesh
  adds to the agent's radius; faery's margin replaced that radius, and its work fixtures set 0.2,
  under the 0.3 radius, so workers stood nearer. Panoply's nav edge at contact is as near as a
  capsule can stand, so those margins are gone, the mark's place set by the collider; a margin is
  left only where an actor should keep clear, as of the alembic. Reversing it means planning stand
  points the kinematic controller cannot reach. (PAN134o)
- **D155** The game's modal dialogs use Panoply's fork of `bevy_ui_widgets`' `modal.rs`, with
  components of its own, reusing Bevy's `RequestClose`; the editor's feathers dialogs keep Bevy's.
  Transitions need a barrier that is not the dialog's ancestor, Escape and barrier clicks routed to
  the frame, and a closing state, which Bevy's modal lacks (X162) and its review queue would be slow
  to add; it has since come to take Escape on the dialog. The fork is the prototype for those
  upstream changes, not a patch to send. Rejected: waiting for upstream; working around Bevy's
  modal, forwarding its barrier's events by hand. Reversing it means returning to Bevy's modal once
  it has the three. (PAN128)
- **D156** Behind an open screen (`GameScreen`, one state, so one screen at a time) the world runs
  on, and what would act on the player unseen holds, each by a run condition (`no_screen`): goals,
  on a clock of their own (`GoalClock`), so their deadlines hold too; actors' body actions, so each
  stands where it was, its route kept; the player's input and interaction probe. Clips, particles
  and physics run on, so the scene behind a dialog stays alive. A screen's dialog sets the state as
  it spawns and clears it as it despawns, after fading, unless another screen has replaced it.
  Rejected: pausing `Time<Virtual>`, which freezes the scene. Reversing it means a run condition per
  held system to remove. (PAN176)
- **D157** Everything read, sign, plaque, book or notice, is one native aspect, `Writing`, holding
  what it says, and one scripted aspect, `Readable`, declaring `read` and requiring `Writing`; the
  kinds are exemplars, and whether one is a fixture or an item is `Readable`'s `for` list. Its
  effect calls a host command, `read(self)`, so the reader is native and the script names no screen.
  Rejected: an aspect per kind, which declares the same interaction again, and faery's `sign` and
  `book` aspects, split by frame and content. Reversing it means an aspect per kind, each declaring
  `read`. (PAN78a)
- **D158** What is read is Markdown, parsed by `pulldown-cmark` (`parse_writing` in
  `panoply_game_ui`), a sign's text now and PAN78b's documents later. Rejected: a hand-written
  parser, which goes wrong on emphasis and escapes, and a `#` line rule for titles, thrown away once
  documents come. The reader and its styles live in the game UI, and `panoply_scenery` depends on
  it, so `Writing` holds a `ReaderStyle` and `read` opens the reader directly. Rejected: the style
  and an open-reader event in `panoply_core`, a step more for nothing. Reversing the parser means
  rewriting the subset by hand. (PAN78d)
- **D159** An actor's trees share its body by priority band ([behavior.md](behavior.md), Trees):
  evaluated from the highest down, the first that acts or waits wins and the rest are not evaluated,
  and the tree that ran last, if one above it wins, is pre-empted, its action stopped and its tree
  reset. Rejected: evaluating every tree and choosing afterwards, which runs the losers' side
  effects (a Patrol choosing its leg, a Random picking); and resuming a pre-empted tree where it
  was, which has a worker work with its tool put away (X186 for the composites that should). A
  target that moves is faced again by the tree, a `Contingent` checking `FaceToward` as a repeated
  `Wait` wakes it, not by a body action tracking an entity. Its steps would read as jerks, a short
  turn at the full rate starting and stopping the turn clip, so a turn in place eases by the angle
  it has left (`turn_actors`), after speeding up from standing at a limited rate, so it neither
  starts at its fastest nor stops dead: a small one slowly, lagging the target as reaction time
  would, its turn clip played slower by the square root of its rate, a leg swinging near its natural
  frequency (X191 for its stride). The head leading the body is PAN178. Reversing the refacing means
  a `TurnTo` that follows an entity, and `FaceToward` waiting on it. (PAN134b)
- **D160** Exemplars stay in Panoply's own JSON, not BSN assets, because aspects are not components.
  An override replaces a whole aspect, nearest first, and the editor and the files know an aspect by
  its key, not its type ([Exemplars.md](Exemplars.md)); BSN holds one component per type and merges
  patches by field. Encoding exemplars as BSN would mean an in-memory form of Panoply's own,
  compiled to patches, for no gain over the JSON that D73's merge already saves. BSN asset files
  still suit the game UI's scenes (X58, X145). Reversing it means converting every catalog and
  precinct, and a BSN printer that keeps a file's formatting.
- **D161** Widget style sheets are BSN, in Rust now and in files once BSN assets land, with no
  variables and no language of their own (PAN127a, [widget-styles.md](widget-styles.md)). A file is
  a BSN scene loaded by Bevy's loader, not one parsed by a loader of ours: `bevy_bsn` is unreleased
  and its parser serves Bevy's loader, so Panoply asks Bevy for what files need (X192) rather than
  depending on the parser's internals. Variables fit BSN poorly, and their one customer, faery's
  five button colours, is five sheets, which in Rust are one function called five ways. A condition
  is an expression tree of declared state types, not bitmasks or query filters: it is evaluated only
  when a sheet resolves, and query filters are static types an asset can't hold. A look that follows
  a value stays in the widget's code.
- **D162** A dialogue option's `effect:` is written in the set, an exception to D116's rule that
  anything with an effect lives in a module ([saga.md](saga.md), Formulas in assets). It calls host
  commands, and modules' actions by their full names (PAN239), a set having no state of its own to
  write. Conversations are how actors give items and open shops, actors offering no interaction but
  Talk, so effects are common; a module function for each would be a file of one-line wrappers.
  D116's reason, that a JSON string holds one line, does not hold in a text format. Reversing it
  means moving every effect into a module. (PAN120a)
- **D163** A conversation's way out is the screen's: every state lists "Goodbye." last, and a set's
  option takes its place by `id: @exit` ([dialogue.md](dialogue.md), Format). Escape chooses
  whichever option holds it, so a quest's "Actually, before you go…" catches a player leaving by key
  as by click. In faery the exit came from whichever set held a `goodbye`, so a conversation could
  lose its exit with no error; and Escape closing the screen outright would skip the quest's hook.
  Reversing it means a `Goodbye.` in every set. (PAN120a)
- **D164** The speech card fades each of its parts by its own alpha, the text's shadow at the cube
  of the text's, rather than as one picture through a `CompositeLayer`, which works only on a UI
  root (X161), while the card sits in a slot of the stack or in the conversation's dialog. Mid-fade
  the rules' curls show through the caps, and the band faintly through the glyphs, for 0.2 s.
  Rejected: the card as a root of its own placed over its slot each frame, more machinery for a
  difference few would see. Reversing it means that placement, or X161. (PAN120d)
- **D165** A portrait is drawn once (`PortraitUpdates::Once`), from a copy of the actor posed in its
  idle clip on a render layer of its own, and kept as an image; it is drawn again when what it shows
  changes. A camera drawing every frame costs about 0.7 ms however little it sees (notes.md), so
  four live portraits cost 3 ms, and the stand clip looks twitchy that close. The copy's materials
  are `PortraitMaterial`s: each light lights a band with a soft edge, the rest is the ambient light
  times a shade tint, with a rim at the silhouette, and no shadows; its outline is thinner, and its
  lights, ambient light and grading are the portraits' own, all in `PortraitStyle`. The camera, a
  10° lens as faery's, frames the `head` bone, which every humanoid file has, rather than an
  authored height. Given up: animated portraits, X194. (PAN163)
- **D166** Bevy's entity inspector comes with the `editor` feature (`bevy/inspector`), so a build
  without the editor has none: F12 shows it over the game or the editor, F9 pauses and F10 steps.
  Resources such as `PortraitStyle` are tuned in its details panel, not over BRP by hand. Its
  overlay adds `FeathersPlugins` whether or not the app has, so `EditorPlugins` leaves them out.
  (PAN190)
- **D167** The smallest window the layout is designed for is 1280 × 720 logical pixels: the game's
  screens and the editor fit it, and portraits (figure, halo and gauges) are sized against it. It
  covers the Steam Deck (1280 × 800) and the author's machines; a 16:10 window gets more height, not
  another layout. A smaller window is allowed, not prevented, and what it shows is not supported.
- **D168** Until combat gives actors sides, an actor is not friendly when its aspects declare an
  interaction named `attack` (`ATTACK_INTERACTION`), as faery ringed only what `canBeAttacked`: a
  name scripts share with the game, not a script's path. Escape lets go of the target before it
  opens the system menu: `TargetControl` sits above the game menus' context, active in play while
  there is a target, and below a dialog's claim on every key, so a screen's Escape never reaches it.
  Leaving play clears the target. Reversing it means sides as data, read by the ring. (PAN192)
- **D169** A species' `PortraitFraming` scales with `ActorScale` in all its lengths (aim, distance
  and rise), not the distance alone: a scaled actor is its species scaled, so its portrait is the
  same picture. A `Once` portrait keeps its `ActorPortrait` once drawn, its image kept, and is drawn
  again from a new copy when the style or its actor's framing or scale changes; one still drawing
  moves its camera in place, so dragging a value in the inspector shows each step. (PAN191)
- **D170** Focus shows for the keyboard and the gamepad and hides for the pointer, as CSS's
  `:focus-visible` does: arrows, the d-pad, the south button and Tab set `InputFocusVisible`, and a
  pointer press clears it (Bevy's `PointerFocusPlugin`). A desktop player sees no ring; a console
  player, with no pointer, always does. Directional navigation is a mapper context above
  `WidgetKeysClaim`, active while focus is on a widget with `AutoDirectionalNavigation`, so the
  editor's feathers widgets and text inputs keep their arrows. A dialog starts focus on its safe
  button (`DialogStart`), never its last. Rejected: focus always shown in game menus. Reversing it
  means a device setting read by the outline. (PAN175)
- **D171** A conversation names its skip key only when the player guesses at it, as Breath of the
  Wild keeps prompts off its dialogue until a press shows the player looking for one: Enter, Esc or
  E while a line follows shows "[Space] Continue" on play's own prompt line, which a screen fills
  through `ScreenPrompt` and the stack dialog leaves room for, rather than a mark and a timer ring
  on the card, which crowded its art. Space is the conversation's for as long as it is open, so it
  never chooses an option. Esc leaves only once the options take input, choosing the last; before,
  it guesses, as a player pressing it mid-reply more likely wants the line gone than the
  conversation. Rejected: the prompt from the first line; a prompt once the keyboard is used.
  Reversing it means `hint_skip` setting the prompt for every line. (PAN120e)
- **D172** An actor's goals run in two lanes, body and voice, each choosing its own tree
  ([behavior.md](behavior.md), Trees), so a remark runs beside the body's action. It revises R48's
  concurrent actions, which faery merged by walking every goal in priority order, and D86 for
  remarks, which are voice trees in packages with their lines in dialogue files, not sets listed in
  an aspect. A goal type's lane is `Goal::LANE`, `Derived` for one whose descendants decide, and a
  tree's lane is resolved as it is rooted, not compiled: trees built in Rust get it too, and the
  compiler never sees `Goal`, which sits above it; the cost is that a `lane: Voice` over a goal of
  the body is reported in play rather than as the module loads. The voice draws among its band's
  trees in proportion to weight, with no margin cut, since a character's thoughts surface by
  salience, not only the most pressing; a tree under way keeps the voice; and the body's band floors
  the voice, so a fight silences gossip without a combat check in every remark. Rejected: one remark
  goal pooling every package's lines, as faery's union of remark sets did, which brings back the
  extension point and holds only a pick of a line, not a tree. Reversing it means a body action that
  lets lower goals act, as R48 has it. (PAN120c)
- **D173** Plans run game time at 3× while they wait on actors walking (`sped_up` in
  `plans/_panoply_driver.py`), raising `Time<Virtual>`'s relative speed. Movement, physics and
  bumping run in fixed steps of unchanged length, so a frame runs more of them and none behaves
  differently. 3× rather than 4×: a 60 fps frame at 4× asks for more than D68's four steps and is
  clipped, so its speed would vary with frame time. A block ends before any check of a passing
  moment and any screenshot, since each frame then covers three times the game time. Dialogue
  pacing, speech and transitions read real time and do not speed up, so a block holds no
  conversation. A plan is also a list of stages (`PanoplyStages`), which `-t` narrows to those it
  names, so a failure late in a plan is tried again without what comes before it; each stage starts
  from a reset world (D225), as a stage run alone proves nothing if the full run's earlier stages
  leave it state, and says where the player and the view should be. Reversing it means the waits at
  1× and every run whole. (PAN194)
- **D174** An item type is an exemplar spawned once as a definition entity, holding its aspects'
  config and no state; what a container holds is entries, entities related to it by `ContainedBy`
  (with `linked_spawn`), each of an `ItemType`, a definition with a count and the state of the
  definition's scripted aspects, and an accessor read on an entry reads through to its definition
  ([items.md](items.md)). A save keeps an entry's exemplar key, count and state; one definition per
  type holds the config, and a reloaded exemplar updates every entry at once. Rejected: an entry as
  a full instance of its exemplar, which keeps the scripting interface simplest, but holds a copy of
  every aspect per entry (a dozen actors each carrying a silver coin, each with a dozen aspects),
  and clones them all to split a stack; a slot copied by value, with nowhere for state and no entity
  for a hook to run on; one stateless entity per type, promoting an item to an entity of its own
  when it gains state; definitions as a table of resolved aspects, which loses `UpdateAspects`,
  components scripts read and change ticks; and config shared through `Arc` in every native aspect's
  components, a cost to every aspect for one kind of instance. Flecs's `IsA` prefabs are the
  precedent. What it takes: a definition is marked `SharedAspectConfig`, which `UpdateAspects`
  attaches no state to, and is a disabling component, so a query not naming `ItemDefinition` never
  finds one; SAGA's host has a read-through (`set_read_through`), which a read missing on an entry
  follows to its definition, while writes stay on the entry. Native code does not read through: it
  hops from `ItemType` to the definition, and if that hop is ever measured to cost, hot config is
  cached on the entry, refreshed where a definition resolves, which visits every entry of it.
  Reversing it means entries resolving their own aspects, or inventories as lists of values.
  (PAN150)
- **D175** What an actor has equipped is an entry in its inventory marked `Equipped(slot)`, not a
  second relation: an entry related to its container and to its wielder, both with `linked_spawn`,
  is despawned twice when both go, and the inventory's relation already despawns it. The actor and
  the combat pipeline find equipment by filtering the inventory. Reversing it means an `EquippedBy`
  relation without `linked_spawn`. (PAN150)
- **D176** A crate holds a concept, not a layer: everything about items is in `panoply_items`, its
  components, aspects, systems, host functions and its share of SAGA's registration. Where two
  concepts meet, the code lives in the one that uses the other, as wielding is actors' use of items
  (`actor_wield.rs` in `panoply_actors`), or in a crate depending on both when neither should own
  it; types two concepts must both name natively are a small vocabulary in `panoply_core`. SAGA does
  not force layering: scripts join concepts by key (an aspect's `require`, accessors, host functions
  registered at startup), never by a crate dependency. A wide graph of concept crates over a thin
  base also builds faster than a deep chain. Given up: a type placed with its first user, as
  `Writing` sits in scenery and `ItemModel` sat in actors, which scatters a concept as its users
  grow (PAN195). Reversing it means crates by implementation layer. (PAN150)
- **D177** A screen may open over another, as the reader over the character menu: `GameScreen` is
  the top one's, and when the top closes, the one below becomes the screen again, its focus back
  where it was, rather than play. So reading a carried note leaves the player in the inventory. The
  one below is hidden meanwhile, not closed, so it keeps its scroll position (PAN273). Rejected: the
  reader replacing the menu, as the quit confirmation replaces the system menu, which returns the
  player to play after every read. Reversing it means one screen at a time again, `ScreenStack`
  gone. (PAN197)
- **D178** Leaves' and ground's GPU cost is the price of the look, not work to do. On `Aerdra` each
  costs 2.8 to 4.4 ms a frame ([notes.md](notes.md), the cost survey). The leaves' cost is their
  overdraw, which fewer or smaller leaf cards would cut only by changing how trees read; the
  ground's is many textures blended in one shader, which seamless biomes and roads over a large
  terrain need. Reversing it means changing the art style; weaker machines get X54's settings
  instead. (PAN203)
- **D179** An asset file's kind (`AssetFile<K>`, after D45) names its folders by a layout every
  package shares, `icons/`, `textures/` and `sfx/` from the package's root, not by a manifest that
  says where each package keeps them. A mod is an asset source of its own ([modding.md](modding.md),
  Catalog entries), so the same folders inside it hold its files, as Bevy's and Godot's projects
  keep theirs by convention; a game adds kinds of its own in Rust. Kinds are by folder, not by
  field: an item's icon lists every icon, a floor's texture every texture, three kinds for seven
  fields. Reversing it means a manifest per package, worth it only if a package must keep a kind's
  files elsewhere. (PAN204)
- **D180** Play and selection mode pick a model by its triangles too where its placement sets
  `pick_by_mesh`, each backend casting at those meshes beside its colliders and taking the nearer
  hit: a mesh catches the thin part a collider misses, a collider stays the forgiving target, and a
  wall's collider still hides a mesh behind it. It is opt-in, per model rather than per exemplar,
  since a part that sweeps over the ground, as a door's leaf or a windmill's sails, would take the
  clicks meant for the ground; an exemplar with no collider sets it on each model in its catalog,
  not by a rule that it has none. Skinned meshes are left out, being tested in their bind pose
  (X215), so actors pick by their capsules. Every actor a click targets shows the hand cursor, even
  one offering nothing: an unchanged cursor reads as the ground, and the click would walk there.
  Reversing it means a pick shape authored per model. (PAN130)
- **D181** In a document, `---` is a scene break, not a page break: pages are the codex's to break
  by its own size (PAN78e), and a break forced among them would leave a page short wherever the face
  or the font changes. A document's line breaks within a paragraph join, as Markdown's do; a sign's
  are kept. A file with labels loads as the whole text, every entry in order under one frontmatter,
  besides an asset per entry, so a reference to the file alone reads the book through. Reversing the
  break means a page break the paginator obeys. (PAN78b)
- **D182** A paged reader shapes its text once and shows it a page at a time (`paged_text.rs`),
  after a Bevy maintainer's sketch of one text layout split across several nodes: a hidden column of
  block texts, laid out by Bevy, and a node per page whose children are fragments, each holding a
  `TextLayoutInfo` copied from a block, only its lines' glyphs, and no `Text`. Bevy's text systems
  skip such a node and its renderer draws it, which is the renderer's behaviour, not a promise:
  `plans/game.py`'s `codex` screenshot is what notices it break. Pages break between lines, since
  Bevy gives no character offsets per line; a heading is kept with the line after it. The source is
  a column of blocks, not one layout as the sketch had, because one layout aligns all its lines one
  way and has no space between paragraphs nor indents. A fragment's glyphs take its block's colour,
  and carry no underline, strikethrough or shadow. Reversing it means breaking text into entities
  per page, which needs each line's place in the string. (PAN78e)
- **D183** Content loads in layers: a script may depend on another script, and an exemplar on a
  script, each loaded before its dependent compiles; a script names an exemplar only by path,
  checked once both have loaded, since exemplars and scripts name each other and a hard dependency
  both ways would be a cycle; precincts sit above both, naming scripts and exemplars, and nothing
  below depends on them. So a `SceneryLabel` in a script is checked against the index by a lint, not
  by the compiler ([behavior.md](behavior.md), Format), and a script compiles without the world.
  Reversing it means ordering every load across the three kinds, and a cycle wherever exemplars and
  scripts name each other. (PAN134p)
- **D184** SAGA's imports are modeled on WESL's, a bare import's uses deciding whether it names a
  module or a declaration, but diverge in two places ([saga.md](saga.md), Modules): `pub` is the
  only visibility, unmarked declarations private to their module, where WESL defaults to package
  visibility; and a cycle of imports is an error, where WESL allows one. A mod's scripts are
  untrusted input other packages import, so exporting is explicit; and a module compiles against the
  compiled modules it imports, which are nested immediate loads, so a cycle cannot load. Reversing
  the first means a keyword for package visibility and a package boundary the compiler knows; the
  second, compiling a cycle's modules together, or declarations before code. (PAN71)
- **D185** A clip's sounds are a catalog entry named for the clip
  (`assets/catalog/clips.clip_sounds.json`), set on the loaded clip as Bevy's animation events. Not
  in the `.blend`, where each retiming would be an export, nor an aspect, which every prototype
  sharing a clips file would repeat. The key is the clip's name alone, so species whose files use
  one name for different motions share its sounds; reversing it means keying by file and clip. A
  clip fading out is silent, though Bevy still sends its events. (PAN209)
- **D186** Water shows its ripples by how much sky each reflects: the reflection's strength and its
  color, a gradient from horizon to zenith, both follow the rippled normal. Before, the strength
  followed the vertex normal and the sky was a near-binary cloud texture at low weight, so ripples
  showed only in the sun's glint. An earlier gradient sky lost the look of fluid because the ripples
  were nearly flat, about 2 degrees: their layers were averaged, where dividing by the root of the
  summed squares keeps their slope however many there are or however they are weighted (PAN85). The
  curve is gentler than real water's, which at the game's 45 degrees reflects about 2%. The look is
  one resource, `WaterSurface`, for every realm. Reversing it brings back the cloud texture,
  `water-clouds.ktx2`, now unused. (PAN81)
- **D187** An actor follows a moving target by its goal, `Approach`, asking for a new route as the
  target moves, as `FaceToward` asks for a new turn (D159); `RouteTo` still goes to a point. The
  stride does not break, since a new route is planned in the tick the old one goes, before the actor
  moves, or in a crowd a few frames later, the actor going on as it was (D188); and a change of pace
  sets the route's speed in place. The goal looks at most 0.2 s apart, and sooner as it nears, since
  a route leads to the target and not to the edge of its range. Satisfied means within range,
  always, so the interaction that follows can rely on it: the slack that stops a small step sending
  the actor on again is inside the range, where `Travel`'s is outside its distance. Rejected: a
  `RouteTo` that follows an entity, which would put the range, the pace and giving up in the body,
  out of the tree's sight. Reversing it means that, and `Approach` waiting on it. (PAN134e)
- **D188** NPCs' route searches take turns within a budget of time per frame (`ROUTE_BUDGET`), on
  the main thread, the first to ask first; the player's is searched at once, outside it. By time,
  not a count of searches, since one takes from microseconds to about a millisecond; per frame, not
  per fixed tick, or a slow frame's extra ticks would each spend a budget and slow the next. An
  actor asking again while it waits keeps its place, or one after a fast target might never be
  reached. A waiting actor goes on as it was, rather than standing, which would hitch a run at every
  new route (D187); it walks its old heading for as many frames as the queue is long. Given up: a
  run that plans the same each time, since which frame a search falls in depends on the machine.
  Reversing it means searches off the main thread (X229), over copies of the meshes, with answers
  that arrive after the world has moved on. (PAN16h)
- **D189** The floor tool never leaves two floors overlapping where it worked: whatever its shape, a
  floor joins those of its type that it meets and is cut out of the others. Faery's did so for its
  stamps, and laid a drawn floor over what was there, two surfaces at one height. So a carpet cuts
  the floor under it, though it is raised. Reversing it means a floor surface saying that it lies on
  others, and the tool leaving those beneath it whole. (PAN95a)
- **D190** Cutaways are edited by dragging them in the view, as a mode of the rect tool, not made
  from the selected rect by buttons as faery's were, which could neither move nor resize one. Only
  the chosen cutaway takes a drag; a drag begun in any other draws a new one over it, since authored
  cutaways often overlap, and repeated clicks go through those that do. A cutaway has no id, so the
  choice follows its rect or its place in the tier's list through an undo. Reversing it means
  buttons acting on `ScenerySelection::rect`. (PAN76b)
- **D191** A river's current is scenery: marker fixtures (`WaterCurrent`), whose blend the water
  mesh holds at each vertex. Stamping it with the contours would save placing them, but a contour is
  turned to fit, and a straight piece fits either way round, so it cannot know which way is
  downstream. It flows along the marker's x, not its z as actors face, since faery's arrows did and
  the markers in Holm were placed by them. Blended on the CPU, since the markers move only while
  edited; a current that changes in play, as through a sluice, would want the sources in a buffer
  and the blend in the shader. The ripples' speed, tuned by eye, is a compromise: fast enough that a
  river seems to run when seen from a distance, short of looking physically unreal. (PAN85a, PAN85b)
- **D192** In play, each actor near the player that is wounded, or a foe engaged with them, hurt or
  not, has a health bar over it, and the actor under the pointer its name. The engaged foes' are
  brighter than the others', so the player can weigh whom to kill first and see who counts. A blow
  brightens the bar, which then dims but never hides on a timer: tempo stops the fight while the
  player thinks, which is when the bars are read. The target's stays bright. Not on hover alone,
  which would show one enemy's health at a time, and not a ring at the feet, where the target's ring
  is. Given up: a bar on an unhurt foe waiting for a place. If area attacks make a crowd of bars,
  limit them to the engaged, the target and the hovered. Nothing becomes hovered while the cursor is
  hidden, so names do not pop up while walking, but one already showing stays until its actor leaves
  the pointer. (PAN166, PAN260, PAN111d)
- **D193** The portrait's health gauge reads the bar's `HealthMeter` but has colors of its own
  (`HealthGaugeStyle`): its layers' contrast is what shows a loss, which a bar's single paled loss
  cannot match. Its loss holds as briefly as the bar's, both 0.1 s, since the movement draws the eye
  more than the color does. The shader moves the waves by the global time, so the material is
  written only while a blow moves something; and it recolors the border by its own blue, so one
  image serves every metal. Reversing the shared timing means a meter of the gauge's own. (PAN217)
- **D194** Amended by D219, which merges the basic and prepared groups. The action bar holds at most
  ten slots in four groups (supersedes D150): three basic, from the weapon; three prepared, chosen
  before the encounter; three fortune, a hand dealt from a pool the player curates; and fate, the
  hourglass, its effect not settled ([combat.md](combat.md), The action bar). D150 refused a dealt
  hand because thinning a deck to its best cards makes it a fixed bar again; a pool not filled deals
  empty slots, so thinning loses. Prepared opportunity actions still light up in place, and nothing
  is taken out of turn. Given up: hotkeys that never move, since the fortune slots change with each
  hand. Reversing it means D150's bar: constant actions and a loadout, nothing dealt. (PAN111)
- **D195** Targeting, harm and threat are the interactions' to decide, in script, not the engine's,
  as in faery: a click or E performs an actor's first interaction offered, and a combatant's script
  offers Target (`target(self)`) until it is the target (`targeted(self)`), then Attack, which
  provokes it (`provoke(self)`). A safe interaction acts in one step and a harmful one in two, so a
  stray press starts no fight. Combat is derived, never set: threat toward the player near it (R62).
  The bar shows by the target, combat, or the player's peek, each owned by one thing. Given up: the
  engine deciding that a first click targets and a second attacks, and a combat flag that actions
  and a key all wrote, which disagreed. Reversing it means engine rules per kind of actor. (PAN111e)
- **D196** A `once` intro names a topic, `once: phoebe.met`: taken while the player does not know
  it, teaching it when taken ([dialogue.md](dialogue.md), Format). It is a topic's inverse, and the
  author names it as a topic is named. A save keeps one string per topic, however many lines read
  it, and the key no longer shifts with the intros' order, so `id:` is not needed. Given up:
  `met()`, one fact per actor, as compact but only about the actor, not a line; and a bare `once`
  remembered by the intro's key, which costs an `id:` per intro, and which no other line could read.
  A bare `once` on an option stays: chosen options' keys are kept anyway, to dim them. Reversing it
  means `once` and `id:` on intros again. (PAN120j)
- **D197** Outside clips come from Quaternius's two Universal Animation Library packs, CC0, so they
  may sit in a public repo, where Mixamo's may not be redistributed. The packs are kept whole in
  `artwork/quaternius/`, outside the folders the pipeline reads, so a retarget can be repeated. A
  chosen clip is retargeted into `humanoid-armature.blend` as an action and track like the
  hand-keyed ones, under a name in their style, its source in the action's `source` property. Clips
  play in place, their travel left to the engine. Given up: a clips file of its own, which would
  leave the `.blend` smaller but have an actor search several files. *Revisit* as
  `humanoid-armature.glb` nears D28's 10 MB; four clips added 0.15 MB. (PAN229)
- **D198** A quest's stages are private to it. It exports facts, `derived` formulas over its stage,
  and actions, which move it, and dialogue, exemplars and other quests use only those, through a
  namespace with no import, as D117 has accessors: `quests.up_in_arms.can_report`,
  `quests.up_in_arms.finish()` ([saga.md](saga.md), Sketch: a quest as a module). faery's dialogue
  and precincts named stages, to read and to set, so reordering or splitting one meant finding every
  range that spanned it; typed names would catch a renamed stage but not a range whose meaning had
  changed. Quests load at startup, through an index, as their state applies before they are offered.
  Given up: `set_stage`, and a small quest's brevity, since it may export nearly a fact per stage.
  Reversing it means stages readable from outside, and the files that read them tied to their order.
  (PAN120b)
- **D199** SAGA has syntax of its own for structure that must be read without running it, an
  aspect's fields, a goal tree, a quest's stages, and general features for everything else:
  `derived`, `action` and `on` belong to any declaration with state, not to quests. The editor, the
  quest log and the translation extractor read such structure, and the compiler checks it, as an
  unreachable stage. Built by general code, as a C# quest would build its stages, it is known only
  by running that code, and its conditions are stored closures, which would need a garbage collector
  ([saga.md](saga.md), Values). Syntax costs less: goals took about 1,100 lines and no change to the
  VM. Given up: abstraction for free, since each construct needs its own, as goals needed `task`
  (X239). *Revisit* when a fourth domain, such as abilities or statuses, wants syntax, against
  D120's alternative of one general declaration checked by a host's schema. (PAN120b)
- **D200** Combat has one clock, in whole beats, moved only by the hero's actions and walking, and
  an enemy counts a move's beats before it lands ([combat.md](combat.md), Tempo). faery's design
  differed twice. Its clocks were fractional, an action costing its duration in seconds: finer to
  tune, but no player counts to 2.35, and whole beats bring blows together, so that one guard can
  meet several. And its actors acted first, then idled until the global clock caught up with their
  own, which spends the wait as recovery, where here it is a warning that can be answered. Walking
  is charged as faery's was, by the time it takes. Given up: speeds a little faster or slower, for
  gear, stats or creatures. Reversing it means new numbers for every action, and a wind-up shown
  some other way than by counting. (PAN111b)
- **D201** D200's beats pass in real time, as the hero's action plays out or they walk, rather than
  all at once when it is chosen. One rule then covers both: each beat's length of such time is a
  beat, so foes close while the hero swings, and their blows land at the beat's end, after his. The
  hero does neither while an action plays, or the walking would be free. A blow only lands, and is
  held ready until it can ([combat.md](combat.md), Tempo): one that missed a hero gone out of reach
  made backing away a defense that cost nothing. Given up: instant response, since a Strike holds
  the hero for its beats. Reversing it means animating the foes' closing some other way. (PAN111b)
- **D202** An actor backs up only on a route that names the facing it ends in (`RouteTo`'s
  `end_facing`), not whenever its end lies behind it: travel alone cannot tell a step back from a
  walk that starts behind. A foe's route ends facing the hero, so one giving ground up to 3 m keeps
  his face to him, turning first if need be, and never shows his back to an armed man near. Given
  up: backing up anywhere else, until another goal names its facing. (PAN111c)
- **D203** Superseded by D214. The basic group's three slots are the weapon's regular attack and one
  special, and Sidestep, the same with every weapon (amends D194; [combat.md](combat.md), Basic
  skills). A weapon's defense is a prepared skill that only its class offers. In the prototype
  Sidestep carried the defense whatever else the bar held: without it the searching bot won a
  quarter of its fights against three henchmen, or a brute and a henchman; with it, 75% and all;
  Guard beside it added 9 points to the first and nothing to the second. So each defense is tuned
  against one baseline, Sidestep alone, not eight against each other in every fight, and Sidestep
  costs no prepared slot. Given up: a weapon's defense always at hand. Classes alike in their two
  slots, as the axe and the sabre are, part by their specials and their defenses. Reversing it means
  the weapon fills all three, and Sidestep a prepared slot.
- **D204** Interception is a pass over data: a blow about to land is folded through the interceptors
  of its target's statuses by a pure function (`intercept_blow`), and `forecast_blows` asks the same
  function of statuses not yet applied, so a forecast and the fight cannot differ. The other
  mechanism X149 weighed, an observer propagating along the target's statuses, runs code, which can
  be run but not asked. Only blows are intercepted, so a script's `damage()` lands whole. Every
  interceptor yet takes a share, so their order does not matter; one that takes a fixed amount would
  need stages. Given up: a mod's interceptor of a new kind without native code. Reversing it means
  the forecast playing a copy of the fight, as the prototype's bots do. (PAN111f)
- **D205** Dodge takes Sidestep's place in the basic group (amends D203): one beat in which every
  blow misses, then a cooldown in beats, where Sidestep was two beats, the second exposed, and moved
  the hero 1 m. Sidestep had the player look two beats ahead, down the row of notches, and moved him
  unasked. Combat should let him play at his own speed, reacting to this beat and the next, with
  strategy beyond what he can foresee; a cooldown is strategy of that kind. Given up: the
  prototype's measurements, all made with Sidestep. Made again with Dodge, they bear out its 4
  beats, but Guard now carries much of the defense, which D203 gives to Sidestep alone
  ([combat.md](combat.md), What the prototype found). Reversing it means the exposed beat and no
  cooldown, which are numbers in the skill's asset. (PAN111f)
- **D206** The arena's fights, its trials, are SAGA effects calling host commands (`begin_trial`,
  `spawn_foe`), not a catalog entry listing foes, so a trial can later do whatever a script can, as
  waves and conditions, with no field added for each. "Trial" rather than "bout", which is a level
  of lethality ([combat.md](combat.md), Lethality). A trial's seed fixes what its foes draw, given
  the same order of draws, and no more: route searches stop on a budget of real time and goals wake
  on frame time, so where foes stand varies, and with it the fight. Given up: a fight that repeats
  exactly, which needs an engine in lockstep. Reversing it means a catalog entry, and an editor pane
  for it. (PAN234a)
- **D207** Amended by D219, which has no basic group. The bow has an equipment slot of its own and
  no basic skills: Shoot is a prepared skill, and the basic group always belongs to the melee weapon
  or bare hands (amends D203; [combat.md](combat.md), The bow). Were the bar to follow the bow into
  the hand, it would hold no melee skill to change back with, and the player would open the
  character menu in a fight. Given up: an archer's own basic group, so a dedicated archer is built
  from prepared slots and talents. Reversing it means a bow in the weapon slot, and a way to swap
  weapons on the bar.
- **D208** A SAGA `fn` is a pure function, and one with effects is declared `action`, a keyword of
  its own ([saga.md](saga.md), Formulas and effects). A formula runs whenever the engine likes, so
  it must never reach an effect, and a declaration puts the error where the mistake is. Not an
  attribute on `fn`: `#[action]` says the same at more length, and with `#[immutable]` a helper that
  lacks it compiles, and fails in whichever file's formula calls it. Nor inferred from the body,
  since a command added to a helper would break formulas elsewhere. Quests' members are `action`s
  too (D199). Given up: `fn` as Rust means it, which authors who know Rust must unlearn, helped by
  the compile error. Reversing it means rewriting each `action` in every module, mods' among them.
  (PAN239)
- **D209** A fight opens with an approach in real time, which the first engaged foe to arrive ends
  for all, as does the hero's first skill. From then on foes borrow: any part of a beat run gives
  them all of it to move in (amends D200; [combat.md](combat.md), Tempo). Moving only in the ticks
  the hero walked in, they stuttered at each tap of a key. Played in the arena, borrowing felt
  better than that, and waiting until a whole beat had been walked felt wrong. Each foe approaching
  until he himself arrives was tried too, and showed no gain. Given up: the second foe stops short,
  wherever he is as the first arrives, and foes move for up to a beat while the hero stands.
  Reversing it is a change to `CombatClock` alone. (PAN237)
- **D210** Who comes to whose aid is one string, `Ally`, as in faery: actors with the same one are
  allies, a kind by its exemplar's, a faction by its instances' own. Provoking a foe brings in the
  allies near him but not theirs, or one foe would bring in a whole camp. It happens at every
  provocation, not only the first, so an ally who joined, once struck, brings in those near him.
  Given up: one-way and partial alliances, and belonging to two groups, so a group linked by a
  string of its own no longer aids its kind. Reversing it means a table of factions. (PAN250)
- **D211** What shows a blow waits until its swing is seen to connect (`UnseenBlows`): the health
  bars, the fall of one killed, the sound, the flinch and the hit clip. The rules still land it on
  the beat, so a fight's outcome does not hang on a clip's length. A hit clip gives way to whatever
  the player must read or control: a walk, a skill just begun, or the actor's own swing until it
  connects. Those show the blow by the flinch alone, a spring on the torso that lies over any clip.
  Which clip is drawn apart from `CombatRng`, so that a seed gives the same fight whatever the
  species' clips. Given up: for up to 0.42 s the rules and the screen disagree, so a foe who still
  stands may be dead, and cannot be struck. Reversing it means starting swings early enough to
  connect on the beat (I171). (PAN187)
- **D212** A skill used on a target out of reach walks the hero to him and is used as he comes into
  reach, by a slot's key, by a click on the slot or by one on the foe. The walk costs beats as any
  does, and whatever ends it gives up the skill: W or S, a click elsewhere, another target or none,
  or the same slot again. Not a skill that needs an opening, which the walk would close. E does not
  walk: in combat it takes the foe from an arc ahead, wide for one touching the hero, and one out of
  reach is only targeted. Given up: a gray slot no longer says that the target is out of reach, and
  a press meant for a foe nearby may set off a walk. Reversing it is a change to `player_skills.rs`
  and the bar. (PAN220)
- **D213** Parking is the actor's state (`ActorParking`), not its goal's, since getting out takes a
  second and `Goal::exit` returns at once: the exit only starts the way out. Any goal that acts or
  speaks waits until the actor stands (`Goal::STANDS`), so no goal type handles parking itself. A
  voice tree does not get it up: a parked actor starts no remark. Given up: seated remarks, and an
  actor with nowhere to get out to holds up its other goals until there is. Reversing it means each
  goal type running the way out itself. (PAN143a)
- **D214** Amended by D219: the four are a weapon's defaults, not fixed. The basic group is four
  slots, all the weapon's: an attack, a special, Parry and a counter (supersedes D203, amends D194;
  [combat.md](combat.md), Basic skills). Dodge, which no weapon changes, has a slot of its own on
  the tilde key. Parry is the same with every weapon, since a fight without a strong defense cannot
  be won, so it is the one baseline D203 wanted, and only the counter differs. A tool has the attack
  and Parry alone. One slot turning from Parry into the counter was refused: with a foe open,
  parrying again to open another is a real choice. Given up: Fate's slot, defenses that differ by
  weapon, and the dagger as a class. Reversing it means D203's prepared defenses, and Dodge back in
  the group. (PAN236a)
- **D215** Amended by D217 for the VM. A quest is an entity of its own, and its stage a scripted
  state field on it, of a declaration no exemplar sees ([saga.md](saga.md), Quests). So reading it,
  buffering its writes and noticing its changes are an aspect's, with no new VM instruction, and one
  quest advancing does not wake the formulas that read another, as one resource holding every stage
  would. Given up: a quest's state is reached through its entity, by a component id made at runtime,
  where a map from quest to stage would be a lookup, and would save as one value. Reversing it means
  state instructions for quests in the VM. (PAN120b)
- **D216** A quest's lines reach an actor through a role in the quest, which names him by label
  (revises D86; [Exemplars.md](Exemplars.md), Dialogue and remarks). So a quest stays in one file,
  and two quests, or two mods, can each give one guard lines without editing him. `Dialogues` lists
  only what the actor says himself, and needs no flag to inherit (X275). Given up: inspecting an
  actor does not show what quests add to him (X274). Reversing it means quests' sets listed on
  instances, and that flag. (PAN120l)
- **D217** A formula outside a quest compiles its members to names, and the VM looks up the running
  quest and calls its function (amends D215, which needed no instruction). An import instead copies
  what it calls, and a dialogue set compiled before an edit would write an old stage's number into
  the edited quest. Quests are found through an index, a map from accessor to module, not a list of
  modules, so that a file compiles only the quests it names; a quest therefore must have an
  accessor. Given up: each name is written twice, checked as the module loads, and a quest not
  running is an error only as the formula runs. Reversing it means quests imported as modules are. A
  second kind of scripted global, such as a faction, would make this a registry of namespaces, each
  finding its declarations by name as a formula compiles. (PAN120l)
- **D218** The character menu has four tabs, Items, Skills, Party and Quests, all in one frame
  ([character-menu.md](character-menu.md)). Each tab is laid out and built on its own: three of them
  have two panes, but what fills the panes differs too much to share, a party member's row being
  much taller than a quest's. Prepared skills and fortune cards share Skills, being one choice, what
  will be on the bar; the hero's stats are in Party, the hero its first member. Given up: a tab each
  for cards, stats and crafting; buttons on the inventory's rows, which act in one click; tabs drawn
  as objects, a satchel and a journal, since pictures without names have to be selected to be known;
  and panes shared by every tab, each giving only its contents. (PAN272)
- **D219** The bar has no basic group. Each weapon type has a set of six slots, which the player
  fills and which changes with the type in hand, beside three for fortune and one for fate (amends
  D194, D207 and D214; [combat.md](combat.md), The action bar). What counted as basic had to be
  redrawn for Dodge, then Parry, then Riposte, and a second weapon is now a second build. A set
  fills itself at first with the class's four skills, so nobody meets an empty bar. Dodge stays
  apart, on tilde: everyone would take it, so among the six it would only cost a slot. A skill that
  can never work with the type is refused, not dimmed, since a slot that never lights looks like a
  mistake. Two weapons of one type share its set, a rule that encourages carrying two different
  ones. Given up: a bar that always works, since the player may take Parry off it; a slot, six where
  D214 had seven, unless fate goes; stances with bars of their own; bars that take any weapon, which
  a player could easily fill with what his weapon cannot use; and swords split into types, more for
  the player to learn. Reversing it means D214's fixed four, and one set of prepared skills for
  every weapon. (PAN236a)
- **D220** Crossing a portal carries the view through, with no cut or fade: the camera moves by the
  vector the portal's own camera is moved by (D111), so what the aperture showed stays put on screen
  and the player walks on. A crossing is a tick's step passing through the aperture from an open
  side, not contact with a sensor volume: no step is fast enough to skip it, and standing in the
  doorway does nothing. Ends placed out of line, or rounding, could land the player short of the far
  aperture, behind it, where turning back never passes through it. faery pushed every crossing on by
  a set displacement, a jump each time; here only a landing that falls short is moved, to 1 cm past,
  and the camera makes that up as it trails. Reversing it means a cut or a fade, and a heading to
  face after it. (PAN4c)
- **D221** An actor sidesteps: its intent may name a heading to travel along apart from the one it
  faces. Travel asks for it on the last 1.2 m of a route with an end facing, and it takes a beat
  however far it goes: longer, a foe would stop on the way for the next beat; shorter, one following
  his stand round the player would dart and stop, over and over. It does so only when the way runs
  within 45° of straight across that facing, and the actor already faces nearly that way, or one
  walking there would stop to turn back. Nearer ahead it walks, nearer behind it backs up. The
  heading is absolute, not an angle off the facing, so the path stays straight as the actor turns.
  It plays `WalkRight`, backward to the left: a clip made by script from an even blend of `Stand`
  and `CombatStance`, rather than the packs' `Walk_L_Loop` and `Walk_R_Loop` (D197), whose rhythm
  differs from our gaits. Species without it play `Stumble`, which steps on the spot as they slide.
  The player sidesteps on a clicked route but has no key for it, which would invite playing by
  position and reflex. (PAN255)
- **D222** E on a fixture with a use mark within 1.5 m has the player step to the mark, then
  perform, as a click does. That is how they keep out of a door's swing: its marks are clear of the
  leaf, so nothing computes what the leaf sweeps. They step first, not during the door's delay, so
  the reach is made from the mark. With W or S held, which would call the step off, or no way to a
  mark, E acts from where they stand, and the leaf may push them (R26). A step with nothing solid in
  the way goes straight, off the navigation mesh, which stops short of a door's hinge: a route from
  there led out to the mesh first, the player turning his back on the door to walk it. (PAN183)
- **D223** A beast's attack leaps to its foe and back within its clip, unlike the packs' clips,
  whose travel is left to the engine (D197). A bite has no weapon's reach, so it must come close,
  but the circle needs the beast to keep its distance: the clip moves the body and the actor's
  position stays at its stand, so reach, spacing and collision need no new rule. Keyed together, the
  feet stay planted as the body moves. Rejected for now: the engine moving the model, which could
  fit the leap to the gap (X284); a foe's distance varies by about 0.25 m, and a muzzle may sink a
  little into its target, so a leap errs long. (PAN160a)
- **D224** An actor's cries in a fight are an aspect, `CombatCries`, by occasion, not its clips'
  sounds (D185): species share clip names, and a growl between blows goes with no clip. Those keep
  to seconds, not beats, so a foe growls on while the fight waits for the player, and one actor at a
  time, any cry putting off the next, or a pack is a din. Which take is heard is drawn apart from
  `CombatRng`, so sounds never change how a seeded fight goes. (PAN278)
- **D225** One event, `ResetWorld`, puts back everything play changed, and each crate that holds
  such state observes it, so no list of what to reset is kept apart from its owners. It chooses no
  place: the player is a new actor where the old one stood, and the view stays. Whoever wants them
  elsewhere, a plan's stage, a save or a new game's opening scene, knows where, and moves them
  after. Precincts keep their entity: their elements and actors are despawned and read again from
  the asset. Despawned whole, a precinct would wait for its asset's load event, which does not come
  again while the asset is held, as the editor holds one with unsaved edits. Floors and terrain
  effects, which play does not change, stay, so no ground is rebuilt. (PAN19)
- **D226** A quest's `setting` names a nav point, not a fixture by its label. A nav point is known
  whether or not its precinct is loaded, so arriving, and later a mark on the map, needs no index of
  live instances, and it carries its realm, which tells the armory from the basement under it.
  (PAN120q)
- **D227** A save records each placed actor's death, by its key, and when it happened; how long the
  death lasts is the actor's own: forever for named and quest foes, some game days for wild animals
  and other obstacles, after which it is there again when its precinct next loads and the record is
  dropped. A body lasts until its precinct unloads, but one still holding a quest item stays until
  that is taken, or the quest could not be finished. Rejected: saving no deaths, since a player
  revived at a safe point (R97) would find the whole pack alive again; keeping every body; and a set
  piece as an encounter object that saves one bit, won or lost, which forgets a partial win and
  gives up placing by hand. Random encounters, placed by nobody, are that object (PAN234b). (PAN279)
- **D228** Leaving play for the editor keeps the playthrough: quests, doors, chests and what is
  carried stay, and only a precinct's actors go back to their places, healed. An author testing a
  quest looks something up in the editor many times, and would else start it over at each. Given up:
  each play starting from the same world, which New Game gives (D225). Rejected: a `ResetWorld` on
  leaving play, which would also spawn the scenery again, 0.6 to 1 s. Reversing it breaks the plans
  whose quest progress lasts across a switch. (PAN109)
- **D229** A body longer than its capsule, a snake's, is picked along its bones too (`PickBones`),
  by a ray tested against them where the animation has them, not by colliders that follow them:
  nothing in the physics changes, and no query but the pointer's meets them. She collides, and is
  reached in a fight, by the capsule about her middle, as every actor is, so her head and tail pass
  through walls (X291). (PAN284)
- **D230** Zoomed out, ground beyond the detailed parcels is a second layer (`far_parcels.rs`): a
  mesh to a parcel, a vertex to a meter, its colors and light baked in, its water flat and its trees
  cones, with no colliders. The author needs to see where hills, trees and water are, not how they
  look. Rejected: loading detail out to the edges, since at the widest zoom the detail over a town
  takes most of a 60 fps frame already; and a billboard for each tree, more work than a cone for a
  tree a few pixels high. Play never needs the layer, and never builds it. (PAN153a)
- **D231** Past 88 m the editor's camera switches to a render layer of its own, `PLANNING_LAYER`,
  which has only the far layer, a mesh of blocks to a precinct and the precincts' lines
  (`planning_view.rs`). Whatever is drawn in detail is on its realm's layer, so it all goes at once,
  what is added later included. Rejected: hiding each kind of thing, where one forgotten shows, or
  is picked. The pointer's rays are dropped there and the world is silent. An entrance is any
  exemplar with a `Portal`, so a new one needs no mark of its own. (PAN153b)
- **D232** What an actor cannot help, as a prisoner his chains, is a band of goals, `Involuntary`,
  above every other: a tree there that never ends shuts out whatever the actor wants, and the floor
  it sets silences idle talk. Rejected: a `when` on every goal that captivity rules out, which each
  goal written later must remember; a mark that some goals exclude others, which the bands already
  do; and `Ultimate` for it, which is what an actor would die for, and a captive cannot act even on
  that. The prisoner talks from his voice's lane, and his body's `Converse` joins the conversation
  once he is freed, since a conversation that ended with his captivity would cut off his reply.
  (PAN303b)
- **D233** A follower's place in the party is one saved state, not recruited, in the party or
  waiting, which goals, dialogue and quests read in their `when`s, so joining and leaving run no
  script. Three host commands change it: `invite(actor)`, a dialog with Accept and Refuse once the
  conversation closes, for a follower who asks; `join(actor)`, with no question, for one the player
  asks; and `dismiss(actor)`, from an option in the follower's dialogue. Refusing leaves them
  waiting, as dismissing does, so no follower is lost by it. The invitation is a whole sentence for
  each follower, in the exemplar's `Follower` aspect, since a line has no variables (X77). Rejected:
  a small cut scene to open the dialog, as cut scenes are not built (PAN199) and any effect can call
  a command, a scene's included; and a script for each button. (PAN303d)
