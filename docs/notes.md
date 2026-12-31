# Notes

Measurements, Bevy's observed behaviour, and recipes, as of when each was written. A note that
calls for work becomes an issue in [issues.md](issues.md).

- Test machines, by the short hostname that `docs/perf.csv` records:
  - `Falryn`: MacBook Pro (MacBookPro18,3), Apple M1 Pro (8 performance and 2 efficiency cores,
    16-core GPU, Metal 3), 32 GB, built-in 3024x1964 Liquid Retina XDR display (up to 120 Hz).
  - `Aerdra`: Framework Laptop 13 (AMD Ryzen AI 300 Series), Ryzen AI 7 350 (8 cores, 16 threads),
    integrated Radeon 860M (Vulkan, RADV), 14 GB usable, shared with the GPU, built-in 2880x1920
    display (120 Hz), Ubuntu 26.04.
- A world reset (`ResetWorld`) in the playground, on Falryn (2026-12-28): 0.6 s until the view is
  ready, up to 1.0 s with more precincts loaded, and the player has physics within 0.05 s of that.
  Navigation meshes are rebuilt after it, untimed. The view is not ready while it follows the
  player: left to catch up after play, it took up to 33 s, so the plans' `reset` ends the following
  first.
- Performance at playground (80, 80), camera distance 40, M1 Pro, from `plans/ablate.py`
  (2026-10-10), in the developer's window: 13.7 ms/frame. (Plans now run in the default window
  size, where the same spot measures 15.6 ms; compare runs only with each other.) Camera off:
  3.3 ms, so about 10.4 ms is rendering. A quarter of the pixels saves 5.6 ms, so over half the
  rendering cost is per-pixel. Hiding ground saves 4.5 ms,
  flora 4.3, water 2.8. Water's fragment-wave loop is only about 0.6 ms.
- At distance 20, playground (110, 150), `plans/ablate.py` (2026-10-10): 8.4 ms before D18,
  6.7 ms after. Camera off (CPU floor): 3.3 ms. Flora 2.5, quarter pixels 2.2, ground 1.7, water
  1.4, MSAA 1.1.
- Hiding off-view parcels (D19), same spot and plan: 6.8 ms before, 6.7 after (noise); 8,717
  entities either way. `plans/parcels.py` found 64 of 94 cached parcels out of view there, left
  over from the start location; they cost little, so per-entity cost is in view.
- Flora culling there (scratch probe of `ViewVisibility`, which counts shadow views too): about
  195 of 1,179 trees on screen, but before D20 all 2,194 flora meshes in shown parcels were
  drawn into the shadow map, since Bevy bounds the cascade with a sphere that covered the whole
  loaded area. D20 shows 16 of 30 loaded parcels (1,620 flora meshes): 6.7 to 6.6 ms at
  distance 20, 10.7 to 10.3 ms at 40. Flora costs 1.5 ms at 20 and about 5 ms at 40. Of 8,717
  entities only 3,534 have meshes; most of the rest are flora scene roots and glTF nodes that
  only carry transforms. Flora Y rotation uses noise seed 8; the three.js version used 6, which
  here picks the biome along z.
- CPU profile there (samply, 2026-10-10): no `panoply` system is significant. The floor is Bevy's
  per-entity work over about 8,700 entities, run on the compute pool (about 9.6 ms CPU per frame
  across 4 threads): sun shadow visibility culling, camera culling, material specialization
  checks, instance batching, light/cluster preparation, transform propagation, and executor
  overhead. Render thread about 2.2 ms per frame, mostly command submission. Fewer entities is
  the lever; flora (several mesh entities per tree, plus outline children) dominates.
- Profiling recipe: run the game under `samply record --save-only --unstable-presymbolicate` with
  the driver's environment (`BEVY_REMOTE_DRIVER_PORT`, `CARGO_MANIFEST_DIR`,
  `DYLD_FALLBACK_LIBRARY_PATH` = `rustc --print target-libdir` plus `target/debug/deps`), drive it
  with the client's `Driver` class to the spot, and weight samples by `threadCPUDelta`, skipping
  stacks whose leaf is a wait call.
- Lighting costs at the same spot (`ABLATE=... plans/ablate.py`): image-based lighting (the
  camera's `EnvironmentMapLight`) about 4 ms, independent of cubemap size; MSAA 4x 3.4 ms; Gaussian
  vs 2x2 shadow filtering 1.3 ms. `GeneratedEnvironmentMapLight` re-filters every frame (35 ms).
  `skybox_diffuse.ktx2` was 1024x1024x6 with no mips; `skybox_diffuse_32.ktx2` is a 32x32 box
  filter of it, visually identical, 0.6 ms cheaper.
- GPU costs on `Aerdra` at playground (47, 78), facing north-west, distance 20,
  `AT=trees plans/ablate.py` (2026-11-04): 15 ms a frame, 4.4 ms with the camera off, and 10 ms of
  GPU time over the render passes, of which the main opaque pass is 7.7 ms. In that pass, hiding
  flora saves 4.8 ms, ground 2.35 ms, outlines 0.5 ms; MSAA off saves 1.8 ms there and 3.9 ms over
  the frame; three quarters of the pixels saves 4.6 ms. Temporary edits to `ground.wesl`, measured
  between normal runs that differ by up to 0.3 ms, save this much in the pass: no shadow receiving
  at most 0.3 ms (noise), no `apply_pbr_lighting` about 0.5 ms, and a flat color, with neither
  textures nor lighting, 1.55 ms (2.1 ms over the frame). So of the ground's 2.35 ms, lighting is
  about 0.5 ms, its textures and blending about 1 ms, and raw fill about 0.8 ms. These figures
  include the debug `InfiniteGrid`, which PAN32 removed: hiding it there saved about 0.7 ms a frame,
  taking the transparent pass from 0.69 to 0.10 ms.
- Flora at the same spot, after PAN32 (`AT=trees ABLATE=leaves,bark,model,flora`, 2026-11-04), from
  about 15 ms a frame and 8 ms in the main opaque pass. Vertices per frame add up exactly: bark
  196,666, its outlines 196,666, leaves 138,520, everything else 86,248; outlines hidden with bark
  because they are drawn only for it. Hiding leaves saves 3.4 ms a frame and 2.08 fragments per
  pixel; hiding bark, with its outlines, saves 2.4 ms and only 0.21. By model, across all loaded
  parcels: `poplar-green` (1,011 loaded) 4.3 ms, `poplar-green2` (197) 0.8, `poplar-orange` (198)
  0.5, `poplar-yellow` (84) 0.4, so about 3 to 5 us a tree: no model stands out per tree, and
  `poplar-green` costs most by number. Shrubs and herbs: 0.3 ms or less each.
- `ablate.py`'s GPU figures come from `RenderDiagnosticsPlugin`, which records them on Vulkan and
  DX12 and not on Metal, so `Falryn` has no GPU figures. `fragment_shader_invocations` is no clean
  overdraw count: the flat ground above took the pass from 3.43 to 2.75 fragments per pixel with no
  geometry changed, perhaps because a shader without derivatives needs no helper invocations (a
  guess). `per_view_shadow_pass` reports 0.01 ms, too low to be the shadow map's drawing, so shadows
  are not visible in these figures.
- Hitch log (`panoply_editor::diagnostics::hitch`): logs each frame over 14 ms after startup,
  with what the three frames before it spawned (precincts, parcels, parcels shown, scenery,
  scenes, meshes, images, pipelines, physics steps, colliders), and each pipeline created after
  startup with its shader defs. Opt-in: `PANOPLY_HITCH_LOG=1 cargo run`, then grep the output
  for `Hitch:`; `plans/scroll.py` turns it on for its own run.
  Before D26, a cold walk (`plans/scroll.py`) showed 40-45 ms frames from pipeline creation and
  17-32 ms frames from scene bursts; after, neither. Frames of 15-24 ms with nothing counted
  remain, at the same rate in cold and warm passes, so not load-related. Not the driver's
  polling: a run without the driver, idle at the start location with the window in front
  (2026-11-01), logged four single missed vsync slots (15-19 ms) in the first seconds after
  loading, nothing spawned, then none; 119.4 fps between them. Moving the window to the back
  causes a run of 16 ms frames and a stall of about 60 ms, so read hitch logs from a run kept in
  front (`> file`). With pipelined rendering, `Time` comes from the render thread, so a stall
  shows in `delta`, and in the log's frame number, a frame or more after it happens.
  Screenshots stall a frame by 350-480 ms (the window comes to the front).
- The FPS counter flickers even in an empty view, as Bevy's `fps_overlay` example does: it shows
  `smoothed()`, and `FrameTimeDiagnosticsPlugin` sets the smoothing to 2/121, which
  `Diagnostic` reads as seconds (16.5 ms, about two frames at 120 fps), so it is nearly the raw
  per-frame rate. Not a frame-pacing problem; a Bevy issue is drafted but not filed. A display
  counting frames over a second, with the slowest frame as a "low" FPS, would read steadily.
- Actors at the playground's townsfolk (145, 6), distance 20, `AT=townsfolk plans/ablate.py`
  (2026-11-02): 84 actors loaded, all standing; 12.7 ms a frame, 6.1 ms with the actors despawned.
  Hiding them saves under 0.5 ms and stopping their animation about 1 ms. The rest is `move_actors`,
  timed at 8.1 ms per fixed tick (about 100 µs an actor, some 6.5 ms a frame at 80 fps): the
  controller's move about half, each of the two walkable-ground shape casts about a quarter (about
  15 µs a cast), the falling ray nothing; no actor or collider stands out. Setting actors'
  `Transform` only when it changes made no measurable difference. With resting actors (PAN3p) the
  same plan measures 7.8 ms, 6.1 ms despawned: of the actors' remaining 1.7 ms, drawing them is
  about 0.9 and animating them 0.4. `docs/perf.csv` has `plans/perf.py`'s before and after; the
  stops at (80, 80) and (112, 112) gained too, from actors within their loaded precincts.
- Point lights without shadows cost nothing measurable (PAN75, 2026-12-30, Falryn): at
  `plans/lighting.py`'s `candles` spot, 17 loaded and about 7 in view, 8.90 ms a frame with them and
  9.00 with them hidden, medians of four turns each in one launch; with every range raised from 2 m
  to 6, so that they overlap, 8.94 and 8.91.
- Measure frame time by counting frames over wall time without polling: the driver's
  diagnostics return the latest single frame, and polling every 5 ms disturbs the app.
- Music streaming in a browser tab (Vivaldi) during `plans/perf.py` added about 0.25 ms to every
  stop on Falryn (PAN39, 2026-11-28): HEAD and the change measured alike with it playing, and the
  change fell back to the earlier rows once it stopped. A rise across every stop, game and editor
  alike, is checked against what else the machine is doing before the change.
- Bevy 0.20 issues seen: (1) switching `DirectionalLight::shadow_maps_enabled` off at runtime panics
  the render thread ("Failed to get directional light visible entities for cascade", `bevy_pbr`
  `render/light.rs`); (2) an entity with two `MeshMaterial3d` components (e.g. an extended material
  alongside `StandardMaterial`) fails wgpu validation in the shadow pass; `models` now puts outlines
  on a child entity instead; (3) `RenderDiagnosticsPlugin` records only CPU pass times on Metal; (4)
  inserting or removing `NoCpuCulling` on a mesh being drawn panics ("Binning main entity ... when
  it was already binned", `render_phase/mod.rs`), so `plans/ablate.py` hides flora for a few frames
  around it; (5) emptying a portal camera's `RenderLayers` and restoring them panics light
  preparation (`light.rs`, no cascades yet for the view).
- Cost survey on `Falryn` (PAN203, 2026-12-12): `AT=forest,trees,ocean,portal plans/ablate.py`, one
  run, ms a frame saved by each experiment (noise about ±0.2). Townsfolk was not reached: the run
  ended in a panic at the portal spot, from an experiment since removed.

  | Experiment | forest | trees | ocean | portal |
  | --- | ---: | ---: | ---: | ---: |
  | baseline | 8.6 | 8.6 | 8.8 | 10.3 |
  | leaves hidden | +0.3 | +0.2 | +0.0 | +0.2 |
  | bark hidden | +0.1 | +0.2 | +0.0 | +0.2 |
  | water hidden | +0.1 | +0.0 | +0.1 | +0.0 |
  | outlines hidden | +0.2 | +0.0 | -0.2 | +0.1 |
  | flora hidden | +0.3 | +0.2 | +0.1 | +0.4 |
  | ground hidden | +0.2 | +0.1 | +0.3 | +0.3 |
  | ground under water hidden | +0.0 | +0.2 | +0.1 | -0.1 |
  | actors hidden | +0.1 | +0.0 | +0.1 | -0.0 |
  | quarter pixels | +0.1 | +0.2 | +0.0 | +0.1 |
  | ssao off | +0.1 | +0.4 | +0.2 | +0.5 |
  | smaa off | +0.1 | +0.2 | +0.2 | -0.0 |
  | flora casts no shadow | +0.1 | +0.1 | +0.1 | +0.1 |
  | flora not culled on CPU | +0.0 | +0.2 | -0.1 | +0.1 |
  | portal views ended | -0.0 | -0.0 | +0.0 | +1.1 |
  | camera inactive | +1.8 | +1.9 | +1.6 | |

- Cost survey on `Aerdra` (PAN203, 2026-12-12): the same plan and spots and townsfolk, ms a frame
  saved by each experiment, the baseline as frame / GPU ms. Two launches: forest, trees and ocean
  from one that panicked at the portal spot, on `camera inactive` (since worked around), and portal
  and townsfolk from a second; the first's portal measured 17.2 ms against the second's 15.2, with
  each experiment within 0.6 ms. About 7.5 minutes a spot.

  | Experiment | forest | trees | ocean | portal | townsfolk |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | baseline | 12.8 / 10.1 | 16.5 / 12.8 | 12.8 / 10.5 | 15.2 / 9.2 | 11.9 / 7.2 |
  | leaves hidden | +2.8 | +4.0 | +0.1 | +4.4 | +0.2 |
  | bark hidden | +0.7 | +1.1 | +0.1 | +0.9 | -0.1 |
  | water hidden | +1.2 | +0.0 | +2.3 | -0.1 | +0.1 |
  | outlines hidden | -0.1 | +0.2 | -0.0 | +0.0 | +0.3 |
  | flora hidden | +4.0 | +5.8 | +0.3 | +5.7 | +0.2 |
  | ground hidden | +4.0 | +4.4 | +2.8 | +3.8 | +3.4 |
  | ground under water hidden | +1.9 | +3.1 | +2.8 | +0.1 | -0.1 |
  | actors hidden | +0.0 | -0.0 | -0.0 | +0.1 | -0.3 |
  | quarter pixels | +5.5 | +7.1 | +4.3 | +6.3 | +3.7 |
  | ssao off | +4.7 | +5.2 | +2.8 | +4.1 | +3.2 |
  | smaa off | +0.9 | +1.1 | +0.7 | +0.8 | +0.6 |
  | flora casts no shadow | +1.3 | +0.8 | -0.0 | +2.6 | +0.2 |
  | flora not culled on CPU | -0.1 | +0.1 | +0.0 | +0.0 | -0.1 |
  | portal views ended | -0.1 | +0.1 | -0.3 | +2.9 | +0.2 |
  | camera inactive | +9.5 | +11.2 | +7.1 | +11.1 | +6.2 |
  | animation off | | | | | +0.0 |
  | actors despawned | | | | | +3.5 |

  The baseline's GPU ms per pass, as `RenderDiagnosticsPlugin` records them:

  | Pass | forest | trees | ocean | portal | townsfolk |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | `main_opaque_pass_3d` | 4.14 | 6.54 | 3.06 | 4.08 | 2.65 |
  | `ssao` | 1.89 | 2.13 | 2.13 | 1.99 | 1.96 |
  | `early prepass` | 1.18 | 1.89 | 0.55 | 1.30 | 0.70 |
  | `main_transparent_pass_3d` | 1.09 | 0.12 | 2.99 | 0.02 | 0.03 |
  | `smaa` | 0.79 | 1.03 | 0.86 | 0.78 | 0.79 |
  | `tonemapping` | 0.43 | 0.43 | 0.43 | 0.39 | 0.37 |
  | `upscaling` | 0.39 | 0.43 | 0.30 | 0.41 | 0.36 |
  | the rest | 0.22 | 0.23 | 0.17 | 0.24 | 0.37 |
  | in all | 10.13 | 12.80 | 10.49 | 9.21 | 7.23 |

- What the survey shows on `Aerdra`: unlike `Falryn`'s, its frame is the GPU's. With the camera
  inactive it is 5.3 to 5.9 ms, and drawing a quarter of the pixels saves 3.7 to 7.1. Flora is the
  largest cost where trees are in view (4.0 to 5.8 ms, leaves most of it), then ground (2.8 to 4.4)
  and SSAO (2.8 to 5.2). `ground under water hidden` hides the whole ground of each parcel with
  water, the dry shore with it, so it bounds a saving rather than measuring one. `NoCpuCulling`
  saves nothing on either machine. The frame's savings exceed the listed passes' GPU time: SSAO off
  saves up to 5.2 ms against its pass's 2.1, and flora casting no shadow saves up to 2.6 ms with no
  listed pass changing, since the shadow maps' drawing is not among them. So on `Aerdra` the frame
  time is the measure, the listed passes' total a lower bound. Within a spot, the listed GPU total
  also crept up by about 1 ms over the run with nothing changed, so the plan now compares each
  experiment's GPU time with the time once it is undone, as it does frame time; and with the camera
  inactive the diagnostics hold the last frame drawn, so that experiment reports no GPU time.
- `Falryn`'s frame at playground (110, 150), distance 20 (PAN203, 2026-12-12): 8.4 to 8.6 ms, 6.7 ms
  with the camera inactive, and no experiment in `plans/ablate.py` saves more than 0.5 ms, a quarter
  of the pixels 0.1 (2.2 in October): the GPU finishes inside the CPU's frame, and nothing drawn is
  a lever there. A samply profile finds the 4-thread compute pool busy a third of the time and no
  system above 0.4 ms. A `trace_chrome` capture (9.4 ms frames under tracing) finds the frame is the
  render thread's `Render` schedule, 7.6 ms: `render_system` 3.2 ms
  (`submit_pending_command_buffers`, Metal's submit, 2.1; `camera_driver` 0.9), the prepare and
  batching systems about 2.5 (`prepare_preprocess_bind_groups` 0.41, `prepare_skins` 0.34, the
  `write_binned_instance_buffers` together 0.8, GPU clustering 0.21), and 1.9 ms with no system
  running at all. The main world's schedules take about 4.3 ms alongside it (`Update` 1.3,
  `PreUpdate` 1.2, `ExtractSchedule` 0.8), its largest system 0.27 ms.
- Of that submit's 2.1 ms, about 1 ms is wgpu's `triage_submissions` freeing the last frames'
  staging buffers (Metal buffer deallocation about 0.5 ms), and Metal's commit about 0.4 (samply,
  same spot, 2026-12-12). wgpu's `Queue::write_buffer` creates a new staging buffer for each call
  (`StagingBuffer::new`, 0.76 ms a frame on the compute pool), and Bevy re-uploads whole buffers
  every frame through it, most of all each batch set's binned instance buffers
  (`RawBufferVec::write_buffer` for `GpuRenderBinnedMeshInstance`, `GpuBinMetadata` and `u32`):
  about 1.5 ms a frame created and freed, with no Panoply code in it. A probe of
  `ViewBinnedRenderPhases` found no batch sets or views created from frame to frame (46 batch sets
  over five phases, steady). Turning wgpu's validation off
  (`WGPU_VALIDATION=0 WGPU_DEBUG=0 WGPU_VALIDATION_INDIRECT_CALL=0`) changed nothing. `show_dial`
  set the facing hand's `OverlayColor` every frame, which rebuilt both overlay materials' bind
  groups each frame; fixed, worth about 0.1 ms.
- The main world on the single-threaded executor (`PANOPLY_SINGLE_THREADED=1`, render world left
  multi-threaded), `Falryn`, `AT=forest,ocean ABLATE=camera plans/ablate.py`, each run twice
  alternating (2026-12-12): 7.8 and 7.9 ms at (110, 150), against 9.1 and 9.2 multi-threaded; 7.4
  and 7.7 at (189, 62), against 9.6 and 9.3. With the camera inactive, 5.3 to 6.3 ms, against 7.0 to
  7.8. The render world cannot take it under pipelined rendering: the executor runs its main-thread
  systems on the render thread, and Metal panics ("can only access NSView on the main thread").
  Without pipelining (`PANOPLY_NO_PIPELINING=1`) the frame is 12.2 to 12.7 ms, the render world
  single-threaded or not: pipelined rendering is worth about 3.3 ms there. On `Aerdra`, the same
  plan, the three cases alternated, each twice (2026-12-12): at (110, 150), 13.6 and 14.1 ms
  multi-threaded, 13.6 and 14.3 single-threaded, 15.9 and 15.8 without pipelining; at (189, 62),
  11.5 and 11.9, 11.5 and 12.0, 15.9 and 15.9. With the camera inactive, 5.4 to 5.8 ms
  multi-threaded, 5.5 to 5.9 single-threaded, 7.6 to 8.3 without pipelining. So the executor makes
  no difference there, even with nothing drawn, and pipelining is worth 2.3 to 4.0 ms.
- Release against dev, the same spots, launched directly and brought to the front, the four cases
  interleaved, three readings a launch (2026-12-12): with the main world single-threaded, both
  builds measure 7.9 to 8.1 ms at (110, 150) and 7.0 to 7.1 at (189, 62), launch after launch.
  Multi-threaded, both are slower and vary from launch to launch, though steady within one: dev 8.1
  to 9.4 and 8.4 to 8.9 ms, release 7.8 to 8.4 and 7.8 to 8.0. So the dev build stands for release
  here, and the multi-threaded executor's cost changes from launch to launch, by up to 1.5 ms.
- Tracing recipe: `cargo build -p panoply --features bevy/trace_chrome`, then run the game with
  `TRACE_CHROME=<file>` and
  `RUST_LOG=info,wgpu=error,naga=warn,bevy_ecs::query::state=warn,bevy_ecs::schedule::executor::multi_threaded=warn`
  (every system's span, without the per-query and executor spans). It writes about 7 GB a minute
  even so: capture a few seconds at the spot and exit. The main world's thread is `tid` 4 in the
  trace, the render world's is named `Render thread`.
- Gizmos draw in every camera whose render layers overlap their group's `GizmoConfig`, and the
  default is layer 0, which here only the HUD camera has (realms take layers from 1,
  `ReservedLayers`). A gizmo group for the world needs realm layers, as `PhysicsGizmos` has;
  on layer 0 its lines never reach the 3D view and appear as stray lines through the HUD's 2D
  projection instead.
- Bevy 0.20's SSR (`ScreenSpaceReflections`) works only with deferred rendering
  (`DeferredPrepass`), and reflects onto opaque G-buffer surfaces only, so it would not reach
  the water (`AlphaMode::Blend`, custom forward material) without switching the renderer to
  deferred and reworking the water. Its cost was not measured. From the game's high camera,
  most reflected rays leave the screen (sky), so it could only reflect the far banks.
- Bevy's SSAO scales ambient light by `ssao_multibounce(visibility, base_color)`
  (`bevy_pbr/src/ssao/utils.wesl`), which lightens occlusion on bright surfaces, standing in for
  light bouncing between them: a raw visibility of 0.6 stays 0.61 at a linear base color of 0.1,
  becomes 0.76 at 0.5 and 0.83 at 0.7. So it reads strongly on dark stone (Heron Creek Armory,
  Marheim's walls, cottage stone, dungeon walls) and hardly at all on `marble-palace`'s white
  marble; `ground.wesl` applies the same curve. Its Low quality (4 samples a pixel) showed no noise
  in motion on `Aerdra`, without temporal antialiasing (2026-11-08).
- Scenery content: playground `p000-p000` holds 1,048 scenery instances, 13 actors and 6 tiers,
  a usable test map for scenery performance (X15); the other playground precincts hold less.
  Overland has one precinct here; the old engine's overland rooms were not migrated.
- Floor regions have identity transforms: their outlines are in precinct coordinates.
- With `dynamic_linking`, run via `cargo run`; the bare binary can't find `libstd`.
- bsn `#name`s collide across a nested macro (Bevy 784b85d): a `bsn_list!` written inside a `bsn!`'s
  prop (`@contents: bsn_list! {...}`) gave its first `#name` the same entity as the outer scene's
  first, so a dialog's barrier and its Cancel button became one entity, parented to the footer. The
  same `bsn_list!` spliced straight into `Children [...]` does not collide, so the cause lies in how
  a scene component's props resolve, not in the nested macro's call site. Build such a list in a
  function of its own (`chooser::dialog_contents`). Filed as bevy#26446.
- A bsn `#name` also inserts `Name("name")`, so the parts of feathers widgets (the color picker's
  `wheel`, `hex_input`) are reachable by remote-driver selectors: read the widget's `bsn!` for its
  `#name`s before concluding a part is unnamed.
- To change a component an inherited scene sets, write it in the same `bsn!` after the `@Scene`:
  `bsn! { @FeathersMenuPopup Popover { positions: vec![...], window_margin: 10.0 } }`, not a
  separate insert.
- `UiTransform` on nested nodes (PAN37's map size control, locked Bevy 784b85d): rotated and scaled
  buttons draw and pick where they are shown; the smoke plan clicks them turned by 237°. A node's
  `UiTransform` scales before it rotates, so a squash applied after a turn takes a parent node of
  its own. Layout ignores the transforms, so a turning node's parent reserves the space it sweeps.
- A grid item spanning only `auto` rows grows them to its max-content height before any `fr` row
  gets space, as CSS grid does (Maximize Tracks precedes Expand Flexible Tracks); `min_height: 0`
  lowers only its minimum. Recipe: `height: px(0)` with `min_height: percent(100)`, which taffy
  resolves against the grid area, as the scenery panel's exemplar list does (PAN28a).
- The editor's fall to 3 fps in `plans/smoke.py` (2026-11-09; the fixes are PAN66), measured with
  temporary probes: frame time grew linearly with fixed steps, about 13 ms plus 20 ms a step, up to
  Bevy's 16-step catch-up (250 ms at the default 64 Hz). The realm step took 0.3 ms; `move_actors`
  took the rest, with 13 of 17 actors awake and falling, the lowest at y −0.4. Cause: the tour
  (`camera`, `scenery`) loads over 128 parcels, so the parcel cache evicts those loaded at startup
  around (37, 47), and their colliders go with them; 12 actors there and at (110, 19) began falling
  with no collider below. Ground restored under an actor mid-fall leaves it embedded. Rapier 0.36's
  controller depenetrates only when asked for no movement (`move_shape`), so a falling actor stays
  embedded, and each move then costs about 2.5 ms (release; 0.1 ms on the surface) and moves
  nothing, whatever the fall speed: a capsule 0.4 m into a flat 64×64-cell parcel mesh, timed over
  200 moves. Actors whose ground stays missing loop through R27's put-back, falling 2 m and back.
- Reflection's deserializer loses data silently in one case (locked Bevy a35f1b5, PAN74a). It
  converts each value to its concrete type through `FromReflect` as it goes (`deserializer.rs`). A
  struct variant's derived `FromReflect` treats every field as required unless the field is
  `#[reflect(default)]` (`enum_utility.rs`), so a variant missing one, as a file leaving out an
  `Option`, does not convert. A struct with `#[reflect(Default)]` then keeps its default for any
  field that does not convert, so the whole enum falls back to its default, the fields the file did
  give included: every textured floor drew white. Recipe: mark a variant's optional fields
  `#[reflect(default)]`; a test reading the real files catches it (`floor_surface.rs`).
- Directional shadows with several cameras (locked Bevy a35f1b5, PAN4b). Cascades are built per
  camera (`build_directional_light_cascades`), and each light's shadow casters are listed per camera
  (`CascadesVisibleEntities`). Every view writes its cascades into the same shadow map layers,
  starting at 0 (`prepare_lights`), but a camera's directional shadow pass runs in its own `Core3d`
  schedule, just before its main pass, and `camera_driver` runs the cameras one after another, so a
  portal camera leaves the primary camera's shadows alone. Confirmed by running:
  `plans/portals.py`'s `mine_portal.png` and `mine_no_portal.png`, with the portal camera on and
  off, show the same shadows. Older Bevy listed a light's casters once for all cameras, the likely
  cause of the main view's shadows vanishing under the old portals.
- A system that sets a camera's `Projection` each frame must run before `CameraUpdateSystems`
  (locked Bevy a35f1b5, PAN4b). `camera_system` turns a changed projection into the matrix the
  camera renders with, and is not ordered against other `PostUpdate` systems, so after it the change
  waits a frame while the camera's transform does not: the portal view slipped against the main view
  while the camera moved. A material changed each frame likewise needs to be changed before
  `AssetEventSystems`. Confirmed by the author: the jitter went with the ordering.
- A portal's cost, at the playground's mine entrance (67.5, 163), camera distance 11, vsync off, M1
  Pro, dev build (PAN4b, 2026-11-22): 11.8 ms a frame with its view, 9.3 ms without
  (`AT=portal plans/ablate.py`); about 0.8 ms of that stays with the portal camera running but
  drawing nothing. Capping its culling at its far end's region (27 m, from 100) changed nothing. The
  samply profile (recipe above), with the view and without, put most of the extra CPU in recording
  the GPU commands of the portal camera's passes, its view, its shadow pass and Bevy's per-view
  preprocessing; per-entity visibility, camera and shadow casters, was about 0.6 ms. In that
  recording about 2 ms was objc2 checking each Metal message's signature, which it does with debug
  assertions on (`msg_send_check`); the main view paid the same. With objc2's debug assertions off
  in the dev profile (`Cargo.toml`): 8.4 ms a frame without the portal, 10.0 with it. Of the 1.6 ms
  left, command recording is about 0.7 ms and visibility 0.3; the rest is spread over Bevy's
  per-view systems and executor, none large. The spot has about 37,500 entities.
- Four portals on screen (2026-11-24): in the playground's lair at (23, 23), facing +x and +z,
  camera distance 20, vsync off, M1 Pro, dev build, four portal cameras run, each into the
  playground (about 28,000 entities): 16.7 ms a frame, 8.9 ms with their views ended, so about 2 ms
  a view. One portal alone, `necropolis.outside` in holm-overland at (1073, 864), azimuth 1.19: 9.7
  ms, 8.4 ms without. With the four cameras running but drawing nothing, 12.2 ms. The views' cost is
  all in the render world's schedule: preparing about 9 ms and the `Render` set about 8, against 5
  and 2.5 elsewhere. A quarter of the pixels, fewer cascades, the environment map off or the actors
  hidden each saved 0.3 ms or less. `plans/scroll.py`'s walk passes the lair at about frames 240 to
  300, and a second walk over the same path repeats it frame for frame. A samply profile there
  (recipe above; 18.0 ms a frame with the four views, 9.3 without) puts their extra CPU at 3.4 ms on
  the render thread and 5.8 ms on the compute pool. Per-entity visibility is about 0.7 ms of it
  (cameras 0.36, the sun's shadow casters 0.31). Most is per-view GPU data: submitting command
  buffers 3.2 ms, 2.0 of it wgpu's cleanup after submission, mostly Metal buffers freed;
  `queue.write_buffer` 2.0 ms, each write a new staging buffer; the portals' shadow cascades'
  instance buffers 1.4 ms; command encoding about 2 ms more.
- `Camera` cannot be read over BRP (locked Bevy a35f1b5): `Viewport`'s `depth`, a `Range<f32>`, has
  no `ReflectSerialize`, so `world.get_components` fails for the whole component. Writing one field
  (`world.mutate_components`, as `set` with `at="is_active"`) works. Plans find cameras by `Name`.
- Dependency graph recipe: a private artifact, not checked in, at
  https://claude.ai/artifact/YRzi7zBPM2dBesZF57e2a2, regenerated when asked. Read it first (the
  Artifact tool's `read`) and republish to the same URL. From the roadmap's entry lines and their
  `*Needs:*` fields: a Mermaid `flowchart LR`, an arrow from each needed id to the chunk needing it
  (a needed deferral drawn dotted, with dotted arrows from the chunks its gate names); the longest
  chain, its nodes and edges drawn thick; the chunks that can start now, dashed: those with an edge
  out but no `*Needs:*` of their own; the chunks with no edge either way, listed below in roadmap
  order; and the date of the snapshot. Landed chunks are left out: the changelog does not record
  what each needed, and they would crowd the graph.
- A clip that does not repeat, reversed while past its end, can end at once (locked Bevy a35f1b5,
  PAN105). A clip finishing forward stops with `seek_time` past its length by up to that frame's
  delta. Seeked back there and given speed -1, its next `ActiveAnimation::update` subtracts the
  frame's delta, and if that frame is shorter than the overshoot, `seek_time` is still at or past
  the length; `update` then applies `seek_time %= clip_duration`, meant for repeating, which drops
  it near zero, and the reverse completes within a frame or two. Rare at a steady frame rate. Clamp
  the time to `[0, length]` before seeking, as `drive_scenery_animations` does.
- Bevy's `animate_targets` visits every node of an animation graph for each bone it animates,
  playing or not (locked Bevy a35f1b5). Every clip of the humanoid clips file in each actor's graph,
  41 against about 12, cost 0.3 ms in `perf.py`'s townsfolk view and 0.6 ms in its editor view
  (PAN134f), so a graph holds the states' clips, and a pose's joins when first played.
- Incremental builds can run measurably slower (PAN105, 2026-11-24): `perf.py` on a Panoply tree
  rebuilt incrementally many times measured 1.3 to 2.5 ms a frame more at 80, 112 and 128 than the
  same code after `cargo clean -p` of every workspace crate (7.25 to 7.33 ms), which Bevy's build
  survives. Before blaming a change for a `perf.py` regression, clean the workspace crates and
  measure again.
- Background load skews `perf.py` (PAN134a, 2026-11-28): with macOS's `mediaanalysisd` at 70% CPU,
  likely analysing a screen recording of the game for Live Text, every stop ran 1 to 3 ms slower and
  the editor view about 3 ms, at an uneven frame rate (50 to 100 fps), for code that measured as
  before once it quit. Before trusting a run, check Activity Monitor for anything busy.
- A long-lived desktop drifts `perf.py` up with nothing busy (PAN156, 2026-12-11): over one day's
  chunks every stop crept 0.3 to 0.5 ms slower on Falryn, with VS Code ten days up, 31 leftover
  `blender-mcp` servers, Preview open and 7 of 8 GB of swap in use, though no process showed
  sustained CPU. Killing the servers and restarting VS Code put the same code back on the morning's
  rows within 0.1 ms. An even rise across every stop is cleaned up after and run again before it is
  laid on the change. The next morning (PAN197) every stop was again 0.5 to 0.7 ms up, and HEAD
  without the chunk measured the same; resetting a browser tab running faery took 0.15 ms off, while
  closing idle Claude sessions with their `blender-mcp` servers, restarting VS Code, and quitting
  Zed, Discord and Inkscape took nothing: those servers were not the cause (I144).
- Bevy's transform gizmo, at Bevy a35f1b5 (PAN92, 2026-11-25; `bevy_gizmos/src/transform_gizmo.rs`,
  `bevy_gizmos_render/src/transform_gizmo_render.rs`): opt-in (`TransformGizmoPlugin`); its render
  plugin comes with `GizmoRenderPlugin` when PBR is there. One entity at a time carries
  `TransformGizmoFocus`, and one global `TransformGizmoSettings::mode` (translate, rotate or scale)
  shows one set of handles. Rotate always has rings about x, y, z and the view. It writes the
  focus's `Transform` each frame of a drag and sends no events: a drag's start and end show only as
  `TransformGizmoState::active` changing. `snap_rotate` snaps the angle turned since the press, not
  the result. It reads `ButtonInput<MouseButton>` directly, not picking. Its render plugin spawns an
  overlay camera at Startup, at order 1 with default MSAA and tonemapping, drawing render layer 15.
  With more than one camera, the main one needs `TransformGizmoCamera`, since that overlay camera
  counts among them. Its `pub` helpers `intersect_plane` and `translation_plane_normal` are usable
  without the plugin.
- Two checkouts of Panoply under `games/` (a `git archive` or a worktree) share its target directory
  and give their workspace crates the same artifact names, so building one replaces the other's, and
  Cargo may then take a stale library as fresh: a missing-item error from a crate that has it, or,
  with no error, a game running the other commit's code (PAN83's metal vanished after a perf run in
  a worktree, 2026-11-28). To compare with another commit, `git archive` it beside the repo, and
  `cargo clean -p` the workspace crates on each switch.
- Text-to-motion recipe (2026-11-26): generate on fal.ai's Hunyuan Motion (HY-Motion 1.0), which
  returns an SMPL-H FBX at 30 fps, in clips of a few seconds that do not loop. Then retarget it onto
  the humanoid with `scripts/retarget_smpl.py` in a live Blender session (its docstring has the
  calls), then `discard_import()`. Blender's FBX importer sets the scene to the file's 30 fps, which
  stretches every other clip to twice its length; `retarget` puts the scene's rate back. Deleting
  the import by hand leaves its actions and packed 4K textures (14 MB each) in the file. After an
  export, `scripts/glb_compare.py` on the clips file shows any clip whose length changed. The
  retarget held up well on a 3 s clip: no limb past 0.997 of its reach, heels at worst 3 cm below
  their rest height. The model knows movements, not dance names: "a traditional Irish jig" looked
  nothing like one. Describe the body literally ("arms stretched out to the sides, sinks into a deep
  crouch, slaps the ground"). Slow solo dances with large gestures (zeibekiko, mimed hornpipe) suit
  it; fast footwork (jig steps) does not. `Dance1` came from the bare prompt "folk dancing" (8 s,
  seed 42); "traditional country folk dance" came out as disco. Local alternatives need an NVIDIA
  GPU: NVIDIA's Kimodo (open, with heel and toe contacts) and HY-Motion itself (24 GB or more).
- Beast clip recipe (2026-12-28), as `scripts/beast_clips.py` made `LeapBite`: a table of a few keys
  for the body, the feet and the tail, eased between and keyed on every frame, starting and ending
  in `CombatStance`. A headless Blender run makes it in memory and renders each frame in Workbench,
  from the side and from above, a post standing where the player's body would be, into contact
  sheets for the agent and a looping WebP for the author; the `.blend` is saved only once they pass
  it. It took four passes. What each fixed: hind legs bunched at takeoff, the head sinking to the
  shins after the bite, a jaw open too little to see at 34°, forelegs locked straight and off the
  ground on landing, and a limp tail, which wants to lag and counterbalance, its tip some frames
  behind. The canine's armature object is tilted 4.2°, so level is not along its axes, and it has no
  root bone: the spine and the legs' IK targets are moved together. Its older attacks do not reach:
  `Lunge` rears up 0.4 m and goes no further forward, and `Bite` moves the jaw forward 0.18 m. The
  variants and the sidestep took two passes each, from the measured places of the muzzle and paws.
- Game UI art is exported at 192 dpi, twice the logical pixel, so a piece's node is half its size in
  pixels, and a sliced one's `TextureSlicer` sets `max_corner_scale: 0.5`. Bevy draws corners at the
  smaller of that and the node's size over the image's, so a node smaller than half its image in
  either axis shrinks its corners: that half size is a sliced frame's minimum (2026-12). Each piece
  carries a drop shadow blurred about 15 pixels past its edges, which Inkscape's fit to content
  includes, so pieces that meet overlap by their shadows.
- A system in `PostUpdate` that sets `Visibility` is not ordered against Bevy's
  `VisibilitySystems::VisibilityPropagate`, so the scheduler may run propagation first and the
  change draws a frame late. PAN128's composite image showed a frame late and hid a frame late, a
  one-frame gap at a dialog's close and a doubled frame at the end of its open, until its system was
  ordered `.before(VisibilitySystems::VisibilityPropagate)`. Seen in a screen capture and in
  per-frame logs of `InheritedVisibility` (2026-12-04).
- Portrait cost, `Falryn`, `plans/perf.py` with a setting since removed, `PORTRAITS=` (2026-12-07),
  mean of its seven stops: baseline 8.69 ms/frame, four portraits drawn once 8.71, drawn every frame
  11.70. With the cascade fix below: baseline 8.39, every frame 11.50, shared (one portrait camera a
  frame) 9.39. At one stop (scratch plan): every frame 3.5 ms over none; with the copies hidden, 2.9
  ms of it remains, and drawing at a sixteenth of the pixels costs the same. So a camera costs about
  0.7 ms however little it sees, and its pixels nothing. All four copies were of the player, as no
  other actor had loaded near it at the start.
- Bevy builds a shadow-mapped `DirectionalLight`'s cascades for every active camera, ignoring
  `RenderLayers`, and `check_dir_light_mesh_visibility` culls every mesh on the light's layers
  against each camera's cascades; the render world then draws the shadows only for views sharing the
  light's layers. With a sun per realm, that was a pass over the world's meshes per camera per sun
  for nothing. `panoply_render::cascade_layers` drops the cascades of cameras outside a light's
  layers: 0.3 ms off the baseline above (2026-12-07). An upstream filter in
  `build_directional_light_cascades` would do the same
  ([bevy#26867](https://github.com/bevyengine/bevy/issues/26867)).
- Dialogue icon recipe (2026-12-10): `assets/dialogue/icons/<name>.png` are faery's option icons in
  `artwork/icons/dialogue/`, 25 px SVGs, rasterized at 64 px for the hover's growth on a 2× display:
  `rsvg-convert -w 64 -h 64 -o assets/dialogue/icons/ask.png artwork/icons/dialogue/opt-ask.svg`
  (`say` is `opt-excl.svg`).
- Plan waits at 3× (D173), `Falryn`, 2026-12-10: in `actors.py` the guardsman's patrol 2.5 and 2.1
  s, the path actor to its door 1.0, to the sign 6.0, round the square 3.3, the wanderer's three
  spots 7.2, the smith to its anvil 1.0; `game.py`'s first wander walk 0.1. Each reached 3.00×, so
  23.2 s of waits were about 70 s at 1×; `actors.py` passed in 3 min 33 s. A failing stage run alone
  (`plans -t guard_talks`) takes 8 s where the whole plan took 2 min to reach it.
- Plan times, `Falryn`, 2026-12-30: the game's five 9 min 20 s (`actors.py` 5 min 52 s, `combat.py`
  1 min 45 s, `game.py` 58 s, `portals.py` 26 s, `scroll.py` 19 s). With `-t smoke -t scenery`, 2
  min 56 s, 22 s of it the scenery stages; the longest are `game.py`'s `tour`, 50 s, `movement`, 30
  s, and `fight`, 25 s. A plan's report lists its stages' times.
- Goal testing recipe (2026-12-10): to watch characters work through their goals by hand, open the
  entity inspector (F12, PAN190) and set Speed, in its draggable bar, to 4×. It makes testing much
  faster.
- Feathers propagates a container's font (`InheritableFont`, as a dialog body has) only through
  entities with `ThemedText` (`HierarchyPropagatePlugin::<TextFont, With<ThemedText>>`, locked
  commit's `bevy_feathers/src/lib.rs`): a `Text` under a plain `Node` gets Bevy's default font. Keep
  labels direct children of the body, as `text_entry.rs` does (2026-12-14).
- The humanoid's combat clips, in seconds at their own speed (2026-12-24); at another, divide by it.
  "Fastest" is when the right hand moves fastest, "forward" when it is farthest forward. A beat is
  0.6 s, and a blow's swing starts on the beat it lands (I171), so an answer should be at its height
  as the swing connects.

  | Clip              | Length | Fastest | Forward | Also                                                    |
  | ----------------- | ------ | ------- | ------- | ------------------------------------------------------- |
  | `SlashHorizontal` | 1.53   | 0.39    | 0.43    | connects at about 0.42                                  |
  | `SlashDiagonal`   | 1.43   | 0.24    | 0.23    | connects at about 0.24                                  |
  | `SlashVertical`   | 2.17   | 0.41    | 0.42    | connects at 0.42; the point rests on the ground to 1.25 |
  | `Punch`           | 1.00   | 0.18    | 0.30    | connects by 0.30, sooner than a slash                   |
  | `Thrust`          | 2.07   | 0.67    | 0.70    | connects at 0.70; draws back until 0.60                 |
  | `Parry`           | 1.23   | 0.07    | 0.17    |                                                         |
  | `Block`           | 0.67   | 0.13    | 0.20    |                                                         |
  | `DodgeJump`       | 1.13   |         |         | both feet up 0.08 to 0.75, highest at 0.40              |
  | `CrouchIdle`      | 2.93   |         |         | loops; low once faded in, over 0.10 for Dodge           |
  | `SidestepLeft`    | 1.23   |         |         | out 0.66 m at 0.20, held to 1.07; so is `SidestepRight` |

  The hit clips, the packs' `Hit_*`, last 0.33 (`HitChest`), 0.43 (`HitHead`), 0.67 (`HitStomach`),
  0.53 (`HitShoulderLeft`) and 0.50 (`HitShoulderRight`). Their feet stand as `CombatStance`'s do,
  within 5 cm and at the same angles, which is what keeps a hit from ending as if on a turntable:
  the old `TakeDamage` had the other foot forward and the hips turned 64° from the stance's, so the
  fade back swung him round. The reshari's and kreekin's own begin and end in their stances.

  A duck is that idle faded into, not `Crouch_Enter` and `Crouch_Exit`, which at 0.83 each are over
  before they show. Started with the swing, both dodges looked early: one in the nick of time is the
  more dramatic. So each has a lead, how long before the blow connects it starts, and each striking
  clip says when it connects, from this table, which its speed scales. The packs' jumps only tuck
  the legs, their hips staying at standing height, so ours has a rise of 0.45 m added (`retarget`'s
  `rise`). The Quaternius clips the jump is cut from, whole: `NinjaJump_Start` 0.97 and
  `NinjaJump_Land` 1.27; and not used, `Jump_Start` 1.33 and `Jump_Land` 1.27, `BackFlip` 1.93,
  `Roll` 1.47, `Dodge_Left` and `Dodge_Right` 1.30, a leap that looks weird in place.

  What a clip's `source` property leaves out, to make it again with `retarget`: both sidesteps have
  `keep_travel=True, bridge=0.13, pause=0.75`, the pause so that he steps back as the overhead's
  point leaves the ground; `Thrust` has `bridge=0.07, pause=0.5`, the pause to fill its wind-up; and
  the dabori's `SlashHorizontal` and `SlashVertical` have `ground_hands=-0.09`, without which the
  sword is buried to the hilt.
